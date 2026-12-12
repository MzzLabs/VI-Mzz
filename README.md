# VI Mzz

Windows launcher and runtime for **Grand Theft Auto VI** (Xbox Series build), by MzzLabs.

VI Mzz runs the title natively on Windows from files the user already owns. This repository
ships no game content: no assets, no executables, no keys.

## Status

Personal project. This repository holds the project README only; no source or binaries are
published here at the moment.

## Launcher

VI Mzz Launcher is a Tauri / WebView2 application.

- Detects the user's own game installation and never modifies the game folder.
- Launches the runtime from a single **Stable** profile: Series S, 1920x1080 output,
  DLSS Quality, frame generation off, Reflex boost.
- Lets the player pick the monitor the game opens on.
- Creates the desktop shortcut with the game icon and keeps it valid across runtime updates.

Current build: public 1.0.6, technical 1.1.6.

## Runtime

The runtime is built on LarpCity v1.3.1-rc.1 (commit `5d4fcd9`), GPL-3.0-or-later, with Mzz
changes: F1 opens the settings menu, F3 the performance panel, French and English hints. The
executable keeps the upstream name `larp.exe` so the NVIDIA shader-heap profile and the
shortcuts stay valid across updates.

## Requirements

- Windows 10 or 11, x64.
- An NVIDIA GPU with a recent driver.
- The user's own copy of the game.
- The launcher does not download game content.

## Credits and licences

- Runtime base: [LarpCity](https://github.com/larpcity/larp), GPL-3.0-or-later. Its licence
  and notices apply to the runtime.
- Launcher: MzzLabs.
- Grand Theft Auto VI is a trademark of its respective owner. This project is not affiliated
  with or endorsed by Rockstar Games or Take-Two Interactive.
