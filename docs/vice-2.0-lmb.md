# Mzz Vice 2.0 — Larp More Better 0.8.1

## Base

- Runtime : **Larp More Better 0.8.1** (LarpCity), archive officielle
  `LarpMoreBetter-0.8.1.zip`, SHA-256 du zip téléchargé
  `4366518eda1362ad040477a591da75699098dbb70355e000490974cc29d7c724`.
- Intégrité vérifiée fichier par fichier avec `bin/SHA256SUMS.txt` ;
  `bin/larp.exe` = `b5c223483973cadf346830588501bda7d236e008aa8fbc70b55db7ea39efda3d`,
  `bin/larp-znver5.exe` = `cde07a26fa27976267251d26699509898adb6dcdcd6ea228aff314637f8909b7`.
- Licence : GNU GPL v3.0 ou ultérieure (`bin/legal/LICENSE.txt`).
- Commit moteur amont : `ec5b73abe2899ad708eef8b95baaf36c93896a8f` (BUILD.txt).
- Cache : époque `v080-a`, `shader_hash` `1b3ed57b2809074f3ad7d4a28fca95720ed75ce97af8cacba46905224044d077`.

Le moteur n'est **pas modifié** : seul le launcher et le manifeste du paquet
sont adaptés.

## Paquet

`runtimes/mzz-lmb-081/` : `VI Mzz Engine.json` (famille `larp`,
`renderer_mode: verified_copy`, `native_preload`),
`bin/Grand Theft Auto VI.exe` (copie octet-identique de `bin/larp.exe`),
`runtime-install.json` (renderer + commit), `bin/larp.exe` d'origine conservé.

Le CPU ciblé (Ryzen 5 5500, Zen 3) utilise `bin/larp.exe` (x86-64-v3), jamais
`larp-znver5.exe`.

## Données

- `LARP_DATA_DIR` : `runtime-state/mzz-lmb-081/data` — sauvegardes copiées
  depuis l'ancienne base et vérifiées identiques ; l'original reste en place.
- `LARP_CACHE_DIR` : `runtime-state/mzz-lmb-081/cache` (namespace
  `native-lmb-081`), propre à cette base.
- Profil : launcher `stable`, Series S, 1920×1080, DLSS Qualité, preset K,
 FG OFF pour la mesure native. Aucun preset officiel LMB n'est modifié.

## Synchronisation `lmb.toml`

Au lancement, le launcher met à jour la section `[overrides]` de `lmb.toml`
avec les clés du profil (résolution, upscaler, preset, FG, RT, vsync,
MFG Unlocker). Toutes les autres lignes, commentaires et clés inconnues sont
préservées ; les fins de ligne d'origine sont conservées. Le fichier est
créé par `larp-launcher.exe` au premier lancement ; tant qu'il est absent,
les variables d'environnement `LARP_*` font foi.

## Limites connues

- La reconnaissance XStore lit les lignes `store: durable licence asked`
  produites par `larp_hle::modules::xstore`. Le mapping de version LMB est
  ajouté ; la présence réelle des lignes dans le journal du launcher reste à
  vérifier à la session.
- Les packs Ultimate/Vintage ne sont pas injectés via `LARP_OWNED` sur cette
  base : aucune simulation de licence. Les acquisitions restent lues dans la
  sauvegarde.
- Les mods `.asi` (Spotify Radio) ne sont pas pris en charge par la base LMB ;
  le profil part sans mod, comme demandé.
- `LARP_MONITOR` et `LARP_PGO_STOP_FILE` existent dans le binaire LMB 0.8.1 ;
  la session native est **désactivée au premier lancement** pour que le profil
  (résolution, upscaler, FG) soit transmis par l environnement, puis pourra
  être activée après validation en jeu.
