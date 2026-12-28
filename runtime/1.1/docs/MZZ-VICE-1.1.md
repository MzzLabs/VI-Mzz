# Mzz Vice 1.1 — Fonctionnalités et validation

## 1. Politiques Lite et comparaison A/B

`MZZ_LITE_POLICIES` sélectionne indépendamment les politiques `cpu` et `mips` :

- absence de variable : `mips` seul ;
- `mips`, `cpu` ou `cpu,mips` : sélection explicite ;
- `upstream` ou liste vide : politiques amont, pour comparer le même exécutable sans changer de binaire.

La réduction adaptative du travail CPU spéculatif nécessite la feature `lite-cpu`, le marquage précoce des priorités, 12 threads logiques et l’absence du mode legacy. Une variable explicite `LARP_THIN_ADAPTIVE_SHED` reste prioritaire. Ce mécanisme ne réserve aucun cœur et ne garantit aucun gain.

Le profil texture explicite à 768 Mio utilise la feature `lite-mips`. Il commence à 512 Mio et ajoute 64 Mio après 60 échantillons consécutifs favorables, sous réserve du budget et de la réserve du pilote. Une pression mémoire ou moins de 512 Mio disponibles réinitialise immédiatement le plafond à 512 Mio. Le profil 512 Mio reste fixe. `MZZ_LITE_POLICIES=upstream` rétablit le plafond amont même avec le profil Mzz.

## 2. Mesures `mzz_stream`

La feature `stream-metrics` ajoute des rapports agrégés sur :

- les attentes avant dispatch et avant écriture du statut, par tranches de 0–15, 16–49, 50–99, 100–249 et 250+ ms ;
- les lectures de 250+ ms séparées entre BCpack et autres formats, puis par classe low/normal/high/realtime ;
- les files en attente, la plus ancienne attente, les blocages de staging et les volumes source par format ;
- les soumissions GPU lentes de 16+ ms, les refus de budget/espace, les réutilisations, évictions et rétentions de textures ;
- la RAM, le commit, la VRAM, la pression et le plafond de textures conservées.

Ces compteurs décrivent des intervalles et des files. Ils n’identifient ni la texture visible, ni la cause d’une saccade, ni un gain de FPS. Une comparaison valable utilise le même exécutable, le même profil, la même résolution, la Frame Generation déclarée OFF et des états initiaux comparables.

## 3. Garde-fous graphiques et Frame Generation

Le profil NVIDIA porte le tas de shaders à **au moins 1 Gio** avec `max(valeur_actuelle, 1 Gio)`. Une valeur de 2 Gio ou 3 Gio n’est donc pas réduite ni transformée par un OU binaire. L’écriture peut être refusée sans droits administrateur.

Avec `MZZ_ALLOW_FRAME_GENERATION=1` et la feature `lite-session-fg`, le démarrage initialise Frame Generation à OFF sans changer le fournisseur ni créer de verrou d’environnement. F10 peut l’activer pendant la session. Le prochain démarrage revient à OFF ; un verrou de lancement explicite reste prioritaire.

## 4. Protocole des trophées Vice 1.1

### Déclenchement réel

`commit SARCnnnn + Save Game Data ASAV → try_send → worker du launcher → comparaison version/SHA → cartes MZV1 → file overlay → présentation`.

- Seuls les slots de huit caractères composés de `SARC` suivi de quatre chiffres sont acceptés.
- L’événement part seulement après un commit réussi contenant `Save Game Data` commençant par `ASAV`.
- `try_send` ne bloque jamais la sauvegarde. Une notification perdue n’affecte pas le commit et une synchronisation ultérieure peut la récupérer.
- Le worker est un processus enfant local du launcher installé, sans WebView, en priorité BELOW_NORMAL et sans fenêtre. Les pipes anonymes disparaissent avec la session.
- Il n’y a ni port partagé, ni polling des fichiers, ni lecture de la mémoire du jeu.

### Démarrage et doublons

Le worker établit une baseline des trophées déjà obtenus. Cette baseline est silencieuse. Ensuite, chaque identifiant n’est notifié qu’une fois par profil et par session, y compris lorsque des sauvegardes alternent. Un profil réellement vide peut obtenir son premier trophée dès le premier commit.

Le protocole v2 transporte le slot et la version du commit. Le launcher refuse une version nulle, un nom invalide, un dossier non autorisé ou une réponse tronquée. Les reçus locaux `trophies/vice-receipts.json` sont limités à 128 entrées et 1 Mio. Ils contiennent l’événement, le slot, la version, le SHA, la date, les nouveaux IDs et le total du profil, pas le contenu de la sauvegarde ni un chemin privé ou identifiant de compte.

### Preview Ctrl+Maj+F8

Un nouveau key-down F8 avec Ctrl et Maj dans la fenêtre du titre demande une carte de test. Les répétitions sont consommées sans relancer la preview. La preview explicite ne crée aucun fichier et ne modifie pas le registre des trophées. Si le worker est hors ligne, le raccourci reste consommé sans faire échouer le jeu.

### Overlay

- une seule carte à la fois, file de 12 maximum ; au-delà, la notification excédentaire est abandonnée avec un avertissement ;
- cartes de 652 pixels de large et 112 ou 154 pixels de haut dans le protocole, validées avant conversion en pixels prémultipliés ;
- affichage pendant 4 secondes après la première soumission, avec fondus de 0,24 s et 0,28 s ;
- rétention maximale de 120 secondes si aucune frame ne peut être présentée ;
- redimensionnement hors du thread Present et emplacement distinct des panneaux F9/F10.

Le launcher et le runtime doivent être installés dans leurs emplacements attendus. Le worker du runtime utilise le launcher installé sous `C:\Program Files\VI Mzz Launcher\vi-mzz-launcher.exe`.

## 5. Données externes

Le launcher 1.1.69 peut autoriser un dossier Data externe pour ce runtime. Le dossier doit être local, absolu, indépendant de la racine Mzz, sans lien ni réparse, contenir `7952987A/saves` et une partie lisible. La sélection est revérifiée par le worker. Les détails et les commandes sont documentés dans le [dépôt du launcher](https://github.com/MzzLabs/VI-Mzz).

## 6. Preuves et validation restante

| Élément | Statut au 25 décembre 2026 |
|---|---|
| Commit candidat `7c2b5f71fc66044fc223ddfeae76ce0e2ea8002c` | Vérifié |
| SHA-256 `da29561165dc6fa0d9455c6fb06e5c7a77504cb326db1a993e58ad9113ebe7de` | Vérifié hors jeu |
| Build Release avec les quatre features Mzz | Vérifié hors jeu |
| Tests GPU ciblés | 269 réussis, 0 échec, 2 ignorés |
| Tests HLE/clavier-souris ciblés | 443 réussis, 0 échec, 1 ignoré |
| Test enfant supplémentaire | 1 réussi, 0 échec |
| Probe SARC0000/SARC0015 sur copies | Vérifié, aucun repeat/restart |
| Smoke test du binding | Vérifié, `not executing`, titre non lancé |
| Session manuelle de 30–45 minutes | **Non validée / en cours** |
| FPS natifs, frametimes, stabilité prolongée et mods en jeu | **Non validés** |

Le protocole manuel doit vérifier la preview Ctrl+Maj+F8, une vraie écriture SARC et son bandeau, l’absence de doublons, le silence des trophées déjà acquis au démarrage, puis les frametimes, FPS natifs, la stabilité et les mods. Tant que cette session n’est pas terminée et consignée, aucune de ces fonctions n’est déclarée validée en jeu.

## 7. Cible expérimentale et plan d’optimisation

La configuration de référence est une **RTX 3060 12 Go avec un Ryzen 5 5500, 6 cœurs/12 threads**. Le projet est expérimental : les politiques CPU conditionnées à 12 threads et les budgets mémoire doivent être réévalués sur toute autre machine.

| Phase | Travail et preuve attendue |
|---|---|
| **Fait hors jeu** | Port des politiques Lite, mesures `mzz_stream`, garde-fou du tas NVIDIA, Frame Generation de session, protocole des trophées, intégration du launcher, backup et rollback. |
| **En cours** | Session manuelle de 30–45 minutes sur la configuration de référence : preview, vraie écriture SARC, absence de doublons, trophées déjà acquis silencieux, FPS natifs, frametimes, stabilité et mods. |
| **Comparaisons prévues** | Sur le même exécutable et des états initiaux comparables : `MZZ_LITE_POLICIES=upstream`, `mips`, puis `cpu,mips` ; profil 512 Mio fixe contre 768 Mio adaptatif si le budget le permet ; Frame Generation déclarée OFF pour les FPS natifs. |
| **Ajustements prévus** | Modifier les seuils CPU/textures seulement à partir des rapports et frametimes, puis traiter le streaming, le grain des reflets, la pause Spotify et les récompenses Ultimate/Vintage. |
| **Avant une release** | Session prolongée, inventaire complet des licences, correction de la portabilité des chemins et test isolé de la chaîne de mise à jour du launcher. |

Aucune de ces comparaisons ne doit être lancée pendant une session de jeu. Les journaux sont analysés hors session et toute modification du moteur suit une branche, un build Release, un SHA et un rollback dédiés.
