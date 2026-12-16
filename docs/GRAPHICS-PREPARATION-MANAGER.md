# Graphics Preparation Manager — audit and v1 contract

Status: design accepted for incremental integration. No duplicate manager is shipped yet.

## 1. Audit of the current path

The runtime already owns the real work:

- `darner preload` / `darner warm` translate shaders, make host pipelines and append the
  persistent library.
- The cache identity is the translator (`e0649994…`), the runtime contract and the adapter
  folder (`hardware-10de-2504-…`).
- `preparation.json` is a receipt written by the launcher's preload job. It became stale
  and made the home screen claim 100 % for a cache with zero prepared pipelines. That
  receipt was archived and is not trusted any more.

The launcher currently keeps its own `PreloadStatus` parser and progress text. This is the
duplication to remove. The runtime and the direct `VI Mzz Engine.exe` shortcut have no
shared preparation status outside their log.

## 2. Target: one native manager, two callers

```
VI Mzz Engine.exe prepare --mode used|all|resume|rebuild --json
        │
        ├─ writer lock (one preparation per cache)
        ├─ shader translate / pipeline warm workers
        ├─ append-only library + known-shaders/known-pipelines
        └─ status-v1.json (atomic) + status-v1.jsonl (journal)

launcher ──spawn──> same command, same DARNER_HOME/CACHE_DIR
direct shortcut ──> same command, native progress window
```

The manager is a Rust module of the runtime, not a second launcher implementation.
The launcher only starts it, reads the status contract, and displays it. It never parses
scanner output to invent progress.

### v1 status contract

Path: `<cache-root>/preparation-v1.json`, atomically replaced after each phase.
Journal: `<cache-root>/preparation-v1.jsonl`, append-only.

Required fields:

```json
{
  "schema": 1,
  "runtime_sha": "…",
  "translator": "e0649994…",
  "cache_sha": "d09d94…",
  "mode": "used|all|resume|rebuild",
  "phase": "idle|scan|translate|pipelines|final",
  "state": "idle|running|done|failed|cancelled",
  "started_unix": 0,
  "updated_unix": 0,
  "elapsed_s": 0,
  "shaders": {"known": 0, "translated": 0, "refused": 0},
  "recipes": {"known": 0, "compatible": 0, "selected": 0},
  "pipelines": {"made": 0, "loaded": 0, "waiting": 0, "failed": 0},
  "library": {"ready": 0, "total": 0, "bytes": 0},
  "coverage": {"num": 0, "den": 0, "label": "partial|complete|unknown"},
  "message": "human readable, current step only",
  "last_error": null
}
```

Rules:

- `coverage` is a ratio with an explicit denominator, never a bare 100 %.
- `pipelines.made` is not `recipes.known`.
- A completed translation is not a completed pipeline.
- A missing/incompatible cache is `state=idle`, `phase=idle`, not 100 %.
- The status file is written only by the manager; the launcher is read-only.
- The manager takes an exclusive lock keyed by the cache directory; a second process
  waits or exits with `state=running` and a PID, never writes concurrently.

### Process and locking

- `prepare` acquires `<cache-root>/.preparation.lock` with PID + start time.
- It starts bounded workers (`DARNER_PRELOAD_JOBS`, default 2–5) and appends the pipeline
  library at checkpoints, not only at exit.
- SIGINT/WM_CLOSE stops taking new items, lets current PSOs finish, writes `cancelled`,
  then releases the lock.
- A killed process leaves a stale lock; the next run validates PID/start time and
  recovers the append-only library tail before continuing.

### Native UI

A small Win32 window owned by `VI Mzz Engine.exe` (not a second WebView):

- 480×260, dark navy, gold accent, no rectangular backdrop.
- phase line, determinate bar only when a denominator exists, indeterminate otherwise.
- counters: shaders translated/refused, recipes selected, PSOs made/loaded.
- buttons: Pause, Stop, Continue, Play now.
- It can be shown before the title's profile selector when a direct launch finds
  `state=running|idle` and an incomplete cache.
- The launcher opens the same status; it does not create a parallel window.

### Launcher integration sequence

1. Runtime exposes `prepare --json` and writes `preparation-v1.json` (safe, cache-compatible).
2. Launcher replaces its `PreloadStatus` parser with a read of that file.
3. Launcher's Détails panel becomes a read-only view of the contract.
4. Native pre-game window is added to the runtime.
5. JOUER gate becomes: complete cache → play; incomplete → native choice
   “Préparer et jouer” / “Jouer maintenant”. The same rule is used by the shortcut.

## 3. Cache and migration rules

- Translator change invalidates the host library. Never hide that with a fake hit.
- A new manager version must keep the same translator or explicitly create a new cache
  generation and preserve the old one for rollback.
- Append-only indexes are repaired at the tail, never rewritten wholesale.
- Active paths remain on C:. D: is only for archives, never for active status/lock/log.
- No original Rockstar file is written by the manager.

## 4. Acceptance evidence for v1

- Same status read by launcher and direct launch.
- One writer lock proven with two concurrent starts.
- Kill test: library tail repaired, status `cancelled`, next run resumes.
- Coverage shows numerator/denominator; no 100 % without `library.ready == library.total`
  and `pipelines.failed == 0`.
- Launcher UI does not block while the manager runs.
- No increase in idle CPU/RAM when nothing is preparing.
