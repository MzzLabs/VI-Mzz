# Third-party notices

Direct runtime/build dependencies of VI Mzz Launcher:

| Component | Licence |
|---|---|
| Tauri 2 / tauri-build | MIT OR Apache-2.0 |
| tauri-plugin-single-instance | MIT OR Apache-2.0 |
| serde / serde_json | MIT OR Apache-2.0 |
| sha2 / hex | MIT OR Apache-2.0 |
| rfd | MIT |
| windows-sys | MIT OR Apache-2.0 |
| zip | MIT |
| minisign-verify | MIT |
| semver | MIT OR Apache-2.0 |
| notify | MIT OR Apache-2.0 |
| aes / ctr / cipher | MIT OR Apache-2.0 |
| lz4_flex | MIT |

The complete transitive inventory must be generated before a public release with
`cargo about generate` or `cargo deny check licenses`; this file is a summary,
not a replacement for the generated texts. Apache-2.0 requires keeping the
licence text and any NOTICE supplied by the dependency.

## GTA VI trophy catalogue

The 55 trophy names, grades and requirements embedded in the launcher are
cross-referenced from [Save Garage](https://github.com/NotHGM/save-garage)
(Copyright (C) 2026 NotHGM, GPL-3.0-or-later), PSNProfiles and GamesRadar.
Only the catalogue data is embedded; no Save Garage code is linked or
redistributed. The launcher itself is GPL-3.0-or-later.

The optional `xbox-keys.json` used to decode the encrypted JSAV statistics is
supplied locally by the user and is never embedded in the repository, the
binary or the installer. The container layout and the local key-file format
follow Save Garage's public documentation; the launcher reads the game saves
only and never writes them.


## Community identifiers

Project avatars are attributed to their GitHub account owners (skuza-oss,
larpcity, Marvisak and 4lwayz). The Darner favicon comes from
[darner.app](https://darner.app/). The NVIDIA icon is from
[Simple Icons](https://simpleicons.org/) (CC0-1.0); NVIDIA is a trademark of
NVIDIA Corporation. The icons identify the respective sources and hardware.

The story journal uses mission order and record associations from Save Garage
(engine/missions.py, Copyright (C) 2026 NotHGM, GPL-3.0). The PS5 Pro graphics
values follow Vodka 0.8.1 (GPL-3.0), which credits Tequila and LMB.
