# Contribuer à VI Mzz

Le launcher, les sources versionnées des moteurs et leurs guides sont regroupés ici. Commencez par la [documentation](docs/README.md) et la [table de compatibilité](docs/VERSIONING.md).

## Ajouter un moteur

1. Créez une branche dédiée. Ajoutez un seul dossier `runtime/<version>/` pour la nouvelle version. Conservez les dossiers déjà publiés. Le catalogue et les guides communs vivent dans `docs/runtime/`.
2. Conservez la licence applicable, les crédits, le verrou des dépendances et la documentation amont. Décrivez votre base et sa révision. Enregistrez les adaptations, empreintes SHA-256 des fichiers externes et révisions des sous-modules dans `VERSION.json` en suivant [l’exemple de la RC1](runtime/3.0-rc1/VERSION.json).
3. Mettez à jour le [catalogue](docs/runtime/README.md), les versions compatibles et le guide de diagnostic. Précisez les réglages disponibles, les conditions de retour à la version précédente et les points restant à valider en jeu.
4. Suivez le [guide de préparation](docs/runtime/construire.md). Vérifiez les chemins sur une copie de travail et consignez les tests exécutés. Ne publiez aucun exécutable, cache, archive de jeu, secret, journal brut ou donnée de joueur.

## Modifier le launcher

Suivez les [contrôles du launcher](README.md#compiler-et-tester). Vérifiez séparément le lancement hors ligne, la sélection d’une copie, les chemins et les profils du moteur concerné. N’utilisez que des données de test. Documentez les limites de vos mesures et les étapes reproductibles dans la demande de fusion.

Une contribution de sources ne demande aucune release. La [diffusion signée](docs/mises-a-jour.md) du launcher reste une opération distincte. Les modifications de moteur ne changent jamais à elles seules le canal de mise à jour.

## Signaler un problème

Indiquez les versions du launcher et du moteur, les étapes, le résultat attendu et le résultat observé. Pour un problème de conduite, précisez aussi le profil, l’état du cache et la génération d’images. Retirez les noms de compte, chemins personnels et identifiants avant de joindre tout extrait.
