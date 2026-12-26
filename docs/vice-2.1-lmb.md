# MZZvice 2.1

VI Mzz Launcher depuis la version 2.1.1 lance MZZvice 2.1 en mode natif. La base est [Larp More Better 0.9.0 Moonshot](https://github.com/larp-more-better/larp-more-better/releases/tag/v0.9.0), tag 8f4174a, moteur 0274f78c. La bibliothèque locale est recompilée avec le correctif 27c15d0, limité au service XStore émulé. Les autres adaptations concernent le launcher. Cette installation locale ne redistribue ni le titre converti ni les données utilisateur.

## Démarrage

Mzz reconnaît la conversion locale par son empreinte et son manifeste. Il démarre larp.exe depuis le dossier du runtime avec LARP_GAME_DIR, LARP_CONFIG, LARP_DATA_DIR, LARP_CACHE_DIR et LARP_TTPF_PACKS. Le contrôle préalable inspecte les fichiers sans lancer le titre. L'ancien mode de commande avec run et --execute reste réservé aux versions compatibles.

Les 57 fichiers de textures .txp sont issus des archives .ttpf du titre. Mzz vérifie la présence, la taille et la signature NVTXP001. Le contrôle approfondi relève du baker officiel. Ces fichiers restent sur le NVMe. Le cache de shaders a un espace propre à v090-1. Le premier lancement pourra préparer des shaders. Aucun taux de couverture ne peut être déduit de la présence des textures.

## Profil Stable et sauvegardes

Le profil initial vise la Series S en 1080p sans bordure avec DLSS Ultra Quality, modèle K, Ray Reconstruction E, Reflex Boost, génération x3 et limite 60. La qualité des ombres du soleil est élevée et les ombres locales sont moyennes. Les reflets restent en ultra. Le résultat réel et le facteur de génération restent à vérifier dans le jeu. Aucun forçage des files de streaming de la 0.8.1. Chaque session normale demande un relevé natif des ralentissements dans logs/runtime-<session>.flight.csv. Le reçu associe le profil demandé à l'empreinte du fichier lmb.toml.

À partir du launcher 2.1.2, la partie principale conserve son emplacement existant dans `runtime-state/mzz-lmb-090/data`. Une nouvelle bibliothèque utilise `runtime-state/vice-main/data`. Les parties indépendantes sont identifiées par un dossier dédié et une sélection locale validée. Un choix absent bloque le lancement au lieu de créer une nouvelle partie. Le cache graphique reste dans son propre espace. Une version incompatible ne reçoit jamais automatiquement la progression.

## Compatibilité

- VISE réside à côté de l'exécutable natif. Le bouton Spotify renomme uniquement plugins/vi_radio.asi et son fichier .off. Le proxy XInput reste en place. Les modules Vodka ne sont pas transférés.
- L'[implémentation XStore de Moonshot](https://github.com/larp-more-better/larp-more-better/blob/v0.9.0/crates/larp-hle/src/modules/xstore.rs#L145-L165) répond négativement aux demandes de licences durables. Mzz distingue la bibliothèque d’origine de la bibliothèque locale par leur empreinte, même si les deux utilisent le même exécutable. Le cache reste commun.
- Le launcher lit les deux préférences de la page Ultimate au démarrage, y compris depuis le raccourci direct. Il reprend uniquement les packs confirmés par une session locale de la 0.8.1. Si une confirmation manque pour un pack demandé, le lancement s’interrompt avant le chargement de la partie. Le profil de compatibilité local ne fait aucune requête au magasin et ne vérifie aucun achat.
- La demande au démarrage et le contenu acquis dans une sauvegarde sont distincts de la réponse du moteur. Seule la réponse de la session en cours peut confirmer la reconnaissance en direct. Une absence de réponse reste indéterminée. Pour vérifier manuellement, contrôler les deux réponses une fois la partie chargée puis vérifier dans le jeu un contenu connu de chaque pack avant de sauvegarder.
- Ctrl + Maj + F8 affiche une carte de test pendant quatre secondes quand le jeu est au premier plan. La fenêtre est une superposition Windows indépendante du moteur. Elle ne capte pas les clics. Garder Mzz en cours d'exécution. Les vraies notifications suivent une sauvegarde stabilisée et vérifiée. Elles nécessitent une preuve reconnue par le catalogue Mzz. Le raccourci ne crée aucune récompense.

## Essai manuel restant

Vérifier l'écran, la partie chargée, les réglages réellement appliqués, Spotify, la carte de test, une sauvegarde avec un nouveau succès reconnu et un trajet en ville. Une préparation complète des textures ne démontre ni les performances du streaming ni la stabilité en jeu.
