# Historique et sources des moteurs

[Documentation du launcher](../README.md) · [Compatibilité](../VERSIONING.md) · [Préparer une compilation](construire.md)

Chaque lien de version ouvre les sources de cette génération. Le fichier `VERSION.json` donne la révision complète d’origine, les dépendances à fournir et les éventuelles adaptations de publication. Les révisions identifient les dépôts d’origine. Elles ne sont pas des commits de la branche principale de VI-Mzz.

Pour la dernière version, consulter le [guide Mzz Vice 3.0 RC1](3.0-rc1.md) et le [retour de conduite avec les réglages et mesures](3.0-rc1-conduite.md). Pour une ancienne installation, relever le moteur dans **Accueil → Configuration**, puis suivre sa ligne. Les dossiers représentent des états du code, y compris les expériences et les versions candidates. Ils ne constituent pas une liste de binaires approuvés.

| Version | Base | Révision source | Changement ou objectif |
|---|---|---|---|
| [3.0-rc1](../../runtime/3.0-rc1/) | Vodka Continued 1.1.3 | [4cde527574](../../runtime/3.0-rc1/VERSION.json) | La variante Route régule le travail graphique anticipé selon les retards de lecture. Les mesures distinguent attente et traitement. |
| [2.3-rc2](../../runtime/2.3-rc2/) | Larp More Better 0.9.1 | [8a8c9e126c](../../runtime/2.3-rc2/VERSION.json) | Des lectures indépendantes peuvent avancer quand un lot attend. Le moteur règle séparément la distance d’anticipation et la quantité de travail admise. Essai en conduite à venir. |
| [2.3-rc1](../../runtime/2.3-rc1/) | Larp More Better 0.9.1 | [3929e3fdcc](../../runtime/2.3-rc1/VERSION.json) | La caméra alimente la prévision. Le suivi des lots et des intervalles entre images aide à distinguer une texture tardive d’une pause. Des retards ont persisté en conduite. |
| [2.3](../../runtime/2.3/) | Larp More Better 0.9.1 | [d5bb7ece0f](../../runtime/2.3/VERSION.json) | Première régulation adaptative du chargement des textures, de leur conservation et du traitement des matériaux. |
| [2.2](../../runtime/2.2/) | Larp More Better 0.9.1 | [1f27412797](../../runtime/2.2/VERSION.json) | Reprise du correctif LMB sur les traînées, les reflets intérieurs, les textures, l’affichage avec génération d’images et la vidéo. Format de cache conservé. |
| [2.1](../../runtime/2.1/) | Larp More Better 0.9.0 | [27c15d0db8](../../runtime/2.1/VERSION.json) | Passage à Moonshot avec lancement natif, archives de textures prétraitées et adaptation du service de contenu au profil local. |
| [2.0](../../runtime/2.0/) | Larp More Better 0.8.1 | [eb5ba05611](../../runtime/2.0/VERSION.json) | Intégration du binaire officiel vérifié. Le launcher organise les profils, les données et le cache sans modification du moteur amont. |
| [1.1](../../runtime/1.1/) | Vodka 0.9.2 | [c5925130b0](../../runtime/1.1/VERSION.json) | Suivi des sauvegardes confirmées et test de notification avec **Ctrl + Maj + F8**. Cette combinaison dépend de l’intégration 1.1. |
| [1.0](../../runtime/1.0/) | Vodka 0.9.2 | [fc7e1d1ad5](../../runtime/1.0/VERSION.json) | Premières notifications de trophées dans le jeu, avec lecture de la progression en arrière-plan après la sauvegarde. |
| [0.9.2-lite1](../../runtime/0.9.2-lite1/) | Vodka 0.9.2 | [fed86a1cf8](../../runtime/0.9.2-lite1/VERSION.json) | Les mesures isolent les attentes longues par priorité et type de requête. La politique de lecture amont est conservée. |
| [0.9.1-lite1](../../runtime/0.9.1-lite1/) | Vodka 0.9.1 | [09b15748cd](../../runtime/0.9.1-lite1/VERSION.json) | Les compteurs de délai s’intègrent à la nouvelle file de lectures amont, qui sert les demandes dans leur ordre d’arrivée. |
| [0.9.0-lite1](../../runtime/0.9.0-lite1/) | Vodka 0.9.0 | [42a854b7c0](../../runtime/0.9.0-lite1/VERSION.json) | Réglages pour les lectures attendues, la préparation CPU et la réutilisation des textures selon la mémoire disponible. |
| [0.9.0-rc4-lite2](../../runtime/0.9.0-rc4-lite2/) | Vodka 0.9.0 RC4 | [a6d6db3b24](../../runtime/0.9.0-rc4-lite2/VERSION.json) | Correction du calcul de la limite minimale du cache dans le profil NVIDIA de l’application. |
| [0.9.0-rc4-lite1](../../runtime/0.9.0-rc4-lite1/) | Vodka 0.9.0 RC4 | [279ec1a63a](../../runtime/0.9.0-rc4-lite1/VERSION.json) | L’attente est mesurée jusqu’à la sortie de file. Les relevés précédents allaient jusqu’au début du travail. |
| [0.8.1-lite1](../../runtime/0.8.1-lite1/) | Vodka 0.8.1 | [7c30c0326f](../../runtime/0.8.1-lite1/VERSION.json) | Version de référence des premiers essais de priorité des lectures en attente et de mesure des délais. |
| [0.5.1-lite1-r2](../../runtime/0.5.1-lite1-r2/) | Tequila 0.5.1 | [a3161c5619](../../runtime/0.5.1-lite1-r2/VERSION.json) | Choix de la langue des menus, de l’écran et du mode de fenêtre dans F10. |
| [0.5.1-lite1](../../runtime/0.5.1-lite1/) | Tequila 0.5.1 | [5a1bce1c3b](../../runtime/0.5.1-lite1/VERSION.json) | Sur les configurations à douze processeurs logiques visées, un des deux travailleurs reste disponible pour les pipelines demandés par le rendu. |
| [0.0.5-rc.2](../../runtime/0.0.5-rc.2/) | Larp More Better 0.6.3 | [a39a361897](../../runtime/0.0.5-rc.2/VERSION.json) | Placement de la fenêtre sur l’écran demandé avant le passage en plein écran sans bordure. |
| [0.0.5-rc.1](../../runtime/0.0.5-rc.1/) | Larp More Better 0.6.3 | [80f3252167](../../runtime/0.0.5-rc.1/VERSION.json) | Recherche en un seul passage d’une lecture prioritaire et d’une autre lecture admissible si la mémoire temporaire est occupée. |
| [0.0.4](../../runtime/0.0.4/) | Larp More Better 0.6.3 | [bd962fd9ef](../../runtime/0.0.4/VERSION.json) | Essai de chevauchement CPU et GPU et analyse des temps d’image. Étape de recherche sans publication séparée. |
| [0.0.3](../../runtime/0.0.3/) | Larp More Better 0.6.3 | [343211a87e](../../runtime/0.0.3/VERSION.json) | Intégration du moteur vérifié avec gestion des profils et des caches. |
| [0.0.2-test.1](../../runtime/0.0.2-test.1/) | Vodka 0.7.5 | [1578edc1e6](../../runtime/0.0.2-test.1/VERSION.json) | Essai d’un correctif amont avec trace DirectStorage facultative. |
| [0.0.2](../../runtime/0.0.2/) | Vodka 0.7.5 | [8e7383208f](../../runtime/0.0.2/VERSION.json) | Préparation du moteur Windows autonome et contrôle de ses dépendances. |

## Retrouver la documentation historique

- **LMB** · [Intégration 2.0](../../runtime/0.9.0-lite1/docs/MZZ-VICE-2.0.md), [2.1 sous Windows](../vice-2.1-lmb.md), [correctif 2.2](../vice-2.2-lmb.md), [2.3](../../runtime/0.9.0-lite1/docs/MZZ-VICE-2.3.md) et [essais RC1 et RC2](../../runtime/0.9.0-lite1/docs/MZZ-VICE-2.3-RC.md). La 2.0 utilise la base amont sans modification du moteur.
- **Vodka** · [Provenance](../../runtime/1.1/ATTRIBUTION.md), [notifications de la 1.1](../../runtime/1.1/docs/MZZ-VICE-1.1.md) et [gestion des lectures](../../runtime/0.9.0-lite1/docs/MZZ-STREAMING.md).
- **Premières versions** · [Tequila](../../runtime/0.5.1-lite1-r2/), [essai 0.0.4](../../runtime/0.0.4/) et [moteur Windows autonome](../../runtime/0.0.2/MZZ-ENGINE.md). La 0.0.4 conserve l’expérience de la branche de travail. Elle n’est pas déclarée stable.
- **Ancien index** · [Notes par version](../../runtime/0.9.0-lite1/docs/VERSIONS.md) et [crédits](../../runtime/0.9.0-lite1/ATTRIBUTION.md). Ces documents transversaux étaient conservés avec le dernier état de la branche principale historique. Leurs titres peuvent couvrir plusieurs générations.

Chaque dossier conserve sa licence et les crédits présents à cette révision. Les instructions d’installation et les liens de téléchargement des anciens guides sont historiques. Pour l’usage actuel, suivre le [guide Windows](../installation-windows.md). Les temps de chargement, la compatibilité des mods et les résultats en jeu doivent être vérifiés sur la version réellement exécutée.
