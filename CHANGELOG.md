# 2.1.9 · Sources de développement

- Ajout de Mzz Vice 3.0 RC1 et maintien de la prise en charge de Continued 1.1.3. Les deux moteurs partagent un format de cache, avec des preuves de session distinctes.
- Sélection automatique de la partie la plus récente sur Continued, priorité aux copies choisies et détection des modules locaux.
- Mesures système horodatées et outil d’analyse des retards de lecture. [Guide du moteur](docs/runtime/3.0-rc1.md).
- [Retour de conduite sur RTX 3060](docs/runtime/3.0-rc1-conduite.md) et outil de comparaison des intervalles communs aux journaux de Continued 1.1.3 et de Mzz Vice 3.0 RC1.

# 2.1.8 · Sources de développement

- Lancement direct de Vodka Continued 1.1.3, préparation native, profils F10, suivi des deux demandes de packs et lecture de la progression. [Guide Continued](docs/vodka-continued.md).

# 2.1.7 · qualification locale

- Identification de MZZvice 2.3 RC2 et maintien de la compatibilité avec la RC1.
- Ajout des modes Distribution seule et Témoin RC1 au profil Stable.
- Échantillonnage Windows depuis le launcher et synthèse des journaux après la partie. [Guide local](docs/vice-2.3-rc2.md).

# 2.1.6 · qualification locale

- MZZvice 2.3 RC1 est identifié par la version et les empreintes des deux exécutables. La 2.2 reste disponible pour un retour arrière.
- Les paramètres avancés distinguent le plafond demandé, le budget mesuré au démarrage et le dernier état de génération observé par le moteur.
- Les essais des ombres locales en Low ou Medium utilisent une copie. Les préférences graphiques au lancement sont conservées dans le reçu de session pour les contrôles ultérieurs.

# 2.1.5

- Le profil Stable relit les réglages enregistrés par LMB, dont le multiplicateur de génération d’images. Un ×2 enregistré dans F10 remplace ainsi un ancien ×3 au prochain lancement.
- La page **Paramètres → Avancé** sépare les paramètres demandés des derniers relevés disponibles. Elle propose un test des ombres RT locales sur une copie de la configuration.
- Les options de streaming adaptatif sont réservées à la bibliothèque MZZvice 2.3 identifiée. Les installations 2.1 et 2.2 restent utilisables. La mise à jour conserve le moteur, les sauvegardes et les caches en place.
- Les performances en conduite et la qualité des ombres restent à vérifier en jeu. [Guide des réglages](https://github.com/MzzLabs/VI-Mzz/blob/main/docs/vice-2.3.md).

# 2.1.4

- Reconnaît le runtime local MZZvice 2.2 et maintient la compatibilité avec la 2.1.
- Sépare les confirmations de packs par bibliothèque. La première session 2.2 doit produire ses propres réponses.
- Ne change ni les paramètres graphiques, ni le choix de partie. Le hotfix LMB est une mise à jour distincte du runtime local.

# 2.1.3

Même fonctionnement que la 2.1.2. Seuls le numéro et les notes changent pour vérifier la distribution par le canal stable. Le runtime reste en 2.1.

# 2.1.2

- Raccourci Windows et bouton Jouer synchronisés sur la sélection enregistrée.
- MZZvice 2.1 sur LMB 0.9.0, partie principale ou copie indépendante, conservation du cache et des préférences.
- Choix de la sortie vidéo et contrôle temporaire de la fenêtre native au démarrage.
- Profil NVIDIA commun pour les moteurs vérifiés, avec conservation des associations existantes.
- Contrôles hors jeu du canal stable et des signatures. Aucun changement de rendu du moteur.

# 2.0.0

- Prépare Mzz Vice 2.0 sur Larp More Better 0.8.1 : famille larp, profil LARP natif (LARP_DATA_DIR/LARP_CACHE_DIR) et surcouche lmb.toml alignée sur le profil sans écraser les clés inconnues.
- Lit les 54 drapeaux de récompenses de profil et attribue les 13 trophées dont la correspondance est prouvée ; les 41 autres restent explicitement non résolus, sans faux succès.
- Aucune modification du moteur Larp More Better ; validation en jeu manuelle.

# 1.1.69

- Publication de branche limitée aux sources, documentation et assets ; aucune release 1.1.69 et manifeste public conservé en 1.1.56.
- Ajoute les trophées Vice 1.1 liés aux versions de sauvegarde commitées, avec reçus bornés et preview explicite Ctrl+Maj+F8.
- Permet de choisir ou restaurer un dossier Data externe validé, sans fusionner les sauvegardes.
- Épingles le runtime Vice 1.1 vérifié hors jeu. Installer ce launcher avant le moteur 1.1 ; la validation en jeu reste manuelle.

# 1.1.56

- Synchronise l’écran de lancement avec le choix effectué dans Mzz Tequila v0.5.1 Lite 1 R2.

# 1.1.55

- Sélecteur de profil compact sur l’accueil.
- Paramètres adaptés à la largeur disponible.
- Proposition et installation des mises à jour signées depuis l’écran de démarrage.

# 1.1.54

- Accueil Mzz rééquilibré et raccourci GTA VI dans la barre latérale.
- Journal de missions en lecture seule et paramètres de démarrage Series S, Series X et PS5 Pro pour Vodka.
- Fenêtre par défaut agrandie et défilement aligné.

# Changelog

## 1.0.17 (technical package 1.1.17) — Retrait de la section Mods
- The Mods category is gone from the sidebar, with its placeholder page, and the
  Settings panel added in 1.0.16 is removed along with the `mods_enabled` setting
  and its `LARP_NO_MODS` launch switch.
- The runtime's `bin\mods` folder was archived and deleted: the game launches with
  no mod loader, as before the ViceHook/Menyoo test.

## 1.0.16 (technical package 1.1.16) — Interrupteur Mods
- New Settings toggle “Charger les mods du runtime”: on, the runtime's `mods`
  folder is loaded; off, the game starts with `LARP_NO_MODS=1`, the runtime's own
  switch, so ViceHook, Menyoo and anything else in that folder stay on disk but
  are not loaded. Takes effect at the next launch; nothing is deleted.
- `mods_enabled` is a launcher setting ("1"/"0"), read back from `settings.json`
  and shown as a switch in the Settings page.

## 1.0.15 (technical package 1.1.15) — Fenêtre sur l'écran choisi
- `monitors::place_game_window` used to move the game's first window once and
  stop, while VODKA builds its borderless window seconds later on whichever
  display it likes. It now re-applies the move for up to 90 s, and stops once
  the window sits on the display the profile names.

## 1.0.14 (technical package 1.1.14) — Profil Series X retiré
- The factory Series X profile is gone: it was never launched, and keeping two
  profiles forced a choice that no longer exists. `profiles.rs` ships `stable`
  only, `ui/app.js` no longer labels it, and the user copy is deleted from the
  profile folder (archived first).
- `profiles::ensure` therefore stops recreating `stable-x.json` at every start.

## 1.0.12 (technical package 1.1.12) — Compilation des pipelines accélérée
- The Stable profile now sets `LARP_IN_WORLD_PIPELINE_WORKERS` (6 instead of
  VODKA's default of 2 on a 6C/12T CPU) and `LARP_NV_COMPILER_PRIO` (0, normal,
  instead of below normal). Both only change how many pipelines compile at once
  while the title is in world, which is what left the first session frozen in
  `PipelineMake` for minutes; nothing else in the launch contract changes.
- `LARP_THROTTLE_NV_COMPILER`, `LARP_WAIT_PIPELINES` and `LARP_QUAD_VARIANT_WAIT`
  stay off: VODKA's own code documents them as stall sources.
- The two values are profile fields, so they are read back from
  `profiles/stable.json` and survive a restart.

## 1.0.11 (technical package 1.1.11) — Runtime VODKA 0.5.5
- The launcher now drives the VODKA runtime (`skuza-oss/vodka` 0.5.5, build
  `8c65543e1b02-20261211050223`) as well as the LarpCity build: same `run
  <exe> --execute --console <console>` contract, same `LARP_*` names, same
  `data/7952987A` layout and the same single save.
- The runtime kind is read from the package (`vodka-launcher.exe` and
  `scripts/get-runtimes.ps1` mark VODKA; no version resource exists in either
  binary), never from the file name, so the stable `Grand Theft Auto VI.exe`
  copy keeps shortcuts, the NVIDIA profile and the task manager unchanged.
- VODKA receives its own switches: `LARP_SHADER_REPLACE`, `LARP_RT`,
  `LARP_SUBRENDER_WORKERS`, `LARP_LAZY_PIPELINES`, `LARP_DSTORAGE_CACHE_GB`,
  `LARP_STREAMLINE_DIR`, `LARP_HIDE_PIPELINE_BANNER`, `LARP_NO_TEARING`,
  `LARP_DS_HAPTICS`, and `LARP_MFG_UNLOCKER` only when the unlocker is
  installed. The Mzz-only `LARP_HOLD_MAX_S`, `LARP_PHASE_WAIT_MAX_S` and
  `LARP_PRELOAD_THREADS` are never sent to it.
- Runtimes can be parked instead of deleted: `set_runtime_disabled` keeps the
  files, keeps the entry on the Runtimes page with a “Désactivé” badge and a
  Réactiver button, drops it from the runtime selector, and refuses both
  selection and launch while it is parked. A form save never resurrects a
  parked runtime.
- `profiles/stable.json` gains optional VODKA fields (`rt`, `subrender_workers`,
  `lazy_pipelines`, `dstorage_cache_gb`, `vsync`, `hide_pipeline_banner`,
  `ds_haptics`, `overlay_theme`, `mfg_unlocker`) and `#[serde(default)]`, so a
  profile written by 1.0.10 still loads unchanged.
- `larp::prepare_args` records the `prepare-shaders <game dir> --pipelines`
  command for the preparation page; VODKA also compiles on first launch.

## 1.0.10 (technical package 1.1.10) — Succès, statistiques et complétion
- The Succès page keeps its existing layout and cover art; the interior title
  remains “Collection de trophées”.
- A read-only JSAV reader (AES-256-CTR + LZ4, local key file, never bundled)
  now exposes the game's play time, story percentage, overall 100% completion,
  chapter/mission, 35-line completion checklist and 54 profile awards.
- Four independent figures are shown: play time, story progress, global
  completion and the current chapter/mission. Save timestamps in the selector
  now include the hour and minute.
- Locked trophies are distinguished from unverifiable ones; measurable side
  trophies show their real counters and progress bars.
- The collapsible “Complétion du jeu” section lists the 35 objectives, their
  counters/percentages and their weight in the overall figure.
- The Platinum requires all other trophies and the 100% completion trophy.
- 95 Rust tests pass, 1 ignored. The real save is read read-only and its
  SHA-256 is unchanged.

## 1.0.9 (technical package 1.1.9) — mise en page Trophées
- The History column wraps instead of overflowing; the header and grade
  counters keep their width at 1200×701.
- An obtained secret trophy no longer shows the "Secret révélé" tag.
- 1.1.9 is the delivered launcher; 1.1.8 was the working intermediate.
- 92 Rust tests pass, 1 ignored.

## 1.0.8 (technical package 1.1.8) — livraison
- The Trophées page is opened by `--page=trophies` through the state the
  first `load_state` returns, so the shortcut and the installer's launch
  reach it reliably; the previous command was optimized out with its parser.
- 1.1.7 was a local intermediate build; 1.1.8 is the delivered launcher.
- 92 Rust tests pass, 1 ignored.

## 1.0.7 (technical package 1.1.7) — trophées
- New Trophées page: the game's verified 55-trophy catalogue (1 platinum,
  2 gold, 6 silver, 46 bronze), French descriptions, grade cups, global
  progress, per-grade counters and the attached cover art.
- Reads the clear ASAV header of the selected save: slot, mission title,
  save time and completion percentage (20.79 % on the current save), with
  checksum validation; the encrypted statistics are never guessed.
- A trophy is proven only when the readable data proves it: the opening
  trophy is deduced from the current Chapter 1 mission, Chapter 1 and later
  chapters are correctly locked, A Long Road shows its real 20.8 % progress.
  Unreadable conditions are labelled "non vérifiable", never "verrouillé".
- Per-profile local registry, atomic writes, trophies kept when an older
  save is loaded, first-sync dates; secret trophies masked by default.
- File-notification refresh (1.5 s debounce), read-only on game saves.
- Desktop shortcut creation replaces old game shortcuts instead of writing
  duplicates; the launcher's own shortcut is left alone.
- 92 Rust tests pass, 1 ignored.

## 1.0.6 (technical package 1.1.6) — affichage de livraison
- The home page shows the saved Frame Generation (FSR 3 · 2×) under the
  graphics profile.
- Preparation counts separate the game corpus (25 985 containers) from the
  1 877 host dependencies, so dependency refusals no longer inflate the game
  refusals; recipe coverage (86.31 %) is shown explicitly.
- Installed 1.0.5/1.1.5 was a local candidate; 1.0.6 supersedes it so the
  updater can deliver the corrected display.
- 75 Rust tests pass, 1 ignored.


## 1.0.5 (technical package 1.1.5) — compteurs de préparation
- Preparation evidence separates recipes considered, host aliases, reused
  entries and recipes without a host pipeline from the driver jobs selected,
  attempted and refused; a recipe count is no longer shown as a PSO count.
- A cache is trusted only when its receipt, translator, artifacts and
  fingerprints all match the selected runtime, game directory and manifest.
- The interface reports public 1.0.5 and technical 1.1.5 from one source; the
  runtime, cache and personal profile are unchanged.
- 75 Rust tests pass, 1 ignored.


## 1.0.4 (technical package 1.1.4) — candidat local, non publié
- F1 menu is now one shared file for the launcher, the launcher-started
  runtime and the direct shortcut: `%LOCALAPPDATA%\darner\darner-settings.txt`.
  The old hardlink was removed because atomic replacement breaks it; the
  migration merges missing keys without overwriting a direct F1 value and does
  not reset the launcher snapshot when nothing changed.
- Boot paint: dark window/WebView background and an inline dark document
  background remove the white flash; the 300 px splash card is guaranteed to
  paint for at least 420 ms before the first app frame.
- Recovery CLI `--mzz-stabilize-runtime` deploys the selected runtime to the
  permanent game-folder renderer without opening the webview.
- `progress.json` read-only contract is tested with an explicit synthetic
  fixture, including duplicate-id rejection; no game achievement data is
  invented.
- 74 Rust tests pass, 1 network test ignored. Stable remains the default.

## 1.0.3 (technical package 1.1.3)
- **Permanent renderer**: the active runtime can be installed beside the detected game as `VI Mzz Engine.exe`, with `VI Mzz Engine.deps`, `VI Mzz Engine.json`, and a shared `darner.toml` pointing to the launcher cache/data. The versioned store remains staging/rollback.
- The game shortcut now targets the stable renderer directly, with the game working directory and game icon; the launcher shortcut remains separate. Double-clicking the renderer works without the launcher.
- Transactional replacement: previous renderer and dependencies are copied to `runtime-rollbacks/<stamp>` before activation; only managed files are replaced, unknown DLLs are kept; SHA-256 is checked after copy.
- Native `DARNER_*` keys are the only source of truth for Mzz 6. Legacy `VICTORY_*` mirrors are ignored, so `framegen=3` cannot override an explicit `DARNER_MENU_FRAMEGEN=0`.
- The update panel no longer offers a runtime already active by SHA.
- Compact 300 px boot splash, hidden after the first real render.
- Stable remains the default profile; runtime cache identity unchanged; 70 Rust tests.

## 1.0.2 (technical package 1.1.2)
- A start is refused while the host pipeline library is missing. The first launch used to compile thousands of pipelines inside the title (6 645 pipelines, 22 GB private, 0–13 fps). The launcher now keeps **PRÉPARER** until a valid `host-pipelines.bin` exists, then shows **JOUER**.
- The internal preparation status reports the host library and its size even when the last receipt predates it.
- The runtime is launched with `DARNER_ICON=0`: the window and taskbar use the executable's GTA VI icon, never the launcher's cover art.
- Runtime hotfix: window title is **Grand Theft Auto VI | Mzz Launcher**, file description/product name updated, executable keeps `VI Mzz Engine.exe`.
- Runtime cache identity (`translator`, `cache_sha`) is unchanged; existing shaders and the 286 MB pipeline library stay valid.
- No save, profile, cache or setting is reset.

## 1.0.1 (technical package 1.1.1)
- Preparation state is refreshed from the backend when the job ends, including a finish that occurs before the first poll. A cache with translated shaders now reaches **JOUER** (partial coverage) instead of staying on PRÉPARER forever.
- Historical recipe books found in local archives are offered and merged transactionally into the existing cache. Shaders and the host library are preserved; the previous book files are backed up.
- The preparation receipt now counts the shader cache as present; the 213 known shader refusals stay visible as an orange limitation, not a blocking error.
- Runtimes page shows "Runtime installé" and disables the install button when the managed runtime is valid.
- Window startup is clamped to the real monitor work area (DPI, multi-monitor, off-screen saved sizes).
- The update icon is permanent and opens a small panel with current version, status, last check and update action.
- No runtime or game files changed; no new runtime published.
- 68 Rust tests.
