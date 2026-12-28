# 0.0.5 | Qualification par session

La 0.0.3 reste le témoin. La 0.0.4 a servi à préparer l’essai de fractionnement. La 0.0.5 incorpore ces outils et reconstruit le moteur. L’archive de mise à niveau exige la base 0.0.3 et ses DLL intactes. L’exécutable vise les CPU Windows x64 compatibles x86-64-v3.

## Construire

Restaurer les entrées comme indiqué dans MZZ-ENGINE.md. Depuis PowerShell, avec Rust 1.98.1 et MSVC, dans un répertoire de travail distinct de toute installation active.

    $env:RUSTFLAGS = "-C target-cpu=x86-64-v3"
    cargo check --locked -p larp
    cargo build --release --locked -p larp
    cargo test --release --locked -p larp-hle --lib modules::dstorage::
    python -m unittest discover -s mzz -p "test_*.py"
    python mzz/package005.py target/release/larp.exe Mzz-local.zip

Le manifeste historique VI Mzz Engine.json sert toujours à reconstruire la 0.0.3. La 0.0.5 utilise VI Mzz Engine 005.json. L’option --reference du générateur refuse un binaire différent de celui de la release référencée. Pour tester hors launcher, extraire le paquet de base dans un répertoire neuf puis y superposer le ZIP incrémental. Suivre le guide de lancement autonome avec données et cache de test distincts. Pour une installation gérée, le launcher doit aussi enregistrer la copie vérifiée du renderer et son nouveau SHA. Ne jamais remplacer uniquement l’exécutable d’une installation gérée.

## Vérifier l’écran

Dans Paramètres → Affichage, sélectionner l’écran, puis démarrer le jeu. Le runtime applique ce choix à l’ouverture de sa fenêtre. La ligne `monitor: effective game window display` de `renderer.log` donne l’écran effectivement utilisé. Le launcher consigne aussi l’écran demandé dans `launch-settings.json`.

## Premier essai

Launcher 1.1.47 et runtime Larp natif. Le fichier qualification-mode.txt à la racine des données du launcher contient baseline ou split. Le supprimer hors session termine la collecte renforcée. Les journaux ordinaires du moteur conservent les compteurs. Le mode baseline garde SENDPREP inactif. Le mode split ne change que le fractionnement des listes admissibles. L’essai split exige un retard de soumission mesurable et une confirmation du nombre de listes réellement fractionnées. Ne pas changer les ombres, la population, le pilote ou les caches pendant cette comparaison.

Utiliser Stable, Series S, 1080p, DLSS équilibré K, 30 IPS, textures complètes, Reflex activé et génération désactivée. Après chargement, laisser la scène se stabiliser puis faire une boucle de chauffe. Filmer cinq minutes depuis le même repère. Une minute de rotation caméra, téléphone et carte, trois minutes en ville avec le même véhicule et une minute de retour, ombres et interactions. Conserver les mêmes conditions de capture à chaque passage. Refaire la boucle sans modifier le profil pour mesurer la variabilité. Quitter normalement. Comparer ensuite avec le témoin sur le même trajet. Une comparaison FG se fait ultérieurement et séparément.

## Exploitation locale

Dans qualification-evidence, chaque lancement reçoit un dossier. Vérifier launch-settings.json, le SHA du premier enregistrement de renderer.log, le mode FG effectif, settings-before.ini et renderer.exit.json. L’absence de flight.csv peut indiquer qu’aucun déclencheur n’a été atteint ou un incident de collecte. Ne pas l’interpréter comme une preuve de stabilité.

    python mzz/timeline.py renderer.log
    python mzz/pacing.py renderer.log
    python mzz/trial.py baseline renderer.log --review flight.csv

Python 3.11+. Les filtres --start et --end de timeline.py prennent des dates ISO avec fuseau UTC et sélectionnent les fenêtres par heure de rapport. La vidéo et les journaux se recalent à l’échelle de la fenêtre, sans prétendre mesurer la latence physique de l’écran. Chaque intervalle correspond à deux retours de présentation du titre. Le dernier bloc partiel peut manquer à la fermeture. Les intervalles ne représentent ni le débit de la dalle ni les images interpolées. Les compteurs de stockage sont agrégés sur le fil de rapport, avec une légère incertitude aux frontières. La profondeur est celle de la plus longue file observée à la soumission. Le temps de statut mesure la publication côté HLE, pas la visibilité de la texture.

Écarter les transitions FG, les chargements et menus des mesures de conduite. Garder les incidents à part. Les fenêtres du journal sans trace continue, notamment en 0.0.3, permettent seulement une comparaison des indicateurs communs. Les 64 images du tampon déclenché sont un échantillon biaisé. Ne jamais en extrapoler un percentile global. Rejeter une amélioration si elle dégrade l’image, les commandes, les chargements, les sauvegardes ou la stabilité. Un écart inférieur à la variabilité des tours reste indéterminé.
