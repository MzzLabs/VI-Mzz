# Mods sur Mzz Vice 2.0 (Larp More Better)

## MZZvice 2.1 et 2.2

VISE est à côté de `larp.exe` dans le dossier du runtime. La page Mods reconnaît Spotify Radio dans `plugins`. Elle bascule uniquement entre `vi_radio.asi` et `vi_radio.asi.off` à l’arrêt. La sélection de partie reste indépendante. Le chargeur `xinput1_4.dll` est préservé. Les autres plugins ne sont pas qualifiés pour ce moteur.

## Historique 2.0


## Deux voies

| Type | Dossier | Chargé par |
|---|---|---|
| DLL natives | `bin\mods\` | chargeur de plugins du moteur |
| `.asi` (ViceHook/SHVI) | `bin\plugins\` | VISE |
| `.luau` | `bin\scripts\` | VISE |
| overrides d’assets | `bin\mods\stream\` | VISE VFS |

## VISE 0.9.10

- Bundle officiel `VISE-Runner-Bundle-0.9.10-windows-x64.zip`, SHA-256
  `41347f3544e188437c1a8f82ca8f8cfaa033301bb4f0f22086ae75ad530d2468`,
  conforme au `SHA256SUMS.txt` de la release.
- Installé par `Install-VISE.cmd /install "<bin>" -Menu none --no-trainer`
  (mode non interactif, vérification des sommes incluse).
- Fichiers posés : `xinput1_4.dll` (proxy), `vise_core.dll`, `ViceHook.dll`,
  `vise.ini`, `vise-bundle.json`, `profiles/1.0.2.1.json`,
  `plugins/`, `scripts/`, `mods/stream/`, `tools/`.
- `vise.ini` : `enable_luau_watch = true`, `tick_hz = 60`, overlay activé.
- `vise-mnk.asi` désactivé (conflit documenté avec le clavier/souris natif LMB).
- Les 65 scripts d’exemple sont dans `scripts/examples.disabled` : ils ne se
  lancent pas automatiquement.

## Spotify Radio

- `plugins/vi_radio.asi`, `plugins/vi_radio.toml`, `plugins/vi_radio_state.json`
  copiés depuis l’ancienne base ; configuration conservée
  (`auto_update = off`, `pause_on_start = false`, `volume_db = 8`).

## Compatibilité

- Les plugins `.asi` génériques (ASI/ViceHook) passent par VISE.
- Les plugins spécifiques à l’ancienne base (ViceGarage, ViceGaragePics,
  Kerosene, Chainsaw, Homestead, Leonida Exchange, Companion Pets) ne sont pas
  installés : leur ABI n’est pas garantie sur Larp More Better. Les tester un
  par un, avec sauvegarde préalable.
- Le vérificateur de manifeste du launcher contrôle toujours les 32
  dépendances du runtime ; les fichiers de mods ne sont pas hachés.

## Dépannage

- `bin\vise.log` : chargement de VISE et des plugins.
- `plugins\vi_radio.log` : chargement du mod radio.
- Crash au démarrage : renommer `bin\xinput1_4.dll` en `.off` pour couper
  VISE, puis relancer.
- Désinstallation : `Install-VISE.cmd /uninstall "<bin>"`.

## Limite actuelle

La page **Mods** du launcher Mzz reste câblée sur l’ancienne base (chemins et
liste figés). Sur Mzz Vice 2.0, les mods se gèrent pour l’instant par ces
dossiers ; l’adaptation de la page est prévue.
