# VI Mzz Launcher

**Une seule installation Windows, un raccourci de jeu, une partie que vous choisissez.** Le bouton Jouer et le raccourci Grand Theft Auto VI relisent le runtime actif, le profil graphique, l’écran et les options enregistrées. Vous pouvez jouer hors ligne avec les fichiers déjà installés. Le launcher et le moteur se mettent à jour séparément.

[Installer le launcher](https://github.com/MzzLabs/VI-Mzz/releases/latest) · [Guide Windows](docs/installation-windows.md) · [Quel moteur est actif ?](docs/VERSIONING.md) · [Profil Stable](docs/vice-2.3.md) · [Notes de version](CHANGELOG.md)

**VI Mzz Launcher 2.1.5** relit les paramètres de génération d’images enregistrés par LMB dans F10 au prochain lancement du profil Stable. Dans **Paramètres → Avancé**, comparez les choix du prochain lancement et les derniers relevés disponibles pour le même moteur. Un essai des ombres locales utilise une copie isolée de la configuration.

## Quel moteur est actif ?

Lisez **Accueil → Configuration → Runtime actif**. Le numéro en bas à gauche identifie le launcher. Par exemple, après la mise à jour vers **2.1.5**, voir **MZZvice 2.2** sur l’accueil est normal. L’installateur Windows conserve le moteur, les caches et la partie sélectionnée.

| Launcher | Moteur associé à cette étape | Ce qui change |
|---|---|---|
| [2.1.5 publié](https://github.com/MzzLabs/VI-Mzz/releases/tag/v2.1.5) | [MZZvice 2.2](docs/vice-2.2-lmb.md) ou [premier candidat 2.3](docs/vice-2.3.md) installé séparément | Le profil Stable relit F10. Les réglages adaptatifs dépendent du moteur détecté. |
| 2.1.6 local | MZZvice 2.3 RC1 | Le launcher distingue le plafond demandé du budget de chargement observé. |
| 2.1.7 local | MZZvice 2.3 RC2 | Deux modes de comparaison isolent la distribution des lectures. Un résumé local est produit après la partie. |

Les deux dernières lignes décrivent des essais locaux. Leur effet sur la conduite reste à vérifier pour la RC2. [Versions et compatibilité](docs/VERSIONING.md) · [Guide des essais RC1 et RC2](docs/vice-2.3-rc.md) · [Notes du moteur](https://github.com/MzzLabs/Mzz-Engine)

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
- [Intégration Mzz Vice 2.0](docs/vice-2.0-lmb.md)
- [Frame Generation ×2](docs/vice-2.0-mfg-fgx2.md)
- [Diagnostics et rapports de bug](docs/diagnostics.md)
- [Trophées Vice 1.1](docs/vice-1.1-trophies.md)
- [Mises à jour signées](docs/mises-a-jour.md)
- [Politique de version](docs/VERSIONING.md)
- [Lancement](LAUNCH.md)
- [Provenance](PROVENANCE.md) et [notices tierces](THIRD-PARTY-NOTICES.md)
- [Changelog](CHANGELOG.md)
- [Runtime Mzz Vice, dépôt séparé](https://github.com/MzzLabs/Mzz-Engine)

## Crédits et licence

VI Mzz Launcher est distribué sous GPL-3.0-or-later. Merci aux équipes de Larp More Better et aux contributeurs des projets mentionnés dans les notices. La documentation du moteur distingue les adaptations locales de la base amont.
