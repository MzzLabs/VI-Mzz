# MZZvice 2.3 · Streaming adaptatif

Candidat Windows local, issu de MZZvice 2.2 et de LMB 0.9.1 (amont `8e9044a`). L’identifiant du cache reste `v090-1`, avec l’interface des shaders en version 9. Aucun changement de traduction ni des conteneurs de textures. Le launcher identifie la bibliothèque par son empreinte et conserve les historiques de sessions séparés. Une installation du launcher seul laisse la version du moteur en place.

Ce document décrit le premier candidat avec VI Mzz Launcher 2.1.5. Les règles et les mesures ont évolué dans les [versions RC1 et RC2](MZZ-VICE-2.3-RC.md).

## Comment fonctionne le réglage adaptatif

Le moteur distingue les pages de streaming en mémoire système et les niveaux de détail des textures conservés sur la carte graphique. Le budget de la première réserve se décide à l’initialisation. Le travail de préchargement et la quantité conservée peuvent ensuite varier sans redimensionner une réserve en cours de lecture.

| Mécanisme | Décision et limites |
|---|---|
| Réserve système | Sur la classe 12 Gio (11 à moins de 14 Gio dédiés), l’extension exige plus de 16 Gio de RAM, les protections de LMB, une arène valide et des marges RAM et engagement. L’extension est au maximum de deux pas de 128 Mio, limitée aussi par le budget graphique, l’arène et le plafond demandé. Un plafond inférieur au budget d’origine ne force aucune réduction supplémentaire. |
| Régulation | Environ quatre sondages par seconde. La montée exige quatre relevés favorables consécutifs et de la demande. Elle s’arrête à quatre paliers. Retour au niveau de base si la RAM disponible passe sous 2 Gio, la marge d’engagement sous 3 Gio, la marge graphique sous 768 Mio ou le délai entre images au-dessus de 90 ms. Huit sondages de temporisation après pression. |
| Conservation | Jusqu’à 32 Mio supplémentaires par palier, sans dépasser 512 Mio sur la classe visée. Un réglage explicite de LMB garde la priorité. Les protections d’éviction restent en place. |
| Anticipation | Le déplacement de la caméra et le délai moyen des changements de détail modulent la distance de demande des textures, dans la limite de 12 % et du niveau utile à la résolution de sortie. Une coupure, un virage brusque ou une caméra absente annulent la marge. Cette approximation ne connaît ni le tracé futur ni la nature de chaque objet. La gestion des collisions reste native. |
| Temps de résidence | Sur le réglage automatique, entre 2 et 4 ms de travail visé par image. Un travail déjà commencé finit normalement. La limite concerne la prochaine opération et respecte les délais de sécurité du GPU et les vidages synchrones. |
| Matériaux | Une liste qui réussit à réserver une page plus petite réutilise cette information. La tentative suivante évite de redemander systématiquement la taille refusée. Le tampon d’origine reste disponible pour la comparaison. |

Si les sondes manquent, le moteur cesse d’ajouter une marge. Les fichiers de configuration et la mémoire physique disponible peuvent limiter le résultat. Une valeur demandée de 4 250 Mio sur une réserve initiale de 3 977 Mio donne au plus 4 233 Mio. Le résultat réel doit être lu dans la session.

## Vérification comparative

1. Dans VI Mzz Launcher 2.1.5, ouvrir **Paramètres → Avancé** avec le profil Stable. Utiliser **Référence LMB**, threads et tampon par défaut, ombres actuelles. Conserver la même résolution, le même DLSS, la même sauvegarde de test et un cache dans un état comparable.
2. Rejouer un trajet ville, voie rapide et virages avec **Adaptatif**. Comparer les temps d’image réellement rendue, le nombre de pauses de plus de 100 et 200 ms, les textures tardives et l’évolution de la mémoire. Mesurer le débit natif avec la génération désactivée. Évaluer séparément le confort en ×2.
3. En cas d’écart, isoler **Textures seules** et **Matériaux seuls**. Pour les ombres, comparer le réglage courant à **Test · Low** sur la même scène après redémarrage. Vérifier aussi les reflets des carrosseries et de l’eau. La copie de test est isolée.
4. Contrôler une session courte puis 30 à 45 minutes de conduite. Revenir à **Référence LMB** avec le tampon et les threads par défaut en cas de problème. La 2.2 reste la référence installée tant que la migration du moteur n’a pas été effectuée séparément.

## Lecture des mesures

`MZZ_FLIGHT=1` utilise le tampon asynchrone de 64 images. Une capture intervient toutes les 48 présentations et sur les incidents de plus de 100 ms ou de plus de 45 ms avant soumission. Le délai minimal et la boîte d’envoi bornée peuvent laisser des trous. Dédupliquer par session et `present_id`, séparer les états de génération et indiquer les manques. Le 1 % low se calcule en divisant 1 000 par la moyenne en ms du centième le plus lent.

Dans la télémétrie de conduite, `mzz_stream` indique la validité des sondes, les marges, le budget initial, le palier, le temps ciblé et les changements de détail. Les compteurs de changements vont de l’ouverture au traitement de la demande prête côté moteur. Ils excluent les réutilisations immédiates et ne mesurent pas la première apparition à l’écran. `page_retries` et `page_exhausted` séparent les nouvelles tentatives des échecs à taille minimale.

**Validation en jeu en attente.** Le seuil visé de 15 à 16 FPS sur le 1 % low correspond à 66,7 à 62,5 ms. Aucun gain de FPS, de latence ou de qualité des ombres n’est annoncé sur la seule base des tests logiciels.
