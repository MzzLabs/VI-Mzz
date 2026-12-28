//! French translations for the settings menu and its performance readouts.

pub(super) fn translate(text: &str) -> String {
    let translated = match text {
        "Picture" => "Image",
        "Untested" => "Non testé",
        "Controls" => "Commandes",
        "Language" => "Langue",
        "now" => "immédiat",
        "Display" => "Écran",
        "Exposure (EV)" => "Exposition (EV)",
        "default" => "par défaut",
        "on" => "activé",
        "off" => "désactivé",
        "quality" => "qualité",
        "now, resets" => "au cycle suivant",
        "next start" => "au prochain lancement",
        "Settings" => "Paramètres",
        "Keyboard driving" => "Conduite au clavier",
        "Left/Right choose   A/Enter set   B/Esc cancel" => {
            "Gauche/Droite choisir   A/Entrée valider   B/Échap annuler"
        }
        "environment" => "environnement",
        "Read by the title; their effect on this host is not known." => {
            "Lu par le titre ; effet exact sur cet hôte inconnu."
        }
        "No hooks for this build: the title's settings are not changed." => {
            "Aucun hook pour cette version : les paramètres du titre ne sont pas modifiés."
        }
        "Up/Down move   Left/Right page   A/Enter change   B/Esc close   F10 hide" => {
            "Haut/Bas déplacer   Gauche/Droite page   A/Entrée modifier   B/Échap fermer   F10 masquer"
        }
        "DLSS where the card has it, else FSR" => "DLSS si supporté, sinon FSR",
        "full" => "complet",
        "native" => "natif",
        "balanced" => "équilibré",
        "low" => "bas",
        "medium" => "moyen",
        "high" => "élevé",
        "Resolution" => "Résolution",
        "Output size the title renders at: its window, its back buffers and the targets sized from the output (the render size is a part of it)." => {
            "Taille de sortie du titre : fenêtre, tampons arrière et cibles associées."
        }
        "the title makes its window and back buffers at this size once, at start" => {
            "le titre crée sa fenêtre et ses tampons arrière à cette taille une fois au démarrage"
        }
        "Window mode" => "Mode d'affichage",
        "Frame-rate cap" => "Limite d'IPS",
        "Frames a second the title aims for: the frame interval it asks for and the least step of its game clock." => {
            "Images par seconde visées : définit l'intervalle d'image et le pas minimal de l'horloge du jeu."
        }
        "Upscaler mode" => "Mode de mise à l'échelle",
        "ultra quality" => "ultra qualité",
        "Upscaler sharpening" => "Netteté après mise à l'échelle",
        "Frame generation" => "Génération d'images",
        "Frame generator" => "Générateur d'images",
        "The driver starts each frame's game tick as late as the card can take the frame, so what the pad does shows sooner. Boost also holds the card at its highest clock. NVIDIA cards."
        | "The driver starts each frame's game tick as late as the card can take the frame, so what the pad does shows sooner. Boost also holds the card at its" => {
            "Démarre la logique de jeu au plus tard pour réduire la latence. Boost maintient l'horloge max (NVIDIA)."
        }
        "Texture detail" => "Détail des textures",
        "Streamed textures one or two levels coarser than the title asks for, at every distance: each level down takes about three quarters off the nearest textures' memory on the card. For a card whose memory fills (the VRAM row of the panel, F9)."
        | "Streamed textures one or two levels coarser than the title asks for, at every distance: each level down takes about three quarters off the nearest" => {
            "Textures streamées 1 ou 2 niveaux plus bas : réduit d'env. 75% la VRAM des textures proches par niveau (voir F9)."
        }
        "1 level down" => "1 niveau en moins",
        "2 levels down" => "2 niveaux en moins",
        "First-person view" => "Vue à la première personne",
        "Render scale (title's)" => "Échelle de rendu (jeu)",
        "Temporal anti-aliasing" => "Anticrénelage TAA",
        "Motion blur" => "Flou de mouvement",
        "The title's motion blur." => "Flou de mouvement du titre.",
        "Motion blur limit" => "Limite du flou de mouvement",
        "Longest blur, the limit of the motion blur's length (the title's default is 16)." => {
            "Longueur maximale du flou de mouvement (16 par défaut)."
        }
        "Motion blur scale" => "Intensité du flou de mouvement",
        "Strength of the motion blur, a factor on its length (the title's default is 1)." => {
            "Intensité du flou de mouvement, facteur sur sa longueur (1 par défaut)."
        }
        "The picture's gamma, 2.4 at the title's default of 15 (gamma x 0.0533 + 1.6)." => {
            "Gamma de l'image, 2,4 à la valeur par défaut 15 (gamma x 0,0533 + 1,6)."
        }
        "Sync interval" => "Intervalle VSync",
        "Display refreshes a frame; it sets the frame rate only while the frame-rate cap is 0." => {
            "Rafraîchissements par image ; n'agit sur les IPS que si la limite est à 0."
        }
        "Desired frame rate" => "IPS souhaités",
        "A frame rate the title keeps beside the cap; no reader of it was found." => {
            "Fréquence d'images conservée par le titre hors plafond ; son utilisation reste inconnue."
        }
        "Sun shadow quality" => "Ombres du soleil",
        "Quality of the sun's shadows." => "Qualité des ombres du soleil.",
        "Global illumination quality" => "Illumination globale",
        "Quality of the global illumination." => "Qualité de l'illumination globale.",
        "Graphics quality preset" => "Préréglage graphique",
        "The title's graphics preset number; no reader of it was found." => {
            "Numéro de préréglage graphique du titre ; son utilisation reste inconnue."
        }
        "Lighting quality" => "Qualité de l'éclairage",
        "Quality of the lighting." => "Qualité de l'éclairage.",
        "Local shadow quality" => "Ombres locales",
        "Quality of the shadows of local lights." => "Qualité des ombres des lumières locales.",
        "Mirror quality" => "Qualité des miroirs",
        "Quality of mirror reflections." => "Qualité des reflets dans les miroirs.",
        "Particle quality" => "Qualité des particules",
        "Quality of particles." => "Qualité des particules.",
        "Reflection quality" => "Qualité des reflets",
        "Quality of reflections." => "Qualité des reflets.",
        "Subsurface scattering" => "Diffusion sous-surf.",
        "Quality of subsurface scattering (skin and the like)." => {
            "Qualité de la diffusion sous-surfacique (peau, etc.)."
        }
        "Tessellation level." => "Niveau de tessellation.",
        "Texture quality" => "Qualité des textures",
        "Texture quality; no reader of it was found." => {
            "Qualité des textures ; son utilisation reste inconnue."
        }
        "Water quality" => "Qualité de l'eau",
        "Quality of water." => "Qualité de l'eau.",
        "Asynchronous compute" => "Calcul asynchrone",
        "Lets the title run work on its asynchronous compute queue." => {
            "Autorise le titre à utiliser sa file de calcul asynchrone."
        }
        "Light through thin surfaces" => "Lumière surfaces fines",
        "Quality of light through thin surfaces (leaves, cloth)." => {
            "Qualité de la lumière traversant les surfaces fines (feuilles, tissu)."
        }
        "Ray-tracing structure quality" => "Structures de Ray Tracing",
        "Quality of the ray-tracing structures." => "Qualité des structures de Ray Tracing.",
        "Damage models" => "Modèles de dégâts",
        "Damage models of vehicles and objects." => "Modèles de dégâts des véhicules et objets.",
        "Decal quality" => "Qualité des décalcomanies",
        "Quality of decals." => "Qualité des décalcomanies.",
        "Decoration texture shift" => "Réduction textures déco",
        "Resolution of decoration textures, as a power-of-two shift down." => {
            "Résolution des textures décoratives, réduite en puissance de deux."
        }
        "Deep surface quality" => "Surfaces profondes",
        "Quality of deep surfaces (snow, mud, sand that deforms)." => {
            "Qualité des surfaces profondes (neige, boue, sable déformable)."
        }
        "Sun screen-space shadows" => "Ombres solaires écran",
        "Quality of the sun's screen-space shadows." => {
            "Qualité des ombres solaires en espace écran."
        }
        "Fur display quality" => "Qualité de la fourrure",
        "Quality of fur." => "Qualité de la fourrure.",
        "Grass detail distance" => "Distance détails herbe",
        "Distance scale of grass detail." => "Échelle de distance des détails de l'herbe.",
        "Hair memory budget" => "Budget VRAM cheveux",
        "Memory budget of hair on the card." => {
            "Budget mémoire des cheveux sur la carte graphique."
        }
        "Hair simulation quality" => "Simulation cheveux",
        "Quality of the hair simulation." => "Qualité de la simulation des cheveux.",
        "Object detail distance" => "Distance détails objets",
        "Distance scale of object detail." => "Échelle de distance des détails des objets.",
        "Texture distance, all" => "Dist. textures, toutes",
        "Texture detail distance scale, all textures." => {
            "Échelle de distance des détails pour toutes les textures."
        }
        "Texture distance, high mat." => "Dist. tex., mat. haut",
        "Texture detail distance scale, high-detail materials." => {
            "Échelle de distance pour matériaux haute qualité."
        }
        "Texture distance, medium mat." => "Dist. tex., mat. moy.",
        "Texture detail distance scale, medium-detail materials." => {
            "Échelle de distance pour matériaux qualité moyenne."
        }
        "Texture distance, low mat." => "Dist. tex., mat. bas",
        "Texture detail distance scale, low-detail materials." => {
            "Échelle de distance pour matériaux basse qualité."
        }
        "Texture distance, buildings" => "Dist. textures, bât.",
        "Texture detail distance scale, buildings." => {
            "Échelle de distance des textures des bâtiments."
        }
        "Texture distance, objects" => "Dist. textures, objets",
        "Texture detail distance scale, objects." => "Échelle de distance des textures des objets.",
        "Texture distance, HD models" => "Dist. textures, HD",
        "Texture detail distance scale, high-detail models." => {
            "Échelle de distance des textures pour modèles HD."
        }
        "Texture distance, lone HD" => "Dist. tex., HD isolés",
        "Texture detail distance scale, high-detail models without a parent." => {
            "Échelle de distance pour modèles HD sans parent."
        }
        "Texture distance, distant" => "Dist. textures, loin",
        "Texture detail distance scale, distant models." => {
            "Échelle de distance des textures pour modèles lointains."
        }
        "Texture distance, far 1" => "Dist. tex., loin 1",
        "Texture detail distance scale, far models, level 1." => {
            "Échelle de distance pour modèles très lointains, niv. 1."
        }
        "Texture distance, far 2" => "Dist. tex., loin 2",
        "Texture detail distance scale, far models, level 2." => {
            "Échelle de distance pour modèles très lointains, niv. 2."
        }
        "Texture distance, far 3" => "Dist. tex., loin 3",
        "Texture detail distance scale, far models, level 3." => {
            "Échelle de distance pour modèles très lointains, niv. 3."
        }
        "Texture distance, far 4" => "Dist. tex., loin 4",
        "Texture detail distance scale, far models, level 4." => {
            "Échelle de distance pour modèles très lointains, niv. 4."
        }
        "Small object cull size" => "Seuil petits objets",
        "Size under which small objects are not drawn." => {
            "Taille sous laquelle les petits objets ne sont pas dessinés."
        }
        "Texture upgrades a frame" => "Hausses texture/image",
        "Texture detail upgrades the streamer makes a frame at most." => {
            "Nombre maximal de hausses de niveau de texture par image."
        }
        "Texture streaming quality" => "Streaming textures",
        "Quality of texture streaming." => "Qualité du streaming de textures.",
        "Lens flare resolution shift" => "Résolution lens flare",
        "Resolution of lens flares, as a power-of-two division of the screen." => {
            "Résolution des reflets optiques, en division par puissance de deux."
        }
        "People texture limit" => "Textures personnages",
        "Highest texture quality of people." => "Qualité maximale des textures des personnages.",
        "People props texture limit" => "Textures accessoires",
        "Highest texture quality of people's props." => {
            "Qualité maximale des textures d'accessoires des personnages."
        }
        "Parallax occlusion quality" => "Qualité POM",
        "Quality of parallax occlusion mapping." => "Qualité du Parallax Occlusion Mapping.",
        "Ray-traced sun shadows" => "Ombres solaires RT",
        "Ray-traced shadows of the sun." => "Ombres solaires en Ray Tracing.",
        "Ray-traced local shadows" => "Ombres locales RT",
        "Ray-traced shadows of local lights." => "Ombres en Ray Tracing des lumières locales.",
        "Ray-traced distant lights" => "Lumières lointaines RT",
        "Ray-traced shadows of distant lights." => "Ombres en Ray Tracing des lumières lointaines.",
        "Ray-traced moving shadows" => "Ombres dynamiques RT",
        "Ray-traced shadows of moving objects." => "Ombres en Ray Tracing des objets mobiles.",
        "See-through shadow quality" => "Ombres translucides",
        "Quality of shadows of see-through surfaces." => {
            "Qualité des ombres des surfaces translucides."
        }
        "Tinted see-through shadows" => "Ombres teintées alpha",
        "Tinted shadows of see-through surfaces." => "Ombres teintées des surfaces translucides.",
        "Grass shadows" => "Ombres de l'herbe",
        "Quality of grass shadows." => "Qualité des ombres de l'herbe.",
        "Long shadows" => "Ombres longues",
        "Long shadows." => "Ombres longues.",
        "Particle shadows" => "Ombres particules",
        "Shadows of particles." => "Ombres des particules.",
        "Soft shadows" => "Ombres douces",
        "Soft shadows." => "Ombres douces.",
        "Sharpening strength (adv.)" => "Netteté (avancé)",
        "A second sharpening strength, of the advanced part; no reader of it was found." => {
            "Seconde intensité de netteté dans la section avancée ; son utilisation reste inconnue."
        }
        "Screen-space samples" => "Échantillons SSRO",
        "Samples of the screen-space reflection and occlusion." => {
            "Échantillons pour la réflexion et l'occlusion en espace écran."
        }
        "Transfer queues" => "Files de transfert",
        "Lets the title use its transfer queues." => {
            "Autorise le titre à utiliser ses files de transfert."
        }
        "Tree quality" => "Qualité des arbres",
        "Quality of trees." => "Qualité des arbres.",
        "Tree tessellation" => "Tessellation des arbres",
        "Imposter quality" => "Qualité des imposteurs",
        "Quality of imposters (flat stand-ins for distant objects)." => {
            "Qualité des imposteurs (substituts plats pour objets lointains)."
        }
        "Vehicle detail bias" => "Biais LOD véhicules",
        "Detail bias of vehicles." => "Biais de détail des véhicules.",
        "Vehicle texture limit" => "Textures véhicules",
        "Highest texture quality of vehicles." => "Qualité maximale des textures des véhicules.",
        "High-detail vehicles" => "Véhicules HD",
        "Vehicles in high detail at once." => "Véhicules en haute définition simultanément.",
        "Volumetric lighting quality" => "Éclairage volumétrique",
        "Quality of the lighting of volumetric effects." => {
            "Qualité d'éclairage des effets volumétriques."
        }
        "Volumetric full resolution" => "Volumétrie pleine rés.",
        "Ray marching of volumetric effects at an unclamped resolution." => {
            "Ray marching volumétrique à résolution non bridée."
        }
        "Water lighting quality" => "Éclairage de l'eau",
        "Quality of the lighting of water." => "Qualité de l'éclairage de l'eau.",
        "Water reflection width" => "Larg. reflets eau",
        "Width of the water reflection." => "Largeur des reflets sur l'eau.",
        "Water reflection height" => "Haut. reflets eau",
        "Height of the water reflection." => "Hauteur des reflets sur l'eau.",
        "Water screen-space reflection" => "SSR sur l'eau",
        "Screen-space reflections on water." => "Reflets en espace écran sur l'eau.",
        "Water simulation quality" => "Simulation de l'eau",
        "Quality of the water simulation." => "Qualité de la simulation de l'eau.",
        "Water wave simulation" => "Simulation des vagues",
        "Quality of the water surface wave simulation." => "Qualité de la simulation des vagues.",
        "Water tessellation" => "Tessellation de l'eau",
        "Tessellation of water." => "Tessellation de l'eau.",
        "Weapon texture limit" => "Textures armes",
        "Highest texture quality of weapons." => "Qualité maximale des textures des armes.",
        "Height-map shadow quality" => "Ombres du relief",
        "Quality of the world height-map shadows." => {
            "Qualité des ombres calculées à partir du relief du monde."
        }
        "Map multisampling" => "MSAA carte",
        "Multisampling of the map." => "Multi-échantillonnage de la carte.",
        "Variable-rate shading" => "Variable-Rate Shading",
        "Variable-rate shading." => "Ombrage à taux variable (VRS).",
        "Time-of-day quality" => "Qualité du cycle jour/nuit",
        "Quality of the time-of-day effects." => "Qualité des effets du cycle jour/nuit.",
        "Texture level bias" => "Biais mip textures",
        "Texture level bias added by hand (below 0 sharper, above 0 blurrier)." => {
            "Biais manuel de niveau de texture (négatif plus net, positif plus flou)."
        }
        "HDR & FX" => "HDR et effets",
        "RR Mode" => "Mode RR",
        "RR Preset" => "Préréglage RR",
        "HDR Brightness Multiplier" => "Facteur de luminosité HDR",
        "Scale HDR scene exposure from 0.25x to 4x. The highlight limit and HUD brightness stay the same." => {
            "Multiplie l'exposition HDR de 0,25 à 4. Le pic HDR et la luminosité de l'interface restent inchangés."
        }
        "HDR Peak Nits" => "Pic HDR en nits",
        "Set the highlight limit for HDR tone mapping. Display follows the reported peak." => {
            "Fixe la limite des hautes lumières HDR. La valeur Écran reprend le pic déclaré par le moniteur."
        }
        "HDR Tone Mapper" => "Courbe de tonalité HDR",
        "Choose a highlight curve for HDR10. Bypass uses the original picture without the HDR layer." => {
            "Choisit la courbe des hautes lumières HDR10. Sans traitement conserve l'image d'origine."
        }
        "Bypass" => "Sans traitement",
        "Game" => "Jeu",
        "Follow upscaler" => "Suivre la mise à l'échelle",
        "Launch default" => "Valeur au lancement",
        "Native mode is unavailable on this profile or backend." => {
            "Le mode natif est indisponible avec ce profil ou ce moteur de rendu."
        }
        "Rebind cancelled." => "Attribution annulée.",
        "auto (1.5s)" => "auto (1,5 s)",
        "Applied for this session." => "Appliqué pour cette session.",
        "Mouse & Keyboard inactive (check Enabled=1 or bindings.ini syntax)." => {
            "Clavier et souris inactifs. Vérifiez Enabled=1 et la syntaxe de bindings.ini."
        }
        "Could not save settings.ini. Check file access and try again." => {
            "Échec de l'enregistrement de settings.ini. Vérifiez l'accès au fichier, puis réessayez."
        }
        "at once, by the live vignette switch" => "immédiatement via le réglage de la vignette",
        "at once, by the live depth of field switch" => {
            "immédiatement via le réglage de la profondeur de champ"
        }
        "at once, by the layer" => "immédiatement via la couche de rendu",
        "at the title's frame reset, which the layer asks for" => {
            "lors de la réinitialisation du rendu demandée au jeu"
        }
        "at once" => "immédiatement",
        "at once, by the title's frame reset" => "immédiatement à la réinitialisation du rendu",
        "changing GI during play can cause moving lights" => {
            "modifier l'illumination globale en jeu peut faire bouger les lumières"
        }
        "Limiter:" => "Facteur limitant :",
        "Xbox Guide light" => "Voyant Guide Xbox",
        "Dynamic follows game effects. White LEDs use brightness only. Requires a compatible driver and controller." => {
            "Le mode dynamique suit les effets du jeu. Pour les voyants blancs, seule l'intensité varie. Pilote et manette compatibles requis."
        }
        "PlayStation light bar" => "Barre lumineuse PlayStation",
        "Dynamic follows game effects. Launch default restores the original light bar setting." => {
            "Le mode dynamique suit les effets du jeu. La valeur au lancement rétablit le réglage initial."
        }
        "DualSense trigger strength" => "Intensité des gâchettes DualSense",
        "Change resistance and vibration on adaptive triggers. Requires DualSense trigger effects." => {
            "Règle la résistance et la vibration des gâchettes adaptatives. Leurs effets doivent être activés."
        }
        "Aim sensitivity" => "Sensibilité de la visée",
        "1:1 native mouse sensitivity (rad/count). Hotkeys: [ / ] adjust live." => {
            "Sensibilité native de la souris en 1:1 (rad/impulsion). Réglage direct avec [ et ]."
        }
        "Stick sensitivity" => "Sensibilité du stick",
        "Mouse-to-right-stick speed (used on weapon wheel and Alt RightStickMouse)." => {
            "Vitesse du stick droit émulé par la souris, utilisée dans la roue des armes et avec Alt (RightStickMouse)."
        }
        "Invert Y" => "Inverser l'axe Y",
        "Invert vertical 1:1 mouse aiming." => {
            "Inverse la visée verticale de la souris en mode 1:1."
        }
        "Sprint mode" => "Mode de sprint",
        "Optional Auto-Sprint mode: tap (auto-tap A), holda (hold A), click/hold (LS for Standard FPS)." => {
            "Sprint automatique facultatif : appuis répétés sur A, maintien de A ou appui/maintien du stick gauche (FPS standard)."
        }
        "W/S gas/brake or throttle, Shift/Ctrl lean or pitch, Space handbrake/boat jump, Q/E yaw, G gear. F5 toggles." => {
            "W/S : accélérer et freiner. Maj/Ctrl : inclinaison ou tangage. Espace : frein à main ou saut en bateau. Q/E : lacet. G : rapport. F5 : basculer."
        }
        "Vehicle auto-center" => "Recentrage en véhicule",
        "Vehicle follow camera: auto (1.5s mouse hold), off (never), or on (stock). F8 cycles live." => {
            "Recentrage de la caméra en véhicule : auto (délai de 1,5 s après mouvement de souris), désactivé ou activé comme dans le jeu. F8 change le mode."
        }
        "Native PC actions" => "Actions PC natives",
        "Direct PC native controls: wheel weapon switch, H headlights, G quick-throw, X shoulder, Ctrl dive, RMB car aim." => {
            "Commandes PC directes : molette pour l'arme, H pour les phares, G pour le lancer rapide, X pour l'épaule, Ctrl pour plonger, clic droit pour viser en voiture."
        }
        "Wheel weapon switch" => "Changer d'arme à la molette",
        "Scroll wheel cycles weapons on foot and items inside Weapon Wheel (Map zoom and Menus unaffected)." => {
            "La molette fait défiler les armes à pied et les objets dans la roue des armes. Le zoom de la carte et les menus restent inchangés."
        }
        "Automatic controller layout" => "Disposition manette automatique",
        "Adapt on-foot keys to the controller layout. Turn off to send the buttons you mapped." => {
            "Adapte les touches à pied à la disposition de la manette. Désactivez pour utiliser vos affectations."
        }
        "Button prompts" => "Icônes de commande",
        "On-screen icon style: auto (PC key caps with bindings.ini), keys, xbox, or playstation." => {
            "Style des icônes à l'écran : auto (touches PC avec bindings.ini), clavier, Xbox ou PlayStation."
        }
        "Reset controls to defaults" => "Rétablir les commandes",
        "press Enter" => "appuyer sur Entrée",
        "Restore all default Mouse & Keyboard settings and bindings in bindings.ini." => {
            "Rétablit les paramètres et les affectations clavier et souris dans bindings.ini."
        }
        "Controller and mouse & keyboard (use Classic for bindings)." => {
            "Manette, clavier et souris. Utilisez Classic pour les affectations."
        }
        "[ Press key... ]" => "[ Appuyer sur une touche… ]",
        "Press any keyboard key or Mouse1..Mouse5 to bind. Esc cancels; Delete clears." => {
            "Appuyez sur une touche ou un bouton de souris (1 à 5). Échap annule. Suppr efface."
        }
        "Confirm to apply for this session. Launch settings are unchanged." => {
            "Confirmez pour cette session. Les paramètres de lancement restent inchangés."
        }
        "Applies immediately and saves to bindings.ini. Hotkeys: F5 on-foot, F6 cursor, F8 auto-center, [/] sens." => {
            "Application immédiate et enregistrement dans bindings.ini. Raccourcis : F5 à pied, F6 curseur, F8 recentrage, [/] sensibilité."
        }
        "Inactive: Mouse & Keyboard disabled (LARP_MNK=0, Enabled=0, or invalid bindings.ini)." => {
            "Clavier et souris inactifs (LARP_MNK=0, Enabled=0 ou bindings.ini invalide)."
        }
        "HDR only" => "HDR uniquement",
        "Applies this session at the next DLSS frame reset when RR is active." => {
            "S'applique pour cette session à la prochaine réinitialisation de DLSS avec RR actif."
        }
        "Applies this session on the next RR dispatch." => {
            "S'applique pour cette session au prochain traitement RR."
        }
        "Preview live. Confirm to keep this exposure for this session." => {
            "Aperçu en direct. Confirmez pour garder cette exposition pendant la session."
        }
        "Requires HDR10 output and tone mapping enabled at launch." => {
            "Nécessite la sortie HDR10 et le mappage des tons dès le lancement."
        }
        "HDR10 is inactive." => "HDR10 inactif.",
        "Preview live. Confirm to keep this setting for this session." => {
            "Aperçu en direct. Confirmez pour garder ce réglage pendant la session."
        }
        "Display, performance, upscaling, and world density." => {
            "Affichage, performances, mise à l'échelle et densité du monde."
        }
        "HDR, camera, screen effects, and overlay options." => {
            "HDR, caméra, effets visuels et options de superposition."
        }
        "Vignette (Dark Edges)" => "Vignette (coins assombris)",
        "Darken the corners in SDR and HDR. The screen gradient and aim vignette have separate controls." => {
            "Assombrit les coins en SDR et HDR. Le dégradé et la vignette de visée se règlent séparément."
        }
        "Preview live. LARP_VIGNETTE sets the launch value. Changes last for this session." => {
            "Aperçu en direct. LARP_VIGNETTE fixe la valeur au lancement. Le réglage dure le temps de la session."
        }
        "Preview live. Confirm to save to settings.ini." => {
            "Aperçu en direct. Confirmez pour enregistrer dans settings.ini."
        }
        "Started with blur stripped. Restart with depth of field on to restore it." => {
            "Le jeu a démarré sans flou. Redémarrez avec la profondeur de champ activée pour le rétablir."
        }
        "Off skips the depth of field blur passes." => {
            "Désactivé, le rendu ignore les passes de flou de profondeur de champ."
        }
        "Applies now and saves to settings.ini. Launch overrides still take priority." => {
            "Application immédiate et enregistrement dans settings.ini. Les paramètres de lancement gardent la priorité."
        }
        "General" => "Général",
        "Monitor" => "Écran",
        "Language used by the runtime overlays." => "Langue des interfaces affichées en jeu.",
        "Choose the Windows display for the game window." => {
            "Choisissez l'écran Windows où afficher la fenêtre du jeu."
        }
        "Applies now." => "Application immédiate.",
        "Unavailable" => "Indisponible",
        "No Windows displays are available." => "Windows ne signale aucun écran disponible.",
        "Language, display, and window mode." => "Langue, écran et mode d'affichage.",
        "Ray Reconstruction mode" => "Mode Ray Reconstruction",
        "Render scale while DLSS Ray Reconstruction is active. Default follows Upscaler mode." => {
            "Échelle de rendu avec DLSS Ray Reconstruction. La valeur par défaut suit le mode de mise à l'échelle."
        }
        "Ray Reconstruction preset" => "Préréglage Ray Reconstruction",
        "Choose D, E or F. Auto uses E for Balanced and higher, F for Performance and Ultra Performance." => {
            "Choisissez D, E ou F. En mode Auto, E s'applique à Équilibré et au-delà, F à Performance et Ultra performance."
        }
        "Adjust scene brightness in SDR or HDR10. Zero leaves the picture unchanged." => {
            "Ajuste la luminosité de la scène en SDR ou HDR10. Zéro conserve l'image d'origine."
        }
        "Borderless: fills the whole monitor with Direct Flip and instant Alt+Tab (default). Windowed: standard movable window with a frame. Alt+Enter toggles while playing."
        | "Borderless: fills the whole monitor with Direct Flip and instant Alt+Tab (default). Windowed: standard movable window with a frame. Alt+Enter" => {
            "Sans bordure : occupe tout l'écran avec Direct Flip et Alt+Tab instantané (par défaut). Fenêtré : fenêtre déplaçable avec cadre. Alt+Entrée bascule en jeu."
        }
        "HDR10 output (BT.2020 PQ). Requires Windows HDR turned on for your display; falls back cleanly to SDR otherwise." => {
            "Sortie HDR10 (BT.2020 PQ). Activez le HDR dans Windows pour cet écran. À défaut, le jeu passe en SDR."
        }
        "the title queries HDR capability once at startup" => {
            "le jeu vérifie la prise en charge du HDR au démarrage"
        }
        "HDR peak brightness" => "Pic de luminosité HDR",
        "Brightest highlights in HDR, in nits. Set it to your display's peak brightness. The game's default is 1000." => {
            "Pic des hautes lumières HDR, en nits. Choisissez le pic de votre écran. Le jeu utilise 1 000 par défaut."
        }
        "HDR black level" => "Niveau de noir HDR",
        "How dark the shadows get in HDR. Lower gives deeper blacks. The game's default is 50." => {
            "Intensité des ombres en HDR. Baissez la valeur pour des noirs plus profonds. Le jeu utilise 50 par défaut."
        }
        "HDR brightness" => "Luminosité HDR",
        "Overall brightness of the picture in HDR. Highlights stay under the peak brightness. The game's default is 50." => {
            "Luminosité générale en HDR. Les hautes lumières restent sous le pic HDR. Le jeu utilise 50 par défaut."
        }
        "HDR HUD brightness" => "Luminosité HUD en HDR",
        "Brightness of the HUD, the game's menus and the F9 and F10 overlays in HDR, in nits. The default is 150." => {
            "Luminosité du HUD, des menus et des interfaces F9 et F10 en HDR, en nits. Valeur par défaut : 150."
        }
        "Upscaler" => "Mise à l'échelle",
        "Game Default (TAAU) uses the game's upscaler. At 1920x1080 it renders at 1280x720. Select DLSS, FSR or XeSS to change the render scale." => {
            "Le TAAU du jeu calcule l'image en 1 280 × 720 pour une sortie en 1 920 × 1 080. Choisissez DLSS, FSR ou XeSS pour modifier l'échelle."
        }
        "Series S defaults to Quality (1280x720 at 1920x1080), Series X to Quality. Native DLAA on Series S is experimental up to 2560x1440." => {
            "Qualité par défaut sur Series S (1 280 × 720 pour 1 920 × 1 080) et Series X. Le DLAA natif sur Series S est expérimental jusqu'à 2 560 × 1 440."
        }
        "Sharpening strength for the upscaled picture (off to 1.0): runs AMD RCAS or CAS under DLSS, FSR's own RCAS under FSR, none with the title's own upscaler."
        | "Sharpening strength for the upscaled picture (off to 1.0): runs AMD RCAS or CAS under DLSS, FSR's own RCAS under FSR, none with the title's own" => {
            "Netteté de l'image mise à l'échelle (de désactivée à 1). DLSS utilise AMD RCAS ou CAS, FSR son propre RCAS. Le TAAU du jeu ignore ce réglage."
        }
        "DLSS sharpener" => "Filtre de netteté DLSS",
        "Sharpening filter used with DLSS: AMD RCAS (anti-ringing + denoise, default) or AMD CAS (contrast-adaptive micro-contrast). Switches live." => {
            "Filtre de netteté DLSS : AMD RCAS (réduction des halos et du bruit, par défaut) ou AMD CAS (microcontraste adaptatif). Application immédiate."
        }
        "Use DLSS to denoise ray-traced reflections and shadows. Requires nvngx_dlssd.dll. The title's spatial filters are configured at startup." => {
            "DLSS réduit le bruit des reflets et des ombres en Ray Tracing. Nécessite nvngx_dlssd.dll. Le jeu configure ses filtres spatiaux au lancement."
        }
        "Neural Rendering (DLSS 5)" => "Rendu neuronal (DLSS 5)",
        "Off by default. Native Windows + upscaler. Get Runtimes in System. RTX 50 uses NVIDIA-signed NGX. RTX 20/30/40 uses hash-pinned openNR." => {
            "Désactivé par défaut. Windows natif et mise à l'échelle requis. Runtimes dans Système. RTX 50 : NGX signé par NVIDIA. RTX 20/30/40 : version openNR vérifiée par empreinte."
        }
        "Neural Rendering resolution" => "Résolution du rendu neuronal",
        "Sets the model resolution. Lower settings reduce GPU work and fine detail. The display resolution stays the same." => {
            "Règle la résolution du modèle. La réduire allège la charge GPU et atténue les détails fins. La résolution d'affichage reste identique."
        }
        "Pictures generated between the title's frames: one, two or three to each (2x to 4x; FSR is 2x; XeSS is 2x on NVIDIA/AMD and up to 4x on Intel Arc). Needs DLSS, FSR or XeSS upscaling."
        | "Pictures generated between the title's frames: one, two or three to each (2x to 4x; FSR is 2x; XeSS is 2x on NVIDIA/AMD and up to 4x on Intel Arc)." => {
            "Insère 1 à 3 images entre les images du jeu (×2 à ×4). FSR : ×2. XeSS : ×2 sur NVIDIA/AMD, jusqu'à ×4 sur Intel Arc. Mise à l'échelle DLSS, FSR ou XeSS requise."
        }
        "What generates the pictures between the title's frames: NVIDIA DLSS frame generation (Streamline; RTX 40/50 or MFG-Unlocker), AMD FSR (2x on any card), or Intel XeSS (2x on NVIDIA/AMD, 2x-4x on Intel Arc; libxess_fg.dll + libxell.dll in xess\\ beside vodka.exe; takes effect on restart)."
        | "What generates the pictures between the title's frames: NVIDIA DLSS frame generation (Streamline; RTX 40/50 or MFG-Unlocker), AMD FSR (2x on any" => {
            "Moteur de génération d'images : NVIDIA DLSS via Streamline (RTX 40/50 ou MFG-Unlocker), AMD FSR (×2 sur toute carte) ou Intel XeSS (×2 sur NVIDIA/AMD, ×2 à ×4 sur Intel Arc, avec libxess_fg.dll et libxell.dll dans xess\\ près de vodka.exe, redémarrage requis)."
        }
        "Experimental. Warps the 3D view to your aim. RTX, nvngx_latewarp.dll and an upscaler. Alone or with DLSS FG, not FSR/XeSS FG. Off by default." => {
            "Expérimental. Recadre la vue 3D selon la visée. RTX, nvngx_latewarp.dll et mise à l'échelle requis. Fonctionne seul ou avec la génération DLSS. Désactivé par défaut."
        }
        "Frame Warp reach" => "Amplitude de Frame Warp",
        "Degrees Frame Warp may turn a frame (less in 3rd person, vehicles, low FPS). Above 1.9 leaves NGX's cleanest kernel: more edge smear." => {
            "Rotation maximale de Frame Warp en degrés, réduite à la troisième personne, en véhicule ou à bas débit d'images. Au-delà de 1,9°, les bords peuvent baver davantage."
        }
        "Depth of field" => "Profondeur de champ",
        "Experimental. Off: no depth-of-field blur, everything stays in focus." => {
            "Expérimental. Désactivez le flou de profondeur de champ pour garder l'ensemble de la scène net."
        }
        "the title's shaders are translated with it once, at start" => {
            "les shaders du jeu sont traduits avec ce réglage au démarrage"
        }
        "Switches to the character's view on foot and while driving. F7 also toggles it. Game build 1.0.2.1 only." => {
            "Adopte le point de vue du personnage à pied et en véhicule. F7 bascule la vue. Version 1.0.2.1 uniquement."
        }
        "First-person FOV" => "Champ de vision à la 1re personne",
        "Base horizontal field of view at 16:9. Zoom still works." => {
            "Champ de vision horizontal de base en 16:9. Le zoom reste disponible."
        }
        "Experimental. Off: the corners of the picture are not darkened (the final pass runs a little slower)." => {
            "Expérimental. Désactivez pour éclaircir les coins. La dernière passe de rendu ralentit légèrement."
        }
        "Aim and speed vignette" => "Vignette de visée et de vitesse",
        "Experimental, game build 1.0.2.1 only. Off: no dark vignette when aiming or moving fast; the exposure then stays as it is too." => {
            "Expérimental, version 1.0.2.1 uniquement. Désactivez la vignette en visée et à grande vitesse pour conserver aussi l'exposition courante."
        }
        "the title's code is patched for it once, before it runs" => {
            "le code du jeu est ajusté avant son exécution"
        }
        "Dark screen edges" => "Bords de l'écran assombris",
        "Experimental, partial: if square blocks show, turn it back on. Off: the top, bottom and sides are not darkened." => {
            "Expérimental et partiel. Désactivez pour conserver la luminosité des bords. Réactivez si des blocs apparaissent."
        }
        "Heat haze" => "Mirage thermique",
        "Experimental. Off: skips heat shimmer distortion while keeping sky and atmosphere intact." => {
            "Expérimental. Désactivez la distorsion thermique pour conserver le ciel et l'atmosphère sans ondulation."
        }
        "Draw distance scale" => "Distance d'affichage",
        "Scales object, grass and nearby texture detail distances. Default 100%. Higher values increase CPU and VRAM use." => {
            "Ajuste les distances de détail des objets, de l'herbe et des textures proches. Au-delà des 100 % par défaut, le jeu utilise plus de CPU et de VRAM."
        }
        "Crowd density" => "Densité de la foule",
        "Scales ambient pedestrian and scenario spawn density live (0% to 150%) to cut CPU AI and draw load (1.0.2.1)." => {
            "Règle en direct (0 à 150 %) l'apparition de piétons et de scènes ambiantes. Réduisez la densité pour alléger la charge CPU et le rendu (1.0.2.1)."
        }
        "Traffic density" => "Densité du trafic",
        "Scales road and parked vehicle spawn density live (0% to 150%) to cut CPU simulation and draw load (1.0.2.1)." => {
            "Règle en direct (0 à 150 %) l'apparition de véhicules en circulation et en stationnement pour ajuster la charge de simulation et de rendu (1.0.2.1)."
        }
        "The title's own render size as a part of the output size; while DLSS or FSR upscales its size is used instead." => {
            "Résolution de rendu du jeu par rapport à la sortie. DLSS et FSR utilisent leur propre échelle lorsqu'ils sont actifs."
        }
        "0 turns TAA off. External temporal upscalers use 1 instead of 0 to preserve camera jitter." => {
            "0 désactive le TAA. La mise à l'échelle temporelle externe utilise 1 pour conserver le décalage entre les images."
        }
        "Rain Fix override (F10)" => "Correctif pluie (F10)",
        "Default follows the launcher. On or Off overrides it immediately. Missions and cutscenes keep their own rain." => {
            "Par défaut, suit le lanceur. Activez ou désactivez pour changer l'effet immédiatement. Les missions et cinématiques gardent leur propre pluie."
        }
        "Performance overlay size" => "Taille de l'interface F9",
        "Resize the F9 performance overlay and its text. Large sizes shrink to fit the screen." => {
            "Redimensionne l'interface de performances F9 et son texte. La taille s'ajuste à l'espace disponible à l'écran."
        }
        "Performance overlay opacity" => "Opacité de l'interface F9",
        "How solid the F9 overlay's background is. Lower lets more of the game show through." => {
            "Diminuez l'opacité du fond de l'interface F9 pour mieux voir le jeu derrière."
        }
        "Perf Alerts" => "Alertes de performances",
        "Auto warns only when VRAM, memory or shader compiling hurts FPS (F11 hides it). Always shows what limits FPS at the top. Off: none." => {
            "Auto avertit si la mémoire ou la compilation des shaders ralentit le jeu. Toujours affiche le facteur limitant en haut. F11 masque les alertes."
        }
        "a crash was reported after changing reflections during play" => {
            "un plantage a été signalé après modification des reflets en jeu"
        }
        "Volumetrics quality" => "Qualité des effets volumétriques",
        "Quality of volumetric effects (fog, light shafts)." => {
            "Qualité des effets volumétriques (brouillard et faisceaux de lumière)."
        }
        "Tessellation of trees. Off can reduce tree flicker and GPU load; needs a restart." => {
            "Tessellation des arbres. La désactiver peut réduire le scintillement et la charge GPU. Redémarrage requis."
        }
        "tessellation changes require a restart to avoid geometry corruption" => {
            "redémarrez après modification de la tessellation pour éviter les défauts de géométrie"
        }
        "default (on)" => "par défaut (activé)",
        "default (off)" => "par défaut (désactivé)",
        "Default (ON)" => "Par défaut (activé)",
        "Default (OFF)" => "Par défaut (désactivé)",
        "Key / Mouse" => "Touche / souris",
        "Bind" => "Attribuer",
        "Del" => "Suppr",
        "Clear" => "Effacer",
        "Esc" => "Échap",
        "Cancel" => "Annuler",
        "Left/Right" => "Gauche/Droite",
        "Adjust" => "Ajuster",
        "Down" => "Bas",
        "Reset" => "Rétablir",
        "[Reset]" => "[Rétablir]",
        "Enter" => "Entrée",
        "Enter / A" => "Entrée / A",
        "Save" => "Enregistrer",
        "Esc / B" => "Échap / B",
        "Preview" => "Aperçu",
        "Keep" => "Conserver",
        "Choose" => "Choisir",
        "Apply" => "Appliquer",
        "Arrows / D-Pad" => "Flèches / croix",
        "Navigate" => "Naviguer",
        "L/R / LB·RB" => "G/D / LB·RB",
        "Tab" => "Onglet",
        "Toggle / Edit" => "Modifier",
        "Close" => "Fermer",
        "Hide" => "Masquer",
        "SETTINGS" => "PARAMÈTRES",
        "ON" => "ACTIF",
        "OFF" => "INACTIF",
        "RR ON" => "RR ACTIF",
        "NR ON" => "RN ACTIF",
        "restart required" => "redémarrage requis",
        "SESSION SNAPSHOT" => "SESSION EN COURS",
        "RESTART REQUIRED" => "REDÉMARRAGE REQUIS",
        "ENGINE & STATUS" => "MOTEUR ET ÉTAT",
        "SELECTED SETTING" => "PARAMÈTRE SÉLECTIONNÉ",
        "Enabled" => "Activé",
        "Disabled" => "Désactivé",
        "Instant" => "Immédiat",
        "Instant Reset" => "Au cycle suivant",
        "Next Launch" => "Au démarrage",
        "Env Locked" => "Fixé par l'environnement",
        "Configure this option to tune visual fidelity, latency, or frame pacing." => {
            "Ajuste la qualité de l'image, la latence ou la régularité des images."
        }
        "Saved automatically to settings.ini." => "Enregistrement automatique dans settings.ini.",
        "PERFORMANCE ADVISOR" => "INDICATEURS DE PERFORMANCE",
        "GPU UTILIZATION" => "UTILISATION DU GPU",
        "VRAM FULL" => "VRAM SATURÉE",
        "SHARED GPU MEMORY" => "MÉMOIRE GPU PARTAGÉE",
        "SHARED FULL" => "MÉM. PARTAGÉE SATURÉE",
        "VIRTUAL MEMORY" => "MÉMOIRE VIRTUELLE",
        "LOW MEMORY" => "MÉMOIRE FAIBLE",
        "COMPILING" => "COMPILATION",
        "SHADERS" => "SHADERS",
        "CAP" => "LIM.",
        "FPS CAP" => "LIMITE D'IPS",
        "GPU BOUND" => "LIMITÉ PAR LE GPU",
        "CPU BOUND" => "LIMITÉ PAR LE CPU",
        "LIVE" => "EN DIRECT",
        "Auto Display" => "Écran automatique",
        "Standard Pipeline" => "Pipeline standard",
        "OUTPUT" => "SORTIE",
        "PIPELINE" => "PIPELINE",
        "measuring..." => "mesure en cours…",
        "ultra performance" => "ultra performance",
        "borderless" => "Plein écran sans bordure",
        "windowed" => "Fenêtré",
        "Borderless" => "Plein écran sans bordure",
        "Windowed" => "Fenêtré",
        "always" => "toujours",
        "Always" => "Toujours",
        "Compatibility" => "Compatibilité",
        "Performance" => "Performance",
        "Quality" => "Qualité",
        "Balanced" => "Équilibré",
        "Ultra Quality" => "Ultra qualité",
        "Low" => "Bas",
        "Medium" => "Moyen",
        "High" => "Élevé",
        "Native" => "Natif",
        "Default" => "Par défaut",
        "Off" => "Désactivé",
        "On" => "Activé",
        "dynamic" => "dynamique",
        "strong" => "forte",
        "weak" => "faible",
        "none" => "aucune",
        "keys" => "clavier",
        "hold" => "maintenir",
        "tap" => "appui répété",
        "holda" => "maintenir A",
        "click/hold" => "appui/maintien",
        "Game Default" => "Par défaut du jeu",
        "Game Default (TAAU)" => "Par défaut du jeu (TAAU)",
        "Press key or Mouse1-5   Esc cancel   Delete clear" => {
            "Touche ou bouton souris 1–5   Échap annuler   Suppr effacer"
        }
        "Up/Down move  Left/Right tab  Enter edit/rebind  Esc close  F10 hide" => {
            "Haut/Bas naviguer   Gauche/Droite onglet   Entrée modifier   Échap fermer   F10 masquer"
        }
        "Left/Right preview   A/Enter keep   B/Esc cancel" => {
            "Gauche/Droite aperçu   A/Entrée conserver   B/Échap annuler"
        }
        "Left/Right adjust   Down reset   A/Enter save   B/Esc cancel" => {
            "Gauche/Droite ajuster   Bas rétablir   A/Entrée enregistrer   B/Échap annuler"
        }
        "Move / Gas (LS Up)" => "Avancer / accélérer (LS haut)",
        "Move forward on foot, accelerate in vehicles when KeyboardDriving=1." => {
            "Avance à pied et accélère en véhicule si KeyboardDriving=1."
        }
        "Back / Brake (LS Down)" => "Reculer / freiner (LS bas)",
        "Move backward on foot, brake/reverse in vehicles when KeyboardDriving=1." => {
            "Recule à pied, freine ou recule en véhicule si KeyboardDriving=1."
        }
        "Strafe / Steer Left" => "Se déplacer / braquer à gauche",
        "Left stick left." => "Stick gauche vers la gauche.",
        "Strafe / Steer Right" => "Se déplacer / braquer à droite",
        "Left stick right." => "Stick gauche vers la droite.",
        "Auto-Sprint (Optional)" => "Sprint automatique (facultatif)",
        "Optional dedicated sprint key while moving (uses SprintMode: tap/holda/click/hold). Default none since A = Shift, Enter." => {
            "Touche de sprint en mouvement selon SprintMode. Aucune par défaut car A correspond à Maj et Entrée."
        }
        "Shoot / Right Trigger" => "Tirer / gâchette droite",
        "Hold O for half RT. Add Alt (RightStickMouse) outside paired prompts or in vehicles. Top-row 9/0 lower/raise. Release O to reset. Free keys only." => {
            "Maintenez O pour une demi-pression de RT. Ajoutez Alt hors des invites combinées ou en véhicule. 9/0 ajuste. Relâchez O pour rétablir. Touches libres uniquement."
        }
        "Aim / Left Trigger" => "Viser / gâchette gauche",
        "Hold U for half LT. Add Alt (RightStickMouse) outside paired prompts or in vehicles. Top-row 7/8 lower/raise. Release U to reset. Free keys only." => {
            "Maintenez U pour une demi-pression de LT. Ajoutez Alt hors des invites combinées ou en véhicule. 7/8 ajuste. Relâchez U pour rétablir. Touches libres uniquement."
        }
        "Sprint / Confirm (A)" => "Sprinter / valider (A)",
        "Xbox A button: sprint/run, swim faster, confirm in menus (Shift + Enter by default)." => {
            "Bouton Xbox A : courir, nager plus vite et confirmer dans les menus (Maj et Entrée par défaut)."
        }
        "Reload / Cancel (B)" => "Recharger / annuler (B)",
        "Xbox B button (reload, cancel/back)." => "Bouton Xbox B : recharger, annuler ou revenir.",
        "Jump / Melee (X)" => "Sauter / mêlée (X)",
        "Xbox X button (jump, climb, boat jump, Auto Drive, Camera 1/2/3 on Hold Down, drive-by weapon switch)." => {
            "Bouton Xbox X : saut, escalade, saut en bateau, conduite automatique, caméras 1/2/3 en maintenant Bas et changement d'arme en véhicule."
        }
        "Enter / Exit Vehicle (Y)" => "Monter / descendre (Y)",
        "Xbox Y button." => "Bouton Xbox Y.",
        "Weapon Wheel / Loadout (LB)" => "Roue des armes / équipement (LB)",
        "Xbox Left Bumper." => "Bumper gauche Xbox.",
        "Cover / Car Fire (RB)" => "À couvert / tir en voiture (RB)",
        "Xbox Right Bumper." => "Bumper droit Xbox.",
        "Crouch / Gear (LS)" => "S'accroupir / train (LS)",
        "Crouch on foot. Driving uses Shift/Ctrl to lean. In flight dedicated pitch keys take priority." => {
            "S'accroupit à pied. Maj/Ctrl incline en conduite. En vol, les touches de tangage dédiées sont prioritaires."
        }
        "Look Behind (RS)" => "Regarder derrière (RS)",
        "Xbox Right Stick click." => "Appui sur le stick droit Xbox.",
        "Focus / Special (LS+RS)" => "Concentration / spécial (LS+RS)",
        "1-button LS + RS press simultaneously." => {
            "Appuie simultanément sur LS et RS avec une seule touche."
        }
        "Pause / Menu (Start)" => "Pause / menu (Start)",
        "Open pause menu." => "Ouvre le menu de pause.",
        "Map / View" => "Carte / View",
        "Sends the View button to open the map. For Quick Navigation, hold D-Pad Down and press Space to cycle cameras. Press F7 for first-person view." => {
            "Envoie View pour ouvrir la carte. Maintenez Bas sur la croix et appuyez sur Espace pour changer de caméra. F7 active la vue à la première personne."
        }
        "D-Pad Up (Phone)" => "Croix haut (téléphone)",
        "D-Pad Up / Cellphone." => "Haut sur la croix pour le téléphone.",
        "D-Pad Down" => "Croix bas",
        "Hold for Quick Navigation. Press Space while holding to cycle cameras." => {
            "Maintenez pour la navigation rapide et appuyez sur Espace pour changer de caméra."
        }
        "D-Pad Left" => "Croix gauche",
        "D-Pad Left / Vehicle Menu." => "Gauche sur la croix pour le menu du véhicule.",
        "D-Pad Right / Interact" => "Croix droite / interagir",
        "D-Pad Right / Context Interact / Partner Menu." => {
            "Droite sur la croix pour interagir selon le contexte ou ouvrir le menu du partenaire."
        }
        "Horn" => "Klaxon",
        "Sound the horn while driving. Ctrl and Shift are reserved for leaning by default." => {
            "Klaxonne en conduite. Ctrl et Maj servent par défaut à s'incliner."
        }
        "Driving Handbrake (A)" => "Frein à main (A)",
        "Land-vehicle handbrake when KeyboardDriving=1 (boats keep Space=X to jump)." => {
            "Frein à main des véhicules terrestres si KeyboardDriving=1. En bateau, Espace=X conserve le saut."
        }
        "Aircraft Yaw Left (X)" => "Lacet gauche en vol (X)",
        "Yaw left in aircraft when KeyboardDriving=1 (Space fires RB when Q is yaw)." => {
            "Oriente l'avion à gauche si KeyboardDriving=1. Espace envoie RB lorsque Q commande le lacet."
        }
        "Aircraft Yaw Right (B)" => "Lacet droit en vol (B)",
        "Yaw right in aircraft when KeyboardDriving=1 (default E; Delete disables)." => {
            "Oriente l'avion à droite si KeyboardDriving=1. E par défaut. Suppr désactive."
        }
        "Aircraft Pitch Forward" => "Piquer en vol",
        "Lower the nose. Bind both pitch directions to use forward/back for throttle." => {
            "Abaisse le nez. Attribuez les deux axes de tangage pour utiliser avant/arrière comme commande des gaz."
        }
        "Aircraft Pitch Back" => "Cabrer en vol",
        "Raise the nose. Clear either pitch direction to restore forward/back for pitch." => {
            "Relève le nez. Effacez l'un des deux sens pour rétablir le tangage avec avant/arrière."
        }
        "Aircraft Landing Gear (LS)" => "Train d'atterrissage (LS)",
        "Toggle landing gear while piloting. This key takes priority over Quick Throw." => {
            "Sort ou rentre le train d'atterrissage. Cette touche a priorité sur le lancer rapide."
        }
        "Vehicle Headlights (Native)" => "Phares (commande native)",
        "Native PC headlights toggle in cars without ducking (requires NativeActions=1)." => {
            "Allume ou éteint les phares sans se baisser (NativeActions=1 requis)."
        }
        "Quick Throw / Detonate" => "Lancer vite / détoner",
        "Native PC quick-throw while aiming and detonate explosives (requires NativeActions=1)." => {
            "Lance rapidement en visant et fait détoner les explosifs (NativeActions=1 requis)."
        }
        "Switch Shoulder (Aiming)" => "Changer d'épaule en visant",
        "Native PC camera shoulder swap while aiming on foot without jumping (requires NativeActions=1)." => {
            "Change l'épaule de la caméra en visant à pied sans sauter (NativeActions=1 requis)."
        }
        "Swim Dive (Native)" => "Plonger (commande native)",
        "Native PC underwater dive key while swimming (requires NativeActions=1)." => {
            "Plonge sous l'eau pendant la nage (NativeActions=1 requis)."
        }
        "Vehicle Drive-By Aim" => "Viser depuis le véhicule",
        "Native PC car/boat drive-by aim without braking or opening Weapon Wheel (requires NativeActions=1)." => {
            "Vise en voiture ou en bateau sans freiner ni ouvrir la roue des armes (NativeActions=1 requis)."
        }
        "Mouse -> Right Stick" => "Souris vers stick droit",
        "Hold under NativeAim=1 for a steady 360-degree Right Stick with mouse (hotwiring/lockpicking/fishing)." => {
            "Maintenez avec NativeAim=1 pour émuler le stick droit sur 360° avec la souris (démarrage forcé, crochetage et pêche)."
        }
        "Right Stick Up (Minigame)" => "Stick droit haut (mini-jeu)",
        "Keyboard Right Stick up fallback. Hold the mouse right-stick modifier (default Alt) for full WASD in vehicles." => {
            "Remplace le haut du stick droit. Maintenez le modificateur souris (Alt par défaut) pour retrouver WASD en véhicule."
        }
        "Right Stick Down (Minigame)" => "Stick droit bas (mini-jeu)",
        "Keyboard Right Stick down fallback (hotwiring/lockpicking)." => {
            "Remplace le bas du stick droit au clavier (démarrage forcé et crochetage)."
        }
        "Right Stick Left (Minigame)" => "Stick droit gauche (mini-jeu)",
        "Keyboard Right Stick left fallback (hotwiring/lockpicking)." => {
            "Remplace la gauche du stick droit au clavier (démarrage forcé et crochetage)."
        }
        "Right Stick Right (Minigame)" => "Stick droit droite (mini-jeu)",
        "Keyboard Right Stick right fallback (hotwiring/lockpicking)." => {
            "Remplace la droite du stick droit au clavier (démarrage forcé et crochetage)."
        }
        "F11" => "F11",
        "Alerts dismissed with F11 for this session." => {
            "Alertes masquées avec F11 pour cette session."
        }
        "Limiter bar hidden with F11; press it again to show." => {
            "Indicateur masqué. Appuyez de nouveau sur F11 pour l'afficher."
        }
        "FPS" => "IPS",
        "Locked" => "Verrouillé",
        _ => return translate_dynamic(text),
    };
    translated.to_owned()
}

// Paths, key names and numeric readings stay verbatim.
fn translate_dynamic(text: &str) -> String {
    if let Some(value) = text.strip_prefix("< ").and_then(|v| v.strip_suffix(" >")) {
        return format!("< {} >", translate(value));
    }
    if let Some(value) = text
        .strip_prefix("default (")
        .and_then(|v| v.strip_suffix(')'))
    {
        return format!("par défaut ({})", translate(value));
    }
    if let Some(reason) = text
        .strip_prefix("at the next start (")
        .and_then(|v| v.strip_suffix(')'))
    {
        return format!("au prochain lancement ({})", translate(reason));
    }
    if let Some((value, _)) = text
        .strip_prefix("Default: ")
        .and_then(|s| s.split_once(". Applies immediately and saves to bindings.ini."))
    {
        return format!(
            "Par défaut : {}. Application immédiate et enregistrement dans bindings.ini.",
            translate(value)
        );
    }
    if let Some(value) = text.strip_prefix("Fixed by ") {
        for (ending, message) in [
            (" in the environment.", "dans l'environnement."),
            (
                " in the environment: not changed here.",
                "dans l'environnement. Réglage verrouillé ici.",
            ),
            (
                " in the environment; the file's value is not used.",
                "dans l'environnement. Ce réglage a priorité sur le fichier.",
            ),
            (" at launch.", "au lancement."),
        ] {
            if let Some(variable) = value.strip_suffix(ending) {
                return format!("Fixé par {variable} {message}");
            }
        }
    }

    for (prefix, replacement) in [
        (
            "Could not save bindings.ini ",
            "Échec de l'enregistrement de bindings.ini ",
        ),
        (
            "Could not reset bindings.ini ",
            "Échec de la réinitialisation de bindings.ini ",
        ),
        ("Could not bind ", "Échec de l'attribution de "),
        ("Reset controls to defaults ", "Commandes rétablies "),
        ("written to ", "enregistré dans "),
        ("Bound ", "Attribution : "),
        ("Cleared ", "Attribution effacée : "),
        ("File: ", "Fichier : "),
        ("This run: ", "Cette session : "),
        ("Compiling shaders (", "Compilation des shaders ("),
        ("FPS cap (", "Limite d'IPS ("),
        ("Capped at ", "Limité à "),
        ("VRAM FULL", "VRAM SATURÉE"),
        ("LOW VIRTUAL MEMORY", "MÉMOIRE VIRTUELLE FAIBLE"),
        ("SHARED GPU MEMORY LOW", "MÉMOIRE GPU PARTAGÉE FAIBLE"),
        ("Native ", "Natif "),
        ("AimSensitivity -> ", "Sensibilité de la visée → "),
        ("Sensitivity -> ", "Sensibilité du stick → "),
        ("InvertY -> ", "Inversion de l'axe Y → "),
        ("SprintMode -> ", "Mode de sprint → "),
        ("KeyboardDriving -> ", "Conduite au clavier → "),
        ("VehicleAutoCenter -> ", "Recentrage en véhicule → "),
        ("NativeActions -> ", "Actions PC natives → "),
        ("WheelWeaponSwitch -> ", "Changement d'arme à la molette → "),
        ("AutoPadLayout -> ", "Disposition manette automatique → "),
        ("Prompts -> ", "Icônes de commande → "),
    ] {
        if let Some(rest) = text.strip_prefix(prefix) {
            return format!("{replacement}{}", translate_message_parts(rest));
        }
    }
    if text.starts_with("CPU (") || text.starts_with("GPU (") {
        return translate_message_parts(text);
    }
    if let Some(number) = text.strip_suffix(" GB") {
        if number
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '.' | '/' | ' '))
        {
            return format!("{number} Go");
        }
    }
    text.to_owned()
}

fn translate_message_parts(text: &str) -> String {
    let (main, advice) = text.split_once(" - ").unwrap_or((text, ""));
    let main = main
        .replace(" (saved ", " (enregistré dans ")
        .replace(", could not save ", ", échec de l'enregistrement ")
        .replace("(next start, ", "(au prochain lancement, ")
        .replace("% busy", " %")
        .replace(" GB left)", " Go restants)")
        .replace(" GB)", " Go)")
        .replace(" left)", " restants)")
        .replace(" FPS", " IPS")
        .replace("Frame-rate cap)", "Limite d'IPS)");
    if advice.is_empty() {
        return main;
    }
    let advice = match advice {
        "turn off NR or Texture detail" => {
            "coupez le rendu neuronal ou réduisez le détail des textures"
        }
        "lower Texture detail or RR" => "réduisez le détail des textures ou désactivez RR",
        "lower Texture detail or DLSS" => "réduisez le détail des textures ou le mode DLSS",
        "close apps / grow page file" => {
            "fermez des applications ou augmentez la mémoire virtuelle"
        }
        "close background apps" => "fermez les applications en arrière-plan",
        "raise cap in F10" => "relevez la limite dans F10",
        "turn off Neural Rendering or lower DLSS mode" => {
            "coupez le rendu neuronal ou réduisez le mode DLSS"
        }
        "enable Frame Gen or lower DLSS mode" => {
            "activez la génération d'images ou réduisez le mode DLSS"
        }
        "lower DLSS mode or resolution" => "réduisez le mode DLSS ou la résolution",
        "close background apps (graphics won't help)" => "fermez les applications en arrière-plan",
        "enable Frame Gen (lower graphics won't help)" => "activez la génération d'images",
        _ => advice,
    };
    format!("{main} - {advice}")
}
