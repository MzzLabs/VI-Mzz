# Installation Windows et bibliothèque Mzz Engine

## Choisir le bon paquet

La [release Windows](https://github.com/MzzLabs/VI-Mzz/releases/latest) installe le launcher. Le dossier [runtime](../runtime/) rassemble les sources par version. Pour savoir si une fonction est disponible sur votre installation, comparez le numéro affiché dans le launcher et le moteur actif avec la [table des versions](VERSIONING.md).

## Emplacements

VI Mzz Launcher s’installe avec le paquet NSIS. Les binaires de l’application et les données utilisateur sont séparés :

- application : dossier d’installation Windows, typiquement `Program Files\VI Mzz Launcher` ;
- données : `%LocalAppData%\MzzLabs\VI Mzz Launcher` ;
- runtimes : sous-dossier `runtimes`, installés et vérifiés séparément ;
- profils, caches et sauvegardes : dossiers de données propres à chaque runtime et profil.

Les raccourcis du launcher et du jeu peuvent être créés par l’interface. Leur cible doit être vérifiée après une migration ou une réinstallation.

## Mise à jour depuis la 2.1.4

Ouvrez **VI Mzz Launcher** par son raccourci normal. Acceptez la proposition 2.1.5 ou vérifiez le canal stable dans **Paramètres → Avancé**. Le launcher vérifie le manifeste et le paquet avant installation. Si le réseau est indisponible, la version existante reste utilisable. Après redémarrage, la version du launcher figure en bas à gauche et le moteur reste celui de votre bibliothèque. [Contrôler le profil Stable](vice-2.3.md).

## Installer ou mettre à jour

1. Fermez le jeu et VI Mzz Launcher. Conservez une copie vérifiée de Data et des paramètres.
2. Exécutez l’installateur Windows x64 dans le dossier déjà enregistré. Évitez les copies de développement sur le Bureau. La mise à jour par le launcher emploie le même paquet.
3. Vérifiez le moteur actif dans Runtimes, la partie dans Mods, le dossier dans Data et l’écran dans Paramètres. [Le contrat MZZvice 2.2](vice-2.2-lmb.md) décrit les profils et le cache.
4. Dans le menu à côté de Jouer, créez le raccourci du jeu. Il vise le programme installé avec `--launch-game --background` et garde son icône. Ne pointez pas le raccourci directement vers un moteur.
5. Sélectionnez le profil NVIDIA existant dans Runtimes. Le même profil peut comporter plusieurs exécutables. Une association gérée par nom peut déjà couvrir plusieurs versions. En cas de conflit, le launcher conserve le choix du pilote.

## Dépannage

Si la télévision est absente, l’écran principal sert temporairement. Reconnectez la télévision avant le lancement. Après changement de prise ou de carte graphique, sélectionnez à nouveau la sortie. Le journal de démarrage `*.display.json` compare l’écran demandé au centre de la fenêtre observée. Un mode exclusif peut empêcher le déplacement de la fenêtre.

Une copie de partie introuvable bloque le lancement. Choisissez Partie principale ou une copie disponible dans Mods. Une désactivation de Spotify ne modifie pas cette sélection.

[Canal stable et retour arrière](mises-a-jour.md) · [Versions du moteur](runtime/README.md)
