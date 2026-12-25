# VI Mzz Launcher 1.1.69

Launcher Windows x64 de MzzLabs pour les runtimes Mzz Vice, les profils graphiques, les données de jeu, les mods, les succès et les mises à jour signées.

**Projet expérimental d’optimisation associé à Mzz Vice, préparé pour RTX 3060 et CPU 6 cœurs/12 threads, avec la Ryzen 5 5500 comme configuration de référence.** Le launcher expose les politiques et les mesures du runtime ; il ne garantit aucun gain de FPS.

> **Statut au 25 décembre 2026 :** le code 1.1.69 est compilé et vérifié hors jeu. La validation en jeu est en cours. **La dernière release publique reste la 1.1.56** ; aucune release 1.1.69 n’est publiée et la chaîne de mise à jour automatique vers 1.1.69 n’est pas validée.

## Aperçu de l’interface

Les captures ci-dessous ont été prises sur la version 1.1.69 puis recadrées pour exclure les chemins personnels, PID, slots et statistiques de sauvegarde. L’interface réelle affiche les données locales de chaque utilisateur.

| Accueil | Runtimes |
|---|---|
| ![Accueil du launcher](docs/assets/launcher/01-accueil.png) | ![Runtime actif](docs/assets/launcher/02-runtimes.png) |

| Mods | Ultimate Edition |
|---|---|
| ![Gestion des mods](docs/assets/launcher/03-mods.png) | ![Packs Ultimate et Vintage](docs/assets/launcher/04-ultimate.png) |

## Fonctionnalités

| Page | Fonctions principales |
|---|---|
| **Accueil** | Lancer ou arrêter le jeu, choisir le runtime et le profil, suivre l’installation, les shaders/pipelines, la préparation graphique, la dernière sauvegarde et les succès. |
| **Runtimes** | Découvrir, importer et vérifier des runtimes, contrôler SHA-256/manifeste/dépendances/cache, activer, désactiver, stabiliser ou revenir à une version précédente, gérer le profil NVIDIA. |
| **Data** | Consulter les conteneurs et slots, sauvegarder, exporter, importer, archiver, restaurer ou supprimer avec copies vérifiées, choisir un dossier Data externe validé. |
| **Mods** | Activer les mods au prochain lancement, verrous pendant le jeu, routage des données par mod, reprise ou copie indépendante d’une partie et liens vers les projets. |
| **Ultimate** | Demander les packs Ultimate/Vintage au prochain démarrage, suivre les acquisitions et filtrer le catalogue selon la sauvegarde consultée. |
| **Succès** | Catalogue de 55 trophées, états obtenus/déduits/verrouillés/partiels, journal des chapitres et missions, recherche, filtres et progression. |
| **Paramètres** | Chemins, affichage, profils graphiques, F1, caches, logs, diagnostics, artwork, communauté et mises à jour. |

Le guide complet est dans [docs/FONCTIONNALITES.md](docs/FONCTIONNALITES.md).

## Nouveautés Vice 1.1

- Protocole de trophées lié aux **versions de sauvegarde commitées**, avec baseline silencieuse, prévention des doublons, reçus locaux bornés et preview explicite **Ctrl+Maj+F8**.
- Worker headless du launcher et overlay natif du runtime, sans WebView dans le worker ni polling des sauvegardes.
- Sélection ou restauration d’un **dossier Data externe** local, indépendant et revérifié, sans fusion des sauvegardes.
- Préflight des runtimes incomplets : un runtime actif incomplet est refusé ; les anciennes archives inactives sont listées séparément.
- Installation documentée dans l’ordre **launcher puis runtime**, avec backup et rollback.

Détails : [docs/vice-1.1-trophies.md](docs/vice-1.1-trophies.md).

## Optimisation : fait, en cours et prévu

| État | Travaux côté launcher et runtime connecté |
|---|---|
| **Fait et vérifié hors jeu** | Launcher 1.1.69, gestion des runtimes/profils/caches, worker de trophées, dossier Data externe, préflight, backup et rollback. |
| **En cours** | Validation manuelle associée à la session RTX 3060 / Ryzen 5 5500 : trophées, sauvegarde, mods, affichage, FPS natifs et frametimes. |
| **Prévu** | Exposer les résultats mesurés, ajuster les profils à partir des rapports `mzz_stream`, traiter les sujets mods/reflets/streaming, corriger la portabilité des chemins et tester la chaîne de mise à jour avant toute release. |

## Mises à jour

Le launcher consulte le manifeste stable signé, puis peut utiliser la release GitHub publique. Tout artefact doit avoir un **SHA-256 et une signature valides** ; le remplacement de l’application est délégué à l’installateur NSIS après action explicite de l’utilisateur.

- Manifeste public actuel : **1.1.56**, conservé lors de la fusion de cette branche.
- Version du code dans cette branche : **1.1.69**.
- Catalogue `updates/runtimes.json` : **vide** ; aucun runtime n’est proposé automatiquement par ce catalogue.
- Publier du code ou fusionner une PR ne publie pas une release et ne doit pas modifier le manifeste vers 1.1.69.

Voir [docs/mises-a-jour.md](docs/mises-a-jour.md) pour le fonctionnement et le protocole de test restant.

## Compiler et tester

Prérequis : Rust, Visual Studio Build Tools avec la charge C++ x64, SDK Windows, Node.js et WebView2. Depuis `src-tauri` :

```powershell
cargo check --locked --features custom-protocol -j 2
cargo test --release --locked --features custom-protocol -j 2 -- trophies save_reader:: save_progress:: mods larp:: ultimate:: ultimate_runtime:: runtime_manager:: integration::crash_context integration::abnormal_renderer_exit library_preflight_skips_only_incomplete_inactive_runtimes --test-threads=2
cargo build --release --locked --features custom-protocol -j 2
```

Vérifier également la syntaxe des scripts UI depuis la racine avec `Get-ChildItem ui/*.js | ForEach-Object { node --check $_.FullName }`. Les commandes d’installation NSIS et de signature sont celles du workflow de release ; elles ne sont pas exécutées par cette documentation.

## Documentation

- [Toutes les fonctionnalités](docs/FONCTIONNALITES.md)
- [Installation Windows](docs/installation-windows.md)
- [Trophées Vice 1.1](docs/vice-1.1-trophies.md)
- [Mises à jour signées](docs/mises-a-jour.md)
- [Politique de version](docs/VERSIONING.md)
- [Lancement](LAUNCH.md)
- [Provenance](PROVENANCE.md) et [notices tierces](THIRD-PARTY-NOTICES.md)
- [Changelog](CHANGELOG.md)
- [Runtime Mzz Vice, dépôt séparé](https://github.com/MzzLabs/Mzz-Engine)

## Crédits et licence

**GPL-3.0-or-later.** Le launcher est un développement MzzLabs évoluant depuis la génération 0.6.x. **Mzz Vice 1.1 est une reprise indépendante du code VODKA 0.9.2, maintenue par MzzLabs. Les crédits et notices des projets d’origine sont conservés dans la documentation.** VODKA est crédité à skuza et ses contributeurs ; les bases larp/VIctory/Darner et les autres projets intégrés sont crédités dans le dépôt du runtime.

Le catalogue de trophées et le journal citent **Save Garage**, PSNProfiles et GamesRadar. Le catalogue communautaire utilise **PortWatch VI**. Les mods connectés sont crédités dans [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md) : Spotify Radio, ViceGarage, ViceGaragePics, Kerosene, Chainsaw, Homestead, Leonida Exchange, Companion Pets et VISE. Tauri et les dépendances Rust conservent leurs licences.

Grand Theft Auto et les marques associées appartiennent à leurs propriétaires. Ce projet est indépendant et n’est affilié ni à Rockstar Games ni à Take-Two Interactive. Aucune installation du jeu, sauvegarde, cache ou clé privée n’est incluse. Les captures documentaires sont limitées à l’interface et aux éléments graphiques qu’elle affiche.
