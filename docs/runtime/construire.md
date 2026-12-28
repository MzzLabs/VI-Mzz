# Préparer les sources d’un moteur

[Catalogue des versions](README.md) · [Compiler uniquement le launcher](../../README.md#compiler-et-tester)

Le dossier `runtime/` ne contient que des versions. Pour travailler sur une seule génération, utilisez une copie de développement distincte du dossier de jeu. Exemple sous PowerShell avec Git récent, Windows x64, Python 3.11 ou plus récent, Rust via rustup, les outils C++ de Visual Studio et le SDK Windows.

~~~powershell
git clone --filter=blob:none --sparse https://github.com/MzzLabs/VI-Mzz.git
Set-Location VI-Mzz
git sparse-checkout set ui src-tauri tools docs runtime/3.0-rc1
Get-Content runtime/3.0-rc1/VERSION.json
~~~

## Rassembler les dépendances

La RC1 reprend [Vodka Continued 1.1.3](https://codefloe.com/ClemEsBot1/vodka-continued). Utilisez un exemplaire de la base correspondante dont vous disposez légalement. La liste `external_files` associe chaque fichier requis pour reconstituer l’arborescence à son SHA-256. Certains éléments, comme les icônes de l’interface amont, ne servent pas à toutes les cibles. Le dépôt ne fournit aucun fichier du jeu et n’installe aucun moteur automatiquement.

Dans les commandes suivantes, adaptez la variable au dossier qui contient les sous-dossiers de la base. La première commande Python simule la copie. La deuxième ajoute uniquement les fichiers manquants dont l’empreinte est conforme. La dernière vérifie la copie sans consulter le dossier d’origine.

~~~powershell
$origine = 'D:\Sources\vodka-continued-1.1.3'
python -B tools/prepare-runtime.py runtime/3.0-rc1 --from-dir $origine --check
python -B tools/prepare-runtime.py runtime/3.0-rc1 --from-dir $origine
python -B tools/prepare-runtime.py runtime/3.0-rc1 --check
~~~

Si une empreinte diffère, vérifiez la révision de la base. L’outil refuse de remplacer un fichier différent. Pour les versions avec `submodules`, placez d’abord chaque dépôt à l’emplacement indiqué, sur la révision indiquée et sans changement local. L’outil ne télécharge rien. Les dépendances de compilation propres à chaque génération restent décrites dans son README.

## Compiler la 3.0 RC1

~~~powershell
Set-Location runtime/3.0-rc1
cargo check --release --locked -p larp
cargo build --release --locked -p larp --bin vodka -j 2
Get-FileHash target/release/vodka.exe -Algorithm SHA256
~~~

Les commandes Cargo peuvent nécessiter un accès réseau pour les dépendances Rust. Le résultat est une compilation locale. Conservez son empreinte et testez-le séparément avant toute intégration. Un binaire recompilé peut différer du binaire déjà reconnu par le launcher. Ne remplacez pas l’exécutable installé à la main. Aucun de ces contrôles ne valide une session de jeu.
