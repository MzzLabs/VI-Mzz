# Essayer MZZvice 2.3 RC2 avec VI Mzz Launcher 2.1.7

L’installation du launcher et celle du moteur restent deux opérations distinctes. Sur l’accueil, vérifier le runtime actif. Le launcher vérifie le couple exécutable et bibliothèque. Une DLL d’une autre version ne reprend ni les options RC2 ni l’historique de reconnaissance des packs. La [RC1](vice-2.3-rc1.md) reste compatible.

## Première sortie

Choisir **Stable** et **Adaptatif**. Conserver les réglages habituels et l’écran choisi. Démarrer avec Jouer ou le raccourci de jeu. Filmer un trajet de jour puis de nuit et fermer le jeu normalement. Laisser le launcher ouvert quelques secondes après la fermeture pour obtenir le résumé. La vidéo reste le moyen de vérifier une route absente ou un défaut de collision.

| Option de streaming | Fonction |
|---|---|
| Adaptatif | Ordre et admission des lectures, anticipation, protection mémoire et réutilisation des textures RC2 |
| RC2 · Distribution seule | Isole le changement de distribution sur la logique RC1 |
| Témoin · logique RC1 | Conserve le moteur RC2 et ses mesures avec les règles de chargement RC1 |
| Référence LMB | Désactive le contrôleur Mzz et conserve la collecte des intervalles |

Le plafond demandé est une limite. Le budget appliqué est celui observé pendant la session sur cette version. Le témoin utilise la DLL RC2 et conserve le coût des mesures. Une mesure de fluidité avec génération ×2 ne constitue pas un test de débit natif.

## Journaux locaux

Les dossiers de qualification sont datés dans `qualification-evidence`. Le reçu `runtime-session` associe l’empreinte du moteur, les options et les chemins au lancement. Les journaux ne sont pas publiés.

- `flight.frames.csv` contient les intervalles moteur successifs.
- `flight.events.csv` relie réservation, distribution, pression, envoi, retour, statut et activité de la boucle.
- `flight.system.csv` échantillonne une fois par seconde les processeurs logiques, les lectures de pages, les changements de contexte Windows et les moteurs GPU 3D, copie et calcul du processus, si leurs compteurs sont exposés. Une ligne absente ne signifie pas zéro. Les moteurs GPU peuvent fonctionner en parallèle. Ne pas additionner leurs pourcentages.
- `flight.summary.json` regroupe les percentiles et les décalages entre incidents sur toute la session, chargements et menus compris. Le résumé est produit après fermeture, hors de la boucle de rendu. Vérifier les pertes, la couverture et les intervalles filmés avant de comparer deux parcours.

Si la distribution seule améliore l’arrivée des routes et que le mode complet régresse, vérifier la charge et la rétention. Si la distribution est rapide et les publications tardives, examiner les transferts, les changements de texture et la simulation séparément. Ne pas supprimer les caches ni réinitialiser la progression pour comparer deux modes.
