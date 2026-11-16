# Roadmap Space3D

Légende : `[ ]` à faire · `[x]` terminé. Une phase = une session (≲ 8 fichiers, ≲ 500 lignes). **DoD** = definition of done.
Stack : Rust + wgpu + egui (ADR-0001). Une branche par Step (`step-N-nom`), un commit par phase.
Phases marquées *(ajoutée)* : détail non précisé dans le prompt initial, à valider si tu veux les modifier.

## Step 0 — Découverte & décision (branche `step-0-discovery`)
- [x] **P0.1** Recherche + `TECH_PROPOSAL.md`. DoD : comparatif, recommandation, risques.
- [x] **P0.2** Décision utilisateur + ADR-0001. DoD : `DECISIONS.md` à jour.
- [x] **P0.3** Scaffold dépôt, `CLAUDE.md`, docs, scripts build/CI Linux + Windows. DoD : `scripts/check.sh` passe sous Linux ; workflow CI écrit.

## Step 1 — Fondation & shell UI (`step-1-foundation`)
- [x] **P1.1** Fenêtre vide Linux + Windows. Figer les versions wgpu/egui/egui_dock/winit compatibles (ADR si écart). DoD : fenêtre egui+wgpu s'ouvre sous Wayland et X11 ; CI verte ; capture d'écran.
- [x] **P1.2** Thème moderne, docking, 4 workspaces (Model → Scene → Render → Composite). **Jalon de validation visuelle de l'UI.** DoD : layouts sauvegardés par workspace ; capture validée par l'utilisateur *(code fait, validation visuelle en attente)*.
- [x] **P1.3** Viewport 3D (grille, caméra orbite/pan/zoom, détection des capacités GPU). DoD : cube éclairé navigable ; log des capacités ; démarrage OK avec `llvmpipe`.
- [x] **P1.4** Scene graph + système de commandes undo/redo. DoD : tests unitaires undo/redo ; Ctrl+Z/Y dans l'UI.
- [x] **P1.5** Sauvegarde/chargement projet (format versionné + migrations). DoD : round-trip testé ; ancien format rejeté proprement.
- [x] **P1.6** Réglages + i18n FR/EN + logs (+ autosave de base). DoD : langue OS par défaut, bascule à chaud ; fichier de log.

## Step 2 — Cœur du modeleur (`step-2-modeler`)
- [x] **P2.1** Structure de maillage half-edge + primitives. DoD : primitives valides (manifold) testées.
- [x] **P2.2** Maillages dans la scène (nœud portant un maillage, menu « Ajouter » avec toutes les primitives, rendu des maillages de la scène à la place du cube de démo) + sélection (objet/face) + gizmos de transformation. DoD : primitives ajoutables et visibles dans le viewport, picking + gizmo avec undo. *(plafond de fichiers/lignes volontairement relâché, validé par l'utilisateur)*
- [x] **P2.3** Extrude / inset / bevel. DoD : opérateurs testés (topologie valide). *(inclut le stockage du maillage édité dans le nœud, format projet v2, boutons dans le viewport)*
- [x] **P2.3b** Gizmos sur la face sélectionnée (déplacer / tourner / échelle autour de son centre, aperçu en direct, un pas d'annulation). *(mini-phase ajoutée à la demande de l'utilisateur ; une seule face, sans multi-sélection)*
- [x] **P2.4** Mirror / array. DoD : symétrie et répétition non destructives. *(pile de modificateurs sur le nœud, ADR-0012, format projet v3)*
- [x] **P2.5** Booléens (ADR sur la bibliothèque avant la phase). DoD : union/différence/intersection robustes sur cas tests.
- [x] **P2.6** Import/export glTF 2.0 + OBJ. DoD : round-trip testé. *(ADR-0014 ; menu Fichier → Importer / Exporter, un pas d'annulation)*
- [x] **P2.7** Matériaux de base + UV triplanaires. DoD : matériau assignable par objet/face, visible dans le viewport. *(ADR-0015 ; bibliothèque dans la scène, format projet v4, palette GPU, damier UV de contrôle)*

## Step 3 — Générateurs procéduraux (`step-3-generators`)
- [x] **P3.1** Framework de générateurs (seed, schéma de paramètres → UI auto, re-roll/lock). DoD : déterminisme par seed testé. *(ADR-0016 ; générateur d'essai « pylône », recette stockée sur le nœud, projet v5)*
- [x] **P3.2** Greebles / kitbash + bibliothèque de pièces. DoD : scatter sur faces sélectionnées (densité, échelle, style, seed). *(ADR-0017 ; 5 pièces, 5 styles, face choisie ou objet entier ; la sélection multiple de faces reste à faire côté éditeur)*
- [x] **P3.3** Vaisseau v1 (blockout de coque). DoD : formes variées, symétrie G/D. *(ADR-0018 ; générateur `ship` : 5 silhouettes, ailes, moteurs, passerelle ; symétrie par construction)*
- [x] **P3.4** Vaisseau v2 (panneaux, détails, moteurs, lumières). DoD : rendu convaincant en un clic. *(ADR-0019 ; panneaux, hublots, antennes, feux de navigation, lueur des moteurs ; faces étiquetées → matériaux créés à l'ajout)*
- [x] **P3.5** Presets de style (militaire, cargo, élégant/rétro, alien). DoD : 4 presets reconnaissables. *(ADR-0020 ; `Recipe::with_preset`, 4 boutons « Style » dans le panneau Générateur)*
- [x] **P3.6** Bâtiments / mégastructures. DoD : tours, arches, ponts, blocs modulaires. *(ADR-0021 ; générateur `building` : 4 types, fenêtres éclairées, bandeaux, balises)*
- [x] **P3.7** Ville par instanciation + LOD. DoD : 100k+ instances fluides. *(ADR-0022 ; `city_layout` dans `space3d-gen`, `render_instanced` avec culling + LOD dans `space3d-render` ; 110 000 bâtiments en ≈ 3 ms/image sur RADV ; moteur seulement, sans nœud de scène)*
- [x] **P3.7b** Ville dans la scène *(mini-phase ajoutée à la demande de l'utilisateur lors du découpage de P3.7)*. DoD : Ajouter → Ville depuis l'app ; nœud « Ville » (paramètres + graine, format projet v6), variantes de bâtiments + LOD générés, panneau de paramètres FR/EN, 100k+ bâtiments visibles et fluides dans le viewport. *(ADR-0023 ; générateur `city` dont le maillage est le sol, bâtiments instanciés par `CityLayer` dans `space3d-app`, projet v6)*
- [x] **P3.8** Générateur de robots. DoD : humanoïde/mécha/drone depuis bibliothèque de pièces. *(ADR-0024 ; générateur `robot` : 3 types, 4 têtes, 3 mains, mécha à 2–6 pattes, drone à 3–8 rotors ; yeux, cockpit et feux étiquetés)*

## Step 4 — Space kit (`step-4-spacekit`)
- [x] **P4.1** Champ d'étoiles + nébuleuse procédurale (shader monde). DoD : palette/seed/densité/glow éditables ; sert d'éclairage. *(ADR-0025 ; `WorldParams` + `SetWorld`, shader `sky.wgsl`, éclairage ambiant/principal tiré du ciel, projet v7, section « Monde »)*
- [x] **P4.2** Planètes (surface). DoD : terrestre/gazeuse/glace. *(ADR-0026 ; `PlanetParams` + `planet_surface`, shader `planet.wgsl`, `Node::planet` + `SetPlanet`, projet v8, menu Ajouter → Planètes, section « Planète »)*
- [x] **P4.3** Atmosphères + nuages (+ lumières de ville côté nuit). DoD : halo atmosphérique correct. *(ADR-0027 ; `cloud_density`, halo `atmosphere.wgsl` sur coquille, villes côté nuit, projet v9, réglages dans « Planète »)*
- [x] **P4.4** Anneaux + lunes. DoD : anneaux type Saturne avec ombres. *(ADR-0028 ; `ring_density` + ombres analytiques dans les deux sens, pipeline `ring` (quad sans tampon), type `PlanetKind::Moon` à cratères, projet v10, réglages « Anneaux » dans « Planète »)*
- [x] **P4.5** Champs d'astéroïdes / ceintures. DoD : instanciation fluide. *(ADR-0029 ; générateur `asteroids` (ceinture / nuage, jusqu'à 250 000 rochers) dans `space3d-spacekit` + `space3d-gen`, `FieldLayer` dans l'app, 3 niveaux de détail ; 200 000 rochers en 4–9 ms/image sur RADV ; format projet inchangé)*
- [x] **P4.6** Soleils/étoiles + lueurs d'objectif. DoD : flares réglables. *(ADR-0030 ; `StarParams` + `star_color` + `flare_ghosts`, `Node::star` + `SetStar`, projet v11, shader `star.wgsl` et 2ᵉ passe `flare.rs` qui lit la profondeur ; Ajouter → Étoiles, sections « Étoile » et « Lueurs d'objectif »)*
- [x] **P4.7** Grandes échelles (vaisseau ↔ planète : rendu relatif caméra, f64, reversed-Z). DoD : zoom continu sans jitter. Objectif : 20+ assets au total. *(ADR-0031 ; relatif caméra / `f64` / reversed-Z existaient déjà ; planètes, étoiles et atmosphères deviennent des impostors sphériques analytiques (`sphere.wgsl`, altitude de l'œil en `f64`), atmosphère en 2ᵉ passe qui lit la profondeur ; test : image identique à 10⁹ de l'origine, zoom 1,5 → 10⁶. Catalogue ≈ 22 assets ; **stations spatiales et débris** de la liste du kit restent à faire)*

## Step 5 — Matériaux & éclairage (`step-5-materials`)
- [x] **P5.1** Système PBR + bibliothèque de presets. DoD : métal/rugosité/émissif. *(ADR-0032 ; GGX + Smith + Schlick + reflet du ciel + vernis dans `mesh_lit.wgsl`, `specular` / `clearcoat` / `clearcoat_roughness`, projet v12, 24 préréglages dans `material_presets.rs`, menu « Préréglages »)*
- [x] **P5.2** Shaders de coque procéduraux (plaques, panel lines, usure, saleté). DoD : coque « hard-surface » en un clic. *(ADR-0033 ; bloc `Hull` du matériau, `shaders/hull.wgsl`, projet v13, catégorie de préréglages « Coques procédurales », section repliable dans Propriétés)*
- [x] **P5.3** Workflow émissif (lumières, cartes d'émission). DoD : bandes de fenêtres orange. *(ADR-0034 ; bloc `EmissionMap` du matériau (uniforme / bandes / fenêtres), `shaders/emission.wgsl`, écrêtage doux qui garde la teinte, projet v14, catégorie de préréglages « Fenêtres et bandes lumineuses », section repliable « Carte d'émission »)*
- [x] **P5.4** Lumières, caméra, profondeur de champ. DoD : soleil/area/point ; focale + DOF. *(ADR-0035 ; nœuds lumière (soleil / ponctuelle / zone) + `SetLight`, `shade_lights` (point représentatif), objectif `LensParams` + `SetLens`, `dof.rs` / `dof.wgsl`, les étoiles éclairent la scène, projet v15, repères dans la vue, sections « Lumière » et « Caméra »)*
- [x] **P5.5** Brouillard / atmosphère / volumétrie. DoD : haze visible dans le viewport. *(ADR-0036 ; `FogParams` + `SetFog`, passe plein écran `fog.rs` / `shaders/fog.wgsl` (brouillard de hauteur analytique, lueur vers la lumière principale, voile sur le ciel), projet v16, section « Brouillard » ; rayons de lumière et volumes hétérogènes reportés à P6.1 / P7.3)*

## Step 6 — Qualité temps réel (`step-6-realtime`) *(phases ajoutées)*
- [x] **P6.1** Ombres. DoD : ombres stables sur grandes scènes. *(ADR-0037 ; `ShadowParams` + `SetShadows`, cascades de la lumière principale `shadow.rs` / `shadow_pass.rs` / `shaders/shadow.wgsl`, centre aimanté sur la grille des texels, portée automatique qui suit le zoom, projet v17, section « Ombres »)*
  - [x] *(suite P6.1)* Élagage des instances **par cascade**, y compris celles hors champ qui projettent désormais. *(ADR-0038 ; `instance_shadow.rs`, `shadow::Bounds`, `InstanceStats::shadow_drawn`)*
  - [x] *(suite P6.1)* Extraction de `viewport.rs` (499 → 399 lignes). *(`scene_pass.rs` = passe principale, `slots::blocks` / `ObjectSlots::ensure`, `ShadowMaps::resize` ; aucun changement de rendu)*
  - [x] *(suite P6.1)* Rayons de lumière dans le brouillard. *(ADR-0039 ; `FogParams::rays`, lueur coupée par les cartes d'ombre dans `fog.wgsl`, 32 segments + bruit par pixel ; champ « Rayons de lumière »)*
  - [x] *(suite P6.1)* Élagage par cascade des objets ordinaires. *(ADR-0040 ; `shadow_pass::Plan`, `Bounds::reaches` sur la sphère de chaque objet, `InstanceStats::shadow_objects`)* — **P6.1 terminée**
- [x] **P6.2** AO. DoD : SSAO/GTAO activable. *(ADR-0041 ; `AoParams` + `SetAo`, passe plein écran sur la profondeur `ao.rs` / `shaders/ao.wgsl` (estimateur Alchemy, rayon automatique qui suit le zoom, qualité 1–3), projet v18, section « Occlusion ambiante »)*
- [x] **P6.3** Bloom + TAA. DoD : pas de scintillement ; bloom réglable. *(ADR-0042 ; `PostParams` + `SetPost`, bloom `bloom.rs` / `shaders/bloom.wgsl` (chaîne de 6 niveaux, seuil / intensité / rayon), TAA `taa.rs` / `postfx.rs` / `shaders/taa.wgsl` (jitter Halton, reprojection par la profondeur, contrainte au voisinage, bruit AO / rayons animé), projet v19, section « Post-traitement »)*
- [x] **P6.4** Export haute résolution hors-écran (jusqu'à 8K, tuilé). DoD : PNG 8K sans crash mémoire. *(ADR-0043 ; `Window` + `full_ndc` (la tuile voit le frustum de l'image entière), marge, moyenne de 8 échantillons en lumière linéaire, `Export` piloté par pas (`begin_export` / `step_export`), bandes écrites en PNG en flux, Fichier → « Exporter l'image… » avec progression et annulation)*
- [x] **P6.5** Passes de rendu (beauty, depth, normal, emission, ID, AO). DoD : passes exportables. *(ADR-0044 ; `Pass` + `ExportOptions::pass`, pipelines `aov.rs` / `shaders/aov.wgsl`, profondeur PNG 16 bits logarithmique, ID sur 24 bits, un fichier par passe cochée dans « Exporter l'image… »)* — **Step 6 terminé**

## Step 7 — Path tracer (`step-7-pathtracer`)
- [x] **P7.1** Tracer progressif minimal (BVH, PBR). DoD : image de référence converge ; tuiles (pas de TDR). *(ADR-0045 ; `bvh.rs` (SAH à casiers, relatif à la caméra), `tracer.rs` (`PathTracer` / `Render`, un pas = un échantillon d'une tuile, GPU attendu à chaque pas), `shaders/pathtrace.wgsl` (GGX + Lambert, soleil / point / surface avec rayons d'ombre) ; pas encore d'interface : P7.7)*
  - [x] Compensation de diffusion multiple du lobe GGX (Kulla-Conty). *(ADR-0047 ; `multiscatter.rs` (table E(μ, rugosité) sur le CPU), `shaders/pathtrace_ms.wgsl`)*
  - [x] **P7.1c** Couches de matériau dans le traceur : vernis, coque procédurale, carte d'émission, damier. *(ADR-0049 ; `material.rs` (`PtMaterial` étendu, `PtHull`, `PtEmissionMap`), UV par triangle, `shaders/pathtrace_layers.wgsl` + `hull.wgsl` / `emission.wgsl` du viewport réutilisés tels quels)*
  - [x] **P7.1d** Planètes / étoiles / anneaux dans le traceur. *(ADR-0050 ; `bodies.rs` (`PtPlanet`, `PtStar`), `shaders/pathtrace_bodies.wgsl` (sphères et disques analytiques, anneau à opacité stochastique, étoiles échantillonnées en cône + MIS), surface du viewport partagée via `planet_surface.wgsl` / `ring_surface.wgsl`)*
  - [x] **P7.1e** Instances et BVH à deux niveaux pour les villes. *(ADR-0051 ; `instances.rs` (`Geometry` : un arbre par maillage partagé + arbre du haut sur les boîtes monde), `shaders/pathtrace_instances.wgsl` (rayon ramené dans l'espace de l'instance, `world_tri`), liste d'émissifs par (instance, triangle) avec aire monde)*
  - [x] *(suite P7.1d)* Atmosphère vue de l'espace (halo Rayleigh teinté + Mie) et translucidité de l'anneau côté ombre. *(ADR-0054 ; `shaders/pathtrace_atmo.wgsl` (diffusion simple marchée sur chaque segment, transmittance sur ce qui est derrière), anneau à deux faces dans `pathtrace.wgsl`)*
  - [x] *(suite P7.1d)* Planètes à échelle non uniforme (ellipsoïdes) : silhouette, surface, anneau elliptique, halo. *(ADR-0055 ; « espace unité » (`to_unit`, `surface_normal`) dans `pathtrace_bodies.wgsl` / `pathtrace_atmo.wgsl`, demi-axes dans `bodies.rs`)*
  - [x] *(suite P7.1d)* Étoiles dans le ciel vu par la caméra. *(ADR-0056 ; `star_layer` de `sky.wgsl` porté dans `pathtrace_env.wgsl`, taille en pixels tirée de la caméra, vues par les rayons primaires seulement)*
  - [x] *(suite P7.1d)* Ombre / éclipse d'un autre corps sur le halo, pénombre selon la taille de la lumière. *(ADR-0057 ; `shadow_casters` / `eclipse` dans `shaders/pathtrace_atmo.wgsl`)*
  - [x] *(suite P7.1d)* Lumière du halo pour le sol (ciel bleu, couchant) : extinction chromatique de l'air, soleil rougi, halo échantillonné explicitement (MIS contre les rebonds). *(ADR-0058 ; `air_transmit`, `direct_sky` dans `shaders/pathtrace_atmo.wgsl`, `tests/skylight.rs`)*
  - [x] *(suite P7.1d)* Ombre de l'anneau sur le halo de sa planète. *(ADR-0059 ; `ring_shadow` dans `shaders/pathtrace_atmo.wgsl`, `tests/ring_shadow.rs`)*
  - [x] *(suite P7.1d)* Impostor d'ellipsoïde dans le viewport. *(ADR-0060 ; « espace unité » (`to_unit`, `sphere_near`) dans `shaders/sphere.wgsl`, coque de `atmosphere.wgsl`, altitude de l'œil en espace unité dans `mesh.rs`, étoiles gardées rondes, `tests/ellipsoid.rs`)*
  - [x] *(suite P7.1d)* Ombre de l'anneau d'une autre planète sur un halo. *(ADR-0061 ; `eclipse` appelle `ring_shadow`, `shadow_casters` mesure l'anneau, `tests/ring_shadow.rs`)*
  - [x] *(suite P7.1d)* Ombre de l'anneau d'une planète sur son propre halo dans le viewport. *(ADR-0062 ; `ring_light` dans `shaders/atmosphere.wgsl`, `crates/space3d-render/tests/ring_halo.rs`)*
  - [x] *(suite P7.1d)* Éclipse par un autre corps et ombre de l'anneau d'une autre planète sur le halo du viewport. *(ADR-0063 ; bloc `casters` des globales + masque par planète (`casters.rs`), `eclipse` dans `shaders/atmosphere.wgsl`, `ring_density_at` dans `ring_surface.wgsl`, `crates/space3d-render/tests/eclipse_halo.rs`)*
  - [x] *(suite P7.1d)* Éclipse du viewport au-delà de 8 corps : on garde les 8 qui paraissent les plus gros de l'œil. *(ADR-0064 ; `Casters::new(objects, eye)` dans `casters.rs`, `tests/eclipse_halo.rs`)*
  - [x] *(suite P7.1d)* Pénombre de l'éclipse du viewport selon la taille de la première lumière de la scène (halo, anneau, nuit des villes). *(ADR-0065 ; `halo_light.rs`, `body_light()` dans `mesh_lit.wgsl`, `crates/space3d-render/tests/halo_light.rs`)*
  - [x] *(suite P7.1d)* Éclipse du viewport sur la surface des planètes et leurs anneaux (lune devant le soleil, anneau d'un voisin, planète sur un anneau). *(ADR-0066 ; `shaders/eclipse.wgsl` partagé, `planet.wgsl`, `ring.wgsl`, `Casters::mask` pour toute planète, `crates/space3d-render/tests/eclipse_surface.rs`)*
  - [x] *(suite P7.1c)* Normales lissées. *(ADR-0052 ; `normals.rs` (angle de pli `PtScene::smooth_angle`, normales octaédriques dans les mots libres du triangle), `smooth_normal` dans `pathtrace_instances.wgsl`, normale géométrique pour les rayons d'ombre)*
  - [x] *(suite P7.1c)* Adoucir le terminateur d'ombre des maillages grossiers lissés. *(ADR-0067 ; `shadow_lift` dans `shaders/pathtrace_instances.wgsl`, `cut_n` / `lift` dans `pathtrace_fog.wgsl`, `tests/smooth.rs`)*
  - [x] *(suite P7.1c → P7.5)* Coque : quelle normale exporter dans les passes ? Réponse : normale **lissée sans relief de coque**, comme le viewport. *(ADR-0068 ; `pathtrace_pass.wgsl`, `passes.rs`)*
- [x] **P7.2** Émissifs + éclairage environnement. DoD : nébuleuse éclaire la scène. *(ADR-0046 ; `env.rs` (table d'échantillonnage du ciel), `emitters.rs` (triangles émissifs tirés par puissance), `shaders/pathtrace_env.wgsl` (nébuleuse portée en WGSL, NEE + MIS), `pipeline.rs`)*
  - [x] *(suite P7.2)* Arbre de lumières pour les triangles émissifs (beaucoup de petites sources). *(ADR-0070 ; `lighttree/` (construction par casiers, double cône d'orientation), `node_importance` / `tree_pick` / `direct_emissive` dans `shaders/pathtrace_env.wgsl`, `tests/lighttree.rs`)*
  - [x] *(suite P7.2)* Lampes analytiques (point / surface) tirées par importance : un seul rayon d'ombre au-delà de 4 lampes. *(ADR-0071 ; `lamp` / `lamp_importance` / `direct` dans `shaders/pathtrace_lamps.wgsl`, `tests/lamps.rs`)*
  - [x] *(suite P7.2)* Descente dans les deux enfants (« tree splitting ») : **essayée, non retenue**, pas de gain à coût égal en rayons d'ombre. *(ADR-0072 ; `tests/lighttree.rs` : test de l'essaim)*
  - [x] *(suite P7.2)* Étoiles du ciel dans les reflets nets (miroir, vernis, rugosité ≲ 0,28). *(ADR-0073 ; `star_field` / `Bounce::sharp` / `mirror` dans `shaders/pathtrace_env.wgsl` / `pathtrace.wgsl`, `tests/stars.rs`)*
  - [x] *(suite P7.2)* Planètes émissives du `spacekit` (lumières de villes) comme sources : un point de la calotte visible tiré par aire, MIS contre les rebonds, ellipsoïdes exacts. *(ADR-0074 ; `shaders/pathtrace_glow.wgsl`, `city_glow` partagé avec `planet_layers`, `tests/glow.rs`)*
  - [x] *(suite P7.2)* Plus de 64 lampes : les lampes ponctuelles / surfaciques vont dans un arbre (même tampon que les émissifs), tiré par une coupe qui dépend du point : un rayon d'ombre. *(ADR-0075 ; `lamps.rs`, `lamp_tree` / `lamp_weight` dans `shaders/pathtrace_lamps.wgsl`, `tests/lamps.rs`)*
  - [x] *(suite P7.2)* Tirage de la calotte des planètes émissives qui évite le côté jour (intersection exacte avec la calotte de nuit) et suit la densité des villes (4 candidats, RIS). *(ADR-0076 ; `GlowCap` / `glow_cap` / `direct_glow` dans `shaders/pathtrace_glow.wgsl`, `main_light_ray`, `tests/glow_night.rs`)*
- [x] **P7.3** Volumétrie / atmosphère. DoD : haze/brouillard physiquement plausibles. *(ADR-0048 ; `FogParams` tracé comme milieu participatif : distance de diffusion par inversion analytique, phase de Henyey-Greenstein, éclairage direct (lampes, ciel, émissifs) partagé avec les surfaces + transmittance sur les rayons d'ombre ; `fog.rs`, `shaders/pathtrace_fog.wgsl`)*
  - [x] *(suite P7.3)* Brume hétérogène : bruit de densité (nuages, trouées), *delta tracking* sur les rayons de la caméra et *ratio tracking* sur les rayons d'ombre. *(ADR-0077 ; `FogNoise` / `PtScene::fog_noise` dans `fog.rs`, `fog_event` / `fog_transmittance` dans `shaders/pathtrace_fog.wgsl`, `tests/fog_noise.rs`)*
  - [x] *(suite P7.3)* Volumes locaux (sphères / ellipsoïdes / boîtes de brume homogène, albédo et phase propres, milieux concurrents de la brume). *(ADR-0078 ; `PtScene::volumes`, `volumes.rs`, `shaders/pathtrace_volumes.wgsl`, `tests/volumes.rs`)*
  - [x] *(suite P7.3)* Atmosphère planétaire vue **du sol** : la lumière qui atteint chaque point de diffusion traverse l'air (extinction chromatique + ombre de la planète). *(ADR-0079 ; `sun_reach` dans `shaders/pathtrace_atmo.wgsl`, `tests/skylight.rs`, `tests/common/air.rs`)*
  - [x] *(suite P7.3)* Réglage du **bruit** de la brume dans le projet et l'interface : `FogNoise` devient le champ `noise` de `FogParams` (une étape d'annulation, projet v16 sans montée de version, section « Brouillard » : profondeur, taille, détail, graine). *(ADR-0080 ; `spacekit/src/fog_noise.rs`, `core/project/fog_doc.rs`, `ui/properties/fog.rs` ; `PtScene::fog_noise` supprimé)*
  - [x] *(suite P7.3)* **Volumes** locaux dans le modèle et le projet : propriété de nœud groupe (forme, densité, couleur, lueur), commande `SetVolume`, projet v20. *(ADR-0081 ; `spacekit/src/volume.rs`, `core/src/volume_command.rs`, `core/src/project/volume_doc.rs`, `core/tests/volume.rs`)*
  - [x] *(suite P7.3)* **Volumes** dans l'interface : panneau « Volume », entrée de création (menu Ajouter → Volumes), contour cliquable dans le viewport. *(ADR-0082 ; `ui/properties/volume.rs`, `ui/viewport/volume_outlines.rs`, `EditRequest::AddVolume` / `SetVolume`)*
  - [x] *(suite P7.3)* Bruit de densité et dégradé de bord dans les **volumes** : modèle, traceur (*delta* / *ratio tracking*) et projet (champs optionnels, v20 inchangé). *(ADR-0083 ; `spacekit/src/volume.rs`, `pathtracer/src/volumes.rs`, `shaders/pathtrace_volumes.wgsl`, `tests/volumes_noise.rs`, `core/src/project/volume_doc.rs`)*
  - [x] *(suite P7.3)* Réglages « Bord adouci » et « Bruit » (profondeur, taille, détail, graine) dans le panneau Volume : une étape d'annulation par modification. *(`ui/properties/volume.rs`, `strings/volume.rs`, `properties/tests/volume.rs`)*
  - [x] *(suite P7.3)* Bruit de la brume dans le **viewport** : marche de rayon dans `fog.wgsl` (20 segments, profondeur analytique × facteur de bruit, grain par pixel). *(ADR-0084 ; `FogUniform` + `fog3` dans les globales, `render/tests/fog_noise.rs`)*
  - [x] *(suite P7.3)* Aperçu en direct des volumes dans le **viewport** : une passe plein écran par volume après la brume (forme fermée, ou 32 pas avec bord adouci / bruit), aperçu pendant l'édition du panneau. *(ADR-0085 ; `render/src/volumes.rs`, `shaders/volumes.wgsl`, `render/tests/volumes.rs`, `EditRequest::PreviewVolume`, `Shell::scene_volumes`)*
  - [x] *(suite P7.3)* Ombres dans l'aperçu des volumes : la lumière clé est coupée par les cartes d'ombre (ombre des objets) et par le volume lui-même (ombre propre), marche éclairée pas à pas. *(ADR-0086 ; `shaders/volumes.wgsl` `vl_shaded` / `vl_self_shadow` / `vl_key_lit`, `render/tests/volumes_shadows.rs`)*
  - [x] *(suite P7.3)* Lampes de la scène dans l'aperçu des volumes (soleil / ponctuelle / surfacique ; lumière clé coupée = les lampes seules éclairent) ; ombre propre du volume sur les deux premières. *(ADR-0087 ; `shaders/volumes.wgsl` `vl_lamp` / `vl_lamp_dir`, `render/tests/volumes_lamps.rs`)*
  - [x] *(suite P7.3)* Rectangle englobant dans l'aperçu des volumes : *scissor* sur l'enveloppe écran des 8 coins (marge 2 px), volume hors champ non dessiné. *(ADR-0088 ; `DrawVolume::screen_rect` / `prepare` dans `render/src/volumes.rs`, `flare.rs`, `render/tests/volumes_rect.rs`)*
  - [x] *(suite P7.3)* Ombre des objets sur les lampes dans l'aperçu des volumes : ombre en espace écran (8 points vers la lampe contre la profondeur de la scène, 2 premières lampes, ombres actives). *(ADR-0089 ; `vl_object_shadow` dans `shaders/volumes.wgsl`, `render/tests/volumes_lamp_objects.rs`)*
  - [x] *(suite P7.3)* Aperçu des volumes : ombre de lampe fidèle — cube de six cartes de profondeur pour les 2 premières lampes ponctuelles / surfaciques, occulteurs hors champ compris. *(ADR-0090 ; `render/src/lamp_shadow.rs`, `vl_lamp_map` dans `shaders/volumes.wgsl`, `render/tests/volumes_lamp_maps.rs`)*
  - [x] *(suite P7.3)* Ombre des lampes : carte du soleil pour l'aperçu des volumes — cascades orthographiques par soleil (2 premières lampes), comme celles de la lumière clé. *(ADR-0091 ; `render/src/sun_shadow.rs`, `vl_sun_map` dans `shaders/volumes.wgsl`, `render/tests/volumes_lamp_maps.rs`)*
  - [x] *(suite P7.3)* Ombre des lampes sur les **surfaces** du viewport : `lamp_surface_lit` dans `shade_lights` (2 premières lampes, biais de normale / pente, filtre 3 × 3), cartes dessinées dès qu'une lampe existe. *(ADR-0092 ; `shaders/lamp_surface.wgsl`, `render/tests/lamp_surface_shadows.rs`)*
- [x] **P7.4** Débruitage (OIDN + filtre à-trous de secours). DoD : bruit réduit, albedo/normal utilisés. *(ADR-0053 ; guides albedo / normale accumulés par le tracé (`readback.rs`, `Render::read_features`), `denoise/` : à-trous guidé démodulé par l'albedo (`atrous.rs`) + OIDN chargé à l'exécution via `libloading` (`oidn.rs`), repli automatique ; **le chemin OIDN n'a pas pu être exécuté ici**)*
  - [x] *(suite P7.4)* Dispositif GPU d'OIDN : tampons OIDN, énumération, politique `Auto` / `Cpu` / `Gpu` avec relais vers le CPU puis l'à-trous. *(ADR-0093 ; chemin CPU d'OIDN enfin exécuté ; **aucun GPU éprouvé ici**)*
  - [x] *(suite P7.4)* Guides préfiltrés (`cleanAux`) pour OIDN. *(ADR-0094)*
  - [x] *(suite P7.4)* Reflets suivis pour les miroirs : les guides albedo / normale suivent les rebonds nets jusqu'à la première surface non spéculaire (teinte du miroir). *(ADR-0095 ; `is_mirror` / `feat_open` / `feat_tint` dans `shaders/pathtrace.wgsl`, `tests/denoise_mirror.rs`)*
  - [x] *(suite P7.4)* Variance par échantillon : le tracé enregistre la variance de la moyenne de chaque pixel, l'à-trous s'en sert au lieu de l'estimation 3 × 3. *(ADR-0096 ; la variance « temporelle » est sans objet pour une image fixe)*
  - [x] *(suite P7.4)* Préfiltre des guides pour l'à-trous : bilatéral conjoint 5 × 5 en 2 passes, l'albedo nettoyé sert aussi à la démodulation. *(ADR-0097 ; `denoise/guides.rs`, `tests/denoise_guides.rs`)*
  - [x] *(suite P7.4)* Débruitage progressif : `Render::snapshot`, `ProgressiveDenoiser` (thread de travail, dernier instantané gagnant, annulation, cadence 2 / 4 / 8 / 16…). *(ADR-0098 ; `denoise/progressive.rs`, `tests/denoise_progressive.rs`)*
  - [x] *(suite P7.4)* Bascule et réglages du débruitage dans l'interface : poste Rendu (taille, échantillons, Désactivé / Auto / OIDN / à-trous), **à-trous limité aux premiers échantillons** (réglable), appliqués en direct. *(ADR-0099 ; `path_scene.rs`, `path_render.rs`, `ui/render_panel.rs` ; premier branchement du traceur dans l'appli : villes / champs d'astéroïdes absents)*
  - [x] *(P7.7)* Tracé sur un thread dédié. *(ADR-0104 ; `background.rs`, `path_render.rs`)*
  - [x] *(P7.8)* Villes et champs d'astéroïdes dans le rendu, enregistrer l'image rendue (PNG), choix du dispositif OIDN. *(ADR-0105 ; `path_layers.rs`, `path_build.rs`, `path_save.rs`)*
- [x] **P7.5** Passes (depth/normal/ID/emission). DoD : cohérentes avec le temps réel. *(bibliothèque + aperçu dans l'appli ; export en fichiers : P8.8)*
  - [x] Profondeur, normale, émission. *(ADR-0068 ; `PathTracer::passes` → `Passes`, `shaders/pathtrace_pass.wgsl`, `tests/passes.rs`)*
  - [x] Passe d'ID (identifiant par triangle de l'instance du monde, par instance et par corps). *(ADR-0069 ; `PtObject::id` / `PtPlanet::id` / `PtStar::id`, `Passes::id`, tampon `tri_ids` (liaison 11), lumières passées en uniforme, `tests/ids.rs`)*
  - [x] AO du traceur : rayons à direction pondérée par le cosinus, rayon de scène, intensité, fond blanc, moyennée. *(ADR-0100 ; `ao.rs` (`AoOptions`, `PathTracer::ambient_occlusion`), `shaders/pathtrace_ao.wgsl`, `tests/ao.rs`)*
  - [x] Comparaison viewport / traceur : mêmes scène et caméra, ID / profondeur / normale / émission / AO comparés pixel à pixel. *(ADR-0101 ; `tests/viewport_match.rs`, dev-dépendance `space3d-render` ; **écart connu** : le viewport ombre les maillages à facettes, le traceur lisse à 30° comme l'image)*
  - [x] Branchement dans l'application : sélecteur Image / Profondeur / Normale / Émission / ID (nœud + 1) / Occlusion dans l'aperçu du poste Rendu, passes calculées à la demande sur un thread à partir de la scène et de la caméra du rendu. *(ADR-0102 ; `app/path_passes.rs`, `RenderView` dans `ui/render_panel.rs`)*
  - [ ] *(à placer en P8.8)* Export des passes du traceur en fichiers (EXR / PNG) et dans le compositeur.
- [x] **P7.6** Repli CPU (rayon) / GPU faible. DoD : image CPU ≈ image GPU (test de cohérence). *(ADR-0103 ; `cpu/` (`CpuRender`, `cpu_limits`), seuil des tampons de stockage de `supports_gpu_path_tracing` corrigé (8) ; `tests/cpu.rs` ; **branchement dans l'appli : P7.7**)*
  - [x] *(P7.7)* Choisir GPU / CPU (Auto / Carte graphique / Processeur) selon `supports_gpu_path_tracing`, afficher `cpu_limits` à l'utilisateur. *(ADR-0104)*
  - [ ] *(suite P7.6, si besoin)* Planètes / étoiles / brume / nébuleuse / vernis et coque dans le traceur CPU ; échantillonnage explicite des émissifs et du ciel.
- [x] **P7.7** Rendu en arrière-plan, annulation, progression. DoD : UI jamais gelée. *(ADR-0104 ; `BackgroundRender` (thread dédié : préparation de la scène, pas, lectures), progression fine, annulation, choix GPU / CPU + avertissement ; le reste → P7.8)*
- [x] **P7.8** Fin du Step 7 : villes / champs d'astéroïdes dans le rendu, enregistrer l'image (PNG), dispositif OIDN, scène convertie hors du thread de l'interface. DoD : une ville et un champ se rendent comme dans le viewport. *(ADR-0105)* — **Step 7 terminé**

## Step 8 — Compositeur (`step-8-compositor`)
- [x] **P8.1** Moteur de graphe de compositing + aperçu live. DoD : graphe sérialisable, évaluation GPU. *(ADR-0106 ; `compositor/` (`Graph`, `NodeKind` : image / exposition / saturation / mélange / sortie, `Compositor`), `shaders/composite.wgsl`, panneaux « Graphe de nœuds » + « Aperçu du compositing » ; **éditeur de graphe à canvas et graphe dans le projet : P8.1b**)*
  - [x] **P8.1b** Éditeur de graphe à canvas (ajouter / relier / supprimer des nœuds à la souris). *(ADR-0107 ; `composite_canvas.rs`, panneau « Graphe de nœuds » sous l'aperçu)*
  - [x] **P8.1c** Graphe enregistré dans le projet (version de projet 21) ; annuler / rétablir les modifications du graphe. *(ADR-0108 ; `SetCompositing`, `Scene::compositing`)*
  - [x] **P8.1d** Évaluation hors du thread de l'interface. *(ADR-0109 ; `app/composite/worker.rs`, le plus récent gagne, note « Évaluation… »)*
  - [x] **P8.1e** Passes du traceur (profondeur, normale, émission, ID, occlusion) comme sources du graphe. *(ADR-0110 ; nœud « Source » à liste, passes flottantes linéaires calculées à la demande ; rendu GPU seulement)*
- [x] **P8.2** Glare/bloom/streaks directionnels. DoD : traînées orange type Berkey. *(ADR-0111 ; nœud « Lueur » : halo + 1 à 4 traînées teintées, `shaders/glare.wgsl`, `space3d-compositor/src/run/glare.rs`)*
- [x] **P8.3** Colorimétrie (courbes, split-toning). DoD : éditeur de courbes. *(ADR-0112 ; nœuds « Courbes » (RVB + R, V, B, éditeur dans le nœud) et « Split-toning », `shaders/grade.wgsl`, `space3d-compositor/src/{curve.rs,run/grade.rs}`, `composite_canvas/curves.rs`)*
  - [ ] **P8.3b** LUT 3D (fichiers `.cube`) : nœud « LUT » avec intensité. *(à part : lecteur de fichier + texture 3D)*
- [ ] **P8.4** DOF, brouillard de profondeur, vignette, aberration chromatique, grain, sharpen. DoD : nœuds testés vs images de référence.
  - [x] **P8.4** *(partie objectif / pellicule)* Vignette, aberration chromatique, grain, netteté. *(ADR-0113 ; `shaders/lens.wgsl`, `space3d-compositor/src/run/lens.rs`, `composite_canvas/lens.rs` ; tests contre des valeurs calculées sur le processeur)*
  - [ ] **P8.4b** DOF et brouillard de profondeur (lisent la passe de profondeur en 2ᵉ entrée du nœud).
- [ ] **P8.5** Masques depuis passes ID + modes de fusion + dégradés. DoD : masque par objet.
- [ ] **P8.6** Filtre picturalisant (stylize). DoD : rendu « peinture ».
- [ ] **P8.7** Looks presets (Retro Berkey, Cinematic hard-surface, Sunset megacity). DoD : applicables en un clic.
- [ ] **P8.8** Export EXR 16/32 + PNG/JPEG. DoD : EXR relu sans perte ; 8K.

## Step 9 — Polish UX (`step-9-ux`) *(phases ajoutées)*
- [ ] **P9.1** Mode Easy (scène réussie en ≤ 3 clics) + mode Avancé.
- [ ] **P9.2** Templates et bibliothèque à vignettes.
- [ ] **P9.3** Onboarding, infobulles.
- [ ] **P9.4** Raccourcis clavier configurables + palette de commandes.
- [ ] **P9.5** Passe de performance (profilage, LOD, mémoire).
- [ ] **P9.6** Bases d'accessibilité (contraste, taille de police, AccessKit).
- [ ] *(extra, issu de P2.3)* Modélisation : multi-sélection de faces et sélection d'arêtes/sommets (mode Région/Individuel et bevel d'arêtes choisies dans l'UI), bevel à plusieurs segments / profil arrondi, bevel sur sommets de bord et de valence > 3, transformation d'une *sélection* de faces/arêtes/sommets avec le gizmo (une seule face est faite en P2.3b), valeurs des opérateurs modifiables au glisser avec aperçu, raccourcis clavier des opérateurs.
- [ ] *(extra, issu de P2.4)* Modificateurs : aperçu en direct pendant le glissement d'un paramètre, « Appliquer » (cuire la pile dans le maillage de base), réseau radial / avec rotation et copies fusionnées, miroir autour d'un autre objet ou d'un centre, découpe (clip) du miroir, symétrie appliquée aussi à la modélisation (éditer une face = éditer son reflet), glisser-déposer pour réordonner.
- [ ] *(extra, issu de P2.5)* Booléens : exécution hors du thread UI avec progression et annulation (fournies par `manifold-rust`), booléen non destructif (modificateur référençant un autre objet), option « garder le second objet », plusieurs outils à la fois, aperçu avant d'appliquer, fusion optimale des faces coplanaires et suppression des sommets alignés, messages d'erreur traduits.
- [ ] *(extra, issu de P2.6)* Échanges : normales / UV / matériaux et textures à l'import-export glTF (avec P2.7), export de la sélection seulement, instances glTF conservées à l'import, caméras / lumières / animations, échelle et axes réglables, import `.mtl`, formats `.stl` / `.ply` / `.fbx`, import hors du thread UI avec progression et annulation, cadrer la caméra sur l'objet importé, sélecteur de fichiers natif, réparation des maillages non manifold importés, messages d'erreur traduits.
- [ ] *(extra, demandé après P2.6)* Sélecteurs de fichiers natifs (Ouvrir, Enregistrer sous, Importer, Exporter) avec filtres par type : crate `rfd` 0.18 (MIT, portail `xdg-desktop-portal` sous Linux, sans GTK3/LGPL), exécution hors du thread UI, dialogue à champ de chemin conservé en repli et pour les tests. ADR à écrire (complète l'ADR-0007).
- [ ] *(extra, issu de P4.7)* Kit spatial : **stations spatiales** et **débris** (liste du kit de `MASTER_PROMPT.md` non couverte au Step 4), générateurs seedés dans `space3d-gen` / `space3d-spacekit`, menu Ajouter / Générateurs, FR/EN, tests de déterminisme.
- [ ] *(extra, issu de P1.6)* Panneau Journal : afficher en direct la fin du fichier de log (aujourd'hui il indique seulement son emplacement) ; langues supplémentaires au-delà de FR/EN ; sélecteur de langue au premier lancement si besoin.

## Step 10 — Packaging & release (`step-10-release`) *(phases ajoutées)*
- [ ] **P10.1** Installeur Windows 11.
- [ ] **P10.2** Linux : Flatpak/AppImage et/ou RPM Fedora.
- [ ] **P10.3** CI de release (artefacts).
- [ ] **P10.4** Documentation utilisateur.

## Scènes d'acceptation (reproductibles à la fin)
- [ ] (1) Méga-vaisseau sur désert avec deux lunes. · [ ] (2) Vaisseau rétro pictural avec traînées orange. · [ ] (3) Mégapole au coucher du soleil avec vaisseau en vol stationnaire.

## Questions ouvertes
- Titulaire du copyright dans `NOTICE` et statut des images produites (voir ADR-0002).
- `ray_query` wgpu comme accélération optionnelle (Step 7, ADR si retenu).
