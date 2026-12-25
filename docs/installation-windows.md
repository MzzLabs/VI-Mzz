# Installation Windows et bibliothèque Mzz Engine

## Emplacements

VI Mzz Launcher s’installe avec le paquet NSIS. Les binaires de l’application et les données utilisateur sont séparés :

- application : dossier d’installation Windows, typiquement `Program Files\VI Mzz Launcher` ;
- données : `%LocalAppData%\MzzLabs\VI Mzz Launcher` ;
- runtimes : sous-dossier `runtimes`, installés et vérifiés séparément ;
- profils, caches et sauvegardes : dossiers de données propres à chaque runtime et profil.

Les raccourcis du launcher et du jeu peuvent être créés par l’interface. Leur cible doit être vérifiée après une migration ou une réinstallation.

## Installer Vice 1.1

1. Fermer le jeu et le launcher et faire une copie vérifiée des données à préserver.
2. Installer d’abord **VI Mzz Launcher 1.1.69** avec les droits requis par le dossier de destination.
3. Contrôler le runtime 1.0 existant et le préflight du nouveau launcher.
4. Installer ensuite **Mzz Vice 1.1**, puis vérifier les SHA-256, les pointeurs, le profil, le cache, les dépendances et les sauvegardes.
5. Conserver le backup et ne lancer la validation en jeu qu’après ces contrôles.

L’identité du cache est **traducteur + cache_sha**. Renommer un binaire ne doit pas servir à recréer ou changer cette identité.

## Migration des anciennes versions

Le script `migrate-installed-launcher.ps1` et les reçus de migration concernent les anciennes installations portables documentées dans l’historique. Ils ne constituent pas la procédure Vice 1.1. Conserver les sources, contrôler les chemins et ne nettoyer une ancienne installation qu’après qualification et accord.

## Publications et mises à jour

Le manifeste `updates/launcher-stable.json` pilote les mises à jour de l’application. Le launcher vérifie le SHA-256 et la signature avant d’ouvrir l’installateur Windows.

Au 25 décembre 2026, le manifeste public reste en **1.1.56** et le code de cette branche est en **1.1.69**. Le catalogue `updates/runtimes.json` est vide : aucun paquet de runtime n’est proposé automatiquement. Voir [Mises à jour](mises-a-jour.md) pour le protocole de test et les futures entrées signées.

Les anciennes notes sur Mzz Engine 0.0.7 RC1 sont historiques et ne décrivent pas Vice 1.1. La documentation du runtime se trouve dans le [dépôt Mzz-Engine](https://github.com/MzzLabs/Mzz-Engine).
