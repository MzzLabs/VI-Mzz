# Mises à jour de VI Mzz Launcher

## État au 25 décembre 2026

| Élément | Version / état |
|---|---|
| Code de cette branche | **1.1.69** |
| Dernière release GitHub publique | **1.1.56** |
| Manifeste `updates/launcher-stable.json` | **1.1.56**, signé |
| Catalogue `updates/runtimes.json` | `schema: 1`, `versions: []` |
| Release 1.1.69 | **Non publiée** |
| Mise à jour automatique vers 1.1.69 | **Non validée** |

La fusion du `main` public dans la branche de publication a conservé le manifeste 1.1.56 et sa signature. Publier du code ne crée ni tag ni release et ne change pas ce manifeste.

## Chaîne launcher

1. `DEFAULT_UPDATE_URL` lit le manifeste stable sur la branche `main` de `MzzLabs/VI-Mzz`.
2. La requête impose HTTPS, une limite de temps et une taille maximale. Le format impose `schema: 1` et `channel: stable`.
3. Le launcher compare la version du manifeste à `CURRENT_LAUNCHER`, issu de `CARGO_PKG_VERSION`, avec protection anti-downgrade.
4. En repli, il consulte la release GitHub `latest` et sa page publique.
5. Avant installation, l’artefact doit correspondre au **SHA-256** et à la **signature minisign** attendus. Un SHA seul ne prouve pas l’authenticité.
6. Le remplacement de l’application est délégué à l’installateur NSIS après une action explicite de l’utilisateur. Le launcher ne s’écrase pas lui-même pendant son exécution.

## Catalogue de runtimes

`RUNTIME_CATALOG_URL` pointe vers `updates/runtimes.json` sur `main`. Chaque future entrée devra fournir une version, une URL HTTPS, un SHA-256, une signature et éventuellement `min_launcher`.

Le fichier de cette branche contient une liste vide. **Aucun runtime n’est donc proposé automatiquement par ce catalogue.** L’import manuel d’une archive vérifiée reste une opération distincte de l’activation.

## Ce qu’une PR change — et ne change pas

- Une PR peut modifier le code, les README et les assets après revue et fusion.
- Elle ne crée pas de release GitHub et ne signe aucun installateur.
- Tant que `updates/launcher-stable.json` reste en 1.1.56, les installations publiques ne reçoivent pas une proposition 1.1.69 par ce manifeste.
- Une future publication 1.1.69 devra mettre à jour ensemble le tag, l’installateur, son SHA-256, sa signature, le manifeste et la signature du manifeste.

## Protocole de test restant

Après la validation manuelle de Vice 1.1 et une autorisation explicite de release :

1. Compiler l’installateur NSIS depuis le commit exact et consigner son SHA-256.
2. Signer l’installateur et le manifeste avec les clés prévues, sans les ajouter au dépôt.
3. Publier d’abord une **release brouillon** et vérifier les assets, notes et sommes.
4. Tester sur une installation plus ancienne isolée : détection, téléchargement, SHA, signature, installation, redémarrage et version affichée.
5. Vérifier le retour arrière et l’absence de proposition sur une version déjà à jour.
6. Seulement après ces preuves, publier la release et mettre le manifeste stable à jour.

**Aucune de ces étapes de release n’a été exécutée pour 1.1.69 dans cette mise à jour.**
