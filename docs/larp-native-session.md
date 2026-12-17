# Session native Larp

Un paquet géré peut déclarer `native_larp_session = true` dans son manifeste
`VI Mzz Engine.json` avec la famille `larp`. Cette option est réservée aux
versions qui implémentent `LARP_MONITOR` et `LARP_PGO_STOP_FILE`.

Le launcher transmet l’identifiant Windows de l’écran avant la création de
la fenêtre. Le renderer utilise alors cet écran pour son plein écran sans
bordure. Le launcher conserve la gestion historique des fenêtres pour les
autres runtimes.

Arrêter le jeu demande au runtime de suspendre le titre via un fichier
propre à la session. Si le signal ne peut pas être écrit, le launcher utilise
la fermeture normale de la fenêtre. La commande d’arrêt forcé reste distincte.

Larp More Better 0.6.3 prend en charge ce contrat. La validation en jeu doit
couvrir le deuxième écran, la fermeture depuis le launcher et le redémarrage
sur le même cache.
Le choix transmis par LARP_MONITOR ne garantit pas la position finale. Vérifier le moniteur effectif après création de la fenêtre, particulièrement en plein écran sur une TV secondaire. Une session a nécessité un repositionnement manuel.
