# Installation Windows et bibliothèque Mzz Engine

VI Mzz Launcher s’installe avec le paquet NSIS. Une mise à jour du launcher conserve la bibliothèque dans le dossier Windows LocalAppData, sous MzzLabs\VI Mzz Launcher. Le dossier de l’application contient les binaires du launcher. Les runtimes sont installés et vérifiés séparément dans runtimes. Les sauvegardes, caches et profils utilisent leurs propres dossiers de données.

Grand Theft Auto.exe est installé à côté du launcher. Ce point d’entrée appelle le launcher installé avec les arguments de lancement du jeu. Le raccourci Grand Theft Auto VI appelle la même commande. Il utilise la version et le profil sélectionnés au moment de son exécution. Le raccourci VI Mzz Launcher ouvre l’interface. Les deux utilisent la validation et la supervision des processus du launcher.

## Reprendre une installation portable

1. Fermer le jeu. Préparer avec PowerShell 7 et migrate-installed-launcher.ps1, en fournissant PortableRoot et ReceiptDirectory. Le script prend en charge les installations portables Mzz LMB qui ont le manifeste et les profils de la série 0.0.6/0.0.7. PreviousRoot permet d’ajouter une version précédente dont l’identité de traduction est identique.
2. Contrôler le reçu migration.json. Les copies conservent les sources. Les profils sont enregistrés avec les nouveaux chemins. Une sauvegarde de la progression est vérifiée sur le Bureau et une autre dans le dossier de migration.
3. Fermer le launcher portable, installer le paquet NSIS et relancer le script avec Activate. La configuration antérieure est archivée dans configuration-avant. Contrôler le runtime, le profil et les chemins affichés avant de jouer.
4. Vérifier la progression, le mode d’affichage, la reprise des caches et le retour arrière depuis Runtimes. Ne nettoyer les dossiers sources qu’après qualification et accord.

## Publications

Le manifeste updates/launcher-stable.json pilote les mises à jour de l’application. Le launcher vérifie la disponibilité au démarrage et affiche la mise à jour dans une fenêtre intégrée. Il vérifie le SHA-256 et la signature avant d’ouvrir l’installateur Windows. Les utilisateurs peuvent aussi vérifier depuis Paramètres.

Le catalogue updates/runtimes.json contient une liste ordonnée de paquets Mzz Engine. Pour chaque entrée, renseigner version, url HTTPS, sha256, signature et éventuellement min_launcher. Le ZIP signé contient le manifeste du runtime, ses dépendances et son identité de cache. Installer et sélectionner sont deux opérations distinctes. Les données de jeu, sauvegardes, caches et clés privées ne font pas partie des paquets publiés.

Mzz Engine 0.0.7 RC1 introduit deux changements expérimentaux dans la soumission DX12 et DirectStorage, et ajoute des traces de qualification. Les mesures de performance, la reprise des caches et la validation visuelle en jeu restent à compléter.
