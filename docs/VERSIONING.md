# Politique de version — VI Mzz Launcher

## Version courante

Dans cette branche, la version publique et la version technique utilisent la même source : `CARGO_PKG_VERSION`.

| Usage | Source / valeur dans cette branche |
|---|---|
| Interface, `PUBLIC_VERSION` | `src-tauri/src/main.rs`, issu de `CARGO_PKG_VERSION` = **1.1.69** |
| Paquet Rust | `src-tauri/Cargo.toml` = **1.1.69** |
| Configuration Tauri / NSIS | `src-tauri/tauri.conf.json` = **1.1.69** |
| Comparaison de l’updater | `CURRENT_LAUNCHER`, issu de `CARGO_PKG_VERSION` |
| Manifeste public stable | `updates/launcher-stable.json` = **1.1.56** tant qu’aucune release 1.1.69 n’est publiée |

La version du code et la version du manifeste sont donc volontairement différentes dans cette branche de publication.

## Règles

1. Ne jamais diminuer la version technique et ne jamais réutiliser un tag.
2. Une release utilise un tag explicite, par exemple `v1.1.69`, créé seulement au moment de la publication autorisée.
3. Le tag, l’installateur, le SHA-256, la signature de l’artefact, le manifeste stable et la signature du manifeste doivent correspondre à la même version.
4. Une branche ou une PR contenant `1.1.69` ne signifie pas que cette version est disponible en release.
5. L’anti-downgrade `version_gt` reste actif : une installation ne doit pas recevoir une version plus ancienne.
6. Les anciens tags et releases restent conservés ; aucun n’est réécrit ou supprimé par cette documentation.

## Historique

L’ancienne distinction entre génération publique `1.0.x` et paquet technique `1.1.x` est conservée dans [ARCHIVE-HISTORY.md](ARCHIVE-HISTORY.md). Elle explique les migrations passées, mais ne définit plus la version courante 1.1.69.
