"""MZZvice 2.3 RC1. Analyse a closed flight.frames.csv, never a periodic ring dump."""
import argparse
import collections
import csv
import json
import math
import re
from pathlib import Path


def renderer_events(lines):
    # These are observed setup events, not assumptions about what the player did.
    events = []
    for line in lines:
        if "options set:" in line:
            settings = dict(re.findall(r"(frame_generation|upscaler_mode|upscaler|reflex)=([^,\n]+)", line))
            if settings:
                events.append({"startup": settings})
        elif "Frame Generation switched" in line and 'result="ok"' in line:
            m = re.search(r"on=(true|false) times=(\d+)", line)
            if m:
                events.append({"utc": line.split()[0], "fg": m[2]+"x" if m[1]=="true" else "off"})
        elif " set up setup=" in line and "Streamline: DLSS" in line:
            m = re.search(r"Streamline: (DLSS .*?) set up .*?render=\[(\d+), (\d+)\]", line)
            if m:
                events.append({"utc": line.split()[0], "upscaler": m[1], "pixels": [int(m[2]), int(m[3])]})
    return events


def analyse(lines, start=None, end=None, native=False):
    if (start is None) != (end is None) or (start is not None and end < start):
        raise ValueError("use both bounds of the measured interval")
    reader = csv.DictReader(lines)
    if not reader.fieldnames or len(reader.fieldnames) != 30 or "lost" not in reader.fieldnames:
        raise ValueError("expected RC1 continuous stream, not the sampled ring")
    durations = []
    transitions = []
    peaks = collections.Counter()
    histogram = collections.Counter()
    previous = None
    worst = []
    lost = 0
    holes = 0
    overflow = 0
    for raw in reader:
        if None in raw or None in raw.values():
            raise ValueError("partial frame or mixed format")
        row = {k:int(v) for k,v in raw.items()}
        i, us, fg = row["present_id"], row["gap_us"], row["fg"]
        if start is not None and not start <= i <= end:
            continue
        if us <= 0 or (previous is not None and i <= previous):
            raise ValueError("duplicate, invalid or unordered data")
        if previous is not None:
            holes += i - previous - 1
        previous = i
        lost = max(lost, row["lost"])
        overflow += int(row["overflow"] > 0)
        state = (fg & 3, 1 + ((fg >> 4) & 15) if fg & 4 else 0)
        if not transitions or transitions[-1]["state"] != state:
            transitions.append({"id":i, "state":state})
        durations.append(us)
        histogram[next((str(v) for v in (33,50,67,100,250,1000) if us <= v*1000),">1000")] += 1
        for key in ("dispatch_us","device_us","flush_us","queue_peak_us","ds_wait_us","pso_us","pool","camera","mip_published","mip_failed","retries","refused","step","extra"):
            peaks[key] = max(peaks[key], row[key])
        if us >= 100000:
            worst.append(row)
            worst.sort(key=lambda r:r["gap_us"], reverse=True)
            del worst[10:]
    n = len(durations)
    if not n:
        raise ValueError("no samples in range")
    if start is not None:
        holes = end-start+1-n
    seconds = sum(durations) / 1e6
    ordered = sorted(durations)
    count = math.ceil(n/100)
    complete = not lost and not holes and start is not None
    # Active FG can pause on still frames. Require an explicit FG-off run.
    qualify = native and complete and n >= 100 and not any(t["state"][1] for t in transitions)
    return dict(intervals=n, interval_seconds=round(seconds,3), missing=holes, lost=lost,
                incomplete_device_age_samples=overflow, transitions=transitions, hist_upper_ms=histogram,
                frame_p99_ms=ordered[math.ceil(.99*n)-1]/1000,
                native_low_1pct_fps=round(count*1e6/sum(ordered[-count:]),3) if qualify else None,
                pauses={str(ms):dict(count=sum(t>ms*1000 for t in durations),
                            per_minute=round(60*sum(t>ms*1000 for t in durations)/seconds,3) if complete else None)
                        for ms in (100,250,1000)}, max_values=peaks, worst=worst)


if __name__=="__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("frames",type=Path)
    ap.add_argument("--renderer",type=Path)
    ap.add_argument("--first",type=int)
    ap.add_argument("--last",type=int)
    ap.add_argument("--fg-off-confirmed",action="store_true")
    args = ap.parse_args()
    with args.frames.open(encoding="utf-8-sig") as src:
        results=analyse(src,args.first,args.last,args.fg_off_confirmed)
    if args.renderer:
        with args.renderer.open(encoding="utf-8",errors="replace") as src:
            results["renderer_events"]=renderer_events(src)
    print(json.dumps(results,indent=2))
