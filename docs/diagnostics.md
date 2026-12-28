# Diagnostics Mzz Vice 2.0

Objectif : capturer les crashs, freezes, problèmes de chargement de textures et
de fluidité, puis disposer de preuves exploitables pour préparer un correctif.

## Outil

`tools/diagnostics/mzz-diag.ps1` (copie prête à l'emploi dans
`F:\VI Mzz\build\diagnostics\`). Aucun envoi réseau : tout reste local.

```powershell
# état du runtime et des overrides actifs
powershell -ExecutionPolicy Bypass -File mzz-diag.ps1 status

# activer les diagnostics (après une première session pour créer lmb.toml)
powershell -ExecutionPolicy Bypass -File mzz-diag.ps1 enable

# après avoir reproduit le problème
powershell -ExecutionPolicy Bypass -File mzz-diag.ps1 collect

# liste des imports du jeu non couverts par le runtime
powershell -ExecutionPolicy Bypass -File mzz-diag.ps1 census

# retirer uniquement les clés ajoutées
powershell -ExecutionPolicy Bypass -File mzz-diag.ps1 disable
```

## Ce que `enable` écrit

Dans `[overrides]` de `lmb.toml` (les autres clés et les fins de ligne sont
préservées) :

| Clé | Effet |
|---|---|
| `LARP_LOG` | logs détaillés pipelines, shader cache, DirectStorage, XStore, crashguard |
| `LARP_LOG_SYNC` | écriture immédiate des lignes, utile après un crash |
| `LARP_EMIT_DUMP` | vidage mémoire à la capture |
| `LARP_FLIGHT_RECORDER` | trace CSV image par image dans le dossier de diagnostic |
| `LARP_DLSS_LOG` | journalisation DLSS |
| `LARP_FRAME_WARP_TRACE` | trace Frame Warp |
| `LARP_THIN_TRACE_MS` | trace du streaming toutes les 25 ms |

Le `disable` ne retire que ces sept clés.

## Raccourcis du moteur

| Touche | Action |
|---|---|
| `F9` | HUD compact FPS / frame pacing |
| `Shift+F9` | variante classique du HUD |
| `F10` | menu des réglages du runtime |
| `F2` | libère / recapture la souris |
| `Ctrl+F12` | rapport de bug local `.zip` dans `logs\` (nom d’utilisateur retiré, jamais envoyé) |

## Ce que `collect` produit

Un dossier horodaté dans `D:\mzz-vice2\diagnostics\` puis son `.zip` :

- le rapport `zip-logs` du moteur et sa sortie `config` ;
- les journaux du launcher (dont `runtime-*.log`, `runtime-session-*.json`,
  `*.exit.json`) ;
- `lmb.toml`, le manifeste du runtime, `runtime-install.json`, `settings.ini` ;
- statistiques du cache de pipelines et nombre de vidages mémoire ;
- un résumé matériel (CPU, GPU, pilote, RAM, OS).

## Méthode de corrélation vidéo

1. Lance une capture vidéo (OBS ou Xbox Game Bar) et note l’heure de départ.
2. Reproduis le problème ; note l’horodatage approximatif.
3. Ferme le jeu, lance `collect`.
4. Donne le zip et l’horodatage : les lignes `runtime-*.log` et
   `flight.csv` permettent de relier l’image vidéo au moment exact
   (pipeline manquant, résidence texture, pression mémoire, etc.).

## Étape suivante côté launcher

Un bouton **Diagnostic** (activer / collecter / ouvrir le dossier) sera ajouté
à la page Paramètres ; il réutilisera ce script et affichera le dernier bundle.


## Conduite et retards sous Mzz Vice 3.0 RC1

Consulter le [protocole de comparaison](runtime/3.0-rc1.md) avant de modifier le profil. Le [relevé de référence sur RTX 3060](runtime/3.0-rc1-conduite.md) illustre la distinction entre à-coups, retards de lecture et observations en conduite. Ne publiez ni sauvegarde, ni journal brut, ni chemin personnel.
