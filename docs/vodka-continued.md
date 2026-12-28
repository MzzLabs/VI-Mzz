# Vodka Continued 1.1.3 et Mzz Vice 3.0 RC1 dans VI Mzz Launcher 2.1.9

## Version locale du 28 décembre 2026

Le launcher accepte les deux binaires vérifiés séparément. La RC1 dérive de Continued 1.1.3 (base b2676aa6, révision locale 4cde527). La version indiquée dans le menu natif peut rester celle de la base. Le manifeste du runtime donne le nom du paquet. L’empreinte du binaire identifie la session pour les diagnostics et les réponses des packs.

Le profil **Reflets RR Route** active la limitation du travail graphique anticipé quand les lectures prennent du retard. Le profil **Reflets RR** sert de témoin sur le même moteur. Les deux utilisent les réglages natifs de la partie sélectionnée. L’option ne relève aucun plafond fixe de RAM. Le [premier essai prolongé](runtime/3.0-rc1-conduite.md) décrit le résultat sur RTX 3060. Un trajet contrôlé reste nécessaire pour isoler l’effet du profil.

Dans **Mods**, la sélection explicite d’une copie reste prioritaire. Sur Continued, **Automatique** suit le dossier contenant le dernier emplacement reconnu. **Dernière partie** conserve le choix effectué lors de la sélection. Une copie introuvable bloque le démarrage. La désactivation de tous les mods gérés conserve la sélection et les composants de VISE.

Spotify et Kerosene ont des contrôles de fichiers dédiés. Les autres fichiers locaux reconnus au premier niveau des dossiers plugins, scripts et mods se commandent séparément sur une copie choisie. Le launcher vérifie le nom, les doublons et l’état des fichiers. La prise en charge par VISE et les dépendances des modules tiers se vérifient en jeu. Les sous-dossiers, les exemples déjà isolés et le proxy de manette restent hors des bascules.

Pour analyser une session de la RC1, conserver ensemble le journal du runtime, le fichier voisin .system.csv et le résumé de session. Exécuter la commande suivante avec le fichier du trajet.

~~~powershell
python -B tools/measure-vice30.py "chemin/vers/runtime-IDENTIFIANT.log" --timeline
~~~

Les options --start et --end prennent une heure ISO avec fuseau. Elles filtrent la fin de chaque fenêtre de mesure. Le script distingue les intervalles moteur supérieurs à 70 ms et l’attente de distribution à partir de 70 ms. Une donnée absente vaut null. Le pire P99,9 d’une fenêtre ne représente pas le percentile global. Une attente avant distribution n’indique ni le délai physique du SSD, ni la date d’apparition du véhicule. Comparer à la vidéo et à la continuité de la simulation.

## Base Continued

L’intégration locale utilise le [moteur Windows de ClemEsBot1](https://codefloe.com/ClemEsBot1/vodka-continued/releases/tag/vodka-continued-1.1.3). Le bouton **Jouer** et le raccourci de jeu utilisent le même chemin de démarrage. Aucun second launcher n’est requis. La détection repose sur le manifeste et sur le contrôle du binaire par SHA-256. Un exécutable renommé ou remplacé à la main ne constitue pas une mise à niveau prise en charge.

## Démarrage

1. Vérifier le moteur dans **Runtimes**, le profil dans **Accueil**, le moniteur dans **Paramètres** et la partie dans **Data**. La progression du moteur précédent reste indépendante. Une sélection manquante interrompt le lancement.
2. Préparer les shaders hors jeu depuis **Runtimes**. La commande native utilise la même base console que le profil. Certaines combinaisons peuvent encore être créées au démarrage ou pendant le jeu. Les compteurs de shaders et de pipelines ont des sens différents.
3. Choisir les modules compatibles dans **Mods**. Un module prévu pour une autre famille de moteurs doit être vérifié séparément.
4. Appuyer sur **Jouer**. Les réglages d’image accessibles par **F10** suivent le fichier natif de la partie. Quitter normalement avant de changer de profil. La résolution de sortie, la console, le modèle DLSS et l’écran se règlent avant le lancement.

Le cache natif de cette version utilise le dossier **native-vc-113**. Les archives de textures préparées par LMB ne sont pas consommées par ce moteur. Ne jamais retirer les caches d’un moteur en cours d’utilisation.

## Contrôle local

Exécuter depuis la racine du dépôt sous PowerShell, avec le launcher installé et le jeu fermé.

~~~powershell
& .\tools\verify-continued.ps1
& .\tools\verify-continued.ps1 -AsJson
~~~

Le contrôle interroge le launcher installé, vérifie le moteur sélectionné et indique les chemins, la progression, les demandes des extensions et les réponses disponibles. Les chemins locaux et les noms de parties peuvent être personnels. Les masquer avant de partager un rapport.

Un choix coché dans **Ultimate** indique la demande du prochain lancement. La reconnaissance affichée dépend du journal de la session de ce moteur. Un ancien journal LMB et une acquisition retrouvée dans la sauvegarde ne suffisent pas à confirmer l’accès. Dans **Succès**, le comptage sur la sauvegarde et l’affichage en direct se testent séparément. **Ctrl + Maj + F8** teste la notification sans attribuer de succès.

Cette intégration ne distribue ni le jeu, ni les fichiers personnels, ni le moteur dans l’installateur du launcher. La vérification hors jeu ne garantit ni la qualité du rendu, ni la fluidité, ni le chargement effectif des extensions.
