> **Document historique.** Cette page décrit l’import des bases antérieures à Mzz Vice 2.0. Les runtimes actuels utilisent Larp More Better et le manifeste décrit dans [vice-2.0-lmb.md](vice-2.0-lmb.md).

# Installer un runtime et partager un profil

1. Installer VI Mzz Launcher sur Windows et sélectionner le dossier du jeu qui contient
   le fichier game_scarlett_master.exe. L’installateur du launcher ne contient pas le jeu.
2. Dans l’assistant ou dans **Runtimes**, choisir **Importer une archive…**.
   Le ZIP Windows officiel VODKA est accepté tel quel, sans extraction manuelle.
   Le launcher vérifie le SHA-256 de la publication, extrait le runtime dans
   sa bibliothèque et laisse son installateur officiel obtenir les DLL nécessaires.
   Cette préparation peut nécessiter Internet. Une archive VI Mzz compatible peut
   aussi être importée avec son manifeste VI Mzz Engine.json et le SHA-256 déclaré du binaire.
3. Sélectionner la version dans **Runtimes installés**. Importer depuis la page Runtimes
   conserve le runtime actif si un runtime est déjà utilisable. L’assistant de première
   installation active directement la version choisie.
4. Sur le PC source, sélectionner le profil, puis utiliser **Paramètres → Affichage → Exporter le profil…**.
   Sur le second PC, sélectionner le même binaire puis utiliser **Importer un profil…**.
   Le profil importé apparaît dans le sélecteur. L’empreinte du binaire doit correspondre,
   ce qui distingue aussi une révision locale de la version officielle.

Le profil partagé contient les paramètres graphiques de lancement, dont le profil
console, l’affichage, la résolution, le DLSS, la génération d’images, le RT et Reflex.
Il n’embarque ni chemins locaux, ni caches, ni sauvegardes, ni réglages F10, ni réglages
NVIDIA. Le launcher peut installer VODKA 0.7.1 par défaut. Les ZIP ultérieurs sont reconnus
via leur numéro de version et l’empreinte de l’asset Windows publiée par VODKA sur GitHub.

## Publier le canal stable du launcher

Construire l’installateur NSIS à partir de la version technique du paquet, le tester
sur un profil Windows neuf et calculer son SHA-256. Signer l’installateur avec la
clé minisign correspondant à la clé publique embarquée. Publier l’installateur en
asset de la release du launcher. Ajouter ensuite sur la branche principale
updates/launcher-stable.json et updates/launcher-stable.json.sig.
Le manifeste de schéma 1, canal stable, contient launcher.version, launcher.url,
launcher.sha256, launcher.size et launcher.signature. Le composant runtime est facultatif.
Signer les octets exacts du manifeste, puis vérifier depuis le launcher installé que la
mise à jour est proposée et que l’installateur téléchargé passe les contrôles d’intégrité.
