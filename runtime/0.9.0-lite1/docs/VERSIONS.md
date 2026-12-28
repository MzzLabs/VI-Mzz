# Notes de version du moteur Mzz

Chaque ligne résume une évolution du moteur ou de son intégration. Les numéros de **VI Mzz Launcher** suivent leur propre calendrier. Une version candidate (RC) décrit un essai avant validation. Les liens vers les archives donnent le contexte technique de l’époque.

[Identifier son moteur](../README.md) · [Quel launcher utiliser ?](https://github.com/MzzLabs/VI-Mzz/blob/main/docs/VERSIONING.md) · [Historique du launcher](https://github.com/MzzLabs/VI-Mzz/blob/main/CHANGELOG.md) · [Crédits](../ATTRIBUTION.md)

## MZZvice 2.x · Larp More Better

Ces versions sont documentées pour les installations locales. La mise à jour du launcher conserve la bibliothèque du moteur en place.

| Version | Base LMB | Note |
|---|---|---|
| [2.3 RC2](MZZ-VICE-2.3-RC.md) | 0.9.1 | Des lectures indépendantes peuvent avancer quand un lot attend. Le moteur règle séparément la distance d’anticipation et la quantité de travail admise. Essai en conduite à venir. |
| [2.3 RC1](MZZ-VICE-2.3-RC.md) | 0.9.1 | La caméra alimente la prévision. Le suivi des lots et des intervalles entre images aide à distinguer une texture tardive d’une pause. Des retards ont persisté en conduite. |
| [2.3 initial](MZZ-VICE-2.3.md) | 0.9.1 | Première régulation adaptative du chargement des textures, de leur conservation et du traitement des matériaux. |
| [2.2](https://github.com/MzzLabs/VI-Mzz/blob/main/docs/vice-2.2-lmb.md) | 0.9.1 | Reprise du correctif LMB sur les traînées, les reflets intérieurs, les textures, l’affichage avec génération d’images et la vidéo. Format de cache conservé. |
| [2.1](https://github.com/MzzLabs/VI-Mzz/blob/main/docs/vice-2.1-lmb.md) | 0.9.0 | Passage à Moonshot avec lancement natif, archives de textures prétraitées et adaptation du service de contenu au profil local. |
| [2.0](MZZ-VICE-2.0.md) | 0.8.1 | Intégration du binaire officiel vérifié. Le launcher organise les profils, les données et le cache sans modification du moteur amont. |

## Mzz Vice 1.x · VODKA

| Version | Base | Note |
|---|---|---|
| [1.1](https://github.com/MzzLabs/VI-Mzz/blob/main/runtime/1.1/docs/MZZ-VICE-1.1.md) | 0.9.2 | Suivi des sauvegardes confirmées et test de notification avec **Ctrl + Maj + F8**. Cette combinaison dépend de l’intégration 1.1. |
| 1.0 | 0.9.2 | Premières notifications de trophées dans le jeu, avec lecture de la progression en arrière-plan après la sauvegarde. |

## Variantes Lite

| Version | Note |
|---|---|
| VODKA 0.9.2 Lite 1 | Les mesures isolent les attentes longues par priorité et type de requête. La politique de lecture amont est conservée. |
| VODKA 0.9.1 Lite 1 | Les compteurs de délai s’intègrent à la nouvelle file de lectures amont, qui sert les demandes dans leur ordre d’arrivée. |
| [VODKA 0.9.0 Lite 1](MZZ-STREAMING.md) | Réglages pour les lectures attendues, la préparation CPU et la réutilisation des textures selon la mémoire disponible. |
| VODKA 0.9.0 RC4 Lite 2 | Correction du calcul de la limite minimale du cache dans le profil NVIDIA de l’application. |
| VODKA 0.9.0 RC4 Lite 1 | L’attente est mesurée jusqu’à la sortie de file. Les relevés précédents allaient jusqu’au début du travail. |
| VODKA 0.8.1 Lite 1 | Version de référence des premiers essais de priorité des lectures en attente et de mesure des délais. |
| [Tequila 0.5.1 Lite 1 R2](https://github.com/MzzLabs/VI-Mzz/tree/main/runtime/0.5.1-lite1-r2) | Choix de la langue des menus, de l’écran et du mode de fenêtre dans F10. |
| [Tequila 0.5.1 Lite 1](https://github.com/MzzLabs/VI-Mzz/tree/main/runtime/0.5.1-lite1) | Sur les configurations à douze processeurs logiques visées, un des deux travailleurs reste disponible pour les pipelines demandés par le rendu. |

## Premières versions de Mzz Engine

| Version | Base | Note |
|---|---|---|
| [0.0.5 RC2](https://github.com/MzzLabs/VI-Mzz/tree/main/runtime/0.0.5-rc.2) | LMB 0.6.3 | Placement de la fenêtre sur l’écran demandé avant le passage en plein écran sans bordure. |
| [0.0.5 RC1](https://github.com/MzzLabs/VI-Mzz/tree/main/runtime/0.0.5-rc.1) | LMB 0.6.3 | Recherche en un seul passage d’une lecture prioritaire et d’une autre lecture admissible si la mémoire temporaire est occupée. |
| [0.0.4](https://github.com/MzzLabs/VI-Mzz/tree/main/runtime/0.0.4) | LMB 0.6.3 | Essai de chevauchement CPU et GPU et analyse des temps d’image. Étape de recherche sans publication séparée. |
| [0.0.3](https://github.com/MzzLabs/VI-Mzz/tree/main/runtime/0.0.3) | LMB 0.6.3 | Intégration du moteur vérifié avec gestion des profils et des caches. |
| [0.0.2 Test 1](https://github.com/MzzLabs/VI-Mzz/tree/main/runtime/0.0.2-test.1) | VODKA 0.7.5 | Essai d’un correctif amont avec trace DirectStorage facultative. |
| [0.0.2](https://github.com/MzzLabs/VI-Mzz/blob/main/runtime/0.0.2/MZZ-ENGINE.md) | VODKA 0.7.5 | Préparation du moteur Windows autonome et contrôle de ses dépendances. |

Les [notes amont de VODKA](../CHANGELOG.md) suivent la numérotation de ce projet. Les options historiques ne sont pas toutes disponibles sur les générations suivantes.
