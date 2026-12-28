# VI Mzz Launcher 2.1.6 · MZZvice 2.3 RC1

Le numéro en bas du launcher est indépendant de la ligne **Runtime actif**. Cette révision reconnaît le moteur RC1 sur LMB 0.9.1. Installer le launcher seul ne change ni la DLL du moteur ni la sauvegarde. Les résultats des packs sont propres à la session et à la bibliothèque.

Dans **Paramètres → Avancé**, le prochain lancement affiche l’écran choisi, la génération demandée, le mode de streaming et le plafond. Le survol donne l’empreinte de la bibliothèque vérifiée. Le relevé de session conserve séparément la génération au démarrage et celle de la dernière image mesurée. La génération peut être en pause dans un menu. Un champ vide signifie que la mesure manque. Le budget réel du streaming dépend des marges disponibles. Un plafond de 4 250 Mio peut donner 4 233 Mio ou moins.

Pour cette qualification, **Stable** suit les réglages enregistrés dans F10. Le profil de départ utilise DLSS Ultra Quality K, génération ×2, Reflex Boost et reflets Ultra. La reconstruction de rayons est désactivée. Les ombres RT locales démarrent en Low. **Test · Medium** crée une copie temporaire des réglages lors du lancement. Les modifications F10 de cette copie restent isolées, mais la sauvegarde de jeu sélectionnée est toujours celle indiquée dans Data. Pour réutiliser le profil normal, choisir **Réglage actuel**.

1. Commencer en **Adaptatif**, en conservant la même partie et les mêmes choix graphiques. Marcher puis rouler, ouvrir la carte et le téléphone. Écourter l’essai si le sol disparaît ou si le personnage reste bloqué.
2. En cas de doute, choisir **Référence LMB** au démarrage suivant. Le moteur garde les mêmes chemins et les mêmes réglages graphiques, avec les optimisations de streaming MZZ désactivées.
3. Les modes **Sans le correctif des vues** et **Témoin · logique 2.3** servent à isoler les changements techniques. Le second conserve le nouveau diagnostic. Pour les anciennes éditions, utiliser les [options historiques](vice-2.3.md).
4. Une mesure native demande une courte passe séparée avec génération désactivée. Les FPS générés ne comptent pas dans cet objectif.

Les journaux locaux consignent une copie des réglages graphiques de départ et les mesures de présentation. Les changements de rendu en cours de partie se lisent séparément dans le journal du moteur. Aucun journal n’est envoyé automatiquement.
