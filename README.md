# VI Mzz Launcher 1.1.42

Windows x64 launcher for managing installed runtimes and graphics profiles. The user supplies the game installation. Download the installer from the private GitHub Releases page using your GitHub account.

## First launch

1. Install the launcher. Select your game directory in the setup screen.
2. Open **Runtimes** and import a verified compatible runtime archive. See the [separate Mzz Engine release](https://github.com/MzzLabs/Mzz-Engine/releases) for the standalone executable and component setup. Install the required runtime components before starting the game.
3. Choose a runtime and profile from the launcher. **Settings → Display** can duplicate profiles and configure output resolution, upscaling method and render scale. The displayed internal resolution is an estimate. F10 continues to read and save the native settings for the selected profile.
4. A shared graphics profile is validated against the renderer it was exported from. Update both installations to the same runtime revision before importing that profile.

During the private release period, install launcher updates from GitHub Releases and use archive import for runtime updates. The signed update channel needs its own distribution setup to work with private downloads.

## Build and verification

Install Rust, Visual Studio Build Tools with the C++ x64 workload, Windows SDK, Node.js and WebView2. Build from the repository root:

```powershell
cargo test --release --locked --manifest-path src-tauri/Cargo.toml
npx --yes @tauri-apps/cli@2 build --ci --bundles nsis -- --locked
```

The Windows workflow tests and builds the NSIS installer. See the release for its SHA-256. The launcher source and licenses ship separately from the runtime and game data.

## Licence and assets

GPL-3.0-or-later. See LICENSE, NOTICE, PROVENANCE.md and THIRD-PARTY-NOTICES.md. This distribution uses the Mzz cover fallback and supports optional local edition artwork.
