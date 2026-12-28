"""Run a controlled, process-local experiment. Never edit installed profiles."""
import argparse
import csv
import json
import os
from pathlib import Path
import subprocess
import sys
import uuid

from pacing import report, samples


def environment(parent, split, trace):
    return dict(parent, MZZ_TRIAL_ARM="split" if split else "baseline", LARP_FRAME_GENERATION="off", LARP_SENDPREP=str(int(split)),
                LARP_FLIGHT_RECORDER=str(trace))


def inspect(log, trace, split):
    with log.open(encoding="utf8", errors="replace") as stream:
        lines = list(stream)
    sha = json.loads(Path(__file__).with_name("VI Mzz Engine 005.json").read_text("utf8"))["sha256"]
    if not lines or "sha256=" + sha not in lines[0]:
        raise ValueError("unexpected renderer")
    flags = [s for s in lines if "(LARP_SENDPREP, default off)" in s]
    if len(flags) != 1 or "on=" + str(split).lower() not in flags[0]:
        raise ValueError("unverified SENDPREP setting")
    if not any("flight recorder: armed" in s and str(trace.resolve()).replace(chr(92), "/").lower()
               in s.replace(chr(92)*2, "/").replace(chr(92), "/").lower() for s in lines):
        raise ValueError("missing or unrelated flight trace")
    if any("frame generation: on" in s or "frame_generation=true" in s for s in lines):
        raise ValueError("FG changed")
    result = report(list(samples(lines, 3000)))
    if set(result) != {"off"}:
        raise ValueError("no verified high-draw FG-off sample")
    result["split_reports"] = sum("sendprep per frame:" in s for s in lines)
    with trace.open(encoding="utf8") as stream:
        result["sampled_hitches"] = hitches(stream)
    return result


def hitches(stream):
    seen = {}
    fields = None
    for row in csv.reader(stream):
        if not row or row[0].startswith("flight recorder dump"):
            continue
        if row[0] == "present_id":
            fields = row
            continue
        if not fields or len(row) != len(fields):
            raise ValueError("incomplete trace")
        item = dict(zip(fields, row))
        key = int(item["present_id"])
        if key in seen and seen[key] != item:
            raise ValueError("conflicting frames")
        seen[key] = item
    if not seen:
        raise ValueError("empty trace")
    dense = [r for r in seen.values() if int(r["draws"]) > 3000 and float(r["gap_ms"]) > 50]
    keys = ("present_id", "gap_ms", "pre_submit_ms", "max_submit_ms", "present_ms",
            "pso_ms", "tex_drain_ms", "bink_ms", "draws")
    return dict(unique_frames=len(seen), above50_dense=len(dense),
                worst=[{k: r[k] for k in keys} for r in
                       sorted(dense, key=lambda x: -float(x["gap_ms"]))[:10]])


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("arm", choices=("baseline", "split"))
    p.add_argument("path", type=Path, help="launcher exe or renderer.log for offline review")
    p.add_argument("--review", type=Path, help="corresponding flight trace")
    p.add_argument("--start", action="store_true")
    args = p.parse_args()
    split = args.arm == "split"
    if args.review and not args.start:
        print(json.dumps(inspect(args.path, args.review, split), indent=2))
    elif not args.review:
        exe = args.path.resolve(strict=True)
        if exe.name.lower() not in ("vi-mzz-launcher.exe", "vi mzz launcher.exe"):
            sys.exit("expected VI Mzz Launcher")
        trace = Path.cwd() / ("flight-" + args.arm + "-" + uuid.uuid4().hex + ".txt")
        env = environment(os.environ, split, trace)
        print({k: env[k] for k in ("MZZ_TRIAL_ARM",)})
        if args.start:
            subprocess.Popen([str(exe)], cwd=exe.parent, env=env)
    else:
        p.error("review and start are mutually exclusive")
