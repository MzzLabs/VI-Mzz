# Frame Generation x2 — MFG Unlocker 1.7.3

## Ce qui est installé

- `bin/mfg/MFGUnlocker.dll` et `bin/mfg/winmm.dll` : MFG Unlocker **1.7.3**
  (dashdogy), licence **MIT** pour le code du projet (les données XeSS
  embarquées restent sous licence Intel), archive officielle
  `MFGUnlocker-v1.7.3.zip`, SHA-256
  `004a22747fd00aa0ea906b5d9a6f2f7ef35578631b7f3849da73cba811cd1222` —
  exactement l'empreinte que le launcher LMB épingle.
- Les deux fichiers sont la même DLL ; `winmm.dll` est le nom de proxy.

## Profil

- **Mzz FG x2** : `frame_generation = "2x"`, `mfg_unlocker = true`,
  1920×1080, DLSS Qualité, preset K, RT hardware, 60 i/s.
- **stable** : référence FG off, à conserver comme solution de secours.

## Fonctionnement

Le moteur active l'unlocker externe depuis `bin/mfg` avec **Frame Warp off**
(condition écrite dans le binaire LMB). `LARP_MFG_UNLOCKER=1` et
`LARP_FRAME_GENERATION=2x` sont transmis par le launcher ; une fois
`lmb.toml` créé, la section `[overrides]` les reprend.

## Risque connu

Certains unlockers cassent le DLSS SuperSampling (`0xBAD00004`) sur RTX 30.
Si l'image casse ou si le DLSS cesse de fonctionner : revenir au profil
**stable** (FG off), ce qui est réversible sans réinstallation.

## Vérification en jeu

Après le lancement avec « Mzz FG x2 » : l'overlay doit indiquer la Frame
Generation active, et le HUD F9 doit montrer des images générées. La
validation finale reste la session manuelle de l'utilisateur.
