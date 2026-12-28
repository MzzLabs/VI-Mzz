# Tester MZZvice 2.3 RC1 et RC2

**Essais locaux sous Windows.** Le [launcher publié en 2.1.5](vice-2.3.md) conserve le moteur installé. Les options décrites ici nécessitent le [couple launcher et moteur correspondant](VERSIONING.md).

## RC1 avec le launcher 2.1.6

Dans **Paramètres → Avancé**, le profil **Stable** distingue le plafond demandé du budget retenu au démarrage. Une valeur inférieure au plafond peut être normale. La génération d’images peut aussi changer pendant la partie, notamment dans un menu. Un champ vide indique une mesure indisponible.

Pour comparer les ombres, utilisez **Test · Medium** ou **Test · Low**, puis rétablissez **Réglage actuel**. Seuls les réglages sont copiés pour cet essai. Pour isoler aussi la progression, choisissez une copie de partie dans **Mods** avant de jouer.

## RC2 avec le launcher 2.1.7

Commencez par **Stable → Adaptatif**. Pour isoler un changement, refaites le même trajet en ne modifiant que le mode de streaming. Conservez le même profil, le même écran, une circulation comparable et un cache dans un état similaire.

| Mode | Question à vérifier |
|---|---|
| **Adaptatif** | Comment se comporte la RC2 avec l’ensemble de ses réglages de chargement ? |
| **RC2 · Distribution seule** | Changer l’ordre et l’admission des lectures suffit-il à faire arriver les détails plus tôt avec les règles mémoire de la RC1 ? |
| **Témoin · logique RC1** | Que donne la logique précédente avec la même bibliothèque RC2 et les mêmes mesures ? |
| **Référence LMB** | Que se passe-t-il quand le contrôleur adaptatif Mzz est désactivé ? |

Le témoin conserve la RC2 installée. Pour comparer le débit natif, effectuez une passe séparée avec la génération d’images désactivée. Évaluez les textures et les collisions sur les mêmes passages filmés.

## Lire les résultats

Fermez normalement le jeu et laissez le launcher terminer le résumé. Les fichiers restent dans le dossier local de la session sous `qualification-evidence`.

| Fichier | Ce qu’il permet de vérifier |
|---|---|
| `flight.frames.csv` | Intervalles successifs entre les images du moteur. |
| `flight.events.csv` | Attente d’un lot, distribution, soumission et retour. |
| `flight.system.csv` | Activité CPU et moteurs GPU exposés par Windows, selon les compteurs disponibles. |
| `flight.summary.json` | Répartition des durées et proximité des incidents sur la session entière, menus et chargements compris. |

Une mesure absente reste inconnue. Vérifiez la couverture des traces avant toute comparaison. Une longue attente de lecture et une image tardive peuvent survenir à des instants différents. Les journaux seuls ne permettent pas d’identifier la route affichée ou de confirmer une collision. La RC2 a passé des contrôles hors jeu. Son effet en conduite reste à mesurer.
