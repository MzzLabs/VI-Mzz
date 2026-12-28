> **VI Mzz · 0.0.5-rc.2** · Base Larp More Better 0.6.3 · [Révision et fichiers externes](VERSION.json) · [Catalogue](../../docs/runtime/README.md) · [Préparation](../../docs/runtime/construire.md)
>
> La documentation d’origine ci-dessous décrit son époque et peut mentionner d’autres versions. Vérifiez la base et la révision dans le manifeste de ce dossier.

---

# Mzz Engine 0.0.5 RC2

Mzz Engine adapte **Larp More Better 0.6.3** à Windows x64. Notre objectif est de rendre les trajets urbains plus réguliers et de préserver la disponibilité des textures, des interactions et des ombres. La 0.0.5 est une candidate de qualification. Les mesures en jeu restent à faire.

[Protocole et reconstruction](mzz/TRIAL.md) · [Profil Series S](mzz/series-s-005.ini) · [Manifeste du renderer](mzz/VI%20Mzz%20Engine%20005.json) · [Projet amont](https://git.gtahub.st/larp-more-better/larp-more-better/releases/tag/v0.6.3)

## Correctif d’écran RC2

La sélection d’écran du launcher est appliquée par le runtime au démarrage. La fenêtre est placée avant le passage en plein écran sans bordure. Le journal indique le périphérique Windows effectivement occupé. Si l’écran demandé est déconnecté, le runtime sélectionne l’écran principal. Le même profil Stable et le cache-v06 restent utilisables.

## Comparer les versions

| Version | Changement | Ce qui reste à vérifier |
|---|---|---|
| 0.0.3 | Binaire amont, intégration Mzz, règles locales d’ombres, gestion des profils et des caches | Témoin pour la conduite, les interactions et le rendu |
| 0.0.4 | Expérience de chevauchement CPU/GPU, analyse des journaux et protocole A/B | Étape de recherche intégrée à la 0.0.5, sans publication intermédiaire |
| 0.0.5 RC1 | Renderer recompilé, modification de l’ordonnanceur de stockage et collecte des intervalles de présentation | Impact sur les longues images, le chargement du monde et le coût de la collecte |

## Ce qui change dans le moteur

Dans [DirectStorage](crates/larp-hle/src/modules/dstorage.rs), le worker cherche en une passe la requête prioritaire et la meilleure alternative admissible lorsque la mémoire temporaire est occupée. Auparavant, une requête bloquée pouvait imposer un second parcours des files sous verrou. Le plafond de contournement, le premier transfert surdimensionné, l’ordre de chaque file et les règles de publication des statuts restent en place. Lorsqu’un transfert libère sa mémoire avant le dépôt d’un mip, le verrou est rendu avant le réveil des autres workers. La sélection conserve un candidat supplémentaire lors du premier parcours. Son coût doit aussi être mesuré en l’absence de saturation.

Le [rapport de stockage](crates/larp-hle/src/modules/dstorage/stats.rs) relève les maxima de temps en file et de publication des statuts, la profondeur par file, les refus d’admission, les lectures terminées, servies par le cache ou en échec. Le [rapport de rendu](crates/larp-gpu/src/host.rs) conserve l’ordre des intervalles avant le tri des percentiles. Les données sont regroupées par fenêtre. Elles ne donnent pas directement le temps d’exécution GPU ou le délai entre la manette et l’écran.

Le launcher 1.1.47 permet une qualification locale par session. [timeline.py](mzz/timeline.py) sépare les fenêtres sans génération et FSR ×2, écarte les transitions du bilan et signale les blocs incomplets. [trial.py](mzz/trial.py) vérifie le renderer et l’activation du mode de soumission pour les essais contrôlés.

La référence conserve le traducteur, les neuf règles d’ombres et le cache-v06. Le fractionnement SENDPREP reste désactivé pour le premier essai. Les blocs d’ombre résiduels feront l’objet d’une comparaison distincte, shader par shader. Aucun gain de FPS ni disparition des défauts n’est revendiqué à ce stade.

## Ce que Mzz a livré dans la 0.0.3

Le paquet Stable utilise le renderer x64 officiel de Larp More Better 0.6.3, vérifié par SHA-256. Les contributions propres à Mzz portent sur les règles de traduction des ombres, la reconstruction du paquet, le lancement et les profils. Les corrections internes livrées avec Larp More Better restent créditées au projet amont.

| Chantier | Travail livré |
| --- | --- |
| Ombres locales | Un fichier de règles Mzz sélectionne le mode d’onde `Default` pour neuf signatures de shaders dans le traducteur natif. Un essai isolé a produit un DXIL différent pour chacune de ces signatures. Des carrés restent visibles dans certaines scènes et cinématiques. [Règles d’ombres](mzz/mzz-local-shadows-063.json) |
| Lancement | Le même runtime fonctionne en ligne de commande et depuis VI Mzz Launcher. Le manifeste identifie le renderer et ses dépendances et permet au launcher de démarrer une copie vérifiée de l’exécutable. Le contrat natif transmet le choix de l’écran et la demande d’arrêt normal. [Manifeste](mzz/VI%20Mzz%20Engine.json) |
| Caches et données | Les chemins des données utilisateur et du cache `cache-v06` se configurent séparément. La configuration testée place le runtime et ses caches actifs sur le NVMe. La réutilisation dépend de la compatibilité des données avec la chaîne de traduction. [Guide d’installation et de lancement](MZZ-ENGINE.md) |
| Construction | Le script vérifie les archives amont, le renderer, ses 20 dépendances déclarées et le fichier de règles d’ombres. Il restaure aussi les 36 fichiers de compilation vérifiés nécessaires au contrôle des sources. Le paquet a été assemblé et `cargo check --locked -p larp` a réussi. [Script de reconstruction](mzz/package.py) |
| Profils | Stable utilise le 1080p et le DLSS Équilibré avec la génération d’images désactivée. Le second profil permet de comparer le FSR ×2 avec la même mise à l’échelle. [Stable](mzz/mzz-003-stable.ini) · [Stable avec FSR ×2](mzz/mzz-003-stable-fsr2x.ini) |

Les premières versions de Mzz ont servi à tester le streaming, l’ordonnancement des workers et la persistance des diagnostics sur une base VODKA. Elles restent dans l’historique. La 0.0.3 établit notre référence sur Larp More Better.

## Installer ou reconstruire

Pour la 0.0.5, suivre le [guide de qualification](mzz/TRIAL.md). Le [guide du runtime](MZZ-ENGINE.md) décrit la reconstruction du paquet, la restauration des entrées de compilation et le lancement autonome. L’utilisateur fournit ses fichiers de jeu et conserve localement ses sauvegardes et ses caches.

Le projet conserve la licence GPL-3.0-or-later et les crédits des auteurs amont. [Licence](LICENSE) · [Composants tiers](packaging/frontier-launcher/THIRD-PARTY.txt) · [Documentation d’origine de Larp More Better](https://git.gtahub.st/larp-more-better/larp-more-better/src/tag/v0.6.3/README.md)
