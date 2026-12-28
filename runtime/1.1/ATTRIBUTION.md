# Provenance et crédits

## Filiation

**Mzz Vice 1.1 est une reprise indépendante du code VODKA 0.9.2, maintenue par MzzLabs. Les crédits et notices des projets d’origine sont conservés dans la documentation.** VODKA est crédité à **skuza et ses contributeurs**. Les essais et modifications de MzzLabs n’impliquent aucune validation des projets d’origine.

- Révision de base : [`330ec3044bb28214297d22537148ecd81efd78fd`](https://github.com/MzzLabs/VI-Mzz/blob/main/docs/runtime/README.md).
- Branche Vice 1.1 : [`7c2b5f71fc66044fc223ddfeae76ce0e2ea8002c`](https://github.com/MzzLabs/VI-Mzz/blob/main/docs/runtime/README.md).
- La branche de travail d’origine est **shallow** à la révision de base. Pour publier sans récupérer l’ancien amont, la branche GitHub commence par un **snapshot racine dont l’arbre est identique à celui du candidat** (`7f59ed175897b8491c793fa2233d3596a3d7e4d3`). Le commit candidat reste `7c2b5f71fc66044fc223ddfeae76ce0e2ea8002c` et le SHA-256 du binaire reste `da29561165dc6fa0d9455c6fb06e5c7a77504cb326db1a993e58ad9113ebe7de`. L’historique shallow n’est pas inclus.
- Le README amont, ses instructions et sa liste détaillée de contributeurs sont conservés dans [README.vodka.md](README.vodka.md). Le journal amont est conservé dans [CHANGELOG.md](CHANGELOG.md).
- Licence du fork : [GPL-3.0-or-later](LICENSE). Les composants tiers conservent leurs licences et avis respectifs.

## Apports MzzLabs sur la base 0.9.2

| Révision | Apport |
|---|---|
| [`878de7f`](https://github.com/MzzLabs/VI-Mzz/blob/main/docs/runtime/README.md) | Port des politiques Lite sur 0.9.2 sans remplacer le pacing, DirectStorage ou la logique d’affichage amont ; mesures de streaming, budget texture adaptatif, garde-fou du tas NVIDIA et Frame Generation de session. |
| [`fed86a1`](https://github.com/MzzLabs/VI-Mzz/blob/main/docs/runtime/README.md) | Séparation des attentes BCpack lentes des autres files, par format et par classe, dans les compteurs de diagnostic. |
| [`ee61c34`](https://github.com/MzzLabs/VI-Mzz/blob/main/docs/runtime/README.md) | File et présentation asynchrones des cartes de trophées dans l’overlay natif. |
| [`fc7e1d1`](https://github.com/MzzLabs/VI-Mzz/blob/main/docs/runtime/README.md) | Notification uniquement après un commit de sauvegarde d’histoire réussi. |
| [`32878e8`](https://github.com/MzzLabs/VI-Mzz/blob/main/docs/runtime/README.md) | Versions de commit, distinction entre preview et changement réel, reçus de présentation et tests explicites. |
| [`7c2b5f7`](https://github.com/MzzLabs/VI-Mzz/blob/main/docs/runtime/README.md) | Consommation du raccourci Ctrl+Maj+F8 même lorsque le lecteur est hors ligne, sans déclencher de preview sur les répétitions. |

Ces changements sont des apports du fork, pas des contributions attribuées à VODKA amont.

## Projets amont et sources intégrées

La section **License and credits** de [README.vodka.md](README.vodka.md) conserve la liste détaillée fournie par VODKA. Elle crédite notamment les projets et contributeurs suivants, ainsi que leurs propres sources :

- VODKA, [larp / CNF](https://github.com/larpcity/larp), [VIctory](https://github.com/Marvisak/VIctory) et [XCL](https://github.com/ivall/xcl) ;
- [Darner](https://git.gtahub.st/TrustNo1/Darner), [Tequila](https://github.com/recompdev/tequila), [larp-more-better](https://github.com/larp-more-better/larp-more-better) et [OceanDrive](https://oceanport.site/SpaYco/OceanDrive) ;
- [Community Enhanced larp](https://github.com/gamingwithhomie/larp), [LarpCeption](https://github.com/larpalpatin/LarpCeption), [Frontier](https://git.gtahub.st/cuddlyblanket/larp-frontier), GIMZZY (GimzzyLarpSrcV3.0.0) et [MiniXS](https://github.com/Androtim/MiniXS) ;
- [VI-Ultrawide](https://github.com/outcome/VI-Ultrawide), [Universal MFG-Unlocker](https://github.com/dashdogy/MFG-Unlocker), [Whiskey](https://github.com/nerofrizzy/Whiskey) et [PengVIn](https://git.gtahub.st/joshdude/PengVIn) ;
- [dualsense-ps5-parity](https://github.com/Chris346logo/dualsense-ps5-parity), dualsense-companion (vingt-2, MIT), SAxense (egormanga) et TriggerEffectGenerator (Nielk1) ;
- [Boxon](https://github.com/CaullenOmdahl/Boxon), [DropItLikeItsHot](https://github.com/RicerBoy/DropItLikeItsHot), [Clancy](https://github.com/ka1qux/clancy-larp) et [jaxe](https://git.gtahub.st/MrEikka/jaxe).

Les nombreux contributeurs individuels et correctifs énumérés par VODKA restent crédités dans ce document amont. Leur présence ici ne signifie pas que chaque projet a été validé sur la configuration Mzz.

## Écosystème connecté, distribué séparément

Ces projets ne sont pas embarqués dans le binaire du runtime. Leurs licences et leurs distributions restent distinctes :

- [VI Mzz Launcher](https://github.com/MzzLabs/VI-Mzz), interface MzzLabs pour les runtimes, profils, données, mods, succès et mises à jour ;
- [Save Garage](https://github.com/NotHGM/save-garage), références du catalogue de trophées et du journal d’histoire utilisées par le launcher ;
- [PortWatch VI](https://portwatch-vi.xyz/), catalogue communautaire et mesures publiques consultés par le launcher ;
- [GTA-VI-Spotify-Radio](https://github.com/c4k3ss/GTA-VI-Spotify-Radio), [ViceGarage](https://github.com/vicegarage/vicegarage), [ViceGaragePics](https://github.com/vicegarage/vicegaragepics), [Kerosene](https://github.com/ACDevkit/Kerosene), [Chainsaw](https://github.com/ppcsahur123-dotcom/Chainsaw), [Homestead](https://git.gtahub.st/seven/homestead), [Leonida Exchange](https://github.com/Geovannisz/leonida-exchange), [Companion Pets](https://github.com/kadiratesdev/gta6-companion-pets) et [VISE](https://github.com/letilav0/VISE).

## Technologies et marques

Microsoft Direct3D 12, DirectStorage et Agility SDK, NVIDIA DLSS/Reflex/Streamline, AMD FidelityFX, Intel XeSS et SDL3 sont utilisés selon leurs licences et distributions respectives. Les binaires propriétaire ne sont pas inclus dans ce dépôt. NVIDIA, AMD, Intel, Microsoft, Rockstar Games, Grand Theft Auto et les autres marques citées appartiennent à leurs propriétaires. Aucune affiliation ou approbation n’est revendiquée.
