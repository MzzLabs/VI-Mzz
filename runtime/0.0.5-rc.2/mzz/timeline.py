"""Offline analysis of Mzz 0.0.5 logs. Times are UTC report times, not display timestamps."""
import argparse
import json
import math
import re
from collections import defaultdict
from datetime import datetime
from pathlib import Path

CHUNK = re.compile(r'mzz005 present first=(\d+) us=(\[[^\]]+\])')


def metrics(us):
    if not us or any(type(t) != int or t <= 0 for t in us):
        raise ValueError("invalid or empty interval stream")
    ordered = sorted(us)
    n = len(us)
    tail = ordered[-math.ceil(n / 100):]
    return dict(intervals=n, seconds=sum(us)/1e6, host_fps=n*1e6/sum(us),
                low_1pct_host_fps=len(tail)*1e6/sum(tail) if n >= 100 else None,
                quantile_ms={str(q): ordered[math.ceil(q*n/100)-1]/1000 for q in (50,95,99,99.9,100)},
                above_ms={str(t): sum(u > t*1000 for u in us) for t in (50,100,250,1000)},
                excess_over_50_ms=sum(max(u-50000, 0) for u in us)/1000)


def read(lines):
    expected = 0
    mode = "unknown"
    changed = False
    current = None
    for line in lines:
        if 'frame meter:' in line and 'reports dropped' in line:
            raise ValueError('lost renderer reports')
        if 'present_queue: presents:' in line and 'frame_generation=' in line:
            mode = 'off' if 'frame_generation=false' in line else 'on'
        if 'frame generation: on' in line or 'frame generation: off' in line:
            mode = ('off' if 'generation: off' in line else
                    'fsr2x' if 'FSR frame generation: on' in line and '(2x)' in line else 'on')
            changed = True
        if 'driving telemetry {' in line:
            if current is not None:
                raise ValueError('missing storage callback or truncated report')
            current = dict(utc=line.split()[0], us=[], first=expected,
                           driving=json.loads(line.split('driving telemetry ',1)[1]))
            continue
        if current is None:
            continue
        if 'mzz005 present ' in line:
            m = CHUNK.search(line)
            if not m or int(m[1]) != expected:
                raise ValueError('missing or duplicate interval block')
            times = json.loads(m[2])
            current['us'].extend(times)
            expected += len(times)
        if 'times between presents over ' in line:
            n = int(line.split('times between presents over ')[1].split()[0])
            if n != len(current['us']):
                raise ValueError('present count mismatch')
        if 'mzz005 storage ' in line:
            current['storage'] = {k:int(v) for k,v in re.findall(r'(\w+)=(\d+)', line)}
            if len(current['storage']) != 7:
                raise ValueError('incomplete storage evidence')
            current['mode'] = 'transition' if changed else mode
            changed = False
            if current['us']:
                yield current
            current = None
    if current is not None:
        raise ValueError('truncated last report')


def review(lines, start=None, end=None):
    groups = defaultdict(list)
    windows = []
    for row in read(lines):
        at = datetime.fromisoformat(row['utc'].replace('Z','+00:00'))
        if (start and at < start) or (end and at >= end):
            continue
        values = row.pop('us')
        if row['mode'] in ('off','fsr2x'):
            groups[row['mode']].extend(values)
        row['metrics'] = metrics(values)
        windows.append(row)
    if not windows:
        raise ValueError('no complete Mzz 0.0.5 windows in range')
    return dict(by_mode={mode:metrics(values) for mode,values in groups.items()}, windows=windows)


if __name__ == '__main__':
    p = argparse.ArgumentParser()
    p.add_argument('log', type=Path)
    p.add_argument('--start', type=datetime.fromisoformat)
    p.add_argument('--end', type=datetime.fromisoformat)
    args = p.parse_args()
    with args.log.open(encoding='utf8', errors='replace') as f:
        print(json.dumps(review(f, args.start, args.end), indent=2))
