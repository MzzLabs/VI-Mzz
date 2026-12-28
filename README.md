# VI Mzz Launcher

**Choisissez le moteur, la partie et l’écran depuis une seule application Windows.** Le bouton **Jouer** et le raccourci de jeu relisent les mêmes choix. Une fois les fichiers installés, la bibliothèque reste utilisable hors ligne.

[Installer la version stable](https://github.com/MzzLabs/VI-Mzz/releases/latest) · [Guide Windows](docs/installation-windows.md) · [Documentation](docs/README.md) · [Sources des moteurs](runtime/) · [Historique](CHANGELOG.md)

## Choisir une version

| Vous voulez… | Point de départ | Ce que vous obtenez |
|---|---|---|
| Installer le launcher sur Windows | [Dernière version publiée](https://github.com/MzzLabs/VI-Mzz/releases/latest) | Le canal signé propose **2.1.5** à la date de la migration. L’installation conserve vos moteurs. |
| Compiler les fonctions récentes | [Launcher 2.1.9](#compiler-et-tester) | Copies de progression, extensions locales et mesures de session. |
| Étudier la version en essai | [Mzz Vice 3.0 RC1](runtime/3.0-rc1/) · [Guide](docs/runtime/3.0-rc1.md) | Sources basées sur Vodka Continued 1.1.3. [Essai de 1 h 41 sur Ryzen 5 5500 et RTX 3060](docs/runtime/3.0-rc1-conduite.md). |
| Comprendre une ancienne installation | [Table des versions](docs/VERSIONING.md) · [Historique du moteur](docs/runtime/README.md) | Bases techniques, changements, crédits et état des tests par version. |

Le numéro en bas à gauche identifie le launcher. **Accueil → Configuration → Runtime actif** indique le moteur. Ces deux versions évoluent indépendamment dans ce dépôt. Publier du code dans `runtime/` ne modifie aucun fichier installé sur le PC.

## Avant de jouer

1. Dans **Runtimes**, choisissez un moteur installé et vérifié. Le jeu et les dépendances externes restent à fournir séparément.
2. Dans **Mods**, sélectionnez la partie à reprendre. Vérifiez le dossier dans **Data** avant de créer une copie ou de tester un nouveau module.
3. Dans **Paramètres**, choisissez l’écran. Sur **Accueil**, contrôlez le profil graphique et la dernière sauvegarde.
4. Cliquez sur **Jouer**. Pour un diagnostic, comparez les [réglages et mesures de la même session](docs/diagnostics.md).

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

## Garder ses réglages d’une version à l’autre

- Dans **Mods**, reprenez la partie principale ou faites une copie pour une expérience indépendante. La progression, les succès et le dossier ouvert dans Data suivent la sélection. Une copie ne fusionne jamais ses progrès dans l’original.
- Dans **Runtimes**, choisissez un profil NVIDIA d’application existant. Le launcher vise le programme qui dessine les images. Il conserve les associations concurrentes et ne modifie aucun réglage global du pilote.
- Dans **Paramètres**, choisissez l’écran. Avec MZZvice 2.1 et 2.2, le launcher identifie aussi la sortie vidéo et contrôle la position de la fenêtre au démarrage. Si l’écran manque, le principal prend le relais pour ce lancement.
- Les demandes des packs et la réponse effective du moteur restent deux informations distinctes. Les succès exigent toujours une preuve. Les mods disponibles dépendent du moteur.

## Mises à jour

L’[annonce stable signée](updates/launcher-stable.json) indique la version proposée. Vous pouvez différer l’installation ou utiliser le même installateur manuellement. Consultez le [protocole de publication et de retour arrière](docs/mises-a-jour.md).

## Compiler et tester

Installez Rust stable, Visual Studio Build Tools avec la charge C++ x64, le SDK Windows, Node.js et WebView2. Ouvrez PowerShell à la racine du dépôt.

~~~powershell
node tools/test-vice-rc1.cjs
node tools/test-vice30-mods.cjs
cargo check --locked --features custom-protocol --manifest-path src-tauri/Cargo.toml
cargo test --release --locked --features custom-protocol --manifest-path src-tauri/Cargo.toml
cargo build --release --locked --features custom-protocol --manifest-path src-tauri/Cargo.toml
~~~

Ces commandes ciblent le launcher. Pour un moteur, suivez le [guide des sources et des dépendances](docs/runtime/construire.md). Les [règles de contribution](CONTRIBUTING.md) expliquent comment ajouter une version sans déplacer les précédentes.

## Documentation

- [Toutes les fonctionnalités](docs/FONCTIONNALITES.md)
- [Installation Windows](docs/installation-windows.md)
- [Intégration Mzz Vice 2.0](docs/vice-2.0-lmb.md)
- [Frame Generation ×2](docs/vice-2.0-mfg-fgx2.md)
- [Diagnostics et rapports de bug](docs/diagnostics.md)
- [Trophées Vice 1.1](docs/vice-1.1-trophies.md)
- [Mises à jour signées](docs/mises-a-jour.md)
- [Politique de version](docs/VERSIONING.md)
- [Lancement](LAUNCH.md)
- [Provenance](PROVENANCE.md) et [notices tierces](THIRD-PARTY-NOTICES.md)
- [Changelog](CHANGELOG.md)
- [Versions et sources du moteur](docs/runtime/README.md)

## Crédits et licence

VI Mzz Launcher est distribué sous GPL-3.0-or-later. Merci aux équipes de Larp More Better et aux contributeurs des projets mentionnés dans les notices. La documentation du moteur distingue les adaptations locales de la base amont.
