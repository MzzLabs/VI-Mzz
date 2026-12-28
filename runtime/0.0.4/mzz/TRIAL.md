# 0.0.4 experiment — submission overlap

This branch uses the verified 0.0.3 binary. No new renderer build or persistent settings. Python 3.10+.

    python -m unittest discover -s mzz -p test_pacing.py
    python mzz/pacing.py renderer.log
    python mzz/trial.py baseline "path/to/vi-mzz-launcher.exe"
    python mzz/trial.py split "path/to/vi-mzz-launcher.exe"

Dry run by default. From a separate local results directory, use absolute script paths and add --start only for a controlled run with launcher and title already closed. Keep FG off in the profile and throughout play. Start the game manually. The launcher can override inherited variables. Reject sessions without matching flags and a matching new trace. Never commit traces. After normal exit:

    python mzz/trial.py baseline renderer.log --review flight-baseline-UUID.txt

Replace baseline with split and supply its own files for the comparison. Run baseline first. Only try split if submission work is material. SENDPREP overlaps CPU command preparation and GPU execution on eligible lists. Existing dependency, readback and memory safety checks stay intact. Check nonzero splits in the renderer log. A split report alone does not establish that work was split. No effect is expected before the first submission. If delays precede that point, investigate simulation, texture queue and worker wakeups instead. Return to the regular launcher after exiting both processes.

## Evidence contract

Match renderer hash, camera, mission, weather, crowd, traffic, texture quality, graphics profile, worker count and cache warmth. Repeat the same route A/B/B/A. Keep menu and loading times separate. Check visual continuity and input response. Hold DLSS Balanced, 1080p, 30 cap and high reflections fixed. Subsequent independent test only if GPU waits dominate: vary reflection quality alone, revert unless visual parity is acceptable. Keep FSR 2x separate.

The default >3000 draws filter selects busy windows, not scenes. Window medians are not 1% lows. Rates use consecutive telemetry deltas normalized by present count. Texture events are not disk reads. The host GPU field is a wait. The recorder samples up to 64 frames with a two-second cooldown. Overlaps are deduplicated. Do not extrapolate a whole-session percentile from triggered frames. Use a continuous frame trace for qualification. Aim for 50 ms p99 or less without FG and compare stalls over 100/250/1000 ms, missed input, texture delays and shadow artifacts. Reject regressions or inconclusive results.
