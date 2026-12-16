# Provenance

- The launcher backend and UI are MzzLabs code, evolved from the 0.6.x launcher.
- The F1 menu key names and Darner interface constants in `src-tauri/src/darner.rs`
  describe a public, file/argv based interface. The runtime itself is executed as
  a separate process; no Darner code is linked into the launcher.
- VI Mzz Engine is a separate GPL-3.0-or-later fork of Darner. Its own source and
  provenance are kept with the runtime, not embedded here.
- The bundled background (`ui/assets/background.jpg`) and MzzLabs logo
  (`ui/assets/logo.png`) are original MzzLabs assets restored from the 0.6.x
  launcher source. No Rockstar/GTA VI key art is bundled.
- The optional local cover/background are user-selected files stored under the
  launcher data root; they are not part of the source or the public release.
- The default runtime is downloaded from the signed GitHub manifest, not
  embedded in the launcher installer. Its GPL-3.0-or-later source and
  corresponding-source offer travel with the runtime distribution.
