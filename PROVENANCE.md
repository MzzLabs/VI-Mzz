# Provenance

- The launcher backend and UI are MzzLabs code, evolved from the 0.6.x launcher.
- The F1 menu key names and Darner interface constants in `src-tauri/src/darner.rs`
  describe a public, file/argv based interface. The runtime itself is executed as
  a separate process; no Darner code is linked into the launcher.
- VI Mzz Engine is a separate GPL-3.0-or-later, independent continuation of the
  **VODKA 0.9.2** code, maintained by MzzLabs. Its larp/VIctory/Darner and
  VODKA contributor provenance is kept with the runtime, not embedded here.
- The bundled background (`ui/assets/background.jpg`) and MzzLabs logo
  (`ui/assets/logo.png`) are original MzzLabs assets restored from the 0.6.x
  launcher source.
- The optional local cover/background are user-selected files stored under the
  launcher data root; they are not part of the application source assets.
- Documentation images under `docs/assets/launcher` were captured on launcher
  1.1.69 and cropped to exclude personal paths, PIDs, save slots and progress.
  They can display game or edition artwork shown by the local interface. Those
  marks belong to their owners; no affiliation is claimed. Full uncropped
  captures are not published.
- Runtimes are distributed separately and are not embedded in the launcher
  installer. At this revision `updates/runtimes.json` is empty; manual import
  and automatic catalogue installation are different operations.
- Embedded trophy card assets contain no user save. Catalogue and data-source
  attributions are listed in `THIRD-PARTY-NOTICES.md`.
