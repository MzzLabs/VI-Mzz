> **VI Mzz · 0.9.0-lite1** · Base Vodka 0.9.0 · [Révision et fichiers externes](VERSION.json) · [Catalogue](../../docs/runtime/README.md) · [Préparation](../../docs/runtime/construire.md)
>
> La documentation d’origine ci-dessous décrit son époque et peut mentionner d’autres versions. Vérifiez la base et la révision dans le manifeste de ce dossier.

---

# Mzz Engine · MZZvice

**MZZvice 2.3 RC2** est la version en essai local sur Windows, basée sur [Larp More Better 0.9.1](https://github.com/larp-more-better/larp-more-better/releases/tag/v0.9.1). Elle modifie l’ordre des lectures et la façon de préparer les textures en déplacement. Les contrôles hors jeu ont réussi. L’arrivée des routes, les collisions et la fluidité en conduite restent à vérifier.

[Notes par version du moteur](docs/VERSIONS.md) · [Détails RC1 et RC2](docs/MZZ-VICE-2.3-RC.md) · [VI Mzz Launcher](https://github.com/MzzLabs/VI-Mzz)

## Quelle version est installée ?

Ouvrez **VI Mzz Launcher → Accueil → Configuration → Runtime actif**. Le numéro en bas à gauche identifie le launcher. Sa mise à jour conserve le moteur déjà installé.

| Moteur | Base | Changement principal | Launcher associé |
|---|---|---|---|
| [2.3 RC2](docs/MZZ-VICE-2.3-RC.md) | LMB 0.9.1 | Laisse avancer certaines lectures indépendantes et sépare anticipation et charge. | 2.1.7 local |
| [2.3 RC1](docs/MZZ-VICE-2.3-RC.md) | LMB 0.9.1 | Suit les demandes en attente et les intervalles entre images. | 2.1.6 local |
| [2.3 initial](docs/MZZ-VICE-2.3.md) | LMB 0.9.1 | Adapte le chargement des détails au déplacement et aux ressources disponibles. | 2.1.5 |
| 2.2 | LMB 0.9.1 | Intègre le correctif graphique et vidéo de LMB. | 2.1.4 |
| 2.1 | LMB 0.9.0 | Passe au lancement natif de Moonshot et aux archives de textures préparées. | 2.1.1 à 2.1.3 |
| [2.0](docs/MZZ-VICE-2.0.md) | LMB 0.8.1 | Intègre LMB avec des profils et des dossiers de données distincts. | 2.0.0 |

**Disponibilité.** Les versions MZZvice 2.x décrites ici s’installent séparément en local. Les sources de la branche principale correspondent à la génération VODKA 0.9.0 Lite 1. Les compiler ne produit pas la RC2. La [release Tequila 0.5.1 Lite 1 R2](https://github.com/MzzLabs/VI-Mzz/tree/main/runtime/0.5.1-lite1-r2) appartient à une génération antérieure.

## De la première 2.3 à la RC2

La première 2.3 module le travail supplémentaire selon les ressources disponibles. La RC1 ajoute un suivi des lectures et des images. L’essai en conduite a montré que le détail d’une route pouvait arriver tard alors que le jeu continuait à afficher des images. La RC2 suit donc séparément l’attente des lectures et la régularité des images.

Avec le launcher local 2.1.7, **RC2 · Distribution seule** isole la nouvelle gestion des lectures. **Témoin · logique RC1** rétablit les règles précédentes dans la même bibliothèque. Les deux modes conservent les diagnostics de la RC2. [Comment comparer les modes](docs/MZZ-VICE-2.3-RC.md).

## Historique de MZZvice 2.2

**MZZvice 2.2** reprend le [hotfix Larp More Better 0.9.1](https://github.com/larp-more-better/larp-more-better/releases/tag/v0.9.1) au commit amont `8e9044a`. Le moteur est compilé localement avec l’adaptation du profil hors ligne de MZZvice 2.1. Les corrections graphiques et vidéo viennent de LMB. Elles concernent les traînées en mouvement, les reflets en intérieur, les textures, le HUD avec génération d’images et la lecture des vidéos. Le format du cache reste `v090-1` avec l’interface des shaders en version 9.

L’installation s’effectue après celle de [VI Mzz Launcher 2.1.4](https://github.com/MzzLabs/VI-Mzz). Le chemin de rendu, le choix de partie et les paramètres restent en place. Le launcher distingue les réponses du service XStore de chaque bibliothèque. Les confirmations de la 2.1 ne préjugent pas de la première session 2.2. La validation visuelle revient au joueur.

## Historique de MZZvice 2.1

**MZZvice 2.1** est le fork local de [Larp More Better 0.9.0 Moonshot](https://github.com/larp-more-better/larp-more-better/releases/tag/v0.9.0) utilisé avec [VI Mzz Launcher](https://github.com/MzzLabs/VI-Mzz). Cette révision conserve le rendu et le streaming de cette base. La bibliothèque locale contient une adaptation du service XStore. Les sources historiques de ce dépôt ne permettent pas de reproduire ce paquet local. Aucun exécutable 2.1 ni fichier du jeu n’est distribué ici.

## Ce qui relève du launcher

Le raccourci Grand Theft Auto VI suit le moteur choisi dans le launcher. La sélection de partie est indépendante du profil graphique. Le cache reste associé au moteur et au format pris en charge. Le profil NVIDIA commun concerne l’exécutable de rendu effectif. Un autre configurateur pourra rester responsable des graphismes si le moteur expose un contrat compatible.

À titre d’exemple, la mise à jour Windows 2.1.2 vers 2.1.3 portait uniquement sur le launcher. [Détails de l’intégration](https://github.com/MzzLabs/VI-Mzz/blob/main/docs/vice-2.1-lmb.md).

## Ce que contient ce dépôt

- Les sources du moteur historique Mzz (crates Rust) et leur documentation.
- Une copie de la distribution amont dans `launcher/`, conservée pour référence.
- Les documents de conception, de mesure et d’attribution.

Le jeu, les sauvegardes, les caches, les mesures privées et les logiciels propriétaires à installer séparément ne sont pas inclus.

## Archive de la génération 2.0

Le tableau décrit le paquet local Mzz Vice 2.0 lors de son intégration au launcher.

| Élément | Valeur |
|---|---|
| Base | **Larp More Better 0.8.1** (GPL-3.0-or-later), archive officielle vérifiée |
| Binaire | `bin/larp.exe` (x86-64-v3) ; l’alias `Grand Theft Auto VI.exe` porte la même empreinte |
| Variante Zen 5 | `bin/larp-znver5.exe`, non utilisée sur Ryzen 5 5500 |
| Cache | époque `v080-a`, `shader_hash` `1b3ed57b…` |
| Manifeste | famille `larp`, mode `verified_copy`, 32 dépendances hachées |
| Profils | référence **Series S** 1080p DLSS Qualité FG off ; **Mzz FG x2** via MFG Unlocker 1.7.3 |
| Données | `LARP_DATA_DIR` et `LARP_CACHE_DIR` propres au profil, sauvegardes copiées et vérifiées |

[Fiche technique de Mzz Vice 2.0](docs/MZZ-VICE-2.0.md).

### Fonctionnalités du launcher à la sortie de la 2.0

| Domaine | Comportement |
|---|---|
| Trophées | Les 54 drapeaux de récompenses de profil sont lus dans la sauvegarde ; 13 correspondances prouvées sont attribuées, 41 restent non résolues avec leurs preuves. Aucun faux succès. |
| Configuration | La section `[overrides]` de `lmb.toml` est alignée sur le profil de lancement ; les clés inconnues et les fins de ligne sont préservées. |
| Profils | Création et sélection depuis le launcher, isolation par `LARP_DATA_DIR`/`LARP_CACHE_DIR`. |
| Frame Generation | Profil ×2 via MFG Unlocker 1.7.3 (MIT), en plus du profil de référence FG off. |
| Intégrité | SHA-256 du binaire, du manifeste et des dépendances vérifiés avant chaque lancement. |

## Compiler les sources historiques de la branche principale

Prérequis : Rust stable, Visual Studio Build Tools (C++ x64), SDK Windows. Depuis la racine :

```powershell
cargo check --locked
cargo test --release --locked
```

Ces commandes contrôlent les sources historiques du dépôt. Le paquet Mzz Vice 2.0 utilisait directement le binaire LMB 0.8.1 vérifié séparément. Aucun paquet MZZvice 2.x n’est distribué par ce dépôt.

## Documentation

- [Mzz Vice 2.0 — paquet runtime](docs/MZZ-VICE-2.0.md)
- [Attribution et provenance](ATTRIBUTION.md)
- [Notes de version Mzz](docs/VERSIONS.md)
- [Journal amont VODKA](CHANGELOG.md)
- [Documentation d’archive de la base historique](README.vodka.md)
- [Launcher VI Mzz](https://github.com/MzzLabs/VI-Mzz)

## Crédits et licence

**GPL-3.0-or-later.** Mzz Vice 2.0 repose sur **Larp More Better 0.8.1**, distribué sous GPL-3.0-or-later et utilisé sans modification ; ses crédits et notices sont conservés dans `bin/legal` du paquet runtime. Les crédits des projets amont et des composants tiers figurent dans [ATTRIBUTION.md](ATTRIBUTION.md).

Grand Theft Auto et les marques associées appartiennent à leurs propriétaires. Ce projet est indépendant et n’est affilié ni à Rockstar Games ni à Take-Two Interactive. Aucune installation du jeu, sauvegarde, cache ou clé privée n’est incluse.
