# Mzz Engine 0.0.2 Test 1 pour Windows

Ce paquet reprend le renderer Mzz Engine 0.0.2, build `mzz-0.0.2-test-pso`, basé sur VODKA 0.7.5. Le binaire de distribution `Mzz Engine.exe` conserve les octets du renderer Windows du candidat. Les fichiers du titre viennent de votre propre installation compatible.

## Préversion de qualification

Ce candidat protège la première liaison concurrente d’un pipeline D3D12 sur le chemin touché par les arrêts NVIDIA. Le correctif reprend la [PR VODKA #2656](https://git.gtahub.st/github/skuza-oss--vodka/pulls/2656). Le test A/B peut désactiver cette protection avec `LARP_PSO_FIRST_BIND_LOCK=0`. La trace ciblée de DirectStorage s’active avec `MZZ_STREAMING_TRACE=1`. Une copie de cache DirectStorage peut être sélectionnée séparément via `MZZ_DSTORAGE_CACHE_DIR` avec un chemin absolu.

Le test de démarrage hors jeu a réussi. La qualification en gameplay et la comparaison avec VODKA 0.7.6 sont en cours.

## Mise en route autonome

1. Extrayez le ZIP dans un dossier accessible en écriture. Dans PowerShell, exécutez `.\scripts\get-runtimes.ps1 -Destination .\bin -Components D3D12,SDL3`. Ajoutez `DLSS` ou `FSR` si votre installation utilise ces fonctions. Le script amont télécharge les composants auprès de leurs distributeurs et vérifie leurs empreintes.
2. Exécutez `.\bin\Mzz Engine.exe --help` pour voir les commandes. Dans PowerShell, utilisez l’opérateur `&` car le nom contient un espace.

```powershell
$game = 'D:\Jeux\Mon installation\game_scarlett_master.exe'
& '.\bin\Mzz Engine.exe' inspect $game
& '.\bin\Mzz Engine.exe' run $game --console series-s
& '.\bin\Mzz Engine.exe' run $game --console series-s --execute
```

La commande sans `--execute` prépare et vérifie les imports. Celle avec `--execute` démarre le titre. F10 ouvre les réglages natifs. Pour la qualification du candidat, gardez la génération d’images désactivée. Les dossiers `data` et `cache` peuvent être configurés via `LARP_DATA_DIR` et `LARP_CACHE_DIR`. Le jeu, les sauvegardes et les caches se trouvent hors du paquet.

## Avec VI Mzz Launcher

Dans Runtimes, installez un paquet contenant le renderer et son manifeste, puis sélectionnez le dossier du jeu et un profil. Le launcher transmet la configuration, les chemins de données et de cache et les arguments au renderer. Le chemin du processus peut être adapté par le launcher pour l’association NVIDIA, avec contrôle d’empreinte.

## Sources et compilation

Les sources correspondantes sont attachées à la release, avec les instructions et les licences d’origine. Installez Rust selon `rust-toolchain.toml`, les outils Visual Studio C++ x64, le SDK Windows et DXC. Le [README amont](README.md) détaille les composants et les commandes de diagnostic.

```powershell
$env:VODKA_BUILD_ID = 'mzz-0.0.2-test-pso'
cargo build --release --locked -p larp --bin vodka
```

L’artefact Cargo est `target/release/vodka.exe`. Le nom de distribution est appliqué après compilation. Le moteur, les bibliothèques tierces et leurs crédits sont documentés dans le fichier de licence et dans le README amont.
