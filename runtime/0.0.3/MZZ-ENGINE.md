# Stable MZZ 0.0.3

Integration of [Larp More Better 0.6.3](https://git.gtahub.st/larp-more-better/larp-more-better/releases/tag/v0.6.3), revision e605cbdbc8c0eeaef2b1f1047eb7ba71c81792c5. Upstream retains its authorship and license. The previous VODKA line remains in Git history. Mzz uses the original universal x64 renderer and adds a launcher contract, a scoped shadow override and two reference profiles. See LICENSE and the vendor notices for individual components.

## Reproduce the local package

Use Python 3.10+ and the original universal ZIP. For split downloads concatenate .001, .002 and .003 in order as raw bytes. The packaging script pins both upstream archives by SHA-256, checks the renderer, DLLs and override and refuses an existing output file.

    python mzz/package.py pack larp-more-better-v0.6.3-universal.zip Stable003.zip

Import the result with [VI Mzz Launcher](https://github.com/MzzLabs/VI-Mzz). The manifest selects bin/larp.exe and a verified renderer copy. Keep the vendor directory layout. No game, caches, personal configuration or saves are supplied. Do not mix DLLs across versions.

For a separate source build, download the [source archive](https://git.gtahub.st/larp-more-better/larp-more-better/archive/v0.6.3.zip). Restore the omitted compiled inputs and fonts before running Cargo.

    python mzz/package.py restore larp-more-better-v0.6.3-source.zip
    cargo +1.98.1 check --locked -p larp
    cargo +1.98.1 build --release --locked -p larp

A local build has its own identity. Do not assign the vendor checksum to it.

## Standalone PowerShell example

From a fresh extracted package, supply the title directory in $game. Use a separate data directory for testing. Run only one session at a time.

    $env:LARP_DATA_DIR = Join-Path $PWD 'test-data'
    $env:LARP_CACHE_DIR = Join-Path $PWD 'cache-v06'
    $env:LARP_DLSS_PATH = Join-Path $PWD 'bin\dlss'
    $env:LARP_FSR_PATH = Join-Path $PWD 'bin\fsr'
    $env:LARP_DLSS_PRESET = 'K'
    $env:LARP_PRELOAD_THREADS = '6'
    & '.\bin\larp.exe' run $game --execute --console series-s

The mzz INIs are references for native settings.ini in a fresh 7952987A data folder. Never overwrite live settings or saves. The baseline uses DLSS Balanced with FG off. The comparison changes only FSR frame generation to 2x. The nine local shadow overrides select Default wave mode for specific shaders. Residual artifacts and dense traffic stalls remain under investigation. No minimum FPS is guaranteed.
