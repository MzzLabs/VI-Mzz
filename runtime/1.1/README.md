> **VI Mzz · 1.1** · Base Vodka 0.9.2 · [Révision et fichiers externes](VERSION.json) · [Catalogue](../../docs/runtime/README.md) · [Préparation](../../docs/runtime/construire.md)
>
> La documentation d’origine ci-dessous décrit son époque et peut mentionner d’autres versions. Vérifiez la base et la révision dans le manifeste de ce dossier.

---

# Mzz Vice 1.1

Runtime Windows x64 maintenu par MzzLabs. **Mzz Vice 1.1 est une reprise indépendante du code VODKA 0.9.2, maintenue par MzzLabs. Les crédits et notices des projets d’origine sont conservés dans la documentation.** Il ne s’agit pas d’une version officielle de VODKA.

**Projet expérimental d’optimisation pour RTX 3060 et CPU 6 cœurs/12 threads, avec la Ryzen 5 5500 comme configuration de référence.** Les politiques adaptatives et les mesures doivent être réévaluées sur chaque machine.

> **Statut au 25 décembre 2026 :** compilation Release et contrôles hors jeu vérifiés. La validation en jeu est en cours. Les FPS, frametimes, la stabilité et le comportement des trophées en conditions réelles ne sont pas encore validés. Cette mise à jour publie des sources et de la documentation, pas un binaire ni une release.

## Documentation

- [Fonctionnalités, protocole des trophées et validation](docs/MZZ-VICE-1.1.md)
- [Provenance et crédits](ATTRIBUTION.md)
- [Documentation et crédits VODKA originaux](README.vodka.md)
- [Changelog](CHANGELOG.md)
- [VI Mzz Launcher, dépôt séparé](https://github.com/MzzLabs/VI-Mzz)

## Base et périmètre

- Base amont : **VODKA 0.9.2**, révision `330ec3044bb28214297d22537148ecd81efd78fd`.
- Candidat Vice 1.1 : `7c2b5f71fc66044fc223ddfeae76ce0e2ea8002c`.
- Licence : **GPL-3.0-or-later**. Les notices des composants tiers sont conservées.
- Le dépôt ne contient ni jeu, ni sauvegardes, ni caches, ni SDK propriétaires. L’utilisateur fournit sa propre installation et les composants requis.
- Grand Theft Auto et les marques associées appartiennent à leurs propriétaires. Mzz Vice est un projet indépendant, non affilié à Rockstar Games ni à Take-Two Interactive.

## Hérité de VODKA 0.9.2

La traduction graphique, les pipelines D3D12, DirectStorage, l’ordonnanceur, le frame pacing 0.9.2, les profils de mods, DLSS/FSR/XeSS, Streamline, Reflex, le support DualSense et la base audio viennent de VODKA et de ses contributeurs. Ces fonctions ne sont pas présentées comme des inventions de MzzLabs. Le détail est dans [README.vodka.md](README.vodka.md) et [CHANGELOG.md](CHANGELOG.md).

## Ce que Mzz ajoute

| Domaine | Apport Mzz | Limite importante |
|---|---|---|
| Politiques Lite | Sélection indépendante des politiques CPU et textures avec `MZZ_LITE_POLICIES`. | `upstream` permet de désactiver les deux pour une comparaison A/B sur le même exécutable. |
| Travail CPU spéculatif | Réduction adaptative possible sur 12 threads logiques, avec marquage précoce et choix explicite prioritaire. | Ce n’est ni une réservation de cœur ni une promesse de gain de FPS. |
| Textures conservées | Profil explicite 768 Mio : départ à 512 Mio, paliers de 64 Mio, repli immédiat sous pression. | Le profil 512 Mio reste fixe. Les compteurs n’identifient pas la texture affichée. |
| Mesures | Rapports `mzz_stream` sur les attentes DirectStorage, les lectures BCpack, les soumissions lentes et la mémoire. | Ce sont des compteurs agrégés, pas une preuve de causalité ou de couverture graphique. |
| Profil NVIDIA | Le tas de shaders est porté à au moins 1 Gio sans réduire une valeur existante plus grande. | L’écriture du profil pilote peut nécessiter des droits administrateur. |
| Frame Generation | Avec `MZZ_ALLOW_FRAME_GENERATION=1`, chaque session commence sur les images natives ; F10 peut ensuite l’activer. | Le fournisseur et les verrous de lancement sont préservés ; le démarrage suivant revient à OFF. |
| Trophées Vice | Notifications après commit SARC/ASAV, preview Ctrl+Maj+F8 et overlay asynchrone. | File limitée à 12 cartes ; le launcher installé est requis. Validation en jeu en cours. |

## Validation

| Contrôle | Statut |
|---|---|
| Build Release du candidat | **Vérifié hors jeu** — SHA-256 `da29561165dc6fa0d9455c6fb06e5c7a77504cb326db1a993e58ad9113ebe7de`. |
| Suites Rust ciblées | **Vérifié hors jeu** — 269, 443 et 1 tests réussis selon les filtres documentés, 0 échec. |
| Probe des trophées sur copies | **Vérifié hors jeu** — SARC0000 et SARC0015, sans répétition ni notification de redémarrage. |
| Smoke test du binding | **Vérifié hors jeu** — `not executing` ; le titre n’a pas été lancé. |
| Installation et préservation des données | **Vérifié hors jeu** — SHA, pointeurs, profil, cache et sauvegardes contrôlés. |
| Session de 30–45 minutes et mesures réelles | **Non validé** — session utilisateur en cours au moment de cette documentation. |

La couverture des shaders et celle des pipelines sont deux mesures distinctes. Aucun pourcentage de couverture n’est déduit de ces tests.

## Optimisation : fait, en cours et prévu

Configuration de référence : **RTX 3060 12 Go et Ryzen 5 5500, 6 cœurs/12 threads**. Les résultats doivent être mesurés sur cette configuration et ne sont pas transposables sans test.

| État | Travaux |
|---|---|
| **Fait et vérifié hors jeu** | Politiques Lite, compteurs `mzz_stream`, garde-fou NVIDIA, Frame Generation de session, protocole des trophées, intégration du launcher, backup et rollback. |
| **En cours** | Session manuelle de 30–45 minutes : FPS natifs, frametimes, stabilité, mods, preview Ctrl+Maj+F8 et vraie écriture SARC. |
| **Prévu** | Ajuster les politiques CPU/textures selon les mesures, puis traiter le streaming, le grain des reflets, la pause Spotify et les récompenses Ultimate/Vintage. Finaliser la portabilité des chemins, l’inventaire des licences et le test de la chaîne de mise à jour avant toute release. |

## Compiler les sources

Utiliser Windows x64, Rust avec la chaîne du dépôt, Visual Studio Build Tools, le SDK Windows et les prérequis [VODKA](README.vodka.md). Depuis la racine :

```powershell
$features = 'stream-metrics,lite-cpu,lite-mips,lite-session-fg'
cargo check --locked -p larp --features $features -j 2
cargo test --locked -p larp-gpu --lib --features 'stream-metrics,lite-mips,lite-cpu' -j 2 -- overlay:: lite_policy_selection mips:: cardmem:: pipeline::samplers:: streamline:: dlssfg:: --test-threads=2
cargo test --locked -p larp-hle --lib --features 'stream-metrics,lite-session-fg' -j 2 -- xgamesave:: dstorage:: settings:: queue_tests:: gameinput::mnk:: --test-threads=2
cargo build --release --locked -p larp --bin vodka --features $features -j 2
```

Utiliser un dossier `CARGO_TARGET_DIR` dédié à ce checkout. Le binaire produit est `vodka.exe` ; il doit être comparé au SHA attendu et accompagné de ses dépendances compatibles. Une compilation standard sans ces features ne reproduit pas les politiques Mzz.

## Limites et travaux ouverts

- Aucun gain moyen de FPS, de latence ou de stabilité n’est garanti.
- Les sujets Ultimate/Vintage, la pause Spotify depuis la radio, le grain des reflets et le streaming des textures restent des travaux ouverts ou non validés.
- Les anciennes versions et leurs caches ne sont pas recréés automatiquement.
- Les tests qui modifient un registre de trophées doivent être faits sur copie, jamais sur la sauvegarde active.

Voir [les crédits complets](ATTRIBUTION.md) et les [limites de validation](docs/MZZ-VICE-1.1.md).
