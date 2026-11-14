# Architecture (vue brève)

État : **squelette** (P0.3). Les crates existent mais sont vides ; ce document sera mis à jour à chaque phase qui change une frontière.

## Principe
Workspace Cargo de crates découplées. Le **cœur** (mesh, gen, spacekit, core, io, compositor) ne dépend ni d'egui ni de winit : il est testable en ligne de commande, de façon déterministe. Seuls `space3d-ui` et `space3d-app` connaissent egui/winit. Tout code spécifique à l'OS vit dans `space3d-platform`.

## Modules (une ligne chacun)
| Crate | Rôle |
|---|---|
| `space3d-app` | Binaire `space3d` : fenêtre, boucle principale, câblage. |
| `space3d-ui` | Thème egui, docking, workspaces, panneaux, palette de commandes. |
| `space3d-core` | Scene graph (nœuds de maillage + `SharedMesh` édité), commandes + undo/redo, opérateurs appliqués à une face, booléen entre deux nœuds (`BooleanNodes`, ADR-0013), modèle de projet versionné (v5), bibliothèque de matériaux PBR et commandes d'assignation (ADR-0015, ADR-0032), préréglages de matériaux (`material_presets`, ADR-0032), bloc `Hull` de coque procédurale du matériau (`hull.rs`, ADR-0033), bloc `EmissionMap` (fenêtres / bandes lumineuses, `emission_map.rs`, ADR-0034), recette de générateur portée par le nœud (`Node::generator`, `AddNode::with_generated`, `SetGenerated`, ADR-0016), `scatter_greebles` (semis de pièces sur une face / un objet, installé par `SetMesh`, ADR-0017), `GeneratedMesh` : les étiquettes `Surface` d'un générateur deviennent des matériaux créés/réutilisés par nom à l'ajout et à la régénération (ADR-0019). |
| `space3d-mesh` | Maillage half-edge, primitives, opérateurs (extrude, inset, bevel, booléens via `manifold-rust`, ADR-0013), UV triplanaires (`triplanar_uv`) et modificateurs non destructifs (mirror, array ; pile portée par le nœud de `space3d-core`, ADR-0012). |
| `space3d-gen` | Générateurs seedés : framework (`Generator`, schéma `ParamDef`, `Params`, `Recipe` avec re-roll et verrous, `GenRng` PCG à sous-flux nommés, ADR-0016) + générateur d'essai « pylône » ; greebles : `scatter` + bibliothèque de pièces / styles (ADR-0017) ; vaisseau v1/v2 (coque loftée, ailes, moteurs, détails, ADR-0018/0019) avec étiquettes de face `Surface` ; presets de style (`Preset`, `Recipe::with_preset`, ADR-0020) ; bâtiments / mégastructures (`building` : tour, arche, pont, blocs ; ADR-0021) ; villes (`city_layout`, ADR-0022 ; générateur `city` + `city_model`, ADR-0023) ; robots (`robot` : humanoïde, mécha, drone depuis une bibliothèque de pièces, ADR-0024) ; champs d'astéroïdes (`asteroids` + `asteroid_model`, ADR-0029). Dépend de `space3d-mesh` et `space3d-spacekit`. |
| `space3d-spacekit` | Planètes, anneaux, nébuleuses, astéroïdes, étoiles. Aujourd'hui : le **monde** (`WorldParams`, nébuleuse de référence CPU, `lighting`, ADR-0025) et les **planètes** (`PlanetParams`, `planet_surface`, nuages `cloud_density`, coquille `atmosphere_shell`, ADR-0026 / 0027), les **anneaux** (`ring_density` + ombres) et la **lune** à cratères (ADR-0028), les **champs d'astéroïdes** (`FieldParams`, `asteroid_layout`, `rock_geometry`, ADR-0029), les **étoiles** (`StarParams`, `star_color`, `flare_ghosts`, ADR-0030), les **lumières** (`LightParams`) et l'**objectif** (`LensParams`, cercle de confusion de référence, ADR-0035). |
| `space3d-render` | Rendu temps réel wgpu, passes, export hors-écran ; palette de matériaux + table d'indices par face en tampons *storage* (ADR-0015) ; instanciation GPU + LOD + culling CPU (`InstanceBatch`, ADR-0022) ; étoiles : corps émissif + 2ᵉ passe de lueurs qui lit la profondeur (`flare.rs`, ADR-0030) ; **grandes échelles** (ADR-0031) : planètes / étoiles / atmosphères = impostors sphériques analytiques (`shaders/sphere.wgsl`, altitude de l'œil en `f64`), atmosphère dans la 2ᵉ passe ; PBR (ADR-0032) et **coques procédurales** au pixel (`shaders/hull.wgsl`, ADR-0033), **cartes d'émission** et écrêtage doux des émissifs (`shaders/emission.wgsl`, ADR-0034), **lumières** de scène (`shade_lights`, ≤ 8, `lights.rs`) et **profondeur de champ** en post-traitement (`dof.rs`, `shaders/dof.wgsl`, ADR-0035) et **brouillard de hauteur** (`fog.rs`, `shaders/fog.wgsl`, 2ᵉ passe, ADR-0036) et **ombres en cascade** de la lumière principale (`shadow.rs` : ajustement des cartes en `f64`, `shadow_pass.rs` + `shaders/shadow.wgsl` : passes de profondeur, `key_shadow` dans `mesh_lit.wgsl`, ADR-0037 ; instances triées par cascade dans `instance_shadow.rs`, ADR-0038) et **occlusion ambiante** en espace écran (`ao.rs`, `shaders/ao.wgsl`, 1ʳᵉ de la 2ᵉ passe, ADR-0041) ; **bloom** (`bloom.rs`, `shaders/bloom.wgsl`) et **TAA** (`taa.rs`, `shaders/taa.wgsl` ; état dans `postfx.rs`, fin d'image `PostFx::finish`, ADR-0042) ; **export haute résolution tuilé** (`viewport/export.rs` : tâche `Export` pilotée par pas ; `window.rs` : fenêtre d'une tuile dans le frustum de l'image entière, `full_ndc` dans les shaders ; la sortie est un `io::Write`, le PNG est écrit par l'application, `space3d-app::image_export`, ADR-0043) ; `viewport.rs` = orchestration d'une image (réglages de scène dans `viewport/settings.rs`), passe principale dans `scene_pass.rs`, blocs d'objets dans `slots.rs`. |
| `space3d-pathtracer` | BVH, path tracer GPU (WGSL) + repli CPU, débruitage. |
| `space3d-compositor` | Graphe de nœuds de compositing, effets, looks. |
| `space3d-io` | Import/export glTF 2.0 (`gltf` en lecture, écriture maison) et OBJ (ADR-0014), PNG/JPEG/EXR, fichiers projet. Rend des `ImportedNode` de `space3d-core`, que la commande `ImportNodes` pose dans la scène. |
| `space3d-i18n` | Localisation Fluent FR/EN (`assets/i18n/*.ftl`), langue de l'OS, bascule à chaud (ADR-0008). |
| `space3d-platform` | Détection des capacités GPU, chemins, code OS. |

## Flux de données (cible)
```
Générateurs (seed+params) ─► Mesh ─► Scene (core, undo/redo) ─► Render (temps réel)
                                          │                         │
                                          └──► PathTracer ──► passes (beauty/depth/normal/emission/ID/AO)
                                                                    │
                                                          Compositor ─► Export (io)
```
`space3d-ui` pilote la scène uniquement par **commandes** (undo/redo partout). Les tâches longues (génération, path tracing, export) tournent hors du thread UI avec progression + annulation.

## Dépendances autorisées (sens unique)
`app → ui → {core, render, pathtracer, compositor, gen, spacekit, io, i18n, platform}` ; `core → mesh, gen, spacekit` (nœuds de maillage, picking, recette des objets générés, monde de la scène) ; `gen → mesh, spacekit` ; `spacekit → (rien pour l'instant)` ; `render → mesh, spacekit, platform` ; `pathtracer → core, mesh, platform` ; `compositor → render (passes)` ; aucune crate du cœur ne dépend de `ui` ni de `app`.

**Scène 3D et édition (ADR-0010)** : l'app construit la liste d'objets (`SceneObject` fournie par le shell) puis la donne au renderer (`DrawObject`) ; l'UI reçoit la caméra (`ViewportView`) pour le picking (`space3d_core::pick`) et dessiner les gizmos. Un glisser n'est qu'un aperçu : une seule commande est enregistrée au relâchement.

**Villes (ADR-0023)** : le nœud « Ville » est un nœud maillage (le sol) dont la recette est `city` ; `space3d-ui` expose `SceneCity` (recette + matrice + matériaux), `space3d-app::city::CityLayer` construit `city_model` hors du fil d'interface et le donne à `render_instanced`. `space3d-app` dépend donc aussi de `space3d-gen`.

**Champs d'astéroïdes (ADR-0029)** : même schéma que la ville — nœud maillage (un rocher-repère) dont la recette est `asteroids` ; `space3d-ui` expose `SceneField`, `space3d-app::asteroids::FieldLayer` construit `asteroid_model` hors du fil d'interface et ajoute ses lots à ceux de la ville pour `render_instanced`.

**Viewport 3D (ADR-0005)** : `space3d-ui` ne dépend pas de `space3d-render`. L'UI renvoie des gestes (`ViewportFrame`) ; `space3d-app` les applique à la caméra de `space3d-render`, rend dans une texture hors-écran et la donne à egui. `space3d-render` et `space3d-platform` dépendent de `wgpu` (pas d'egui).

## Shaders
`shaders/` : WGSL partagés entre rendu, path tracer et compositeur.

**Réglages, logs, autosave (ADR-0008)** : `space3d-ui` définit `Settings` (JSON versionné) et les fenêtres Réglages / récupération, mais ne touche pas au disque ; `space3d-app` lit/écrit `settings.json`, le journal (`logging.rs`) et le fichier de récupération (`autosave.rs`), tous dans les dossiers de `space3d-platform` (`config_dir`, `log_dir`).

**Monde (ADR-0025)** : `Scene::world()` (`WorldParams` de `space3d-spacekit`) est édité par `SetWorld` ; `space3d-ui` l'expose via `Shell::world()` (avec l'aperçu en direct) et `space3d-app` le passe à `ViewportRenderer::set_world`. Le renderer dessine `shaders/sky.wgsl` avant tout et règle l'ambiance et la lumière principale des maillages avec `space3d_spacekit::lighting` (les shaders de maillage n'ont plus de constantes de lumière).

**Planètes (ADR-0026)** : un nœud sphère porte `Node::planet` (`PlanetParams`, édité par `SetPlanet`, ajouté par `AddNode::with_planet`, format projet v8). Le rayon est l'échelle du nœud ; le maillage reste la sphère de sélection / gizmo. `space3d-ui` donne `SceneObject::planet` (avec l'aperçu en direct) et `space3d-app` le copie dans `DrawObject::planet` : le renderer dessine alors sa propre sphère lisse (`PLANET_MESH`) avec le pipeline `planet` (`shaders/planet.wgsl`, bruit partagé dans `shaders/noise.wgsl`). **Atmosphère, nuages, villes (ADR-0027)** : nuages et lumières de ville sont dans `planet.wgsl` ; le halo est un second dessin par planète (pipeline `atmosphere`, `shaders/atmosphere.wgsl`) sur une sphère agrandie, en alpha prémultiplié après les objets opaques. Projet v9. **Anneaux et lunes (ADR-0028)** : les anneaux sont des champs de `PlanetParams` dessinés par le pipeline `ring` (`shaders/ring.wgsl`, quad généré sans tampon, avant les halos) ; la planète et l'anneau s'ombrent mutuellement par calcul analytique ; une lune est un `PlanetKind::Moon` (cratères sur grille 3D). Projet v10.

**Grandes échelles (ADR-0031)** : caméra, scène et fichier projet en `f64` ; seul du relatif à la caméra part au GPU (`object_bytes`), reversed-Z à plan lointain infini. Planètes, étoiles et atmosphères ne passent plus par un maillage : un triangle plein écran lance un rayon par pixel contre la sphère exacte et écrit la profondeur (`vs_sphere`, `sphere_pixel`), avec l'altitude de l'œil calculée en `f64` (`obj.params.w`). Le maillage de sphère ne sert plus qu'à la sélection (contour).
