"""Offline comparison of driving segments. Times in this module are QPC microseconds."""
import argparse
import bisect
import csv
import hashlib
import json
import math
from collections import Counter
from pathlib import Path

BASELINE = "6cb1bc4d42f4a0bdafb3e9456fddf23e0a3394cae901c49f3e36f52c45803407"
# Video alignment reconstructed from 74 paired timestamps, approximate to the video.
BASE_US = 9453710753
DRIVE = [(0, 23), (36, 61), (96, 117), (128, 133), (174, 205),
         (215, 219), (231, 259), (274, 288), (304, 312)]


def stats(values):
    data = sorted(values)
    if not data:
        return None
    def pct(p):
        return data[math.ceil(p * len(data) / 1000) - 1]
    return {"n": len(data), "p50": pct(500), "p95": pct(950), "p99": pct(990),
            "p999": pct(999), "max": data[-1],
            **{f"over_{ms}ms": len(data)-bisect.bisect_right(data, ms * 1000)
               for ms in (70, 100, 500)}}


def windows(anchor, ranges):
    out = []
    for a, b in ranges:
        a, b = anchor + round(a * 1e6), anchor + round(b * 1e6)
        if b <= a or (out and a < out[-1][1]):
            raise ValueError("unsorted, empty or overlapping windows")
        out.append((a, b))
    if not out:
        raise ValueError("select at least one measured window")
    return out


def segment(rows, start, end):
    prev = None
    for row in rows:
        t = int(row["end_us"])
        if start <= t < end:
            current = int(row["present_id"])
            if prev is not None and current != prev + 1:
                raise ValueError("lost or duplicated frames in this driving window")
            if int(row["lost"]) or int(row["gap_us"]) <= 0:
                raise ValueError("invalid or dropped frame data")
            prev = current
            yield row


def measured_frames(path, spans):
    groups = [[] for _ in spans]
    with path.open(encoding="utf-8-sig", newline="") as src:
        it = csv.DictReader(src)
        if not it.fieldnames or len(it.fieldnames) != 30 or "dispatch_us" not in it.fieldnames:
            raise ValueError("use continuous flight.frames.csv")
        index = 0
        for row in it:
            t = int(row["end_us"])
            while index < len(spans) and t >= spans[index][1]:
                index += 1
            if index == len(spans):
                break
            if t >= spans[index][0]:
                groups[index].append(row)
    for group, (start, end) in zip(groups, spans):
        if not group or int(group[0]["end_us"]) - int(group[0]["gap_us"]) > start:
            raise ValueError("interval starts outside measured session")
        yield from segment(group, start, end)


def details(path, spans, gaps):
    if not path.is_file():
        return None
    events, delays, causes = Counter(), {}, Counter()
    seen = set()
    lost = 0
    links = []
    first = last = None
    blocked_us = []
    chunk_end = []
    stalls_by_lane = Counter()
    keys = {"dispatch": ("a", "to_first_dispatch"), "resume": ("a", "to_next_chunk"),
            "chunk": ("d", "dispatcher_busy"), "issue": ("b", "admission"),
            "return": ("b", "device_and_callback"), "tick": ("b", "tick_with_end")}
    ranges = [s for s, _ in spans]
    with path.open(encoding="utf-8-sig", newline="") as src:
        rows = csv.DictReader(src)
        for row in rows:
            t = int(row["t_us"])
            kind = row["kind"]
            first = min(t,first) if first is not None else t
            last = max(t,last) if last is not None else t
            lost = max(lost, int(row["lost"]))
            if kind == "truncated":
                raise ValueError("event cap reached, inspect raw trace coverage")
            i = bisect.bisect_right(ranges, t)-1
            if i < 0 or t >= spans[i][1]:
                continue
            events[kind] += 1
            if kind in ("park", "block"):
                for bit, name in enumerate(("slots", "credits", "bytes", "fifo")):
                    if int(row["a"]) & (1 << bit):
                        causes[kind + "_" + name] += 1
            if kind == "chunk":
                chunk_end.append((t, int(row["d"]), int(row["id"])))
            if kind == "dispatch" and int(row["a"]) > 100000:
                stalls_by_lane[row["lane"]] += 1
                blocked_us.append((t, int(row["a"]), int(row["id"])))
            if kind in keys:
                slot, key = keys[kind]
                delays.setdefault(key, []).append(int(row[slot]))
            if kind == "dispatch":
                if row["id"] in seen:
                    raise ValueError("duplicate batch ID")
                seen.add(row["id"])
                if int(row["a"]) > 100000:
                    k = bisect.bisect_left(gaps, t)
                    if k < len(gaps) and gaps[k] < spans[i][1] and gaps[k] <= t + 5_000_000:
                        links.append(gaps[k]-t)
    # One distributor, mutually exclusive execution spans. Estimate coverage by
    # earlier chunks without assuming a device stall or overlapping callbacks.
    chunk_end.sort()
    ends = [r[0] for r in chunk_end]
    prefix = [0]
    for _, length, _ in chunk_end:
        prefix.append(prefix[-1] + length)
    covered = []
    for t, delay, _ in blocked_us:
        start = t-delay
        left = bisect.bisect_right(ends,start)
        right = bisect.bisect_right(ends,t)
        busy = prefix[right]-prefix[left]
        if left < right:
            busy -= max(0, start - (ends[left]-chunk_end[left][1]))
        covered.append(round(1000*min(delay,busy)/delay))
    return {"lost": lost, "coverage_qpc_us": [first,last],
            "events_span_selection": first is not None and first<=spans[0][0] and last>=spans[-1][1],
            "late_by_lane": stalls_by_lane,
            "late_with_half_wait_inside_prior_chunks": sum(v>=500 for v in covered),
            "counts": events, "admission_causes_nonexclusive": causes,
            "distributions_us": {k: stats(v) for k,v in delays.items()},
            "next_gap_over_70ms_within_5s_after_late_dispatch_us": stats(links)}


def analyse(path, spans):
    if not path.name.endswith("frames.csv"):
        raise ValueError("expected flight.frames.csv")
    with path.open(encoding="utf-8-sig", newline="") as src:
        last = None
        for line in src:
            if line.strip():
                last = line
        if not last or int(last.split(",")[1]) < spans[-1][1]:
            raise ValueError("selection extends past the session")
    rows = list(measured_frames(path, spans))
    durations = [int(x["gap_us"]) for x in rows]
    spikes = [int(x["end_us"]) for x in rows if int(x["gap_us"]) > 70000]
    elapsed = sum(b-a for a,b in spans)/1e6
    frame = stats(durations)
    return {"scope": "selected driving windows", "time_us": spans, "seconds": elapsed,
            "engine_intervals_us": frame, "gaps_per_159s": 159*len(spikes)/elapsed,
            "fg_codes": dict(Counter(x["fg"] for x in rows)),
            "peak_first_dispatch_per_frame_us": stats([int(x["dispatch_us"]) for x in rows]),
            "over_500ms_and_gap_over_70ms": sum(int(x["dispatch_us"]) > 500000 and
                                               int(x["gap_us"]) > 70000 for x in rows),
            "anticipation_active_frames": sum(int(x["extra"]) > 0 for x in rows),
            "overflow_frames": sum(int(x["overflow"]) > 0 for x in rows),
            "pool_mib": sorted(set(int(x["pool"]) for x in rows)),
            "events": details(path.with_name(path.name.replace("frames.csv","events.csv")), spans, spikes)}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("frames", type=Path)
    parser.add_argument("--rc1-video", action="store_true")
    parser.add_argument("--start-us", type=int)
    parser.add_argument("--drive", type=float, nargs=2, action="append", metavar=("FROM_S", "TO_S"))
    args = parser.parse_args()
    if args.rc1_video:
        if args.start_us is not None or args.drive:
            parser.error("reference has fixed windows")
        with args.frames.open("rb") as file:
            if hashlib.file_digest(file,"sha256").hexdigest() != BASELINE:
                parser.error("reference must be the original filmed RC1 trace")
        spans = windows(BASE_US, DRIVE)
    else:
        if args.start_us is None or not args.drive:
            parser.error("provide a new QPC anchor and the actual driving intervals")
        spans = windows(args.start_us, args.drive)
    print(json.dumps(analyse(args.frames, spans), indent=2))


if __name__ == "__main__":
    main()
