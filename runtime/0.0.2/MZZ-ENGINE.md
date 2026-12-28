# Mzz Engine pour Windows

Ce paquet reprend le renderer Mzz Engine 0.0.2, build `mzz-0.0.2-native-general`, basé sur VODKA 0.7.5. Le binaire de distribution `Mzz Engine.exe` conserve les octets du renderer Windows qualifié. Les fichiers du titre viennent de votre propre installation compatible.

## Mise en route autonome

1. Extrayez le ZIP dans un dossier accessible en écriture. Dans PowerShell, exécutez `.\scripts\get-runtimes.ps1 -Components D3D12,SDL3`. Ajoutez `DLSS` ou `FSR` si votre installation utilise ces fonctions. Le script amont télécharge les composants auprès de leurs distributeurs et vérifie leurs empreintes.
2. Exécutez `.\Mzz Engine.exe --help` pour voir les commandes. Dans PowerShell, utilisez l’opérateur `&` car le nom contient un espace.

```powershell
$game = 'D:\Jeux\Mon installation\game_scarlett_master.exe'
& '.\Mzz Engine.exe' inspect $game
& '.\Mzz Engine.exe' run $game --console series-s
& '.\Mzz Engine.exe' run $game --console series-s --execute
```

La commande sans `--execute` prépare et vérifie les imports. Celle avec `--execute` démarre le titre. F10 ouvre les réglages natifs. La génération d’images est désactivée par défaut. Les dossiers `data` et `cache` peuvent être configurés via `LARP_DATA_DIR` et `LARP_CACHE_DIR`. Le jeu, les sauvegardes et les caches se trouvent hors du paquet.

## Avec VI Mzz Launcher

Dans Runtimes, installez un paquet contenant le renderer et son manifeste, puis sélectionnez le dossier du jeu et un profil. Le launcher transmet la configuration, les chemins de données et de cache et les arguments au renderer. Le chemin du processus peut être adapté par le launcher pour l’association NVIDIA, avec contrôle d’empreinte.

## Sources et compilation

Les sources correspondantes sont attachées à la release, avec les instructions et les licences d’origine. Installez Rust selon `rust-toolchain.toml`, les outils Visual Studio C++ x64, le SDK Windows et DXC. Le [README amont](README.md) détaille les composants et les commandes de diagnostic.

```powershell
$env:VODKA_BUILD_ID = 'mzz-0.0.2-native-general'
cargo build --release --locked -p larp --bin vodka
```

L’artefact Cargo est `target/release/vodka.exe`. Le nom de distribution est appliqué après compilation. Le moteur, les bibliothèques tierces et leurs crédits sont documentés dans le fichier de licence et dans le README amont.
