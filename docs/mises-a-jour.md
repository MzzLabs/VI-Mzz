# Recevoir une mise à jour

Au démarrage normal, VI Mzz Launcher consulte le manifeste du canal stable. Une mise à jour signée plus récente peut être installée ou reportée. Si la réponse arrive tard, vérifiez la cloche ou relancez le contrôle dans Paramètres. Sans réseau, la bibliothèque locale reste utilisable.

Le téléchargement va dans le dossier utilisateur des mises à jour. Le launcher vérifie le SHA-256 et la signature avec sa clé publique intégrée, puis demande à Windows d’exécuter l’installateur après accord. Une partie ou une préparation graphique en cours bloque le remplacement. Une erreur de signature impose de conserver la version installée.

## Pourquoi le moteur affiche-t-il encore son ancien numéro ?

L’installateur remplace **VI Mzz Launcher**. Le moteur actif reste celui de la bibliothèque. Vérifiez **Accueil → Configuration → Runtime actif**, puis consultez les [notes par version du moteur](VERSIONING.md). Il est inutile de vider les caches ou de déplacer la sauvegarde pour changer de version du launcher.

## Sources et versions

Les [versions du moteur](runtime/README.md) sont rangées par dossier. Une modification du code source ne met à jour ni le manifeste signé, ni les fichiers installés. Les sources du launcher peuvent donc être plus récentes que le paquet proposé au démarrage.

## Publication

1. Vérifier la version dans Cargo, le verrou et Tauri. Exécuter les tests et compiler le paquet Windows x64. La CI génère un candidat, sans publier de binaire automatiquement.
2. Tester l’installation locale et conserver les anciens fichiers, les paramètres et une copie vérifiée de Data.
3. Signer le paquet et le manifeste hors dépôt. Contrôler la paire avec `vi-mzz-launcher.exe --mzz-verify-bundle DOSSIER rapport.json`. Le dossier contient `launcher-stable.json`, sa signature `.sig` et `VI.Mzz.Launcher_VERSION_x64-setup.exe`.
4. Publier le paquet validé et sa somme dans la release du tag. Vérifier le fichier téléchargé, puis publier le manifeste et sa signature ensemble dans `updates/`. La diffusion du manifeste et celle de sa signature peuvent être décalées par le cache réseau.
5. Avec le launcher précédent, exécuter `vi-mzz-launcher.exe --mzz-update-check stable rapport.json`. Confirmer la proposition, le report et l’installation sur Windows. Contrôler ensuite les raccourcis et les chemins, puis vérifier qu’aucune boucle de mise à jour ne survient.

## Retour arrière

Fermer le jeu et le launcher. Réinstaller le paquet précédent vérifié dans la même installation. Si nécessaire, restaurer uniquement les paramètres sauvegardés compatibles. Ne jamais écraser une partie plus récente. Republier une paire de manifestes déjà signée ne rétrograde pas les postes installés. Une correction doit avoir un numéro supérieur.
