# Version policy — public generation vs technical package

The launcher has two version numbers, on purpose.

| Role | Value | Used by |
|---|---|---|
| Public generation | **1.0.0** | interface, release title, user communication |
| Technical package | **1.1.0** | `Cargo.toml`, `tauri.conf.json`, updater semver, NSIS |
| Git tag | `launcher-v1.1.0` | GitHub release only; no old tag is reused |

## Why

The installed 1.0.4 updater refuses a candidate whose semver is lower than its
own (`version_gt`). Publishing the public reset as package `1.0.0` would make the
new generation older than 1.0.4 and the anti-downgrade protection would reject
it. Keeping the technical package at `1.1.0` lets the existing 1.0.4 installation
receive the new generation normally, while the interface and the release title
show **VI Mzz Launcher 1.0.0**.

## Rules

1. The public generation is displayed by `PUBLIC_VERSION` (`1.0.0`).
2. The technical package is the only source of truth for the updater.
3. The technical version only increases. Never lower it, never reuse a tag.
4. Future public `1.0.x` releases use technical `1.1.x`; a future public
   generation `1.1.0` uses technical `1.2.0` or higher.
5. Tags and releases from the historical 0.x / 1.0.0–1.0.4 cycle stay untouched.
6. A release is signed twice: the manifest (`launcher-stable.json.sig`) and the
   installer asset (minisign signature inside the manifest).

## Historical cycle

`docs/ARCHIVE-HISTORY.md` lists the preserved tags and reports. Nothing is
rewritten or deleted; the new generation is additive.
