"""Aggregate a single renderer session locally. No scene inference or raw log export."""
import argparse
import json
import re
from statistics import median

HOST = re.compile(r'host: ([\d.]+) fps, [\d.]+ ms/frame \(([\d.]+) ms preparing.*?; ([\d.]+) ms on the GPU.*?(\d+) draws/frame;.*?frame: (\d+) without a host pipeline')
PRESENT = re.compile(r'times between presents over (\d+) frames:.*?99th ([\d.]+), longest ([\d.]+)')
COUNTERS = ('pso_wait_ms_sum', 'tex_made', 'flight_pre_submit_over_20ms')


def samples(lines, threshold):
    mode = 'unknown'
    transition = False
    previous = current = presents = None
    for line in lines:
        if 'present_queue: presents:' in line and 'frame_generation=' in line:
            mode = 'off' if 'frame_generation=false' in line else 'on-unspecified'
            previous = current = presents = None
        if 'frame generation: on' in line or 'frame generation: off' in line:
            mode = ('off' if 'generation: off' in line else
                    'fsr2x' if 'FSR frame generation: on' in line and '(2x)' in line
                    else 'on-unspecified')
            transition = True
        if 'driving telemetry {' in line:
            try:
                current = json.loads(line.split('driving telemetry ', 1)[1])
            except ValueError:
                current = None
        p = PRESENT.search(line)
        if p:
            presents = p.groups()
        h = HOST.search(line)
        if not h:
            continue
        fps, prep, wait, draws, drops = map(float, h.groups())
        if not transition and draws > threshold:
            row = dict(time=line[:19], mode=mode, fps=fps, prep=prep, wait=wait, drops=drops)
            if presents:
                frames, p99, longest = map(float, presents)
                row.update(p99=p99, longest=longest)
                if frames and current and previous:
                    for key in COUNTERS:
                        if key in previous and key in current and current[key] >= previous[key]:
                            row[key] = (current[key] - previous[key]) / frames
            if "tex_made" in row:
                row["texture_events_per_second_est"] = row["tex_made"] * fps
            yield row
        previous, current, presents = current, None, None
        transition = False


def report(rows):
    result = {}
    for mode in sorted({r['mode'] for r in rows}):
        group = [r for r in rows if r['mode'] == mode]
        item = dict(windows=len(group), below20=sum(r['fps'] < 20 for r in group),
                    below10=sum(r['fps'] < 10 for r in group),
                    worst=min(group, key=lambda r: r['fps']))
        for label, part in [('all', group), ('below_budget_fps', [r for r in group if r['fps'] < 20]), ('slow', [r for r in group if r['fps'] < 15]),
                            ('reference', [r for r in group if r['fps'] >= 20])]:
            item[label] = {'windows': len(part)}
            for key in ('fps', 'prep', 'wait', 'drops', 'p99', 'longest', 'texture_events_per_second_est', *COUNTERS):
                values = [r[key] for r in part if key in r]
                if values:
                    item[label][key] = round(median(values), 5)
                    if len(values) != len(part):
                        item[label][key + '_n'] = len(values)
        result[mode] = item
    return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('log')
    parser.add_argument('--above-draws', type=int, default=3000)
    args = parser.parse_args()
    with open(args.log, encoding='utf8', errors='replace') as stream:
        print(json.dumps(report(list(samples(stream, args.above_draws))), indent=2))


