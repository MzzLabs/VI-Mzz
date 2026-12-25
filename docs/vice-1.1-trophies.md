# Trophées Vice 1.1 — côté launcher

## Architecture

Le runtime détecte un commit d’histoire et contacte un worker headless du launcher par pipes anonymes. Le launcher lit les données autorisées, calcule les nouveaux trophées et renvoie des cartes au format `MZV1`. Le runtime reste seul responsable de l’overlay dans le jeu.

`commit SARC/ASAV → événement versionné → worker launcher → nouveaux IDs → cartes → overlay runtime`.

Le worker n’utilise pas de WebView, ne lit pas la mémoire du jeu et ne consulte pas un port réseau. Il tourne sans fenêtre et en priorité BELOW_NORMAL.

## Baseline et anti-doublon

- Au démarrage, les trophées déjà obtenus forment une baseline silencieuse.
- Un identifiant déjà vu n’est pas renvoyé une seconde fois dans la même session et le même profil.
- Un changement de profil réinitialise la session.
- Un profil réellement vide est traité séparément pour permettre son premier trophée.
- Les instantanés SHA évitent de notifier à nouveau une sauvegarde inchangée.
- Les tests couvrent les profils qui alternent et les doublons.

## Protocole v2

1. Le runtime envoie le slot `SARCnnnn` et la version `u64` du commit.
2. Le launcher refuse une version nulle, un nom invalide ou un paquet tronqué.
3. `committed_view` relit la version demandée et vérifie que le SHA a changé.
4. Seuls les IDs nouvellement acquis sont placés dans le paquet, avec un maximum de 55 cartes par réponse.
5. Les cartes font 652×112 ou 652×154 pixels RGBA et sont validées avant envoi.

Le runtime déclenche seulement après un commit réussi de `Save Game Data` commençant par `ASAV`. Son `try_send` ne bloque pas la sauvegarde.

## Preview Ctrl+Maj+F8

La commande `MZZTEST1` avec version zéro renvoie la carte de test embarquée `vice-preview.rgba`. Elle ne lit pas une sauvegarde et ne crée aucun fichier. Les répétitions du raccourci sont consommées sans nouvelle preview. Un worker hors ligne ne fait pas échouer le jeu.

## Autorisation des dossiers

En protocole v2, le chemin demandé doit être absolu et correspondre au chemin canonique réel. Deux familles sont acceptées :

- un dossier sous la racine `runtime-state` du launcher ;
- un dossier externe explicitement approuvé par la sélection Data, indépendant de Mzz, local, sans lien/réparse et contenant une partie lisible.

Toute autre origine est refusée comme `unapproved save directory`.

## Journal local

Les événements v2 peuvent être consignés dans `trophies/vice-receipts.json` :

- 128 entrées maximum ;
- fichier de 1 Mio maximum ;
- écriture temporaire puis renommage ;
- slot, version, SHA, date, nouveaux IDs et total du profil ;
- pas de contenu de sauvegarde, chemin privé ou identifiant de compte dans l’événement.

## Validation

Vérifié hors jeu : tests unitaires du worker, preview sans écriture, rejet des chemins non approuvés, couverture des 55 cartes, baseline silencieuse, anti-doublon et probe SARC0000/SARC0015 sur copies.

**Non validé :** affichage réel en jeu, écriture SARC manuelle, absence de doublons pendant une session de 30–45 minutes, frametimes et stabilité. La preview et les notifications réelles doivent être testées par l’utilisateur avant toute release.
