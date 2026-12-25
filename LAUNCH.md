# Lancement de VI Mzz Launcher

## Première installation

1. Télécharger l’installateur depuis une release officielle et vérifier son SHA-256 et sa signature avant exécution.
2. Installer le launcher, puis localiser le dossier du jeu que vous détentez légalement.
3. Importer ou installer séparément un runtime compatible et vérifier son manifeste, ses dépendances et son cache.
4. Choisir le runtime et le profil dans l’interface. Contrôler l’écran, la résolution et les réglages avant le lancement.
5. Préparer les shaders et pipelines seulement si nécessaire, avec le jeu fermé et sans lancer une opération lourde pendant une session.

Pour Vice 1.1, l’ordre validé hors jeu est **launcher d’abord, runtime ensuite**, avec backup et possibilité de rollback.

## Utilisation

- Le bouton de l’accueil lance le jeu avec le runtime et le profil sélectionnés.
- L’arrêt du jeu est une action explicite ; ne pas fermer le launcher ou le runtime pendant une écriture de sauvegarde.
- Les pages Data et Mods verrouillent les modifications pendant l’exécution.
- Faire des copies vérifiées avant toute suppression, restauration ou modification de sauvegarde.
- Consulter [Fonctionnalités](docs/FONCTIONNALITES.md) pour le détail des pages et [Mises à jour](docs/mises-a-jour.md) pour le canal signé.

Les données utilisateur restent dans `%LocalAppData%\MzzLabs\VI Mzz Launcher`. Ne pas lancer le jeu en administrateur par habitude. Une installation dans `Program Files` ou certaines écritures du profil NVIDIA peuvent demander une élévation explicite.
