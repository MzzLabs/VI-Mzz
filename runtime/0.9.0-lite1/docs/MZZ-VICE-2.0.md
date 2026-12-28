# Mzz Vice 2.0 — paquet runtime

Archive de l’intégration 2.0. Pour les évolutions ultérieures, voir les [notes du moteur](VERSIONS.md).

## Base

- **Larp More Better 0.8.1** (archive `LarpMoreBetter-0.8.1.zip`, 227 701 264 octets,
  SHA-256 `4366518eda1362ad040477a591da75699098dbb70355e000490974cc29d7c724`).
- Intégrité vérifiée fichier par fichier avec `bin/SHA256SUMS.txt` :
  `bin/larp.exe` = `b5c223483973cadf346830588501bda7d236e008aa8fbc70b55db7ea39efda3d`,
  `bin/larp-znver5.exe` = `cde07a26fa27976267251d26699509898adb6dcdcd6ea228aff314637f8909b7`.
- Licence **GPL-3.0-or-later** (`bin/legal/LICENSE.txt`) ; notices dans `bin/legal`.
- Commit moteur amont : `ec5b73abe2899ad708eef8b95baaf36c93896a8f` (`bin/BUILD.txt`).
- Cache : époque **`v080-a`**, `shader_hash` `1b3ed57b2809074f3ad7d4a28fca95720ed75ce97af8cacba46905224044d077`.

**Le moteur n’est pas modifié.** Seuls le manifeste du paquet, les profils et
l’intégration launcher changent.

## Arborescence

```
runtimes/mzz-lmb-081/
  VI Mzz Engine.json        manifeste (schema 2, famille larp)
  runtime-install.json      renderer + commit amont
  bin/larp.exe              binaire x86-64-v3 (alias Grand Theft Auto VI.exe)
  bin/larp-znver5.exe       variante Zen 5, non utilisée sur Ryzen 5 5500
  bin/mfg/                  MFG Unlocker 1.7.3 (MFGUnlocker.dll + winmm.dll)
  bin/presets/              schémas de contrôle officiels
  bin/dlss, fsr, xess, streamline, D3D12, legal
  larp-launcher.exe         launcher amont conservé pour les outils
```

## Manifeste

- `launch_family: "larp"`, `renderer_mode: "verified_copy"`, `entrypoint: "bin/larp.exe"`.
- `sha256` = empreinte du binaire ; l’alias `Grand Theft Auto VI.exe` porte la même.
- **32 dépendances** hachées, chemins **relatifs à `bin/`** (le vérificateur les résout depuis le dossier du renderer).
- `native_larp_session: false` au premier lancement : le profil (résolution, upscaler, FG) est transmis par l’environnement ; la session native pourra être activée après validation.

## Données

- `LARP_DATA_DIR` : `runtime-state/mzz-lmb-081/data` — sauvegardes copiées et vérifiées identiques ; l’original reste intact.
- `LARP_CACHE_DIR` : `runtime-cache-namespaces/native-lmb-081`, isolé par profil.
- TitleId du jeu : `7952987A` (lu dans `MicrosoftGame.config`).

## Profils

- **stable** : Series S, 1920×1080, DLSS Qualité, preset K, FG off, RT hardware — référence de mesure.
- **Mzz FG x2** : Frame Generation ×2 via MFG Unlocker 1.7.3, même base graphique.
- La synchronisation `[overrides]` de `lmb.toml` préserve les clés inconnues et les fins de ligne.

## Trophées

- 54 drapeaux de récompenses lus dans la section `$0x3000010d` (set `0x348d4be2`).
- 13 correspondances prouvées attribuées directement ; 41 marquées non résolues avec leurs preuves.
- Platine uniquement si les 54 autres trophées sont prouvés.
- Aucun fichier de sauvegarde n’est écrit.

## Frame Generation ×2

- MFG Unlocker 1.7.3 (dashdogy, MIT), archive SHA-256 `004a22747fd00aa0ea906b5d9a6f2f7ef35578631b7f3849da73cba811cd1222`.
- Activation : unlocker externe dans `bin/mfg`, Frame Warp off.
- Risque connu : DLSS SuperSampling `0xBAD00004` sur certains réglages ; retour au profil stable dans ce cas.

## Rollback

- Runtime précédent conservé dans `runtimes/active.previous.json`.
- Une copie de la configuration a été conservée lors de la migration locale vers la 2.0.
- Retour à l’installation 1.1 : ancien runtime et ancien exe conservés, installateur 1.1 disponible.
