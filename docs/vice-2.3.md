# VI Mzz Launcher 2.1.5 · Profil Stable

Ce guide concerne la 2.1.5 et le premier candidat MZZvice 2.3. Pour les essais locaux suivants, voir [RC1 et RC2](vice-2.3-rc.md).

## Au prochain démarrage

La version en bas à gauche identifie le launcher. La ligne **Runtime actif** identifie le moteur. La mise à jour du launcher ne livre aucun moteur. MZZvice 2.1 et 2.2 restent compatibles. Le candidat 2.3 dispose d’une empreinte distincte.

Dans **Paramètres → Avancé**, le panneau du profil Stable apparaît après le contrôle du moteur. Il sépare le prochain lancement du dernier démarrage relevé avec cette même bibliothèque. Un relevé peut manquer, notamment avant une première partie ou lorsque le journal ne contient pas les compteurs. Les mesures de démarrage ne décrivent pas les changements effectués en cours de partie.

- **Suivre F10** relit la génération d’images enregistrée dans `lmb.toml`. Une valeur ×2 enregistrée par le jeu l’emporte sur le ×3 historique du profil. Les choix explicites ×2 et désactivée restent disponibles.
- **Threads de rendu** laisse le moteur choisir par défaut. Les nombres proposés sont des demandes. Le nombre retenu dépend de la topologie CPU.
- **Ombres RT locales** permet un essai isolé en Low au prochain lancement. Le launcher crée une copie du TOML pour la session. Les modifications F10 faites pendant cet essai restent dans cette copie. Rétablissez **Réglage actuel** et enregistrez avant de rejouer normalement.
- Le bouton Jouer et le raccourci du jeu réutilisent les mêmes options sauvegardées. L’écran choisi reste la responsabilité du sélecteur d’affichage. Les profils nommés gardent leurs propres valeurs.

## Options réservées à MZZvice 2.3

Les modes **Adaptatif**, **Référence LMB**, **Textures seules** et **Matériaux seuls** permettent de comparer les mécanismes indépendamment. Le réglage initial est Adaptatif, plafond de 4 250 Mio et tampon des matériaux par défaut. La référence neutralise les ajustements de streaming, sans effacer les paramètres de F10. Gardez les threads en automatique pour une comparaison de référence.

Le plafond limite une extension éventuelle de la réserve au démarrage. Selon les marges de RAM, d’engagement et de mémoire graphique, l’extension peut être nulle, de 128 ou de 256 Mio. La conservation des détails et le temps consacré à leur traitement varient ensuite pendant le jeu. Le tampon des matériaux est distinct et ne représente pas la taille du cache de textures.

Pour comparer, conservez la même sauvegarde de test et la même qualité. Comparez les FPS réels sans génération puis le confort en ×2. Testez les ombres séparément. La présence des paramètres au lancement ne prouve ni un gain de performances ni une correction visuelle.

[Documentation du moteur](https://github.com/MzzLabs/Mzz-Engine/blob/main/docs/MZZ-VICE-2.3.md) · [Installation](installation-windows.md)
