"""Summarize complete Vice 3.0 reporting windows without treating absent counters as zeros."""
import argparse
import csv
import datetime
import json
import re
from collections import defaultdict
from pathlib import Path


def summarize(path, start=None, end=None):
    rows = []
    missing = defaultdict(int)
    stats = defaultdict(list)
    kinds = {"Mzz Vice engine intervals": "frames", "Mzz DirectStorage queue wait": "dispatch",
             "Mzz DirectStorage service": "service", "Mzz Vice 3.0 RC1 submission": "memory"}
    def inside(t):
        return (start is None or t >= start) and (end is None or t < end)
    with path.open(encoding="utf-8", errors="replace") as log:
        for i, line in enumerate(log, 1):
            if "mzz_stream" not in line:
                continue
            kind = next((v for k, v in kinds.items() if k in line), None)
            if not kind:
                continue
            line = re.sub(r"\x1b\[[\d;]*m", "", line)
            try:
                stamp = line.split()[0]
                t = datetime.datetime.fromisoformat(stamp.replace("Z", "+00:00")).timestamp()
            except (ValueError, IndexError):
                missing["timestamp"] += 1
                continue
            if not inside(t):
                continue
            fields = {k: int(v) for k, v in re.findall(r"\b(\w+)=(\d+)\b", line)}
            for layer, block in re.findall(r"\b(file|inflate|unpack|land|store)=\[([\d, ]+)\]", line):
                values = [int(x) for x in block.split(",")]
                if len(values) == 4:
                    fields.update({layer+"_"+key: n for key, n in zip(("calls","total_us","max_us","ge70"), values)})
            for k, v in fields.items():
                stats[kind+"."+k].append(v)
            rows.append(dict(utc=stamp, line=i, kind=kind, **fields))
    system = path.with_suffix(".system.csv")
    if system.is_file():
        with system.open(encoding="utf-8", newline="") as src:
            session = None
            previous = None
            for sample in csv.DictReader(src):
                try:
                    k = sample["kind"]
                    n = float(sample["value"])
                    if k == "utc_us":
                        session = n / 1e6
                        if previous is not None and session-previous > 2.5 and inside(session):
                            missing["system_gap_gt2.5s"] += 1
                        previous = session
                    if session is not None and inside(session):
                        stats["system."+k].append(n)
                except (KeyError, ValueError, TypeError):
                    missing["csv_row"] += 1
    counts = {k: sum(r["kind"] == k for r in rows) for k in kinds.values()}
    for key in ("frames.frames","frames.gt70","frames.gt100","frames.gt250","frames.gt500",
                "dispatch.reads","dispatch.ge70","dispatch.ge500","service.failed"):
        skipped = counts[key.split(".")[0]] - len(stats.get(key, []))
        if skipped:
            missing[key] = skipped
    def aggregate(key, func=sum):
        return func(stats[key]) if stats.get(key) and key not in missing else None
    return dict(windows=counts, issues=dict(missing),
                intervals={k: aggregate("frames."+k) for k in ("frames","gt70","gt100","gt250","gt500")},
                reads={k: aggregate("dispatch."+k) for k in ("reads","ge70","ge250","ge500","staging_blocks")},
                failures=aggregate("service.failed"),
                worst_dispatch_us=aggregate("dispatch.max_dispatch_us",max),
                free_ram_min_mib=aggregate("memory.free_ram_mib",min),
                system_samples=len(stats.get("system.utc_us", [])),
                system_min_available_mib=aggregate("system.available_mib",min),
                peak_pages_in_sec=aggregate("system.pages_in_sec",max),
                gpu_engine_peak_pct={k:aggregate("system."+k,max) for k in ("3d","compute","copy")},
                worst_window_p999_us=aggregate("frames.p999_us",max),
                note="Window end times in UTC. Null means unavailable. Engine intervals differ from displayed frames. Dispatch excludes storage service.",
                timeline=rows)


if __name__ == "__main__":
    def timestamp(value):
        date = datetime.datetime.fromisoformat(value.replace("Z", "+00:00"))
        if date.tzinfo is None:
            raise argparse.ArgumentTypeError("Supply UTC or an explicit timezone offset")
        return date.timestamp()
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log",type=Path)
    parser.add_argument("--start",type=timestamp)
    parser.add_argument("--end",type=timestamp)
    parser.add_argument("--timeline",action="store_true")
    args = parser.parse_args()
    result = summarize(args.log,args.start,args.end)
    if not args.timeline:
        del result["timeline"]
    print(json.dumps(result,indent=2,allow_nan=False))
