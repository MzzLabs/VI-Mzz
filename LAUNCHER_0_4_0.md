> Document historique (0.4.0). Voir README.md et MZZ-LAUNCHER-1.0-*.md.
# VI Mzz Launcher 0.4.0 — Livraison Windows

## Utilisation

Les deux raccourcis `.lnk` pointent vers le même exécutable officiel, `C:\Games\GTA VI\Mazz VIctory RTX 3060\MzzLauncher\VI Mzz Launcher.exe`. « VI Mzz Launcher » ouvre l’interface et utilise `launcher-icon.ico`. « Grand Theft Auto VI » conserve son icône et sa demande de lancement `--launch-game --background`. Un second lancement du launcher réaffiche l’instance qui existe déjà. La version précédente est archivée sous `versions\0.3.0-r7`.

L’accueil V2 utilise les assets fournis et les données du launcher. Installation ouvre Général sur le chemin du jeu, Runtime ouvre son panneau actif, Shaders et pipelines ouvre la préparation. Fermer cette fenêtre ne modifie pas le travail en cours. Pendant une préparation ou une session en cours, la fermeture complète est refusée : la zone de notification permet de masquer et retrouver le launcher, ou d’annuler explicitement la préparation.

## Réglages, F1 et F3

| Fichier | Rôle |
|---|---|
| `settings.json` | Runtime choisi et son SHA-256, préférences générales et graphiques actives, langue, écran et profil. |
| `profiles\stable.json` | Base graphique Series S, 720p interne, DLSS Quality, Frame Generation et Ray Tracing désactivés, 30 FPS. La sortie est déterminée par le chemin Series S du runtime. Aucun exécutable n’est épinglé par ce profil. Les anciennes copies sont conservées sous `profiles-archive`. |
| `victory-settings.txt` | Configuration lue par Victory et mise à jour par le menu F1 lorsque l’utilisateur enregistre. |
| `f1-sync.json` | Dernier instantané écrit par le launcher, utilisé pour reconnaître les changements enregistrés en jeu. |
| `runtime-options\<sha256>.json` | Surcharges techniques séparées par empreinte. Les runtimes connus exposent les seules options vérifiées dans leurs sources. |

Le launcher lit les changements F1 par rapport à l’instantané. À l’enregistrement, un champ que l’utilisateur a explicitement modifié dans le launcher garde la valeur du launcher et les conflits sont signalés ; les autres champs reprennent les modifications F1. Certains paramètres nécessitent une nouvelle initialisation du jeu (résolution, mode console ou chaîne de génération d’images, notamment). Les changements de visibilité du panneau et les réglages marqués comme applicables en direct utilisent la prise en charge du runtime.

Dans les exécutables actuels, F1 et F3 sont fixes. Le launcher peut régler la visibilité initiale des statistiques quand le runtime la reconnaît, et sépare SEND_BAR, les modes d’upload/de résidence et les diagnostics du profil graphique. Dans `mazz/windows-memory-sendbar2` (`00bb8012`), les sources prennent en charge `VICTORY_MZZ_MENU_ENABLED`, `VICTORY_MZZ_STATS_ENABLED`, `VICTORY_MZZ_MENU_KEY` et `VICTORY_MZZ_STATS_KEY` sans modifier les exécutables existants. Les touches F1, F3, F5, F6, F11 sont acceptées, en premier plan uniquement, sans raccourci système enregistré. Les doublons reviennent à F1/F3.

## Shaders, pipelines et statistiques

La carte, la préparation détaillée et le backend partagent les mêmes mesures. Le lanceur conserve un relevé de préparation par cache et SHA-256, associé aux métadonnées des artefacts produits. Un cache présent sans relevé compatible affiche **compatibilité à vérifier**. Un total manquant est indéterminé. Un résultat partiel ne passe pas à 100 % ; les pipelines absents des listes connues ne sont pas estimés. Pause et reprise ne font pas partie du contrat du runtime actuel.

Preuve sur une **copie isolée** du cache `4b18447b…` : `victory.exe preload <dossier du jeu>` a terminé normalement et a retrouvé 3 509 pipelines déjà préparés sur les 3 509 demandés au réchauffement. Le journal rapporte **5 807 sur 5 807** dans la bibliothèque hôte, 25 789 shaders traduits et 196 non traduits, pour 83 630 pipelines connus. Ce périmètre justifie la couverture partielle affichée (28 % sur l’ensemble recensé, pas 100 %). L’annulation a été testée sur une autre exécution isolée.

Les statistiques indiquent la nature du journal quand elle est identifiable. Un journal de runtime sans marqueur de gameplay reste « Session non qualifiée » ; la dernière fenêtre d’échantillonnage de 31 images ne vaut pas une mesure de gameplay. Les données p50/p95/p99 restent en millisecondes et le FPS médian est calculé à partir du p50. La moyenne et le 1 % low demandent des échantillons bruts ou des agrégats explicites du moteur ; ils restent indisponibles. Les journaux sont affichés et copiables sans séquences ANSI, sans modifier les originaux.

## Sauvegardes et progression

Le launcher trouve les 12 fichiers du dossier `saves` du profil actif `7952987A`, notamment `SARC0015 v374` et `Player v46`. Les copies complètes incluent un fichier `storage` supplémentaire. Les sauvegardes sont copiées vers un dossier intermédiaire et vérifiées. La restauration archive l’état courant, vérifie la copie et publie le dossier complet. La restauration d’une ancienne copie sans identifiant demande une confirmation distincte. Les opérations sont bloquées pendant le jeu ou la préparation.

Le launcher ne déduit pas de progression des noms des conteneurs. Une exportation future utiliserait un `progress.json` v1 dans le dossier du profil actif, lu sans écriture, avec identifiant de profil, valeurs bornées et état de succès éventuellement inconnu. Avant exploitation en jeu, il faudra rattacher l’export à un slot précis, définir son horodatage et ajouter un producteur dans le runtime. Les succès publics et les succès personnels sont des sources distinctes : le [catalogue Xbox Exophase](https://www.exophase.com/game/grand-theft-auto-vi-xbox/achievements/) et les [trophées PS5 Exophase](https://www.exophase.com/game/grand-theft-auto-vi-psn/trophies/) n’établissent aucun déblocage individuel. [`XGameUiShowAchievementsAsync`](https://docs.xbox.com/reference/system/xgameui/functions/xgameuishowachievementsasync.md) affiche une UI ; l’API Xbox de lecture du compte nécessite un contexte autorisé. Aucun catalogue tiers ni icône protégée n’est dupliqué. Aucun trophée officiel ni palier local n’est inventé.

## Validation et reprise

- Tests Rust, contrôles syntaxiques JavaScript, comparaison référence/V2 compilée, tailles 1120×700, 1280×720, 1366×768, 1600×900, 1920×1080, 2560×1440 et maximisation native.
- Contrôles sur copies isolées : changement AB/candidat et rétablissement du réglage SEND_BAR par SHA ; sauvegarde, restauration ; persistance langue/écran/profil/sidebar après redémarrage ; réouverture depuis la zone de notification sans seconde instance ; cache partiel persisté.
- Les captures et relevés techniques sont dans `D:\mzz-temp\launcher040-v2-evidence`. Les logs d’annulation et de préparation réelle sont dans `D:\mzz-temp\launcher040-v2-qa\logs`.
- À valider en jeu : placement réel sur l’écran choisi, redémarrage depuis F1 sur les runtimes existants, comportement des nouvelles touches moteur, performances et stabilité. GTA VI n’a pas été lancé pendant la validation.
- Restauration du binaire via `.\deploy-local.ps1 -Rollback 0.3.0-r7`. Les réglages antérieurs à la migration 0.4.0 et les anciens profils sont disponibles dans l’archive de migration ; le rollback du binaire ne les remet pas en place automatiquement.
