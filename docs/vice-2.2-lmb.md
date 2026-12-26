# MZZvice 2.2 · LMB 0.9.1

Le moteur 2.2 reprend [Larp More Better 0.9.1](https://github.com/larp-more-better/larp-more-better/releases/tag/v0.9.1), révision amont `8e9044a`. Le moteur reste local. La release Windows du launcher ne fournit ni le jeu, ni les bibliothèques du moteur.

## Ce qui change

Le hotfix amont vise les traînées derrière les véhicules, les points lumineux en intérieur, les anneaux sur les reflets, les déchirures de la mini-carte avec génération d’images et les vidéos noires. L’option de saut de l’introduction doit laisser les vidéos du jeu fonctionner. L’effet visuel reste à vérifier en session. Le moteur conserve le format de cache `v090-1` et l’interface des shaders en version 9. L’amont annonce la mise à jour d’un pipeline au premier lancement. Aucun effacement de cache n’est prévu.

## Ordre de migration

1. Installer VI Mzz Launcher 2.1.4 ou ultérieur. Conserver une copie vérifiée de Data et les fichiers de la version 2.1.
2. Mettre à jour le paquet local dans son emplacement existant. Le nom interne `mzz-lmb-090` identifie cet emplacement historique. La version affichée vient du manifeste. Le chemin du moteur, la progression, les textures préparées et les préférences restent les mêmes.
3. Vérifier la version, la partie, l’écran et les mods avec le contrôle hors jeu. Le profil NVIDIA doit viser le programme de rendu. VISE et le module Spotify restent indépendants de la mise à jour.
4. Lancer manuellement. Confirmer les deux packs, la mini-carte, la lecture vidéo et la sortie choisie. Les réponses aux demandes de packs sont attribuées à la bibliothèque de cette session. Une ancienne réponse ne confirme pas une nouvelle session. La sélection locale et les acquisitions dans une partie ne prouvent aucun achat.

En cas d’échec, fermer les applications et rétablir les fichiers de la 2.1 avec leur manifeste et leur pointeur actif. Le launcher 2.1.4 lit aussi la 2.1. Ne jamais écraser une partie récente. Voir le [contrat précédent](vice-2.1-lmb.md) et les [mises à jour Windows](mises-a-jour.md).
