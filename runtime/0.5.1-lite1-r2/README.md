> **VI Mzz · 0.5.1-lite1-r2** · Base Tequila 0.5.1 · [Révision et fichiers externes](VERSION.json) · [Catalogue](../../docs/runtime/README.md) · [Préparation](../../docs/runtime/construire.md)
>
> La documentation d’origine ci-dessous décrit son époque et peut mentionner d’autres versions. Vérifiez la base et la révision dans le manifeste de ce dossier.

---

# Mzz Engine · VI Mzz Lite 1 R2 · Tequila v0.5.1

**Fork indépendant de [Tequila v0.5.1](https://github.com/recompdev/tequila/releases/tag/v0.5.1) pour Windows x64, maintenu par MzzLabs.** Cette première variante cible les pointes de charge CPU quand une scène demande de nouveaux pipelines graphiques. Elle s’adresse en particulier aux machines à 12 processeurs logiques, comme le Ryzen 5 5500.

[Correctif Mzz](https://github.com/MzzLabs/VI-Mzz/blob/main/docs/runtime/README.md) · [Compilation et comparaison](#compiler-et-tester) · [Documentation Tequila](README.tequila.md) · [Crédits](ATTRIBUTION.md) · [Licence](LICENSE)

> **État du 21 décembre 2026** — Compilation Release et vérifications hors jeu réussies. Les gains en conduite et la stabilité en session prolongée restent à mesurer. La branche principale contient le code source. Le jeu, les sauvegardes, les caches et les modules tiers installés séparément ne sont pas distribués ici.

## Lite 1 R2

Dans F10, ouvrez **Général** pour régler la langue des menus (français ou anglais), l’écran Windows et le mode de fenêtre. Le plein écran sans bordure et le mode fenêtré utilisent le mécanisme natif du moteur. La langue du jeu reste indépendante. Le logo VI Mzz Lite apparaît également dans F9 et pendant la préparation des pipelines.

Le launcher peut transmettre le périphérique Windows via `MZZ_MONITOR`. La sélection manuelle réussie et la langue sont conservées dans `mzz-monitor.txt` et `mzz-ui-language.txt` sous `LARP_DATA_DIR`. Le moteur conserve le traducteur et le format du cache de Lite 1. Le changement physique d’écran et le comportement en jeu restent à confirmer en session.

Le correctif R1 est inclus. Il permet une pointe de compilation bornée au démarrage avec `mzz-startup.on` et conserve les optimisations CPU quand le seul module chargé est la radio compatible avec `mods/mzz-radio-cpu.on`. Le module radio est distribué séparément.

### Archive Windows x64

Décompressez l’archive dans un dossier distinct. Le binaire se trouve dans `bin/tequila.exe`. Pour une installation neuve, utilisez le script amont `bin/scripts/get-runtimes.ps1` pour obtenir les dépendances directement auprès des éditeurs avant de sélectionner le moteur dans le launcher. L’archive exclut les DLL propriétaires. Conservez votre installation et vos données précédentes jusqu’à validation de la nouvelle version.

## Ce que change Lite 1

Lorsqu’une voiture arrive dans un quartier dense, le moteur peut préparer des pipelines à l’avance pendant que le rendu en réclame d’autres pour l’image courante. Si les deux travailleurs compilent déjà en arrière-plan, une demande immédiate peut attendre. Lite 1 garde le deuxième travailleur disponible pour les demandes du rendu.

| Situation | Tequila 0.5.1 | Mzz Lite 1 |
|---|---|---|
| En jeu, 12 processeurs logiques, plafonds automatiques de 2 et 2 | Jusqu’à 2 travaux anticipés | Jusqu’à 1 travail anticipé |
| Demandes du rendu dans ce cas | Jusqu’à 2 en parallèle | Jusqu’à 2 en parallèle |
| Chargement initial et préparation en masse | Politique Tequila | Inchangée |
| Autre nombre de processeurs logiques ou plafonds explicites | Politique Tequila | Inchangée |

Le total reste limité à deux dans le cas ciblé. Le premier travailleur peut traiter les deux types de travail. Le second sert uniquement les demandes immédiates. La règle utilise le parallélisme disponible que rapporte Rust, sans détecter la marque du CPU. Elle reprend le signal de jeu de Tequila, avec un seuil de 1 000 appels de dessin par image.

**Compromis à vérifier** — La file des compilations anticipées peut avancer moins vite. Une baisse des saccades sans perte de débit reste une hypothèse. Ce changement ne modifie ni la priorité des lectures DirectStorage, ni les shaders, ni la qualité des textures. Une route floue ne suffit pas à identifier une attente de compilation.

Le code et le test sont dans [make.rs](crates/larp-gpu/src/pipeline/make.rs). Rechercher `mzz_caps` et `mzz_preserves_demand_and_overrides`. La trace `Mzz tequila v0.5.1 Lite 1 gameplay pipeline limits` indique les plafonds calculés. Le couple `(1, 2)` désigne un travailleur généraliste et deux travailleurs admissibles au total pour les demandes immédiates.

## Ce que nous reprenons de Tequila

- [Tequila 0.5.0](https://github.com/recompdev/tequila/releases/tag/v0.5.0) a intégré les lectures prioritaires, la protection des ressources en cours de transfert et la reprise de lectures incomplètes.
- [Tequila 0.5.1](https://github.com/recompdev/tequila/releases/tag/v0.5.1) a réparti une partie de la gestion mémoire GPU entre plusieurs threads CPU, réduit les copies redondantes et revu les préréglages graphiques.
- Le dossier [launcher](launcher/) contient le launcher amont. [VI Mzz Launcher](https://github.com/MzzLabs/VI-Mzz) est un projet distinct. Les profils de comparaison sont des réglages de déploiement, sans modification des valeurs graphiques par défaut dans le moteur.

## Compiler et tester

Sous Windows x64, prévoir Rust via rustup, les outils de compilation MSVC, le SDK Windows, LLVM/Clang et `dxc.exe`. La [chaîne Rust](rust-toolchain.toml) est fixée par le dépôt. Exécuter à la racine du projet dans PowerShell.

```powershell
cargo check --locked -p larp
cargo test --locked -p larp-gpu --lib -- mzz:: overlay::tequila_ui:: overlay::tequila_perf:: mzz_preserves pipeline::make::tests mips:: --test-threads=3
cargo test --locked -p larp-hle --lib -- settings::menu:: dstorage:: --test-threads=3
$env:TEQUILA_BUILD_ID = "0.5.1-lite1-r2"
cargo build --release --locked -p larp --bin tequila
.\target\release\tequila.exe --version
```

Le nom du binaire et la version Cargo restent ceux de Tequila. La variable de compilation identifie la variante dans les journaux. Les [instructions amont](README.tequila.md) décrivent les composants facultatifs. Le programme de mise à jour amont suit Tequila et peut remplacer une compilation personnalisée.

| Vérification locale | Résultat |
|---|---|
| GPU, gestion des textures et pipelines | 177 réussis, 4 ignorés |
| DirectStorage | 111 réussis, 2 ignorés |
| Liaison sans exécuter le titre | Aucun import manquant signalé |
| Comparaison en jeu avec Tequila 0.5.1 | En attente |

## Comparer les deux politiques

Dans le processus qui lance le moteur, définir `$env:MZZ_STOCK_PSO = "1"` pour reprendre la politique amont, puis relancer. Pour réactiver Lite, exécuter `Remove-Item Env:MZZ_STOCK_PSO -ErrorAction SilentlyContinue` avant le démarrage suivant. **La présence de la variable suffit**, même si elle vaut zéro. Une valeur explicite de `LARP_IN_PLAY_WORKERS` ou `LARP_IN_WORLD_PIPELINE_WORKERS` neutralise également la règle Lite. Vérifier les plafonds dans les journaux.

Le profil de référence vise un Ryzen 5 5500, une RTX 3060 12 Go, 24 Go de RAM et un SSD NVMe. Utiliser Series X, 1920 × 1080, DLAA natif, ray tracing matériel, Reflex Boost et génération d’images désactivée. Garder la même sauvegarde de départ, le même trajet et des caches déjà préparés. Tester Series S séparément.

Comparer les FPS natifs, le temps sous lequel se situent 99 % des images, les pauses de plus de 100 ms par minute et le nombre d’apparitions tardives de textures. Distinguer le premier lancement à froid des passages suivants. Pour signaler une régression, joindre la version, les plafonds consignés et les étapes de reproduction, en retirant les informations personnelles des journaux.

## Origine et crédits

Merci à **recompdev, Xmarc et aux contributeurs de Tequila** pour le moteur et sa maintenance. Leur [registre des contributions](ATTRIBUTION.md) détaille les apports de [VODKA](https://github.com/skuza-oss/vodka), larp-more-better, Whiskey, NEAT, larp-weather-fix, Beer, Darner, DarlingLucia, LarpCity et des autres projets, auteurs et testeurs. Les mentions et licences amont sont conservées.

L’[import intégral](https://github.com/MzzLabs/VI-Mzz/blob/main/docs/runtime/README.md) reproduit l’arbre du [commit Tequila b24b3df](https://github.com/recompdev/tequila/commit/b24b3df8021749b280ef3bd9b062e6afbb37877d). Le [commit Lite 1](https://github.com/MzzLabs/VI-Mzz/blob/main/docs/runtime/README.md) contient les sources de la compilation testée. L’[ancienne base 0.0.5 RC2](https://github.com/MzzLabs/VI-Mzz/blob/main/docs/runtime/README.md) reste accessible dans l’historique.

Distribution sous [GNU GPL v3 ou ultérieure](LICENSE), sous réserve des licences propres aux composants tiers.
