# Identifier le launcher et le moteur

Le numéro en bas à gauche indique la version de **VI Mzz Launcher**. Sur l’accueil, **Configuration → Runtime actif** indique le moteur qui sera lancé par **Jouer** et par le raccourci du jeu. Le profil **Stable** désigne les réglages graphiques. Le canal **stable** désigne la mise à jour du launcher.

## Repères par version du moteur

Le tableau donne les versions associées lors de chaque étape. Un launcher peut reconnaître plusieurs moteurs. Les lignes ne constituent pas une liste de téléchargements.

| Moteur | Base | Launcher associé | Changement visible |
|---|---|---|---|
| [Mzz Vice 3.0 RC1](runtime/3.0-rc1.md) | Vodka Continued 1.1.3 | 2.1.9, sources | Régulation du travail anticipé et mesures du streaming. |
| [Vodka Continued 1.1.3](vodka-continued.md) | Continued | 2.1.8 et 2.1.9, sources | Lancement direct et profils F10. |
| [MZZvice 2.3 RC2](vice-2.3-rc.md) | LMB 0.9.1 | 2.1.7, sources | Comparaison entre distribution seule, logique RC1 et mode adaptatif. Résumé en fin de session. |
| [MZZvice 2.3 RC1](vice-2.3-rc.md) | LMB 0.9.1 | 2.1.6, sources | Contrôle de l’exécutable et de sa bibliothèque. Les relevés distinguent le démarrage de la dernière image mesurée. |
| [MZZvice 2.3 initial](vice-2.3.md) | LMB 0.9.1 | 2.1.5 | Choix de la régulation des textures et des matériaux pour le moteur local reconnu. |
| [MZZvice 2.2](vice-2.2-lmb.md) | LMB 0.9.1 | 2.1.4 | Les réponses des packs suivent la bibliothèque chargée. La première session établit son propre état. |
| [MZZvice 2.1](vice-2.1-lmb.md) | LMB 0.9.0 | 2.1.1 à 2.1.3 | Lancement natif. La 2.1.2 synchronise le raccourci, l’écran et le profil NVIDIA. La 2.1.3 teste la diffusion des mêmes fonctions. |
| [Mzz Vice 2.0](vice-2.0-lmb.md) | LMB 0.8.1 | 2.0.0 | Profils natifs avec leurs dossiers de données et de cache. |
| [Mzz Vice 1.1](vice-1.1-trophies.md) | VODKA 0.9.2 | 1.1.69 | Aperçu des notifications et suivi des trophées sur les sauvegardes confirmées. |
| Mzz Vice 1.0 | VODKA 0.9.2 | 1.1.68 | Première intégration des notifications en jeu. |

LMB signifie Larp More Better. RC désigne une version candidate. Les fonctions de notification des versions 1.x dépendent de leur moteur. Leur présence dans l’historique ne garantit pas leur disponibilité sous LMB.

## Après une mise à jour

1. Vérifiez le numéro du launcher, puis le moteur dans **Runtimes**. Installer le launcher conserve la version du moteur déjà présente.
2. Contrôlez la partie sélectionnée dans **Mods**, son dossier dans **Data** et l’écran dans **Paramètres**. Le choix du profil graphique est indépendant de la partie.
3. Si une option RC2 manque, vérifiez les deux versions avant de modifier un réglage. Le launcher 2.1.7 reconnaît aussi la RC1. Un même nom de dossier ou d’exécutable peut servir à plusieurs révisions.
4. Dans **Ultimate**, distinguez la demande au prochain lancement de la réponse du moteur pour la session. Une nouvelle bibliothèque peut n’avoir encore aucune réponse.

## Publication

Le nom et l’identifiant Windows du launcher restent stables. `Cargo.toml`, `Cargo.lock` et `tauri.conf.json` portent sa version. Une release stable utilise le tag `vX.Y.Z`. Le [manifeste signé](../updates/launcher-stable.json) indique la version diffusée. La branche principale et les essais locaux peuvent être plus récents.

[Notes du moteur](runtime/README.md) · [Historique du launcher](../CHANGELOG.md) · [Publication et restauration](mises-a-jour.md)
