# Mesurer le streaming de Lite 1

## À quoi correspondent les 512 Mio ?

Lorsqu’une texture graphique n’est plus affichée, le moteur peut garder une version déjà préparée pour la réutiliser si la même ressource revient. Sur une carte dédiée, cette réserve occupe de la mémoire graphique. Le plafond porte sur le poids cumulé des versions conservées par le magasin de textures. Le compteur ne représente ni la RAM système, ni le budget total de la carte, ni le nombre de textures chargées par image, ni un débit de lecture.

- **512 Mio** fixe une limite supérieure. Le moteur peut garder moins de textures lorsqu’il manque de place.
- **768 Mio** avec la politique `mips` démarre à 512 Mio. Si le budget déclaré atteint 9 Gio, les mesures sont valides et il reste au moins 1 Gio après déduction de la réserve interne, 60 images consécutives favorables ajoutent 64 Mio. Il faut quatre paliers pour atteindre 768 Mio.
- Entre 512 et 1 024 Mio de marge interne, la croissance s’interrompt. Sous 512 Mio ou en cas de pression, la cible retombe à 512 Mio. Les évictions nécessaires au respect du budget restent prioritaires.
- **Automatique**, sans valeur explicite, applique le calcul amont à partir de la cible graphique divisée par 24 et bornée entre 128 et 512 Mio. Avec une limite explicite de 768 et la politique Mzz désactivée, le plafond est fixe à 768. Prendre ce détail en compte lors des comparaisons.

La différence maximale entre les deux premiers plafonds est de 256 Mio. La mémoire réellement rendue au pilote dépend aussi de la fragmentation et des références en cours. Un plafond plus bas peut augmenter les évictions et obliger le moteur à refaire du travail. Un plafond plus haut peut être inutile lorsqu’on découvre une nouvelle rue et que les ressources n’ont encore jamais été préparées. Voir le [magasin de textures](../crates/larp-gpu/src/mips.rs) et la [fenêtre adaptative](../crates/larp-gpu/src/mips/lite_budget.rs).

## Préréglage de comparaison pour 12 threads logiques

Variables du processus uniquement. Utiliser une nouvelle session PowerShell ou le profil de lancement. Laisser le nombre de lecteurs et leurs priorités en automatique, sans forcer le mode historique Stream Yield.

```powershell
$env:LARP_KEPT_MIPS_MB = '512'
$env:MZZ_LITE_POLICIES = 'tail,cpu,mips'
$env:MZZ_ALLOW_FRAME_GENERATION = '1'
```

La dernière variable permet le démarrage sans FG avec réglage de session modifiable si le fournisseur est chargé. Une valeur de FG imposée par une autre variable au lancement reste prioritaire.

| Essai | Changement unique | Question |
| --- | --- | --- |
| A | Profil ci-dessus | Quel délai avant traitement et combien d’évictions à chaud ? |
| B | `LARP_KEPT_MIPS_MB=768` | Le surcroît de réutilisations réduit-il les retards sans accroître la pression ? |
| C | Repartir de A puis définir `MZZ_LITE_POLICIES=tail,mips` | Que coûte ou rapporte la politique CPU sur le parcours ? |
| D | Repartir de A puis définir `MZZ_LITE_POLICIES=cpu,mips` | Quel est l’effet des passages prioritaires étendus ? |

`MZZ_LITE_POLICIES=upstream` désactive les trois politiques, tout en conservant les compteurs, le garde-fou NVIDIA et le comportement de session FG si compilé. Pour une référence officielle, utiliser la distribution originale séparément. Éviter de mélanger un nouveau cache, plusieurs paramètres et une autre version du moteur dans le même essai.

## Lire les mesures

1. Relever le moteur et le profil réellement lancés, le mode de rendu, le trafic, les distances, la résolution et la FG. Garder les mêmes réglages entre les passages. Chronométrer à chaud, avec le même mode de capture.
2. Sur un passage urbain, noter séparément un arrêt du monde, un défaut de texture et un saut de géométrie. Si possible, rester immobile devant le même détail pendant 10 à 15 secondes. Un retour à distance constante est un indice de disponibilité tardive. Un basculement répétable à une distance précise invite à examiner le niveau de détail.
3. Dans les événements `mzz_stream`, comparer la part des lectures ayant attendu au moins 100 et 250 ms, le pic et le reliquat de file, les délais de statut, les blocages de mémoire temporaire et les volumes par format. Additionner les comptes avant de calculer les proportions. Écarter les fenêtres partielles au bord de la capture.
4. Mettre ces mesures en regard des réutilisations et évictions, du budget vidéo, de la RAM disponible et des intervalles de présentation. Le temps `thin_wait` concerne la traduction des listes de commandes. Il ne chronomètre pas le SSD. Une alerte longue n’identifie ni la route ni l’étape qui bloque le monde.
5. Conserver une modification lorsque le délai de retour du détail et les longues attentes reculent sur des passages comparables, sans aggravation des longues images, de la stabilité ou du rendu. Contrôler les FPS natifs et les temps de présentation sur une capture complète. Les seules alertes ne permettent pas de calculer la fluidité moyenne.

## Où intervient le GPU ?

Le chemin zlib du moteur utilise [libdeflate](../crates/larp-deflate/src/lib.rs) sur CPU. Le format [GDeflate de DirectStorage](https://devblogs.microsoft.com/directx/directstorage-1-1-coming-soon/) requiert des données compatibles. De la VRAM disponible ne mesure pas le temps de calcul GPU disponible. Avant tout transfert de travail, comparer lecture, décompression, dépaquetage, écritures, transferts et attentes des deux processeurs. Une optimisation qui impose une copie aller-retour ou une synchronisation supplémentaire peut ralentir la première utilisation.
