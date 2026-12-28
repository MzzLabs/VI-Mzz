"""Summarize common host reports, with no paths, dates or player data in the output.

Read a Continued 1.1.3 or Vice 3.0 RC1 log. Windows are selected by their
reported end minus the sum of present intervals. Maxima are rounded in the
source log. This is a comparison of sessions, not a paired benchmark.
"""
import argparse
import datetime
import json
from pathlib import Path
import re
import statistics

ANSI = re.compile(r"\x1b\[[\d;]*m")
PRESENTS = re.compile(
    r"times between presents over (\d+) frames: .*?median ([\d.]+), "
    r"95th percentile ([\d.]+), 99th ([\d.]+), longest ([\d.]+); "
    r".*?total interval (\d+) us"
)


def summarize(rows):
    if not rows:
        return None
    frames = sum(r[0] for r in rows)
    seconds = sum(r[5] for r in rows) / 1e6
    maxima = [r[4] for r in rows]
    return {
        "windows": len(rows),
        "seconds": round(seconds, 3),
        "engine_intervals": frames,
        "engine_fps": round(frames / seconds, 2),
        "median_of_window_medians_ms": round(statistics.median(r[1] for r in rows), 2),
        "median_of_window_p95_ms": round(statistics.median(r[2] for r in rows), 2),
        "median_of_window_p99_ms": round(statistics.median(r[3] for r in rows), 2),
        "max_ms": max(maxima),
        "windows_above_ms": {
            str(t): sum(value > t for value in maxima) for t in (70, 100, 250, 500)
        },
    }


def compare(path):
    rr = None
    records = []
    fg_changes = 0
    with path.open(encoding="utf-8", errors="replace") as stream:
        for line in stream:
            if "menu: frame_generation " in line:
                fg_changes += 1
            if "times between presents" not in line and "DLSS: feature made" not in line:
                continue
            line = ANSI.sub("", line)
            end = datetime.datetime.fromisoformat(line.split()[0].replace("Z", "+00:00"))
            if end.tzinfo is None:
                raise ValueError("Missing timezone")
            if "DLSS: feature made" in line:
                if rr is None and "ray_reconstruction=true" in line:
                    rr = end
                continue
            match = PRESENTS.search(line)
            if not match:
                raise ValueError("Unexpected presents format")
            n, median, p95, p99, longest, us = match.groups()
            if int(us) <= 0 or int(n) <= 0:
                raise ValueError("Empty reporting window")
            row = (int(n), float(median), float(p95), float(p99), float(longest), int(us))
            records.append((end, row))
    if not records:
        raise ValueError("No complete reporting windows")
    settled, first_eight = [], []
    if rr is not None:
        for end, row in records:
            elapsed = (end - rr).total_seconds()
            if elapsed - row[5] / 1e6 >= 60:
                settled.append(row)
                if elapsed <= 540:
                    first_eight.append(row)
    return {
        "frame_generation_menu_changes": fg_changes,
        "all": summarize([row for _, row in records]),
        "after_rr_plus_60s": summarize(settled),
        "rr_plus_60_to_540s": summarize(first_eight),
    }


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("logs", nargs="+", type=Path, help="logs in the desired comparison order")
    args = cli.parse_args()
    print(json.dumps([compare(log) for log in args.logs], allow_nan=False, indent=2))
