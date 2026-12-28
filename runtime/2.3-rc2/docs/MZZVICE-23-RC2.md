# MZZvice 2.3 RC2 · LMB 0.9.1

Candidat local, à qualifier en conduite. La [RC1](MZZVICE-23-RC1.md) reste le témoin. Les réglages graphiques et la préparation des archives restent identiques. La DLL évolue sur la même base. Le traducteur, le cache, les formats de sauvegarde et la validation des contenus sont inchangés.

## Distribution

1. Les réservations identifient les lectures. Les lots conservent leurs références jusqu’au retour ou à la reprise CPU.
2. Le distributeur observe au plus 32 lots. Il préserve l’ordre de chaque file, les plages de destination potentiellement communes et les sources mémoire. Une adresse inconnue empêche le dépassement. Un lot ne peut être doublé plus de quatre fois entre deux passages. Chaque passage traite au plus 64 demandes ou 8 Mio estimés, sauf demande indivisible plus grande. Cette fenêtre limite le travail de sélection. Elle ne modifie pas la capacité du canal d’entrée de LMB.
3. Les objectifs de service sont estimés à 60, 32, 16 et 8 ms selon la priorité d’origine, ou 2 ms lorsqu’un statut en attente est interrogé. Ce sont des échéances relatives à la réservation. Un tampon de 2 048 entrées atomiques contient des indices facultatifs d’interrogation. Une collision d’indice peut faire perdre un indice. Ce mécanisme ne lit aucune adresse mémorisée, ne donne aucun droit de publication et ne classe aucune requête comme collision ou route.
4. Si les emplacements, les crédits de commande ou les octets de transit sont épuisés, chaque file native peut conserver jusqu’à 16 soumissions supplémentaires dans la limite d’un tampon de transit, par défaut 32 Mio. Ceci retient des destinations et des références. La limite existante de deux tampons en cours reste active. Un achèvement remet les crédits et engage les soumissions admissibles dans l’ordre avec le permis déjà acquis. Le distributeur peut continuer sur l’autre file. Il attend toujours si cette réserve est pleine ou si le verrou de création est fermé.
5. Les blocs TXP compatibles rejoignent toujours la demande de leur tampon. Des destinations et formats différents restent indépendants. La publication des statuts, les erreurs, les reprises et les barrières GPU restent sous le contrôle des mécanismes de LMB.

## Anticiper et réguler séparément

La vitesse de caméra filtrée et la latence moyenne récente des changements publiés produisent une demande de distance supplémentaire de 0 à 120 pour mille. On garde le plafond de la bande de détail. Sans mouvement valide, la marge est nulle. Un lot ancien seul conserve au plus 15 pour mille de marge sans travail supplémentaire. La saturation des admissions, la pression mémoire et les intervalles trop longs peuvent annuler la marge. Une alerte forte impose une récupération de huit échantillons, alerte incluse. La marche de travail contrôle séparément le temps de préparation des textures et la rétention. Les limites explicites gardent priorité.

La règle nominale de 24 Gio accepte, pour le profil Mzz et la classe de cartes de 11 à moins de 14 Gio exclusivement, jusqu’à 512 Mio réservés par le système. La marge de RAM libre, la mémoire engagée disponible, le plafond du profil, le budget du pilote, la taille de l’arène et le verrou de sécurité restent obligatoires. La croissance au démarrage reste limitée à deux paliers de 128 Mio. Le plafond demandé ne garantit aucun palier. Le budget actif se lit dans le journal après initialisation. La limite de 512 Mio de rétention de textures a un autre rôle. La protection existante des textures redemandées dans les 60 s s’étend à cette classe de carte, dans la même enveloppe et sous réserve des options explicites.

## Mesures

Le moteur conserve les 30 colonnes de `flight.frames.csv`. Le compteur `dispatch_us` correspond au premier passage d’un lot. Les maxima de colonnes distinctes peuvent appartenir à des lots différents. Ne pas les soustraire.

Le fichier `flight.events.csv` utilise le compteur monotone Windows en microsecondes. Le producteur tente un envoi sans attente d’espace. Un rédacteur dédié vide son tampon périodiquement. Limites de 8 192 événements en file et 1 500 000 lignes par session. Vérifier la dernière date, les pertes cumulées et le marqueur de troncature avant toute analyse. La fin de trace peut manquer si le processus sort sans vider ses tampons. Le premier numéro de séquence augmenté de un identifie un lot. Zéro signifie qu’aucun lien direct n’est connu.

| Événement | id, lane | a, b, c, d |
|---|---|---|
| reserve | lot, file | taille en demandes, classe, statut associé, 0 |
| dispatch, resume | lot, file | âge, fenêtre, rang choisi, statut interrogé |
| chunk | lot, file | début de séquence augmenté de un, nombre, octets estimés, durée du passage |
| lock | lot, GPU | entrée du verrou global, verrou de file, 0, 0 |
| park, block | lot, GPU | masque de pression, octets demandés, octets disponibles, nombre en attente |
| issue | lot, GPU | ticket, attente totale avant admission, envoi, octets |
| return | lot, GPU | ticket, durée depuis admission incluant le rappel et les barrières, succès, octets |
| status | séquence augmentée de un, 0 | erreur, 0, 0, 0 |
| mip | changement, texture | âge, publication, 0, 0. Seulement échecs ou retards de plus de 66,667 ms |
| tick | 0, 0 | entrée Reflex, temps de boucle incluant la fin Reflex, 0, 0 |
| plan | vitesse en centi-unités/s, latence lissée | demande, marge appliquée, admissions freinées, masque de régulation |
| reuse | retraits, redemandes rapides | protections utilisées, octets concernés, protections courantes, blocs TXP joints |

GPU vaut 1 pour la file GPU et 0 pour la file mémoire. Pression par bits de poids 1, 2, 4 et 8 pour emplacements, crédits, octets et demandes déjà en attente. Régulation par bits de poids 1, 2 et 4 pour protection forte, marge insuffisante et occupation élevée. Le retour ne mesure pas uniquement le matériel. L’entrée dans DirectStorage ne donne pas l’heure à laquelle le SSD reçoit la commande. Le temps de boucle ne prouve pas qu’une collision ait été disponible.

## Comparaison

Le lanceur transmet MZZ_STREAM=1, MZZ_RC2=1 et MZZ_FLIGHT=1 en mode Stable adaptatif. Le mode Distribution seule conserve la logique RC1 pour la prévision, le seuil de RAM et la rétention. Le mode témoin RC1 omet MZZ_RC2. En lancement de laboratoire, MZZ_DISPATCH, MZZ_ADMISSION, MZZ_PREDICT, MZZ_POOL24 et MZZ_REUSE à 0 permettent des retraits individuels.

Exécuter `python -B tools/vice_trip.py flight.frames.csv --rc1-video` uniquement pour le fichier filmé d’origine. L’empreinte est contrôlée. Les neuf extraits totalisent 159 s. Pour une nouvelle capture, recaler le début sur le compteur Windows en microsecondes et utiliser `--start-us N --drive 10 30 --drive 50 80` avec les bornes réellement observées. Les statistiques utilisent le rang supérieur pour les percentiles. Les coïncidences dans les cinq secondes suivantes excluent les coupures de montage. La part d’attente occupée par les passages précédents est un indice, sans attribution automatique au disque.

Comparer à réglages, trafic et conditions de cache aussi proches que possible. Première cible sur 159 s comparables, au plus 14 intervalles de plus de 70 ms contre 74. Suivre la médiane, le P99 et le P99,9 indépendamment des attentes de distribution. Vérifier visuellement les textures, le décor, les collisions et la continuité des commandes. Pour les FPS natifs, refaire une passe sans génération et appliquer les garde-fous de `tools/vice_frames.py`.
