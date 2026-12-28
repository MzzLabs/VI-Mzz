# Fonctionnalités de VI Mzz Launcher

## Launcher 2.1.9 et Mzz Vice 3.0 RC1

Le [guide Continued](vodka-continued.md) explique la sélection de la dernière partie, la reprise d’une copie et la gestion de Spotify et Kerosene. Les fichiers locaux compatibles se commandent séparément. La vérification hors jeu contrôle les demandes de packs et les chemins. La session en jeu confirme le chargement effectif.

## Bibliothèque Windows 2.1

Le moteur actif décide des fonctionnalités disponibles. Pour MZZvice 2.1, le launcher suit les données de la partie choisie, gère Spotify Radio via VISE, demande les packs sélectionnés et présente séparément les résultats de la session et les acquisitions. Le choix du moniteur et le profil NVIDIA commun restent indépendants des réglages graphiques et des copies de progression.

Nous voulons que le raccourci et la progression restent utilisables même si un moteur communautaire possède son propre configurateur. À terme, chaque intégration devra déclarer qui écrit les réglages, quelles données elle peut relire et quels mods elle accepte. Cette interopérabilité complète et les nouvelles notifications restent à étudier. Une entrée communautaire ne prouve aucune compatibilité.

[Installer et choisir sa partie](installation-windows.md) · [Fonctions et limites LMB](vice-2.1-lmb.md)

## Historique de la branche 1.1.69

Les sections suivantes décrivent les anciens moteurs. Leurs fonctions ne sont pas toutes disponibles dans LMB.

## Accueil

- Sélection du runtime et du profil graphique, lancement et arrêt explicite du jeu.
- Cartes d’état pour le runtime, l’installation, les shaders/pipelines et la dernière sauvegarde.
- Préparation graphique : état, progression, lancement, suivi et annulation des préchargements.
- Aperçu des trophées, de l’histoire, de la complétion globale et du temps de jeu lorsque les données sont lisibles.
- Accès aux logs, statistiques, dossiers et raccourci de bureau.
- Verrous d’interface pendant l’exécution du jeu pour éviter de changer les réglages actifs.

## Runtimes

- Inventaire et découverte des installations, import depuis archive, ZIP ou URL, installation et suivi/annulation.
- Vérification du binaire, du manifeste, de la version, du SHA-256, des dépendances et de la compatibilité des shaders.
- Activation, désactivation temporaire, stabilisation et retour à une version précédente pour les runtimes gérés.
- Préflight de bibliothèque : un runtime actif incomplet est refusé ; les archives inactives incomplètes sont listées dans `skipped` sans être activées.
- Options du runtime, capacités, composants du runtime et association/dissociation du profil NVIDIA.
- Copie du chemin ou du SHA-256 et accès aux détails du binaire.
- L’identité du cache reste **traducteur + cache_sha**, jamais le seul SHA du binaire.

## Data et sauvegardes

- Lecture des conteneurs, slots, versions, dates et empreintes ; reconnaissance des sauvegardes multi-blob.
- Ouverture des dossiers, sauvegarde, export, import, archivage et restauration.
- Suppression ou retrait explicite avec copies vérifiées avant modification. Ces opérations ne sont pas une consultation en lecture seule.
- Sélection d’une partie pour le prochain lancement, reprise d’une copie existante ou création d’une copie `data-play-<horodatage>` sans fusionner les slots.
- Dossier Data externe pour le layout Vice : chemin absolu local, dossier indépendant de Mzz, absence de liens/réparse, `7952987A/saves` lisible et nouvelle validation au moment de l’utilisation.
- Restauration du dossier précédent depuis la sélection externe.
- Les clés JSAV optionnelles restent locales et ne sont jamais embarquées.

## Mods

- Interrupteur général et interrupteurs individuels pour Spotify Radio, ViceGarage, ViceGaragePics, Kerosene, Chainsaw, Homestead, Companion Pets et Leonida Exchange.
- Activation par renommage `.off` au prochain lancement, avec retour arrière des renommages en cas d’échec.
- Verrouillage des changements pendant que le jeu ou le runtime tourne.
- Routage vers les dossiers de données appropriés : principal, garage, Kerosene ou Chainsaw selon la sélection.
- Choix de la partie au lancement et dossier externe, avec les mêmes gardes-fous que la page Data.
- Liens vers les projets des mods. L’état des fichiers affiché par le launcher ne prouve pas, à lui seul, le chargement effectif par le runtime.

## Ultimate Edition

- Demande des packs Ultimate et Vintage au prochain démarrage local.
- Suivi explicite du tracking et des acquisitions, filtrage du catalogue sur le pack choisi.
- Consultation du chapitre, des critères d’histoire et des acquisitions confirmées dans la sauvegarde sélectionnée.
- Affichage de l’état de réponse du runtime, y compris « en attente » ou « aucune réponse ».
- Les récompenses Ultimate/Vintage restent un sujet ouvert : leur acquisition effective en jeu n’est pas déclarée validée.

## Succès et journal d’histoire

- Catalogue de 55 trophées avec grades Platine, Or, Argent et Bronze.
- États obtenus, obtenus déduits, verrouillés, partiels ou données insuffisantes.
- Progression de l’histoire, complétion globale, temps de jeu et résumé sur l’accueil lorsque les sources sont lisibles.
- Journal par chapitres et missions, recherche, tri, filtres d’état et option pour révéler les titres à venir.
- Distinction entre une valeur mesurée, une valeur déduite et une valeur impossible à vérifier.

## Paramètres et outils transverses

- Chemins du jeu et du runtime, sélection de l’écran, résolution, upscaling et échelle de rendu.
- Profils graphiques : création, duplication, import/export partagé et validation contre le renderer d’origine.
- Schéma F1, import/export des valeurs et restauration du profil usine.
- Réglages graphiques, audio, contrôleur, langue, animations et options propres aux runtimes pris en charge.
- État du cache, candidats, adoption, sauvegarde, restauration, ouverture et nettoyage du cache portable.
- Logs, statistiques de session, rapport de diagnostic, inventaire et certification des shaders.
- Artwork local optionnel, catalogue communautaire PortWatch et informations matérielles locales.
- Vérification et application des mises à jour signées, dans les conditions décrites dans [mises-a-jour.md](mises-a-jour.md).

## Communauté et réseau

Le catalogue communautaire interroge PortWatch VI avec une requête HTTPS bornée, un cache de cinq minutes et un repli sur le catalogue local hors ligne. Les projets retirés, bloqués ou archivés sont filtrés. Les URL GitHub sont validées avant ouverture. Les scores et FPS affichés restent datés et dépendants du matériel ; ils ne sont pas transposés à la configuration de l’utilisateur.

Les vérifications de mise à jour contactent le manifeste GitHub et, en repli, l’API des releases. Ces fonctions réseau ne constituent pas une télémétrie de gameplay.

## Limites et travaux ouverts

- La validation en jeu de Vice 1.1 n’est pas terminée.
- La pause Spotify depuis la radio, le grain des reflets, le streaming des textures et les récompenses Ultimate/Vintage restent ouverts ou non validés.
- Des chemins d’archive historiques codés en dur subsistent dans `cache_adopt.rs` et `data_library.rs`. Leur configurabilité est un travail de portabilité, pas une recommandation d’installation.
- L’inventaire complet des licences transitives doit être généré avant une release publique avec `cargo about` ou `cargo deny`.
- La chaîne de mise à jour vers 1.1.69 n’a pas été testée ; aucune release 1.1.69 n’est publiée.
