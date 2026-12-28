# MZZvice 2.3 · RC1 et RC2

La [première 2.3](MZZ-VICE-2.3.md) et les deux versions candidates partagent la base Larp More Better 0.9.1. Elles conservent le format des archives de textures, le traducteur de shaders et la progression. La préparation des archives TXP sur disque est distincte de la compilation des pipelines graphiques. Même avec des archives prêtes, le moteur doit encore lire, transférer et rendre disponibles les détails nécessaires à chaque scène.

## RC1 · Reconnaître deux types de retard

Le moteur observe le mouvement de la caméra et suit les lots de lectures. Il enregistre les intervalles entre les images et les changements de niveau de détail des textures. La mise à disposition d’une texture par le moteur précède son éventuelle utilisation à l’écran.

**Observé en conduite.** Une route pouvait rester floue alors que les images continuaient de défiler. Des pauses ont également été observées. Sur les passages examinés, la marge supplémentaire d’anticipation restait inactive. Les mesures ne permettaient pas de déterminer quelle lecture correspondait à la chaussée.

## RC2 · Laisser avancer les lectures indépendantes

Lorsqu’un lot attend, le distributeur examine jusqu’à 32 lots. Une autre demande peut avancer si sa priorité le justifie, si elle vient d’une autre file et si les zones de destination sont indépendantes. Une destination inconnue, un recouvrement possible ou une source en mémoire empêchent ce dépassement.

- Un lot peut être dépassé au plus quatre fois entre deux passages. La priorité s’appuie sur des délais estimés. Le moteur ne déduit pas le type d’objet à partir de la priorité.
- Un passage traite au plus 64 demandes ou 8 Mio estimés. Une demande indivisible plus grande reste admise seule.
- Quand les ressources de transfert manquent, une file peut différer une quantité limitée de travail et laisser progresser l’autre. Une réserve pleine peut encore imposer une attente.

### Anticipation et charge

| Question | Règle |
|---|---|
| À quel moment demander un détail ? | Le mouvement de la caméra et le délai récent de mise à disposition déterminent la marge souhaitée. |
| Quel travail accepter maintenant ? | La charge des files, les intervalles entre images et la mémoire disponible peuvent limiter cette marge et le travail supplémentaire. |
| Quel budget de RAM utiliser ? | Le moteur décide au démarrage. Sur les configurations éligibles, il peut ajouter jusqu’à deux paliers de 128 Mio en respectant le plafond demandé et les protections mémoire. |
| Quelles textures garder ? | Les détails redemandés récemment peuvent être conservés plus longtemps dans la limite prévue pour leur réutilisation. |

Sur le profil Mzz avec 11 à moins de 14 Gio de mémoire graphique dédiée, le seuil nominal de 24 Gio de RAM tolère jusqu’à 512 Mio réservés par le système. Les autres contrôles restent actifs. Le plafond de 512 Mio de **textures réutilisables** concerne une réserve distincte. La marge de mémoire graphique seule ne suffit pas à estimer la puissance de calcul disponible.

## Comparer les modes avec le launcher local 2.1.7

1. Choisissez **Stable → Adaptatif** et filmez un trajet. Conservez les mêmes réglages pour les comparaisons.
2. Rejouez le trajet en **Témoin · logique RC1**, puis en **RC2 · Distribution seule**. Le témoin garde la bibliothèque et les instruments RC2. La seconde passe modifie l’ordonnancement et l’admission des lectures tout en gardant les règles de prévision et de mémoire RC1.
3. Comparez les mêmes portions de conduite, à cache et circulation comparables. Examinez la médiane des intervalles, les 99ᵉ et 99,9ᵉ percentiles et le nombre d’intervalles supérieurs à 70 ms sur une même durée. Relevez séparément les détails tardifs, les interruptions de commande et les collisions manquantes. Pour mesurer les FPS natifs, désactivez la génération d’images lors d’une passe dédiée.

`flight.frames.csv` suit les images. `flight.events.csv` permet de rapprocher les événements d’un même lot. La distribution mesure le premier passage du lot, avant les étapes suivantes de soumission et de retour. L’heure de soumission ne donne pas celle de la réception par le SSD. Des maxima de colonnes différentes peuvent concerner deux lots distincts.

Le launcher complète ces données avec les compteurs Windows disponibles dans `flight.system.csv` et un bilan hors rendu dans `flight.summary.json`. Ce bilan inclut les menus et les chargements. Vérifiez la fin de trace, les pertes et une éventuelle troncature avant de comparer les résultats.

**Vérifié hors jeu.** Les contrôles logiciels et un essai DirectStorage sur données synthétiques ont vérifié le contenu des blocs sous contrainte de mémoire temporaire. **À vérifier en jeu.** L’effet sur les pauses, les routes, les collisions et la fidélité visuelle reste à mesurer.

[Notes par version](VERSIONS.md) · [VI Mzz Launcher](https://github.com/MzzLabs/VI-Mzz)
