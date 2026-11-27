# Décisions d'architecture (ADR)

Format : contexte, options, décision, conséquences. Toute décision majeure ultérieure ajoute un nouvel ADR.

---

## ADR-0001 — Stack technologique principale

- **Date** : 2026-11-08
- **Statut** : Accepté (choix de l'utilisateur, conforme à la recommandation)

### Contexte
Application de bureau (Windows 11 + Fedora KDE, Wayland/X11) de création d'images de science-fiction : modélisation procédurale, scène, rendu temps réel, path tracer GPU avec débruitage, compositing. GPU inconnus (NVIDIA/AMD/Intel). Développement en petites phases par un agent IA. Détails : `TECH_PROPOSAL.md`.

### Options étudiées
A. Rust + wgpu + egui (35/45) · A2. Rust + wgpu + Slint (30) · B. C++ + Qt 6 (34) · C. C++ + Dear ImGui + Vulkan (33) · D. Tauri/Electron + Three.js WebGPU (31) · E. Python + PySide6 (29) · F. Godot 4.7 hôte (35).

### Décision
**Rust + wgpu + egui (egui-wgpu, egui_dock) + winit.**

Rendu : **path tracer primaire = compute shaders WGSL sur wgpu avec BVH maison** ; **repli = même algorithme sur CPU (Rust + rayon)** ; débruitage Intel OIDN (readback CPU) avec filtre à-trous de secours. Le RT matériel (`ray_query`) reste une optimisation future, derrière un feature flag.

### Conséquences
- Un seul langage et un seul outil de build (`cargo`) ; workspace de crates découplées (voir `TECH_PROPOSAL.md` §6).
- Le code UI est isolé dans `space3d-ui` : le cœur (maillage, générateurs, rendu, compositeur) reste indépendant du toolkit, ce qui permet de changer d'UI si le résultat esthétique est insuffisant.
- P1.2 sert de jalon de validation visuelle de l'UI (thème, polices, icônes, docking).
- Versions d'egui/wgpu/egui_dock à figer et à vérifier ensemble en P1.1 (rupture d'API fréquente) ; `Cargo.lock` commité, `cargo deny` pour les licences.
- Widgets spécifiques (éditeur de nœuds, courbes) à écrire dans les Steps concernés.
- Build Windows à valider via CI (non vérifiable depuis la machine de dev Fedora).
- Questions ouvertes reportées : bibliothèque de booléens (ADR dédié avant P2.5), maturité de `ray_query` (Step 7).

---

## ADR-0002 — Licence du projet

- **Date** : 2026-11-08
- **Statut** : Accepté (choix de l'utilisateur, conforme à la recommandation)

### Contexte
L'utilisateur veut un projet « open source non commercial ». Au sens strict, ces deux notions s'excluent : la définition OSI interdit toute restriction d'usage commercial. Il faut donc choisir entre une vraie licence open source (usage commercial permis) et une licence *source-available* qui interdit l'usage commercial.

### Options
1. **PolyForm Noncommercial 1.0.0** — code public, usage commercial interdit ; non reconnue OSI.
2. GPL-3.0-or-later — open source, copyleft fort ; usage commercial permis.
3. AGPL-3.0-or-later — idem, étendu aux services en ligne.
4. MIT OR Apache-2.0 — permissif ; aucun frein à l'usage commercial.

### Décision
**PolyForm Noncommercial 1.0.0** (identifiant SPDX `PolyForm-Noncommercial-1.0.0`). Texte officiel dans `LICENSE`, mention obligatoire `Required Notice:` dans `NOTICE`, champ `license` du workspace Cargo.

### Conséquences
- Le dépôt ne doit pas être présenté comme « open source » au sens OSI ; on dit « code source public, usage non commercial ».
- Compatible avec nos dépendances (MIT/Apache/BSD/MPL, OIDN Apache-2.0) : elles gardent leur propre licence, mentionnées dans les notices tierces au packaging (Step 10).
- Les contributions externes seront acceptées sous la même licence (à formaliser si le dépôt devient public).
- `NOTICE` utilise « Space3D contributors » par défaut ; à remplacer par le nom du titulaire du copyright.
- **Point à trancher plus tard** : statut des *images produites* avec l'application. La licence encadre l'usage du logiciel ; si tu veux autoriser explicitement l'usage commercial des images générées, il faudra l'écrire dans une note dédiée (ADR futur).

---

## ADR-0003 — Versions gelées de wgpu / egui / egui_dock / winit

- **Date** : 2026-11-08
- **Statut** : Accepté (décision technique, P1.1)

### Contexte
`TECH_PROPOSAL` visait egui 0.37, mais `egui_dock` 0.21.1 (dernière version, indispensable au docking de P1.2) dépend de `egui ^0.36`. Deux versions d'egui dans le même binaire sont impossibles (types incompatibles).

### Décision
Geler, avec versions exactes (`=`) dans `[workspace.dependencies]` : **egui / egui-wgpu / egui-winit 0.36.0**, **egui_dock 0.21.1**, **wgpu 30.0.1** (imposé par egui-wgpu 0.36), **winit 0.30.13** (imposé par egui-winit 0.36). Toutes MIT ou Apache-2.0.
On n'utilise pas `eframe` : fenêtre winit + `egui_wgpu::winit::Painter` gérés par `space3d-app`, pour garder la main sur le device wgpu partagé avec le viewport 3D et le path tracer.

### Conséquences
- Montée vers egui 0.37+ : seulement quand `egui_dock` la suit ; à re-tester ensemble (fenêtre + docking) dans une phase dédiée.
- winit 0.31 (beta) ignoré tant que egui-winit ne le supporte pas.
- Surcharges de développement : `SPACE3D_ADAPTER=<sous-chaîne du nom>` (ex. `llvmpipe`), `SPACE3D_POWER=low|high`, `SPACE3D_EXIT_AFTER_FRAMES=N` (tests de fumée).
- Piège connu (Wayland) : l'état egui-winit (thread presse-papiers smithay) et le painter doivent être détruits dans `ApplicationHandler::exiting`, sinon segfault à la sortie.
- `cargo deny` (installé en P1.1) : ajout de `Ubuntu-font-1.0` (polices par défaut d'egui, déjà tolérée sous `LicenseRef-UFL-1.0` ; concerne les données de police, pas le code) et `allow-wildcard-paths` (dépendances de chemin du workspace) ; avis RUSTSEC-2026-0192 (`ttf-parser` non maintenu, via winit → sctk-adwaita, barre de titre Wayland) ignoré avec justification dans `deny.toml`.

---

## ADR-0004 — Shell UI : docking, workspaces et persistance des layouts

- **Date** : 2026-11-08
- **Statut** : Accepté (décision technique, P1.2)

### Décision
- Un `DockState<Panel>` (egui_dock) **par workspace** (Modélisation, Scène, Rendu, Composition), layout par défaut en code (`space3d-ui/workspace.rs`). Panneaux non fermables dans P1.2 (pas de risque de perdre le viewport) ; « Réinitialiser la disposition » restaure le workspace courant ; Ctrl+1..4 change de workspace.
- Persistance : `layouts.json` versionné (`LAYOUT_FORMAT_VERSION`) dans le dossier de config (`$SPACE3D_CONFIG_DIR`, sinon `~/.config/space3d` / `%APPDATA%\Space3D`, résolu dans `space3d-platform`). Écriture atomique (fichier temp + rename) à chaque fin de clic/glisser si changé, et à la sortie. Fichier illisible ou d'une autre version → layouts par défaut + `warn` dans le log, jamais de crash.
- Piège : un workspace jamais affiché contient des `Rect::NOTHING` (infinis) qui deviennent `null` en JSON et ne se relisent pas ; ils sont remplacés par 0 à l'écriture (egui_dock les recalcule à chaque frame).
- Textes de l'UI centralisés dans `space3d-ui/strings.rs` (FR) en attendant l'i18n Fluent de P1.6.
- Dépendances ajoutées (toutes MIT/Apache-2.0) : `serde`, `serde_json`, `thiserror`, `directories` (chemins de config), `png` (capture d'écran de dev). Feature `serde` d'egui_dock activée.
- `cargo deny` : avis RUSTSEC-2024-0436 (`paste` non maintenu, macro de compilation, via egui_dock) ignoré avec justification.
- Outil de dev : `SPACE3D_SCREENSHOT=out.png` enregistre une capture de la seule fenêtre (relecture GPU, indépendante du compositeur) puis quitte.

---

## ADR-0005 — Viewport 3D : rendu hors-écran, caméra f64 relative, reversed-Z

- **Date** : 2026-11-08
- **Statut** : Accepté (décision technique, P1.3)

### Décision
- Le viewport est rendu par `space3d-render` dans une **texture hors-écran** (`Rgba8UnormSrgb` + vue `Rgba8Unorm` pour egui, qui attend des texels déjà encodés gamma) que l'UI affiche comme image (`register_native_texture`). Pas de `PaintCallback` : le rendu reste indépendant d'egui, redimensionnable, réutilisable pour l'export hors-écran et les tests headless.
- `space3d-ui` ne dépend pas du renderer : il renvoie un `ViewportFrame` (taille en pixels, orbite/pan/zoom/reset) ; `space3d-app` (`viewport.rs`) l'applique à la caméra, redimensionne, rend, puis relie la texture à egui avant la peinture.
- **Caméra orbite en f64** (cible, distance, yaw, pitch). Au GPU n'arrivent que des positions **relatives à l'œil** en f32 (matrice de vue = rotation seule). Projection à **plan lointain infini et reversed-Z** (`glam::camera::rh::proj::directx`, profondeur `Depth32Float` effacée à 0, comparaison `Greater`).
- Grille infinie : triangle plein écran, intersection rayon/plan par pixel, 3 niveaux décimaux fondus selon le zoom, anti-aliasing par dérivées écran, profondeur écrite pour que la géométrie l'occulte. La phase des lignes est calculée en f64 côté CPU (position de l'œil modulo la période) pour rester exacte loin de l'origine.
- Gestes : orbite = clic milieu ou Alt+clic ; déplacement = Maj + (clic milieu ou Alt+clic) ; zoom = molette / pincement ; Début = vue par défaut. Le clic gauche reste libre pour la sélection.
- Capacités GPU : `space3d_platform::GpuCapabilities` (compute, HDR, MSAA, timestamps, limites…) loguées au démarrage ; avertissement si pas de path tracing GPU possible ou si rasteriseur logiciel.
- Dépendance ajoutée : **glam 0.34.3** (MIT OR Apache-2.0), mathématiques 3D légères. `wgpu` ajouté à `space3d-platform` et `space3d-render`.

### Conséquences
- Pas de MSAA sur le viewport pour l'instant (grille anti-aliasée en shader, arêtes du cube non) ; qualité temps réel : Step 6.
- Un seul viewport partagé par les workspaces (une seule caméra) ; plusieurs vues indépendantes = phase ultérieure si besoin.
- Les shaders vivent dans `shaders/` et sont inclus par `include_str!` ; `viewport_common.wgsl` est préfixé à chaque shader du viewport.

## ADR-0006 — Scene graph en arène et commandes annulables (trait + pile Undo/Redo)

- **Date** : 2026-11-08
- **Statut** : Accepté (décision technique, P1.4)

### Décision
- `space3d-core::Scene` : arène `BTreeMap<NodeId, Node>` + liste ordonnée des racines ; chaque nœud porte `parent` et `children` ordonnés. **Ids jamais réutilisés** (compteur monotone, non décrémenté par l'undo) : une commande qui référence un nœud reste valide après undo/redo. Itération déterministe (pas de `HashMap`). Transformations locales en **f64** (`glam::DVec3/DQuat`).
- **Lecture publique, écriture `pub(crate)`** : seules des `Command` exécutées par `History` modifient la scène (règle « toute édition passe par une commande »). L'id d'un nouveau nœud est réservé avant la commande (`Scene::allocate_id`), ce qui permet à l'appelant de le sélectionner et à redo de recréer le même id.
- `trait Command { label_key, apply, undo }` (objet-trait, extensible par les futures crates mesh/gen) ; `History` = deux piles, profondeur bornée (500). Contrat : une commande en échec ne modifie pas la scène et n'est pas enregistrée ; un `undo`/`redo` en échec laisse la commande sur sa pile. La commande expose une **clé** (`scene.add_node`…) ; l'UI la traduit (pas de texte utilisateur dans `core`).
- Commandes initiales : `AddNode`, `RemoveNode` (mémorise le sous-arbre), `RenameNode`, `SetTransform`, `ReparentNode` (refuse les cycles).
- Sélection = état d'UI (dans `Shell`), non annulable ; elle est purgée si le nœud disparaît.
- `space3d-ui` dépend désormais de `space3d-core` (déjà prévu par ARCHITECTURE.md). Dépendances ajoutées à `core` : `glam` (déjà gelée, ADR-0005), `thiserror`.

### Conséquences
- Pas de fusion de commandes (glisser un curseur = une commande par valeur finale) : à ajouter avec les panneaux de propriétés si l'historique devient trop verbeux.
- Le scene graph n'est pas encore sérialisable : le modèle de projet versionné arrive en P1.5.
- Le cube du viewport reste du code de démonstration : le rendu des nœuds de la scène arrive avec les maillages (Step 2).


## ADR-0007 — Format de projet : JSON versionné, migrations en chaîne, sauvegarde atomique

- **Date** : 2026-11-08
- **Statut** : Accepté (décision technique, P1.5)

### Décision
- Fichier `.space3d` = JSON UTF-8 indenté : `{ "format": "space3d-project", "version": N, "app_version": "…", "scene": {…} }`. Lisible, diffable, sans dépendance nouvelle (`serde`/`serde_json` déjà gelés).
- Le format disque est **découplé** de la `Scene` : structures dédiées (`SceneV1`, `NodeV1`) dans `space3d-core/project.rs`. Nœuds écrits parent d'abord dans l'ordre d'affichage (l'ordre des enfants est conservé) ; `next_id` est sauvegardé pour que les ids ne soient jamais réutilisés après rechargement. Nombres f64 écrits à l'aller-retour exact ; NaN/∞ refusés à l'écriture et à la lecture.
- Lecture : `texte → Value → contrôle format/version → migrations N→N+1 (tableau `MIGRATIONS`, une fonction par changement de format) → structures courantes → Scene`. Rejets typés (`ProjectError`) : JSON invalide, autre format, version absente, **trop ancienne** (`< MIN_SUPPORTED_VERSION`), **trop récente** (écrite par un Space3D plus neuf), contenu incohérent (id dupliqué, parent absent, type de nœud inconnu, rotation nulle). Aucune scène partiellement chargée. Règle pour la suite : tout changement du format incrémente `PROJECT_VERSION` et ajoute sa migration ; abandonner une vieille version = relever `MIN_SUPPORTED_VERSION`.
- Écriture (`space3d-io`) : fichier temporaire voisin, `sync_all`, puis `rename` ; en cas d'échec l'ancien fichier reste intact et le temporaire est supprimé.
- UI : le `Shell` ne touche pas au disque ; il émet des `FileRequest` (ouvrir/enregistrer) que l'app exécute via `space3d-io` puis acquitte (`project_loaded` / `project_saved` / `file_failed`). Menu Fichier (Nouveau, Ouvrir, Enregistrer, Enregistrer sous ; Ctrl+N/O/S/Maj+S), indicateur de modifications non enregistrées (`*` dans le titre de la fenêtre), confirmation avant d'abandonner des modifications. Dossier proposé : `Documents/Space3D` (`$SPACE3D_PROJECTS_DIR` pour surcharger).
- **Pas de sélecteur de fichiers natif** (`rfd` tire GTK3 ou zbus/ashpd : dépendance lourde) : dialogue egui avec champ de chemin et liste des projets du dossier. À reconsidérer (Step 9, polish UX) ; le reste du code n'en dépend pas.

### Conséquences
- Pas encore d'historique undo sauvegardé (volontaire), ni de compression, ni de sauvegarde automatique (P1.6).
- Les futures données de scène (maillages, matériaux, lumières) s'ajouteront en nouvelle version du format avec migration.

## ADR-0008 — i18n Fluent par thread, réglages, journal fichier, autosave

- **Date** : 2026-11-08
- **Statut** : Accepté (décision technique, P1.6)

### Décision
- **i18n** : `fluent-bundle` 0.16 + `unic-langid` 0.9 + `sys-locale` 0.3 (tous MIT/Apache-2.0, prévus dans TECH_PROPOSAL), figés dans `[workspace.dependencies]`. Textes dans `assets/i18n/{fr,en}.ftl` embarqués par `include_str!`. API : `t(clé)` / `t_args(clé, args)`, `set_language`. Repli : langue courante → anglais → la clé. Pas de marques d'isolation Unicode (`set_use_isolating(false)`), sinon egui les affiche.
- **La langue courante est propre à chaque thread** (`thread_local`) : seul le thread UI produit du texte traduit ; les threads de travail renvoient des valeurs, pas des phrases. Avantage : les tests (un thread chacun) ne se perturbent pas. Piège connu : appeler `t()` depuis un autre thread donne le français par défaut.
- `space3d-ui/strings.rs` reste l'unique point d'accès aux textes (fonctions, plus de constantes). Tests : parité des clés et des variables FR/EN, toutes les clés utilisées par l'UI existent, bascule à chaud.
- **Langue** : préférence `auto` (langue de l'OS ; toute langue non gérée → anglais) / `fr` / `en`, appliquée immédiatement depuis la fenêtre Réglages.
- **Réglages** : `settings.json` dans `config_dir` (versionné, champs absents = défauts, champs inconnus ignorés, version plus récente refusée → défauts + avertissement, intervalle borné 1–60 min) ; écriture atomique partagée avec `layouts.json` (`fsutil`).
- **Journal** : `tracing` vers stderr **et** `space3d.log` (dossier d'état : `~/.local/state/Space3D`, `%LOCALAPPDATA%\Space3D\logs` sous Windows ; `$SPACE3D_LOG_DIR`). Un seul fichier de sauvegarde (`.log.1`) au-delà de 2 Mio, rotation au démarrage. Pas de dépendance ajoutée (écrivain `Mutex<File>`). Fichier inutilisable → stderr seul, avec avertissement.
- **Autosave** : copie de récupération unique `autosave.space3d` dans `config_dir`, écrite par `space3d-io::save_project` (atomique) toutes les N minutes tant que le projet est modifié et non enregistré ; supprimée dès que le projet est propre (enregistré, nouveau, ouvert) ou abandonné volontairement ; **conservée** après un arrêt brutal et proposée au démarrage suivant (Récupérer = scène « sans titre » marquée modifiée ; Ignorer = suppression). Tant que la question est sans réponse, le fichier n'est jamais supprimé. Fermer la fenêtre avec des modifications demande confirmation.

### Conséquences
- Un seul fichier de récupération : deux instances de l'application en parallèle se le disputeraient (une seule fenêtre est prévue).
- Les textes FR/EN des futures phases passent obligatoirement par les `.ftl` ; ajouter une langue = un `.ftl` + une variante de `Language`.


## ADR-0009 — Maillage half-edge immuable, reconstruit par les opérateurs

- **Date** : 2026-11-08
- **Statut** : Accepté (décision technique, P2.1)

### Décision
- `space3d-mesh::HalfEdgeMesh` : arènes d'indices `u32` (`VertexId`, `HalfEdgeId`, `FaceId`), positions `DVec3` (f64, cf. grandes échelles), faces de taille ≥ 3, `twin: Option` (les bords sont des demi-arêtes sans jumelle : les maillages ouverts, comme le plan, sont supportés sans « faces de bord »).
- **Construction unique** : `from_polygons(positions, faces)` (faces en sens anti-horaire vu de l'extérieur). Elle refuse tout ce qui n'est pas manifold : indice hors bornes, face < 3 sommets, sommet répété dans une face, **arête orientée utilisée deux fois** (arête partagée par > 2 faces ou faces mal orientées), sommet « en nœud papillon », sommet inutilisé, position non finie. Un maillage obtenu est donc toujours manifold.
- **Pas de mutation locale** : le maillage est immuable après construction. Les opérateurs (extrude, inset, bevel, mirror, array, booléens : P2.3+) lisent `to_polygons()`, éditent la soupe de polygones et reconstruisent, ce qui revalide chaque résultat. Raison : éviter les opérations d'édition de half-edge (suppression, fusion d'arêtes) sources de bugs de topologie ; coût O(n) par opération, acceptable pour des maillages de modélisation. À reconsidérer si un profil le montre.
- `validate()` vérifie tous les invariants internes (symétrie `next`/`prev`/`twin`, boucles de faces fermées, un seul éventail par sommet, faces non dégénérées) — filet de sécurité pour les opérateurs ; des tests corrompent volontairement un maillage pour prouver la détection. Invariants topologiques exposés : caractéristique d'Euler, genre, composantes connexes, volume signé.
- Primitives (`primitives::*`, Y-haut, centrées, normales vers l'extérieur) : plan (grille), cuboïde/cube, cylindre, cône, sphère UV, tore. Paramètres validés (`MeshError::InvalidParameter`, bornes `1..=1024` segments). Pas de dépendance ajoutée (`glam`, `thiserror` déjà gelées).

### Conséquences
- **Déterminisme** : la topologie est strictement identique partout ; les positions utilisent `f64::sin/cos` de la libm de l'OS, qui peut différer d'un ulp entre plates-formes. Les tests comparent donc à tolérance, jamais bit à bit entre OS. Si une génération exige l'identité binaire (hash de scène), basculer sur la crate `libm` (MIT).
- Subdivision en quads/ngones uniquement : la triangulation (`triangulate`, éventail) est exacte pour les faces convexes ; une triangulation robuste des faces concaves sera à ajouter avec les booléens (P2.5).
- Pas d'attributs (normales lissées, UV, matériaux par face) : ajoutés en P2.7.


## ADR-0010 — Primitives paramétriques dans la scène, picking CPU, gizmos 2D

- **Date** : 2026-11-08
- **Statut** : Accepté (décision technique, P2.2)

### Décision
- **Un nœud de maillage ne stocke que sa primitive** : `NodeKind::Mesh(PrimitiveKind)` (plan, cube, cylindre, cône, sphère, tore). Le maillage est reconstruit depuis des paramètres par défaut fixes (cube d'arête 2, sphère de rayon 1…), construit une fois et partagé (`OnceLock`). Le fichier projet reste en version 1 : l'identifiant de la primitive (`"cube"`, `"plane"`…) est la valeur de `kind`, `"cube"` étant déjà celle des projets existants. Les paramètres éditables et les maillages modifiés (opérateurs P2.3+) viendront avec leur propre format et une migration (fait : ADR-0011).
- **Picking CPU en f64** (`space3d_core::pick`) : le rayon est ramené dans l'espace local de chaque nœud par l'inverse de sa matrice monde, intersection Möller–Trumbore double face contre les faces triangulées en éventail (`HalfEdgeMesh::raycast`). Pas de picking GPU (buffer d'identifiants) : plus simple, indépendant du pilote, déterministe et testable sans GPU ; à reconsidérer au-delà de quelques centaines de milliers de triangles (il faudra alors un BVH, prévu pour le path tracer).
- **Rendu des objets** : `space3d-render` dépend de `space3d-mesh` (pas de `core`) ; la liste d'objets `DrawObject` (clé de maillage, matrice monde f64, sélection, face) est construite par l'app. Matrice relative à l'œil calculée en f64 puis envoyée en f32, un bloc uniforme par objet (offset dynamique). Ombrage plat (un sommet par coin de face), identifiant de face par sommet pour surligner une face. **Contour de sélection** : coque gonflée de 2,5 px le long d'une direction lissée par sommet (moyenne des normales de faces), faces arrière seules sur les maillages fermés ; sur les maillages ouverts (plan), toutes les faces avec un léger recul en profondeur. Pas de `POLYGON_MODE_LINE` (fonctionnalité non universelle).
- **Gizmos dessinés par egui** (lignes 2D projetées), pas par le renderer : l'UI reçoit la caméra (`ViewportView`, f64) pour projeter et construire les rayons. Déplacer/Tourner utilisent les axes monde, Échelle les axes locaux (Maj = uniforme). Les transformations sont calculées dans l'espace du parent. **Pendant le glisser, la scène n'est pas modifiée** : l'aperçu (`Shell::preview`) est appliqué seulement au dessin ; au relâchement une seule `SetTransform::from_to` est exécutée, donc un seul pas d'annulation (Échap annule sans trace). Le gizmo n'a pas de poignée de plan ni de pas magnétique (ajoutables).
- **Sélection de face** : état d'UI (non annulable), surlignage de la face ; la transformation d'une face (et non de l'objet) viendra avec les opérateurs de P2.3.

### Conséquences
- Les maillages sont uploadés une fois par primitive, partagés par toutes ses instances ; un objet à transformation singulière n'est pas sélectionnable (ignoré par le picking).
- Les anneaux de rotation vus exactement de profil ne peuvent pas être saisis (le plan est rasant) : on change l'angle de vue.
- Un miroir par échelle négative inverserait l'orientation des faces (non géré avant le Mirror de P2.4).


## ADR-0011 — Opérateurs de maillage par secteurs, maillage édité dans le nœud, format projet v2

- **Date** : 2026-11-08
- **Statut** : Accepté (décision technique, P2.3)

### Décision
- **Moteur commun : les secteurs.** Un *coin* est une demi-arête vue depuis son sommet d'origine. Autour d'un sommet, les coins de faces voisines sont chaînés à travers les arêtes qui ne sont pas « coupées » ; une chaîne maximale est un *secteur* (`ops/sectors.rs`). Chaque opérateur donne un sommet neuf à chaque secteur, puis reconstruit les polygones (ADR-0009, maillage immuable) et revalide. Les faces remplacées **gardent leur indice**, les nouvelles faces sont ajoutées à la fin : `OpResult::faces` sert directement de sélection suivante.
- **Extrude** (`extrude_faces`) : coupes = bord de la sélection ; chaque région (faces reliées par une arête) se déplace selon sa normale moyenne pondérée par l'aire (`Region`) ou chaque face selon sa propre normale (`Individual`) ; murs sur le bord ; sommets devenus inutiles supprimés. **Inset** (`inset_faces`) : même découpage, le point de chaque secteur est l'intersection des deux droites décalées de `t` dans leurs faces, `p = v + t (nL + nR) / (1 + nL·nR)` ; les sommets intérieurs d'une région ne bougent pas. **Bevel** (`bevel_edges`) : coupes = arêtes sélectionnées ; un sommet par secteur (même formule), bande de quads par arête, polygone de fermeture là où ≥ 3 arêtes se rejoignent ; une arête isolée sur un sommet de valence 3 coupe le coin de la face opposée (cas du cube). Un seul segment (chanfrein).
- **Refus plutôt que maillage faux** : sélection vide/inexistante/doublonnée, montant nul ou non fini, arête de bord, sommet de bord, arête isolée sur un sommet de valence ≠ 3, face qui s'effondrerait ou se retournerait (montant trop grand) → `MeshError` typée, jamais de panique ni de maillage invalide.
- **Le nœud porte le maillage édité** : `Node::edited: Option<SharedMesh>` à côté de `NodeKind::Mesh(PrimitiveKind)` (qui reste l'origine). `SharedMesh` = `Arc<HalfEdgeMesh>` + identité unique (compteur global, jamais sauvegardée ; primitives = indices fixes < 1000). Le rendu (`app`) utilise cette identité comme clé GPU : une édition donne une nouvelle clé, l'annulation restaure l'ancien maillage **avec** sa clé ; les maillages qu'aucun objet ne dessine sont libérés (`retain_meshes`). Commande `SetMesh` (un pas d'annulation), glue « opérateur sur la face sélectionnée » dans `space3d_core::edit_face`.
- **Format projet v2** : champ optionnel `mesh` (`positions` f64 + `faces`) sur un nœud ; `kind` reste l'identifiant de la primitive d'origine. Migration v1→v2 = identité (un document v1 est un document v2 valide). Le chargement reconstruit et valide le maillage (`from_polygons` + `validate`) : un maillage invalide ou porté par un groupe est refusé. Un nœud non édité n'écrit rien de plus qu'avant.

### Conséquences
- Un projet enregistré par cette version est en v2 : les versions précédentes le refusent proprement (« version plus récente »).
- Maillage édité = copie complète sauvegardée (pas d'historique d'opérateurs) : pas de « pile de modificateurs » non destructive à ce stade (Mirror/Array en P2.4 devront choisir : modificateur ou opérateur destructif).
- Coût O(n) par opération et par rendu de la clé (acceptable pour la modélisation, cf. ADR-0009).
- L'UI n'opère que sur **une face** (pas de multi-sélection, pas de sélection d'arêtes) ; le bevel de l'UI chanfreine toutes les arêtes de la face sélectionnée.

### Addendum P2.3b — gizmos sur la face sélectionnée
- En mode Face avec une face sélectionnée, les gizmos agissent sur **les sommets de la face** (les faces voisines suivent car elles partagent ces sommets) ; sans face, ils agissent toujours sur l'objet. Le gizmo réutilise tel quel le code des objets : la cible est une « transformation virtuelle » (pivot = centre de la face, axes = ceux du nœud) dont le parent est le nœud ; l'UI en déduit la matrice `delta = nouvelle · ancienne⁻¹` (espace local du nœud) appliquée aux sommets (`HalfEdgeMesh::with_moved_vertices`, topologie inchangée, pas de reconstruction ni de validation).
- Aperçu : `Shell::face_preview` remplace le maillage du nœud au dessin seulement (nouvelle identité GPU à chaque image du glisser, buffers libérés par `retain_meshes`) ; au relâchement, un seul `SetMesh` (un pas d'annulation), Échap annule sans trace.
- Correctif associé : un appui sur un bouton ou un champ superposé au viewport ne démarre plus un glisser de gizmo (zones des boutons mémorisées d'une image à l'autre).


## ADR-0012 — Modificateurs non destructifs (Mirror, Array) évalués depuis le maillage de base

- **Date** : 2026-11-08
- **Statut** : Accepté (décision technique, P2.4 ; tranche la question laissée ouverte par l'ADR-0011)

### Décision
- **Pile de modificateurs sur le nœud**, pas d'opérateur destructif : `Node::modifiers: Vec<Modifier>` (ordre = ordre d'application). Le *maillage de base* (primitive ou `edited`) reste ce que les opérateurs (extrude/inset/bevel) et les gizmos de face éditent ; le résultat est recalculé. Les modificateurs sont des fonctions pures du crate headless `space3d-mesh` (`modifiers/`) : `Modifier { enabled, kind: Mirror | Array }`, `evaluate(base, pile) -> Evaluation`.
- **Mirror** : reflet par rapport au plan (X, Y ou Z) passant par l'origine *locale* de l'objet ; l'ordre des sommets/faces est celui du maillage puis celui du reflet, enroulement inversé. Option *souder* (distance, 0,001 par défaut) : les sommets proches du plan sont partagés avec leur reflet et les faces posées dans le plan (doublées) disparaissent, ce qui fusionne une demi-pièce en solide fermé. **Array** : `count` copies (1..=256), décalage = `relatif × taille de la boîte englobante + constant` ; pas de soudure. Plafond : 1 000 000 de faces par modificateur. Résultat toujours revalidé (`validate`).
- **Origine des faces** : chaque face du résultat garde l'indice de la face de base dont elle vient (`source_faces`, composé à travers la pile). Le picking lance le rayon sur le maillage *évalué* mais renvoie la face **de base** (cliquer une copie sélectionne la face d'origine, donc les opérateurs et les gizmos agissent sur le maillage de base et toutes les copies suivent) ; le surlignage montre la première instance de cette face.
- **Cache et identité GPU** : `Node::evaluated: Option<Evaluated>` (maillage évalué + `SharedMesh` neuf) est recalculé par les commandes qui changent la base (`SetMesh`) ou la pile (`SetModifiers`) ; l'annulation restaure le couple avec son ancienne identité (mêmes tampons GPU). Aucun recalcul par image hors aperçu de glisser de face (la pile est rejouée sur le maillage déplacé).
- **Strict à l'édition, tolérant ensuite** : `SetModifiers` est refusée (rien ne change, pas d'entrée d'historique) si un modificateur ne s'applique pas ; si un modificateur cesse de s'appliquer *après* (édition de la base, fichier chargé), il est **ignoré** et signalé (`Evaluated::skipped`, étiquette rouge dans le panneau) : un maillage reste toujours affichable.
- **Format projet v3** : champ optionnel `modifiers` (liste d'objets `{"type": "mirror" | "array", "enabled", …}`) ; migration v2→v3 = identité. Le chargement refuse un type inconnu, un axe inconnu, des paramètres invalides ou des modificateurs sur un groupe.
- **UI** : section « Modificateurs » du panneau Propriétés (ajout, activation, réordonnancement, suppression, paramètres). Les changements discrets partent aussitôt, un nombre glissé/saisi est gardé en brouillon et envoyé au relâchement : **une édition = un pas d'annulation**.

### Conséquences
- Un projet enregistré avec des modificateurs est en v3 (seulement si un nœud en porte ; la version écrite est toujours 3) : les versions précédentes le refusent proprement.
- Le gizmo d'une face apparaît sur l'instance d'origine, même si l'on a cliqué une copie.
- Pas d'aperçu en direct pendant le glissement d'un paramètre (le résultat s'affiche au relâchement) ; pas de « Appliquer » (cuire la pile dans le maillage de base) ni de réseau radial : au besoin, voir la roadmap (Step 9).
- Les booléens (P2.5) pourront partir du maillage évalué ou de la base, au choix de leur ADR.


## ADR-0013 — Booléens de maillage : `manifold-rust`, opération destructive entre deux nœuds

- **Date** : 2026-11-10
- **Statut** : Accepté (bibliothèque choisie par l'utilisateur avant la phase P2.5)

### Contexte
Les booléens robustes (faces coplanaires, contacts, imbrications) sont un sujet difficile ; la proposition technique prévoyait de trancher entre Manifold (C++) et une crate Rust. Quatre options ont été comparées :

| Option | Licence | Constat |
|---|---|---|
| **`manifold-rust` 0.19.2** (retenue) | Apache-2.0 | Portage pur Rust de Manifold + second moteur « robuste » en arithmétique exacte. ~64k lignes, 0 `unsafe`, 6 crates ajoutées au `Cargo.lock` (`clipper2-rust` BSL-1.0, `dashu-*` et `num-modular` MIT/Apache-2.0). Apporte annulation/progression et identifiant de face source. Jeune : première version en juillet 2026, 15 versions. |
| `boolmesh` 0.2.2 | MPL-2.0 | Réécriture pure Rust inspirée de Manifold, 4,6k lignes, seule dépendance `glam` (0.32, en double avec notre 0.34). Mêmes résultats géométriques sur le banc d'essai ; erreurs en `String`, résultat vide signalé comme une erreur, entrées manifold seulement. |
| `manifold-csg` 0.4.1 (FFI C++) | Apache-2.0/MIT | Bibliothèque de référence, mais le build clone `manifold3d` par git et le compile (git + cmake + C++ + réseau sur chaque machine et en CI, Windows non vérifiable ici). **Non compilée ni testée.** |
| Implémentation maison | — | Écartée : hors budget d'une phase, moins fiable. |

Banc d'essai (Linux, hors dépôt) sur les deux crates pur Rust : 14 configurations × 3 opérations (recouvrement de coin, décalage quelconque, côtés coplanaires, contact par une face / une arête, cubes identiques, disjoints, imbriqués, affleurants, cylindre traversant, sphères, tore). Volumes identiques entre les deux et exacts là où ils sont connus (34 cas), résultats fermés et acceptés par `from_polygons`, relance identique bit à bit ; 2 sphères de 65k triangles : 81 ms (`manifold-rust`) contre 155 ms.

### Décision
- **`space3d-mesh::boolean(a, b, b_to_a, op)`** (`ops/boolean.rs`) : `BooleanOp::{Union, Difference, Intersection}`, `b` amené dans l'espace de `a` par `b_to_a` (un déterminant négatif retourne l'enroulement). Les deux maillages doivent être **fermés**. La bibliothèque n'apparaît dans aucune API publique : elle reste remplaçable derrière cette fonction.
- **Moteur `Auto`** : pipeline exact de Manifold si les opérandes sont sains, moteur robuste si l'un d'eux se recoupe lui-même (copies en recouvrement d'un réseau, face tirée à travers une autre).
- **Jamais de plantage** : statuts de la bibliothèque convertis en `MeshError`, appel entouré d'un `catch_unwind`, plafond de 2 000 000 de triangles en entrée, **résultat vide = erreur** (`a − a`, intersection disjointe) plutôt qu'un maillage sans face.
- **Polygones plutôt que triangles** : la bibliothèque rend des triangles ; ceux qui partagent une arête et un plan sont refusionnés (glouton) en polygones **convexes**, sans supprimer de sommet. Les faces restent sélectionnables comme des faces et la triangulation en éventail reste exacte : la triangulation de faces concaves annoncée par l'ADR-0009 n'est donc pas nécessaire. Si la fusion produisait un maillage refusé, on retombe sur les triangles.
- **Opération destructive entre deux nœuds** (`space3d-core::BooleanNodes`) : le nœud *cible* reçoit `cible op outil` comme nouveau maillage de base, exprimé dans son repère local (il ne bouge pas) ; le nœud *outil* est supprimé ; **un seul pas d'annulation**. Les maillages utilisés sont ceux **affichés** (après modificateurs) avec les transformations monde : la pile de la cible est donc cuite dans le résultat puis vidée (réponse à la question laissée par l'ADR-0012). Refus sans effet : même nœud, nœud non maillage, outil avec enfants (ils seraient supprimés avec lui), cible ou outil aplati (échelle nulle), échec du booléen.
- **UI** : section « Booléen » du panneau Propriétés (opération, second objet parmi les maillages sans enfant, « Appliquer »). Pas de nouveau format de projet : le résultat est un maillage édité ordinaire (v2/v3).
- **`serde_json` avec `float_roundtrip`** : sans cette option, un `f64` quelconque pouvait revenir d'un fichier projet avec un ulp d'écart (le défaut existait depuis P1.5, les coordonnées produites par les booléens l'ont révélé).

### Conséquences
- Dépendance figée (`=0.19.2`) et jeune : toute montée de version repasse par les tests de volumes exacts de `space3d-mesh/tests/boolean.rs`. Si elle devait être abandonnée, `boolmesh` est le remplaçant naturel (même famille d'algorithmes).
- Le booléen s'exécute **sur le thread UI**, sans progression ni annulation (quelques ms sur des maillages de modélisation, ~0,1 s pour 130k triangles ; le moteur robuste est plus lent et **n'a pas été chronométré**). La bibliothèque fournit jeton d'annulation et progression : à brancher quand les tâches longues auront leur infrastructure.
- La fusion gloutonne n'est pas optimale (une face en L peut rester en trois morceaux au lieu de deux) et les sommets alignés le long d'une couture sont conservés.
- Pas de booléen non destructif (modificateur référençant un autre objet), ni d'identifiant de face source remonté jusqu'à l'éditeur (utile aux matériaux par face, P2.7) : voir la roadmap.

## ADR-0014 — Import / export glTF 2.0 et OBJ : crate `gltf` en lecture, écriture maison

- **Date** : 2026-11-12
- **Statut** : Accepté (`gltf` était déjà retenue dans `TECH_PROPOSAL.md`)

### Contexte
P2.6 doit échanger des modèles avec d'autres outils (glTF 2.0 `.glb` / `.gltf`, OBJ) avec un aller-retour testé. Le modèle de la scène est plus strict que ces formats : un `HalfEdgeMesh` est toujours manifold, alors que les fichiers du monde réel dupliquent des sommets (normales, UV), répètent des triangles ou se recoupent.

### Décision
- **Lecture glTF : crate `gltf` 1.4.1** (MIT OR Apache-2.0), `default-features = false` + `utils` (lecteur d'accesseurs : pas, normalisation, sparse) + `names`. Sans la fonction `import`, aucun décodeur d'image n'est compilé. Ajoute 5 crates (`gltf`, `gltf-json`, `gltf-derive`, `inflections`, `byteorder`) ; `cargo deny` passe. Les tampons sont chargés par notre code (chunk GLB, URI `data:` en base64 maison, fichier voisin) : une URI qui pourrait sortir du dossier du document (`..`, chemin absolu, lecteur, schéma, `\`) est refusée.
- **Écriture glTF à la main** (`serde_json`) : une scène simple (nœuds, TRS, un tampon, positions + indices) ne justifie pas un modèle typé. `.glb` (un fichier) et `.gltf` (tampon en base64). Hiérarchie et transformations locales conservées, un maillage glTF par `SharedMesh` (les objets qui partagent un maillage le partagent aussi dans le fichier), positions `f32`, faces triangulées en éventail, **sans normales** (glTF définit alors un ombrage plat, celui de l'éditeur), `min`/`max` des positions écrits comme la spécification l'exige. Les maillages écrits sont ceux **affichés** (modificateurs inclus).
- **OBJ à la main** (pas de `tobj`) : les polygones restent des polygones, et les nombres `f64` font l'aller-retour **bit à bit** (le texte est la plus courte représentation qui se relit identique). OBJ n'a pas de hiérarchie : l'export cuit la transformation monde dans les sommets (et retourne l'enroulement si le déterminant est négatif) ; l'import crée un nœud par `o` / `g`.
- **Import = soudure puis repli** (`exchange::build_mesh`) : sommets de mêmes coordonnées soudés (les sommets dupliqués d'un glTF « ombrage plat » redeviennent un maillage fermé), faces dégénérées écartées et comptées, sommets inutilisés abandonnés. Si le résultat n'est pas manifold (arête partagée par 3 faces, enroulements opposés, sommet pincé), les faces sont **gardées comme polygones séparés** (un maillage valide mais non connecté) et l'objet est signalé dans le message plutôt que l'import échoue.
- **Un maillage glTF = un maillage de la scène** : les triangles de toutes ses primitives sont fusionnés (matériaux et UV viendront avec P2.7). Modes triangles, bande et éventail ; points et lignes ignorés.
- **Commande `ImportNodes`** (`space3d-core`) : les arbres lus (`ImportedNode`, neutres) reçoivent leurs ids puis sont posés à la racine de la scène en **un seul pas d'annulation**. Les maillages importés sont des maillages édités ordinaires (`Node::edited`) : pas de nouveau format de projet.
- **Jamais de plantage sur un fichier hostile** : taille de fichier ≤ 512 Mio, ≤ 4 M de faces, ≤ 100 000 nœuds, profondeur ≤ 256, chaque nœud lu une fois, indices vérifiés, appel au lecteur `gltf` entouré d'un `catch_unwind`, écriture atomique à l'export.
- **UI** : Fichier → « Importer un modèle… » / « Exporter le modèle… » (même boîte de chemin que Ouvrir / Enregistrer ; le format est choisi par l'extension, `.glb` par défaut à l'export) ; résultat dans la barre d'état (compte d'objets et de faces, notes sur les objets non manifold et les faces ignorées). Outil de développement : `SPACE3D_IMPORT_MODEL=fichier` importe un modèle au démarrage.

### Conséquences
- Un aller-retour glTF n'est exact qu'à la précision `f32` et perd les quads (tout est triangulé) ; OBJ est exact mais sans hiérarchie. Les deux perdent normales, UV, matériaux, caméras, lumières, animations (à traiter avec les matériaux P2.7 et les phases de scène).
- Un modèle importé « séparé » (non manifold) est affichable et déplaçable mais ses opérateurs (extrusion…) ont peu de sens ; il n'y a pas de réparation.
- L'import tourne sur le thread UI, sans progression ni annulation (tâches longues : infrastructure à venir).
- Vérifié contre un lecteur indépendant : `assimp` relit les trois formats exportés avec les mêmes positions monde, et ses propres exports glTF / GLB / OBJ sont importés (cf. PROGRESS).


## ADR-0015 — Matériaux de base : bibliothèque dans la scène, palette GPU, UV triplanaires calculées

- **Date** : 2026-11-12
- **Statut** : Accepté (aucune dépendance ajoutée)

### Contexte
P2.7 doit pouvoir assigner un matériau à un objet ou à une face et le voir dans le viewport. Le Step 5 apportera le système PBR complet (presets, coques procédurales, textures) : il faut un socle minimal qui ne soit pas jeté, sans figer trop tôt ce que le path tracer attendra.

### Décision
- **Bibliothèque dans la `Scene`** (`space3d-core::material`) : `Material` (nom, couleur de base linéaire, métal, rugosité, émission + intensité, damier UV + échelle) rangé par `MaterialId` (u32, jamais réutilisé, compteur sauvegardé). Les valeurs sont validées (`Material::validate`, intervalles documentés, NaN refusé) à la création, à l'édition et au chargement.
- **Assignation par nœud** : `Node::material` (objet entier) et `Node::face_materials` (surcharges par face du maillage **de base**, comme la sélection de face). Une face sans surcharge prend le matériau de l'objet, puis l'aspect par défaut. Les copies d'un modificateur (réseau, miroir) héritent de la face source (`Evaluated::base_face`). Les indices de face restent stables pour extrusion, inset et bevel ; un booléen **efface** les surcharges de la cible (ses faces sont nouvelles) et l'annulation les rend.
- **Quatre commandes annulables, atomiques** : `AddMaterial` (avec assignation facultative dans le même pas), `SetMaterial`, `AssignMaterial`, `RemoveMaterial` (désassigne tout, l'annulation restitue chaque usage). Supprimer un nœud ne supprime pas ses matériaux (bibliothèque partagée).
- **Format projet v4** : `scene.materials` + `next_material`, `material` et `face_materials` (`[face, id]`) sur les nœuds, tous facultatifs ; migration v3→v4 = identité. Au chargement : références inconnues, ids dupliqués, valeurs hors bornes, matériau sur un groupe ou face peinte deux fois sont rejetés (jamais de chargement partiel).
- **Rendu : les maillages ne portent aucun matériau.** Le renderer reçoit une **palette** (`set_materials`, une entrée par matériau de la bibliothèque, l'indice 0 = aspect par défaut) dans un tampon *storage*, et, pour les objets qui peignent des faces différemment, une **table d'indices par face** (tampon *storage* concaténé, reconstruit à chaque image). Modifier un matériau ne réenvoie donc aucun maillage ; les clés GPU restent l'identité du maillage. Le shader lit l'indice via `face_id` (déjà présent dans les sommets). Ombrage : diffus × (1 − métal) + reflet Blinn-Phong teinté par la couleur (métal) ou 4 % (diélectrique), émission ajoutée ; pas d'environnement (les métaux paraissent sombres jusqu'aux Steps 5-6).
- **UV triplanaires calculées, pas stockées** (`space3d-mesh::triplanar_uv`) : chaque face est projetée sur le plan perpendiculaire à l'axe dominant de sa normale (égalités : Y, puis X, puis Z), en unités locales de l'objet, orientée pour ne jamais être en miroir. `FlatMesh::uvs` (attribut de sommet `location 4`, stride 48 octets) les fournit au renderer, aux exports futurs et au path tracer. Le « damier UV » d'un matériau les rend visibles (cellules de 1/`uv_scale` unité locale). Pas de fondu entre projections (c'est une projection par boîte par face) : un vrai mélange triplanaire à trois échantillons viendra avec les textures (Step 5).
- **UI** : section « Matériau » en tête du panneau Propriétés (liste objet, liste face si une face est sélectionnée, « + Nouveau » qui crée **et** assigne, éditeur du matériau affiché). Un paramètre édité l'est sur un brouillon montré en direct dans le viewport (`PreviewMaterial`) et enregistré en **un seul pas d'annulation** dès qu'aucun bouton de souris n'est tenu et qu'aucun champ texte n'a le focus ; le brouillon est enregistré (jamais perdu) si le panneau cesse d'afficher ce matériau. Les sélecteurs de couleur travaillent en sRGB, la valeur stockée reste linéaire.

### Conséquences
- Aucun matériau ni UV à l'import/export glTF et OBJ pour l'instant (Step 9, déjà à la roadmap) : seules les positions voyagent.
- Pas de presets, de textures, de matériaux procéduraux ni de transparence : Step 5.
- Les surcharges par face sont indexées sur le maillage de base : un opérateur qui renumérote les faces (booléen, import) les efface ou les décale ; extrusion/inset/bevel les conservent mais les faces créées n'en ont pas.
- La table par face est reconstruite à chaque image pour les objets concernés (O(faces peintes)) ; non mesuré sur de très gros maillages.
- Test GPU : une seule `Instance` wgpu partagée par binaire de test (et backends primaires seulement) — le chargeur Vulkan plantait (SIGSEGV) quand un test détruisait son instance pendant qu'un autre en créait une ; c'était probablement la panne unique notée en P2.3.


## ADR-0016 — Framework de générateurs : fonction pure de (paramètres, seed), recette stockée sur le nœud

- **Date** : 2026-11-12
- **Statut** : Accepté (dépendances ajoutées : `rand_pcg` 0.10.2 et `rand_core` 0.10.1, MIT OR Apache-2.0, minuscules, sans dépendances transitives en dehors de `rand_core`)

### Contexte
P3.1 pose la base de tous les générateurs (greebles, vaisseaux, bâtiments, villes, robots) : même seed + mêmes paramètres ⇒ même objet sur tous les OS, paramètres décrits par un schéma dont l'UI se déduit, re-roll et verrouillage de paramètres, et un objet généré doit pouvoir être régénéré après rechargement du projet.

### Décision
- **`Generator` = fonction pure** `(Params, GenRng) → HalfEdgeMesh` (crate `space3d-gen`, qui ne dépend que de `space3d-mesh`). Un objet généré est **un seul maillage** (plusieurs coques si besoin, `MeshBuilder`) : les matériaux par face et le rendu existants s'appliquent tels quels.
- **PRNG explicite** : PCG-64 (`rand_pcg::Pcg64Mcg`, portable et à vecteurs de référence) derrière `GenRng`. Les flottants et intervalles sont dérivés des `u64` **dans le dépôt** (pas de distributions `rand`, dont l'algorithme peut changer entre versions). **Sous-flux nommés** (`fork(label, index)`) : dépendent uniquement de la seed et du libellé, jamais de ce qui a déjà été tiré, donc ajouter une pièce ne mélange pas les autres. Un test fige les premières sorties du flux pour qu'une montée de version de la dépendance ne change pas silencieusement toutes les formes.
- **Schéma statique** (`ParamDef` : id stable + `Float` / `Int` / `Bool` / `Choice` avec bornes et défaut). Les libellés ne sont **pas** dans le schéma : clés i18n déduites des ids (`gen-<générateur>`, `gen-<générateur>-<param>`, `gen-<générateur>-<param>-<option>`), vérifiées par test dans les deux langues. `Params::normalized` est l'unique porte : paramètre inconnu, mauvais type, NaN/∞, hors bornes, option inconnue = erreur ; manquant = défaut.
- **`Recipe`** = id du générateur + seed (`u64`) + paramètres + verrous (paramètres, seed). C'est aussi le format sur disque. **Re-roll déterministe** : nouvelle seed et nouvelles valeurs pour les paramètres non verrouillés, tirées d'un flux dérivé de (seed, paramètres) — la suite de variations est reproductible, un paramètre verrouillé ne change pas ce que deviennent les autres (une valeur est tirée pour chacun, verrouillé ou non), et une seed verrouillée laisse quand même les paramètres bouger.
- **Dans la scène** : `Node::generator: Option<Recipe>` à côté du maillage édité (le maillage est **stocké** dans le projet, la recette sert à le re-lancer). `AddNode::with_generated` (création, un pas d'annulation), `SetGenerated` (régénération sur place : garde pile de modificateurs et matériau de l'objet, abandonne les matériaux par face dont les indices ne veulent plus rien dire ; refuse un nœud qui ne vient pas d'un générateur pour ne jamais écraser un travail manuel). **Toute édition manuelle du maillage** (`SetMesh`, booléen) **détache** le générateur ; l'annulation le rattache. **Projet v5** (champ `generator`, migration v4→v5 = identité) ; au chargement, générateur inconnu, paramètres invalides, verrou inexistant ou recette sans maillage = fichier refusé.
- **UI** : Ajouter → Générateurs ; section « Générateur » du panneau Propriétés **construite depuis le schéma** (graine + verrou, un widget par paramètre + verrou, « Relancer »). Un nombre en cours de glissement n'est envoyé qu'au relâchement (un pas d'annulation, l'objet est reconstruit à ce moment) ; les cases, choix, verrous et « Relancer » partent immédiatement. Seed d'un nouvel objet = fonction de son id (reproductible, différente à chaque ajout).

### Conséquences
- Chaque futur générateur = un fichier `Generator` + sa liste de clés `.ftl` ; ni UI ni format à toucher.
- Changer l'algorithme d'un générateur existant change ce que produit une même recette : les projets gardent leur maillage stocké (rien ne bouge au chargement) mais un « Relancer » donnerait une autre forme. À gérer par une version de générateur quand le premier changement incompatible apparaîtra.
- Le maillage généré est de la géométrie ordinaire : un booléen ou une extrusion fonctionne, mais le détache de son générateur. Les coques qui se recoupent (ailettes du pylône dans leur étage) sont acceptées par le noyau, **pas** par le booléen (face dégénérée constatée).
- Pas d'aperçu pendant le glissement, pas de génération hors du thread UI (le pylône prend quelques ms ; à revoir avec les villes de P3.7).
- Les positions passent par `sin`/`cos` de la libm (cylindres) : l'égalité binaire entre OS n'est pas garantie pour ces primitives (cf. ADR-0009) ; les tests figés comparent avec une tolérance.

---

## ADR-0017 — Greebles : scatter déterministe de pièces sur les faces, résultat = géométrie ordinaire

- **Date** : 2026-11-12
- **Statut** : Accepté (aucune dépendance ajoutée)

### Contexte
P3.2 : semer des pièces de détail (greebles / kitbash) sur les faces choisies, avec densité, échelle, style et seed. L'éditeur ne sélectionne qu'**une face à la fois** ; la sélection multiple n'existe pas encore.

### Décision
- **`scatter(maillage, faces, ScatterParams)`** dans `space3d-gen` : fonction pure (même entrées ⇒ même maillage). Chaque face tire dans son **propre sous-flux** (`fork("face", index)`), donc ce qui tombe sur la face 3 ne dépend pas des autres faces choisies ; la liste de faces est triée et dédoublonnée.
- **Bibliothèque de pièces** (`greeble_parts.rs`) : bloc, empilement, tuyau (bride + collier), grille (dalle + lamelles), antenne ; chaque pièce repose sur `y = 0` et pousse vers `+y`. Un **style** (`Mixte`, `Blocs`, `Tuyaux`, `Grilles`, `Antennes`) est une liste pondérée de pièces.
- **Placement** : nombre = aire × densité (partie fractionnaire tirée au sort), point uniforme par aire (éventail de triangles), rejet si le disque d'emprise déborde du contour ou touche une pièce déjà posée (16 essais, puis abandon : une face trop petite reçoit moins de pièces, jamais de pièce qui dépasse). Pièce orientée sur la normale, lacet aléatoire, enfoncée de 2 % de sa taille. Garde-fou : plus de `MAX_PARTS` = 10 000 pièces estimées ⇒ refus avec message.
- **Résultat = coques supplémentaires ajoutées après les faces d'origine** (`MeshBuilder`) : **les indices des faces d'origine ne bougent pas** (sélection, matériaux par face restent valides). Les pièces n'ont pas de matériau propre : elles héritent de celui de l'objet.
- **Dans la scène** : `scatter_greebles` (core, ne modifie pas la scène) → installé par `SetMesh` = **un pas d'annulation** ; il détache donc le générateur de l'objet (règle d'ADR-0016). Les réglages ne sont **pas stockés** dans le projet : le maillage est l'état, le scatter est une opération (comme extrusion / booléen).
- **UI** : section « Greebles » du panneau Propriétés (portée face choisie / tout l'objet, style, densité, tailles min/max, graine, « Semer »). La graine avance de 1 après chaque application, pour que deux clics ne superposent pas des pièces identiques.

### Conséquences
- Pas d'aperçu avant application ni de relance d'un scatter déjà appliqué (annuler puis changer la graine).
- Une face ne reçoit des pièces que si elle est assez grande : un contour concave ou non plan est géré au mieux (test point-dans-polygone dans le plan de la normale moyenne).
- Les pièces se recoupent éventuellement avec le reste de l'objet (autres faces proches d'une arête : la marge ne tient compte que de la face courante) ; elles ne sont pas soudées à l'objet, donc un booléen ultérieur peut les refuser (cf. ADR-0016).
- Sélection multiple de faces = futur chantier de l'éditeur ; `scatter` accepte déjà une liste de faces.

## ADR-0018 — Vaisseau v1 : coque loftée par sections, symétrie G/D par construction

- **Date** : 2026-11-12
- **Statut** : Accepté (aucune dépendance ajoutée)

### Contexte
P3.3 : un blockout de vaisseau aux formes variées, symétrique gauche/droite. Les détails (panneaux, lumières, moteurs fins) viennent en P3.4, les styles en P3.5.

### Décision
- **Nouveau générateur `ship`** (13 paramètres, schéma du framework d'ADR-0016, donc UI, verrous et « Relancer » sans code d'interface). Repère : nez vers `+Z`, haut `+Y`, centré sur la longueur.
- **Coque = loft** (`ship_hull.rs`) : 4 à 12 sections octogonales (rectangle chanfreiné) de `Z` croissant, quadrilatères entre anneaux consécutifs, deux bouchons. L'enveloppe (largeur/hauteur relatives le long de la coque) vient d'une **famille de silhouettes** : flèche, coin, brique, marteau, cigare ; « nez émoussé » impose une taille minimale au bout. Chaque section tire dans son **propre sous-flux** (`fork("section", i)`) : la section `i` ne dépend pas du nombre de sections.
- **Symétrie par construction, pas par test** : un anneau est écrit avec `+x` et `-x` du *même* nombre (symétrie exacte, bit à bit) ; tout élément hors axe (ailes, moteurs) est ajouté **en paire** — la pièce et son image par `scale(-1, 1, 1)` (`MeshBuilder::push` inverse l'orientation des faces d'un miroir). Un nombre impair de moteurs met le dernier sur l'axe.
- **Ajouts** (`ship_parts.rs`) : ailes (droites / en flèche / delta : trapèze extrudé, racine enfoncée dans la coque, envergure réglable), 1 à 6 moteurs (corps + tuyère) en ligne à l'arrière, passerelle (bloc enfoncé d'un quart de sa hauteur dans le dessus, sur la section réellement interpolée pour ne pas flotter).
- Comme le pylône : des **coques séparées non soudées** (ADR-0016) — un booléen ensuite peut échouer.

### Conséquences
- Les ailes sont plates (pas de dièdre, pas d'effilement en épaisseur) et le profil de coque est limité à cinq familles ; le reste viendra avec P3.4/P3.5.
- La symétrie est testée (distance miroir < 1e-9) sur toutes les combinaisons coque × ailes × moteurs et sur 150 tirages de « Relancer ».
- Changer l'algorithme d'une silhouette change ce que produit une recette existante (pas de version de générateur, comme pour le pylône).

## ADR-0019 — Vaisseau v2 : détails sur la coque et faces étiquetées → matériaux

- **Date** : 2026-11-12
- **Statut** : Accepté (aucune dépendance ajoutée)

### Contexte
P3.4 : « rendu convaincant en un clic ». Des lumières et des hublots n'ont de sens que s'ils sont **émissifs**, or un générateur ne rend qu'un maillage et les matériaux vivent dans la scène (par objet et par face de base, ADR-0015).

### Décision
- **Détails** (`ship_details.rs`) construits sur les quads de la coque : panneaux en relief (boîte posée sur un quad rétréci, haut et côtés), rangées de hublots sur les flancs, 0–4 antennes sur l'axe avec balise, feux de navigation (rouge à bâbord = `+X`, vert à tribord) au bout d'aile ou au point le plus large, bande de verrière sur la passerelle, anneau et disque de lueur sur chaque moteur. Hors axe = paire miroir (`push_pair_as`) ; sur l'axe = symétrie exacte. Quatre paramètres ajoutés **en fin de schéma** (`panels`, `windows`, `antennas`, `lights`) : les recettes existantes reçoivent leurs défauts et la coque ne bouge pas (sous-flux nommés propres à chaque détail ; test).
- **`Surface`** (`space3d-gen`) : étiquette de chaque face (`Hull`, `Trim`, `Window`, `Port`, `Starboard`, `Glow`, `Beacon`). `Generator::generate` renvoie `Generated { mesh, surfaces }` (`MeshBuilder::push_as` / `build_surfaces`, le pylône reste tout `Hull`) ; `Recipe::generate()` garde sa signature, `generate_surfaces()` rend les étiquettes. Le crate ne connaît toujours ni scène ni matériau.
- **Matériaux** (`space3d-core::surface_style`) : `generate_mesh` rend un `GeneratedMesh` (maillage + étiquettes + noms fournis par l'UI, donc traduits) ; `AddNode` et `SetGenerated` **cherchent chaque matériau par nom** dans la bibliothèque et créent les manquants avec un aspect par défaut (hublots ambrés, feux, lueur bleue…). Coque → matériau de l'objet (sauf si l'utilisateur en a mis un), autres surfaces → surcharges de face. Tout dans **le même pas d'annulation** ; l'annulation retire les matériaux créés, le rétablissement leur rend les mêmes ids. Un maillage sans étiquette (pylône, `From<SharedMesh>`) ne crée rien.

### Conséquences
- Une retouche faite par l'utilisateur à un de ces matériaux (autre couleur de lueur) **survit** à « Relancer » tant que le nom est inchangé ; renommé, un nouveau est recréé.
- Les matériaux sont partagés entre vaisseaux d'une même scène (modifier la lueur change tous les moteurs).
- Le coût est d'une recherche par nom par surface (≤ 7) ; aucun changement du format projet (v5 : matériaux et faces y sont déjà).
- Les panneaux sont des boîtes posées, pas des rainures : pas de booléen, donc pas de risque d'échec, mais un relief simple.

## ADR-0020 — Presets de style : des données, appliquées aux paramètres

- **Date** : 2026-11-13
- **Statut** : Accepté (aucune dépendance ajoutée)

### Contexte
P3.5 : quatre styles de vaisseau reconnaissables (militaire, cargo, élégant/rétro, alien), en un clic, sans casser seed, verrous ni « Relancer » (ADR-0016).

### Décision
- **Un preset = des données** (`preset.rs`) : `Preset { id, generator, valeurs }`. Il nomme **tous** les paramètres de son générateur, donc le résultat ne dépend pas de l'état précédent. Aucun nouveau champ dans `Recipe` ni dans le format projet : un preset appliqué n'est qu'un jeu de paramètres, on ne « reste » pas dans un style (changer un curseur ne le détache de rien).
- **`Recipe::with_preset(id)`** : garde la graine, **respecte les verrous** (comme « Relancer »), revalide la recette ; erreur `GenError::Recipe` si le preset ou le générateur est inconnu. La fonction est pure : l'UI envoie le résultat dans le même `SetGenerator` que les autres modifications → **un pas d'annulation**.
- **Caractères** : *militaire* = coque coin, ailes droites, panneaux maximaux, 3 antennes, peu de hublots ; *cargo* = brique longue et haute, sans ailes, 4 gros moteurs ; *élégant/rétro* = cigare lisse (irrégularité 0), ailes en flèche, hublots nombreux, pas de passerelle ; *alien* = marteau très chanfreiné et irrégulier, sans panneaux, hublots ni feux.
- **UI** : une rangée de boutons « Style » (un par preset du générateur courant, rien pour le pylône) ; noms par convention `gen-preset-<générateur>-<id>` (FR/EN, testés).

### Conséquences
- « Relancer » après un preset tire **tous** les paramètres non verrouillés : le style est perdu sauf si l'utilisateur verrouille (ex. la coque). Un « Relancer dans le style » (plages par style) est noté en suite possible.
- Les valeurs sont choisies à l'œil ; changer un preset ne casse aucun fichier (les projets stockent les paramètres, pas le preset).

## ADR-0021 — Bâtiments : un générateur, quatre types, parties fermées séparées

- **Date** : 2026-11-13
- **Statut** : Accepté (aucune dépendance ajoutée)

### Contexte
P3.6 : tours, arches, ponts et blocs modulaires. Ils doivent rester déterministes par graine, utiliser le panneau auto-construit (ADR-0016) et les étiquettes `Surface` (ADR-0019), et préparer P3.7 (ville par instanciation : un bâtiment = un modèle à instancier).

### Décision
- **Un seul générateur `building`**, un paramètre `kind` (tour / arche / pont / blocs) plutôt que quatre générateurs : un seul menu, un seul schéma, « Relancer » peut changer de type (verrouillable). Largeur, hauteur, effilement, irrégularité, bandeaux, fenêtres et balises sont partagés ; **`modules`** compte l'unité répétée (étages de la tour, arches de l'arcade, travées du pont, blocs par côté de la grille). Un paramètre sans effet sur un type est toléré (comme les ailes « aucune » du vaisseau).
- **Repère** : sol à `y = 0`, centré sur l'origine, `+Y` en haut ; la hauteur demandée est la hauteur réelle (testée pour les 4 types).
- **Parties fermées séparées** (`MeshBuilder`, comme le vaisseau) : étages, piles, fenêtres, bandeaux sont des coques distinctes, non soudées. L'arche est un anneau demi-elliptique construit à partir de **deux ellipses** (intérieure / extérieure) et non d'un décalage de normales : il ne se replie jamais, même très aplati.
- **Fenêtres** : grille par face verticale, chaque cellule allumée avec la probabilité `windows`, rez-de-chaussée sombre. **Budget global de 2 400 fenêtres** réparti entre les faces (la grille grossit au lieu de s'étendre) : un bâtiment de 40 × 120 × 8 modules reste à ≈ 15 000 faces de fenêtres. Un sous-flux aléatoire par face, par étage, par bloc, par pile.
- **Étiquettes** : `Window` (fenêtres, lampes du pont), `Trim` (bandeaux, corniches, rambardes, passerelles, mâts), `Beacon` (pointe de flèche, clé de voûte, bout de pile, antennes) ; aucune nouvelle `Surface`, aucun changement de `core`/`ui`.
- **Pas de presets** pour l'instant (le sélecteur de type en tient lieu).

### Conséquences
- Les ponts n'ont pas de câbles ni de pylônes, les blocs sont des boîtes ; ces raffinements (tours à couronnement, ponts suspendus, blocs en L) sont des pistes pour plus tard.
- Pour P3.7, un bâtiment complet pèse de quelques centaines à ≈ 20 000 faces : l'instanciation devra partager le maillage entre copies.


## ADR-0022 — Ville : un plan en données, instanciation GPU, LOD et culling côté CPU

- **Date** : 2026-11-13
- **Statut** : Accepté (aucune dépendance ajoutée en production ; `space3d-gen` et `png`, déjà vérifiée, en dev-dépendances de `space3d-render`)

### Contexte
P3.7 : « ville par instanciation + LOD, 100k+ instances fluides ». Un bâtiment pèse de quelques centaines à ≈ 20 000 faces (ADR-0021) : 100 000 copies en objets séparés (un emplacement uniforme + un draw chacun) ou en maillage fusionné sont hors de portée. Le modèle de scène (nœud, format projet, menu Ajouter) est traité à part, en P3.7b.

### Décision
- **Le plan est de la donnée, pas de la géométrie** (`space3d-gen::city_layout`) : une grille de blocs séparés par des rues, `lots × lots` parcelles par bloc ; chaque bâtiment est un `Placement` (position `x`/`z`, quart de tour, échelle **relative au prototype**, indice de variante). Profil « centre-ville » lisse (hauteurs fortes au centre, basses au bord) avec bruit ; les bâtiments hauts préfèrent les variantes hautes. **Déterministe** : un flux aléatoire `fork("block", n)` par bloc, donc un bloc ne dépend pas du nombre de blocs. Garde-fou : 1 000 000 de parcelles (≈ 56 Mo). `CityParams` est sérialisable : le projet stockera les paramètres + la graine, jamais les 100 000 positions.
- **Instanciation** (`space3d-render::InstanceBatch`) : un lot = des niveaux de détail (maillages déjà téléversés) + une liste d'`Instance` (position f64, rotation, échelle). Une instance = **48 octets** (3 lignes `vec4` de la matrice modèle, **relative à la caméra** calculée en f64 sur le CPU) dans un tampon de sommets à pas « instance » ; un seul tampon grandit à la demande. Le shader `vs_instanced` calcule la matrice des normales par la matrice des cofacteurs (échelles non uniformes correctes). Les matériaux et tables de faces restent ceux du bloc objet (un emplacement par niveau et par lot).
- **LOD par taille à l'écran**, choisi **sur le CPU** à chaque image : après un test de frustum (sphère englobante du premier maillage), le diamètre en pixels (`2 r · (H / 2 tan(fov/2)) / z`) range l'instance dans le premier niveau dont `min_pixels` est atteint ; en dessous, la **boîte englobante** (12 triangles, créée automatiquement au téléversement) tant que `box_pixels` est atteint, sinon rien. Les niveaux et seuils sont fournis par l'appelant (pour les bâtiments : complet → sans fenêtres → boîte).
- **Pourquoi le CPU** : ≈ 100 000 instances coûtent quelques millisecondes en Rust, sans pipeline de calcul, sans indirect draw ni dépendance à des capacités GPU optionnelles (llvmpipe, vieux GPU Windows) ; la boucle est simple à tester (`View::pixel_size`). Le culling/LOD sur GPU (compute + `draw_indirect`) reste possible plus tard si le CPU devient le goulot (millions d'instances).
- `render_instanced` renvoie des **statistiques** (instances vues / hors champ / trop petites / par niveau, triangles), utilisées par les tests et plus tard par l'UI.

### Mesures (110 000 bâtiments, 6 variantes × 3 niveaux, fenêtre 128 × 96)
- **AMD Radeon 890M (RADV)** : 2,7 à 3,7 ms par image selon la distance (≈ 250 000 à 1,6 M de triangles) ; **llvmpipe** (logiciel) : 25 à 40 ms.
- Banc reproductible : `SPACE3D_TEST_GPU=hardware cargo test -p space3d-render --test city city_frame_times -- --ignored --nocapture`.

### Conséquences
- Pas d'ombre, de sélection ni de contour pour les instances ; pas de picking (une instance = un lot, pas un nœud).
- Le LOD « boîte » perd les matériaux par face (un seul matériau) ; le LOD intermédiaire est un maillage généré sans fenêtres.
- Le seuil en pixels dépend de la hauteur de la fenêtre : l'appelant règle `min_pixels` pour une fenêtre normale (≈ 1 000 px).
- Les instances n'ont pas encore de tampon persistant : tout est reconstruit chaque image (suffisant jusqu'à ≈ 10⁵–10⁶).


## ADR-0023 — Nœud « Ville » : une recette `city` dont le maillage est le sol, bâtiments instanciés dans le viewport

- **Date** : 2026-11-13
- **Statut** : Accepté (aucune dépendance ajoutée ; `space3d-app` dépend maintenant de `space3d-gen` et de `glam`, crates internes / déjà vérifiées)

### Contexte
P3.7 a livré le moteur (plan de ville + rendu instancié, ADR-0022) mais rien dans la scène. P3.7b doit permettre « Ajouter → Ville », un projet qui se sauvegarde et se recharge (paramètres + graine, jamais 100 000 positions), un panneau FR/EN et un viewport fluide.

### Décision
- **La ville est un générateur comme les autres** (`city`, dans `generators()`), donc recette (`Recipe`), graine, verrous, re-roll, panneau Générateur **construit depuis le schéma**, annulation et textes `gen-city-*` sans nouveau widget ni nouvelle commande. Son **maillage est le sol** : une dalle sous la ville (6 faces, quelle que soit la taille) qui sert de support à la sélection, au gizmo, au surlignage et à la sauvegarde. Modifier le maillage à la main détache la recette (comportement général) : le sol reste, les bâtiments disparaissent.
- **Les bâtiments ne sont pas dans le maillage** : `space3d_gen::city_model(&recipe)` construit les prototypes (`CityVariant` : niveau complet avec fenêtres / bandeaux / balises étiquetés, niveau « nu » de même silhouette) et les `Placement`s. Le prototype `i` a sa propre hauteur (de `min_height` à `max_height`, plafonnée à 120 comme le générateur de bâtiments), et l'échelle verticale de chaque placement est recalculée par rapport à elle, pour que les fenêtres gardent leurs proportions. Schéma : `blocks` (1–250), `lots` (1–4), `variants` (1–16), `lot_size`, `street_width`, `min_height`, `max_height`, `vacancy` ; 250 × 250 × 4 × 4 = 10⁶ parcelles = le garde-fou de P3.7, donc **toute combinaison du schéma est valide** (une relance tire chaque paramètre indépendamment ; les deux hauteurs peuvent se croiser, la plus basse est le minimum). La largeur du prototype (0,76 × la parcelle) est dérivée, pas exposée.
- **Matériaux** : `Generator::extra_surfaces()` demande les matériaux de surfaces qu'aucune face du sol ne porte (Hull, Trim, Window, Beacon) ; ils sont créés **par nom** dans la même étape d'annulation, comme pour les vaisseaux. Le lien surface → matériau est désormais **conservé sur le nœud** (`Node::surface_materials`) : le viewport ne cherche pas les matériaux par leur nom (renommer un matériau ou changer de langue ne doit pas casser une ville).
- **Format projet v6** : nouvelle recette `city` (illisible pour une v5 : « générateur inconnu ») + champ optionnel `surface_materials` (`[["window", 3], …]`, refusé si surface ou matériau inconnu, ou sans générateur). Migration 5 → 6 sans changement de structure. Un fichier de ville fait ≈ 5 Ko.
- **Viewport (`space3d-app::city`)** : un `CityLayer` garde, par nœud, le modèle construit **hors du fil d'interface** (`std::thread`, résultat par canal ; remplacer le récepteur abandonne le calcul en cours), téléversé une fois (clés de maillage dans un espace à part `≥ 2⁶²`) ; la scène précédente reste affichée pendant le calcul (pas de clignotement) ; seule la matrice du nœud recalcule les instances (déplacement au gizmo, ≈ 10 ms pour 10⁵). Seuils de LOD en **fraction de la hauteur de la fenêtre** (complet ≥ 18 %, nu ≥ 3 %, boîte ≥ 1,5 px) donc indépendants de la résolution. Une ville vue pour la première fois cadre la caméra de l'extérieur (sinon 1 500 unités de large resteraient hors du champ par défaut).
- Le calcul coûte ≈ 25 ms pour 97 000 bâtiments (6 prototypes × 2 niveaux, mode `dev` optimisé) : le fil séparé protège surtout les très grandes villes (≈ 10⁶).

### Conséquences
- Pas de sélection ni de contour des bâtiments (un clic sélectionne la ville par son sol), pas d'ombres ; le niveau « nu » et la boîte perdent les fenêtres éclairées (une ville lointaine est sombre).
- Pas encore de progression ni d'annulation explicite du calcul (le dernier changement gagne ; les anciens calculs se terminent en tâche de fond).
- Le tampon d'instances est toujours reconstruit à chaque image (ADR-0022).


## ADR-0024 — Robots : un générateur `robot`, trois types, bibliothèque de pièces

- **Date** : 2026-11-13
- **Statut** : Accepté (aucune dépendance ajoutée ; aucun changement de `core`/`ui`/format projet)

### Contexte
P3.8 : humanoïde, mécha et drone « depuis une bibliothèque de pièces », déterministes par graine, avec le panneau auto-construit (ADR-0016) et les étiquettes `Surface` (ADR-0019) pour que « Ajouter → Robot » sorte avec des yeux et des feux éclairés.

### Décision
- **Un seul générateur `robot`** (comme `building`, ADR-0021) : paramètre `kind` (humanoïde / mécha / drone), `height`, `bulk`, `head` (dôme / boîte / visière / cyclope), `hands` (poings / pinces / canons), `limbs`, `armor`, `details`, `asymmetry`, `lights`. Pas de nouveau widget : le menu, le panneau, le re-roll et les verrous viennent du schéma ; textes `gen-robot-*` FR/EN.
- **Bibliothèque de pièces** (`robot_parts`) : tige effilée (`rod`, cylindre à rayons bas/haut), boule, bloc, jambe (`leg` : hanche → genou → cheville + pied), bras, main (3 types), tête (4 types, hauteur exacte), propulseur. Chaque pièce est une coque fermée poussée dans un `MeshBuilder` ; les constructeurs de corps ne décident que de leur emplacement. Humanoïde et mécha partagent **un seul constructeur** (`biped`) piloté par un `Profile` (proportions en fractions de la hauteur) ; le drone a le sien.
- **Couronne de membres** : `ring(n)` donne `n` directions horizontales **symétriques gauche/droite pour tout `n`** ; elle sert aux jambes du mécha (2 = bipède, 3 à 6 = araignée), aux bras de rotor et aux patins du drone. `limbs` n'a d'effet que sur le mécha (2–6) et le drone (≥ 3) ; l'humanoïde l'ignore.
- **Repère** : sol à `y = 0`, centré, face à `+Z`, `+Y` en haut. La hauteur demandée est la hauteur réelle (tête = reste au-dessus du cou ; le corps du drone culmine à `H`), **sauf** l'antenne ajoutée par `details`.
- **Symétrie** : les pièces hors axe sont construites des deux côtés à partir des **mêmes valeurs aléatoires** ; le robot est donc symétrique à 1e-9 près tant que `asymmetry = 0`. `asymmetry` donne au bras droit une chance d'avoir une autre main et grossit son épaulière.
- **Variété** : les proportions varient un peu avec la graine (largeur ±8 %, hauteur des hanches ±3 %) ; sous-flux nommés (`proportions`, `armor`, `details`, `asymmetry`, `panel`) pour qu'un réglage ne bouge pas les autres.
- **Surfaces** : `Glow` (yeux, canons, propulseurs, ventre du drone), `Window` (cockpit du mécha), `Beacon` (voyant de torse, antenne), `Port`/`Starboard` (feux du drone), `Trim` (articulations, plaques). `lights = false` retire tout ce qui émet (les yeux deviennent des pièces sombres).
- **Pas de presets de style** (non demandés par la phase ; le type + tête + mains jouent ce rôle).

### Conséquences
- Un fichier projet avec un robot ne se relit que dans une version qui connaît `robot` (« générateur inconnu » sinon), comme pour le vaisseau ou le bâtiment : pas de nouvelle version de format.
- Robots faits de boîtes et de tiges à 8 pans : lisibles mais anguleux ; pas de squelette, de pose ni d'animation (hors périmètre) ; parties non soudées.
- `sin`/`cos` de la couronne et des primitives : égalité binaire entre OS non vérifiée (comme l'arche de P3.6).

## ADR-0025 — Le monde : étoiles + nébuleuse procédurales, ciel qui éclaire la scène

- **Date** : 2026-11-13
- **Statut** : Accepté (aucune dépendance externe ajoutée ; format projet v7)

### Contexte
P4.1 : un fond spatial (champ d'étoiles + nébuleuse) dont la palette, la graine, la densité et la lueur sont éditables, et qui « sert d'éclairage ».

### Décision
- **`WorldParams` (crate `space3d-spacekit`)** : données seules (graine, densité / éclat des étoiles, quantité / taille / lueur de la nébuleuse, palette de 3 couleurs linéaires, intensité de l'éclairage), `validate()` (bornes + finitude), `reroll()` (nouvelle graine **et** palette, déterministe). La scène en possède **un** (`Scene::world`), modifié par la commande annulable `SetWorld` (un glissement = un pas, comme les matériaux : `PreviewWorld` en direct, `SetWorld` au relâchement).
- **Ciel = shader plein écran** (`shaders/sky.wgsl`) dessiné en premier, sans profondeur : bruit de valeur à hachage **entier** (`u32`, portable), fbm 5 octaves, déformation de domaine, mélange de la palette ; deux couches d'étoiles (cellules 3D coupées par la sphère unité, une étoile poussée sur la sphère par cellule, rayon constant en pixels via les dérivées).
- **Éclairage** : la nébuleuse a une **implémentation de référence CPU** (`nebula_color`, miroir du shader) ; `lighting()` l'échantillonne en 96 directions fixes (spirale de Fibonacci) → ambiance haut / bas (moyennes d'hémisphère) + lumière principale qui penche (≤ 60 %) vers la zone la plus lumineuse et prend sa teinte. Sans nébuleuse, l'éclairage d'avant est conservé à l'identique. Le moteur temps réel le lit via `Globals` (le shader de maillage n'a plus de constantes de lumière). Les étoiles n'éclairent pas (trop petites). Un test compare l'image GPU au calcul CPU (< 8/255).
- **Format projet v7** : `scene.world` (tous les champs ont un défaut ; absent = monde par défaut ; valeurs hors bornes refusées au chargement). Migration 6 → 7 sans transformation.
- **`space3d-render` dépend de `space3d-spacekit`** (cœur sans UI : autorisé) ; `space3d-core` aussi (le monde est une donnée de scène). `ViewportRenderer::set_world` ignore un monde invalide (le précédent reste).
- **UI** : section « Monde » du panneau Propriétés (seule quand rien n'est sélectionné, repliée sous l'objet sinon).

### Conséquences
- Tout projet ouvert montre désormais le ciel par défaut (étoiles + nébuleuse bleu / violet / orange) et une lumière légèrement teintée ; régler densité et nébuleuse à 0 donne l'ancien fond uni.
- Le CPU et le GPU ne sont égaux qu'à l'arrondi flottant près (FMA) ; le fond est en 8 bits sRGB, sans HDR ni mappage de tons (les étoiles très brillantes saturent).
- Le ciel est dessiné par le temps réel seulement : le path tracer (Step 6) devra le réutiliser comme environnement (il a déjà `nebula_color` côté CPU).
- Les étoiles proches d'un bord de cellule sont écartées (marge 12 %) pour ne pas être coupées : un zoom très large peut en faire apparaître / disparaître quelques-unes.



## ADR-0026 — Planètes : une sphère dessinée par un shader procédural

- **Date** : 2026-11-13
- **Statut** : Accepté (aucune dépendance externe ajoutée ; format projet v8)

### Contexte
P4.2 : des planètes terrestres, gazeuses et glacées, éditables, qui devront ensuite recevoir atmosphère et nuages (P4.3), anneaux et lunes (P4.4), et se voir de très loin comme de très près (P4.7).

### Décision
- **Une planète est une fonction de la direction** depuis son centre : `planet_surface(&PlanetParams, dir) → { albedo, roughness, height }`, dans `space3d-spacekit` (référence CPU) et `shaders/planet.wgsl` (miroir GPU). Pas de maillage de terrain : la résolution ne dépend pas du nombre de faces et le relief est rendu par **perturbation de normale** (différences finies sur la hauteur), pas par déplacement de géométrie. Le bruit (valeur 3D à hachage entier, fbm 5 octaves) est celui du ciel, extrait dans `shaders/noise.wgsl` (partagé) ; `sky.rs` l'expose à `planet.rs`.
- **Trois types** (`PlanetKind`), mêmes réglages : `scale` (taille des détails), `relief`, `coverage`, `caps`, trois couleurs, graine. Leur sens dépend du type — terrestre : océans / hauteur / calottes, couleurs océan-plaine-sommet ; gazeuse : tempêtes / turbulence des bandes, couleurs bande claire-sombre-tempête ; glace : fissures / relief, couleurs glace-fissure-givre. `PlanetParams::new(kind, seed)` donne l'aspect habituel, `reroll()` une nouvelle graine et les couleurs du type tournées autour de l'axe gris (déterministe).
- **Dans la scène** : un nœud **sphère** (`PrimitiveKind::Sphere`) avec `Node::planet: Option<PlanetParams>`. Sélection, gizmo, contour, hiérarchie, annulation, sauvegarde viennent gratuitement ; le **rayon est l'échelle du nœud**. Une planète neuve a un rayon de 1,5 (cadrage par défaut de la caméra) et pose sur le sol. `AddNode::with_planet` (refus si pas un maillage ou valeur hors bornes), `SetPlanet` (un pas d'annulation ; refus si le nœud n'est pas une planète).
- **Rendu** : `DrawObject::planet` → le renderer ignore le maillage du nœud et dessine **sa propre sphère lisse** (96 × 48, clé réservée `PLANET_MESH`) avec le pipeline `planet` (même disposition que le maillage, entrées `vs_planet` / `fs_planet`). Les paramètres passent dans le bloc objet (5 `vec4` de plus, 224 octets < 256). L'éclairage est le même que celui des maillages (fonction `shade` extraite de `fs_main`) : ciel du monde, Blinn-Phong ; l'océan et la glace sont brillants.
- **Format v8** : champ optionnel `planet` du nœud (`kind` + réglages, tous optionnels sauf le type ; refusé si le type est inconnu, une valeur hors bornes ou le nœud n'est pas une sphère). Un fichier v7 est lu tel quel.
- **UI** : Ajouter → **Planètes** (3 entrées) ; section « Planète » du panneau Propriétés (type, graine + Relancer, 3 réglages + calottes pour le terrestre, 3 couleurs) avec **aperçu en direct** (`PreviewPlanet`) puis un seul `SetPlanet` au relâchement ; sur une planète, les outils de maillage (matériaux, modificateurs, greebles, booléen) sont masqués. Changer de type garde la graine et rétablit les couleurs du type.

### Conséquences
- Le relief n'altère pas la silhouette (c'est une sphère parfaite) ; les montagnes ne se voient qu'à l'éclairage rasant. Un relief géométrique viendra, si besoin, avec les grandes échelles (P4.7).
- Les sommets de la sphère de planète sont envoyés avec la direction en variable (pas de dérivées) : le motif est net à toute distance, mais pas filtré (scintillement possible quand une planète est très lointaine et très détaillée ; `scale` bas l'atténue).
- Une planète n'utilise pas les matériaux de la scène (pas de `material`, pas de face peinte) ; modifier son maillage à la main (gizmo en mode Face) est possible mais invisible tant que c'est une planète.
- Atmosphère, nuages, lumières de ville, anneaux et lunes ne sont pas là (P4.3 / P4.4) ; la planète ne projette ni ne reçoit d'ombre.
- Le path tracer (Step 6) devra utiliser `planet_surface` comme texture procédurale ; l'égalité CPU / GPU est à l'arrondi flottant près (testée < 6/255 pour la gazeuse).


## ADR-0027 — Atmosphères, nuages et lumières de ville des planètes

- **Date** : 2026-11-13
- **Statut** : Accepté (aucune dépendance externe ajoutée ; format projet v9)

### Contexte
P4.3 : donner aux planètes de P4.2 un halo atmosphérique correct, des nuages et des villes éclairées côté nuit, sans maillage de plus ni texture.

### Décision
- **Paramètres** dans `PlanetParams` : `atmosphere` (épaisseur / densité, 0 = aucune), `atmosphere_color`, `clouds` (couverture, ignorée par la géante gazeuse dont les bandes sont déjà des nuages), `city_lights` (terrestre seulement). Valeurs d'une planète neuve selon le type (`PlanetKind::base_atmosphere`) ; `reroll` ne les touche pas.
- **Nuages** : fonction de la direction comme la surface — `cloud_density` (référence CPU, `space3d-spacekit/src/atmosphere.rs`) et son miroir WGSL dans `planet.wgsl` : fbm déformé par un fbm plus lent, seuil lié à `clouds`. Dans `fs_planet` : nuage blanc éclairé (normale lisse) mélangé sur le sol, **ombre portée** du nuage sur le sol (même fonction échantillonnée un peu vers la lumière, 55 % d'assombrissement), villes masquées par les nuages.
- **Villes** : `PlanetSurface::city` (0..1, déjà multiplié par `city_lights`) = terre ferme × hors calottes × basses terres × taches (fbm) × grain fin. Le shader l'allume seulement côté nuit (`smoothstep` sur `n·L` de la normale lisse), teinte chaude, jamais sous un nuage.
- **Halo** : pipeline `atmosphere` (`shaders/atmosphere.wgsl`) sur une **coquille** = la sphère de la planète mise à l'échelle `atmosphere_shell(a) = 1,04 + 0,16·a` (échelle faite dans le vertex shader, pas de matrice de plus). Le fragment ne se sert de la géométrie que comme masque : il lance le rayon de la caméra contre la coquille et le globe (analytique), puis l'intègre en 14 pas — densité `exp(-5·alt)·(1-alt)`, diffusion simple de la lumière principale du monde (phase ≈ Rayleigh, face éclairée jusqu'un peu après le terminateur, rougeoiement au terminateur), transmittance. Sortie en **alpha prémultiplié** (couleur = lumière diffusée, alpha = 1 − transmittance) ; test de profondeur contre la scène sans écriture ; dessiné après les objets opaques, avant la grille.
- **Bloc objet** : 224 → 256 octets (`planet2` = nuages / atmosphère / villes / rayon de coquille, `atmo` = couleur), toujours ≤ au pas d'alignement des uniformes dynamiques.
- **Format v9** : champs optionnels `atmosphere`, `atmosphere_color`, `clouds`, `city_lights` du `planet`. **Migration 8 → 9** : une planète enregistrée avant reçoit 0 pour les trois réglages (elle garde l'aspect qu'elle avait) ; un champ absent d'un fichier v9 vaut la valeur habituelle du type. `project.rs` : migrations déplacées dans `project/migrations.rs`.
- **UI** : dans la section « Planète » — Atmosphère, couleur de l'atmosphère, Nuages (sauf gazeuse), Lumières des villes (terrestre) ; même aperçu en direct et un seul `SetPlanet` au relâchement.

### Conséquences
- Le halo n'est dessiné que **vue de l'extérieur** de la coquille (faces avant) : caméra dans l'atmosphère = pas de halo (à traiter avec les grandes échelles, P4.7). Pas de diffusion multiple ni d'ombre de la planète sur son propre halo (le terminateur est un dégradé), pas de halo sur les nuages ni de nuages qui dépassent de la silhouette.
- Les nuages sont peints sur la surface (pas de parallaxe, pas de silhouette) ; la lumière des villes ne passe pas dans le path tracer avant le Step 6 (il devra réutiliser `planet_surface`, `cloud_density` et la même loi de halo).
- Coût : jusqu'à 3 fbm de plus par pixel de planète (nuage, ombre) + 14 pas de halo ; non mesuré sur GPU lent.

## ADR-0028 — Anneaux et lunes

- **Date** : 2026-11-13
- **Statut** : Accepté (aucune dépendance externe ajoutée ; format projet v10)

### Contexte
P4.4 : des anneaux type Saturne **avec ombres** (dans les deux sens) et des lunes, sans maillage de plus ni texture, en gardant la règle « référence CPU + miroir WGSL ».

### Décision
- **Anneaux = propriétés de la planète** (`PlanetParams` : `ring` opacité 0..1 — 0 = aucun —, `ring_inner`, `ring_outer` en rayons de planète, `ring_color`). Ils sont dans le plan équatorial du nœud : on les incline en tournant la planète. Bornes : 1,1 ≤ intérieur ≤ 3, 1,2 ≤ extérieur ≤ 5, largeur ≥ 0,1.
- **Densité** : `ring_density(planet, r)` (`space3d-spacekit/src/ring.rs`, miroir `shaders/ring.wgsl`) — fonction du seul rayon : bandes fines (bruit de valeur, 16 cellules sur la largeur) × ondes larges (5) × bords adoucis × **division** type Cassini à une place tirée de la graine. Basses fréquences voulues : à 40 cellules le motif était sous-pixel (scintillement, et comparaison CPU/GPU impossible).
- **Dessin** : pipeline `ring`, un quad de 6 sommets **généré dans le vertex shader** (aucun tampon), dans le plan `y = 0` de la planète, mélange alpha classique, test de profondeur sans écriture (la planète cache la partie arrière). Éclairage des deux faces : lumière diffuse en `0,15 + 0,85·√|n·l|`, face non éclairée seulement translucide (`0,4·(1 − α)`). Dessiné après les objets opaques, avant les halos.
- **Ombres** : la **planète sur l'anneau** = test analytique rayon (point → lumière) / sphère unité, bord adouci (`planet_shadow_on_ring`) ; l'**anneau sur la planète** = intersection du rayon (surface → lumière) avec le plan de l'anneau, densité au point touché, seulement côté éclairé (`ring_shadow_on_planet`), 85 % d'assombrissement maximum sur sol et nuages (pas sur les lumières de ville). Tout se calcule dans l'espace de la planète (direction de la lumière ramenée par la transposée de la partie linéaire du modèle).
- **Lune** : nouveau `PlanetKind::Moon` (code shader 4) — cratères de deux tailles sur une **grille 3D jitterée** de la direction (les 8 cellules autour du pixel suffisent : rayon < ½ cellule, 2 hachages entiers par cellule → mêmes cratères sur toutes les plateformes), plaines sombres (fbm, réglage `coverage`), bords de cratère clairs. Sans air par défaut (`atmosphere` 0) ; `PlanetKind::has_clouds` (terrestre, glace) remplace `has_ground` pour les nuages. Une lune est donc un nœud planète comme les autres (Ajouter → Planètes → Lune, rayon = échelle du nœud) ; pas de lien d'orbite.
- **Bloc objet** : 256 → 288 octets (`ring0` = opacité / bords, `ring1` = couleur).
- **Format v10** : champs optionnels `ring`, `ring_inner`, `ring_outer`, `ring_color` ; type `moon`. Migration 9 → 10 sans changement (un champ absent = pas d'anneau) ; la version change parce qu'un build v9 ne sait pas lire une lune.
- **UI** : section « Planète » — Anneaux (opacité) ; une fois > 0 : bords intérieur / extérieur (l'extérieur est repoussé si on dépasse) et couleur ; libellés Lune (profondeur des cratères, plaines sombres).

### Conséquences
- Les anneaux ne sont pas triés entre eux ni avec les halos (alpha non commutatif) : deux planètes à anneaux qui se recouvrent à l'écran peuvent se mélanger dans le mauvais ordre ; le halo se dessine par-dessus un anneau proche.
- Pas d'ombre d'une lune sur sa planète (éclipses) ni de la planète sur ses lunes ; les lunes ne tournent pas autour de la planète (placement à la main).
- Les anneaux n'ont pas d'épaisseur, de particules ni de lumière diffusée à contre-jour ; le path tracer (Step 6) devra réutiliser `ring_density` / les ombres analytiques.
- Le sélecteur / contour ignore les anneaux (la sélection reste la sphère).

## ADR-0029 — Champs d'astéroïdes et ceintures

- **Date** : 2026-11-13
- **Statut** : Accepté (aucune dépendance externe ajoutée ; `space3d-gen → space3d-spacekit` ; format projet inchangé, v10)

### Contexte
P4.5 : des champs / ceintures de dizaines de milliers de rochers, « instanciation fluide ». L'instanciation avec niveaux de détail existe déjà (ADR-0022 / 0023, P3.7) ; le nœud « Ville » montre comment un nœud peut dessiner des milliers de copies sans les stocker dans la scène.

### Décision
- **Un générateur `asteroids`** (comme `city`), donc **aucun changement de format projet** : la recette (graine + paramètres) est déjà sauvegardée, annulable (`SetGenerator`), re-tirable, et le panneau Propriétés se construit seul depuis le schéma (11 paramètres : forme, nombre, rayon, rayon intérieur, épaisseur, plus petits / plus gros rochers, amas, allongement, rugosité, modèles). Menu Générateurs → Champ d'astéroïdes.
- **La logique vit dans `space3d-spacekit`** (données pures, sans dépendre du noyau de maillage) : `FieldParams` / `FieldShape` (**ceinture** = anneau plat entre deux rayons, **nuage** = boule aplatissable), `asteroid_layout` (positions, rotations, échelles, modèle) et `rock_geometry` (icosphère bosselée, 5 niveaux de subdivision). `space3d-gen` n'ajoute que le schéma, le maillage-repère et `asteroid_model` (conversion en `HalfEdgeMesh`, 3 niveaux de détail × N modèles).
- **Déterminisme et indépendance** : le rocher *i* tire ses nombres d'un flux `splitmix(graine ⊕ i·k)` — il ne dépend ni de l'ordre ni du nombre total (ajouter des rochers garde les premiers en place ; test). Les amas = rejet par bruit de valeur (6 essais au plus, le dernier est gardé : boucle bornée). Taille tirée en `u³` entre min et max (beaucoup de petits, peu de gros) ; l'allongement étire deux axes et aplatit le troisième.
- **Niveaux de détail** : 1 280, 320 et 80 triangles, puis la boîte englobante, puis rien (seuils 4 % / 1,2 % / 0,4 % de la hauteur de la vue, boîte dès 1 px). Les sommets d'un niveau grossier sont un **sous-ensemble** de ceux du niveau fin (même direction, même rayon) : les silhouettes concordent et le premier niveau contient les autres (sert au culling). Numérotation des milieux par `BTreeMap` (jamais l'ordre d'un `HashMap`).
- **Maillage-repère** : le nœud porte un petit rocher (de la taille des plus petits) — de quoi sélectionner / déplacer / aligner le nœud ; les rochers ne sont pas dans le maillage.
- **App** : `space3d-app::asteroids::FieldLayer` (jumeau de `CityLayer`) construit `asteroid_model` hors du fil d'interface, envoie les maillages une fois, ne recalcule que les matrices quand le nœud bouge, garde l'ancien champ à l'écran pendant une reconstruction, cadre la caméra à la première apparition. `space3d-ui` expose `SceneField` (recette + matrice + matériau). Clés de maillage : `1 << 61` (villes : `1 << 62`).
- **Plafond** : 250 000 rochers par champ (`MAX_ROCKS`).

### Conséquences
- Un seul matériau pour tous les rochers du champ (celui du nœud) et pas de variation de teinte par instance : le format d'instance (48 octets) n'a que la matrice. À étendre (couleur par instance) si le rendu paraît trop uniforme.
- Le culling est fait sur le CPU à chaque image (boucle sur toutes les instances ; comprise dans les temps mesurés ci-dessous) ; au-delà il faudra un culling GPU / par cellules. Aucun rocher n'est animé (pas de rotation orbitale).
- Les rochers n'ont ni collision ni ombre portée entre eux ni sur la planète ; ils ne sont pas cliquables (seul le repère l'est) — on sélectionne le champ par la hiérarchie.
- Mesure (Radeon 890M / RADV, 1280 × 720, 200 000 rochers) : 3,6 à 8,7 ms par image selon la distance (0,6 à 2,2 millions de triangles) ; llvmpipe : ≈ 250 ms (logiciel, sans intérêt pour la fluidité).

## ADR-0030 — Étoiles et lueurs d'objectif

- **Date** : 2026-11-13
- **Statut** : Accepté (aucune dépendance externe ajoutée ; format projet v11)

### Contexte
P4.6 : des soleils / étoiles et des lueurs d'objectif **réglables**. Le rendu est en 8 bits sRGB (pas de HDR avant le Step 6) et sans passe d'image complète : il faut des lueurs qui tiennent compte de ce qui cache l'étoile, sans lecture GPU → CPU.

### Décision
- **Une étoile est un nœud sphère** (comme la planète, jamais les deux) : `Node::star: Option<StarParams>`, `AddNode::with_star`, commande `SetStar` (un pas d'annulation par modification, refus sans trace si une valeur est hors bornes ou si le nœud n'est pas une étoile). Le rayon est l'échelle du nœud. Menu Ajouter → Étoiles : Soleil, Naine rouge, Géante bleue (des **réglages de départ**, le type n'est pas enregistré).
- **Réglages** (`space3d-spacekit/src/star.rs`) : température 1 500–40 000 K, intensité, granulation, couronne ; lueurs : force globale (0 = aucune lueur dessinée), nombre de fantômes (≤ 8), pointes de diffraction (≤ 4 traits, 2 = croix) et leur longueur, anneau, franges colorées.
- **Couleur** : `star_color(K)` interpole une table de 9 points `(K, rvb linéaire)` en log(K) — rouge-orangé → blanc vers 6 000 K → bleu ; calculée sur le CPU et envoyée au shader (aucun miroir WGSL à garder en phase).
- **Corps** : `fs_star` dans `shaders/star.wgsl`, sur la sphère lisse des planètes (pipeline `star`). Émission = couleur × intensité × granules/taches (fbm) × assombrissement du bord ; au-delà de 1 on **divise par le maximum** (la teinte est conservée : une naine rouge reste rouge) et on n'ajoute qu'un peu de blanc au cœur. Le bloc objet réutilise les emplacements de la planète (`star_block`), sa taille reste 288 octets.
- **Lueurs = deuxième passe** (`flare.rs`) après la passe principale : couleur chargée (pas d'effacement), **pas de tampon de profondeur attaché** — la profondeur de la scène (désormais conservée, `TEXTURE_BINDING`) est liée comme texture (groupe 3) et lue par `textureLoad`. Mélange additif. Un nœud étoile = une instance par élément (0 halo diffus, 1 pointes, 2 anneau, 3… fantômes), un quad de 6 sommets généré dans le vertex shader.
- **Occlusion** : le halo diffus est testé **pixel par pixel** contre la profondeur de la scène (comparée à la profondeur de la face avant de l'étoile, tolérance 0,2 %) ; pointes, anneau et fantômes — qui sont hors de l'étoile à l'écran — sont modulés par la **visibilité** (16 points répartis dans le disque de l'étoile, ≥ 2 px, hors écran = visible). Ils s'éteignent donc quand un objet plus proche cache l'étoile, et pas quand il est derrière.
- **Fantômes** : positions en forme fermée (`flare_ghosts`, référence CPU testée contre l'écran, miroir dans `star.wgsl`) le long de la droite centre de l'écran → étoile (`échelle` négative = de l'autre côté), taille et teinte tirées de la graine ; atténués vers le bord de l'écran et quand l'étoile est au centre.
- **Format v11** : champ optionnel `star` (tous les champs sauf la graine ont la valeur du Soleil par défaut). Migration 10 → 11 sans changement ; la version change parce qu'un build v10 ne sait pas lire une étoile. Une étoile sur un nœud qui n'est pas une sphère, ou qui est aussi une planète, est refusée à la lecture.
- **Interface** : section « Étoile » (graine + relancer, température avec pastille de la couleur de la lumière, intensité, granulation, couronne) puis « Lueurs d'objectif » (force ; les autres réglages n'apparaissent que si > 0, la longueur des pointes que si les pointes sont > 0) ; aperçu en direct, un seul `SetStar` au relâchement.
- **Découpage** : `Target` (textures + liaison de profondeur) sort de `viewport.rs` vers `target.rs` (429 → 413 lignes).

### Conséquences
- **L'étoile n'éclaire pas la scène** : la lumière principale reste celle du monde (ADR-0025). Lier la direction / la couleur de la lumière à une étoile choisie est une suite naturelle (Step 5, éclairage).
- Pas de HDR : les lueurs s'ajoutent à une image déjà écrêtée à 255 ; un cœur saturé n'« éblouit » pas plus fort. Pas de bloom ni de voile sur l'image entière.
- La visibilité est une moyenne sur 16 points : un bord de planète qui passe devant l'étoile fait varier les lueurs par paliers de 1/16.
- Les lueurs sont des motifs procéduraux (disque hexagonal, trait en cos^80, anneau gaussien) — pas de texture de poussière / de rayures de l'objectif.
- Le sélecteur / contour reste la sphère ; le path tracer (Step 6) devra traiter l'étoile comme une source émissive et refaire les lueurs en post-traitement.
- Le halo atmosphérique d'une planète n'est pas teinté par la couleur d'une étoile proche (il suit la lumière du monde).

## ADR-0031 — Grandes échelles : sphères en impostors analytiques

- **Date** : 2026-11-13
- **Statut** : Accepté (aucune dépendance ajoutée ; format projet inchangé, v11)

### Contexte
P4.7 : zoom continu entre un vaisseau (quelques unités) et une planète (milliers à millions d'unités), sans jitter. La base existait déjà : caméra et scène en `f64`, tout ce qui part au GPU est **relatif à la caméra** (`object_bytes` soustrait l'œil en `f64`), projection **reversed-Z à plan lointain infini**, profondeur `Depth32Float`. Mesuré (llvmpipe, scène à 10⁹ de l'origine, rayon 6 000 et 6·10⁶) : la géométrie ordinaire est correcte à toutes les échelles. Ce qui cassait : les **planètes, étoiles et atmosphères dessinées sur un maillage de sphère** — un maillage de 96 × 48 s'affaisse de plusieurs unités sous une sphère de rayon 6 000 (horizon 3 lignes trop bas à 2 unités d'altitude, triangles visibles, vaisseau « sous » le sol), et la coquille d'atmosphère (faces avant seulement) disparaissait dès que la caméra était dans l'air.

### Décision
- **Impostors sphériques** (`shaders/sphere.wgsl`) : planète, étoile et atmosphère ne sont plus des maillages mais **un triangle plein écran** (`vs_sphere`, sans tampon) dont chaque pixel lance son rayon contre la sphère exacte (`pixel_ray`, `sphere_near`). La géométrie ne dépend plus d'aucune tessellation : silhouette, normale, direction de surface (`dir`) et **profondeur** (`frag_depth = proche / profondeur de vue`, reversed-Z) sont exactes à n'importe quelle distance.
- **Précision** : l'**altitude de l'œil** au-dessus de la sphère (`|œil − centre| − rayon`) est calculée en **`f64` côté CPU** (`eye_altitude`, `obj.params.w`). Le shader n'a donc jamais à soustraire deux grands nombres : intersection proche = `alt·(2r + alt) / (b + √disc)` avec `disc = (r − h)(r + h)`, `h = |c × d|`. Le centre relatif à la caméra reste en `f32` : son erreur est angulaire (≤ 10⁻⁷ rad), invisible tant que la sphère fait ≥ 1 pixel.
- **Atmosphère en 2ᵉ passe** (`flare.rs`, avant les lueurs) : elle lit la **profondeur de la scène** (texture, groupe 3) pour **arrêter son rayon** à l'objet le plus proche — un vaisseau dans l'air n'est plus noyé dans la brume — et fonctionne **de l'extérieur comme de l'intérieur** de la coquille (départ du rayon à l'œil ; distances sans annulation : `t0 = q/(b+√d)`, `t1 = −q/(√d − b)` pour `b < 0`). Elle n'écrit pas de profondeur.
- **Maillage conservé pour la sélection** : le contour d'un objet sélectionné et le gizmo utilisent toujours la sphère de `PLANET_MESH` / le maillage du nœud.
- **Tests** (`render/tests/scales.rs`, llvmpipe) : horizon à la ligne analytique (rayon 6 000 à 2 unités, 6 000 à 40, 6·10⁶ à 3·10³ ; planète tournée pour éviter les pôles du maillage), cube à 2 unités du sol jamais recouvert, **image identique à 10⁹ et −2·10⁹ de l'origine** pendant un zoom continu de 1,5 à 10⁶ (24 pas, 3 couples rayon / altitude : 0 pixel de différence), zoom par pas de 2 % sans saut, atmosphère vue de l'intérieur et qui s'arrête à un objet proche. Cœur : positions de 10⁹ et rayons de 6·10⁶ exacts dans le fichier projet.
- **Découpage** : `ObjectSlots` sort de `viewport.rs` vers `slots.rs` (413 → 377 lignes).

### Conséquences
- Le triangle plein écran est dessiné une fois par planète, étoile et atmosphère : coût en remplissage (sortie anticipée sur les pixels hors sphère), non mesuré sur GPU réel au-delà de quelques objets ; un quad englobant serait la suite si besoin.
- La caméra orbite : plan proche = 1 % de la distance à la cible, donc un objet plus proche que cela est coupé ; en zoom extrême sur un vaisseau, une planète géante derrière reste correcte (plan lointain infini).
- Vue de l'intérieur, l'atmosphère s'arrête à l'objet le plus proche de chaque pixel : un objet *dans* la brume reçoit la brume entre lui et l'œil (correct), pas celle qui est derrière lui.
- Le contour de sélection d'une planète reste sur le maillage (facettes visibles à très faible altitude).

## ADR-0032 — Matériaux PBR et bibliothèque de préréglages

- **Date** : 2026-11-13
- **Statut** : Accepté (aucune dépendance ajoutée ; format projet **v12**)

### Contexte
P5.1 : « système PBR + bibliothèque de presets, métal / rugosité / émissif ». ADR-0015 avait posé le socle (couleur, métal, rugosité, émission) avec un ombrage Blinn-Phong : un métal lisse ressemblait à du plastique brillant, et rien ne permettait un vernis de carrosserie. Le path tracer du Step 6 devra lire **le même modèle** : il faut donc le fixer maintenant, côté données.

### Décision
- **Modèle** : métal / rugosité (« metallic-roughness » de glTF) + trois champs : `specular` (réflectance des diélectriques `F0 = 0,08·specular`, 0,5 = 4 %), `clearcoat` (force) et `clearcoat_roughness`. Défauts = l'ancien aspect (4 %, pas de vernis) ; plages `0..1` validées partout (création, édition, fichier).
- **Ombrage** (`mesh_lit.wgsl`, `shade_pbr`) : GGX (D), Smith corrélé (V), Schlick (F) ; diffus de Lambert pondéré par `1 − albédo spéculaire` (conservation d'énergie) ; **reflet du ciel** = dégradé ambiant du monde lu dans la direction du reflet (horizon plus net quand la surface est lisse) × BRDF d'environnement analytique de Karis ; vernis = seconde couche diélectrique (F0 4 %, GGX propre, Kelemen) qui atténue la base d'un facteur `1 − F`. Convention de lumière du ciel conservée (pas de `1/π`, donc `π` sur les lobes spéculaires). `shade()` reste la porte d'entrée des planètes (matériau « nu »).
- **Palette GPU** : entrée de 48 → 64 octets (4 `vec4`), reconstruite à chaque image comme avant.
- **Préréglages** (`space3d-core::material_presets`) : table statique de 24 looks (9 métaux aux réflectances mesurées, 7 peintures dont 3 laques, 3 plastiques / céramiques, 5 lumières), par catégorie, identifiés par un `id` stable ; les noms affichés sont des clés i18n `mat-preset-<id>`. **Choisir un préréglage crée un matériau ordinaire** (nom traduit, assigné, un seul pas d'annulation) : la bibliothèque du projet ne dépend jamais d'une table de l'application, donc changer un préréglage dans une version future ne change aucun projet existant. Une table dans le code (et pas des fichiers `assets/`) car elle est testée (validité, ids uniques, cohérence des catégories) et traduite par clé.
- **Format v12** : trois champs facultatifs par matériau ; migration 11 → 12 = identité, les champs absents prennent les défauts. UI : menu « Préréglages » (sous-menus par catégorie) à côté de « + Nouveau », champs Spéculaire et Vernis (rugosité du vernis seulement si vernis > 0).

### Conséquences
- Pas de HDR ni de tone mapping : les émissifs forts (néon, force 6) s'écrêtent vers des teintes pâles à l'écran. Le bloom / l'exposition viendront avec le workflow émissif (P5.3) ; le champ `emission_strength` est déjà en unités linéaires.
- Le reflet d'un métal lisse est celui du dégradé ambiant, pas du ciel étoilé : pas de reflet de planète ni d'ombre portée (Step 5.4 / 6).
- Pas de transparence, d'anisotropie, de textures ni d'IOR : hors P5.1 (le verre viendra avec le path tracer).
- Les ombrages plats (facettes) des maillages restent : le lissage des normales est un autre sujet.

## ADR-0033 — Coques procédurales : calculées au pixel dans le shader, bloc `hull` du matériau

- **Date** : 2026-11-13
- **Statut** : Accepté (aucune dépendance ajoutée ; format projet **v13**)

### Contexte
P5.2 : « shaders de coque procéduraux (plaques, panel lines, usure, saleté), coque hard-surface en un clic ». Pas de textures dans le projet (ni de dépliage UV propre : les UV sont triplanaires, en unités locales de l'objet) ; il faut un résultat net à toute distance, déterministe, sans coût mémoire.

### Décision
- **Données** : bloc `Hull` du `Material` (`plates`, `plate_size`, `line_width`, `variation`, `wear`, `dirt`, `seed`), validé partout ; **tout à zéro = désactivé** et l'image est identique, bit à bit, à celle sans bloc (testé, ainsi que ses autres champs arbitraires). Une coque est donc « un matériau + un bloc », pas un type de matériau à part : elle se combine avec métal / rugosité / vernis, se préréglage et s'édite comme le reste.
- **Calcul** (`shaders/hull.wgsl`, appelé par `fs_main` après le matériau de base) sur les UV triplanaires : plaques = grille de cellules de `plate_size`, chaque cellule entière ou coupée en deux selon un hachage (cellule, graine) → agencement irrégulier mais net ; lignes de panneau = distance au bord de plaque, antialiasée par l'empreinte du pixel et **effacée quand elle devient plus fine qu'un pixel** (pas de moiré) ; variation = ton / brillant par plaque ; usure = bruit + bord de plaque → métal nu (albédo gris, métallique, vernis retiré) ; saleté = taches + coulures le long de l'axe V + accumulation dans les lignes (plus sombre, plus rugueux, moins métallique). Les rainures **courbent la normale** (bump mapping sur dérivées d'écran, hauteur évaluée par différences finies dans le plan UV, donc sans dérivée dans un bloc non uniforme).
- **Palette GPU** : entrée de 64 → 96 octets (6 `vec4`).
- **Préréglages** : nouvelle catégorie « Coques procédurales » (6 looks : blanche propre, militaire grise, furtive noire, cargo usé, endommagée, industrielle orange), même mécanisme que ADR-0032 (un matériau ordinaire créé et assigné, un pas d'annulation).
- **Format v13** : un objet `hull` facultatif par matériau ; migration 12 → 13 = identité, absent = désactivé. UI : section repliable « Coque procédurale » (ouverte seulement si une couche est active ; taille, largeur de ligne et graine n'apparaissent qu'une fois une couche active).

### Conséquences
- Les plaques sont **en unités locales** de l'objet (`plate_size`) : un objet mis à l'échelle étire ses plaques avec lui, et les UV triplanaires sautent là où l'axe dominant change (arêtes d'un cube) : le motif n'est pas continu d'une face à l'autre.
- Les rainures se voient par l'assombrissement et la normale courbée ; pas de rivets, de boulons ni de relief géométrique (greebles = P3.x).
- Le path tracer (Step 6) devra réimplémenter ces calculs (même bloc de données) ; rien n'est exporté en glTF (Step 9).
- Coût GPU non mesuré : un fbm 5 octaves × 2 + un bruit par pixel d'objet à coque active, 3 évaluations de plaque pour la normale. Aucun coût pour un matériau sans coque (un seul test uniforme).

## ADR-0034 — Workflow émissif : carte d'émission procédurale et écrêtage doux

- **Date** : 2026-11-13
- **Statut** : Accepté (aucune dépendance ajoutée ; format projet **v14**)

### Contexte
P5.3 : « workflow émissif (lumières, cartes d'émission), bandes de fenêtres orange ». Une émission était uniforme sur tout l'objet (ADR-0015) : impossible d'allumer seulement des fenêtres ou une bande. Pas de textures dans le projet (comme pour ADR-0033). De plus l'image n'est pas HDR : un émissif fort s'écrête vers des teintes pâles (constaté en P5.1).

### Décision
- **Données** : bloc `EmissionMap` du `Material` (`pattern` = uniforme / bandes / fenêtres, `cell_size`, `aspect`, `fill`, `lit`, `variation`, `seed`), validé partout. **Uniforme = désactivé** : l'image est identique, bit à bit, à celle sans bloc (testé avec des autres champs quelconques). La carte ne fait que **moduler** la couleur et l'intensité d'émission du matériau.
- **Calcul** (`shaders/emission.wgsl`, appelé par `fs_main`) sur les UV triplanaires : fenêtres = une fenêtre centrée par cellule de `cell_size × aspect` ; bandes = rangées continues le long du 1ᵉʳ axe UV ; chaque fenêtre (ou rangée) est allumée selon un hachage (cellule, graine) et sa part `lit`, et sa luminosité varie de `variation`. Bords antialiasés par la taille du pixel dans la cellule ; au loin (cellule < pixel) on passe à la **moyenne** pour éviter le moiré. Les fenêtres éteintes restent du **verre sombre et lisse** (albédo réduit, vernis), donc lisibles.
- **Écrêtage doux** (`emission_soft`) : l'émission est ramenée sous 1 en **gardant sa teinte** (division par le canal max) et seuls les cœurs très forts blanchissent un peu. Sans effet sous 1. Le bloom reste P6.3.
- **Palette GPU** : entrée de 96 → 128 octets (8 `vec4`).
- **Préréglages** : catégorie « Fenêtres et bandes lumineuses » (5 looks : fenêtres orange, blanc chaud serrées, bleutées éparses, bande orange, bande cyan). Les 5 « lumières » de P5.1 restent la catégorie « Émissifs ».
- **Format v14** : un objet `emission_map` facultatif par matériau (motif = chaîne stable) ; migration 13 → 14 = identité, absent = uniforme. UI : section repliable « Carte d'émission » (ouverte seulement si un motif est choisi ; rapport largeur / hauteur seulement pour les fenêtres).

### Conséquences
- Comme les coques, les cellules sont **en unités locales** de l'objet et les UV triplanaires sautent d'une face à l'autre d'un cube ; les rangées ne se raccordent pas aux arêtes.
- Un émissif **n'éclaire toujours pas la scène** (pas d'éclairage indirect avant le path tracer, P7.2) ni ne rayonne (pas de bloom avant P6.3) ; les « lumières » de la feuille de route (soleil / area / point) sont P5.4.
- Les générateurs (vaisseaux, villes) créent encore des émissifs uniformes (`surface_style`) : les brancher sur la carte = suite possible.
- Le path tracer devra réimplémenter ces calculs (même bloc de données) ; rien n'est exporté en glTF (Step 9).

## ADR-0035 — Lumières (soleil / ponctuelle / zone), objectif de caméra et profondeur de champ

- **Date** : 2026-11-13
- **Statut** : Accepté (aucune dépendance ajoutée ; format projet **v15**)

### Contexte
P5.4 : « soleil / area / point ; focale + DOF ». Jusqu'ici la seule lumière était celle du ciel (ambiante + une lumière principale tirée de la nébuleuse, ADR-0025) et la caméra n'avait qu'un champ de 45° codé en dur, hors du projet. L'étoile (P4.6) n'éclairait rien.

### Décision
- **Lumières = nœuds groupe** portant un bloc `LightParams` (`light` du `Node`) : `kind` (soleil / ponctuelle / zone), `color`, `intensity`, `size`, `height`. Position et visée viennent de la transformation du nœud (une lumière brille le long de son `-Z` local, comme dans Blender) : le manipulateur, l'annulation, la hiérarchie et le projet fonctionnent sans code en plus. Seul un groupe peut être une lumière (validé à la création et à la lecture). Commande `SetLight` (un pas d'annulation, aperçu en direct comme les étoiles). Unités : soleil = force de la lumière reçue (le ciel ≈ 1) ; ponctuelle / zone = force à 1 unité, décroissance en 1/d².
- **Ombrage** (`mesh_lit.wgsl`, `shade_lights`, appelé en fin de `shade_pbr`) : les lumières **s'ajoutent** à celle du ciel (baisser « Lumière » du monde pour un éclairage 100 % maison). Même BRDF que la lumière principale ; sources étendues par la méthode du **point représentatif** (Karis) : le reflet vient du point de la source le plus proche de la direction miroir (disque du soleil, boule de la ponctuelle, rectangle de la zone dans son plan), lobe élargi et renormalisé par la taille. La zone est unilatérale (cosinus côté émission). **Les 8 premières lumières** servent (`MAX_LIGHTS`) ; sans lumière l'image est identique, bit à bit, à avant (les tests de rendu existants passent inchangés).
- **Étoiles** : une étoile éclaire la scène comme une lumière ponctuelle de sa couleur (`star_color`) et de son rayon, de force `50 · intensité · rayon²` (≈ 1 à dix rayons pour une intensité de 2), bornée aux valeurs d'une lumière. Calculé dans l'UI (`collect_lights`), pas stocké : aucun champ de plus dans le projet.
- **Objectif** : `LensParams` dans la **scène** (comme le monde) : `focal_mm` (10–400, capteur 36 × 24 mm, hauteur 24 mm → champ vertical), `f_stop` (0,7–32), `focus_distance` ou `auto_focus` (netteté sur la cible d'orbite), `dof`. Défaut 29 mm (≈ les 45° d'avant), DOF éteinte. Commande `SetLens`. L'appli règle `Camera::fov_y` à chaque image ; le moteur reste ignorant de l'orbite (le renderer reçoit l'objectif et la distance de la caméra). **1 unité de scène = 1 mètre**.
- **Profondeur de champ** (`dof.rs`, `shaders/dof.wgsl`) : post-traitement plein écran qui lit couleur + profondeur de la scène. Cercle de confusion de la lentille mince `rayon = loin · |z − F| / z` (`loin` = rayon à l'infini en pixels, calculé côté CPU par `LensParams::coc_radius_far_px`, formule reprise par le shader et testée à la main), borné à 24 px et à 3 × `loin`. Collecte de 48 prises en spirale dorée tournée par bruit par pixel, rayon adapté par une sonde de 8 voisins ; poids = « le cercle du voisin atteint-il ce pixel » ÷ son aire ; un voisin plus **loin** que le pixel est borné au flou du pixel (le fond flou ne bave pas sur un premier plan net, le premier plan flou déborde sur le fond). DOF éteinte : la scène est dessinée directement dans la texture visible, **aucun coût et image identique** ; allumée : scène dans `Target::scene_view`, flou vers la texture visible, puis la **grille** (outil d'édition) est redessinée par-dessus, nette, avec test de profondeur.
- **Vue** : une lumière n'a pas de maillage, donc un **repère** est dessiné par l'UI (soleil à rayons, boule + anneau, rectangle + trait de visée) ; un clic dessus sélectionne la lumière. Ajouter → Lumières (3 types) ; sections « Lumière » (Propriétés d'une lumière) et « Caméra » (sans sélection, et repliable sous l'objet sélectionné).
- **Format v15** : `light` facultatif par nœud (type = chaîne stable, champs absents = défauts du type), `lens` facultatif au niveau de la scène ; migration 14 → 15 = identité.

### Conséquences
- **Pas d'ombres portées** (P6.1) : une lumière traverse les objets ; la zone et la ponctuelle s'éclairent donc aussi à travers les murs.
- Les **planètes** multiplient leur ombrage par leur propre terminateur (`sun`, tiré de la lumière du ciel) : les lumières de la scène n'éclairent leur côté nuit que par le reflet ; une étoile n'éclaire donc pas encore le terminateur d'une planète (à reprendre avec P6.1 / les ombres).
- La DOF travaille sur une image **LDR 8 bits** : pas de bokeh lumineux (les hautes lumières n'écrasent pas le flou), reporté avec le HDR / bloom (P6.3). Le flou est une collecte à nombre de prises fixe : bruit léger visible sur de grands flous (≥ 12 px), filtrable par le TAA (P6.3).
- Le flou d'avant-plan est borné (3 × le rayon à l'infini, 24 px max) : un objet très proche du plan de netteté sur un grand sujet ne se floute pas tout à fait comme une vraie optique.
- Les 8 lumières maximum sont celles de la hiérarchie dans l'ordre (nœuds lumière puis étoiles) : les suivantes sont ignorées sans message.
- Le path tracer (Step 7) devra lire les mêmes blocs `LightParams` / `LensParams` (lumières de zone réelles, vrai flou de lentille) ; rien n'est exporté en glTF (Step 9).

## ADR-0036 — Brouillard de hauteur analytique (P5.5)
- **Date** : 2026-11-13
- **Statut** : Accepté (aucune dépendance ajoutée ; format projet **v16**)

### Contexte
P5.5 : « brouillard / atmosphère / volumétrie ; haze visible dans le viewport ». Les planètes ont déjà leur halo (ADR-0029, P4.3) mais la scène n'avait aucune brume : un grand vaisseau sur un désert, une mégapole au couchant n'ont aucune perspective atmosphérique.

### Décision
- **Un brouillard par scène**, comme l'objectif : `FogParams` (`space3d-spacekit/src/fog.rs`) = `enabled`, `color`, `visibility`, `height`, `base`, `glow`, `sky`. Commande `SetFog` (un pas d'annulation), `Scene::fog()`.
- **Modèle** : densité `sigma(y) = sigma0 · exp(-(y - base) / height)` avec `sigma0 = ln(50) / visibility` (la « visibilité » est la distance où 98 % de la lumière est perdue à l'horizontale au sol : un réglage que l'on sait estimer à l'œil, contrairement à une densité). Pour un rayon droit l'**épaisseur optique a une forme fermée** `tau = sigma_oeil · (1 - exp(-k t)) / k`, `k = dir.y / height` (`FogParams::optical_depth`, référence CPU testée contre une intégrale numérique). La densité à l'œil est calculée en **f64** côté CPU (`density_at`) : le shader, relatif à la caméra, ne soustrait jamais deux altitudes `f32`, donc rien ne saute à 10⁹ de l'origine. Exposants bornés à ±60 : aucun NaN, quelles que soient la caméra et la distance.
- **Passe** (`fog.rs`, `shaders/fog.wgsl`) : triangle plein écran en mélange alpha prémultiplié, dans la 2ᵉ passe (`flare.rs`) **après les halos d'atmosphère et avant les lueurs d'étoiles** (une lueur ne doit pas être voilée), avant la profondeur de champ. Elle lit la profondeur : distance du rayon = `profondeur de vue / (profondeur · cos)`. Le ciel (profondeur 0) est infiniment loin : on lui applique la brume multipliée par `sky` (0 = ciel net derrière la brume). Lumière ajoutée : `color · (1 - T)` plus une **lueur** `glow · key_color · phase(cos)` (Henyey-Greenstein g = 0,55, normalisée à moyenne 1) du côté de la lumière principale du monde.
- **Bloc globals** : 848 → 880 octets (`fog0`, `fog1` : couleur + lueur ; densité à l'œil, 1/hauteur, `sky`, actif). Brouillard éteint : rien n'est dessiné, **image identique** (testé pixel pour pixel).
- **Grille** : redessinée **après** le brouillard (comme avec la DOF) : c'est une aide d'édition, pas l'image. Sans brouillard ni DOF elle reste dans la passe principale.
- **UI** : section « Brouillard » (case, couleur, visibilité, hauteur, altitude du sol, lueur, voile sur le ciel, réinitialiser), sans sélection et repliable sous l'objet sélectionné ; aperçu en direct puis un seul pas d'annulation au relâchement.
- **Format v16** : bloc `fog` facultatif au niveau de la scène, champs absents = défauts ; migration 15 → 16 = identité (absent = éteint).

### Conséquences
- **Pas de volumétrie vraie** : pas de rayons de lumière (il faut des ombres : P6.1), pas de nuages de brume ni de bruit de densité ; reporté au path tracer (P7.3) pour la diffusion multiple et les volumes hétérogènes. Le brouillard est une brume **homogène en x / z**, ne dépend que de l'altitude.
- La brume ne dépend pas de la lumière ambiante du monde : la couleur est celle que l'on règle (de nuit, il faut l'assombrir à la main) ; seule la lueur suit la lumière principale.
- Les planètes sont voilées selon leur distance comme tout objet : un brouillard dense plein ciel cache aussi la planète (réglage `sky` / hauteur).
- Le brouillard n'est pas dans le path tracer ni exporté en glTF (Steps 7 et 9). Coût GPU d'un triangle plein écran avec une seule lecture de profondeur et un `exp` : non chronométré sur GPU réel.

## ADR-0037 — Ombres en cascade pour la lumière principale (P6.1)
- **Date** : 2026-11-13
- **Statut** : Accepté (aucune dépendance ajoutée ; format projet **v17**)

### Contexte
P6.1 : « ombres stables sur grandes scènes ». Jusqu'ici rien ne projetait d'ombre (ADR-0035 : « pas d'ombres portées »). Contraintes du projet : positions en `f64` côté CPU, rendu relatif à la caméra, Z inversé, scènes allant d'un objet de quelques mètres à des villes de plusieurs kilomètres et des planètes à des échelles astronomiques.

### Décision
- **Une seule lumière projette : la lumière principale du monde** (celle de `lighting(world).key_dir`, qui éclaire déjà tout). Les lumières de la scène (soleil, ponctuelle, zone) n'ont pas d'ombre : des cartes cubiques pour les ponctuelles et un choix de « quel soleil » dépassent la phase.
- **Cascaded shadow maps** : la vue est coupée en 1 à 4 tranches (schéma « pratique » : 75 % logarithmique, 25 % uniforme, `cascade_splits` dans `space3d-spacekit`), chacune a sa carte orthographique `Depth32Float` (tableau de 4 couches ; 512 à 4096 texels de côté). Une passe de profondeur par cascade (`shadow_pass.rs`, `shaders/shadow.wgsl`), sans fragment, sans culling (les plans projettent), même test Z inversé (« le plus proche de la lumière gagne »).
- **Stabilité** (`shadow.rs`, en `f64` et relatif à l'œil) : chaque tranche est enveloppée dans une **sphère** dont le rayon ne dépend pas de l'orientation de la caméra (tourner ne redimensionne jamais une carte ; arrondi au 1/8 d'octave pour qu'un zoom ne le fasse varier que par paliers) et le **centre de la carte est aimanté sur des texels entiers d'une grille fixée dans le monde** (base de la lumière indépendante de la caméra) : un bord d'ombre ne « rampe » pas quand on bouge. Testé : déplacer la caméra décale la position d'un point en texels d'un **entier**.
- **Profondeur** : la plage de chaque carte monte jusqu'au plus haut casseur qui peut tomber dessus (sphères englobantes des objets et des instances, test de recouvrement en x / y de la lumière) : une tour hors champ projette dans la vue. Plafonnée à 64 rayons pour qu'un casseur absurde ne ruine pas la précision (il ne projette alors rien).
- **Portée** : `distance` en unités de scène, **0 = automatique = 8 × la distance d'orbite de la caméra** : les ombres suivent le zoom d'un objet à une ville. Au-delà, ou au bord de la dernière cascade (fondu sur les 15 derniers %), pas d'ombre.
- **Lecture** (`key_shadow` dans `mesh_lit.wgsl`) : cascade choisie par profondeur de vue ; récepteur décalé le long de sa normale d'environ un texel (plus aux angles rasants) + biais de profondeur proportionnel à la pente et à la largeur du filtre (sinon un plan incliné se fait de l'acné aux bords du noyau) ; échantillonneur de comparaison (bilinéaire 2 × 2) sur 3 × 3 prises dont l'écart est la « douceur » ; `textureSampleCompareLevel` pour rester valide hors flot de contrôle uniforme (les planètes appellent `shade`). Ne coupe que le terme direct de la lumière principale (diffus, reflet, vernis), jamais l'ambiant ni les lumières de la scène.
- **Casseurs** : maillages et instances (batches). Les planètes et les étoiles, impostors analytiques, ne projettent pas ; elles reçoivent.
- **Bloc globals** : 880 → 1216 octets (`shadow0`, splits, tailles de texel, plages, `shadow1`, 4 matrices). Bind group 3 des pipelines lit-mesh : tableau + sampler (liaisons 1 et 2 ; la liaison 0 du groupe 3 reste la profondeur de la 2ᵉ passe, d'un autre layout). Ombres éteintes : aucune passe, une carte de 1 texel liée, **image identique** (testé pixel pour pixel).
- **Réglages** : `ShadowParams` (`enabled`, `resolution`, `cascades`, `distance`, `strength`, `softness`, `bias`), commande `SetShadows`, section « Ombres » (repliable sous un objet ; aperçu en direct puis un seul pas d'annulation). **Éteintes par défaut** (une scène existante ne change pas d'image).
- **Format v17** : bloc `shadows` facultatif au niveau de la scène ; migration 16 → 17 = identité.

### Conséquences
- ~~Les instances hors du champ de la caméra ne projettent pas~~ → corrigé par ADR-0038.
- Coût : ~~une passe par cascade redessine tous les casseurs~~ (corrigé par ADR-0038 pour les instances ; les objets ordinaires restent tous dessinés dans chaque cascade) ; pas de cache entre images (la carte est refaite à chaque image même si rien ne bouge) ; non chronométré sur GPU réel.
- Pas de rayons de lumière dans le brouillard (les ombres existent maintenant : possible plus tard), pas de fondu entre cascades (une couture légère est possible), le flou du bord est de largeur constante en texels donc plus large en monde sur les cascades lointaines.
- Rien dans le path tracer (Step 7, qui aura de vraies ombres) ni dans glTF (Step 9).

## ADR-0038 — Élagage des instances par cascade (suite P6.1)
- **Date** : 2026-11-13
- **Statut** : Accepté (aucune dépendance ajoutée ; aucun changement de format)

### Contexte
ADR-0037 laissait deux défauts : les instances hors du tronc de vue étaient écartées avant la passe d'ombre (une tour instanciée derrière la caméra ne projetait pas), et chaque cascade redessinait toutes les instances visibles, y compris celles qui ne peuvent rien déposer dans sa carte. Sur une ville de 100 000 bâtiments, c'est le coût dominant de la passe.

### Décision
- **Tous les casseurs candidats**, vus ou non (`instance_shadow::casters`) : niveau de détail identique à la vue pour une instance visible, niveau donné par la distance (`View::pixel_size_anywhere`) pour une instance hors champ. Trop petite pour être dessinée = trop petite pour projeter. La sélection des niveaux est partagée avec la passe principale (`levels_of`, `bucket_of`, `world_sphere`), donc les deux ne peuvent pas diverger.
- **Ordre** : casseurs → ajustement des cascades (`shadow::fit` voit les sphères des objets et de toutes les instances pour la plage de profondeur) → tri par cascade (`instance_shadow::prepare`). `shadow_pass::plan` enchaîne le tout.
- **Test d'atteinte** (`shadow::Bounds::reaches`, `f64`, relatif à l'œil) : la sphère recouvre l'empreinte de la carte dans les axes de la lumière (demi-côté + 4 texels de filtre) et n'est pas entièrement derrière la carte vue de la lumière ; **pas de borne côté lumière** (ce qui est entre la lumière et la carte projette dedans).
- **Données** : chaque cascade a ses propres draws (un par niveau) ; les octets sont ajoutés après ceux de la passe principale dans le même tampon d'instances (`InstanceBuffer::upload` prend des morceaux). Une instance atteignant plusieurs cascades est écrite une fois par cascade. La passe d'ombre n'utilise plus d'emplacement d'objet pour les instances.
- **Mesure** : `InstanceStats::shadow_drawn` (instances envoyées à chaque cascade, vide ombres éteintes).

### Conséquences
- Mémoire CPU transitoire : une entrée par instance (≈ 48 octets) à chaque image avec ombres, pour 200 000 instances ≈ 10 Mo ; coût CPU = un test de sphère par instance et par cascade. Non chronométré sur GPU / CPU réels.
- Les **objets ordinaires** ne sont pas élagués par cascade (peu nombreux ; reste possible).
- L'élagage est conservateur sur la hauteur : la plage de profondeur est toujours plafonnée à 64 rayons (ADR-0037), un casseur plus haut ne projette rien.

## ADR-0039 — Rayons de lumière dans le brouillard (suite P6.1)
- **Date** : 2026-11-13
- **Statut** : Accepté (aucune dépendance ajoutée ; champ `rays` ajouté au bloc `fog`, **sans montée de version du format**)

### Contexte
ADR-0036 laissait la lueur du brouillard (diffusion vers la lumière principale) sans ombres : toute la brume sur le trajet d'un pixel brillait. Les ombres en cascade (ADR-0037) permettent maintenant de couper cette lueur là où la lumière n'arrive pas, ce qui dessine les rayons (« god rays »).

### Décision
- **Même passe plein écran** (`fog.wgsl`), pas de passe de plus : la lueur n'est plus `hidden × glow` mais `glow × Σ (T(début) − T(fin)) × V(point)`, où `T` est la transmittance de la forme fermée (ADR-0036), `V` la part de lumière principale qui atteint un point échantillonné du segment (cartes d'ombre lues par un seul tap du comparateur, cascade choisie par profondeur, même fondu en fin de portée et même intensité que `key_shadow`). Chaque segment contribue donc **exactement** la part de lumière qu'il cache : sans ombre le total vaut `hidden`, soit la lueur d'avant.
- **32 segments**, resserrés vers l'œil (`s = portée × u²`), point échantillonné décalé par pixel (bruit de gradient entrelacé, déterministe) : le banding devient un grain fin. Le trajet s'arrête à la fin de la dernière cascade ; au-delà, et pour la brume jusqu'à la surface, la lumière n'est pas coupée.
- **`FogParams::rays` (0..=1)** = part de la lueur que les ombres coupent ; **0 = image identique à avant** (la boucle n'est pas exécutée), comme sans ombres. La brume de fond (`color`) reste éclairée par l'ambiant, elle n'est pas coupée. Aucun rayon sans lueur (`glow` 0) : la lueur *est* la lumière diffusée.
- **Liaison** : les cartes d'ombre sont liées au **groupe 1** de la passe de brouillard (même disposition que celle des pipelines lit-mesh au groupe 3) ; la passe des reflets d'objectif remet le groupe 1 des objets avant chaque dessin. Globals : un `vec4` de plus (`fog2.x = rays`).
- **Format** : `rays` absent d'un fichier = 0 (le bloc a déjà des défauts par champ). Pas de version 18 : un lecteur plus ancien ignore le champ et perd seulement les rayons.

### Conséquences
- Coût : jusqu'à 32 lectures de carte + 32 `exp` par pixel de brume, seulement quand `rays > 0`, ombres allumées. Non chronométré sur GPU réels.
- Un seul tap (filtre 2 × 2 matériel) et pas de TAA (P6.3) : un grain fin reste visible sur les rayons forts ; le TAA le lissera.
- Seule la lumière principale coupe la lueur (comme pour les ombres). Pas de brume hétérogène (P7.3).

## ADR-0040 — Élagage par cascade des objets ordinaires (suite P6.1)
- **Date** : 2026-11-13
- **Statut** : Accepté (aucune dépendance ajoutée ; aucun changement de format ni de rendu)

### Contexte
ADR-0038 n'élaguait par cascade que les instances ; chaque objet ordinaire était redessiné dans toutes les cascades (jusqu'à 4 fois), même s'il était loin de leur carte.

### Décision
- **Même test que les instances** : `shadow::Bounds::reaches` (boîte de la carte en axes de lumière, `f64`, relatif à l'œil, filtre compris, sans borne côté lumière) sur la sphère englobante de l'objet (`mesh.sphere()` × plus grand étirement du monde, déjà utilisée pour ajuster les cascades).
- **`shadow_pass::plan`** renvoie un `Plan` (cascades, instances, et pour chaque cascade les indices des objets qui l'atteignent) ; `encode` ne dessine que ceux-là. Les index restent ceux du tableau des objets (même décalage de bloc d'uniformes). Planètes et étoiles ne projettent toujours pas.
- **Mesure** : `InstanceStats::shadow_objects` (objets envoyés à chaque cascade, vide ombres éteintes).

### Conséquences
- Un test de sphère par objet et par cascade (CPU, négligeable) ; gain GPU non chronométré (établi par les compteurs).
- Conservateur : un objet dont la sphère touche la carte est dessiné en entier ; la sphère d'un maillage très allongé peut le faire entrer dans une cascade pour rien (jamais l'inverse).

## ADR-0041 — Occlusion ambiante en espace écran (P6.2)
- **Date** : 2026-11-13
- **Statut** : Accepté (aucune dépendance ajoutée ; projet v18)

### Contexte
P6.2 demande une AO (SSAO/GTAO) activable. Le viewport n'a pas de tampon de normales ni de passe de géométrie dédiée : les objets, les instances, les impostors de planètes et les coques procédurales écrivent seulement la couleur et la profondeur (reversed-Z, `Depth32Float`), et le brouillard, la DOF et les halos relisent déjà cette profondeur dans la 2ᵉ passe.

### Décision
- **Passe plein écran qui ne lit que la profondeur** (`ao.rs` + `shaders/ao.wgsl`), la première de la 2ᵉ passe (avant halos et brouillard, donc la brume les recouvre). Elle **multiplie** l'image par une visibilité (`dst × src`, alpha conservé), si bien que rien n'est réécrit et que `enabled = false` ne dessine rien : image identique.
- **Position et normale reconstruites** : position en espace vue depuis la profondeur (`near / depth`, mêmes constantes que le brouillard) ; normale par différences finies sur le voisin le plus proche en profondeur (côté de l'arête), orientée vers l'œil.
- **Estimateur « Alchemy »** plutôt que GTAO complet : `2 + 2q` directions tournées par un bruit de gradient entrelacé, `3 + q` pas répartis jusqu'au rayon ; chaque point `v` compte `max(dot(n, v̂) − 0,12, 0)` × `1 − |v|²/R²`, moyenne × gain 4, puis `visibilité^intensité`. Plan = 0 (le biais absorbe le bruit de profondeur), coin concave = fort, arête convexe = 0. Le ciel (profondeur 0) et le hors-écran n'occultent jamais.
- **Rayon en unités de scène**, 0 = automatique = 10 % de la distance d'orbite (suit le zoom, comme la portée des ombres) ; rayon en pixels plafonné à 96 (coût borné), pas de calcul sous 1,5 px.
- **Paramètres** `AoParams` (activation, rayon, intensité 0–4, qualité 1–3), commande `SetAo`, **projet v18** (`ao` absent = éteint, migration 17 → 18 identité), section « Occlusion ambiante », globals +1 `vec4` (`ao0`).
- La grille est redessinée après l'AO (comme pour le brouillard et la DOF) ; `viewport.rs` perd ses setters dans `viewport/settings.rs` pour rester sous 400 lignes.

### Conséquences
- **Post-traitement sur l'image finie** : l'AO assombrit aussi la lumière directe (pas seulement l'ambiante) et les émissifs proches d'une surface ; un vrai terme ambiant occulté viendra avec le path tracer (P7) ou des passes séparées (P6.5).
- **Grain** : un seul jeu de directions par pixel, sans flou ni accumulation ; il se lisse avec TAA (P6.3). Les halos aux silhouettes sont limités par la décroissance en `|v|²/R²`, pas supprimés.
- Coût GPU ≈ `directions × pas` lectures de profondeur par pixel (16 / 30 / 48), non chronométré.


## ADR-0042 — Bloom et anticrénelage temporel (P6.3)
- **Date** : 2026-11-13
- **Statut** : Accepté (aucune dépendance ajoutée ; projet v19)

### Contexte
P6.3 demande un bloom réglable et un TAA sans scintillement. Le viewport est en 8 bits (`Rgba8UnormSrgb`, pas de HDR) et n'a ni vecteurs de mouvement ni tampon de normales ; il a déjà une profondeur reversed-Z lisible, la 2ᵉ passe plein écran (AO, halos, brouillard, lueurs), la DOF et la grille redessinée après eux. P6.2 a laissé un grain d'AO (et P6.1 un grain de rayons de lumière) « qui se lissera avec le TAA ».

### Décision
- **Un seul bloc de réglages** `PostParams` (bloom : activation, seuil 0–1, intensité 0–4, rayon 0–1 ; TAA : activation, historique 0–0,95), une commande `SetPost`, **projet v19** (`post` absent = tout éteint, migration 18 → 19 identité), une section « Post-traitement ». Éteint, aucune passe ni texture n'existe : image identique (testé).
- **Bloom** (`bloom.rs`, `shaders/bloom.wgsl`) sur l'image finie, en dernier : chaîne de ≤ 6 textures `Rgba16Float` à demi-résolution successive ; la 1ʳᵉ ne garde que ce qui dépasse le seuil (porte lisse `smoothstep`, couleur conservée) avec 13 prises pondérées par `1 / (1 + luma)` (un pixel isolé très brillant ne fait pas clignoter tout le halo) ; remontée par un filtre tente 3 × 3 ajouté au niveau supérieur avec un poids `w = 0,2 + 0,75 × rayon` ; le résultat est ajouté à l'image, multiplié par `intensité × (1 − w)` (la série vaut `1 / (1 − w)` : le rayon change où va la lumière, pas sa quantité). Allouée à la demande, libérée quand le bloom s'éteint.
- **TAA** (`taa.rs`, `postfx.rs`, `shaders/taa.wgsl`) : la projection est décalée d'un **jitter Halton (2, 3) sur 8 positions** (translation dans l'espace clip, `view_proj` de `globals`, centré sur le pixel). La scène va dans la texture intermédiaire, puis une passe plein écran la mélange à l'**historique** (`Rgba16Float`, 2 textures alternées, 2 sorties : image + historique) : position reconstruite depuis la profondeur (la plus proche du 3 × 3 sur une arête, la sienne sur une pente), déplacée du déplacement de l'œil en `f64` depuis l'image précédente, projetée avec la matrice précédente sans jitter ; historique échantillonné en Catmull-Rom (5 prises), **contraint à la boîte des couleurs du 3 × 3** (ce qui disparaît ne laisse pas de traînée), mélange dans l'espace racine carrée (une arête sombre / claire ne clignote pas), part de l'historique réduite avec la vitesse (de 1 à 0,25 entre 0,5 et 6 px de déplacement). Les impostors de sphères retirent le jitter de leur rayon (`pixel_ray`).
- **Le bruit des autres passes bouge** : `globals.post0.z` (compteur d'images, 0 sans TAA ⇒ motif fixe inchangé) décale par le nombre d'or le bruit de gradient entrelacé de l'AO et des rayons de lumière : l'accumulation moyenne le grain au lieu de le figer.
- **Grille avant la résolution** quand le TAA est actif, avec sa profondeur (`grid_taa`, qui écrit la profondeur) : testée après contre la profondeur décalée, elle clignotait le long des silhouettes ; sans profondeur, la résolution la traînait quand la caméra bouge. Avec TAA + DOF la grille est donc floutée avec l'image (sans TAA, inchangée : nette, après le flou).
- `viewport.rs` délègue la fin d'image à `PostFx::finish` ; `Target` expose `depth_only`.

### Conséquences
- **Pas de HDR** : le bloom part de pixels déjà écrêtés (un émissif de force 8 vaut 1,0 comme un de force 1) ; le seuil se règle donc sur ce qui atteint l'écran. Le vrai bloom viendra avec une cible flottante (à décider avec P6.5 / P7).
- **Pas de vecteurs de mouvement par objet** : seule la caméra est reprojetée. Un objet qui bouge (manipulateur, aperçu) est rattrapé par la contrainte au voisinage, avec une courte traînée possible.
- Un TAA contraint au 3 × 3 adoucit légèrement l'image en mouvement rapide (l'historique est réduit à 25 %) ; à l'arrêt elle converge en ≈ 10 images vers une image sur-échantillonnée à 8 positions.
- L'export haute résolution (P6.4) devra soit éteindre le TAA, soit accumuler ses propres images décalées.
- Coût : TAA = 1 passe plein écran (≈ 11 + 5 lectures par pixel) + 3 textures plein écran ; bloom ≈ 13 lectures à demi-résolution + chaîne ; non chronométré.


## ADR-0043 — Export haute résolution tuilé (P6.4)
- **Date** : 2026-11-13
- **Statut** : Accepté (aucune dépendance ajoutée ; format de projet inchangé)

### Contexte
P6.4 demande un PNG jusqu'à 8K (7680 × 4320) « sans crash mémoire ». Une seule cible de cette taille demanderait, avec la profondeur, la scène, les tampons de bloom / TAA et la relecture, plusieurs centaines de Mo de VRAM et dépasserait la limite de texture de la plupart des GPU (8192) dès 16K. Tous les effets du viewport (ombres, AO, brouillard et rayons, DOF, bloom, lueurs d'étoiles, ciel, planètes) lisent des coordonnées d'écran : on ne peut pas simplement « rendre plus petit et assembler ».

### Décision
- **Fenêtre dans le frustum de l'image entière** (`window.rs`, `Window`) : une tuile est dessinée avec la **même caméra, le même objectif et le même rapport d'image** que l'image complète ; seule la projection est décalée / mise à l'échelle (matrice appliquée après la projection, comme le jitter du TAA). Les globals gagnent 2 `vec4` (`win0` = échelle + décalage NDC, `win1` = pixel d'origine) et le WGSL une fonction `full_ndc` : le ciel, la grille, les impostors sphériques, le brouillard, l'AO, les lueurs d'étoiles (fantômes symétriques par rapport au centre de **l'image**) la lisent. Sans export la fenêtre est l'identité (image identique, vérifié bit à bit).
- **Marge autour de chaque tuile** (≥ 128 px, davantage si la DOF a un grand cercle de confusion, multiple de 64) : l'AO, la DOF et le bloom regardent autour d'un pixel. Un axe à une seule tuile n'a pas de marge. Tuiles égales, alignées sur 64 px (les niveaux du bloom se raccordent), au plus 2048 px par défaut et toujours ≤ limite de texture du GPU.
- **Anticrénelage = moyenne de `samples` rendus** (1–8) décalés d'une fraction de pixel (séquence de Halton du TAA), faite sur le CPU **en lumière linéaire** ; le TAA temporel est coupé pendant l'export. Le bruit de l'AO et des rayons est décalé à chaque échantillon : il se moyenne aussi.
- **Mémoire d'une tuile, pas de l'image** : chaque tuile est relue (copie GPU → tampon, rangées alignées sur 256) puis rangée dans une **bande** (largeur de l'image × une tuile de haut) ; une rangée finie est écrite telle quelle dans un `io::Write` (le PNG en flux de la crate `png`, sans tampon d'image entière).
- **Tâche pilotée par pas** (`Export`, `begin_export` / `step_export`) : un pas = un échantillon d'une tuile. L'application en fait un par image affichée : l'interface reste vivante, la progression et l'annulation (on lâche la tâche, le fichier partiel est supprimé) sont triviales. La tâche garde **sa propre copie des réglages et de la scène** et sa propre cible : échanger les réglages du viewport en direct pendant l'export ne change rien à l'image, et la vue de l'écran n'est pas touchée.
- **Interface** : Fichier → « Exporter l'image… » (chemin, 4 résolutions : Full HD, 4K, 8K, carré 4K), fenêtre de progression avec annulation ; `ImageRequest` côté shell, `app::image_export` côté application ; `SPACE3D_EXPORT_IMAGE=fichier.png@LxH` pour un export sans interface (vérification).

### Conséquences
- Les tuiles se raccordent à ≤ 1 niveau près de l'image d'un seul tenant (testé avec ciel, ombres, AO, brouillard + rayons, bloom, planète + atmosphère, étoile + lueurs). Ce qui dépasse la marge (queue lointaine du bloom) peut différer de 1 niveau.
- Les effets en pixels ne grandissent pas avec la résolution : le **bloom** et le plafond de rayon de l'**AO** (96 px) sont plus petits relativement à l'image qu'à l'écran ; la DOF, elle, est proportionnelle à la hauteur. Les **ombres** gardent la résolution de carte du projet (au plus 4096) : plus flou en 8K qu'en 1080p.
- Un pas bloque le fil d'interface le temps d'un échantillon de tuile (relecture synchrone) : l'interface est vivante mais saccadée pendant l'export. Un vrai fil dédié viendra avec le rendu en arrière-plan (P7.7).
- Sortie en PNG 8 bits RGBA sRGB, sans HDR ni passes (P6.5).


## ADR-0044 — Passes de rendu exportables (P6.5)
- **Date** : 2026-11-14
- **Statut** : Accepté (aucune dépendance ajoutée ; format de projet inchangé)

### Contexte
P6.5 : exporter, à côté de l'image finale, la profondeur, les normales, l'émission, les identifiants d'objets et l'AO — matière première du compositeur (P8.5 : masques depuis les passes d'ID) et du path tracer (P7.5 reprendra les mêmes conventions). Pas encore d'EXR (P8.8) : tout sort en PNG.

### Décision
- **Une passe = un export** : `ExportOptions::pass` (`Pass` : Beauty, Depth, Normal, Emission, Id, Ao). Le même découpage en tuiles, la même marge et la même fenêtre servent à toutes ; l'application enchaîne un export par passe cochée, chacune dans son fichier (`nom.png`, `nom.depth.png`, `nom.normal.png`…), refait avec la même scène.
- **Géométrie redessinée avec des pipelines « AOV »** (`aov.rs`, `shaders/aov.wgsl`) : mêmes sommets, mêmes impostors sphériques (planètes, étoiles — `fs_aov_planet` / `fs_aov_star`), mêmes instances, mêmes anneaux (seuil de densité 0,5 : dedans ou dehors) ; `ScenePass` les choisit (`aov: Option<couleur de fond>`) : ni ciel, ni grille, ni contour, ni halo, ni brouillard. Cible 8 bits **non encodée** (vue `Rgba8Unorm`) : le shader écrit l'octet final lui-même. Le mode (normale / ID / émission) est un `vec4` de plus dans les globals (`pass0`).
- **Codages** : *Normale* = repère monde, `n × 0,5 + 0,5`, alpha 0 hors objets. *ID* = identifiant sur 24 bits réparti sur RGB (rouge = octet faible, `encode_id` / `decode_id`), alpha 0 hors objets ; l'application donne à un nœud l'identifiant « numéro + 1 » (0 = rien), une ville ou un champ d'astéroïdes = un seul identifiant (`InstanceBatch::id`). *Profondeur* = PNG **gris 16 bits** : distance le long de l'axe de la caméra, **logarithmique** de 0,001 à 10¹² unités (≈ 1300 pas par octave, `encode_depth` / `decode_depth`), 65535 = rien ; lue dans le tampon de profondeur de la passe des normales (une texture de profondeur ne se copie qu'entière : la tuile est découpée après la copie). *Émission* = lumière émise seule (matériau × carte d'émission, écrêtage doux comme l'image, corps des étoiles, lumières de villes des planètes), sRVB 8 bits. *AO* = occlusion seule : le shader d'AO multiplie un fond blanc, gris sRVB ; **forcée même si l'AO est coupée dans la vue** (réglages du projet conservés).
- **Anticrénelage** : *Beauty*, *Émission* et *AO* sont des couleurs : moyenne de 8 échantillons en lumière linéaire. *Profondeur*, *normale* et *ID* sont des **données** : un seul échantillon sans décalage, pour qu'aucun pixel ne mélange deux objets (un masque flou ou une profondeur moyennée entre premier plan et fond seraient faux).
- **Interface** : cases à cocher des six passes dans « Exporter l'image… » (`ImagePass`, choix mémorisé), tooltip = contenu et codage ; `SPACE3D_EXPORT_PASSES=depth,normal,…` pour l'export sans interface.

### Conséquences
- Les ombres ne sont pas calculées pour les passes de données (elles n'en ont pas besoin) : une passe coûte une passe géométrique + la relecture, moins que l'image finale.
- Les anneaux et le verre ne sont pas translucides dans les passes ; la normale est celle de la géométrie (pas de la coque procédurale ni du relief des planètes) ; la profondeur d'un impostor est celle de la sphère exacte.
- Pas de HDR : l'émission est écrêtée à 1 comme l'image. L'EXR 16/32 bits (P8.8) remplacera ces PNG pour la profondeur et l'émission ; les conventions (repère monde, ID, 0,001–10¹²) resteront.

## ADR-0045 — Traceur de chemins progressif minimal (P7.1)
- **Date** : 2026-11-14
- **Statut** : Accepté (aucune dépendance ajoutée : wgpu, glam, mesh, spacekit existaient ; format de projet inchangé)

### Contexte
Step 7 : un rendu physique (GPU, WGSL compute, BVH maison — ADR-0001) à côté du temps réel. P7.1 ne vise que le noyau : géométrie, matériaux PBR, lumières analytiques, accumulation progressive sans jamais bloquer le pilote graphique (TDR). L'émission comme source de lumière, le ciel, la volumétrie, le débruitage, les passes, le repli CPU et le fil d'arrière-plan sont P7.2–P7.7.

### Décision
- **Entrées indépendantes** : `PtScene` (objets = `Arc<FlatMesh>` + matrice `f64` + indice de matériau, palette `PtMaterial`, lumières `PtLight` = `LightParams` + matrice, ciel uniforme) et `PtCamera` (sténopé, base `f64`). Le crate ne dépend ni de `core` ni de `render` (le renvoi `pathtracer → core` de l'architecture est supprimé : l'application convertit sa scène, comme pour `DrawObject`). Même convention d'indices de matériaux que le viewport (0 = défaut, `i` = `i`-ième de la palette).
- **BVH** (`bvh.rs`) : triangles aplatis **relatifs à la caméra** (soustraction en `f64`, puis `f32` : précision près de l'œil dans les grandes scènes), arbre binaire par **SAH à 16 casiers** (feuilles ≤ 4 triangles, repli en feuille si le centre des boîtes coïncide), rangé en profondeur d'abord : fils gauche = nœud suivant, fils droit = indice stocké ; 32 octets par nœud, 48 par triangle. Le même parcours existe côté CPU (`Bvh::closest_hit`) et dans le shader ; il sert de référence aux tests et de base au repli CPU (P7.6). Pas d'instanciation à deux niveaux : les instances sont aplaties (une ville de 100 000 maisons coûtera de la mémoire — à traiter avec la scène d'acceptation « ville », pas avant).
- **Matériau** (`shaders/pathtrace.wgsl`) : mêmes formules que `mesh_lit.wgsl` — GGX (`d_ggx`), Smith corrélé en hauteur, Fresnel de Schlick, `F0 = mix(0,08 × spéculaire, couleur, métal)`, diffus de Lambert pondéré par `1 − albédo spéculaire` (ajustement de Karis `env_brdf`, comme le viewport). Un chemin tire **un seul lobe** (probabilité = luminance de son albédo, bornée à 0,1–0,9 si les deux existent) : diffus en cosinus, spéculaire par échantillonnage des **normales visibles** (Heitz 2018) pondéré `F × G2/G1`. Roulette russe à partir du 4ᵉ rebond, 6 rebonds par défaut (8 au plus).
- **Lumières** : échantillonnées **explicitement** à chaque impact (un rayon d'ombre par lumière), la même convention que le viewport (couleur = radiance de Lambert, donc éclairement `π × radiance`). Soleil : cône du diamètre apparent ; point : sphère de rayon `max(taille, 0,01)` échantillonnée dans son cône, radiance de surface `radiance / r²` ; surface : point uniforme du rectangle, une seule face, `π × radiance × cosθ / d²`. Elles ne sont **pas visibles** par les rayons (pas de géométrie) — donc pas de MIS : P7.2 (émissifs) en ajoutera. L'émission d'un matériau est ajoutée quand un rayon touche la surface, sans l'échantillonner. Un rayon qui sort de la scène voit le ciel uniforme.
- **Pas de TDR, progressif** (`tracer.rs`) : `PathTracer::begin` → `Render`, dont **chaque `step()` = un échantillon d'une tuile** (carrée, 256 px par défaut), soumis puis **attendu** (`poll`) avant le suivant : chaque tâche GPU est courte et l'appelant reprend la main (progression, annulation : P7.7 le placera sur un fil). Les pas parcourent **échantillon par échantillon toutes les tuiles** ; le tampon d'accumulation garde la somme **et le nombre d'échantillons par pixel** (`w`) : `read_linear()` donne à tout moment une image juste.
- **Déterminisme** : le générateur de chaque thread ne dépend que de (pixel, échantillon, graine) — **le découpage en tuiles ne change pas un pixel** (testé bit à bit), la même graine redonne la même image sur un même GPU.

### Conséquences
- **Simple diffusion** : le lobe spéculaire GGX perd l'énergie que seule la diffusion multiple rendrait (four blanc : métal rugosité 0,5 → 0,92 ; rugosité 1 → 0,31, valeurs fermées de la formule) ; il ne crée jamais d'énergie. Compensation de Kulla-Conty : à faire (ROADMAP).
- Non traités en P7.1 (dans le viewport ils existent) : vernis (`clearcoat`), couches de coque procédurales, cartes d'émission, damier, planètes / étoiles / anneaux analytiques (le traceur ne voit que des maillages), instances, normales lissées (surfaces à facettes comme le viewport), profondeur de champ, transmission. Le ciel du viewport (étoiles, nébuleuse) est remplacé par une radiance uniforme jusqu'à P7.2.
- Un pas de 256 × 256 px est court sur un GPU réel ; sur `llvmpipe` (CPU) une image 640 × 400 à 256 échantillons prend ≈ 13 s.
- Pas encore d'interface ni d'export dans l'application : le crate est utilisé par les tests (P7.7 : rendu en arrière-plan + UI ; P7.5 : passes).


## ADR-0046 — Émissifs et monde comme sources de lumière (P7.2)
- **Date** : 2026-11-14
- **Statut** : Accepté (aucune dépendance ajoutée ; format de projet inchangé)

### Contexte
P7.1 n'éclairait qu'avec des lampes analytiques ; l'émission d'un matériau n'était vue que par les rayons qui la touchaient (très bruyant pour une petite source) et le ciel était une couleur unie. P7.2 : les maillages émissifs et la nébuleuse du monde éclairent la scène.

### Décision
- **Monde** : `PtScene::world: Option<WorldParams>`, ajouté à `sky` (couleur unie). La nébuleuse est évaluée **dans le shader** (`pathtrace_env.wgsl::nebula`, portage de `nebula_color` de `spacekit` comme `sky.wgsl`, mêmes fonctions de bruit `noise.wgsl`) : la caméra la voit comme le viewport (force 1) ; ce qui **éclaire** la scène est multiplié par `light_intensity` (1 = aussi lumineux qu'il en a l'air, 0 = n'éclaire rien). Les étoiles ne sont pas tracées (trop petites pour éclairer, et sans dérivées d'écran en compute pour leur taille).
- **Échantillonnage du ciel** (`env.rs`) : une table de 128 × 64 cellules **d'égale aire** (azimut, `y = 1 − 2v`) pondérées par la luminance de `sky + gain × nebula_color` au centre (+ 5 % de la moyenne : toute direction reste atteignable), distribution marginale puis conditionnelle (recherche dichotomique dans le shader). Un rayon d'ombre par impact vers une direction de la table, **pondéré avec l'échantillonnage de la surface** (MIS, heuristique de puissance : `f·cos·L · pl / (pl² + pb²)` ; un rayon qui s'échappe est pondéré `pb² / (pb² + pl²)`). La densité de la surface (`bsdf_pdf`) est celle exacte du tirage de `bounce` (mélange diffus cosinus / GGX normales visibles, `lobe_prob` partagé). Sans nébuleuse éclairante, pas de table (le ciel uni reste échantillonné par la surface seule : le four blanc de P7.1 est inchangé).
- **Émissifs** (`emitters.rs`) : chaque triangle dont le matériau émet est listé (au plus 2²⁰, les plus puissants ; puissance = somme des canaux × aire), tiré par **puissance** (CDF globale) puis uniformément sur sa surface ; rayon d'ombre limité à 99,9 % de la distance. Le triangle porte sa position (base 1) dans `e1.w` pour que le shader retrouve sa probabilité quand un rayon le touche : même MIS. Un triangle non listé garde l'émission pleine (jamais comptée deux fois). L'émission reste **sur les deux faces**, comme en P7.1. Lampes analytiques inchangées (invisibles, sans MIS).
- **Découpage** : `pipeline.rs` (shader = `noise.wgsl` + `pathtrace_env.wgsl` + `pathtrace.wgsl` joints, liaisons 6 : table du ciel, 7 : émissifs), `tracer.rs` repasse sous 400 lignes. Uniform à 13 `vec4`.

### Conséquences
- **Vérifié contre des formes fermées** (`tests/lighting.rs`) : sol mat sous une boule émissive = `albedo·L·(r/d)²` (±6 %), enclos émissif = four blanc (diffus, rugueux 0,3, métal 0,2 : 0,96–1,03), sol sous la nébuleuse = irradiance intégrée sur le CPU avec `nebula_color` (±5 %, gain 1 et 2), nébuleuse bleue ⇒ sol bleu, `light_intensity` 0 ⇒ noir, ciel vu par la caméra = `nebula_color` (erreur moyenne < 6 %). Sur la boule émissive à 16 échantillons, le bruit tombe de 0,208 à 0,049 (écart-type) avec NEE + MIS ; sur la nébuleuse lisse le gain est plus modeste (0,025 → 0,018).
- Une source émissive énorme en nombre de triangles (> 2²⁰) n'est échantillonnée que par ses plus puissants ; la CDF est globale (pas par point d'impact) : beaucoup de petites sources éparses restent bruyantes (arbre de lumières : au ROADMAP).
- Le temps de construction de la table (8 192 évaluations de la nébuleuse) est négligeable ; elle est refaite à chaque `begin`.

## ADR-0047 — Diffusion multiple du lobe GGX, Kulla-Conty (suite de P7.1)
- **Date** : 2026-11-14
- **Statut** : Accepté (aucune dépendance ajoutée ; format de projet inchangé)

### Contexte
Le lobe GGX de P7.1 est à simple diffusion : la lumière qui rebondit plusieurs fois entre micro-facettes est perdue, donc un métal rugueux est trop sombre (four blanc : 0,92 à rugosité 0,5, 0,31 à 1).

### Décision
- **Méthode** : Kulla & Conty (2017), implémentation propre. On ajoute un lobe « diffus » `f_ms = F_ms (1 − E(μo)) (1 − E(μi)) / (π (1 − E_avg))`, avec `E(μ)` l'albédo du lobe (Fresnel 1), `E_avg` sa moyenne pondérée par le cosinus, `F_avg = F0 + (1 − F0)/21` (Schlick) et `F_ms = F_avg² E_avg / (1 − F_avg (1 − E_avg))`, par canal : un métal coloré s'assombrit et se sature en rugueux, comme dans la réalité. Son albédo total est `F_ms (1 − E(μo))`.
- **Table calculée sur le CPU** (`multiscatter.rs`, 32 cosines × 32 rugosités de 0,05 à 1, + `E_avg` par rugosité, ≈ 4 Ko, uniform `binding 8`, calculée une fois par processus, ≈ 0,1 s) avec **le même estimateur que le shader** (normales visibles, `G2/G1`) plutôt qu'un ajustement analytique : la compensation colle exactement au lobe échantillonné (un ajustement type Karis a quelques % d'erreur, qui passeraient tels quels dans le four blanc). Contrôlée contre une intégration brute de `D·V·cos` (±0,01).
- **Échantillonnage** : le lobe est tiré comme le diffus (cosinus) ; le poids du rebond devient `(diffuse + ms (1 − E(μi))) / (1 − p_spec)`, la densité (`bsdf_pdf`) est inchangée (cosinus), `lobe_prob` compte l'albédo du lobe côté diffus **sans le plafonner** : un quasi-miroir garde p_spec ≈ 1 (pas de bruit ajouté). Les rayons d'ombre l'évaluent dans `brdf`.
- **Diélectriques** : la couche diffuse reçoit `1 − spec_albedo − ms_albedo` (au lieu de `1 − spec_albedo`) : le total reste ≤ 1 et le four blanc diélectrique est inchangé.
- Le viewport (`mesh_lit.wgsl`) n'est **pas** modifié : il garde la simple diffusion (le reflet du ciel y est une approximation de toute façon).

### Conséquences
- **Four blanc** (métal blanc) : 0,97–1,02 à toutes les rugosités (avant : 0,92 à 0,5, 0,31 à 1). Un enclos émissif donne la même chose à rugosité 0,6 et 1 : lobe cohérent entre rayons d'ombre et rebonds. Or de rugosité 1 vu de face : `(1,00, 0,58, 0,16)` = `F0·E + F_ms·(1 − E)` calculé à la main.
- Un tirage de plus dans la table par impact et par rayon d'ombre (interpolation bilinéaire) : négligeable devant le BVH.
- Écart connu : `spec_albedo` (ajustement de Karis) sert toujours à répartir diffus / spéculaire et à la probabilité des lobes ; son écart avec l'albédo exact (quelques %) reste dans le diffus des diélectriques (four blanc 0,97–1,02).


## ADR-0048 — Brouillard comme milieu participatif dans le traceur (P7.3)
- **Date** : 2026-11-14
- **Statut** : Accepté (aucune dépendance ajoutée ; format de projet inchangé)

### Contexte
Le brouillard du viewport (ADR-0036) est un voile analytique de post-traitement : pas de diffusion multiple, pas de volume qui reçoive l'éclairage du ciel ou des émissifs, rayons de lumière approchés par des ombres. Le traceur peut faire mieux : le même brouillard, simulé comme un vrai milieu.

### Décision
- **Mêmes paramètres que le viewport** : `PtScene::fog: FogParams` (`space3d-spacekit`), densité `σ(y) = σ_œil · exp(−y/h)` (altitude relative à la caméra, `σ_œil` calculé en `f64` sur le CPU, `fog.rs`). Éteint par défaut ; invalide ⇒ éteint.
- **Distance de diffusion par inversion analytique** (pas de *delta tracking*) : la profondeur optique d'un rayon est une forme fermée (`fog_tau`, miroir de `FogParams::optical_depth`) et son inverse aussi (`fog_distance`) : on tire `τ = −ln(1−u)`, il y a diffusion avant la surface (ou le ciel) si `τ < τ_total`. Une diffusion compte comme un rebond (`bounces`) et pèse `albédo` (la **couleur** du brouillard est son albédo de diffusion : blanc = rien n'est absorbé) ; le passage sans diffusion pèse 1 (la transmittance s'annule avec sa probabilité).
- **Phase de Henyey-Greenstein**, `g = 0,45 × glow` (0–0,9) : le « glow » du viewport devient l'anisotropie (halo autour du soleil), sans terme à part ; échantillonnée exactement (`hg_sample`).
- **Éclairage direct du milieu = celui des surfaces** : `direct`, `direct_env`, `direct_emissive` sont partagés (`in_medium` global privé) : `scatter()` = BRDF × cos sur une surface, albédo × phase dans le brouillard ; `sample_pdf` pour le MIS ; `visibility()` = ombre + **transmittance du brouillard** sur chaque rayon d'ombre (soleil / ciel : jusqu'à l'infini). `survives()` (roulette russe) est partagée avec les surfaces.
- **`sky`** : multiplie la densité le long des rayons qui quittent la scène (1 = la brume continue jusqu'au ciel). **`rays`** n'a pas de sens ici : les rayons de lumière viennent seuls des ombres.
- `pathtrace_fog.wgsl` (nouveau) ; uniform à 15 `vec4` (+ `fog0`, `fog1`). Désactivé, le shader fait exactement le même travail qu'avant (aucun tirage de plus).

### Conséquences
- **Vérifié contre des formes fermées** (`tests/fog.rs`) : sol émissif sous brouillard absorbant = `exp(−τ)` (à la verticale et en oblique, ±5 %) ; diffusion simple du soleil sur un mur noir = intégrale numérique `∫ σ·albédo·phase·E·T_œil·T_soleil dt` (± 4 %, rayon incliné, gradient de densité) ; **four blanc** avec brouillard d'albédo 1 (ciel, sol, boule : 0,96–1,03) ; enclos émissif dans le brouillard à `glow` 0 / 1 / 2 = 1 (0,95–1,04 : NEE, phase, transmittance, MIS d'accord). Mutations : transmittance retirée des rayons d'ombre ⇒ le test du soleil échoue (×4) ; phase échantillonnée en isotrope ⇒ le test de l'enclos échoue (0,92). Faisceaux : une trouée dans un toit éclaire le brouillard (part de lumière 0,85 dans le faisceau contre 0,42–0,59 dans l'ombre) ; capture `docs/screenshots/p7.3-light-shafts.png`.
- Milieu **homogène en x / z** (comme le viewport) : pas de bruit de densité ni de nuages de brume (ROADMAP). Un seul milieu pour toute la scène (pas de volumes locaux) ; la caméra est supposée dans le brouillard ou au-dessus, jamais derrière une interface.
- Le viewport garde son brouillard analytique : les deux ne coïncident qu'approximativement (le glow du viewport est un terme à part, le brouillard du traceur est éclairé par ce qu'il voit ; en l'absence de lumière il est noir, alors que le viewport le teinte quand même).


## ADR-0049 — Couches de matériau dans le traceur : vernis, coque, carte d'émission, damier (suite de P7.1)
- **Date** : 2026-11-14
- **Statut** : Accepté (aucune dépendance ajoutée ; format de projet inchangé)

### Contexte
ADR-0045 laissait de côté ce que le viewport sait faire d'un matériau au-delà de métal / rugosité : vernis (ADR-0032), coque procédurale (ADR-0033), carte d'émission (ADR-0034), damier d'essai. Le traceur doit lire **le même modèle** pour que les deux rendus racontent la même scène.

### Décision
- **Données** : `PtMaterial` reprend les champs du viewport (`clearcoat`, `clearcoat_roughness`, `hull: PtHull`, `emission_map: PtEmissionMap`, `checker`, `uv_scale`) ; entrée de palette de 48 → 112 octets (7 `vec4`, mêmes blocs `hull0/1` et `emap0/1` que le viewport). Le crate ne dépend toujours pas de `space3d-render` : l'application convertit (les structures sont des copies, comme `LightParams` côté lumières).
- **UV** : chaque triangle porte les UV triplanaires de ses trois coins (`Tri::uv`, `FlatMesh::uvs`, unités locales de l'objet) ; le triangle passe de 48 à 80 octets. Les UV sont affines sur un triangle (projection plane) : le shader les interpole par les poids barycentriques de l'impact (`hit_bary`).
- **Même WGSL que le viewport** : `hull.wgsl` et `emission.wgsl` sont inclus tels quels dans le module (avec `noise.wgsl`, `Pbr` et `Material` aux mêmes noms de champs) : une seule implémentation des motifs. `pathtrace_layers.wgsl` fait le lien (UV, damier, `layers()` → surface, normale, émission).
- **Sans dérivées d'écran** : l'empreinte d'un pixel à l'impact (`2·tan(fov/2)/hauteur × longueur du chemin`, élargie en rasant) remplace `dpdx/dpdy` pour l'anti-crénelage des lignes de panneau et le *bump* (les rainures courbent la normale ; la base du plan UV → monde vient des UV des coins, plancher d'un dixième de largeur de ligne pour des normales dérivables). La **carte d'émission est évaluée nette** : les échantillons du pixel la moyennent, et surtout l'échantillonnage explicite des émissifs et les rebonds voient *la même* fonction.
- **Vernis** = 3ᵉ lobe : GGX propre (`c_alpha`), Fresnel de Schlick de F0 4 % × force (`coat_fresnel`), albédo directionnel `force·(0,04·E + F90)` (ajustement de Karis). La base est atténuée du facteur `under = 1 − albédo du vernis` (diffus, spéculaire, diffusion multiple) : conservation d'énergie. Un chemin tire un lobe parmi diffus / spéculaire de base / vernis ; sans vernis, probabilités et tirages sont **ceux d'avant** (bit à bit). Avec : chaque lobe existant garde au moins 10 % des chemins.
- **Émissifs** : `emitted_at` évalue la carte au point tiré par l'échantillonnage explicite ; la liste des triangles pondère par la **moyenne** du motif (`PtEmissionMap::mean`), sans biais puisque la densité de choix d'un point reste `pick / aire`. Le MIS contre les rebonds est inchangé.
- **Normale de rainure** : un rebond qui sortirait par la face géométrique est absorbé ; les décalages de rayons suivent la normale géométrique.

### Conséquences
- **Vérifié** (`tests/layers.rs`) : vernis sur base noire = 4 % × force du ciel (±10 %) ; four blanc avec vernis 0,9–1,02 (le vernis ne crée pas d'énergie ; sans l'atténuation de la base : 1,04, le test échoue) ; reflet du soleil ×10 sur une base mate ; damier = rapport 0,4 ; fenêtres = `fill² × lit` de l'émission (±12 %), plein éclat ×1 dans les fenêtres, `lit = 0` éteint ; **un plafond de fenêtres éclaire le sol comme un plafond uniforme de même moyenne** (±7 % ; avec la carte ignorée au point tiré : ×2,8, le test échoue) ; coque : lignes sombres, saleté, usure, graine.
- Le triangle plus gros (80 octets) coûte de la mémoire sur les grandes scènes (instances aplaties tant que P7.1e n'est pas faite).
- Les passes de données du traceur (P7.5) devront lire la même normale de coque.
- Pas de comparaison numérique viewport ↔ traceur d'un même matériau (les crates sont séparés) : seuls les motifs sont partagés par construction.


## ADR-0050 — Planètes, anneaux et étoiles dans le traceur (suite de P7.1)
- **Date** : 2026-11-14
- **Statut** : Accepté (aucune dépendance ajoutée ; format de projet inchangé)

### Contexte
Le viewport dessine planètes, anneaux et étoiles comme des **sphères et des disques analytiques** avec une surface procédurale (fonction pure de la direction depuis le centre). Les passer en triangles ferait des facettes et des millions de triangles ; l'étoile doit en plus **éclairer** la scène, ce que le viewport ne fait pas (il lui faut une lampe à côté).

### Décision
- **Données** : `PtScene::planets: Vec<PtPlanet>` et `stars: Vec<PtStar>` (paramètres du `spacekit` + matrice du nœud ; rayon = longueur de la 1ʳᵉ colonne, axes = colonnes normalisées, anneau dans le plan `xz`). Jusqu'à `MAX_BODIES` = 32 corps (planètes d'abord), dans un **uniform** (`binding 9`, 192 octets par corps) : un `storage` de plus aurait atteint la limite par défaut de 8. Positions relatives à l'œil comme le reste.
- **Intersection exacte** : sphère (formulation sans annulation : distance du point le plus proche du rayon au centre) et plan de l'anneau, testées pour tous les corps à chaque rayon, en plus du BVH ; la plus proche des deux gagne. Normale lisse, pas de facettes.
- **Même WGSL que le viewport** : `planet.wgsl` et `ring.wgsl` sont scindés — les fonctions pures (`planet_surface`, `cloud_density`, `ring_density`, `ring_bands`…) passent dans `planet_surface.wgsl` / `ring_surface.wgsl`, inclus par le viewport **et** par le traceur, qui déclare un `var<private> obj` du même nom de champs que l'uniform du viewport. Une seule implémentation de la surface (la structure `Surface` du viewport devient `PlanetSurface` pour ne pas heurter celle du traceur). Le shading reprend le viewport : normale courbée par le relief, nuages (blanc + ombre portée vers la lumière principale), lumières de ville sur la face nuit (`lights[0]`, sinon la première étoile).
- **Anneau = opacité stochastique** : à chaque croisement, le rayon (caméra, rebond *ou ombre*) s'arrête avec la probabilité `ring_density(r)` et traverse sinon (au plus 8 traversées par rayon). Sans surcoût de mémoire ni de lobe, les ombres de l'anneau sur la planète (et de la planète sur l'anneau) sortent de la même simulation. La surface de l'anneau est rugueuse, de la couleur de l'anneau, sans spéculaire.
- **Étoile = sphère émissive + lampe** : rayonnement `couleur(T) × intensité × STAR_REFERENCE_DISTANCE²` (10² : une étoile d'intensité 1 éclaire à 10 rayons comme un soleil d'intensité 1, `E = π L (r/d)²`), avec granulation et assombrissement centre-bord du viewport mais **sans** la compression d'affichage (HDR). Échantillonnée par un **cône** (une direction par étoile et par point, formulation stable pour les étoiles lointaines), pondérée par le **MIS** (puissance 2) contre le rebond qui la trouve ; opaque, n'émet que. Participe au brouillard comme les autres lampes.
- **Hors périmètre** : halo d'atmosphère (diffusion Rayleigh / Mie : suite de P7.3), éclat de lentille (compositing), étoiles du ciel, planète à échelle non uniforme (rayon = colonne x), instances (P7.1e).

### Conséquences
- **Vérifié** (`tests/bodies.rs`, `llvmpipe`) : disque d'étoile = rayon et rayonnement attendus (aire ±5 %) ; surface des 4 familles de planètes = `planet_surface` du CPU pour deux orientations (±10 %, relief coupé) ; lumières de ville = intégrale CPU (±4 %) et masquées de jour ; densité et couleur de l'anneau (±7 %) ; ombres du disque et de l'anneau sur un sol (±0,05) ; sol sous une petite étoile = `albédo·L·(r/d)²·limbe` (±6 %) et sous une **grande** étoile = intégrale numérique du cône avec limbe (±4 %, MIS) ; éclipse par une planète ; géométrie devant une étoile. Mutations : MIS retiré côté rebond (les deux tests d'étoile échouent) ou côté lampe (le test de la grande étoile échoue) ; anneau toujours opaque (anneau et ombres échouent) ; rayons d'ombre aveugles aux corps (ombres et éclipse échouent).
- Le coût est linéaire en nombre de corps (≤ 32) à chaque rayon ; sans corps, un test de boucle vide.
- Le viewport est inchangé visuellement (simple déplacement de code WGSL).
- À faire côté application (P7.7) : convertir `NodeKind` planète / étoile en `PtPlanet` / `PtStar`.


## ADR-0051 — Instances et BVH à deux niveaux dans le traceur (suite de P7.1)
- **Date** : 2026-11-14
- **Statut** : Accepté (aucune dépendance ajoutée ; format de projet inchangé)

### Contexte
Jusqu'ici le traceur aplatissait chaque objet en triangles du monde : une ville de 1 000 immeubles issus du même maillage stockait 1 000 fois ses triangles (80 octets chacun) et construisait un BVH de ce volume. Les générateurs (villes, greebles) répètent massivement quelques maillages.

### Décision
- **Regroupement** : les objets qui partagent le même `Arc<FlatMesh>`, les mêmes `face_materials` (`Arc`) et le même matériau deviennent des **instances** d'un arbre du bas (BLAS) construit **une fois dans l'espace du maillage**. Les objets uniques restent aplatis, comme avant, dans une instance « monde » (identité, sans transformation : coût et résultats inchangés pour les scènes sans répétition). Le regroupement se fait par **identité des `Arc`** (pas par contenu) : l'application doit partager les `Arc` de maillages répétés (P7.7). Le matériau fait partie de la clé : il est cuit dans les triangles du BLAS (les rangs d'émission en dépendent).
- **Arbre du haut (TLAS)** : même SAH à casiers (`Bvh::over_boxes`, feuilles d'une instance), sur les boîtes monde des instances (8 coins transformés en `f64`, marge relative 1e-5). Un seul tampon de nœuds : TLAS d'abord (racine = nœud 0), puis chaque BLAS avec des indices **globaux** de nœuds et de triangles (`Bvh::append`).
- **Traversée** (`pathtrace_instances.wgsl`) : à une feuille du TLAS, le rayon (origine et direction **non normalisée**, donc `t` reste la distance monde) est ramené dans l'espace de l'instance par la matrice monde→instance (3 × 4, calculée en `f64` relativement à la caméra), le BLAS est parcouru, et le `Hit` mémorise `(instance, triangle)`. À l'ombrage, `world_tri` replace le triangle dans le monde avec la matrice instance→monde : normales, UV, aires, échelle non uniforme et miroirs (déterminant négatif) sont corrects ; les UV de motif restent ceux du maillage (unités locales).
- **Émissifs** : la liste contient une entrée par **(instance, triangle lumineux)** (32 octets : instance, triangle, cdf, probabilité, **aire monde**). Un triangle lumineux porte son **rang** (1-based) parmi ceux de son BLAS ; les entrées d'une instance se suivent dans l'ordre des rangs depuis sa base, donc l'entrée d'un impact est `base − 1 + rang` (`inst.info.y`). Conséquences : le MIS, l'échantillonnage explicite et la puissance (émission × aire monde) restent exacts pour des instances de tailles différentes. La liste n'est plus triée par puissance : au-delà de `MAX_EMITTERS` (2²⁰), les **dernières instances** ne sont plus échantillonnées explicitement (elles brillent toujours).
- **Rendu** : `Render::triangle_count` = triangles vus par l'image (chaque copie compte), `stored_triangle_count` = triangles stockés, `instance_count`. Nouveau `binding 10` (instances, 112 octets chacune) : le tracé utilise désormais **8 tampons de stockage** (la limite par défaut de wgpu) ; un 9ᵉ demandera de fusionner des tampons.
- **Hors périmètre** : instances imbriquées (instance d'instance), instances à maillage animé, regroupement par contenu, matériau par instance partageant le BLAS (suite possible avec un indicateur « matériau de l'instance »), BLAS partagé entre rendus.

### Conséquences
- **Vérifié** (`tests/instances.rs`, `llvmpipe`) : 5 boîtes étirées / tournées / en miroir = la scène aplatie (écart moyen < 0,004, ombres comprises) avec 14 triangles stockés au lieu de 62 ; grille de 49 cubes de hauteurs différentes aux bonnes positions ; 4 quads lumineux de 2 maillages (rayonnements 20 et 5, échelles et rotations différentes) = somme analytique `ρ/π · Σ L·A·cos·cos/d²` (±6 %) et = scène aplatie (±3 %) ; enceinte lumineuse à instances = four blanc 0,96–1,03, et enceinte à deux maillages d'émission différente = scène aplatie (±2 %) ; 1 000 instances = 12 + 2 triangles stockés. **Mutations** : rayon non ramené dans l'espace de l'instance → comparaison aplatie et enceinte échouent ; triangle non replacé dans le monde → trois tests échouent ; étiquette d'émission sans la base de l'instance → l'enceinte à deux maillages échoue (2,47 contre 2,17). Les 977 tests précédents passent sans modification (l'instance monde ne transforme rien).
- Mémoire : une ville de 1 300 tours = 26 triangles stockés (au lieu de ~16 000).
- Coût : un niveau de plus à traverser (une instance monde seule : un seul test de boîte en plus) ; deux piles de 64 entrées par rayon ; non mesuré sur GPU réel.
- Limite connue : un test de position ne suffit pas à voir une transformation de rayon fausse (la distance ne change pas la couleur d'un plan lisse) ; c'est la comparaison à la scène aplatie, avec ombres, qui la détecte.


## ADR-0052 — Normales lissées dans le traceur (suite de P7.1c)
- **Date** : 2026-11-14
- **Statut** : Accepté (aucune dépendance ajoutée ; format de projet inchangé)

### Contexte
`FlatMesh` ne porte que des normales de face : une sphère de 16 × 8 segments se voyait à facettes dans le traceur, et un vernis lisse ne montrait un reflet net que sur une facette bien orientée.

### Décision
- **Calcul sur le CPU** (`normals.rs::corner_normals`) : les coins de même position sont soudés ; chaque coin reçoit la moyenne des normales des faces voisines **à moins de `PtScene::smooth_angle` degrés de la sienne**, pondérées par l'angle de la face au sommet (les arêtes plus vives restent dures : un cube reste un cube). Coplanaire = toujours compté. Déterministe (la table de soudure n'est jamais parcourue). `smooth_angle = 0` (défaut) = facettes, comme avant ; `DEFAULT_SMOOTH_ANGLE` = 30° est la valeur usuelle, à poser par la conversion de P7.7.
- **Stockage sans nouveau tampon ni octet** : normale en carte octaédrique, 2 × 16 bits = 1 mot par coin, rangée dans les 3 mots libres du triangle de 80 octets (`e2.w`, `uv1.zw`). Le `Tri` WGSL passe de cinq `vec4<f32>` à des membres typés (`e2: vec3`, `n2: u32`, `uv1: vec2`, `n0`, `n1` : u32) pour ne pas faire transiter des motifs binaires par des flottants (NaN / dénormaux). Tout à zéro = triangle à plat (jamais un code valide : `encode` renvoie au moins 1).
- **Espaces** : une instance seule est aplatie sur le CPU (normales portées par l'inverse transposée de la matrice monde, en `f64`) ; un arbre partagé garde ses normales dans l'espace du maillage et `smooth_normal` (`pathtrace_instances.wgsl`) les porte au monde par l'inverse transposée (lignes de la matrice monde→instance). Le sens est celui de l'enroulement : le shader le recale sur la normale géométrique (un miroir inverse l'enroulement), puis sur la face du rayon.
- **Ombrage vs géométrie** : `layers` reçoit la normale lissée (le relief de coque s'y greffe) ; les rayons d'ombre et le rebond restent décalés le long de la normale **géométrique** ; `geo_n` (privé) coupe la lumière venue de derrière le triangle (`cos_term` = min des deux cosinus) ; la conversion de densité de la source émissive utilise la normale géométrique.
- **Hors périmètre** : normale lissée aussi pour les passes P7.5 ; normales fournies par le maillage (importées de glTF) ; adoucissement du terminateur d'ombre (facettes qui se masquent entre elles près du terminateur).

### Conséquences
- **Vérifié** (`tests/smooth.rs`, `llvmpipe`) : sphère de 16 × 8 face à la loi de Lambert sur la vraie sphère (zone loin de la silhouette et du terminateur) : écart moyen 0,012 lissée contre 0,042 à facettes (pire 0,046 contre 0,19) ; face du dessus d'un cube partout égale à Lambert (±3 %, arêtes dures ; mutation seuil 100° → écart 0,69) ; deux copies étirées / tournées / en miroir d'un même maillage = les mêmes objets posés un à un (écart moyen < 0,004 ; mutation « matrice au lieu de l'inverse transposée » → 0,018).
- Aucun surcoût mémoire ; un décodage ×3 et une normalisation par impact lissé.
- Limites connues : la silhouette et les ombres suivent les triangles (un lissage ne cache pas la géométrie) ; près du terminateur, les facettes se masquent entre elles (on voit les facettes de l'ombre propre) ; soudure par position exacte (des sommets presque égaux mais pas identiques ne sont pas soudés).

## ADR-0053 — Débruitage : guides albedo / normale, à-trous intégré, OIDN chargé à l'exécution (P7.4)
- **Date** : 2026-11-14
- **Statut** : Accepté (dépendance directe ajoutée : `libloading` 0.8.9, licence ISC, déjà dans `Cargo.lock` via wgpu ; Intel OIDN reste une bibliothèque **optionnelle**, Apache-2.0, non liée à la compilation)

### Contexte
Un rendu à peu d'échantillons est bruité ; le roadmap veut « OIDN + filtre à-trous de secours » avec albedo et normale. OIDN est lourd (≈ 60 Mo avec TBB et les dispositifs GPU), n'est pas toujours installé, et la CI (Windows comprise) ne doit pas dépendre de lui pour compiler.

### Décision
- **Guides dans le tracé** : `pathtrace.wgsl` retient, pour le premier impact de chaque échantillon, l'albedo (`lay.pbr.albedo`) et la normale d'ombrage ; pour le ciel / une étoile, la couleur vue (albedo) et une normale nulle ; pour une diffusion dans le brouillard, l'albédo du brouillard. Moyennés sur les échantillons (donc anticrénelés). Pour ne pas dépasser **8 tampons de stockage** (limite wgpu), ils vivent dans le **tampon d'accumulation**, désormais de 3 `vec4` par pixel (48 octets : radiance + compte, albedo, normale). `readback.rs` (extrait de `tracer.rs`) : `Render::read_linear` (inchangé pour l'appelant) et `Render::read_features() -> Features`.
- **Filtre à-trous intégré** (`denoise/atrous.rs`, Rust pur, threads `std`, déterministe) : Dammertz 2010, noyau B3 5 × 5, 5 passes (portée ±31 px). La radiance est **divisée par l'albedo** (plancher 0,02), filtrée, puis remultipliée : le filtre lisse l'éclairage, pas la texture. Poids d'un voisin = noyau × arête de luminance (σ = 2 écarts-types locaux d'une variance estimée sur 3 × 3 puis propagée / lissée à chaque passe) × arête de normale (σ 0,25) × arête d'albedo (σ 0,15). Échantillons non finis ou négatifs ramenés à 0.
- **OIDN chargé à l'exécution** (`denoise/oidn.rs`) : `libloading` cherche `$SPACE3D_OIDN_LIB`, puis `libOpenImageDenoise.so.2` / `.so` / `OpenImageDenoise.dll` / `.dylib` (pas de `cfg` d'OS : on essaie chaque nom) ; FFI minimale (10 fonctions de `oidn.h`, signatures vérifiées contre l'en-tête 2.5.1). Filtre `RT` en HDR avec `color` + `albedo` + `normal`, **dispositif CPU** (la mémoire hôte est partagée directement ; un dispositif GPU demanderait des tampons OIDN, et le tracé a déjà rapatrié l'image). Un dispositif et un filtre par exécution (libérés par RAII) : `Oidn` ne garde que la bibliothèque, donc `Send + Sync` sans `unsafe impl`.
- **Repli** : `Denoiser::auto()` prend OIDN si la bibliothèque se charge, sinon l'à-trous (message `tracing`). Si OIDN échoue **sur une image**, `run` journalise un avertissement et lance l'à-trous ; `Denoised::backend` dit lequel a produit l'image. `Denoiser::oidn()` exige OIDN (erreur sinon).
- **Hors périmètre** : dispositif GPU d'OIDN, débruitage en tuiles / progressif pendant le rendu (P7.7), préfiltrage des guides (`cleanAux`), passe de débruitage guidée par la profondeur, option dans l'interface (P7.7), embarquement de la bibliothèque dans les installateurs (Step 10).

### Conséquences
- **Vérifié** (`tests/denoise.rs`, `llvmpipe`, 9 tests) : à-trous sur images synthétiques (erreur ÷ 7 ; raccord de deux demi-plans de même luminance mais d'albedo et de normale différents : 0,012 avec guides contre 0,138 sans ; damier fin retrouvé via l'albedo : 0,02 contre 0,15 sans ; arête visible seulement dans la normale : 0,010 contre 0,022 sans), échantillons NaN / ∞ / négatifs sans effet, déterminisme, taille incohérente = erreur ; le traceur enregistre les bonnes guides (ciel = couleur du ciel et normale nulle, sol vert à normale vers le haut, boule rouge à normale vers la caméra) ; un rendu à 4 échantillons débruité s'approche du rendu à 512 (sol : erreur ÷ 4). Capture : `docs/screenshots/p7.4-denoise.png` (4 échantillons, à-trous, 512 échantillons).
- Mémoire : le tampon d'accumulation triple (un rendu 8K = 1,5 Go au lieu de 0,5 Go ; à surveiller en P7.7, où le rendu par bandes le réduira).
- Limites connues : l'albedo d'un métal est sa couleur de base (pas le reflet suivi, que recommande OIDN pour les miroirs) ; les reflets nets et les ombres douces à 4 échantillons restent tachetés (l'estimation de variance sur 3 × 3 est grossière) ; un seul dispositif OIDN CPU ; le chemin OIDN dépend de la présence de la bibliothèque et de sa version ≥ 2.0.


## ADR-0054 — Atmosphère vue de l'espace et anneau translucide dans le traceur (suite de P7.1d)
- **Date** : 2026-11-14
- **Statut** : Accepté (aucune dépendance ajoutée ; format de projet inchangé)

### Contexte
Le viewport dessine un halo d'atmosphère (`atmosphere.wgsl` : coque, diffusion simple marchée, rougeoiement au terminateur). Le traceur n'en avait pas (ADR-0050 : hors périmètre), et l'anneau vu du côté ombre était noir : une feuille de particules diffuse aussi la lumière qui lui vient de derrière.

### Décision
- **Halo = diffusion simple marchée sur chaque segment de chemin** (`shaders/pathtrace_atmo.wgsl`, `atmosphere_pass`) : tout rayon (caméra, rebond) qui traverse la coque d'une planète est intégré sur 24 pas (point milieu, déterministe : pas de bruit à moyenner) ; le segment s'arrête à la géométrie la plus proche. Le résultat ajoute la lumière diffusée et **atténue ce qui est derrière** (sol, ciel) par la transmittance. Mêmes coque (`atmosphere_shell`), profil de densité `exp(-5 alt)(1 - alt)`, épaisseur optique `2,5 / épaisseur`, teinte `atmosphere_color` rougie au terminateur et facteur 1,3 de la lumière que le viewport : les deux rendus s'accordent.
- **Ajout Rayleigh / Mie** : la phase `0,6 + 0,4 cos²` du viewport est conservée pour la diffusion teintée ; une couche de **Mie** blanche, mince et basse (`exp(-15 alt)`, 0,3 de l'épaisseur optique de Rayleigh, Henyey-Greenstein g = 0,76) éclaire le limbe à contre-jour. Ce ne sont pas des coefficients physiques par longueur d'onde : l'atmosphère reste pilotée par sa force et sa couleur.
- **Lumière du halo** : la lumière principale (`key_light`) = première lampe (soleil : sa radiance ; point : `radiance / d²` ; surface : `radiance · A / (π d²)`), sinon première étoile (`rayonnement · (r/d)² · 0,78`, 0,78 = moyenne du disque assombri au bord). Direction prise au centre de la planète.
- **Corps** : le bloc d'un corps passe de 12 à 13 `vec4` (couleur de l'atmosphère ; rayon de coque dans `planet2.w`, comme le viewport) ; l'uniform reste à 6,6 Ko.
- **Anneau à deux faces** : à chaque impact d'anneau, avec la probabilité `T / (1 + T)` (T = `RING_TRANSMISSION` = 0,5) le chemin prend la face opposée (normale retournée, vue symétrisée par rapport au plan pour que le spéculaire ne s'emballe pas), le poids `1 + T` compensant : la face éclairée reste inchangée et la face à l'ombre reçoit T fois la lumière qui vient de derrière.
- **Hors périmètre** : étoiles du ciel vues par la caméra, planètes à échelle non uniforme (rayon = colonne x), éclipse / ombre d'un autre corps sur le halo, lumière du halo sur le sol (le sol ne reçoit le « ciel bleu » que par les rebonds, sans échantillonnage explicite), atmosphère dans les rayons d'ombre (le sol sous l'air n'est pas rougi au couchant), brouillard interrompant le halo (un événement de diffusion dans le brouillard saute le halo de ce segment), plusieurs coques traversées dans l'ordre des corps et non de la distance.

### Conséquences
- **Vérifié** (`tests/atmosphere.rs`, `llvmpipe`) contre une intégration CPU indépendante (f64, 1 000 pas, moyennée sur 16 sous-pixels) : limbe éclairé de côté, côté nuit éteint, contre-jour, force 1,0, caméra dans l'air, étoile comme source (solide angle), disque vu à travers l'air (`sol · T + halo`, sans rebond), halo de Mie de près ; anneau éclairé par derrière = moitié de la face éclairée. Biais résiduel de la quadrature à 24 pas : +2 à +6 % (point milieu sur un profil raide) pour une tolérance de 8 %. **Mutations** : Mie coupée, transmittance retirée, terminateur ignoré, anneau sans face opposée, vue non symétrisée.
- Le coût d'un rayon qui ne touche aucune coque est une boucle sur les corps (≤ 32) ; un rayon qui en traverse une paie 24 pas.
- Les planètes à atmosphère par défaut (terrestres, gazeuses) changent d'aspect dans le traceur : les tests de surface (`tests/bodies.rs`) mettent `atmosphere: 0`.


## ADR-0055 — Planètes à échelle non uniforme : ellipsoïdes dans le traceur (suite de P7.1d)
- **Date** : 2026-11-14
- **Statut** : Accepté (aucune dépendance ajoutée ; format de projet inchangé)

### Contexte
Une planète du traceur était une sphère de rayon « longueur de la première colonne » de la matrice de son nœud (ADR-0050) : une échelle non uniforme étirait l'objet dans l'éditeur sans effet sur l'image. Un monde aplati, une lune écrasée, un anneau qui suit l'équateur d'un tel monde ne se calculaient pas.

### Décision
- **Ellipsoïde = sphère unité dans « l'espace unité »** : le vecteur monde est ramené sur les axes du corps puis divisé par les **demi-axes** (longueurs des trois colonnes ; `semi` : 14ᵉ `vec4` du bloc, `to_unit` dans `pathtrace_bodies.wgsl`). L'intersection y est celle de la sphère unité, avec **la même abscisse le long du rayon** (l'étirement est linéaire) : aucune distance à reconvertir, ombres et éclipses (qui passent par `sphere_hit`) suivent sans autre changement.
- **Normales par l'inverse transposée** (`surface_normal` : `normale_unité / demi-axes`, puis axes du monde). La **carte de surface** (couleur, relief, nuages, lumières de ville) est lue par la **direction du point dans l'espace unité** : l'ellipsoïde porte la carte de la sphère, étirée avec lui (comme le ferait un maillage mis à l'échelle). Le relief plie la normale dans l'espace unité avant le retour au monde.
- **Anneau** : dans le plan équatorial `xz` ; son rayon est `√((x/a)² + (z/c)²)` en « rayons de planète », donc une **ellipse** quand `a ≠ c` ; l'épaisseur de l'axe `y` n'y compte pas.
- **Atmosphère** : la coque est l'ellipsoïde multiplié par `shell` (le même rapport qu'avant) ; le rayon est marché dans l'espace unité, la hauteur `alt` s'y mesure, et l'**épaisseur monde** de la coque vers un point est `(shell − 1) · |demi-axes · direction|` (plus mince aux pôles d'un monde aplati, la densité par unité de longueur monte d'autant). Pour une sphère, tout se réduit à la formule d'avant. Le terminateur utilise la normale de l'ellipsoïde.
- **Étoiles** : restent des sphères (rayon = première colonne), l'échantillonnage en cône suppose un disque rond. `centre.w` = plus grand demi-axe (rayon englobant).
- **Cisaillement** : ignoré (les axes sont les colonnes normalisées, supposées orthogonales) ; une matrice dégénérée (un demi-axe nul ou infini) fait écarter la planète.

### Conséquences
- **Vérifié** (`tests/ellipsoids.rs`, `llvmpipe`) : aire et largeur / hauteur de la silhouette d'un ellipsoïde noir sur un ciel de 1 contre la forme close (cône tangent : `a / √(d² − c²)`, trois orientations dont une qui met un axe long en profondeur), éclairage = `albédo(direction unité) · cos(normale de l'ellipsoïde)` pour deux types de planète tournée, anneau d'un monde étiré = anneau du même monde tourné d'un quart de tour (et placé sur l'ellipse, pas sur le cercle du plus grand axe), extension de la coque d'un monde aplati (rapport 0,5) et **opacité du halo contre une intégration CPU** (f64, 4 000 pas, 36 sous-pixels : pôles et équateur à 7 %). Mutations : étirement ignoré dans l'intersection, normale sans inverse transposée, carte lue par la normale, anneau au plus grand axe, épaisseur de coque uniforme : chacune fait échouer un test.
- **Non couvert** : le terminateur du halo d'un ellipsoïde (normale de l'ellipsoïde remplacée par la direction radiale : aucun test ne l'attrape).
- **Écart avec le viewport** : le viewport dessine toujours une sphère de rayon « première colonne » (`sphere.wgsl`) : un nœud étiré n'y paraît pas ellipsoïdal. À placer au ROADMAP (impostor d'ellipsoïde).
- Le coût d'un rayon contre une planète passe de ~10 à ~25 opérations (deux produits en plus, une division).

## ADR-0056 — Étoiles du ciel vues par la caméra dans le traceur (suite de P7.1d)
- **Date** : 2026-11-14
- **Statut** : Accepté (aucune dépendance ajoutée ; format de projet inchangé)

### Contexte
Le viewport dessine un champ d'étoiles procédural (`sky.wgsl` : `star_layer`, deux couches) ; le traceur ne montrait que la nébuleuse (ADR-0046) : le ciel d'une image tracée était vide là où le viewport était étoilé.

### Décision
- **Même ciel que le viewport** : `star_layer` est porté dans `pathtrace_env.wgsl` à l'identique (cellules d'une grille 3D, une étoile par cellule, mêmes hachages, teinte, éclat, couches 70 / 24, graine = `seed_offset`), `env_radiance` l'ajoute à la nébuleuse. `WorldParams::star_density` / `star_brightness` voyagent dans les voies `w` libres des deux premières couleurs de la palette (`env::params`) : pas de nouveau tampon (le tracé est à la limite de 8 tampons de stockage).
- **Taille du point** : le viewport la prend aux dérivées d'écran (`|dpdx| + |dpdy|` = 2 pixels). Le traceur n'en a pas : l'empreinte vient de la caméra, `4 · échelle · tan(fov / 2) / hauteur`. Comme le viewport, une étoile garde donc une taille **fixe en pixels** (≈ 2 pixels de large) quelle que soit la résolution ; l'anticrénelage vient de la moyenne des échantillons décalés. Comme dans le viewport aussi, la lueur est coupée là où sa cellule finit (gênant seulement quand l'empreinte est une bonne part d'une cellule, soit un très faible nombre de pixels pour le champ).
- **Vues par la caméra seulement** : les étoiles n'éclairent rien (`lighting` = faux) : trop petites et trop faibles pour compter, et les échantillonner n'ajouterait que du bruit. Conséquence : elles ne se voient pas dans un reflet de miroir (un rebond compte comme éclairage). Ce qui passe devant (corps, maillage, halo d'atmosphère, brouillard) les cache ou les atténue sans code de plus : elles sont ajoutées à la radiance du ciel, après `through`.
- **Hors périmètre** : étoiles dans les reflets, éclat de lentille (compositing), étoiles colorées par des `StarParams` de la scène (ce sont des corps, ADR-0050).

### Conséquences
- **Vérifié** (`tests/stars.rs`, `llvmpipe`) : une étoile isolée choisie par un **port CPU** de la disposition des cellules (hachage, teinte, éclat) a le **flux** `éclat · teinte · π · (2 · 0,9)²` (±5 %, trois canaux) et se trouve au centre ; la taille en pixels ne dépend pas de la résolution (±4 %) ; l'éclat ×2 double le flux, densité ou éclat 0 = ciel noir exact ; même graine = même image bit à bit, autre graine = autre ciel ; **un sol sous un ciel d'étoiles de densité 1 et d'éclat 4 reste noir** ; une boule noire cache les étoiles. **Mutations** : empreinte de pixel ÷ 2 (test de flux), étoiles comptées comme éclairage (sol éclairé, boule trouée).
- `tests/lighting.rs` : le test « la caméra voit la nébuleuse comme le viewport » met `star_density: 0` (il compare la nébuleuse seule).
- Coût : deux couches de hachage par rayon qui quitte la scène (≈ 10 hachages), nul si densité ou éclat valent 0 ou sans monde.

## ADR-0057 — Éclipse d'un autre corps sur le halo d'atmosphère (suite de P7.1d)
- **Date** : 2026-11-14
- **Statut** : Accepté (aucune dépendance ajoutée ; format de projet inchangé)

### Contexte
Le halo marché (ADR-0054) recevait la lumière principale sans se demander si un corps s'interposait : la lune qui passe devant le soleil laissait un halo plein sur la planète qu'elle éclipse, alors que la surface de cette planète était bien dans l'ombre (les rayons d'ombre voient les corps).

### Décision
- **Un facteur d'éclipse par pas de marche** (`eclipse`, `pathtrace_atmo.wgsl`) : chaque corps éclipsant est un ellipsoïde, donc la sphère unité dans son espace (ADR-0055) ; la droite du point d'air vers la lumière y passe à `|q|` du centre, et la part de lumière qui passe est `smoothstep(1 − w, 1 + w, |q|)`. Le point à l'intérieur d'un corps est dans le noir ; un corps situé de l'autre côté du point que la lumière ne fait pas d'ombre (la distance au point le plus proche est bornée à 0).
- **Pénombre** : `w = rayon angulaire de la lumière × distance au corps / demi-axe moyen` (au moins 0,02 : bord net mais sans escalier entre deux pas). Rayon angulaire : demi-diamètre du soleil (`size`, en degrés), `rayon / distance` d'une étoile, 0 pour une lampe ponctuelle ou surfacique.
- **Filtre par halo** (`shadow_casters`) : un masque de 32 bits, calculé une fois par planète, retient les corps dont le cylindre d'ombre (élargi de la pénombre) peut toucher la coque ; la boucle de pas n'itère que sur ces bits, et ne coûte rien sans éclipseur. La planète elle-même (sa nuit relève du terminateur) et l'étoile qui est la lumière en sont exclues.
- `Key` porte pour cela `radius`, `dist` (1e30 pour un soleil) et `star` (le corps, sinon `NO_BODY`).
- **Hors périmètre** : l'ombre d'un **anneau** sur le halo (opacité stochastique, à traiter avec une transmittance moyenne) ; l'ombre portée sur le halo par le halo d'une autre planète ; la direction vers la lumière est prise au centre de la planète (comme le reste du halo), pas à chaque point.

### Conséquences
- **Vérifié** (`tests/eclipses.rs`, `llvmpipe`) : une grosse boule entre le soleil et la planète éteint le halo (< 2 %) ; une boule dont le bord rase l'équateur éteint la moitié nord (< 5 %) sans toucher le sud (3 %) ; un corps derrière la planète ou loin de l'axe de la lumière ne change rien (1 %) ; le bord de l'ombre s'étale sur ≤ 3 lignes pour un soleil ponctuel et sur ~12 lignes pour une étoile de rayon angulaire 0,05 (attendu ~14, tolérance 50 %). **Mutations** : éclipse retirée, pénombre ignorée, borne `t ≥ 0` et filtre de direction retirés ensemble (chacun seul est rattrapé par l'autre).
- La surface et le halo se calculent différemment (rayon d'ombre tiré dans un cône / bord adouci analytique) : le bord de l'ombre sur le halo est lisse, celui sur le sol bruité puis moyenné ; ils s'accordent en moyenne, pas échantillon par échantillon.

## ADR-0058 — Lumière du halo pour le sol : extinction chromatique et échantillonnage du ciel (suite de P7.1d)
- **Date** : 2026-11-14
- **Statut** : Accepté (aucune dépendance ajoutée ; format de projet inchangé)

### Contexte
Le halo (ADR-0054) ne s'ajoutait qu'à ce que voit un rayon : un sol dans l'air (un maillage posé sur une planète) ne recevait le ciel que par hasard, par les rebonds, et son soleil n'était ni atténué ni rougi par l'air qu'il traverse (pas de couchant). La transmittance du halo était grise.

### Décision
- **Extinction par couleur** : l'air éteint `teinte / moyenne(teinte) × optique_Rayleigh + optique_Mie` (la teinte de l'atmosphère, donc le bleu part le premier ; Mie reste neutre). Elle remplace la transmittance grise **partout** (`AtmoPass.trans` est un `vec3`) : ce qui se trouve derrière un halo (sol, étoiles, ciel) prend lui aussi la teinte chaude, comme la lumière qui arrive au sol, et NEE et rebonds restent cohérents.
- **`air_transmit(x, l, reach)`** : part de la lumière d'une lampe, du soleil ou d'une étoile qui franchit les coques entre le point `x` et la lumière (même marche à 24 pas que le halo, sans diffusion : `atmosphere_march(…, scattering = false)`). Appliquée dans `direct` et `direct_star`.
- **`direct_sky`** : pour un point de maillage dans une coque (`sky_of`), une direction tirée dans un mélange moitié sphère uniforme, moitié lobe de Mie autour de la lumière (`sky_sample`, `sky_pdf`), le halo marché le long de ce rayon jusqu'à ce qu'il rencontre (un `trace`), pondéré par l'heuristique de puissance **contre le rebond** qui aurait pu tirer la même direction : le halo trouvé par le rebond suivant est multiplié par `pb² / (pb² + ps²)` (`prev_sky`). Les deux estiment la même intégrale (halo × BRDF × cosinus).
- **Périmètre** : `air_lit` est faux pour les corps (planète, anneau) : ils restent éclairés comme dans le viewport (leur ombrage connaît déjà leur atmosphère) et ne reçoivent ni filtre ni échantillonnage du ciel. Pas d'échantillonnage du ciel dans le brouillard (un événement de diffusion couperait le segment que mesure le rebond) ni sans lumière.

### Conséquences
- **Vérifié** (`tests/skylight.rs`, `llvmpipe`, sol de 100 % de diffusion mat sur une planète de rayon 50) contre un modèle CPU indépendant (400 pas, soleil dimmé + halo intégré sur l'hémisphère + air caméra → sol) : soleil à 60° (≤ 3 %), à 4° (≤ 7 % ; le biais est celui de la quadrature à 24 pas), à −3° (ciel seul) ; un sol au-dessus de la coque reste inchangé (2 %) ; le rapport rouge / bleu à 4° dépasse 1,5 fois celui à 60°. **Mutations** : MIS retiré (double comptage), échantillonnage retiré, `air_transmit` retiré, extinction grise : chacune fait échouer ≥ 2 tests. `tests/atmosphere.rs` vérifie désormais les trois canaux du « sol vu à travers l'air ».
- Les planètes vues de l'espace ne changent pas d'aspect (seule la couleur de ce qui se voit à travers leur halo vire au chaud).
- Coût : un `trace` et une marche de halo de plus par sommet de chemin dans l'air, plus une marche d'extinction par lumière. Non mesuré.
- Limites : un sommet de chemin à la dernière profondeur échantillonne le ciel sans le rebond qui l'équilibre (comme `direct_star`) ; la direction de la lumière du ciel est celle du point, celle du halo celle du centre de la planète ; la lumière du soleil ne dépend pas de la planète éclipsée entre le sol et le soleil par un halo (seulement par son corps).

## ADR-0059 — Ombre de l'anneau sur le halo de sa planète (suite de P7.1d)
- **Date** : 2026-11-14
- **Statut** : Accepté (aucune dépendance ajoutée ; format de projet inchangé)

### Contexte
Les rayons d'ombre voient l'anneau (opacité stochastique, ADR-0050) : le sol et la surface de la planète portent son ombre. Le halo marché (ADR-0054, ADR-0057) l'ignorait : sous le plan de l'anneau, l'air restait pleinement éclairé alors que le sol dessous était rayé d'ombre.

### Décision
- **Une transmittance moyenne par pas de marche** (`ring_shadow`, `pathtrace_atmo.wgsl`) : la droite du point d'air vers la lumière coupe le plan de l'anneau une seule fois ; la lumière qui passe est `1 − ring_density(r)` au point de coupe (`r` en rayons de planète, ellipse comprise, comme `ring_radius`). C'est l'espérance de ce que tirent les rayons d'ombre, sans bruit : la marche reste déterministe.
- Un point au-dessus du plan par rapport à la lumière (coupe derrière lui) ou plus loin que la lampe n'est pas ombré ; une lumière dans le plan de l'anneau (`|n·l| < 1e-4`) le voit par la tranche : pas d'ombre.
- Appliqué au facteur `lit` du pas, avec l'éclipse. `use_body` pose le bloc planète privé que lit `ring_density`.
- **Hors périmètre** : l'ombre de l'anneau **d'une autre planète** sur ce halo (l'éclipse ne connaît que les sphères / ellipsoïdes) ; la pénombre du disque de la lumière sur l'anneau (flou négligé : le soleil étale l'ombre sur quelques centièmes de rayon, moins que les bandes) ; l'ombre de l'anneau sur le halo **dans le viewport** (`atmosphere.wgsl` n'en a pas : les deux rendus divergent ici) ; le filtre d'air ignore l'anneau (le soleil vu d'un maillage au travers de l'anneau est déjà traité par les rayons d'ombre).

### Conséquences
- **Vérifié** (`tests/ring_shadow.rs`, `llvmpipe`) : caméra dans le plan de l'anneau (anneau invisible, seul le halo compte), soleil à 25° au-dessus : moitié sud du halo = 0,559 contre 0,544 pour une intégration CPU indépendante (3 %), 36 % du halo sans anneau ; moitié nord inchangée (< 3 %) ; soleil dans le plan : aucun effet. **Mutation** : appel retiré → le test d'ombre échoue.
- Le coût ajouté (un plan, deux bruits de valeur) ne touche que les planètes à anneau, par pas de la marche diffusante.

## ADR-0060 — Impostor d'ellipsoïde dans le viewport (suite de P7.1d)
- **Date** : 2026-11-14
- **Statut** : Accepté (aucune dépendance ajoutée ; format de projet inchangé)

### Contexte
Le traceur dessine une planète à échelle non uniforme comme un ellipsoïde (ADR-0055) ; le viewport, lui, intersectait toujours une **sphère** de rayon « longueur de la première colonne » (ADR-0031) : un nœud étiré y paraissait rond, et ne ressemblait pas au rendu final.

### Décision
- **Même méthode que le traceur** : les colonnes de la matrice du nœud sont les axes du corps et leurs longueurs les demi-axes ; le rayon est résolu dans « l'espace unité » (`to_unit` : projection sur les axes puis division par les demi-axes), où le corps est la sphère unité et où les distances le long du rayon ne changent pas (`shaders/sphere.wgsl`, `sphere_near`, `sphere_pixel`). Un nœud écrasé sur un axe (demi-axe nul) ne dessine rien.
- **Précision à toute échelle** : `obj.params.w` devient l'altitude de l'œil **dans l'espace unité** (`|œil − centre|` mesuré dans cet espace, moins 1, en `f64` côté CPU : `eye_altitude`, `mesh.rs`), de sorte que `q = alt (2 + alt)` reste exact. Pour une sphère c'est l'ancienne altitude divisée par le rayon : les tests de grandes échelles (P4.7) passent sans changement.
- **Normale** : `world_normal(dir)` (inverse transposée de la matrice, déjà celle des maillages) est la normale de l'ellipsoïde ; la **carte de surface** se lit par la direction dans l'espace unité (comme le traceur). La direction de la lumière est ramenée dans cet espace (`to_unit(l)`, planète et anneau : l'ombre de la planète sur l'anneau et de l'anneau sur la planète sont des cylindres parallèles, donc des cylindres dans l'espace unité).
- **Atmosphère** (`atmosphere.wgsl`) : la coque est la sphère de rayon `shell` dans l'espace unité ; la hauteur `alt` s'y mesure et l'épaisseur monde vers un point est `(shell − 1) · |demi-axes · pu| / |pu|` (même formule que `pathtrace_atmo.wgsl`).
- **Étoiles** : elles restent rondes (rayon = première colonne, comme dans le traceur) : `object_bytes` remplace la matrice d'une étoile par celle dont les trois axes ont la longueur du premier.
- L'anneau, dessiné par un quad transformé par la matrice, était déjà elliptique.
- **Hors périmètre** : cisaillement (ignoré) ; relief et nuages lus par la direction de l'espace unité (ils s'étirent avec le corps, comme dans le traceur) ; les ombres projetées sur le halo (éclipse, anneau) n'existent pas dans le viewport.

### Conséquences
- **Vérifié** (`crates/space3d-render/tests/ellipsoid.rs`, `llvmpipe`) : silhouette d'un ellipsoïde de demi-axes (3, 1,2, 2) vu à 12 : 59,0 × 24,0 px contre 58,8 × 23,5 par la forme close (cône tangent), aire à 1 % ; tourné de 30° autour de l'axe de visée : 52,0 × 36,0 contre 52,2 × 35,7 ; le halo d'un monde aplati dépasse 2,7 fois plus sur l'axe long (attendu 2,5) ; une étoile écrasée garde son disque rond. **Mutation** : matrice d'étoile non arrondie → le test d'étoile échoue. Les tests existants du crate passent (planètes, atmosphère, étoiles, anneaux, passes, grandes échelles).
- Non couvert : le terminateur du halo d'un ellipsoïde (aucun test ne l'attrape, comme dans le traceur) ; comparaison pixel à pixel viewport / traceur.

## ADR-0061 — Ombre de l'anneau d'une autre planète sur un halo (suite de P7.1d)
- **Date** : 2026-11-14
- **Statut** : Accepté (aucune dépendance ajoutée ; format de projet inchangé)

### Contexte
L'éclipse (ADR-0057) ne connaissait que les ellipsoïdes ; l'ombre d'un anneau (ADR-0059) n'était calculée que pour l'anneau de la planète elle-même. Le halo d'un monde situé sous l'anneau d'un géant voisin restait donc pleinement éclairé, alors que son sol portait l'ombre (rayons d'ombre).

### Décision
- **`eclipse` appelle `ring_shadow`** pour chaque corps du masque qui a un anneau (le point d'air relatif à son centre) : même transmittance moyenne `1 − ring_density` que pour l'anneau propre, dans le même facteur `lit`.
- **`shadow_casters`** mesure un corps annelé par l'étendue de son anneau (`rayon maximal × bord extérieur`) au lieu de sa seule sphère ; la sphère exacte reste évaluée dans `eclipse` (bornes seulement conservatrices).
- **`ring_shadow` pose lui-même le bloc planète** (`use_body`) : le bloc privé lu par `ring_density` change d'un corps à l'autre au sein d'une même marche.
- **Hors périmètre** : l'ombre de l'anneau (et l'éclipse) sur le halo **du viewport** (`atmosphere.wgsl`) ; la pénombre de la lumière étalée sur l'anneau ; l'ombre d'un anneau sur l'anneau d'un autre (rayons d'ombre seulement).

### Conséquences
- **Vérifié** (`tests/ring_shadow.rs`, `llvmpipe`) : monde nu sous un géant annelé (rayon 2, anneau 2,8 à 5,2, soleil incliné de 22°) : halo 1,368 contre 1,345 pour l'intégration CPU (2 %), 31 % du halo sans anneau ; sans anneau le halo est celui du modèle nu (1 %) ; anneau du côté opposé à la lumière : aucun effet (3 %). **Mutations** : appel retiré, étendue de l'anneau ignorée dans le masque : le test échoue dans les deux cas.
- Coût : un plan et deux bruits de valeur par pas pour chaque corps annelé retenu dans le masque.

## ADR-0062 — Ombre de l'anneau sur le halo de sa planète dans le viewport (suite de P7.1d)
- **Date** : 2026-11-14
- **Statut** : Accepté (aucune dépendance ajoutée ; format de projet inchangé)

### Contexte
Le traceur ombre le halo d'une planète avec son anneau (ADR-0059) ; le halo du viewport (`atmosphere.wgsl`) restait pleinement éclairé sous l'anneau : les deux rendus divergeaient.

### Décision
- **`ring_light(pu, to_light)`** dans `shaders/atmosphere.wgsl` : dans l'espace unité de la planète (ADR-0060) le plan de l'anneau est `y = 0` et ses rayons sont en rayons de planète ; la droite du point d'air vers la lumière (direction ramenée dans l'espace unité, `to_unit(l)`, une transformation linéaire donc une droite) coupe ce plan une fois, et la lumière qui passe est `1 − ring_density(r)` — la même densité (`ring_surface.wgsl`) que le traceur. Multiplié au facteur `lit` de chaque pas de la marche. Lumière dans le plan (`|n·l| < 1e-4`) ou point du côté de la lumière : pas d'ombre. La lumière est à l'infini dans le viewport : pas de limite de distance.
- **Hors périmètre** : l'éclipse par un autre corps et l'ombre de l'anneau d'une **autre** planète sur ce halo (le shader du viewport ne connaît que l'objet qu'il dessine ; il faudrait lui passer les autres corps) ; la pénombre du disque de la lumière sur l'anneau.

### Conséquences
- **Vérifié** (`crates/space3d-render/tests/ring_halo.rs`, `llvmpipe`) : caméra dans le plan de l'anneau (anneau invisible), lumière à 25° du plan : moitié du halo du côté de la lumière inchangée (64335 / 64335), moitié opposée à 60 % (27041 / 44802) ; lumière dans le plan : halo inchangé (1 %). **Mutation** : appel retiré → le test d'ombre échoue. Pas de comparaison à un modèle CPU de la marche (seulement la structure : quelle moitié, quel sens).
- Coût : un plan et deux bruits de valeur par pas pour les planètes à anneau seulement.

## ADR-0063 — Éclipse et ombre d'anneau d'un autre corps sur le halo du viewport (suite de P7.1d)
- **Date** : 2026-11-14
- **Statut** : Accepté (aucune dépendance ajoutée ; format de projet inchangé)

### Contexte
Le traceur ombre le halo d'une planète par les autres corps (ADR-0057) et par leurs anneaux (ADR-0061) ; le halo du viewport (`atmosphere.wgsl`) ne connaissait que son propre objet (anneau propre : ADR-0062) et restait pleinement éclairé derrière une lune ou sous l'anneau d'un géant voisin.

### Décision
- **Bloc « éclipseurs » dans les globales** (`Globals::casters`, 8 entrées de six `vec4` : trois axes, centre relatif à l'œil, `ring0`, `planet0` du corps ; `casters.rs`) : les 8 premiers corps (planètes et étoiles) de l'ordre de dessin. Une étoile reste ronde (`round`), comme dans le traceur.
- **Masque par planète** : `Casters::mask` met un bit par corps dont le cylindre d'ombre (élargi de la pénombre) peut toucher la coque de la planète ; il est écrit dans le quatrième mot libre de `atmo` du bloc objet (`atmo.w`, exact en `f32` jusqu'à 8 bits). Même test que `shadow_casters` du traceur, lumière à l'infini ; un corps annelé compte avec l'étendue de son anneau ; la planète elle-même est exclue (sa nuit = le terminateur, son anneau = `ring_light`, ADR-0062).
- **`eclipse(x, l, mask)`** dans `atmosphere.wgsl`, appelée à chaque pas de la marche et multipliée à `lit` : ellipsoïde = sphère unité dans l'espace du corps (`caster_unit`), bord `smoothstep` de largeur `max(rayon de la lumière · distance · 3 / somme des demi-axes, 0,02)` ; anneau : plan `axis1`, `1 − ring_density_at(rayon dans l'espace unité)`, la même densité moyenne que le traceur. Rayon angulaire de la lumière **constant** (0,0047, un Soleil) : le viewport n'a qu'une lumière directionnelle.
- **`ring_surface.wgsl`** : `ring_bands_at` / `ring_density_at` prennent les blocs `ring0` et `planet0` **entiers** en argument (`ring_density` et `ring_bands` en sont les enveloppes sur `obj`). Les passer en `vec3` (`planet0.yzw`) décalait `planet0.y` en `off.x` : la fente de l'anneau bougeait et `tests/bodies.rs` du traceur l'a attrapé.
- **Hors périmètre** : plus de 8 corps (les suivants n'ombrent pas) ; la pénombre ne dépend pas de la taille des lumières de la scène ; ni la surface des planètes ni leurs anneaux ne reçoivent l'éclipse (le viewport les ombre par les cartes d'ombre) ; ombre de la planète sur l'anneau d'un autre.

### Conséquences
- **Vérifié** (`crates/space3d-render/tests/eclipse_halo.rs`, `llvmpipe`, lumière ajoutée au ciel sur les pixels que ni l'un ni l'autre corps ne couvre) : une lune de rayon 4 sur la ligne vers la lumière : halo 0 sur 123 956 ; derrière la planète ou à côté de la ligne : inchangé (< 1 %) ; l'anneau d'un petit corps (bande la plus dense, lumière à 55° du plan) : 99 903 sur 123 956 (81 %) ; lumière dans le plan de l'anneau : inchangé. **Mutations** : anneau ignoré → le test d'anneau échoue ; sphère ignorée → le test d'ombre échoue. 3 tests unitaires dans `casters.rs` (taille du bloc, camera-relatif, masque, étendue de l'anneau).
- **Non couvert** : comparaison à un modèle CPU de la marche (le test compare avec / sans l'autre corps, pas à une valeur absolue) ; pénombre ; ellipsoïde étiré comme éclipseur ; plus de 8 corps.

## ADR-0064 — Éclipse du viewport au-delà de 8 corps : les plus gros vus de l'œil (suite de P7.1d)
- **Date** : 2026-11-14
- **Statut** : Accepté (aucune dépendance ajoutée ; format de projet et disposition des globales inchangés)

### Contexte
Le bloc « éclipseurs » (ADR-0063) tient 8 corps et prenait les 8 premiers dans l'ordre de dessin : dans une scène plus fournie, une lune en travers de la lumière pouvait ne pas ombrer un halo parce qu'elle était dessinée après huit autres corps, lointains.

### Décision
- `Casters::new(objects, eye)` : avec plus de 8 planètes / étoiles, on garde les 8 dont la taille apparente (rayon, anneau compris, sur distance à l'œil) est la plus grande ; ce sont les plus proches et les plus gros, donc les ombres qui se voient le plus. Égalité : l'objet dessiné en premier (tri stable), pour que le choix ne bascule pas d'une image à l'autre.
- Les corps retenus reprennent l'ordre de dessin ; les bits du masque par planète (`atmo.w`) et le shader sont inchangés.
- **Limite connue** : le choix est global à l'image (l'œil), pas par planète ; un halo lointain peut perdre un éclipseur proche de lui mais éloigné de l'œil. Une sélection par planète demanderait un bloc par objet.

### Conséquences
- **Vérifié** : test unitaire (10 corps : les deux plus lointains tombent, l'ordre est gardé, un grand corps lointain l'emporte sur un petit proche) ; `tests/eclipse_halo.rs::a_body_in_the_way_still_counts_among_more_than_eight` (`llvmpipe`, 9 petits corps lointains puis la lune : halo 0 sur 123 956 ; **mutation** : choix par ordre de dessin → 123 956 / 123 956, le test échoue).
- **Non couvert** : sélection par planète ; GPU réel ; Windows.

## ADR-0065 — Pénombre de l'éclipse du viewport selon la lumière de la scène (suite de P7.1d)
- **Date** : 2026-11-14
- **Statut** : Accepté (aucune dépendance ajoutée ; format de projet inchangé ; bloc objet du viewport : +1 `vec4`)

### Contexte
Le halo du viewport et l'éclipse (ADR-0063/0064) n'utilisaient que la lumière clé du monde, avec un rayon apparent constant (0,0047, un Soleil). Les lumières de la scène (soleil, ponctuelle, zone, étoiles converties en lumières ponctuelles par l'interface) ne servaient qu'aux maillages ; le traceur, lui, prend la première lumière (ADR-0057).

### Décision
- `halo_light.rs` : la lumière d'une planète est **la première lumière valide de la scène**, vue du centre de la planète : soleil = sa direction et son diamètre ; boule (ponctuelle, étoile) = direction vers son centre, rayon / distance ; rectangle = disque de même aire / distance (borné à 1, ~45°). Sans lumière (ou lumière sur le centre) : la lumière clé du monde et 0,0047, comme avant.
- Le bloc objet porte une 14ᵉ `vec4` `halo` (direction, tangente du rayon apparent) ; `mesh_lit.wgsl` en tire `body_light()` / `body_light_radius()` (repli sur `g.light` si la direction est nulle). `planet.wgsl` (nuit des villes, décalage de l'ombre des nuages, ombre de l'anneau sur la planète), `ring.wgsl`, `atmosphere.wgsl` (terminateur du halo, `ring_light`, `eclipse`) et `aov.wgsl` l'utilisent ; `eclipse` reçoit le rayon de la lumière au lieu de la constante, et `Casters::mask` élargit le cylindre d'ombre avec lui.
- `Halo { mask, dir, radius }` remplace le masque seul dans `slots::blocks`.
- **Limites connues** : la lumière **éclairante** des maillages et des surfaces de planètes (`shade`, le PBR) reste la clé du monde plus toutes les lumières de la scène ; seuls le halo, l'anneau, la nuit des villes et l'ombre de l'anneau suivent la première lumière. La couleur / l'intensité du halo restent celles de la clé du monde (seuls direction et taille viennent de la lumière de la scène). Direction prise au centre de la planète (comme le traceur). Seule la première lumière compte (pas de pénombre multiple). Pas encore d'éclipse sur la surface des planètes et leurs anneaux.

### Conséquences
- **Vérifié** : tests unitaires de `halo_light` (soleil, boule plus petite de loin, rectangle, lumière sur le centre / autour) ; `tests/halo_light.rs` (`llvmpipe`) : lueur des villes côté nuit selon la lumière (41 041 / 1 007, puis 2 349 / 11 251), ombre de la lune sur le halo : 57 211 avec un soleil de 0,5°, 71 602 avec 20° (halo nu : 123 956). **Mutations** : rayon constant dans `eclipse` → le test de pénombre échoue ; `planet.wgsl` sur `g.light` → le test de la nuit échoue.
- **Non couvert** : GPU réel ; Windows ; lampe ponctuelle proche (seule la formule est testée) ; plusieurs lumières.

## ADR-0066 — Éclipse sur la surface des planètes et leurs anneaux dans le viewport (suite de P7.1d)
- **Date** : 2026-11-14
- **Statut** : Accepté (aucune dépendance ajoutée ; format de projet et disposition des blocs inchangés)

### Contexte
L'éclipse du viewport (ADR-0063/0064/0065) n'ombrait que le halo des planètes. Leur sol et leur anneau, eux, ne connaissaient que leur propre ombre (terminateur, anneau sur le sol, planète sur l'anneau) : une lune devant le soleil ou l'anneau d'un géant voisin ne les assombrissait pas, contrairement au traceur (rayon d'ombre vers la lumière contre tous les corps).

### Décision
- **`shaders/eclipse.wgsl`** (nouveau) : `caster_unit` et `eclipse` sortent d'`atmosphere.wgsl` pour être partagés par le halo, `planet.wgsl` et `ring.wgsl`. Le calcul est inchangé (sphère / ellipsoïde à bord de pénombre + anneau du corps).
- **Sol** (`planet.wgsl`) : `sun` (déjà modulé par l'ombre de l'anneau propre) est multiplié par `eclipse(px.rel, l, masque, rayon de la lumière)` ; il multiplie `shade` et la couche de nuages comme avant. **Anneau** (`ring.wgsl`) : même facteur sur `sun` (ombre de la planète), au point `in.rel`.
- **Masque** (`Casters::mask`) : calculé pour **toute planète**, plus seulement celles qui ont un halo ; la portée qu'il vise est la plus grande de la coque du halo et de l'anneau (en rayons du corps), au lieu de la seule coque. Le halo n'en est pas modifié : un corps retenu en plus ne touche pas la coque, `eclipse` y vaut 1. La planète elle-même reste exclue.
- Le masque tient toujours dans `atmo.w` du bloc objet : aucune disposition mémoire ne change.
- **Hors périmètre** : étoiles (émissives, non ombrées) ; maillages (cartes d'ombre, `shadow_pass.rs`) ; plus d'une lumière (la première seule, comme ADR-0065) ; l'éclairage ambiant est ombré comme le reste de `sun` (même convention que l'ombre de l'anneau propre).

### Conséquences
- **Vérifié** (`crates/space3d-render/tests/eclipse_surface.rs`, 5 tests `llvmpipe`) : lune de rayon 4 sur la ligne vers la lumière : sol 0 / 719 899 ; derrière la planète ou à côté : inchangé ; anneau d'un petit corps (corps seul hors de l'axe : inchangé) : sol 7 276 / 719 899 ; lune devant le soleil d'une planète annelée : anneau 168 342 / 316 016 ; lune hors de l'axe : anneau inchangé. **Mutations** : appel retiré de `planet.wgsl` → 2 tests échouent ; de `ring.wgsl` → le test de l'anneau échoue ; anneau de l'éclipseur ignoré → le test d'anneau voisin échoue. Test unitaire `a_bare_planet_is_eclipsed_too` (masque d'une planète sans halo, anneau qui élargit la portée).
- **Non couvert** : GPU réel (RADV), Windows ; pénombre sur le sol et l'anneau (seule celle du halo est testée) ; éclipseur ellipsoïde étiré ; comparaison pixel à pixel avec le traceur.

## ADR-0067 — Terminateur d'ombre des maillages lissés : origine des rayons d'ombre relevée sur la surface lissée (suite de P7.1c)
- **Date** : 2026-11-14
- **Statut** : Accepté (aucune dépendance ajoutée ; format de projet inchangé ; shaders seulement)

### Contexte
ADR-0052 laissait un défaut : sur un maillage grossier lissé, le côté nuit d'une facette dont la normale lissée regarde la lumière mais dont le plan lui tourne le dos était coupé net (`cos_term` prenait le plus petit des cosinus lissé / géométrique), et un rayon d'ombre parti de la facette retombait sur sa propre facette. Le terminateur se voyait en marches d'escalier.

### Décision
- **Relèvement** (`shadow_lift`, `pathtrace_instances.wgsl`) : chaque coin porte un plan tangent (sa normale lissée) ; là où le point est sous ce plan, il est poussé le long de la normale du coin pour l'atteindre, et les trois poussées sont mélangées par les poids barycentriques (méthode publiée de Hanika, « Hacking the Shadow Terminator », réécrite ici). Le résultat `lift` (monde) s'ajoute à l'origine des rayons d'ombre (`visibility`) et du rayon du ciel (`direct_sky`) ; pas au rebond (inchangé). Nul pour un triangle plat, un corps céleste, et dans le brouillard.
- **Coupure de la lumière de derrière** : `cut_n` remplace `geo_n` dans `cos_term` : normale géométrique pour un triangle plat ou un corps, **normale lissée** pour un triangle lissé (le relief de coque, plus penché encore, reste coupé par le `min` avec la normale d'ombrage). `geo_n` ne sert plus qu'au départ des rebonds et du ciel.
- **Sens** : les normales de coin suivent l'enroulement ; `side` (± 1, déduit de la normale géométrique tournée vers le rayon) les tourne vers le côté d'où vient le rayon (face arrière, miroir).
- **Hors périmètre** : silhouette et ombres portées suivent toujours les triangles ; le relèvement n'est pas appliqué au rebond ; face arrière lissée sans test dédié.

### Conséquences
- **Vérifié** (`tests/smooth.rs`, `llvmpipe`) : boule de 8 anneaux (facettes de 22°) éclairée par un soleil rasant, position du bord éclairé de chaque ligne contre une boule de 48 anneaux : 0,73 px d'écart avant (coupure par le plan de la facette), 0,56 avec `cut_n` seul, **0,38** relevée (seuil 0,47) ; aucune lumière sur la face nuit ; boule en miroir : même largeur éclairée (0,04 px par ligne). **Mutations** : coupure géométrique rétablie → échec ; relèvement retiré → échec ; relèvement inversé → échec (7,9 px).
- Un point peut partir de plus haut que la facette : un objet mince très proche sous le point pourrait le manquer (fuite de lumière), de l'ordre de la taille de la facette × sin(angle de pli).
- Coût : trois décodages de normales de coin et un relèvement par impact lissé ; non mesuré sur GPU réel.

## ADR-0068 — Passes de données du traceur : profondeur, normale, émission (début de P7.5 ; solde la normale de coque de P7.1c)
- **Date** : 2026-11-14
- **Statut** : Accepté (aucune dépendance ajoutée ; format de projet inchangé)

### Contexte
ADR-0044 a fixé les conventions des passes du viewport ; ADR-0049 laissait ouverte la question de la normale que les passes du traceur devaient lire (coque ? lissée ?). Le débruiteur (ADR-0053) a déjà une normale de guide, mais c'est la normale d'ombrage, rainures comprises, moyennée sur les échantillons : bonne pour guider un filtre, fausse comme donnée.

### Décision
- **Un rayon par pixel, au centre, sans moyenne** (`shaders/pathtrace_pass.wgsl`, point d'entrée `pass_main` du même module : mêmes liaisons, un second pipeline sur la même disposition ; `PathTracer::passes` → `Passes`). Comme les passes de données du viewport, aucun pixel ne mélange deux objets. Les tuiles bornent chaque tâche GPU ; le découpage ne change pas un pixel (testé).
- **Normale** (choix de l'utilisateur) : normale de surface **lissée** (ADR-0052) du côté du rayon, **sans le relief de coque** : un seul échantillon par pixel crénellerait les rainures (sous-pixel), et la passe du viewport (ADR-0044) est elle aussi sans relief de coque ni de planète. Planète / étoile : sphère ou ellipsoïde lisse, tournée vers le rayon ; anneau : normale du plan (comme le viewport, non tournée vers le rayon).
- **Profondeur** : distance le long de l'axe de la caméra (pas la longueur du rayon) ; `f32::INFINITY` hors objet. Les passes PNG logarithmiques du viewport (`encode_depth`) s'appliquent telles quelles à ces valeurs.
- **Émission** : lumière émise seule, **linéaire non écrêtée** (le viewport écrête : le futur EXR, P8.8, ne perd plus rien) : matériau × carte d'émission, étoiles (`star_emit`), lumières de villes d'une planète (`planet_layers`). Ni ciel, ni halo, ni brouillard.
- **Anneau** : opaque là où sa densité dépasse 0,5, vide ailleurs (comme `fs_aov_ring`) ; `trace` lit un tirage `ring_roll` (−1 = aléatoire, 0,5 = décision exacte) au lieu d'appeler `rnd()` seul : le tracé de l'image est inchangé.

### Hors périmètre (reste de P7.5)
- **Passe d'ID** : demande un identifiant par triangle de l'instance du monde (aucun mot libre dans `Tri`) → tampon d'identifiants à part + identifiant d'objet par instance et par corps.
- Pas de comparaison pixel à pixel avec le viewport (les crates sont séparés) ; pas d'AO ; pas d'interface ni d'export (P7.7).

### Conséquences
- **Vérifié** (`tests/passes.rs`, 6 tests `llvmpipe`) : mur de face : profondeur 10,0 au centre et au coin (axe, pas rayon), normale +Z, émission 0 ; hors objet : ∞ / 0 / 0 ; deux murs : toute profondeur vaut l'une des deux valeurs (arête nette), tuile de 13 px = tuile de 256 px bit à bit ; boule de 12 × 6 : écart moyen de la normale lissée à la sphère < 0,004 contre > 3× pour la normale à facettes, et **normale identique avec ou sans coque** ; fenêtres : chaque pixel vaut 0 ou l'émission pleine ; planète à 7 du centre, anneau de normale du plan, étoile (profondeur 17–19,5, émission > 0) ; anneau : opaque ⇔ densité > 0,5 contre `ring_density` CPU. **Mutations** : longueur du rayon comme profondeur (2 tests échouent), normale de coque (1), normale à facettes (1), anneau tiré au hasard (1).
- **Non couvert** : GPU réel (RADV), Windows ; ID ; miroir / instances dans la passe de normale (même code que l'image, `tests/smooth.rs`) ; cohérence numérique avec le viewport.

## ADR-0069 — Passe d'ID du traceur (P7.5)
- **Date** : 2026-11-14
- **Statut** : Accepté (aucune dépendance ajoutée ; format de projet inchangé)

### Contexte
Le reste de P7.5 : une passe d'identifiants comme celle du viewport (ADR-0044 : un identifiant 24 bits par nœud, 0 = rien, une ville ou un champ d'astéroïdes = un seul identifiant). Côté traceur, les objets utilisés une fois sont fusionnés dans l'arbre « monde » (un seul arbre, triangles réordonnés par le BVH) ; les copies d'un maillage partagé sont des instances (ADR-0051) ; planètes et étoiles sont des corps analytiques (ADR-0050). Aucun mot libre dans `Tri` (48 octets pleins), et **les huit tampons *storage* que tout appareil doit offrir sont déjà liés**.

### Décision
- **L'appelant donne l'identifiant** : `PtObject::id` (`with_id`), `PtPlanet::id`, `PtStar::id`, 24 bits (`& 0xffffff`, ce qu'un `f32` garde exactement et ce qu'a la passe du viewport), 0 = « rien ». Le traceur n'invente pas de numérotation : l'application mettra « numéro de nœud + 1 » comme `object_id` du viewport (P7.7 / branchement). Plusieurs objets peuvent partager un identifiant.
- **Objets du monde** : un identifiant **par triangle**, dans un tampon à part (`tri_ids`, liaison 11, `Bvh::id_bytes`) rangé dans l'ordre de l'arbre (`Tri::id`, côté Rust seulement : il suit le tri du BVH). **Copies d'un maillage partagé** : l'identifiant est celui de l'instance (`info.w`, mot libre de l'instance), donc deux copies d'un même maillage ont chacune le leur sans casser le partage de l'arbre. `hit_id` choisit selon `info.z` (instance du monde ou non). **Corps** : `az.w` du bloc du corps (déjà un `vec4` à moitié vide).
- **Liaison 11 sans dépasser huit tampons *storage*** : les lumières passent en **uniforme** (`array<Light, 64>` = `MAX_LIGHTS` × 64 octets = 4 Ko, `LIGHTS_SIZE`, tampon toujours plein). Les lumières étaient le seul tampon dont la taille est bornée d'avance. Le repli sur appareil modeste (P7.6) n'a donc pas besoin d'une limite relevée.
- **Sortie** : `Passes::id: Vec<u32>`, écrit en `f32` dans le 9ᵉ flottant du pixel (la 3ᵉ `vec4`, jusque-là vide) ; zéro hors objet. Même règle que les autres passes : un rayon au centre du pixel, aucun mélange.

### Hors périmètre
- AO ; comparaison pixel à pixel avec le viewport ; identifiant par matériau / par face ; interface et export (P7.7, P8.8).

### Conséquences
- **Vérifié** (`tests/ids.rs`, 3 tests `llvmpipe` ; `tests/passes.rs` inchangé et vert) : trois cubes distincts d'identifiants 70 000 / 5 / `0x0100_0009` → exactement {0, 5, 9, 70 000} dans l'ordre gauche-droite, 0 ⇔ profondeur infinie, tuile de 13 px = tuile de 256 px ; quatre copies d'un maillage + un cube seul → chaque copie a son identifiant (deux copies de même identifiant des deux côtés de l'image) ; planète annelée / étoile / cube → l'identifiant de la planète couvre le disque **et** l'anneau (> 1,5 × l'aire du disque), les pixels de l'étoile sont ceux qui émettent. **Mutations** : instance du monde lue dans `info.w` (3 tests échouent), instances lues dans `tri_ids` (1), identifiant de corps retiré (1), masque 24 bits retiré (1).
- **Non couvert** : GPU réel (RADV), Windows ; objets d'une même instance du monde partageant un triangle de matériau par face (l'identifiant suit l'objet, pas la face) ; cohérence numérique avec le viewport ; plus de 32 corps (les suivants sont ignorés, comme l'image).

## ADR-0070 — Arbre de lumières pour les triangles émissifs (suite de P7.2)
- **Date** : 2026-11-14
- **Statut** : Accepté (aucune dépendance ajoutée ; format de projet inchangé)

### Contexte
ADR-0046 tirait un triangle émissif par **puissance globale** (CDF unique) : la probabilité ne dépendait pas du point éclairé. Avec beaucoup de petites sources (fenêtres de villes, rangées de lampes), la plupart des tirages tombent sur des sources lointaines, cachées derrière la surface ou vues de profil : bruit élevé.

### Décision
- **Arbre binaire** (`lighttree/`) sur les triangles émissifs (une feuille par entrée de la liste, instances comprises). Construction descendante par **casiers** (12, trois axes), coût = flux × aire de la boîte × allongement (esprit du SAOH de Conty & Kulla 2018, écrit ici), repli par médiane quand rien ne se sépare ou en dessous de 48 niveaux de profondeur (pas de chaîne dégénérée) ; pile explicite, pas de récursion. Nœud de 64 octets : boîte monde, flux (somme des canaux × aire), parent, enfants (ou instance / triangle / aire pour une feuille), **double cône d'orientation** (l'émission est à deux faces : axe = une droite, cosinus du demi-angle), fusionné de bas en haut. Disposition : nœuds internes d'abord (racine = 0), puis les feuilles dans l'ordre de la liste : la feuille de l'entrée `k` est le nœud `n − 1 + k`. Même tampon (liaison 7) que l'ancienne liste : aucune liaison de plus (les huit tampons *storage* sont pris).
- **Descente stochastique** dans le shader (`direct_emissive`) : à chaque nœud, un enfant choisi avec une probabilité ∝ son **importance en `x`** = flux / max(d², r²) × borne du cosinus côté récepteur (normale du point ; aucune dans le brouillard) × borne du cosinus côté source (cône). Les bornes sont `cos(max(θ − φ, 0))` avec φ = angle sous-tendu par la boîte (+ demi-angle du cône) : jamais plus petites que le vrai cosinus, donc sans biais ; une source derrière l'horizon du récepteur pèse 0.
- **MIS** : un rebond qui touche un émissif reçoit la probabilité exacte de l'avoir tiré : `tree_pick` remonte de la feuille à la racine par les pointeurs de parent et multiplie, à chaque étage, la part d'importance de l'enfant, **évaluée au sommet précédent** (`prev_n` en plus de `o` ; nul au sommet de brouillard). Même fonction `node_importance` des deux côtés.
- `MAX_EMITTERS` inchangé (2²⁰ feuilles → 100 Mo de nœuds, sous la limite de liaison par défaut de 128 Mio) ; les cônes sont calculés avec la normale monde de chaque triangle placé (matrice d'instance complète, plus seulement sa partie linéaire).

### Conséquences
- **Vérifié** (`tests/lighttree.rs`, `llvmpipe`) : 256 petites sources tournées au hasard au-dessus d'un sol + 256 cachées dessous : sol = somme fermée (±5 %) ; six grandes sources trouvées souvent par les rebonds : ±4 % de la forme fermée (le poids MIS en dépend) ; bruit relatif à 16 échantillons : **0,51 (ancien tirage par puissance) → 0,20 (arbre sans cône) → 0,19 (cônes)**. Les tests de `lighting.rs` (boule, four blanc, nébuleuse) inchangés. Mutations : probabilité de rebond ≡ 1 (four blanc et grandes sources échouent), borne du récepteur retirée (bruit), borne de source inversée (bruit), fusion de cônes retirée (test unitaire de l'arbre).
- Le gain du cône est modeste sur cette scène (−8 % de bruit) ; il compte pour des façades d'orientations variées et préparera des émissifs à une seule face.
- Les boîtes proches du sommet de l'arbre englobent souvent le point éclairé : leur importance est plate (flux / r²), le bruit restant vient de là (le « tree splitting » de l'article, qui descend dans les deux enfants quand l'incertitude est grande, n'est pas fait).
- **Non traité** : lampes analytiques (point / surface, ≤ 64, toujours une ombre chacune : elles n'entrent pas dans l'arbre), planètes émissives, étoiles du ciel dans les reflets (ROADMAP).

## ADR-0071 — Lampes ponctuelles et surfaciques tirées par importance (suite de P7.2)
- **Date** : 2026-11-14
- **Statut** : Accepté (aucune dépendance ajoutée ; format de projet inchangé)

### Contexte
`direct` lançait un rayon d'ombre **par lampe** (≤ 64) à chaque sommet de chemin, rebond et brouillard compris : 64 lampes = 64 rayons d'ombre. Les lampes sont invisibles aux rayons (seule leur lumière est tracée) : pas de MIS à faire, seul le choix de la lampe compte.

### Décision
- `direct` (déplacé avec `lamp` dans `shaders/pathtrace_lamps.wgsl`, `pathtrace.wgsl` étant déjà trop long) : les **soleils** sont toujours échantillonnés (importance sans distance) ; jusqu'à `LAMPS_ALL` = 4 lampes ponctuelles / surfaciques, chacune garde son rayon (le bruit de ces scènes ne change pas) ; au-delà, **une seule** est tirée avec une probabilité ∝ `lamp_importance` (réservoir pondéré en une passe, pas de tampon) et sa lumière est divisée par cette probabilité : un rayon d'ombre quel que soit le nombre de lampes.
- `lamp_importance(x, n)` = ce que la lampe peut donner **au plus** en `x` : puissance (somme des canaux) × angle solide (boule : celui de `lamp` ; rectangle : π × cosinus / max(d², r²)) × bornes de cosinus `cos(max(θ − φ, 0))` côté récepteur (normale ; aucune dans le brouillard) et côté source (rectangle à une face), φ étant l'angle sous-tendu par la boule englobante. Les mêmes bornes que `node_importance` (ADR-0070, `cos_less` partagé) : jamais plus petites que le vrai cosinus, donc sans biais ; une lampe derrière l'horizon, dans son propre dos ou englobant `x` (boule) pèse 0, comme `lamp` la saute.
- **Pas d'arbre** : avec ≤ 64 lampes en uniforme, un choix plat coûte 64 évaluations d'importance (aucun rayon) et est exact ; une descente d'arbre ne se justifierait que si le plafond montait (lampes en tampon *storage* : les huit sont pris, ADR-0069).

### Conséquences
- **Vérifié** (`tests/lamps.rs`, `llvmpipe`) : 56 lampes (20 boules, 12 rectangles, 24 qui ne peuvent pas éclairer le point : sous le sol, ou le dos tourné) : sol = somme fermée (±5 %) ; bruit relatif à 16 échantillons **0,027** (tirage uniforme : 0,345 ; sans borne de récepteur : 0,44 ; sans borne de source : 0,24) ; six lampes dans le brouillard = somme des six images d'une lampe (±5 %) ; six grosses boules au ras du sol, centre sous l'horizon : idem. Tests de `lighting`, `fog`, `skylight` inchangés (≤ 4 lampes ou soleil).
- **Mutations** : division par la probabilité retirée (2 échecs), tirage uniforme, borne du récepteur retirée, borne de la source retirée (bruit), borne du récepteur remplacée par le cosinus du centre (lampes rasantes). Un cosinus simple côté source ne change que la variance (le signe du cosinus d'un rectangle plan est le même sur tout son plan) : non attrapé, sans conséquence sur le résultat.
- **Non traité** : « tree splitting » des émissifs, étoiles du ciel dans les reflets, planètes émissives (ROADMAP) ; plus de 64 lampes ; les lampes ne sont pas dans le même tirage que les triangles émissifs (chaque famille a son rayon d'ombre : un rayon de plus par famille).

## ADR-0072 — « Tree splitting » des triangles émissifs : essayé, non retenu (suite de P7.2)
- **Date** : 2026-11-15
- **Statut** : Rejeté (aucun changement de code ; ADR-0070 inchangé)

### Contexte
ADR-0070 notait que les boîtes proches du sommet de l'arbre englobent souvent le point éclairé : leur importance est plate et la descente stochastique y choisit mal. Le remède de l'article (Conty & Kulla 2018) : descendre dans **les deux** enfants quand l'incertitude est grande.

### Essai
Implémenté puis retiré : profondeur de nœud dans le dernier mot des 64 octets, `splits(nœud, x)` (nœud des `SPLIT_DEPTH` premiers niveaux dont la boîte est à moins de `SPLIT_NEAR` rayons de `x`), pile de 4 entrées dans `direct_emissive` (un rayon d'ombre par triangle atteint, ≤ 2^profondeur), `tree_pick` à facteur 1 sous un nœud scindé (même décision que la descente, sinon le poids MIS est faux). Sans biais : les tests en forme fermée (±5 % / ±4 %) passaient.

### Mesure (`llvmpipe`, bruit relatif sur 12 × 16 pixels du sol ; rayons par sommet ≤ 2^profondeur)
- Champ de 16 × 16 sources à 3 au-dessus du sol : sans scission 0,188 (16 éch.), 0,143 (32), 0,101 (64) ; profondeur 1 : 0,148 / 0,100 / 0,071 ; profondeur 2 : 0,0995 / 0,072 / 0,052.
- Essaim 3D de 256 sources autour du point : sans scission 0,158 (16), 0,079 (64) ; profondeur 2 : 0,074 (16), 0,036 (64).
- **À coût égal en rayons d'ombre, aucun gain** : profondeur 2 à 16 éch. (≤ 4 rayons) ≈ sans scission à 64 éch. (0,0995 vs 0,101 ; 0,074 vs 0,079) ; profondeur 1 à 16 ≈ sans scission à 32. La scission revient à lancer plus d'échantillons.

### Décision
Pas de scission : l'arbre d'ADR-0070 (un rayon par sommet) reste. Le bruit des scènes d'émissifs se réduit en ajoutant des échantillons ; une scission ne vaudrait que si des rayons d'ombre pouvaient être partagés (visibilité groupée), ce que le traceur n'a pas. À reprendre seulement si une scène réelle (ville) montre un bruit dominé par le choix du sommet de l'arbre, mesure à l'appui.
- Gardé de l'exploration : `tests/lighttree.rs::a_swarm_around_the_point_is_unbiased_and_not_too_noisy` (essaim autour du point : somme fermée ±5 %, bruit à 16 échantillons 0,158 < 0,18 ; la suppression des bornes de cosinus de `node_importance` le fait monter à 0,196).

## ADR-0073 — Étoiles du ciel dans les reflets nets (suite de P7.2, complète ADR-0056)
- **Date** : 2026-11-15
- **Statut** : Accepté (aucune dépendance ajoutée ; format de projet inchangé)

### Contexte
ADR-0056 ne montrait les étoiles qu'aux rayons primaires (`lighting` = « le rayon a rebondi ») : un miroir réfléchissant un ciel étoilé le montrait vide.

### Décision
- **Étoiles séparées du ciel** : `star_field(dir)` (les deux couches) sort d'`env_radiance`, qui ne rend plus que le fond et la nébuleuse (`pathtrace_env.wgsl`). L'échantillonnage de l'environnement (`direct_env`) ne les a jamais vues : inchangé.
- **Chemin « miroir »** : `radiance` tient `mirror` (vrai à la caméra). Un rebond le garde seulement s'il vient d'un lobe spéculaire (base ou vernis) d'alpha ≤ `STAR_ALPHA` (0,08), nouveau champ `Bounce::sharp` ; un rebond diffus, un lobe plus large ou une diffusion dans le brouillard l'éteignent pour le reste du chemin. Un rayon qui s'échappe avec `mirror` ajoute `star_field(d)` **en plein, sans poids MIS** (les étoiles ne sont pas échantillonnées comme lumière, il n'y a pas de stratégie concurrente) ; le fond garde son poids.
- **Pourquoi pas pour les lobes larges** : une source ponctuelle de brillance 4 vue par un lobe large n'est touchée qu'à de rares échantillons : le résultat est juste en moyenne mais ne donne que des points aberrants. Seuil à 0,08 (rugosité ≈ 0,28), sans mesure de coût ; au-delà l'énergie des étoiles est perdue (déjà le cas avant, négligeable).
- **Taille** : l'empreinte reste celle d'un pixel de la caméra (≈ 2 pixels de large), comme pour une vue directe : un miroir plan montre exactement le champ d'étoiles ; un miroir courbe ne grossit / rapetisse pas l'étoile (pas de différentielles de rayon). Ce qui passe devant (corps, maillage, halo, brouillard) la cache comme avant : `through` s'applique.
- **Hors périmètre** : réfraction (le traceur n'en a pas), éclat de lentille, étoiles comme lumière.

### Conséquences
- **Vérifié** (`tests/stars.rs`, `llvmpipe`) : un miroir de métal blanc (rugosité 0,05) incliné à 45° renvoie la même étoile : flux sur l'image entière entre 0,65 et 1,02 de la vue directe (le lobe GGX à alpha 0,0025 en laisse ≈ 0,75 dans ± 0,5°, queues longues) et même teinte (±3 %) ; miroir de rugosité 1 = image noire exacte ; une boule noire sur le trajet du reflet l'éteint (< 2 %, restent les autres étoiles lointaines des queues). Les 6 tests précédents inchangés (dont « un sol sous un ciel d'étoiles reste noir »).
- **Mutations** : `sharp` ignoré (3 échecs), les rebonds n'ont jamais d'étoiles (2). Le poids MIS appliqué aux étoiles n'est **pas** attrapé : sur un rebond net `prev_pb` ≫ `env_pdf`, le poids vaut ≈ 1.
- Coût : deux couches de hachage par rayon qui s'échappe sur un chemin « miroir » (jamais sur un chemin diffus).

## ADR-0074 — Planètes émissives (lumières de villes) échantillonnées comme sources (suite de P7.2)
- **Date** : 2026-11-15
- **Statut** : Accepté (aucune dépendance ajoutée ; format de projet inchangé)

### Contexte
Dans le `spacekit`, seules les planètes terrestres émettent (`city_lights`, côté nuit) ; les étoiles sont déjà des sources (ADR-0050). Les lumières de villes étaient vues par la caméra et trouvées par hasard par les rebonds, mais n'éclairaient rien de façon explicite : un vaisseau en orbite au-dessus de la nuit d'une planète ne recevait qu'un bruit très creux.

### Décision
- **Source** : `glows(b)` = planète terrestre dont `city_lights > 0`. L'émission est celle de la surface (`city_glow`, extraite de `planet_layers` dans `pathtrace_bodies.wgsl` : jour / nuit selon la première lumière, nuages) : caméra, rebonds et échantillonnage lisent la même fonction.
- **Tirage** (`shaders/pathtrace_glow.wgsl`, joint après `pathtrace_lamps.wgsl`) : un seul rayon d'ombre par sommet. Une planète est choisie par importance (`glow_importance` : puissance max × aire apparente de la boule englobante × borne de cosinus du récepteur, `cos_less` comme `lamp_importance`) ; puis un point de la **calotte visible**, uniforme en aire dans l'« espace unité » du corps (ADR-0055) : de `x` à distance `|x_u| > 1`, les points `u` tels que `u . x_u > 1`, aire `2 pi (1 - 1/|x_u|)`. Une aire monde vaut l'aire unité × `a b c |u / semi|` : l'ellipsoïde est exact, sans rejet.
- **MIS** : même forme que les étoiles et les triangles émissifs, `pl / (pl² + pb²)` côté tirage ; côté rebond, `glow_pdf` (probabilité de choix × densité d'aire × t² / cos) pèse l'émission d'une planète touchée. `glow_pdf` vaut 0 (poids 1) quand le point d'où part le rebond est dans la planète. Aussi appelé dans le brouillard (normale nulle).
- **Rayon d'ombre** : `visibility` (géométrie, autres corps, brouillard) puis `air_transmit` ; la planète émettrice ne se bloque pas elle-même (la portée s'arrête à 0,999 de la distance).
- **Hors périmètre** : l'échantillonnage ne tient pas compte du jour (la moitié de la calotte vue peut être au soleil, donc noire) ni de la densité des villes (tirage uniforme en aire : la lumière est creuse, voir ci-dessous) ; atmosphère de la planète émettrice vue depuis un point sans air (`air_lit` faux : transmission 1).

### Conséquences
- **Vérifié** (`tests/glow.rs`, `llvmpipe`, quadrature CPU de `planet_surface` sur 360 × 720 points) : sol éclairé par une sphère = intégrale à **0,9 %**, ellipsoïde tourné (2 × 1 × 1,4) à **2,3 %**, deux planètes lumineuses + une sans villes + un géant gazeux = somme des deux (±6 %), mur noir entre les deux = < 3 % ; bruit à 16 échantillons : **0,77** contre **1,90** sans tirage explicite.
- **Mutations** : poids MIS rebond ≡ 1 (3 échecs), sans facteur d'étirement de l'ellipsoïde (3), probabilité de choix ≡ 1 côté tirage (1), sans `visibility` (1), sans tirage (bruit + précision). **Non attrapé** : probabilité de choix ≡ 1 côté `glow_pdf` seulement (poids MIS incohérents, biais faible avec peu de planètes de puissances voisines).
- Coût : une boucle sur les corps (≤ 32) par sommet de chemin pour l'importance, une évaluation de surface procédurale (6 fbm) + un rayon d'ombre ; pas mesuré sur GPU réel.
- **Reste** : plus de 64 lampes (ADR-0075) ; tirage de la calotte (ROADMAP).

## ADR-0075 — Plus de 64 lampes : arbre de lampes en coupe (suite de P7.2, complète ADR-0071)
- **Date** : 2026-11-15
- **Statut** : Accepté (aucune dépendance ajoutée ; format de projet inchangé)

### Contexte
ADR-0071 laissait un plafond de 64 lumières (tableau uniforme, `array<Light, 64>`) : au-delà, le traceur coupait la liste. Un tableau *storage* de plus est impossible (les huit liaisons que tout appareil offre sont prises, ADR-0069) ; un uniforme est borné à 64 Ko et le tirage plat coûte une évaluation d'importance par lampe et par sommet de chemin.

### Décision
- **Partage** (`lamps.rs`) : jusqu'à 64 lumières valides, rien ne change (tableau plat, ADR-0071). Au-delà, les **soleils** (les 64 premiers) restent dans l'uniforme, **toutes les lampes ponctuelles et surfaciques** vont dans un arbre, sans limite.
- **Stockage sans nouvelle liaison** : l'arbre est ajouté au tampon des émissifs (liaison 7), après l'arbre des triangles : ses `2m − 1` nœuds (même constructeur, `lighttree::build`, même `LNode`, même `node_importance`), puis les `m` enregistrements de lampe, chacun écrit tel quel sur les 64 octets d'un nœud et relu en `Light` par `bitcast`. La feuille de la lampe `k` est le nœud `m − 1 + k`, son enregistrement le nœud `2m − 1 + k` : aucun index stocké. Nombre de lampes : `extra.w`. `Leaf` gagne `cos_o` (boule : 0, tout l'espace ; rectangle : 1, axe = direction d'éclat).
- **Coupe plutôt que descente** (`lamp_tree`, `pathtrace_lamps.wgsl`) : une descente stochastique pure est mauvaise ici : les boîtes proches de la racine englobent le point éclairé, leur importance est plate (bruit **0,457** à 16 échantillons contre **0,0375** en tirage plat sur les mêmes 112 lampes). Mais évaluer une importance ne coûte **aucun rayon** : on construit donc d'abord une *coupe* de l'arbre qui ne dépend que du point `x` (donc de probabilité bien définie) : un nœud d'importance nulle est écarté (aucune de ses lampes ne peut éclairer `x`), un nœud vu sous un grand angle (`demi-diagonale² > LAMP_TIGHT · d²`, 0,01) est ouvert, jusqu'aux feuilles ou à `LAMP_CUT` = 96 nœuds en vol (pile privée). Un nœud de la coupe est tiré par importance (réservoir pondéré), puis on descend comme pour les émissifs ; **un seul rayon d'ombre**, lumière divisée par la probabilité du chemin entier (part dans la coupe × parts de la descente). Les lampes étant invisibles aux rayons, pas de MIS.
- **Feuilles pesées comme dans le tableau plat** (`lamp_weight`) : `lamp_importance` (un seul côté, exact) pour une feuille, `node_importance` (cône à double face) pour un nœud. Sans cela, une lampe surfacique forte tournant le dos au point garde du poids et mange les échantillons.
- Coût borné : au plus ~`LAMP_CUT` évaluations d'importance par sommet quel que soit le nombre de lampes (le tirage plat en fait `m`).

### Conséquences
- **Vérifié** (`tests/lamps.rs`, `llvmpipe`) : 112 lampes (dont 24 inutiles et 8 fortes, dos tourné) : sol = somme fermée à ±5 %, bruit à 16 échantillons **0,0371** (tirage plat : 0,0375) ; champ de 400 lampes (coupe saturée) : somme à **0,2 %** ; brouillard : 70 lampes = somme des deux moitiés plates (±6 %) ; soleil + 66 lampes = soleil seul + deux moitiés plates (±5 %). `lamps.rs` (3 tests unitaires) : partage plat / arbre, disposition des enregistrements, soleils coupés à 64.
- **Mutations** : sans division par la probabilité (4 échecs), sans la part de la coupe (4), feuilles pesées par la boîte (bruit 0,14), coupe qui n'ouvre jamais (bruit 0,448). Le réglage (`LAMP_TIGHT` 0,1 → 0,01, `LAMP_CUT` 48 → 96) a été mesuré sur la scène de 112 lampes : plus la coupe est fine et large, plus le bruit tombe (0,457 → 0,139 → 0,085 → 0,037).
- **Non traité / non mesuré** : coût GPU réel (RADV) ; scènes de milliers de lampes où `LAMP_CUT` ne suffit plus (retour à un choix par boîtes aux nœuds laissés dans la coupe : correct, plus bruité) ; lampes et triangles émissifs ne partagent pas de tirage (un rayon par famille) ; l'application plafonne encore à `MAX_LIGHTS` = 8 lumières côté `spacekit`.

## ADR-0076 — Calotte des planètes émissives : côté nuit exact et candidats pondérés par la densité des villes (suite de P7.2, complète ADR-0074)
- **Date** : 2026-11-15
- **Statut** : Accepté (aucune dépendance ajoutée ; format de projet inchangé)

### Contexte
ADR-0074 tirait un point de la calotte visible uniformément en aire : la moitié vue pouvait être de jour (noire) et les villes, éparses, étaient trouvées au hasard (bruit 0,77 à 16 échantillons).

### Décision
- **Côté nuit** (`GlowCap`, `glow_cap` dans `shaders/pathtrace_glow.wgsl`) : `city_glow` est nul là où `n . l >= 0,12`. Dans l'espace unité du corps, ce côté nuit est borné par une calotte `u . m < c` avec `m = l_b / semi`, `c = (0,12 + delta) / (min(semi) |m|)` (`delta = asin(rayon / distance)` : parallaxe d'une lumière proche ; 0 pour un soleil). La région tirée est l'**intersection exacte** de la calotte visible et de cette calotte, par anneaux autour de l'axe visible : cosinus de l'angle uniforme sur les anneaux qui touchent la calotte nuit, puis angle uniforme dans l'arc nuit de l'anneau. Densité (par aire unité) = `1 / ((cos_hi − cos_lo) · 2 · arc)`, analytique, sans rejet ; `glow_pdf` la relit (0 hors région). Une première version (plus petite calotte **circulaire** englobant la lentille) a été écartée : un demi-disque n'est pas plus petit que son disque, aucun gain mesuré.
- **Importance** : `glow_importance` est pondérée par la part de la calotte visible qui peut briller (anneau médian) ; une planète dont tout le côté vu est de jour pèse 0.
- **Densité des villes** : `GLOW_CANDIDATES` = 4 points tirés dans la région, un seul gardé (échantillonnage par importance rééchantillonné, RIS) avec la cible `éclat des villes (sans nuages) × cosinus du récepteur` ; les nuages ne sont évalués que pour le point gardé. Estimateur : `f · w / (pick · cible) · (somme des poids / M)`, poids `cible · cos_l / (densité · d²)`.
- **MIS** : la densité de RIS n'est pas évaluable ; le poids MIS utilise la densité de tirage par aire (`pl`) comme **substitut** des deux côtés (tirage : `pl² / (pl² + pb²)` ; rebond : `glow_pdf`, inchangé). Les deux poids somment à 1 et l'estimateur RIS est sans biais pour `∫ f w`.
- **Sans biais même si la borne est trop étroite** : un point hors région a `glow_pdf = 0`, donc le rebond le pèse à 1. Une borne fausse ne coûte que du bruit (testé par les mutations).
- `main_light_ray` (`pathtrace_bodies.wgsl`) : `main_light` avec la distance à la source.

### Conséquences
- **Vérifié** (`tests/glow.rs`, `tests/glow_night.rs`, `llvmpipe`, quadrature CPU avec la loi jour / nuit) : sol sous un soleil dont le terminateur coupe la calotte : **1,7 %** ; lampe proche (parallaxe 19°) : **2,9 %** ; ellipsoïde tourné sous un soleil : **0,2 %** ; planète vue entièrement de jour : < 2e-3 ; bruit à 16 échantillons sans lumière **0,77 → 0,42**, avec soleil (moitié de la calotte de jour) **0,87 → 0,35** (moyenne sur 8 graines : 0,72 → 0,58). Mesure en fonction des candidats (sans soleil) : 1 → 0,77, 2 → 0,54, 4 → 0,41, 8 → 0,29, 16 → 0,24.
- **Mutations** : 1 candidat (bruit, 1 échec) ; densité sans l'arc (3 échecs) ; sans la moyenne des poids (3) ; sans MIS (2) ; sans la part `pick` (1). Non attrapés, car sans biais par construction : calotte de nuit non appliquée (`cb = -2`), borne trop étroite ou coupée (bruit seulement, mesuré à part).
- Coût : 4 évaluations de surface procédurale (6 fbm chacune) au lieu d'une par sommet de chemin et par planète choisie ; **non mesuré sur GPU réel**. 8 candidats gagneraient encore 30 % de bruit.
- **Limites** : le tirage ignore la BRDF du récepteur (cible = éclat × cosinus) ; la cible ignore les nuages ; une lumière à l'intérieur de la planète ou plus proche que son rayon ne coupe rien (nuit partout).


## ADR-0077 — Brume hétérogène : bruit de densité par *delta* / *ratio tracking* (suite de P7.3, complète ADR-0048)
- **Date** : 2026-11-15
- **Statut** : Accepté (aucune dépendance ajoutée ; format de projet inchangé)

### Contexte
ADR-0048 laissait le brouillard homogène en x / z (densité exponentielle en y seulement), ce qui permettait des formes fermées (`fog_tau`, `fog_distance`). Une brume qui a des nuages et des trouées demande une densité qui dépend de la position.

### Décision
- **Réglage dans le traceur** : `PtScene::fog_noise: FogNoise { amount, scale, octaves, seed }` (crate `space3d-pathtracer`, pas dans `FogParams` : le projet et l'interface ne changent pas, l'application n'utilise pas encore le traceur). `amount` 0 (défaut) = brouillard d'avant, **bit à bit** (aucun tirage de plus). Invalide ou brouillard éteint ⇒ ignoré.
- **Densité** `σ(p) = σ_h(y) · n(p)`, `n = clamp(1 + 4·amount·(fbm − 0,5), 0, 1 + 2·amount)` : le même `fbm` de valeurs que le ciel (`noise.wgsl`, `octaves` 1–5), en coordonnées monde / `scale` + décalage par graine. `n` vaut 1 en moyenne tant que `amount ≤ 0,25`, puis les trouées se coupent à 0 (nuages) ; `visibility` reste la densité de la brume **non modulée**. Borne supérieure exacte : `max_factor() = 1 + 2·amount` (la valeur de `n` pour `fbm = 1`).
- **Majorant analytique** : `σ_h(y) · max_factor` garde les formes fermées d'ADR-0048 (inversion de la profondeur optique). Les distances candidates en viennent ; `fog_major()` multiplie la densité dans `fog_tau` / `fog_distance`.
- **Rayons de la caméra : *delta tracking*** (`fog_event`) : un candidat est réel avec la probabilité `n / max_factor` (poids : albédo, comme avant), sinon c'est un événement nul que le chemin traverse (nouveau tirage de `τ` depuis ce point, 96 candidats au plus).
- **Rayons d'ombre : *ratio tracking*** (`fog_transmittance`) : transmittance = produit des `1 − n / max_factor` aux candidats ; coupée à 0 sous 10⁻³. Jusqu'à l'infini pour le soleil et le ciel (part `sky` comprise).
- Coordonnées : les positions du shader sont relatives à la caméra ; `fog3.xyz` porte les coordonnées de bruit de la caméra, calculées en `f64`. Miroir CPU de référence : `FogNoise::factor`. Uniform : 15 → 17 `vec4`.

### Conséquences
- **Vérifié** (`tests/fog_noise.rs`, `llvmpipe`, contre une quadrature CPU qui utilise `FogNoise::factor`) : sol émissif sous brume absorbante, rayon par rayon = `exp(−∫σ n)` (±5 %, et l'écart avec la brume sans bruit dépasse 8 %, donc le test compte) ; diffusion simple du soleil sur un mur noir = intégrale `∫ σ n · albédo · phase · E · T_œil · T_soleil` avec les deux transmittances bruitées (±6 %) ; **four blanc** avec nuages (`amount` 1) 0,95–1,04 ; `amount` 0 = image identique bit à bit quelles que soient les autres valeurs. Tests unitaires de `FogNoise` (bornes, déterminisme, graine, uniform). `tests/fog.rs` (brume sans bruit) inchangé.
- **Mutations** : candidats nuls pris pour réels (2 échecs), transmittance d'ombre au majorant seul (1), rapport sans la division par le majorant (1). Le four blanc ne voit pas la première (l'énergie est conservée à albédo 1 quelle que soit la densité).
- Coût : une évaluation de `fbm` par candidat (jusqu'à `octaves` bruits de valeur) sur le chemin et sur chaque rayon d'ombre dans la brume ; **non mesuré sur GPU réel**. Efficacité du majorant : `moyenne(n) / max_factor` (jusqu'à 1/3 à `amount` 1).
- **Limites** : un seul milieu pour toute la scène, caméra supposée dans la brume ; le bruit est fixe (pas d'animation) ; le plafond de 96 candidats biaise vers le haut les rayons très longs et très vides (négligeable aux réglages testés) ; le viewport ne connaît pas le bruit (voile analytique) ; pas de nuages à frontière nette (lumière d'un nuage : diffusion multiple en brume épaisse non testée contre une référence).

## ADR-0078 — Volumes locaux de brume : sphères / boîtes homogènes en milieux concurrents (suite de P7.3, complète ADR-0048 et ADR-0077)
- **Date** : 2026-11-15
- **Statut** : Accepté (aucune dépendance ajoutée ; format de projet inchangé)

### Contexte
La brume est un seul milieu pour toute la scène. Un banc de brume, un nuage, une fumée ou un panache localisés demandent des milieux bornés, avec leur propre couleur et leur propre phase, qui s'ajoutent à la brume.

### Décision
- **Réglage dans le traceur** : `PtScene::volumes: Vec<PtVolume>` (`volumes.rs`, jusqu'à `MAX_VOLUMES` = 8, les suivants et les invalides sont ignorés comme une brume invalide). `PtVolume { shape: Sphere | Box, world: DMat4, density, color, glow }` : la forme est la boule unité ou le cube `[-1, 1]³`, la matrice monde la place, l'étire (ellipsoïde, boîte quelconque) et l'oriente. `density` = extinction par unité monde (> 0), `color` = albédo de diffusion, `glow` → asymétrie de Henyey-Greenstein comme pour la brume. Fonctionne brume éteinte.
- **Homogène** : densité constante dans la forme, donc distance d'événement `−ln(u) / σ` sur l'intervalle de traversée, transmittance `exp(−σ · longueur)` : ni *delta* ni *ratio tracking*. Le rayon est envoyé dans l'espace local par la matrice (position relative à la caméra → local, composée en `f64`) **sans normaliser la direction** : le paramètre `t` reste une longueur monde.
- **Milieux concurrents** : chaque milieu est un processus de Poisson indépendant ; l'événement pris est le plus proche (`fog_event` : celui de la brume d'abord, qui borne la portée de ceux des volumes). Il fixe `med_rgb` / `med_g` (albédo et phase de l'événement) lus par `scatter`, `sample_pdf`, `hg_sample` et le poids du chemin. Rayons d'ombre : `fog_transmittance` = brume × produit des transmittances des volumes. `medium_on()` (brume ou volume) remplace `fog_on()` là où l'on demande « y a-t-il un milieu » (boucle de `radiance`, ciel de l'atmosphère).
- **Uniform** : `vols` + `vol[40]` (5 `vec4` par volume : trois lignes de la matrice, albédo + g, densité + forme) ; 17 → 58 `vec4`. Aucune liaison de plus.
- Sans volume valide : aucun tirage de plus, image **identique bit à bit** (un volume qu'aucun rayon ne traverse aussi).

### Conséquences
- **Vérifié** (`tests/volumes.rs`, `llvmpipe`, contre des formules fermées CPU) : paroi émissive derrière un volume absorbant, sphère-ellipsoïde et boîte tournée : `exp(−σ · corde)` (±4 %, la corde est intégrée sur `contains`, donc indépendante du shader) ; ombre portée sur un sol sous le soleil (±4 %, caméra hors du volume) ; diffusion simple du soleil avec **volume et brume ensemble**, chacun son albédo et sa phase (±6 %) ; **four blanc** (caméra dans une boîte de brume blanche + brume blanche + sphère dense, 0,95–1,04) ; volume invalide ou que rien ne traverse = image identique bit à bit. 3 tests unitaires (`volumes::tests`).
- **Mutations** : rayons d'ombre qui ignorent les volumes (1 échec, après avoir resserré le test d'ombre qui ne le voyait pas), événement du volume non borné par celui de la brume (1), albédo / phase du volume non appliqués (1).
- Coût : une intersection analytique par volume et par rayon de chemin / d'ombre (≤ 8) ; **non mesuré sur GPU réel**.
- **Limites** : pas de bruit de densité dans les volumes (celui de la brume ne les module pas) ; bord net (pas de dégradé) ; pas d'émission du milieu ; 8 volumes ; un volume dans l'atmosphère d'une planète n'est pas traité à part ; ni interface ni projet ; le viewport ne les montre pas.

## ADR-0079 — Atmosphère vue du sol : la lumière qui atteint chaque point de diffusion traverse l'air (suite de P7.3, complète ADR-0054 et ADR-0058)
- **Date** : 2026-11-15
- **Statut** : Accepté (aucune dépendance ajoutée ; format de projet inchangé)

### Contexte
La marche du halo (ADR-0054) éclairait chaque pas par `lit = smoothstep(-0,25, 0,35, μ)` (μ = cosinus entre la normale de la planète au point et la lumière) et une teinte rougie au terminateur (`twilight`) : deux ajustements imités du viewport, indépendants de l'air réellement traversé par la lumière. Vu de l'espace, l'effet suffit ; vu du sol, le ciel ne dépendait pas de la hauteur du soleil autrement que par μ : pas de ciel qui s'assombrit et rougit à mesure que le soleil descend, et un air « éclairé » au-delà de l'ombre de la planète.

### Décision
- **`sun_reach(b, pos, ul, shell, hue, radius)`** (`shaders/pathtrace_atmo.wgsl`) remplace `lit` et `twilight` dans la marche : part de la lumière qui atteint `pos` = (ombre de la planète : la droite vers la lumière passe dans la sphère unité, bord adouci sur `max(rayon de la lumière · distance, 0,02)`) × `exp(−(teinte · τ_Rayleigh + τ_Mie))` le long de la droite jusqu'à la sortie de la coque. Même densité (`exp(−5 alt)(1 − alt)`, `exp(−15 alt)` pour Mie), même épaisseur optique et même teinte d'extinction que la marche elle-même : la diffusion (∝ teinte) et l'extinction (∝ teinte / moyenne) restent cohérentes. 8 pas à espacement quadratique (fin près du point, où l'air est le plus dense).
- La teinte de diffusion est celle de l'atmosphère sans rougissement artificiel : le rouge du couchant et du terminateur vient de l'extinction (chromatique) du chemin de la lumière. Éclipse d'un autre corps et ombre d'anneau inchangées.
- `air_transmit` (soleil sur le sol) et `direct_sky` (ADR-0058) inchangés : le sol et le ciel voient maintenant le même soleil.
- Pour un ellipsoïde, la droite est suivie dans l'espace unité avec la même normalisation que pour une sphère (la profondeur optique n'y suit pas exactement `thickness`).

### Conséquences
- **Vérifié** (`tests/skylight.rs`, `tests/atmosphere.rs`, `llvmpipe`) : les miroirs CPU (`tests/common/air.rs::sun_reach`, 400 pas uniformes, partagé) remplacent l'ancien `lit` ; soleil à 60° (≤ 8 %), 4° (≤ 8 %), −3° (≤ 10 %), nuit profonde −20° (< 2 % du plein jour), sol au-dessus de la coque inchangé ; limbe, contre-jour, Mie, étoile, caméra dans l'air de `atmosphere.rs`. Image : `demo_skylight` (couchant à 3°) : lueur chaude autour du soleil, ciel bleu-gris au-dessus.
- **Mutation** : `sun_reach` ≡ 1 : 3 tests échouent (rouge à 4° ×2,1 trop clair). **Non attrapée** : ombre de la planète ≡ 1 (l'extinction traverse la planète avec une densité maximale et fait déjà le noir ; l'ombre n'ajoute que le zéro exact et le bord adouci).
- Le test du halo de Mie (`atmosphere.rs`) passe de 8 % à 5 % de tolérance et de `< 0,9` à `< 0,95` : la lumière qui atteint la couche basse de Mie est désormais atténuée, la couche pèse moins (8 %) dans le total.
- **Le halo vu de l'espace change** : plus sombre et plus rouge près du terminateur qu'avec l'ancien ajustement, et il ne s'accorde plus au viewport (`atmosphere.wgsl`, inchangé) au terminateur.
- Coût : 8 pas d'extinction de plus par pas de la marche (24) et par corps traversé, soit 192 évaluations ; **non mesuré sur GPU réel**.
- **Limites** : diffusion simple (pas de diffusion multiple : le zénith du crépuscule est plus sombre que dans la réalité), pas de réfraction (la lumière ne se courbe pas autour de la planète) ; le viewport n'a pas ce modèle.

## ADR-0080 — Le bruit de la brume fait partie de `FogParams` : projet, annulation et panneau Brouillard (suite de P7.3, complète ADR-0077)
- **Date** : 2026-11-15
- **Statut** : Accepté (aucune dépendance ajoutée ; format de projet inchangé, version 16)

### Contexte
`FogNoise` (ADR-0077) vivait dans le traceur de chemins, à côté de `PtScene::fog` : impossible à régler dans l'interface, à enregistrer dans le projet ou à annuler, alors que la brume lisse l'était depuis P5.5.

### Décision
- **`FogNoise` déménage dans `space3d-spacekit`** (`fog_noise.rs`, avec `factor`, `offset`, `max_factor`, `is_valid`) et devient le champ `noise` de `FogParams`. Une seule source de vérité : `PtScene::fog_noise` est **supprimé** (le traceur lit `scene.fog.noise`). `FogNoise::factor` prend `[f64; 3]` (le crate n'a pas `glam`). `space3d-pathtracer` ré-exporte `FogNoise` et `MAX_NOISE_OCTAVES` : l'API publique ne change pas pour les usagers.
- **Validation** : `FogParams::validate` refuse un bruit hors bornes (`amount` 0..1, `scale` 0 < s ≤ 10⁶, `octaves` 1..5). Conséquence : un bruit invalide invalide toute la brume (avant : seul le bruit était ignoré). Un fichier de projet bricolé est refusé (`ProjectError::Invalid`).
- **Projet** : `NoiseDoc` imbriqué dans `FogDoc`, tous les champs avec valeur par défaut : un fichier de la version 16 écrit avant le bruit se charge sans bruit, d'où **pas de montée de version** (même règle que `rays`).
- **Annulation** : le bruit passe par `SetFog` (une seule étape, quel que soit ce qui change) ; **panneau Brouillard** : « Nuages de brume » (profondeur), puis, si elle est > 0, taille, détail (octaves) et graine. Mêmes brouillon / aperçu (`PreviewFog`) / étape unique que les autres réglages ; « Réinitialiser » remet aussi le bruit à zéro.
- **Viewport** : la passe de brume analytique (`shaders/fog.wgsl`) ne dessine pas le bruit ; le texte d'aide le dit. Un bruit demanderait une marche de rayon dans le viewport : à placer au ROADMAP.

### Conséquences
- **Vérifié (Linux)** : tests unitaires de `FogNoise` (bornes, déterminisme, plages), aller-retour du projet (+ fichier d'avant le bruit, + bruit partiel, + 3 valeurs refusées), panneau (`properties/tests/fog.rs` : champs seulement si profondeur > 0, glissement = un aperçu puis une étape, réinitialisation), textes FR / EN ; les tests du traceur (`fog_noise`, `fog`, `volumes`, `lamps`) lisent désormais `fog.noise`, rendus identiques.
- **Non vérifié** : Windows/CI ; l'application n'envoie pas encore la brume au traceur (pas de rendu par chemins dans l'interface avant P7.7), donc le bruit réglé dans l'interface n'est visible nulle part pour l'instant.
- **Reste** : volumes locaux (propriété de nœud : forme, densité, couleur, lueur) dans le projet et l'interface, bruit / dégradé de bord dans les volumes, bruit dans le viewport.

## ADR-0081 — Les volumes locaux sont une propriété de nœud groupe : modèle, commande et projet v20 (suite de P7.3, complète ADR-0078)
- **Date** : 2026-11-15
- **Statut** : Accepté (aucune dépendance ajoutée ; format de projet **version 20**)

### Contexte
Les volumes locaux de brume (ADR-0078) n'existaient que dans `PtScene::volumes` : ni projet, ni annulation, ni lien avec un nœud de la scène.

### Décision
- **`VolumeParams`** (`space3d-spacekit/src/volume.rs`) : forme, densité (`1e-4..=1e4`), couleur (albédo 0..1), lueur (`0..=2`, comme celle de la brume) ; `validate` nomme le champ fautif. **`VolumeShape`** (Sphère / Boîte, `id` / `from_id`) déménage du traceur vers le même crate ; `space3d-pathtracer` la ré-exporte (API inchangée).
- **Un volume est un nœud *groupe*** (comme une lumière, sans maillage) : sa transformation place, met à l'échelle et tourne la forme unité (une sphère étirée = un ellipsoïde). Jamais à la fois lumière et volume. `Node::volume`, `AddNode::with_volume`, `Scene::volumes()`.
- **`SetVolume`** : une étape d'annulation, refusée sans trace si le nœud n'est pas un volume ou si une valeur est hors bornes (`SceneError::InvalidVolume` / `NotAVolume`) ; clé `scene.set_volume` (FR / EN).
- **Projet v20** : `VolumeDoc` (forme obligatoire, le reste avec défauts), refus d'une forme inconnue, d'une valeur hors bornes, d'un nœud qui n'est pas un groupe ou qui est aussi une lumière. Version montée (un lecteur v19 ne saurait pas lire un volume) ; un fichier v19 se charge tel quel.
- **Pont vers le traceur** : `PtVolume::from_params(&VolumeParams, world)` ; le branchement dans l'application attend P7.7.

### Conséquences
- **Vérifié (Linux)** : `core/tests/volume.rs` (7 tests : nœud, annulation / rétablissement, refus sans trace, groupe seulement, aller-retour des deux formes + stabilité du texte, fichier partiel / invalide, fichier v19) ; tests unitaires de `VolumeParams` et de `PtVolume::from_params`. **Mutations** : validation de `SetVolume` retirée, exclusion lumière + volume retirée : chacune fait échouer un test.
- **Non vérifié** : Windows/CI ; aucun panneau, aucune création depuis l'interface, aucun contour dans le viewport (phase suivante) ; le traceur n'est pas encore alimenté depuis la scène.
- **Reste** : panneau « Volume » + entrée de création + contour dans le viewport ; bruit de densité et dégradé de bord dans les volumes ; bruit de la brume dans le viewport.

## ADR-0082 — Volumes dans l'interface : panneau, création, contour cliquable, sans aperçu en direct (suite de P7.3, complète ADR-0081)
- **Date** : 2026-11-15
- **Statut** : Accepté (aucune dépendance ajoutée ; format de projet inchangé)

### Contexte
Le modèle et le projet connaissaient les volumes de brume (ADR-0081) mais l'interface ne permettait ni d'en créer, ni de les régler, ni de les voir.

### Décision
- **Création** : sous-menu « Volumes » du menu Ajouter (une entrée par forme), `EditRequest::AddVolume { shape, parent }` ; le nœud est un groupe nommé d'après la forme, au niveau racine à 3 unités au-dessus du sol et d'échelle 3 (une poche visible tout de suite), à l'origine de son parent sinon. Sélectionné après création, une étape d'annulation.
- **Panneau « Volume »** (`properties/volume.rs`) : forme (liste), couleur, densité, lueur ; un nœud volume n'affiche que ce panneau (comme une lumière, sans outils de maillage). Une valeur glissée ou tapée reste dans un brouillon et part en **un seul** `EditRequest::SetVolume` au relâchement ; le choix de forme est discret (une sélection, une étape).
- **Pas d'aperçu en direct** (contrairement à la lumière / la brume) : seul le traceur dessine le milieu et il n'est pas branché sur l'application (P7.7) ; l'aperçu n'aurait rien à montrer. À ajouter avec P7.7 si le rendu progressif le permet.
- **Contour dans le viewport** (`viewport/volume_outlines.rs`) : forme unité (3 cercles de 48 segments / 12 arêtes) passée par la matrice monde du nœud (donc suit le manipulateur, l'échelle et le parent), teinte de la couleur du milieu, accent si sélectionné. **Cliquer le contour sélectionne le volume** (distance point-segment ≤ 6 points), après les lumières et avant les maillages (un volume n'a pas de maillage à toucher).

### Conséquences
- **Vérifié (Linux)** : 13 tests (`properties/tests/volume.rs`, `shell/volume_tests.rs`, `viewport/volume_outlines.rs`). **Mutations** : choix de forme non validé, forme ignorée à la création, matrice monde ignorée, validation à chaque image : chacune fait échouer un test.
- **Non vérifié** : Windows/CI ; GPU réel (le contour est du dessin egui, indépendant du GPU) ; le traceur n'est pas alimenté depuis la scène.
- **Reste** : bruit de densité et dégradé de bord dans les volumes ; bruit de la brume dans le viewport ; aperçu en direct avec P7.7.

## ADR-0083 — Densité variable dans les volumes : dégradé de bord et bruit, par *delta tracking* (suite de P7.3, complète ADR-0078 et ADR-0081)
- **Date** : 2026-11-15
- **Statut** : Accepté (aucune dépendance ajoutée ; format de projet **inchangé** (v20), champs optionnels)

### Contexte
Les volumes locaux (ADR-0078) avaient un bord net et une densité constante : une boule de brume visible comme telle. La brume globale, elle, avait un bruit (ADR-0077).

### Décision
- **Modèle** : `VolumeParams::edge` (`0..=1`, part du rayon sur laquelle la densité s'éteint depuis la surface, *smoothstep*) et `VolumeParams::noise` (le `FogNoise` de la brume, réutilisé tel quel). `factor(local, size)` en est la référence CPU : dégradé × bruit. Distance au bord : norme euclidienne pour la sphère, norme max pour la boîte (un coin vaut une face).
- **Le bruit vit dans l'espace local du volume** (il suit le nœud quand il bouge, tourne ou change d'échelle) ; `noise.scale` reste une taille en unités monde à l'échelle moyenne du nœud (racine cubique du déterminant) : l'hôte envoie `taille / cellule` comme fréquence locale.
- **Traceur** : un volume sans dégradé ni bruit garde les formes fermées et **les mêmes tirages** (image identique bit à bit). Sinon, la majorante est `densité × plus grand facteur` (`vec4` d'en-tête, `w`) : candidats à taux constant, réels avec la probabilité `facteur / plus grand` (*delta tracking*, événements de la caméra) ; transmittance des rayons d'ombre en *ratio tracking* (produit des `1 − facteur / plus grand`). Un rayon qui épuise ses 128 candidats dans un volume diffuse (milieu très épais).
- **Uniforme** : 5 → 7 `vec4` par volume (58 → 74 au total) ; `PtVolume` gagne `edge` et `noise`, `PtVolume::medium()` / `factor()`.
- **Projet** : `VolumeDoc` gagne `edge` et `noise` (le `NoiseDoc` de la brume), tous deux optionnels : un volume écrit avant se charge sans dégradé ni bruit ; valeurs hors bornes refusées (`edge`, `noise` nommés).

### Conséquences
- **Vérifié (Linux, `llvmpipe`)** : `tests/volumes_noise.rs` (6 tests) contre une quadrature CPU du même `factor` : dégradé sur sphère et boîte, bruit, les deux ensemble (paroi émissive, 4 blocs de pixels, ±6 %), ombre au soleil (±5 %), four blanc 0,95–1,04, bruit à 0 = image identique bit à bit ; tests unitaires (`VolumeParams`, `PtVolume`, uniforme) et projet (`core/tests/volume.rs`). **Mutations** : candidats toujours réels, ombre sans facteur, bord de boîte mesuré en euclidien, décalage de la graine oublié, `edge` ignoré à la lecture : chacune fait échouer un test.
- **Non vérifié** : Windows/CI ; GPU réel (RADV) ; coût GPU (jusqu'à 128 candidats par volume et par rayon, un fbm chacun) ; aucun réglage dans l'interface (panneau Volume : prochaine étape) ; le traceur n'est pas encore alimenté depuis la scène (P7.7).
- **Limites** : le bruit n'est pas lissé sur la hauteur du volume ; la majorante est globale (un volume très creux coûte autant de candidats que sa pointe).

## ADR-0084 — Bruit de la brume dans le viewport : marche de rayon dans `fog.wgsl` (suite de P7.3, complète ADR-0036 et ADR-0080)
- **Date** : 2026-11-15
- **Statut** : Accepté (aucune dépendance ajoutée ; format de projet inchangé)

### Contexte
Le bruit de la brume (ADR-0077, 0080) était réglable dans le panneau Brouillard mais seul le traceur le dessinait : le viewport montrait une brume lisse, ce qui rendait le réglage aveugle.

### Décision
- La passe plein écran garde sa forme fermée pour la densité sans bruit (`fog_optical_depth`) et **découpe le rayon en 20 segments** (espacement quadratique, dense près de l'œil) : profondeur de chaque segment (différence de la forme fermée) × `fog_factor` en un point tiré dans le segment. Le point est décalé par pixel (`pixel_noise`) : le crénelage des 20 pas devient du grain, que le TAA moyenne.
- `fog_factor` est le miroir WGSL de `FogNoise::factor` (même `value_noise` que le ciel, `noise.wgsl` ajouté au module). Le facteur vaut 1 en moyenne : la visibilité reste celle de la brume non modulée.
- **Portée** : l'échantillonnage s'arrête où la brume simple a masqué 6 profondeurs optiques (ou 98 % de ce que le rayon masquera) ; le reste du rayon, et tout le ciel au-delà, compte avec le facteur moyen 1. Un rayon vers une surface qui masque ≤ 6 est échantillonné jusqu'à la surface.
- **Précision** : les coordonnées de bruit de la caméra sont calculées en `f64` côté CPU (`FogUniform::new` prend la position de l'œil) ; les positions du shader restent relatives à la caméra. Le bloc de globales gagne un `vec4` (`fog3`) ; `fog2` porte profondeur, 1 / taille et octaves.
- **Sans bruit** (`amount` 0) : branche non prise, image identique bit à bit.
- **Rayons de lumière** : leurs pas restent analytiques (sans bruit) ; leur résultat est mis à l'échelle de la part masquée avec bruit. Les faisceaux ne suivent donc pas la forme des nuages, seulement leur quantité.

### Conséquences
- **Vérifié (Linux, `llvmpipe`)** : `render/tests/fog_noise.rs` (4 tests) : bruit à 0 = brume simple quels que soient taille / octaves / graine ; ciel bruité contre une quadrature CPU du même `FogNoise::factor` (moyenne ±0,03 ; pixel par pixel : erreur < la moitié de celle de la brume lisse) ; les nuages varient la brume, la graine les déplace, même réglage = même image ; extrêmes sans pixel transparent. **Mutations** attrapées : facteur ignoré, coordonnées de la caméra ignorées. **Non attrapées** (effet < 0,3 % ou sans biais) : reste du rayon au-delà de la portée, décalage par pixel des points.
- **Non vérifié** : Windows/CI ; GPU réel (RADV) ; coût (20 fbm par pixel de brume, jusqu'à 5 octaves) ; l'interface n'a pas été relancée pour voir le panneau Brouillard à l'écran.
- **Limites** : le grain est visible sans TAA ; une brume qui masque beaucoup dès les premiers mètres n'a pas de nuages visibles (c'est physique).


## ADR-0085 — Aperçu en direct des volumes dans le viewport : une passe plein écran par volume (suite de P7.3, complète ADR-0078, 0081 à 0084)
- **Date** : 2026-11-15
- **Statut** : Accepté (aucune dépendance ajoutée ; format de projet inchangé)

### Contexte
Les volumes de brume (modèle, projet, panneau, bruit, bord adouci) n'étaient dessinés que par le traceur, qui n'est pas encore branché sur la scène (P7.7) : le viewport ne montrait qu'un contour. Les réglages du panneau Volume étaient donc aveugles.

### Décision
- **Une passe plein écran par volume** (`render/src/volumes.rs`, `shaders/volumes.wgsl`), fondue en alpha prémultiplié après la brume et avant les lueurs d'étoiles, **de loin en près** (tri CPU par distance du centre à l'œil ; au plus 8, les premiers de la scène, comme le traceur). Un enregistrement de 7 `vec4` par volume (les mêmes que le traceur : trois lignes de la matrice « relatif à la caméra → local » composée en `f64`, albédo + asymétrie, densité / forme / bord / facteur maximal, bruit), lu par décalage dynamique d'un tampon uniforme.
- **Le rayon est testé dans l'espace local sans normaliser la direction** : `t` reste une longueur monde. Intervalle `[t_in, t_out]` dans la sphère ou le cube unité, borné par la profondeur de la scène (une surface dans le volume arrête le rayon ; une surface devant le cache). Volume plat : `1 − exp(−densité × longueur)` en forme fermée. Bord adouci ou bruit : profondeur optique sommée sur 32 segments à point décalé par pixel (`vl_factor` = miroir WGSL de `VolumeParams::factor`), grain moyenné par le TAA.
- **Éclairage sans ombre** : `albédo × (clé × phase(g) + ambiant moyen) × part masquée`, et l'alpha est la part masquée (un volume noir ne fait qu'assombrir). La phase de Henyey-Greenstein est normalisée à une moyenne de 1 (comme la lueur de la brume) ; `g` vient de `glow_anisotropy`, **déplacée dans `space3d-spacekit`** pour que le traceur et le viewport lisent le « glow » de la même façon.
- **Aperçu pendant l'édition** : `EditRequest::PreviewVolume` (comme `PreviewLight`) envoyé par le panneau tant que la souris ou le champ de texte est tenu ; `SetVolume` l'efface. `Shell::scene_volumes()` applique aussi l'aperçu du gizmo (déplacement en direct). `DrawVolume` est dans `space3d-render` (`params` + `world`), `SceneVolume` dans `space3d-ui`.
- **Sans volume** (ou volumes invalides) : aucune passe, image identique bit à bit ; la grille passe après, comme avec la brume.

### Conséquences
- **Vérifié (Linux, `llvmpipe`)** : `render/tests/volumes.rs` (8 tests) : aucun volume / volumes invalides = image identique ; sphère, ellipsoïde et boîte noires contre `exp(−densité × corde)` (±0,03) ; surface dans le volume, volume derrière une surface, caméra dans le volume ; deux volumes (produit des transmittances, ordre de la liste sans effet) ; bord adouci (sphère, boîte) et bruit contre une quadrature CPU du même `VolumeParams::factor` ; volume dense diffusant = albédo × lumière attendue. **Mutations** attrapées : bruit ignoré, profondeur ignorée, phase sans `g`, bord ignoré ; côté interface, effacement de l'aperçu à l'enregistrement. Image regardée hors dépôt (sphère blanche, sphère chaude à bord adouci et bruitée, boîte de fumée).
- **Non vérifié** : Windows/CI ; GPU réel (RADV) ; coût (≤ 8 volumes × 32 fbm par pixel couvert, plein écran même pour un petit volume) ; rendu dans l'application elle-même (l'interface n'a pas été pilotée).
- **Limites** : pas d'ombres (ni des objets sur le volume, ni du volume sur lui-même, ni lampes de la scène : seulement la lumière clé et l'ambiant) ; la brume est fondue avant les volumes (un volume devant de la brume ne la masque pas exactement) ; l'export tuilé dessine les volumes, mais pas les passes de données (profondeur, normales, ID) ; un petit volume coûte un plein écran (rectangle englobant à faire si cela pèse).

## ADR-0086 — Ombres dans l'aperçu des volumes : marche éclairée par la carte d'ombre et ombre propre (suite de P7.3, complète ADR-0085)
- **Date** : 2026-11-15
- **Statut** : Accepté (aucune dépendance ajoutée ; format de projet inchangé)

### Contexte
L'aperçu des volumes (ADR-0085) les éclairait d'un seul bloc (albédo × (clé × phase + ambiant) × part masquée), sans ombre : un cube ne laissait pas de trace dans la brume, et un gros volume dense était aussi clair au fond qu'à la surface.

### Décision
- **Quand les ombres du viewport sont actives** (`g.shadow0.x`), `vl_shaded` remplace le calcul d'un bloc : le rayon est coupé en 32 segments (même point décalé par pixel que la profondeur optique) ; chaque segment diffuse `trans × (1 − exp(−σ dt)) × (clé × phase × ombre + ambiant)` et assombrit le reste. Une brume non ombrée donne le même résultat que la forme fermée.
- **Ombre des objets** : `vl_key_lit` lit la carte en cascade (un tap comparé, fondu et force comme `shaft_light` de `fog.wgsl`, dont elle reprend le code : les deux modules lient la carte dans des groupes différents). Les cartes sont liées au **groupe 2** de la passe des volumes (celui des matériaux ailleurs, rétabli après les volumes dans `flare.rs`).
- **Ombre propre** : `vl_self_shadow` = `exp(−profondeur optique)` du point jusqu'à la sortie du rayon de la lumière hors de la forme (fermée pour un volume plat, 4 échantillons décalés avec bord adouci / bruit), pondérée par la force des ombres.
- **Ombres éteintes** : chemin d'avant, image identique bit à bit.
- Le volume ne projette rien dans la carte d'ombre (son ombre sur le reste de la scène viendra avec le traceur ; hors périmètre).

### Conséquences
- **Vérifié (Linux, `llvmpipe`)** : `render/tests/volumes_shadows.rs` (5 tests) : ombre propre d'une sphère diffusante contre une quadrature CPU (±0,04), ombres éteintes contre l'éclairage sans ombre ; colonne d'ombre d'un cube dans une boîte de brume ; ombres éteintes = le cube ne change rien ; les ombres ne font que retirer de la lumière ; brume bruitée déterministe. **Mutations** attrapées : ombre des objets ignorée, ombre propre ignorée, chemin ombré jamais pris.
- **Non vérifié** : Windows/CI ; GPU réel (RADV) ; coût (≤ 8 volumes × 32 pas × (1 tap + 4 bruits) par pixel couvert) ; l'application n'a pas été pilotée ; ombre propre avec bruit / bord adouci non comparée à une quadrature CPU (seul le cas plat l'est).
- **Limites** : lampes de la scène toujours absentes de l'aperçu (ni lumière ni ombre) ; plein écran même pour un petit volume ; la brume reste fondue avant les volumes ; les ombres des objets sur la brume ne valent que dans les cascades (hors cascade : éclairé).

## ADR-0087 — Lampes de la scène dans l'aperçu des volumes (suite de P7.3, complète ADR-0085 et ADR-0086)
- **Date** : 2026-11-15
- **Statut** : Accepté (aucune dépendance ajoutée ; format de projet inchangé)

### Contexte
L'aperçu des volumes (ADR-0085, 0086) n'était éclairé que par la lumière clé du monde et l'ambiant. Quand la clé est coupée (intensité du monde à 0, un éclairage « maison » fait de lampes), le volume restait un voile ambiant sans lumière, alors que les maillages, eux, reçoivent les lampes (`shade_lights`, ADR-0057) et que le traceur les tire.

### Décision
- **Les lampes éclairent chaque pas** (`vl_lamp`, `vl_lamp_dir` dans `shaders/volumes.wgsl`) : éclairement de `shade_lights` (soleil sans atténuation ; ponctuelle et surfacique en `radiance / max(d², r² + 0,01)`, la surfacique seulement côté face, `r = ½ √(largeur × hauteur)`) × phase de Henyey-Greenstein de l'angle (rayon, direction de la lampe), puis × albédo. Mêmes unités que la clé : la lampe s'ajoute à la clé et à l'ambiant.
- **Chemin marché dès qu'il y a une lampe** : la lumière varie le long du rayon (distance), la forme fermée ne vaut plus. `vl_shaded` sert donc si les ombres sont actives **ou** si `g.light_count.x > 0` ; ombres éteintes, la clé n'est pas coupée. Sans lampe ni ombre : chemin d'avant, bit à bit. Les 8 premières lampes comptent (`MAX_LIGHTS`, comme les maillages).
- **Ombre propre des lampes** : avec les ombres actives, la transmittance du volume vers la lampe (`vl_self_shadow` prend maintenant la portée : la distance à la lampe, `VL_SKY_DISTANCE` pour un soleil) coupe les **deux premières** lampes seulement (`VL_LAMP_SHADOWED`) : chaque lampe de plus coûte un 4 échantillons de bruit par pas. Les lampes ne sont coupées par aucun objet : elles ne projettent pas d'ombre dans le viewport (comme sur les maillages).

### Conséquences
- **Vérifié (Linux, `llvmpipe`)** : `render/tests/volumes_lamps.rs` (4 tests, monde sans lumière propre) contre une quadrature CPU de la même intégrale (±0,04) : ponctuelle (et loi en 1/d² : deux fois plus loin, moins de lumière), soleil, surfacique (face avant = quadrature, face arrière = ambiant seul), ombre propre sur une ponctuelle (ombres actives / éteintes). `volumes.rs` et `volumes_shadows.rs` inchangés et verts. **Mutations** attrapées : lampes ignorées, surfacique à deux faces, ombre propre des lampes retirée, atténuation en distance retirée.
- **Non vérifié** : Windows/CI ; GPU réel (RADV) ; coût (≤ 8 lampes × 32 pas par pixel couvert, + 2 × 4 bruits par pas avec les ombres) ; application non pilotée ; ombre propre d'une lampe avec bruit / bord adouci non comparée à une quadrature ; une lampe *dans* le volume n'est testée que par construction (portée = distance).
- **Limites** : les lampes ne sont pas coupées par les objets ; au-delà de deux lampes, pas d'ombre propre ; la lampe est un point (pas d'échantillonnage de la surface d'une surfacique : pas de pénombre) ; plein écran même pour un petit volume (rectangle englobant, toujours à faire) ; la brume reste fondue avant les volumes.

## ADR-0088 — Rectangle englobant des volumes dans l'aperçu (suite de P7.3, complète ADR-0085)
- **Date** : 2026-11-15
- **Statut** : Accepté (aucune dépendance ajoutée ; shader et format de projet inchangés)

### Contexte
Chaque volume de l'aperçu (ADR-0085) est une passe plein écran : le fragment shader tourne sur tous les pixels, puis se désiste (`discard`) hors du volume. Avec les ombres et les lampes (ADR-0086, 0087), ce coût (jusqu'à 32 pas × lampes par pixel) ne se justifiait plus pour un petit volume.

### Décision
- **Rectangle écran par volume**, calculé sur le CPU (`DrawVolume::screen_rect`, `render/src/volumes.rs`) : les 8 coins du cube unité (qui contient aussi la sphère) passés au repère caméra en `f64`, projetés avec la même formule que le shader (`tan(fov/2)`, rapport de l'image entière, fenêtre de l'export tuilé via `Window::scale_offset`), enveloppe + **marge de 2 px** (arrondis `f32` du shader, décalage sous-pixel du TAA), bornée à la cible.
- **Appliqué en *scissor*** (`set_scissor_rect` dans `flare::encode`, levé après la boucle) : le shader n'a pas changé, aucun fragment hors du rectangle ne tourne.
- **Cas limites** : un coin à `profondeur ≤ 0` rend la projection non bornée → toute la cible (couvre la caméra *dans* le volume : un cube qui contient l'œil a toujours un coin derrière le plan) ; tous les coins derrière la caméra, ou rectangle vide (hors écran) → le volume n'est **pas dessiné** (`prepare` ne le garde pas : ni enregistrement, ni passe).
- `prepare` renvoie enregistrements et rectangles appariés (même ordre, loin → près) ; `viewport.rs` ne compte plus que les volumes qui se voient.

### Conséquences
- **Vérifié (Linux, `llvmpipe`)** : tests unitaires (`volumes.rs`, 4 de plus) : le rectangle contient les 8 coins projetés **par la matrice de la caméra** (pas par la formule testée), avec et sans fenêtre d'export, et ne dépasse pas la marge + arrondi ; petit volume = petit rectangle ; derrière / hors écran / autour de l'œil / à cheval sur le plan de la caméra ; appariement après tri. `render/tests/volumes_rect.rs` (2 tests GPU) : une boîte dense occupe exactement l'enveloppe projetée (3 positions et orientations, dont une qui déborde de l'image), un volume derrière la caméra ne change aucun pixel, un volume autour de l'œil couvre toute l'image. `volumes.rs`, `volumes_shadows.rs`, `volumes_lamps.rs` inchangés et verts. **Mutations** attrapées : marge négative (unitaire et GPU), rectangle décalé.
- **Non vérifié** : Windows/CI ; GPU réel (RADV) et **gain mesuré** (non chronométré : le rectangle ne peut que retirer des fragments) ; application non pilotée ; TAA et profondeur de champ non couplés à un test de rectangle (la marge de 2 px est une borne, pas une preuve).
- **Limites** : le rectangle est celui de la boîte, pas de la silhouette (une sphère laisse ~21 % de la surface du rectangle ; une boîte tournée davantage) ; un grand volume proche reste plein écran ; ombre des objets sur les lampes toujours à faire.


## ADR-0089 — Ombre des objets sur les lampes dans l'aperçu des volumes (suite de P7.3, complète ADR-0086 / 0087)
- **Date** : 2026-11-15
- **Statut** : Accepté (aucune dépendance ajoutée ; shader seul, format de projet inchangé)

### Contexte
Dans l'aperçu des volumes, la lumière clé est coupée par les cartes d'ombre en cascade (ADR-0086), mais les lampes de la scène (ADR-0087) ne l'étaient que par le volume lui-même : les lampes du viewport n'ont pas de carte d'ombre, et en créer (cubes pour les ponctuelles, cartes par lampe) ajouterait des passes de profondeur et de la mémoire pour un seul effet.

### Décision
- **Ombre en espace écran** (`vl_object_shadow`, `shaders/volumes.wgsl`) : depuis chaque pas du rayon, `VL_OCCLUDER_STEPS` (8) points sont pris vers la lampe, sur `min(distance, 4 rayons du volume)` (point de départ décalé par le grain du pas). Chaque point est projeté à l'écran (même formule que `vl_ray`, fenêtre d'export incluse) et comparé à la profondeur de la scène déjà liée à la passe (`scene_depth`) : la lampe est cachée si le point est **derrière** la surface vue (écart > 2 % de sa profondeur) mais **pas trop** (écart < 0,5 × la portée cherchée : un mur loin devant n'est pas un occulteur).
- **Mêmes lampes et même interrupteur** que l'ombre propre : les `VL_LAMP_SHADOWED` (2) premières, seulement avec les ombres du viewport actives, atténuées par la force des ombres (`g.shadow0.y`). Les autres lampes et les ombres éteintes : chemin d'avant, bit à bit.
- Rayon du volume = plus petit rang de la matrice monde → local (`vl_radius`, coin d'un cube compris).

### Conséquences
- **Vérifié (Linux, `llvmpipe`)** : `render/tests/volumes_lamp_objects.rs` (5 tests) : une dalle entre la lampe et la brume l'éteint (retombe au niveau sans lampe), sans effet ombres éteintes, sans effet au-delà de la lampe, la 3ᵉ lampe n'est pas coupée, une dalle loin devant le chemin cache peu. **Mutations** attrapées : ombre ignorée, toutes les lampes ombrées, limite d'épaisseur retirée ; **non attrapée** : le biais de 2 % (effet nul sur ces scènes).
- **Non vérifié** : Windows/CI ; GPU réel (RADV) ; coût (2 lampes × 32 pas × 8 lectures de profondeur par pixel couvert, non chronométré) ; application non pilotée.
- **Limites (propres à l'espace écran)** : seuls les occulteurs **visibles à l'écran** (et leur face tournée vers la caméra) projettent une ombre ; un occulteur hors champ ou caché ne cache rien ; faux positifs sur les pas proches d'un objet devant eux (≈ 28 % de la lumière perdue dans le test « loin devant ») ; un objet plus fin que l'écart entre deux points (portée / 8) peut passer entre eux (le grain, moyenné par le TAA, l'adoucit) ; pas de pénombre. Ombre de lampe sur les **surfaces** toujours absente (viewport) : seul le traceur la calcule.


## ADR-0090 — Cartes d'ombre des lampes dans l'aperçu des volumes (suite de P7.3, remplace l'ombre en espace écran d'ADR-0089 pour les lampes ponctuelles et surfaciques)
- **Date** : 2026-11-15
- **Statut** : Accepté (aucune dépendance ajoutée ; format de projet inchangé)

### Contexte
L'ombre des objets sur les lampes dans l'aperçu des volumes (ADR-0089) était calculée en espace écran : un occulteur hors champ, ou caché derrière un autre objet, ne cachait rien, et les points proches d'un objet devant eux donnaient de faux positifs.

### Décision
- **Un cube de six cartes de profondeur** (`lamp_shadow.rs`) pour chacune des `MAX_LAMP_SHADOWS` (2) premières lampes de la scène qui ne sont pas un soleil (ponctuelle, surfacique : la lampe est traitée comme un point). Une face regarde le long d'un axe du monde ; sa matrice garde `z` constant et met la distance le long de l'axe dans `w`, donc la profondeur stockée est `near / distance` (Z inversé, comme toutes les cartes) et le champ de vision est de 90° élargi de 3 % (`FACE_SCALE`, la marge du filtre). Pas de matrice dans le shader : `vl_lamp_map` choisit la face (plus grande composante), reprend les mêmes produits et fait un test de comparaison (`textureSampleCompareLevel`, échantillonneur des cascades) avec un biais de 8 texels de la face.
- **Qui dessine** : les objets (maillages et instances, dans le champ ou non) dont la sphère englobante touche la boule de portée de la lampe (distance lampe → œil + portée des ombres) ; le tri réutilise celui des cascades (`Bounds::ball`, `Plan::lamps` / `lamp_objects`, `instance_shadow::prepare` reçoit les « cascades » de lampe après les vraies). Passe factorisée dans `shadow_pass::draw_map`.
- **Quand** : ombres actives, passe beauté et au moins un volume. Sinon la texture fait 1 texel (la liaison existe toujours) ; taille d'une carte = `resolution / 2` entre 256 et 1024 (12 couches : 50 Mo à 1024).
- **Liaison** : tableau de profondeur ajouté au groupe 3 des cartes d'ombre (liaison 3, `map_layout`) ; données par lampe (`near`, taille, première couche, 1 = cartes) en fin de bloc global (`lamp_shadow` : 2 `vec4`, `GLOBALS_SIZE` + 32 octets).
- **Repli** : un soleil (ou une lampe sans carte) garde l'ombre en espace écran d'ADR-0089 ; les lampes au-delà de la deuxième ne sont pas coupées. L'ombre propre du volume (`vl_self_shadow`) est inchangée.

### Conséquences
- **Vérifié (Linux, `llvmpipe`)** : `render/tests/volumes_lamp_maps.rs` (6 tests) : une plaque cache la lampe dans chacune des six directions ; un cube hors champ cache la lampe (le test échoue sans les cartes) ; un objet derrière le volume ou à côté du trajet ne cache rien ; lampe surfacique ; 2ᵉ emplacement coupé, 3ᵉ non ; soleil = repli écran. 5 tests unitaires (`lamp_shadow.rs` : matrices des faces, face d'une direction, bloc, sélection). `volumes`, `volumes_shadows`, `volumes_lamps`, `volumes_lamp_objects`, `volumes_rect` inchangés et verts. **Mutations** attrapées : cartes jamais activées, aucun objet envoyé aux cartes, face −Y permutée, première couche ignorée ; **non attrapée** : le biais (effet nul sur ces scènes).
- **Non vérifié** : Windows/CI ; GPU réel (RADV) ; coût (≤ 12 passes de profondeur par image avec un volume, non chronométré) ; application non pilotée.
- **Limites** : un soleil n'a pas de carte (ombre écran) ; pas de pénombre (un seul test de comparaison filtré 2 × 2) ; boule de portée en distance, pas en tronc de pyramide ; une lampe dans un objet projette son ombre sur tout ; ombre des lampes sur les **surfaces** du viewport toujours absente (les cartes sont désormais disponibles dans le groupe 3 des pipelines éclairés, restent `mesh_lit.wgsl` et leur coût hors volumes).

## ADR-0091 — Carte d'ombre du soleil dans l'aperçu des volumes (suite de P7.3, complète ADR-0090)
- **Date** : 2026-11-15
- **Statut** : Accepté (aucune dépendance ajoutée ; format de projet inchangé)

### Contexte
ADR-0090 donnait un cube de cartes aux lampes ponctuelles et surfaciques ; un soleil gardait l'ombre en espace écran d'ADR-0089, qui ne voit que ce qui est à l'écran et se trompe près des objets de premier plan.

### Décision
- **Cascades orthographiques par soleil** (`sun_shadow.rs`) : un soleil parmi les `MAX_LAMP_SHADOWS` (2) premières lampes reçoit les cascades de `shadow::fit` (même découpage de la vue, sphère englobante, grille de texels fixe dans le monde) avec **sa propre direction** (axe `+Z` de la lampe, vers le soleil) et la résolution des cartes de lampe. Elles sont dessinées dans les couches de son emplacement du tableau de cartes de lampe (jusqu'à 4 des 6 couches) ; l'ajustement se fait dans `shadow_pass::plan`, avec les mêmes occulteurs que la lumière clé (dans le champ ou non).
- **Découpe par carte** : `LampShadow::reaches` renvoie une boule pour un cube, une boîte par cascade pour un soleil ; `Plan::lamp_objects` est donc indexé par carte, pas par lampe, et `lamp_shadow::encode` tient le compte.
- **Globales** : le bloc de lampe passe `w = 2` pour un soleil (`x` = nombre de cascades) ; `sun_shadow` ajoute par emplacement coupures, tailles de texel, plages de profondeur et 4 matrices (76 flottants, 608 octets pour deux emplacements).
- **Shader** : `vl_sun_map` reprend `vl_key_lit` (cascade choisie selon la profondeur le long de la vue, un test de comparaison, fondu en fin de portée, hors carte = éclairé) sur les matrices et couches du soleil. L'ombre en espace écran ne sert plus qu'aux lampes au-delà de la deuxième.
- **Quand** : inchangé (ombres actives, passe beauté, au moins un volume).

### Conséquences
- **Vérifié (Linux, `llvmpipe`)** : `render/tests/volumes_lamp_maps.rs` (10 tests, dont 5 pour le soleil) : une dalle coupe tout le soleil au centre ; une plaque **hors champ** le coupe (impossible en espace écran) ; dessous / à côté = aucun effet ; un soleil latéral (+X) ; 2ᵉ emplacement coupé, 3ᵉ non ; 3 tests unitaires `sun_shadow` (direction, cascades d'un soleil seulement, bloc). **Mutations** attrapées : cascades jamais ajustées, couche de la cascade ignorée, direction du soleil inversée.
- **Non vérifié** : Windows/CI ; GPU réel (RADV) ; coût (≤ 4 passes de plus par soleil, 8 cartes de profondeur maximum pour les deux soleils) ; application non pilotée.
- **Limites** : pas de pénombre ; biais de la lumière clé repris tel quel (non testé seul) ; l'ombre des lampes sur les **surfaces** du viewport reste à faire (`mesh_lit.wgsl`, cartes à dessiner même sans volume).

## ADR-0092 — Ombre des lampes sur les surfaces du viewport (suite de P7.3, complète ADR-0090 / 0091)
- **Date** : 2026-11-15
- **Statut** : Accepté (aucune dépendance ajoutée ; format de projet inchangé)

### Contexte
Les cartes d'ombre des deux premières lampes (cube de six faces, cascades d'un soleil) n'étaient dessinées que pour l'aperçu des volumes de brume, alors qu'elles étaient déjà liées au groupe 3 des pipelines éclairés. Un objet posé sous une lampe ne projetait donc aucune ombre sur les surfaces du viewport : seule la lumière clé du monde en projetait.

### Décision
- **Cartes dessinées dès qu'il y a une lampe** : ombres actives + passe beauté (la condition « au moins un volume » disparaît dans `ViewportRenderer::render_instanced`). Sans lampe, la texture reste à 1 texel.
- **Recherche pour une surface** (`shaders/lamp_surface.wgsl`, ajouté au module de `mesh_lit.wgsl`) : `lamp_surface_lit(i, rel, n, ndl)` multiplie la contribution (diffuse + reflet + vernis) de chacune des `LS_SHADOWED` (2) premières lampes dans `shade_lights`. Comme `key_shadow` pour la lumière clé : récepteur poussé le long de sa normale d'environ un texel (plus aux angles rasants), biais de profondeur proportionnel à la pente vue de la lampe, 3 × 3 prises espacées de la douceur, force des ombres, mêmes réglages (`g.shadow0`). Un cube : face = plus grande composante du vecteur lampe → point, profondeur `near / distance` (texel = `2 / (0,97 × taille)` de la distance) ; un soleil : cascade choisie par la profondeur le long de la vue, fondu en fin de portée.
- Les planètes (même module) reçoivent aussi ces ombres ; les planètes et les étoiles, impostures analytiques, n'en projettent toujours pas.
- La recherche des volumes (`vl_lamp_map`, `vl_sun_map`) est **inchangée** : biais fixes, un seul test, sans normale. Les deux restent des copies l'une de l'autre (groupes différents).

### Conséquences
- **Vérifié (Linux, `llvmpipe`)** : `render/tests/lamp_surface_shadows.rs` (7 tests) : une dalle ombre le sol sous une lampe ponctuelle, surfacique et un soleil (ombre < moitié de la lumière, hors ombre inchangé, ombres éteintes = sol éclairé) ; occulteur **hors champ** ; la 3ᵉ lampe n'est pas coupée ; un sol nu ne change pas d'un pixel de plus de 6 niveaux avec les ombres (5 lampes, rasantes comprises : pas d'acné) ; force des ombres. **Mutations** attrapées : aucune ombre (5 tests), biais retirés (4 tests) ; non attrapée : la borne `LS_SHADOWED` (sans effet de comportement : le bloc ne contient que deux emplacements, la borne protège la lecture).
- **Non vérifié** : Windows/CI ; GPU réel (RADV) ; coût (≤ 12 passes de profondeur par image dès qu'une lampe existe avec les ombres, 50 Mo de cartes à 1024 ; non chronométré) ; application non pilotée ; fuite de lumière près des coins (biais de normale sur des arêtes vives).
- **Limites** : pas de pénombre proportionnelle à la taille de la lampe (filtre fixe) ; la lampe est un point pour son ombre ; au-delà des deux premières lampes, aucune ombre ; la lumière d'une lampe sans carte traverse tout.

## ADR-0093 — Dispositif d'OIDN : GPU si possible, relais vers le CPU (suite de P7.4, complète ADR-0053)
- **Date** : 2026-11-15
- **Statut** : Accepté (aucune dépendance ajoutée ; OIDN reste chargé à l'exécution)

### Contexte
ADR-0053 n'ouvrait qu'un dispositif CPU, avec les pointeurs de l'hôte partagés directement. Un dispositif GPU (SYCL, CUDA, HIP, Metal) n'accepte pas cette mémoire : il faut des tampons OIDN. Une bibliothèque peut aussi lister un GPU dont l'exécution manque (pilote, mémoire) : le rendu ne doit pas échouer pour autant.

### Décision
- **Tampons pour tous les dispositifs** : `oidnNewBuffer` / `oidnWriteBuffer` / `oidnSetFilterImage` / `oidnReadBuffer` remplacent `oidnSetSharedFilterImage` ; un seul chemin pour le CPU et le GPU (une copie de plus sur le CPU, négligeable devant le filtre).
- **Énumération** : `oidnGetNumPhysicalDevices` + `oidnGetPhysicalDeviceInt("type")` / `String("name")` (OIDN ≥ 2.2, symboles **optionnels** : une bibliothèque plus ancienne n'offre que le CPU) ; un GPU est tout type autre que le CPU. `Denoiser::devices() -> Vec<DeviceInfo>` pour l'interface (P7.7).
- **Politique** `DevicePolicy` (`Denoiser::with_device`, champ `device`) : `Auto` (défaut : les GPU dans l'ordre d'OIDN, puis le CPU), `Cpu`, `Gpu` (erreur s'il n'y en a pas ; `Denoiser::run` se rabat alors sur l'à-trous). Un dispositif qui échoue (création, validation du filtre, exécution, mémoire) est **journalisé** (`tracing::warn!`) et le suivant est essayé : `Auto` finit toujours sur le CPU avant l'à-trous.
- **Rapport** : `Denoised::device: Option<DeviceInfo>` (nom du pilote ; `None` pour l'à-trous). Une création qui renvoie un pointeur nul lit l'erreur globale d'OIDN (`oidnGetDeviceError(NULL)`).
- `denoise/oidn.rs` devient `denoise/oidn/{mod,tests}.rs` (400 lignes).

### Conséquences
- **Vérifié (Linux, OIDN 2.4 système, CPU)** : `tests/denoise_device.rs` (5 tests : CPU nommé et bruit ÷ 4,7 ; déterminisme ; liste sans doublon ; `Gpu` sans GPU = à-trous ; `Auto` finit sur OIDN) ; test unitaire : un dispositif inexistant (id 999) passe la main au CPU, seul c'est une erreur. **Mutations** attrapées : `Auto` sans le CPU, `run_plan` qui s'arrête au premier échec.
- **Non vérifié** : **aucune exécution sur un vrai GPU** (la bibliothèque système 2.4 n'a que le dispositif CPU ; celle de Blender 2.5, avec HIP / CUDA / SYCL, ne se charge pas hors de son Flatpak) : l'énumération des GPU, `oidnNewDeviceByID` sur un GPU, le transfert par tampons de périphérique et les images volumineuses sur GPU (mémoire) ne sont donc pas éprouvés ; Windows/CI.
- **Limites** : pas de choix d'un GPU précis quand il y en a plusieurs (le premier qui marche) ; pas de réglage de mémoire maximale (`maxMemoryMB`) ; un GPU plus lent que le CPU sur une petite image est tout de même préféré (pas de mesure).

## ADR-0094 — Guides préfiltrés pour OIDN (`cleanAux`) (suite de P7.4, complète ADR-0053)
- **Date** : 2026-11-15
- **Statut** : Accepté (aucune dépendance ajoutée ; aucun symbole OIDN nouveau)

### Contexte
Les guides du traceur (albedo, normale du premier impact) sont des moyennes sur quelques échantillons : propres à plat, mais bruités sur les silhouettes, dans le brouillard, avec profondeur de champ. OIDN recommande de les nettoyer avec deux filtres `RT` à part (un par guide, sur place) puis de lancer le filtre principal avec `cleanAux = true`, ce qui lui dit de leur faire confiance.

### Décision
- `denoise/oidn/filter.rs` (nouveau ; `run_on` y quitte `mod.rs`, qui repasse sous 400 lignes) : `prefilter_guide` crée un filtre `RT` dont la seule entrée est le guide (`albedo`, puis `normal`) et dont la sortie est le même tampon ; ils s'exécutent avant le filtre principal, qui reçoit `cleanAux` = vrai. Mêmes tampons et mêmes dispositifs que ADR-0093 (le relais GPU → CPU couvre aussi le préfiltre).
- `Denoiser::prefilter` / `with_prefilter` : **actif par défaut**. L'à-trous l'ignore.

### Conséquences
- **Vérifié (Linux, OIDN 2.4, CPU)** : `tests/denoise_prefilter.rs` (3 tests) : guides très bruités → erreur 0,0148 contre 0,0181 sans préfiltre ; guides propres → 0,0071 contre 0,0099 ; à-trous inchangé. **Mutations** attrapées : guides jamais nettoyés (0,057), `cleanAux` jamais posé.
- **Observé** : sur des guides très bruités, `cleanAux` vrai est un peu moins bon que faux (0,0148 contre 0,0140 avec seulement le nettoyage) ; sur des guides propres c'est nettement meilleur. Choix : toujours vrai (cas réel = guides moyennés).
- **Non vérifié** : un GPU réel ; des guides d'un vrai rendu à faible nombre d'échantillons (test synthétique) ; coût (deux passes sur images de 3 flottants).
- **Limites** : pas de préfiltre pour l'à-trous ; reflets suivis des miroirs, variance plus fine et progressif restent à faire.

## ADR-0095 — Reflets suivis dans les guides du débruiteur (suite de P7.4, complète ADR-0053)
- **Date** : 2026-11-15
- **Statut** : Accepté (aucune dépendance ajoutée ; shader seul)

### Contexte
Les guides (albedo, normale) sont ceux du premier impact de la caméra. Sur un miroir, c'est le miroir : un gris uni, normale vers le haut. Le débruiteur y voit une surface plate et lisse ce qu'elle reflète, alors que la vraie image est celle de l'objet reflété (détail, arêtes).

### Décision
- **Suivi** (`shaders/pathtrace.wgsl`) : sur un rebond net (`Bounce::sharp`) d'un **miroir**, les guides ne sont pas figés : `feat_set` repasse à faux, le prochain impact (surface, ciel, étoile, brume) les remplace. La **teinte** `feat_tint` (produit des poids de rebond des miroirs, plafonnés à 1) multiplie l'albedo, pas la normale. Si le chemin s'arrête avant, les valeurs du miroir restent.
- **Qu'est-ce qu'un miroir** (`is_mirror`) : décidé sur la **surface**, pas sur le lobe tiré : au moins 90 % de son albedo spéculaire (+ vernis) est dans des lobes nets (alpha ≤ `STAR_ALPHA`, comme pour les étoiles). Un vernis sur une base diffuse n'en est pas un (4 % de reflet) : ses guides restent ceux de la base, sans mélange selon le lobe tiré.
- **Une seule fois** : `feat_open` ferme le suivi dès que les guides ont atterri sur une surface non spéculaire ; sans cela, le rebond de cette surface sur un sol miroir rouvrait les guides (bug trouvé au premier essai : moitié des échantillons sur le ciel).

### Conséquences
- **Vérifié (Linux, `llvmpipe`, OIDN 2.4 CPU)** : `tests/denoise_mirror.rs` (3 tests) : sol miroir sous une boule rouge → albedo 0,77 (rouge × 0,9 du miroir), normale de la boule renversée ; ciel reflété = couleur du ciel sans normale ; boule directe et sol mat inchangés ; sol verni = guides de la base ; débruitage OIDN à 4 échantillons d'un damier reflété : erreur 0,0118 contre 0,0140 avec l'ancien guide plat (0,0149 contre 0,0186 à 2 échantillons ; 0,0092 contre 0,0116 à 8). **Mutations** attrapées : suivi jamais ouvert, teinte retirée, critère « miroir » relâché.
- **Non vérifié** : GPU réel ; Windows/CI ; un vrai décor (vaisseau métallique poli, ville) ; le gain avec l'à-trous (ses guides ne sont pas préfiltrés : le bruit d'antialiasing des guides masque l'effet, mesuré à l'avantage de l'ancien guide) ; verre / réfraction (pas géré par le traceur).
- **Limites** : miroirs rugueux (rugosité > 0,28) non suivis ; un miroir qui renvoie un autre miroir est suivi jusqu'à la première surface non spéculaire, mais la teinte est un produit approché (sans Fresnel de chaque angle fin) ; un chemin qui tire le lobe diffus d'un miroir (≤ 10 % de son albedo) garde les guides du miroir.


## ADR-0096 — Variance propre à chaque pixel pour l'à-trous (suite de P7.4, complète ADR-0053)
- **Date** : 2026-11-15
- **Statut** : Accepté (aucune dépendance ajoutée ; format de projet inchangé)

### Contexte
L'à-trous juge un voisin d'après le bruit local, estimé sur 3 × 3 pixels voisins (ADR-0053). Cette estimation compte tout écart entre voisins comme du bruit : un bord d'ombre ou un dégradé paraissent « très bruités », le filtre y tolère de grands écarts et mélange les deux côtés. Or le traceur connaît le vrai bruit : les échantillons de chaque pixel.

### Décision
- **Enregistré par le tracé** : l'emplacement `w` libre de l'albedo accumulé (`accum[i + 1].w`) somme le carré de la luminance de chaque échantillon (`shaders/pathtrace.wgsl`) ; aucun tampon ni octet de plus (48 octets par pixel, comme avant).
- **`Features::variance: Option<Vec<f32>>`** (`readback.rs`) : variance de la **moyenne** de la luminance, `(E[x²] − E[x]²) / (n − 1)` (non biaisée). `None` avec moins de deux échantillons, ou pour une image qui ne vient pas du tracé ; `DenoiseInput::check` exige la même taille que l'image. OIDN l'ignore.
- **À-trous** (`ATrousParams::sample_variance`, vrai par défaut) : si la variance est là, elle remplace l'estimation 3 × 3 au départ des passes. Elle est ramenée à l'éclairage (divisée par le carré de la luminance de l'albedo, comme la radiance) puis **lissée une fois en 3 × 3** (à 4 échantillons l'estimation d'un pixel est elle-même très bruitée, et nulle quand les échantillons s'accordent) ; les passes la propagent comme avant. Sans variance, ou à faux : l'ancien chemin, inchangé.
- **« Temporelle »** : sans objet pour une image fixe ; dans un rendu progressif (P7.7) les échantillons qui s'ajoutent jouent ce rôle (la somme des carrés suit l'accumulation).

### Conséquences
- **Vérifié (`tests/denoise_variance.rs`, 5 tests `llvmpipe`)** : sur 12 rendus à 8 échantillons de graines différentes, la variance enregistrée vaut 0,96–0,98 × l'écart réel entre rendus (sol éclairé, boule au soleil) ; ciel = 0 ; 1 échantillon = `None`. Marche d'éclairage (0,2) sous bruit connu : erreur au bord 0,0067 avec l'estimation 3 × 3 → **0,0020** avec la variance enregistrée ; loin du bord le bruit est toujours réduit (× 0,3). Taille incohérente = erreur. Sans variance = ancien chemin bit à bit. **Mutations** attrapées : `/ n` au lieu de `/ (n − 1)`, variance ignorée par le filtre.
- **Gain modeste sur un vrai rendu à 4 échantillons** (soleil de 3 de large, 96 × 64, contre 512 échantillons) : erreur 0,0345 (bruité) → 0,0325 (estimation voisine) → 0,0318 (variance enregistrée) ; mieux sur la boule (0,0460 → 0,0430), un peu moins bien sur le sol en pénombre (0,0249 → 0,0277) où l'estimation voisine, trop prudente, lisse plus. Essayés sans gain : lissage 5 × 5 / 7 × 7, mélange 25 / 50 % avec l'estimation voisine (0,0316–0,0318).
- **Non vérifié** : GPU réel ; Windows/CI ; décor réel complexe ; effet sur OIDN (qui n'a pas d'entrée de variance).
- **Limites** : la variance est celle de la luminance (un bruit de couleur pur n'y est pas) ; une luciole fait exploser la variance de son pixel (le filtre y lisse fort, voulu) ; à 2–3 échantillons l'estimation reste très imprécise.

## ADR-0097 — Guides nettoyés pour l'à-trous (suite de P7.4, complète ADR-0053 et ADR-0094)
- **Date** : 2026-11-15
- **Statut** : Accepté (aucune dépendance ajoutée ; shader et format de projet inchangés)

### Contexte
L'à-trous juge chaque voisin par l'écart d'albedo et de normale, et divise la radiance par l'albedo. Ces guides sont des moyennes de quelques échantillons : bruités sur les silhouettes, les reflets, le brouillard, la profondeur de champ. Le bruit des guides fait refuser des voisins qu'il faudrait mélanger, et (pire) la division par un albedo bruité rend l'éclairage de chaque pixel faux d'un facteur différent. OIDN a son préfiltre depuis ADR-0094 ; l'à-trous n'en avait pas.

### Décision
- **`denoise/guides.rs`** (nouveau) : filtre bilatéral conjoint sur (albedo, normale), B3-spline 5 × 5, **2 passes** à pas doublé (portée ±6). Le poids d'un voisin chute avec l'écart du couple : `exp(-(Δalbedo²/σa² + Δnormale²/σn²))`, σa = 0,45, σn = 0,7 (`GuideParams`) ; un vrai bord, très supérieur au bruit, reste net. Valeurs non finies comptées pour 0.
- **L'albedo nettoyé sert aussi à diviser / remultiplier** la radiance (essai avec seulement les poids nettoyés : pire que sans, 0,0716 contre 0,0369 : c'était la division par l'albedo bruité).
- **Commande** : `Denoiser::prefilter` (déjà là pour OIDN, vrai par défaut) pilote aussi l'à-trous ; `ATrousParams::guides: Option<GuideParams>` règle ou coupe le nettoyage. Sans préfiltre ou avec `guides: None` : l'ancien chemin, bit à bit.

### Conséquences
- **Vérifié (Linux, `llvmpipe`)** : `tests/denoise_guides.rs` (5 tests) et `guides.rs` (3 tests unitaires) : guides très bruités (±0,25) : erreur 0,0369 → 0,0133 ; guides propres inchangés (0,0061) ; bord conservé. Vrai rendu (boule à damier dans un miroir, 4 échantillons, `tests/denoise_mirror.rs`) : réflexion 0,0178 → 0,0149, image entière 0,0136 → 0,0132. **Mutations** attrapées : pas de nettoyage, sans arrêt aux bords.
- **Réglage** : σ plus larges (0,6 / 0,9) nettoient plus sur le synthétique (0,0116) mais dégradent la réflexion réelle (0,0152) ; 0,3 / 0,5 : 0,0235 et 0,0147. Retenu : le milieu.
- **Limites** : un détail plus fin que ±6 pixels et de faible contraste d'albedo peut être adouci ; coût : 2 passes de 25 taps sur 2 guides (négligeable devant les passes de l'à-trous) ; non vérifié : GPU réel, Windows/CI, décor complexe.

## ADR-0098 — Débruitage progressif pendant le rendu (suite de P7.4, complète ADR-0053 et ADR-0096)
- **Date** : 2026-11-15
- **Statut** : Accepté (aucune dépendance ajoutée ; `std::thread` + `Mutex` / `Condvar`)

### Contexte
Le débruitage ne s'appliquait qu'à une image finie. Un rendu long doit montrer une image propre dès les premiers échantillons, sans que le tracé attende le filtre (UI jamais gelée, P7.7). La lecture du tampon d'accumulation doit rester sur le thread du rendu (le GPU est piloté d'ici) ; le filtre, lui, est du CPU pur.

### Décision
- **`Render::snapshot() -> Snapshot`** (`readback.rs`) : image + guides + nombre d'échantillons, **une seule lecture** du tampon (`read_linear` / `read_features` partagent les mêmes fonctions de conversion), possédé donc envoyable à un autre thread.
- **`ProgressiveDenoiser`** (`denoise/progressive.rs`) : un thread de travail qui exécute `Denoiser::run`. `submit` **remplace** l'instantané en attente (seul le plus récent compte) ; `take` rend la dernière image finie, une fois (`Frame { samples, size, image }`, erreur comprise) ; `busy` ; `cancel` jette l'attente, le résultat non repris, et **fait disparaître** celui en cours (compteur de génération : un calcul de filtre ne s'interrompt pas) ; `Drop` arrête et attend le thread.
- **`update(&Render, done)`** à appeler entre deux pas : prend un instantané quand `Cadence` le dit (par défaut après 2 échantillons puis ×2 : 2, 4, 8, 16, …) **sauf si le thread est occupé** (aucune lecture GPU inutile), et toujours à la fin du rendu (`done`) pour que l'image finale soit débruitée.
- Hors périmètre : bascule et réglages dans l'interface, thread de rendu lui-même (P7.7).

### Conséquences
- **Vérifié (Linux, `llvmpipe`)** : `tests/denoise_progressive.rs` (9 tests) + 2 unitaires (cadence) : instantané = `read_linear` / `read_features` ; images dans l'ordre 2, 4, 8, 16 et la dernière = débruitage direct (à-trous, bit à bit) ; image finale mise en file hors cadence (10 échantillons) ; occupé = aucune lecture ; le dernier instantané remplace celui en attente ; annulation d'un calcul **en cours** (image 1200 × 900) et d'un résultat fini ; erreur remontée ; `Drop` sans blocage. **OIDN 2.4 (CPU)** : erreur contre la vérité, brute → débruitée : 2 éch. 0,0524 → 0,0293, 4 : 0,0373 → 0,0243, 8 : 0,0279 → 0,0192, 16 : 0,0201 → 0,0158. **Mutations** attrapées : génération non incrémentée, lecture malgré l'occupation, image finale jamais forcée.
- **Limite de l'à-trous** : à partir de 4 échantillons il ne bat plus la somme brute sur cette scène (4 : 0,0375 contre 0,0373 ; 16 : 0,0240 contre 0,0201) — son flou dépasse le bruit restant. Sans OIDN, l'interface devra n'appliquer le filtre qu'aux premiers échantillons ou mélanger selon le nombre d'échantillons (à traiter en P7.7).
- **Non vérifié** : GPU réel ; Windows/CI ; durée du filtre sur 4K / 8K (la lecture seule du tampon fait 48 octets par pixel, ~400 Mo en 4K) ; OIDN sur GPU ; branchement dans l'application.
- **Limites** : un résultat que le suivant dépasse avant d'être repris est perdu (voulu) ; pas d'annulation du filtre lui-même (OIDN offre un moniteur de progression, non branché).

## ADR-0099 — Premier branchement du traceur dans l'application : rendu, bascule et réglages du débruitage (suite de P7.4, début de P7.7)
- **Date** : 2026-11-16
- **Statut** : Accepté (aucune dépendance externe ; `space3d-app` dépend désormais de `space3d-pathtracer`)

### Contexte
Le traceur et son débruitage n'existaient qu'en bibliothèque : aucun écran ne les pilotait et les panneaux « Réglages de rendu » / « Aperçu » du poste Rendu étaient des placeholders. Régler le débruitage dans l'interface suppose donc un premier rendu de bout en bout. Choix de l'utilisateur : **tranche verticale minimale** (pas le rendu en arrière-plan complet de P7.7).

### Décision
- **Pont scène → traceur** (`app/path_scene.rs`) : maillages (matériau d'objet + matériau par face), planètes, étoiles, lampes, volumes, brouillard, monde (nébuleuse), caméra de la vue 3D (`tan_half_fov` → `fov_y`), identifiants comme le viewport (`object_id`). Villes et champs d'astéroïdes (couches instanciées du viewport) **non portés**.
- **Pilote** (`app/path_render.rs`, `PathRender`) : un rendu à la fois sur l'appareil de l'interface ; chaque image dessine des pas pendant ≤ 10 ms (le pas = un échantillon d'une tuile de 128 px : annulation immédiate, jamais de gel), puis `ProgressiveDenoiser::update` / `take` ; l'image affichée est une texture egui (lecture sRGB 8 bits, brute rafraîchie au plus tous les 250 ms). Le calcul du filtre reste sur le thread de travail de `ProgressiveDenoiser` ; le tracé, lui, reste sur le thread de l'interface (le thread de rendu est la suite de P7.7).
- **Réglages** (`ui/render_settings.rs`, dans `settings.json`, champs absents = défauts, valeurs bornées à la lecture) : taille (640×360 … 1920×1080), échantillons, `DenoiseMode` {Désactivé, Auto (OIDN sinon à-trous), OIDN seul, à-trous seul}, **limite de l'à-trous** (4 par défaut). Les réglages de débruitage s'appliquent **en direct** : changer de mode recrée le travailleur et redemande un instantané, y compris sur un rendu terminé.
- **Règle d'affichage** (réponse au problème d'ADR-0098) : une image OIDN est toujours montrée ; une image de l'à-trous seulement jusqu'à `atrous_samples` échantillons, au-delà l'image **brute**. Désactivé = brute.
- **Annuler** garde l'image calculée et la débruite une dernière fois. Taille / échantillons sont figés pendant un rendu.
- Panneaux (`ui/render_panel.rs`) : ne connaissent ni le traceur ni wgpu ; ils émettent `RenderCommand` et affichent `RenderStatus` (progression, filtre et dispositif OIDN de l'image montrée, erreur).
- Outil de dev : `SPACE3D_DEV_RENDER=1` ouvre le poste Rendu et lance un rendu ; avec `SPACE3D_SCREENSHOT`, la capture attend la fin du rendu.

### Conséquences
- **Vérifié (Linux, `llvmpipe`)** : `app/path_render_tests.rs` (5 tests : rendu jusqu'au bout, limite de l'à-trous appliquée en direct, bascule Désactivé → à-trous → Désactivé après la fin, annulation, taille invalide) ; 2 unitaires de la règle d'affichage ; `path_scene` (3) ; `render_panel` (dessin dans tous les états, bornes) ; `settings` (aller-retour, bornes, défauts). **Mutations** attrapées : limite de l'à-trous ignorée (2 tests), changement de mode en direct ignoré.
- **Limites** : pas de bascule OIDN **sur GPU** dans l'interface (`DevicePolicy::Auto`) ; pas de barre de progression pour le filtre ; changer la taille après un rendu ne redimensionne que le prochain ; tracé sur le thread de l'interface (une tuile lente = une image lente) ; pas de sauvegarde de l'image rendue ; villes et champs d'astéroïdes absents du rendu ; la caméra est celle de la vue 3D (rapport d'image du rendu ≠ celui de la vue : seul l'angle vertical est conservé).

## ADR-0100 — Occlusion ambiante tracée (suite de P7.5)
- **Date** : 2026-11-16
- **Statut** : Accepté (aucune dépendance ajoutée ; format de projet inchangé)

### Contexte
L'AO du viewport (ADR-0044) est une estimation en espace écran (profondeur seule) : elle ne voit ni ce qui est hors champ, ni derrière un objet, ni plus fin qu'un pixel. Le traceur peut la mesurer pour de bon. Il restait aussi à fixer les conventions pour que les deux passes soient interchangeables dans le compositeur.

### Décision
- **Un rayon par échantillon** (`shaders/pathtrace_ao.wgsl`, `ao_main`, même disposition de liaisons, un troisième pipeline) : rayon caméra par un point **décalé** du pixel (arêtes anti-crénelées, passe moyennée comme beauty / émission du viewport), puis un rayon de **direction pondérée par le cosinus** (Malley) dans l'hémisphère, de longueur `radius`, test « un bloqueur quelconque » (`any_hit`). Visibilité = part des rayons libres ; fond = 1 (blanc, comme le viewport). Un anneau bloque à proportion de sa densité (le tirage normal de `trace`).
- **Normale géométrique (à facettes)**, pas la normale lissée : l'AO du viewport la lit dans la profondeur, donc elle est plate aussi ; la normale lissée enverrait des rayons sous les facettes d'un maillage grossier et l'assombrirait. Corps : normale analytique de la sphère / de l'ellipsoïde ; anneau : normale du plan.
- **API** : `PathTracer::ambient_occlusion(scene, camera, options, &AoOptions) -> Vec<f32>` (`0..=1`, ligne par ligne). `options.samples` = nombre de rayons par pixel. `AoOptions { radius, intensity }` : rayon en unités de scène (plancher 10⁻⁶), **intensité appliquée à la moyenne** (`visibilité^intensité`, côté CPU : même sens que le viewport). Le rayon passe par un `vec4` de plus dans les paramètres (`ao`, `PARAMS_SIZE` 75 `vec4`). Même graine par (pixel, échantillon, seed) : le découpage en tuiles ne change pas un pixel.
- **Pas la même formule que le viewport** : celui-ci est un estimateur de type Alchemy avec biais et gain ; le traceur mesure la visibilité. Les deux sont « 1 = ouvert, 0 = fermé, rayon en unités de scène », mais les valeurs ne sont pas égales pixel à pixel (comparaison : reste de P7.5).

### Hors périmètre
- Comparaison viewport / traceur ; branchement dans l'application et export (P7.7 / P8.8) ; AO sur la lumière indirecte (c'est de l'occlusion, pas de l'illumination globale) ; débruitage de la passe (à peu d'échantillons elle est tachetée).

### Conséquences
- **Vérifié** (`tests/ao.rs`, 5 tests `llvmpipe`, valeurs analytiques) : sol + mur infini à 0,5 : visibilité = 1 − segment circulaire du disque (0,503 à rayon 100, 0,805 à rayon 1, ± 0,025), **exactement 1** si le mur est au-delà du rayon, intensité 2 = carré de l'intensité 1 ; sphère de rayon 1 à 2 au-dessus du point : 0,75 (= 1 − (R/h)²), exactement 1 si le rayon n'atteint pas la sphère ; sol nu et ciel : 1 partout ; pièce fermée vue de l'intérieur (milieu d'un mur) : < 0,02 à rayon 100, **exactement 1 à rayon 0,01** (aucune facette ne s'ombre) ; tuiles de 7 px = tuile de 256 px bit à bit, et l'image n'est pas constante. **Mutations** : rayon ignoré (3 tests échouent), tirage uniforme (1), pas de décalage d'origine (2).
- **Non couvert** : GPU réel (RADV), Windows ; maillages lissés / instances / villes (même `trace` que l'image) ; comparaison numérique avec le viewport.

## ADR-0101 — Comparaison des passes viewport / traceur (fin de P7.5)
### Décision
- **Un test d'intégration qui fait tourner les deux** (`crates/space3d-pathtracer/tests/viewport_match.rs`) : même dispositif GPU, même scène (dalle, bloc émissif tourné, boule grossière 16 × 8, identifiants 3 / 7 / 9), même caméra (`PtCamera` déduite de `Camera::eye` / `basis_f64`), passes du viewport par `begin_export` (1 échantillon) et du traceur par `passes` / `ambient_occlusion`. `space3d-render` devient **dev-dépendance** du traceur (aucun cycle : le rendu ne dépend pas du traceur ; la bibliothèque ne dépend toujours pas du rendu).
- **Comparaison là où les deux voient le même objet** : les silhouettes n'ont pas les mêmes règles (rastériseur / rayon au centre du pixel), donc l'ID est comparé en part de pixels différents (< 0,5 %), les autres passes sur les pixels d'accord.
- **Seuils** (mesurés sur `llvmpipe`, marge d'un facteur ≥ 2) : ID 0 pixel sur 16 000 ; profondeur : écart relatif max 2,6·10⁻⁴ (le code 16 bits logarithmique fait des pas de 4·10⁻⁴), seuil 10⁻³ ; normale : cosinus moyen 0,99999 et pire 0,99998 à ombrage égal ; émission : ± 2 sur 8 bits après sRGB ; AO : écart moyen 0,035 et corrélation 0,87 (seuils 0,08 / 0,75) : ce n'est **pas** la même formule (ADR-0100), on vérifie qu'ils assombrissent les mêmes endroits.
- **Écart révélé, non corrigé** : `FlatMesh::normals` est à facettes, le viewport ombre donc **tous les maillages à plat**, alors que l'appli trace avec `smooth_angle = 30°` (ADR-0052). Sur un maillage courbe grossier la normale du traceur s'écarte de celle du viewport (cosinus min. 0,974 sur la boule 16 × 8) ; dalle et cube : identiques. L'ADR-0068 disait « comme le viewport » : vrai à `smooth_angle = 0`, plus avec le réglage de l'appli. Le traceur garde le lissage (la passe suit l'image) ; un test fixe les deux comportements.

### Hors périmètre
- Image finale (beauty) viewport contre traceur (les deux ne sont pas censés être égaux : GI, ombres, brume) ; branchement dans l'appli.

### Conséquences
- **Vérifié** (`llvmpipe`) : 6 tests. **Mutations** attrapées : FOV du traceur + 3 % (4 échecs), identifiants décalés (5), rayon d'AO du traceur 0,3 au lieu de 1 (1), émission 0,10 → 0,12 (1), lissage dans le test à ombrage égal (1).
- **Non couvert** : GPU réel (RADV), Windows ; instances / villes / planètes / anneaux (le viewport et le traceur n'ont pas la même géométrie pour une planète : sphère impostor contre maillage ou ellipsoïde analytique) ; caméra à rapport d'image ≠ 1,6.

## ADR-0102 — Passes du traceur dans l'aperçu du poste Rendu (fin de P7.5)
### Décision
- **Un sélecteur « Afficher » au-dessus de l'aperçu** : Image / Profondeur / Normale / Émission / ID / Occlusion (`RenderView`, état du panneau, **non persisté** : une vue de passe n'a de sens que pour le rendu en cours). Le shell l'expose (`render_view`, `set_render_view`), l'appli le lit à chaque image (`Display { view, ao }`).
- **Passes à la demande, sur un thread** (`app/path_passes.rs`) : la première vue autre que l'image lance `PassJob` (passes + AO d'un coup, `Arc<PathTracer>` partagé, scène et caméra **du rendu** gardées dans le job, pas celles de la vue 3D courante). L'interface ne bloque pas ; changer de vue ensuite est instantané. Un nouveau rendu abandonne le calcul en cours (le thread finit seul, son résultat est ignoré).
- **Identifiant = numéro de nœud + 1** : déjà celui de `object_id` du viewport, utilisé par `path_scene::build` pour objets et corps. Couleur d'ID par pas de teinte « nombre d'or » (stable, voisins distincts), 0 = noir.
- **Conversions** (données, pas des images) : profondeur proche = clair / loin = sombre (min–max des pixels touchés), normale `n·½+½`, émission en sRGB écrêtée, AO en gris direct.
- **Rayon d'AO** : celui du réglage d'AO du viewport ; en automatique, part (`AoParams::reach`) de la **profondeur médiane** vue (le traceur ignore la distance d'orbite). 8 rayons par pixel (aperçu).

### Hors périmètre
- Export des passes en fichiers (P8.8) ; annulation d'un calcul de passes en cours ; passes en haute qualité (plus de rayons d'AO, débruitage) ; survol d'un pixel pour lire le nœud.

### Conséquences
- **Vérifié** : tests unitaires des conversions (5), test `llvmpipe` d'intégration (rien calculé sans demande, profondeur / ID / AO calculés puis conservés, couleur d'ID d'une planète au centre, ciel noir) ; app réelle sur RADV (X11) : profondeur et ID d'un cube, `docs/screenshots/p7.5-passe-*.png`.
- **Non couvert** : Windows ; clic réel sur le sélecteur (la vue vient du crochet de dev `SPACE3D_DEV_RENDER=depth|normal|emission|id|ao`) ; normale, émission et AO dans l'appli réelle (seuls profondeur et ID capturés) ; villes / champs (absents du rendu).

## ADR-0103 — Repli CPU du traceur (P7.6)
### Décision
- **Un second traceur, `CpuRender`** (`space3d-pathtracer/src/cpu/`), qui lit la **même** `PtScene` / `PtCamera` / `RenderOptions` que le GPU et rend les mêmes objets (`Snapshot`, image linéaire, guides albedo / normale / variance) : le débruiteur et l'appli n'ont pas à savoir qui a dessiné. Un pas = un échantillon d'une bande de `options.tile` lignes, lignes tracées en parallèle (**rayon**, MIT/Apache-2.0, prévu par l'ADR-0001) ; annulable entre deux pas, comme les tuiles du GPU. Même graine par pixel (hachage PCG du shader) : l'image ne dépend ni des bandes ni du nombre de threads.
- **Même modèle, mêmes tables, pas de portage approximatif** : `surface.rs` reprend `surface` / `brdf` / `bounce` du shader (Lambert + GGX à normales visibles + compensation de diffusion multiple de Kulla-Conty, **avec la même table** `multiscatter::table()`), `path.rs` les lampes (soleil en cône, point en boule, rectangle), les normales lissées et la levée des rayons d'ombre (ADR-0052 / 0067). La BVH est celle du GPU (`Bvh::build`), parcourue avec une pile fixe (`trace.rs`).
- **Ce que le CPU ne dessine pas** : planètes / anneaux, étoiles, brouillard, volumes, nébuleuse (le ciel reste une couleur unie), vernis, couches de coque, damier, carte d'émission à motif (comptée pour sa moyenne), instances (les objets sont dépliés en triangles : mémoire, pas de différence d'image). `cpu_limits(&scene) -> Vec<CpuLimit>` les liste pour que l'interface prévienne. Pas d'échantillonnage explicite des triangles émissifs ni du ciel : trouvés par les rebonds (sans biais, plus de bruit).
- **« GPU faible »** : `GpuCapabilities::supports_gpu_path_tracing` exigeait 6 tampons de stockage alors que le shader en lie **8** (`PATH_TRACER_STORAGE_BUFFERS`) : un appareil à 6 ou 7 aurait échoué à la compilation au lieu de se replier. Corrigé, avec test.

### Hors périmètre
- **Branchement dans l'appli** (choisir GPU / CPU selon `supports_gpu_path_tracing`, avertir avec `cpu_limits`) : P7.7, qui sort de toute façon le tracé du thread de l'interface (un échantillon CPU d'une grande image dure plus que les 10 ms par image que le GPU se donne). Arbre de lumières, planètes, brume : à porter si le besoin se présente.

### Conséquences
- **Mesuré sur `llvmpipe` (512–2048 échantillons, blocs de 8 × 8 px ; erreur relative à `max + 0,02`)** : scène de lampes (soleil + point + rectangle, métal rugueux, brillant, boule émissive) moyenne à 0,1 %, bloc moyen 0,22 %, pire 1,9 % ; maillage grossier lissé + reflets rasants : bloc moyen 0,29 %, pire 2,2 % ; surfaces émissives (ombrage plat) : 0,37 % / 2,9 %. Seuils des tests : 0,5–0,6 % en moyenne par bloc, 5 % au pire (marge ≥ 1,5 ×, le bruit du GPU compris).
- **Mutations attrapées** : sans diffusion multiple, soleil sans π, sans Fresnel dans le BRDF ou dans le rebond ; la levée d'ombre a son test unitaire (son effet est invisible à l'image à cette échelle).
- **Écart connu** : sur un maillage **grossier et lissé** éclairé par une surface émissive, le GPU diffère du CPU jusqu'à ~ 8 % sur la boule : ses échantillons explicites peuvent pointer sous une facette, ses rebonds jamais (ils sont coupés) ; le CPU n'a que les rebonds. Le test des surfaces émissives est donc fait en ombrage plat.
- **Non vérifié** : Windows / CI ; GPU réel (RADV : seul `llvmpipe` a servi de référence) ; performances CPU (non mesurées : seul le test à 64 × 48 px).

## ADR-0104 — Rendu en arrière-plan (P7.7)
### Décision
- **Un thread de rendu par rendu** (`space3d-pathtracer/src/background.rs`, `BackgroundRender`). Il construit la scène (BVH, tampons : jusqu'ici sur le thread de l'interface), dessine chaque pas (une tuile-échantillon GPU / une bande CPU), lit l'image et fabrique les instantanés du débruiteur. L'interface ne fait que **sonder** : `state()` (phase `Preparing / Running / Done / Cancelled / Failed`, progression fine par pas, échantillons), `take_raw()` (image 8 bits publiée au plus toutes les 250 ms, plus une dernière), `take_snapshot()`. Le verrou partagé ne couvre jamais un pas, une lecture GPU ni une conversion : un sondage ne bloque pas (test : < 50 ms).
- **`Engine { Gpu(Render), Cpu(CpuRender) }`** : le thread ne sait pas lequel il pilote. `prepare` est une fermeture exécutée dans le thread (`tracer.begin` ou `CpuRender::begin`) : l'échec (taille, scène trop grande) et même une panique deviennent `Phase::Failed(message)`, jamais un plantage.
- **Annulation** : un drapeau lu entre deux pas (latence = un pas) ; l'image dessinée est publiée une dernière fois (elle reste affichée et peut être débruitée). La préparation ne s'interrompt pas (BVH). Lâcher le handle annule et attend la fin du pas.
- **Débruitage** : le thread fait les instantanés à la cadence 2 / 4 / 8… (`Publish::cadence`) quand `set_snapshots(true)`, l'appli les confie à `ProgressiveDenoiser::submit` (autre thread, dernier gagne). Après la fin le thread **garde le rendu** (attente 50 ms) pour servir `snapshot_now()` : activer le débruitage après coup marche toujours. `ProgressiveDenoiser::update` (instantané sur le thread appelant) n'est plus utilisé par l'appli.
- **GPU / CPU** : réglage `RenderDevice { Auto, Gpu, Cpu }` (fichier de réglages, défaut `Auto`). `Auto` = GPU si `supports_gpu_path_tracing`, sinon processeur ; `Gpu` sur un appareil incapable est refusé avec un message (pas de compilation de shader qui planterait). Le traceur GPU n'est plus compilé au démarrage mais au premier rendu GPU. Sur le processeur, le panneau affiche « Tracé par le processeur » et un avertissement par élément de `cpu_limits` (planètes, étoiles, brouillard, volumes, nébuleuse, couches de surface) ; les passes de données (profondeur, ID…) restent **GPU seulement**.
- L'appli repeint toutes les 33 ms tant que le rendu va (sondage), au lieu de repeindre en continu.

### Hors périmètre (→ P7.8)
- Villes et champs d'astéroïdes dans le rendu, enregistrement de l'image, choix du dispositif OIDN, passes sur le processeur, annulation des passes en cours.

### Conséquences
- **Vérifié (Linux, `llvmpipe` + RADV)** : `tests/background.rs` (9) : fin normale (image + instantané), pas d'instantané sans demande, annulation (< 5 s, image + instantané conservés), sondage rapide sous charge, fermeture du handle, échec + panique, instantané pour un nouvel écouteur (en cours / après la fin), **image GPU du thread = image synchrone, octet pour octet** ; `path_render_tests.rs` (+ 3) : processeur (démarrage < 250 ms, limites, ticks < 100 ms, ciel dessiné, débruité), repli `Auto` / refus de `Gpu`, annulation CPU ; appli réelle sur RADV : rendu GPU débruité (OIDN) et rendu processeur avec avertissement (`docs/screenshots/p7.7-*.png`).
- **Non vérifié** : Windows / CI ; performances CPU / ressenti de fluidité de l'interface pendant un gros rendu GPU (RADV) ; clic réel sur le choix de dispositif (réglage posé par le crochet de dev `SPACE3D_DEV_RENDER_DEVICE=cpu`).
- **Écart connu** : une scène dont le ciel est une nébuleuse et sans lampe est **noire** sur le processeur (il ne dessine pas la nébuleuse) : l'avertissement le dit, rien de plus pour l'instant.

## ADR-0105 — Villes, champs d'astéroïdes, enregistrement et dispositif OIDN dans le rendu (P7.8)
### Décision
- **Villes et champs dans le rendu** : `app/path_layers.rs` reconstruit le modèle (`city_model` / `asteroid_model`, mêmes recettes et mêmes graines que le viewport, donc même ville) et fait de chaque bâtiment / rocher un `PtObject`. Tous les objets d'un prototype partagent le **même `Arc<FlatMesh>` et le même `Arc<[u32]>` de matériaux de faces** : le BVH à deux niveaux (ADR-0051) les range une seule fois (une ville = les triangles de ses prototypes). Niveau de détail maximal (`full` pour les bâtiments, `levels[0]` pour les rochers) : le rendu n'a pas de LOD. Matériaux : coque = matériau du nœud, autres surfaces = `SceneCity::surfaces` (comme le viewport) ; identifiant d'ID = celui du nœud (une ville = un identifiant). Matrice d'instance = `monde × T(position) · R(yaw / rotation) · S(échelle)` : celle du viewport, sans cisaillement du nœud.
- **Scène construite hors du thread de l'interface** : `SceneData` est possédée (copies des listes du shell), `path_build::Building` la convertit sur un thread (`render-scene`) ; `PathRender::start_scene` rend la main tout de suite (« Préparation de la scène… »), `tick` lance le rendu (`start`) quand la scène arrive. Annuler pendant la conversion abandonne le rendu. Ceci clôt « `path_scene::build` sur le thread de l'interface ».
- **Enregistrer l'image** : champ « Nom du fichier » + bouton au-dessus de l'aperçu ; `Shell::take_render_save` résout le nom comme l'export d'image (relatif → dossier des projets, `.png` ajouté) ; `PathRender::save` écrit en PNG RGBA 8 bits **l'image affichée** (rendu débruité tel que montré, ou la passe à l'écran), `path_save::write_png` (fichier complet ou absent). Retour par la barre d'état de l'export d'image (`image_exported` / `image_failed`). Un PNG 8 bits sRGB, pas de flottant : l'EXR et les passes en fichiers restent P8.8.
- **Dispositif OIDN** : réglage `OidnDevice { Auto, Cpu, Gpu }` (`RenderSettings::oidn_device`, fichier de réglages, défaut `Auto`) → `DevicePolicy` du débruiteur ; **appliqué en direct** comme le filtre (nouveau débruiteur, image recalculée). Actif seulement pour Auto / OIDN. `Gpu` sans carte pilotable par OIDN donne le filtre intégré (comportement de la bibliothèque, ADR-0093).
- `path_render.rs` coupé (`path_render/launch.rs` : démarrer / annuler / enregistrer ; `path_render/wire.rs`) pour rester sous 400 lignes.

### Conséquences
- **Vérifié (Linux)** : `path_layers` (4 tests : nombre d'objets = placements, prototypes partagés, matrice, matériaux de faces, recette invalide), `path_save` (2), `path_render_tests` (+ 4 sur `llvmpipe` : ville et champ ajoutent bien leurs triangles au traceur — mutation « ville retirée » attrapée —, annulation pendant la conversion, PNG relu = image brute, dispositif OIDN en direct).
- **Limites** : sur le **processeur**, les instances sont dépliées en triangles (ADR-0103) : une grande ville dépasse la limite de 16 M triangles (erreur claire, pas de plantage) ; la génération du modèle ne s'annule pas ; la ville est régénérée à chaque rendu (pas de cache partagé avec le viewport).

## ADR-0106 — Moteur de graphe de compositing (P8.1)
### Décision
- **Le graphe est une donnée** (`space3d-compositor/src/graph.rs`) : `Graph` = liste de `Node { id, kind, inputs: Vec<Option<NodeId>>, position }`, identifiants jamais réutilisés (`next_id`). Les liens sont dans le nœud consommateur (une entrée = au plus un lien). `connect` refuse les cycles, les entrées inexistantes et les liens partant d'une sortie ; `order_for(sortie)` donne l'ordre topologique des seuls nœuds utiles. Fichier JSON versionné (`GRAPH_FORMAT_VERSION = 1`) relu **et revalidé** (ids, nombre d'entrées, liens, cycles) : un fichier invalide est refusé avec la raison, jamais appliqué à moitié.
- **Nœuds de départ** (`NodeKind`, étiqueté par `type` dans le JSON) : `Source { name }` (image fournie par l'appelant), `Exposure { stops }`, `Saturation { amount }`, `Mix { mode: Mix|Add|Multiply|Screen, factor }`, `Output`. Assez pour prouver le moteur (une et deux entrées, losanges) ; les effets réels arrivent de P8.2 à P8.6, chacun avec son point d'entrée WGSL.
- **Évaluation GPU** (`gpu.rs`, `shaders/composite.wgsl`) : une passe *compute* par nœud, images **`rgba16float`** linéaires (HDR), un seul `CommandEncoder`. Une entrée non reliée lit du noir transparent. Toutes les images d'une évaluation ont la même taille (sinon `SizeMismatch`). Les textures dont plus personne n'a besoin retournent dans un **réservoir** et sont réécrites (mémoire bornée sur les gros graphes / en 8K) ; les sources sont toujours des textures neuves (leur envoi précède les passes dans la file : réécrire une texture encore lue les corromprait). La conversion f32 ↔ f16 est écrite à la main (`half.rs`, testée sur les 65 536 valeurs) pour éviter une dépendance.
- **Aperçu** : l'appli (`app/composite.rs`) n'évalue que si l'espace Composition est affiché et que `(révision du graphe, tampon de l'image)` a changé ; la source « image » est l'image du rendu (débruitée si elle est affichée, sinon brute ; indépendante de la passe choisie dans l'aperçu du rendu). Résultat → sRGB 8 bits → texture egui. L'espace Composition reçoit un panneau `CompositePreview` ; un fichier de dispositions enregistré avant lui voit sa disposition « Composition » rétablie.
- **Panneau « Graphe de nœuds »** : liste, dans l'ordre d'évaluation, les nœuds utiles avec les réglages de chacun (curseurs, mode) ; « Rétablir le graphe ». Pas encore d'éditeur à canvas (P8.1b).

### Hors périmètre (→ P8.1b / suite)
- Ajouter / relier / supprimer des nœuds dans l'interface ; graphe enregistré dans le projet ; évaluation sur un autre thread ; passes du traceur comme sources ; sources de tailles différentes (rééchantillonnage) ; sortie HDR vers fichier (P8.8).

### Conséquences
- **Vérifié (Linux, `llvmpipe` + RADV)** : `tests/graph.rs` (9), `tests/gpu.rs` (10 : chaque nœud contre sa formule, losange avec recyclage, même source sur deux entrées, aller-retour fichier → même image, sRGB, erreurs), `half` (2), `layout` (+1), `composite_panel` (2), app (2). **Mutation** attrapée : libération du réservoir avant la dernière lecture.
- **Non vérifié** : Windows / CI ; **clic réel** sur les curseurs (les tests dessinent les panneaux, ne manipulent pas la souris) ; GPU sans stockage `rgba16float` en écriture (la création des pipelines se fait à la première ouverture de l'espace Composition : une erreur de validation y serait fatale) ; images 4K / 8K (lecture synchrone sur le thread de l'interface : ~33 Mo en 4K).


## ADR-0107 — Éditeur de graphe à canvas (P8.1b)
### Décision
- **Éditeur maison, sans dépendance** (`space3d-ui/src/composite_canvas.rs`, `composite_canvas/nodes.rs`) : pas de `egui-snarl` ni équivalent (une dépendance de plus à épingler pour ~300 lignes ; le modèle `Graph` reste la seule source de vérité). Les nœuds sont dessinés au `Painter`, les zones cliquables (titre, croix, ports) sont des `ui.interact` et les réglages de chaque nœud sont de vrais widgets egui dans un `Ui` enfant borné par le nœud.
- **Gestes** : glisser le titre = déplacer ; glisser d'un port de sortie (droite) à un port d'entrée (gauche) = relier (accroche à 14 px, le lien remplace l'ancien) ; clic sur une entrée reliée = délier ; croix ou touche Suppr = supprimer le nœud sélectionné (les entrées qu'il nourrissait sont libérées) ; clic droit sur le fond ou bouton « + Ajouter » = ajouter ; glisser le fond = panoramique, double-clic = retour à l'origine. Pas de zoom. Le nœud Sortie n'a pas de croix ; le menu n'en propose une que si le graphe n'en a aucune.
- **Un lien qui ferait une boucle est refusé** (`Graph::connect`) : le graphe n'est pas modifié, un avertissement traduit est affiché dans la barre d'outils jusqu'à la modification suivante.
- **Révision** : seules les modifications qui changent l'image (lien, ajout, suppression, réglage, rétablissement) font avancer `revision` et donc relancent l'évaluation ; déplacer un nœud ou le fond non. `Graph::set_position` (nouveau) déplace sans toucher aux liens.
- **Disposition** : le panneau « Graphe de nœuds » passe **sous** l'aperçu (pleine largeur, 45 % de la hauteur) au lieu d'une colonne de droite trop étroite pour quatre nœuds. Les dispositions déjà enregistrées ne sont **pas** réinitialisées (on ne défait pas l'arrangement de l'utilisateur) : « Réinitialiser la disposition » donne la nouvelle. Positions du graphe de départ espacées de 250 px (l'ancien espacement de 170 px aurait fait se chevaucher des nœuds de 220 px).

### Hors périmètre (→ P8.1c)
- Graphe enregistré dans le projet ; évaluation hors du thread de l'interface ; passes du traceur comme sources ; annuler / rétablir des modifications du graphe (le graphe n'est pas encore dans le projet, donc hors des commandes de scène) ; zoom ; sélection multiple ; copier / coller de nœuds.

### Conséquences
- **Vérifié (Linux)** : 8 tests `composite_canvas` avec une **souris simulée** (événements egui réels sur plusieurs images : lier, lien refusé, délier, déplacer, croix, panoramique + double-clic, ajout à un point d'écran quel que soit le panoramique, menu de la Sortie) + 1 test du graphe (`set_position`). **5 mutations** attrapées (début de glisser du lien ignoré, déplacement doublé, croix sans effet, boucle ignorée sans avertissement, déplacement qui relance l'évaluation).
- **Non vérifié** : Windows / CI ; Wayland ; **vraie souris** (les événements sont simulés, pas ceux d'un pilote : seuil de glissement et double-clic réels) ; menu contextuel (clic droit) et menu « + Ajouter » ouverts à la main (seule la logique d'ajout est testée) ; graphes de plus de ~30 nœuds (dessin de tous les nœuds à chaque image, sans culling).


## ADR-0108 — Graphe de compositing dans le projet, annuler / rétablir (P8.1c)
### Décision
- **Le cœur garde le graphe opaque** : `Scene::compositing()` est un `Option<serde_json::Value>` (le fichier de graphe de `space3d-compositor`, version comprise). `space3d-core` ne dépend donc ni de `wgpu` ni du compositeur (il resterait sinon lié à la pile GPU) ; il vérifie seulement que c'est un objet JSON. C'est `Graph::from_json` (côté interface) qui valide pour de bon, au chargement et à chaque annuler / rétablir. Un graphe illisible est remplacé par le graphe de départ et signalé dans la barre d'état ; le projet n'est pas refusé pour autant.
- **Format de projet 21** : champ `scene.compositing`, absent tant que le graphe est celui de départ. Les fichiers 20 sont valides tels quels (migration vide `v20_to_v21`).
- **Commande `SetCompositing`** (une étape d'annulation, clé `scene.set_compositing`, textes FR/EN). Le graphe est édité sur une **copie de travail** (`CompositePanel::graph`) à chaque image pour garder l'aperçu vivant ; `CompositePanel::committed` est celui du projet. À la fin de chaque image, si les deux diffèrent **et que le bouton de la souris est relâché**, une commande est lancée : un geste (glisser un curseur, déplacer un nœud, relier) = une étape, pas une par image. Déplacer un nœud est donc aussi une étape annulable et salit le projet.
- **Synchronisation inverse** (`Shell::sync_composite`) après annuler, rétablir, ouverture et nouveau projet : la copie de travail devient le graphe du projet ; la révision n'avance (donc l'évaluation ne se relance) que si le graphe a réellement changé.

### Reporté (→ P8.1d)
- Évaluation hors du thread de l'interface ; passes du traceur (profondeur, ID, …) comme sources du graphe. Découpés de P8.1c pour tenir la taille d'une phase.

### Conséquences
- **Vérifié (Linux)** : 2 tests de commande, 2 tests de format (aller-retour, absence, fichier 20, graphe qui n'est pas un objet), 6 tests du shell (un geste = une étape, annuler / rétablir, aller-retour par fichier, projet neuf, graphe illisible). **2 mutations** attrapées (commit pendant que le bouton est enfoncé ; pas de synchronisation après annuler). Appli réelle RADV (X11) : un projet contenant un graphe « exposition +1,5, saturation 0 » s'ouvre et l'aperçu est en gris (`docs/screenshots/p8.1c-graphe-du-projet.png`).
- **Non vérifié** : Windows / CI ; Wayland ; **vraie souris** (relâchement détecté par `pointer.any_down()`, testé en appelant `commit_composite(bool)` directement) ; enregistrer depuis l'appli puis rouvrir (couvert par le test d'aller-retour, pas fait à la main) ; Ctrl+Z pendant qu'un curseur est tenu (la modification en cours est perdue).

## ADR-0109 — Évaluation du graphe de compositing hors du thread de l'interface (P8.1d)
### Décision
- **Un thread `compositor`** (`app/composite/worker.rs`) possède le `Compositor` (construit à sa première tâche) et fait tout le travail GPU : passes, relecture sRGB 8 bits. `wgpu::Device` / `Queue` sont `Send + Sync` et déjà partagés avec le traceur. L'interface ne fait plus que **sonder** (`Worker::poll`, jamais bloquant) ; le thread demande un redessin (`Context::request_repaint`) quand un résultat est prêt.
- **Le plus récent gagne** : pendant qu'une évaluation tourne, les tâches s'empilent dans le canal et le thread ne garde que la dernière avant de repartir ; faire glisser un curseur ne crée donc aucun retard. Chaque tâche porte un identifiant ; `Composite::latest` avance à chaque changement (graphe, image du rendu, plus d'image) et **une réponse d'un identifiant plus ancien est ignorée** (pas de scintillement, pas d'ancienne image après un nouveau rendu).
- **L'ancienne image reste affichée** pendant l'évaluation, avec la note « Évaluation… » dans un coin (`Shell::set_composite_busy`, clé `composite-busy`). Une erreur d'évaluation s'affiche à côté de la dernière bonne image. Un thread mort (panique, par exemple périphérique perdu) est signalé et relancé au changement suivant : l'appli ne tombe plus avec lui.
- La conversion de l'image du rendu en flottants (`source_picture`) reste sur le thread de l'interface (une fois par nouvelle image, pas par réglage).

### Reporté (→ P8.1e)
- Passes du traceur (profondeur, normale, émission, ID, occlusion) comme sources du graphe : il faut les exposer en flottants (aujourd'hui `PassImages` ne garde que des images 8 bits d'aperçu), les calculer à la demande quand un nœud source les nomme, et choisir la source dans le nœud.

### Conséquences
- **Vérifié (Linux)** : tests `llvmpipe` du thread (le dernier de trois tâches est répondu ; un graphe sans sortie échoue sans tuer le thread ; la destruction rejoint le thread), de l'application (la tâche part sans attendre, l'image arrive plus tard, rien n'est réévalué sans changement, l'ancienne image reste pendant une nouvelle évaluation, réponse périmée ignorée). **2 mutations** attrapées (test de réponse périmée retiré ; identifiant qui n'avance pas). Appli réelle RADV (X11) : `docs/screenshots/p8.1d-evaluation-hors-thread.png`.
- **Non vérifié** : Windows / CI ; Wayland ; fluidité réelle de l'interface pendant une évaluation lourde (grande image, graphe long) ; la coalescence n'est pas couverte par un test déterministe (dépend du timing : le test vérifie seulement que la dernière tâche est répondue).


## ADR-0110 — Passes du traceur comme sources du graphe de compositing (P8.1e)
### Décision
- **Le nom du nœud « Source » désigne ce qu'il lit** : `image` (le rendu, débruité si affiché), `depth`, `normal`, `emission`, `id`, `ao` (`SOURCE_NAMES` dans `space3d-compositor`). Aucun changement de format de graphe : le champ `name` existait déjà, le fichier de projet reste en version 21. Le nœud propose la liste (FR/EN) ; un nom inconnu (fichier édité à la main) reste lisible et donne l'erreur « source manquante » à l'évaluation.
- **Valeurs flottantes linéaires** (`PassImages::source`), pas les images 8 bits d'aperçu : profondeur = distance monde dans les trois canaux avec **alpha 0 là où rien n'est vu** (et distance 0) ; normale = le vecteur (`-1..=1`, non recadré) ; émission = lumière linéaire ; occlusion = visibilité ; ID = la couleur de l'aperçu, en lumière linéaire. Un masque exact par numéro de nœud viendra avec P8.5 (il lui faudra le numéro, pas une couleur).
- **Calcul à la demande** : les passes ne sont dessinées que si l'aperçu les montre **ou** si le graphe affiché (espace Composition visible) a une source-passe atteinte par la sortie (`Graph::source_names`, `passes_wanted`). Elles sont calculées une fois par rendu, sur le thread existant (`path-passes`) ; l'évaluation attend leur arrivée (clé d'évaluation = révision du graphe + image + passes prêtes), l'ancienne image reste affichée et « Évaluation… » s'allume.
- **Rendu sur processeur** : pas de passes (le traceur CPU n'en produit pas) ; un graphe qui en lit une affiche l'erreur « the passes need a render on the graphics card » (même chose si leur calcul échoue), sans rien attendre.

### Conséquences
- Toutes les sources d'une évaluation ont la taille du rendu : pas de refus de tailles différentes.
- La copie flottante des passes double leur mémoire (5 × 16 octets par pixel) tant que le rendu existe ; acceptable aux tailles d'aperçu, à revoir pour le 8K (P8.8).
- Le message d'erreur des passes indisponibles n'est pas encore traduit (comme les autres erreurs d'évaluation).


## ADR-0111 — Nœud « Lueur » : halo et traînées directionnelles (P8.2)
### Décision
- **Un seul nœud `Glare`** (une entrée) qui **ajoute** de la lumière à l'image : mode `Bloom` (halo rond) ou `Streaks` (1 à 4 traînées réparties sur un demi-tour, `angle` de la première), `threshold` (seuil linéaire, genou doux = moitié du seuil), `intensity`, `size` (part de la largeur de l'image : indépendant de la résolution) et `tint` (lumière linéaire ; orange par défaut, comme les traînées anamorphiques rétro). Nouvelle variante de `NodeKind` : les anciens fichiers se lisent toujours, le format de graphe reste en version 1 et celui du projet en 21.
- **Passes GPU** (`shaders/glare.wgsl`, mêmes liaisons que `composite.wgsl`) : seuil → flou directionnel → addition. Le flou est une **chaîne de 4 passes à 5 prises** espacées de `u·5^i` : atteint toute position jusqu'à ±312·u (ou 0..624·u en avant) sans trou, en 20 prises au lieu de 625, avec échantillonnage bilinéaire fait à la main (`textureLoad`, noir hors image : une traînée ne bave pas sur le bord).
- **Traînée = poids exactement exponentiels** : la chaîne ne regarde qu'**en avant** (chiffres 0..4 en base 5 : chaque distance n'a qu'un chemin, donc `exp(-k·pas/λ)` par prise donne `exp(-distance/λ)` au total) ; on fait une chaîne dans chaque sens et on moyenne. Une première version à prises symétriques donnait des **paliers** (poids non monotone : 100 = 125 − 25 coûtait plus que 125), vus à l'écran puis corrigés. Longueur de chute λ = `size·largeur / 4`.
- **Halo = 3 flous en boîte** par axe (chaînes symétriques à poids égaux : une boîte exacte de 625·u), ≈ gaussienne d'écart-type `size·largeur / 3`. Pas de pyramide de résolutions : `Run` garde des textures de même taille.
- **`Run` extrait de `gpu.rs`** vers `run.rs` (+ `run/glare.rs`) pour tenir la limite de 400 lignes ; `pass` (nœud) s'appuie sur `dispatch` (textures), les intermédiaires du nœud reviennent au réservoir à mesure.

### Conséquences
- Coût d'une traînée : 8 passes plein format (+1 pour la fusion) par direction, 24 pour un halo ; acceptable aux tailles d'aperçu, à mesurer en 4K/8K (P8.8).
- Les très petites tailles (`u` < 1 pixel) ondulent d'environ ±15 % (taps plus espacés que le pixel sur la dernière passe) ; invisible aux tailles utiles, couvert par une tolérance dans le test.
- La teinte est éditée en couleur d'affichage (γ 2,2) et gardée linéaire ; pas de sélecteur HDR.


## ADR-0112 — Colorimétrie : nœuds « Courbes » et « Split-toning » (P8.3)
### Décision
- **Courbe** (`Curve`, `space3d-compositor/src/curve.rs`) : points `[x, y]` dans le carré unité, triés, au moins 2 en pratique, reliés par une **spline cubique monotone** (Fritsch–Carlson) : passe exactement par chaque point, sans dépassement ni oscillation (une courbe de retouche ne doit pas « sonner » autour d'un coude). Plate en dehors des points extrêmes. `normalized()` trie, borne et écarte les points trop proches (`MIN_POINT_GAP`) ; les fichiers sont donc relus avec n'importe quelle liste de points sans erreur.
- **Nœud `Curves`** : 4 courbes (`master`, `red`, `green`, `blue`), le maître d'abord puis le canal. Elles sont **cuites côté processeur en une table de 256 entrées** par canal (`canal(maître(x))`) envoyée comme petite texture `rgba16float` 256×1 dans la 2e entrée de la passe : aucune nouvelle liaison, aucun nouveau groupe. Le GPU interpole linéairement dans la table.
- **Domaine d'édition = valeurs d'affichage** (lumière linéaire encodée en γ 2,2), comme dans un éditeur de courbes habituel : le milieu de la courbe agit sur les tons moyens visibles, pas sur le 0,18 linéaire. **Au-dessus de 1 la courbe continue avec une pente de 1** : une valeur HDR monte toujours et la courbe droite reste exactement l'identité.
- **Nœud `SplitTone`** : gain des ombres, gain des hautes lumières (couleurs linéaires, blanc = aucun effet), `balance` (−1 à 1, position de la frontière entre les deux), `strength` (0 à 1). Le poids des hautes lumières = `smoothstep` de la luminance d'affichage autour du pivot `0,5 + 0,5·balance` (±0,35). Chaque teinte est **divisée par sa moyenne** avant d'être appliquée (la luminosité ne bouge pas quand on colore).
- **Éditeur** (`composite_canvas/curves.rs`) : dans le nœud, onglets RVB / R / V / B (canal choisi gardé dans la mémoire d'egui, pas dans le projet), carré de 150 px avec grille et diagonale ; **clic = ajouter un point, glisser = déplacer** (entre ses voisins), **double-clic ou clic droit = supprimer** (2 points restent toujours), bouton « Droite ». Un geste = une étape d'annulation (mécanisme de P8.1c).
- **Formats inchangés** : graphe 1, projet 21 (de nouvelles variantes de `NodeKind`, les anciens fichiers se relisent).
- **LUT 3D reportée en P8.3b** : lecteur `.cube`, texture 3D et nœud à part ; l'objectif de la phase (éditeur de courbes) n'en dépend pas.

### Conséquences
- 256 entrées en `f16` : l'identité n'est pas exacte au bit près (≈ 0,1 % de la valeur) ; invisible, couvert par une tolérance de 0,2 % dans les tests.
- Un clic rapide ailleurs avant un double-clic est compté comme triple clic par egui (position de l'avant-dernier clic ignorée) : la suppression accepte donc aussi le triple clic.
- La courbe de luminance seule (sans changer la teinte) et les courbes en teinte / saturation ne sont pas faites.


## ADR-0113 — Nœuds d'objectif et de pellicule : vignette, aberration chromatique, grain, netteté (P8.4)
### Décision
- **P8.4 est coupée en deux** (comme P8.1 / P8.3) : les quatre effets qui n'ont besoin que de l'image (ici) ; le **flou de profondeur et le brouillard**, qui lisent la passe de profondeur en 2ᵉ entrée, forment **P8.4b**. Même ligne de feuille de route.
- **Quatre nœuds à une entrée** (`Vignette`, `ChromaticAberration`, `Grain`, `Sharpen`), un nœud par effet (pas de « nœud objectif » à cases à cocher : on les ordonne, les désactive et les relie librement). `shaders/lens.wgsl`, mêmes liaisons que les autres passes ; formats de graphe et de projet inchangés (1 / 21).
- **Vignette** : `d` = distance au centre / distance centre-coin (le coin vaut 1, quel que soit le format), poids `smoothstep(radius, 1, d)`, gain `2^(-strength·poids)` : la force est en **diaphragmes perdus dans les coins** (négative = éclaircit). Multiplicatif, donc le HDR garde ses proportions.
- **Aberration chromatique** : le rouge est échantillonné à `p − (p − centre)·amount` (il sort, il est agrandi), le bleu à `p + …` (il rentre) ; le vert ne bouge pas. `amount` est une **part de la distance au centre** (indépendant de la résolution, nul au centre). Bilinéaire fait à la main, bord **prolongé** (une frange au bord ne noircit pas).
- **Grain** : gain `1 + amount·n`, `n` triangulaire dans `[-1, 1)` (somme de deux nombres uniformes), **le même sur les trois canaux** (grain gris), par **cellule** de `size` pixels. Nombres issus d'un **hachage entier PCG** (`cellule`, `seed`) : mêmes valeurs sur tout GPU, répétable par graine (la graine passe en flottant dans l'uniforme : 24 bits utiles). Multiplicatif : le noir reste noir et le grain suit la lumière.
- **Netteté** (masque flou) : flou gaussien **séparable** (2 passes, σ = `radius` borné à `MAX_SHARPEN_RADIUS` = 4 px, prises jusqu'à ±3σ, bord prolongé) puis `max(c + amount·(c − flou), 0)` : jamais de lumière négative à côté d'une source HDR.
- **Éditeur** : une ligne par réglage, `composite_canvas/lens.rs` ; libellé « Quantité » (la clé `composite-amount` existante dit « Saturation »).

### Conséquences
- La netteté coûte 3 passes plein format et 2 × (6σ+1) prises par pixel : négligeable à l'aperçu, à mesurer en 4K/8K (P8.8).
- Netteté sans seuil ni protection des hautes lumières : un bord HDR très contrasté produit un liseré clair ; le rendu reste valide (pas de valeur négative) mais un nœud « seuil de netteté » pourrait venir.
- Pas de grain coloré, pas de grain dépendant du ton (ombres / milieux), pas de vignette non ronde ni décentrée, pas de dispersion d'aberration autre que radiale linéaire.


## ADR-0114 — Nœud « LUT » : table de couleurs 3D en fichier `.cube` (P8.3b)
### Décision
- **Format `.cube` (Adobe / Resolve), 3D seulement** (`space3d-compositor/src/lut.rs`, `Lut3d::parse` / `read`) : `LUT_3D_SIZE`, `DOMAIN_MIN` / `DOMAIN_MAX`, `LUT_3D_INPUT_RANGE`, `TITLE`, commentaires `#`, fins de ligne Windows. L'indice rouge varie le plus vite, c'est exactement l'ordre des texels d'une texture 3D (x = rouge, y = vert, z = bleu). Une **table 1D** est refusée avec un message clair. Taille de 2 à **129** (≈ 17 Mo sur le GPU ; 129³ lignes de texte ≈ 40 Mo), fichier borné à 96 Mo ; valeurs non finies, comptes faux, domaine vide, mot-clé inconnu : erreur avec le numéro de ligne.
- **Nœud `Lut { path, strength }`** à une entrée. Le **chemin** est enregistré dans le graphe (donc dans le projet, format 21 inchangé) ; le fichier est **relu à chaque évaluation** (l'évaluation tourne déjà sur le thread `compositor`, ADR-0109) : modifier le fichier puis toucher au graphe suffit, aucun cache à invalider. Chemin vide = l'image passe sans changement (une table identité de 2³ est utilisée). Fichier absent ou invalide = `CompositeError::Lut` (chemin + raison), affiché à côté du graphe avec la dernière bonne image, comme les autres erreurs.
- **GPU** : texture 3D `rgba16float` (`TEXTURE_BINDING | COPY_DST`), liaison 4 d'une **disposition dédiée** (`lut_layout` = la disposition commune + la 3D) ; `Run::dispatch_with` la lie, `dispatch` est inchangé pour tous les autres nœuds. **Interpolation trilinéaire faite à la main** (8 `textureLoad`) dans `shaders/lut.wgsl` : pas d'échantillonneur, même résultat sur tout GPU, et comparée dans les tests à la même formule sur le processeur.
- **Domaine de couleur** : comme les courbes (ADR-0112), la table voit des **valeurs d'affichage** (lumière linéaire en γ 2,2), c'est ce que supposent les LUT de « look » courantes. Entrée ramenée au domaine du fichier, puis table, puis **au-dessus du haut du domaine l'image continue avec une pente de 1** (le HDR monte toujours). **Force** : mélange avec l'original **en valeurs d'affichage** (0 = inchangé, 1 = la table seule).
- **Éditeur** (`composite_canvas/lut.rs`) : un champ « Fichier .cube » et un curseur de force. Le chemin est tapé dans un tampon et **n'entre dans le graphe qu'à la validation** (Entrée / perte du focus) : sinon chaque frappe relancerait l'évaluation sur un chemin à moitié tapé et créerait une étape d'annulation.
- **Pas de sélecteur de fichier** (pas de dépendance `rfd` / dialogue natif pour l'instant) : à ajouter avec la présélection des looks (P8.7), qui en aura besoin pour les « looks » utilisateur.

### Conséquences
- Un grand fichier (65³ ≈ 4,5 Mo de texte) est relu et décodé à chaque évaluation, y compris à chaque glissement du curseur de force : quelques dizaines de ms sur le thread de calcul, jamais sur l'interface ; un cache (chemin + date de modification) viendra si cela se voit en 4K/8K.
- Un chemin absolu dans le projet n'est pas portable d'une machine à l'autre ; les looks fournis avec l'appli (P8.7) auront un chemin relatif aux ressources.
- Pas de LUT 1D ni de LUT en espace logarithmique avec conversion d'entrée (Log → Rec.709) : l'entrée est toujours l'image en valeurs d'affichage.
- Le message d'erreur de fichier est en anglais (comme les autres erreurs du compositeur : traduction à faire d'un bloc, voir PROGRESS).


## ADR-0115 — Nœuds « Flou de profondeur » et « Brouillard de profondeur » (P8.4b)
### Décision
- **Deux nœuds à deux entrées** : 1 = l'image, 2 = la passe de profondeur (un nœud Source « Profondeur », ADR-0110). `DepthOfField { focus, aperture }` et `DepthFog { color, density, start, sky }` ; `shaders/depth.wgsl`, mêmes liaisons que les autres passes (`src_b` = profondeur) ; formats de graphe et de projet inchangés (1 / 21). **Entrée 2 vide : l'image passe sans changement** (un indicateur dans l'uniforme, pas une profondeur « partout vide » qui noierait tout dans le brouillard).
- **Profondeur lue** : distance dans le canal rouge, valide si alpha > 0,5 ; **là où le traceur ne voit rien (ciel, alpha 0) la distance est infinie**.
- **Brouillard** : lumière conservée `exp(-density · max(d − start, 0))`, `sortie = image·conservé + couleur·(1 − conservé)` (couleur linéaire, alpha de l'image gardé). Sur le ciel : conservé = `1 − sky` (`sky` 0 = le ciel reste clair, 1 = comme à l'infini ; défaut 1 : une brume d'horizon couvre aussi le ciel).
- **Flou de profondeur** : cercle de confusion de lentille mince **en pixels** `coc(d) = min(aperture·|d − focus|/d, aperture)`, `aperture` (le flou à l'infini, donc du ciel) bornée à `MAX_DOF_RADIUS` = 24 px. **Collecte** exacte sur tous les pixels du carré `±aperture` : un pixel contribue si **son propre disque** atteint le pixel calculé, poids `couverture / max(coc², 1)` (couverture = `clamp(coc − r + ½, 0, 1)`, bord doux), résultat normalisé. Conséquences : un premier plan **net** ne bave pas sur un fond flou, un premier plan **flou** s'étale sur un fond net, les points HDR deviennent des disques (bokeh), pixel au point = identité exacte. **Occlusion partielle** : un pixel situé **derrière** le pixel calculé ne peut pas flouter plus large que lui (sinon le fond flou déborde sur un premier plan net : défaut trouvé par un test, corrigé).
- **Éditeur** : `composite_canvas/depth.rs`, une ligne par réglage + une ligne « Entrée 2 : profondeur » (info-bulle longue) ; distances en curseur logarithmique (0,01 – 100 000 unités).

### Conséquences
- Coût de la collecte : (2·aperture + 1)² × 2 lectures par pixel, soit ~4 000 à 24 px : correct en 1080p sur le GPU, **à mesurer en 4K/8K** (P8.8) ; le rayon est en **pixels** (pas relatif à la largeur) : à 8K le même réglage donne un flou deux à quatre fois plus fin.
- Pas de conservation de l'énergie stricte (collecte normalisée) : un petit objet très flou devient un disque transparent, pas un disque aussi brillant que la somme de ses photons ; pas de forme de diaphragme (disque uniforme seulement), pas de gestion des arrière-plans cachés par un premier plan flou (halo net possible).
- Le brouillard est homogène (pas de hauteur, pas de diffusion colorée selon la direction du soleil).


## ADR-0116 — Masques par objet, 3ᵉ entrée du mélange et modes de fusion (P8.5)
### Décision
- **La source « ID » porte l'identifiant exact** (révise ADR-0110, qui y mettait la couleur de l'aperçu) : un octet par canal, `k / 255` (rouge = octet de poids faible), alpha 1, valeurs linéaires non transformées (`encode_id` / `decode_id` dans `space3d-compositor`, utilisés par l'appli). Les textures du compositeur sont en `rgba16float` : `k / 255` y est relu exactement (erreur ≤ 3·10⁻⁴ pour une marge de 2·10⁻³), alors qu'un numéro stocké tel quel ne serait exact que jusqu'à 2 048. L'aperçu 8 bits de la passe (panneau de rendu) garde ses couleurs. Contrepartie : la source « ID » affichée telle quelle dans le graphe montre des couleurs « de données », pas la palette de l'aperçu.
- **Nœud `IdMask { id, softness, invert }`** (1 entrée : la passe d'ID) : image grise opaque, blanc là où le pixel montre l'objet `id`, noir ailleurs. `id` 0 = « aucun objet » (le ciel) ; une entrée vide se lit comme l'identifiant 0 partout. **Bords doux** : part des pixels voisins qui montrent l'objet, pondérés par une tente de rayon `softness + 1` pixels (0 = un seul pixel, bord dur exact ; borné à `MAX_MASK_SOFTNESS` = 8). Le masque n'a pas de demi-teinte propre : la passe d'ID du traceur est un premier impact par pixel, sans couverture partielle ; l'adoucissement est donc une approximation de l'anti-crénelage, pas une vraie couverture.
- **Identifiant d'un nœud de scène** = numéro + 1 (`space3d_ui::object_id`, qui remplace la fonction de l'appli : une seule définition). L'éditeur propose les nœuds de la scène **par nom** (« Cube (3) ») ; un identifiant inconnu (objet supprimé) s'affiche « ID n » et reste valable. La scène n'est parcourue que si le graphe contient un masque.
- **Le mélange prend une 3ᵉ entrée « masque »** (facultative) : `poids = facteur × luminance(masque)` pixel par pixel ; sans masque, le mélange s'applique partout (l'entrée vide n'est **pas** un masque noir). Les graphes enregistrés avec 2 entrées sont relus : `Graph::from_json` ajoute les entrées vides manquantes (`pad_inputs`). Format de graphe (1) et de projet (21) inchangés.
- **6 nouveaux modes de fusion**, ajoutés **à la fin** de `BlendMode::ALL` (c'est la numérotation du shader) : Soustraction (`max(a − b, 0)`), Différence, Assombrir, Éclaircir, Superposition, Lumière douce. Superposition / lumière douce travaillent sur `0..1` (valeurs bornées) et **rajoutent la lumière de la base au-delà de 1** telle quelle, pour ne pas écraser le HDR ; les autres sont définis sur le HDR sans borne (la couche est bornée pour Écran seulement, comme avant).
- **Code** : `shaders/mask.wgsl` (`blend`, `id_mask`) reprend le mélange sorti de `composite.wgsl` ; `mask_pipeline.rs` (le mélange a son propre agencement de liaisons : les trois images + paramètres, l'`id_mask` garde l'agencement usuel) ; `run/mask.rs` ; `Run::dispatch_with` choisit l'agencement selon la dimension de la 3ᵉ texture (3D = LUT, 2D = masque). Le nœud Lueur réutilise le pipeline de mélange avec une image noire jamais lue.
- **Scission de la ligne** : P8.5 = masques d'ID + modes de fusion ; les **dégradés** forment la ligne **P8.5b**.

### Conséquences
- Un shader d'identifiant avait un défaut d'arrondi (`u32(x + 0.5)` arrondit au pair au-dessus de 2²³) : trouvé par un test (identifiants jusqu'à 2²⁴ − 1), corrigé (conversion exacte).
- Le masque est calculé par pixel sur l'image de rendu : pas de masque « par groupe » (une ville est un seul identifiant, comme dans la fenêtre 3D) ; pas de sélection de plusieurs objets dans un nœud (mélanger plusieurs masques en Addition).
- La luminance du masque est lue en valeurs linéaires (un dégradé gris linéaire est un masque linéaire).

## ADR-0117 — Nœud « Dégradé » : rampe linéaire ou radiale, en couleur ou en masque (P8.5b)
### Décision
- **Nœud générateur `Gradient { shape, angle, center, length, start, end, mask, invert }`, 0 entrée.** `Linear` : `t = 0,5 + (p − centre)·direction / longueur` (le centre est le milieu de la rampe) ; `Radial` : `t = |p − centre| / longueur` (le centre est l'origine). `t` est borné à `0..=1` (les couleurs sont tenues au-delà), puis inversé si `invert`. Pixel `p` pris au centre du pixel.
- **Unités indépendantes de la résolution** : `center` = part de la taille de l'image depuis le coin haut-gauche ; `length` = part de la **largeur** (bornée à `MIN_GRADIENT_LENGTH..=MAX_GRADIENT_LENGTH`, 0,001..=4 : une rampe nulle ne divise pas par zéro) ; `angle` en degrés, antihoraire à l'écran, 0° = de gauche à droite, 90° = de bas en haut (même convention que la lueur).
- **Couleur** : interpolation en **lumière linéaire** (les couleurs de départ / d'arrivée sont linéaires, HDR permis, alpha 1). **Masque** : image grise `t` (noir au début, blanc à la fin), couleurs ignorées — à brancher sur la 3ᵉ entrée du Mélange (sa luminance multiplie le facteur, ADR-0116) ; `invert` sert surtout au masque.
- **Taille** : un générateur n'a pas d'image dont lire la taille. `common_size` la prend sur les nœuds Source du graphe ; **si le graphe n'en lit aucun mais contient un dégradé**, sur la première image fournie par l'appelant (l'image du rendu, toujours fournie par l'appli) ; sans dégradé, `NoSource` comme avant.
- **Paramètres GPU élargis** : le tampon uniforme passe de 8 à 16 flottants (`PARAMS`, 64 octets) pour tous les passes (les shaders existants lisent leurs 2 premiers `vec4`, inchangés) ; le dégradé a besoin de 14 valeurs (forme, drapeaux, longueur, centre, direction, deux couleurs).
- **Code** : `shaders/gradient.wgsl`, `gradient.rs` (forme, bornes), `run/gradient.rs` (pipeline + passe), éditeur `composite_canvas/gradient.rs` (forme, angle pour le linéaire seulement, centre, longueur, deux couleurs sauf en mode masque, cases « Masque » / « Inverser »). Formats de graphe (1) et de projet (21) inchangés (variante ajoutée).

### Conséquences
- Le dégradé n'a pas de réglage de douceur (rampe linéaire en `t` ; une courbe se fait avec un nœud Courbes en aval) ni de points de couleur multiples (deux couleurs) ni de répétition / miroir.
- Un graphe « dégradé → sortie » prend la taille de l'image de rendu : sans rendu, rien à afficher (comme le reste du graphe).


## ADR-0118 — Nœud « Peinture » : filtre de Kuwahara généralisé (P8.6)
### Décision
- **Nœud `Paint { radius, flatness, strength }`, 1 entrée.** Le filtre de Kuwahara généralisé (Kyprianidis et al.) donne l'aspect « huile / gouache » : des aplats de couleur aux bords nets, là où un flou mélange les deux côtés d'un bord. Un seul passage de calcul (`shaders/paint.wgsl`), sans texture intermédiaire.
- **Principe** : le disque de rayon `radius` (pixels, borné à `MAX_PAINT_RADIUS` = 12) autour du pixel est coupé en **8 secteurs** qui se recouvrent : un voisin pèse sur les deux secteurs entre lesquels tombe sa direction (interpolation linéaire de l'angle, la somme des poids vaut 1), le pixel lui-même sur les 8 à parts égales ; chaque voisin est pondéré par une gaussienne de la distance (σ = rayon / 2, disque coupé à `radius`). Chaque secteur a une **couleur moyenne** et une **variance**. Résultat = moyenne des secteurs pondérés par `variance^(−flatness / 2)` : le secteur le plus calme domine, donc un pixel près d'un bord prend la couleur de **son** côté. `flatness` 0 = flou gaussien simple ; borné à `MAX_PAINT_FLATNESS` = 16. `strength` mélange avec l'original (0 = inchangé). Alpha de l'image gardé.
- **HDR** : les moyennes sont faites sur la **lumière linéaire** (l'énergie d'un aplat lumineux est conservée) ; la **variance** est celle de la luminance **compressée** `l / (1 + l)`, pour qu'un point à 1 000 ne décide pas seul de quel secteur est « calme ». Un plancher de variance (10⁻⁴) rend toutes les zones plates équivalentes et évite 0 / 0 ; les poids sont calculés **relativement au secteur le plus calme** (`exp(−f/2 · ln(v / v_min))`, toujours ≤ 1) : aucun dépassement de capacité même à 16.
- **Bords de l'image** : lecture bornée (le bord se répète). **Rayon, flatness, force** bornés côté Rust (valeurs absurdes → bornes ; négatif → 0).
- **Éditeur** (`composite_canvas/paint.rs`) : trois curseurs « Rayon », « Aplats », « Force », info-bulles longues. `kind.rs` était à la limite des 400 lignes : les **modes de fusion et les fonctions d'identifiant** en sont sortis (`mask.rs`, ré-exportés par `lib.rs` : l'API publique ne change pas).
- Formats de graphe (1) et de projet (21) inchangés (variante ajoutée).

### Conséquences
- **Les petits détails très lumineux disparaissent** (étoiles de 1–2 pixels : leur pixel pèse 1/8 par secteur) : c'est ce que fait une peinture, mais cela veut dire que la **lueur** va après la peinture, pas avant (dit dans l'info-bulle du rayon).
- Coût : (2·rayon + 1)² lectures par pixel (~625 à 12 px), correct en 1080p ; **à mesurer en 4K/8K** (P8.8). Rayon en **pixels** (pas indépendant de la résolution, comme le flou de profondeur).
- Les secteurs sont isotropes : pas de **coups de pinceau orientés** (version anisotrope avec tenseur de structure) ni de texture de toile / papier : à ajouter si le rendu « peinture » doit aller plus loin (P8.7 pourra les combiner avec la netteté et le grain).


## ADR-0119 — Looks : graphes prédéfinis, appliqués en un clic (P8.7)
### Décision
- **Un look est un `Graph` ordinaire** (`space3d-compositor/src/looks.rs`, `Look::{RetroBerkey, CinematicHardSurface, SunsetMegacity}`, `Look::ALL`, `look.id()`, `look.graph()`). Pas de nouveau format ni de nouveau nœud : appliquer un look = remplacer le graphe (comme « Rétablir le graphe »), donc **annulable** par la pile existante (le graphe édité est comparé au graphe enregistré dans le projet) et **entièrement modifiable** ensuite, nœud par nœud. Formats de graphe (1) et de projet (21) inchangés.
- **Les looks ne lisent que la source `image`** : aucune passe de données (profondeur, ID), aucun fichier `.cube`. Ils s'appliquent donc à n'importe quel rendu, temps réel ou traceur, sans erreur « source manquante ». Un look « brouillard de profondeur » viendra quand les passes seront garanties.
- **Contenu** : *Rétro Berkey* = exposition, **peinture** (avant la lueur : ADR-0118), saturation, S de courbe, split-toning crème / turquoise, **traînée orange** horizontale, vignette, grain. *Cinéma hard-surface* = netteté, lueur froide discrète, S de courbe, split-toning turquoise / orange, léger liseré, vignette, grain fin. *Mégapole au crépuscule* = exposition, saturation, **dégradé** de crépuscule (chaud en bas, violet en haut) en **Lumière douce** sur l'image, split-toning ambre, lueur chaude, vignette, grain. Valeurs de départ choisies à l'œil sur la scène de test, pas sur des références d'artiste.
- **Disposition** : les nœuds sont placés par `Chain` (colonne de 250 px, dégradé sous le mélange) sans recouvrement (vérifié avec les vraies tailles de boîtes).
- **Interface** : bouton « Looks » à côté de « + Ajouter » ; chaque entrée a une info-bulle ; textes FR/EN (`composite-look-*`).

### Conséquences
- Un look **écrase** le graphe en cours (c'est annulable, mais pas de fusion avec un graphe existant). Pas encore de look **utilisateur** (enregistrer / charger ses propres graphes) ni de vignettes d'aperçu : à ajouter avec la bibliothèque de presets (hors Step 8).
- Les graphes ne sont pas des fichiers dans `assets/` mais du code : plus simple à tester et sans chemin à résoudre à l'installation ; à reconsidérer si l'on veut que des utilisateurs en ajoutent.
- Le rendu final dépend du contenu de la scène : les valeurs sont un point de départ, pas un résultat garanti.


## ADR-0120 — Export d'images : EXR 16/32, PNG 8/16, JPEG, passes en fichiers (P8.8)
### Décision
- **Module headless `space3d-io::image_file`** : `write_image(chemin, taille, rgba linéaire f32, ImageOptions { format, transfer, quality })` et `read_exr`. Formats `ImageFormat::{Exr16, Exr32, Png8, Png16, Jpeg}`. Chaque fichier est complet ou absent (un échec supprime ce qui a été écrit). EXR = lumière linéaire, hautes lumières conservées (16 bits : demi-flottants, écrêtés à ±65 504 ; NaN → 0) ; PNG / JPEG = courbe sRGB (`Transfer::Srgb`) ou valeurs brutes (`Transfer::Linear`, pour des données), alpha jamais courbé ; JPEG sans alpha (couleur posée sur du noir).
- **Dépendances** (nouvelles, licences permissives, Rust pur) : **`exr` 1.74** (BSD-3-Clause ; lecture + écriture OpenEXR, compression ZIP sans perte) et **`jpeg-encoder` 0.7** ((MIT OR Apache-2.0) AND IJG ; sans dépendance). La licence **IJG** (style BSD) est ajoutée à `deny.toml`. `png` (déjà là) sert aussi à l'écriture 16 bits.
- **Export du compositeur** : barre au-dessus de l'aperçu (fichier, format, qualité JPEG, case « Avec les passes », bouton « Exporter »). La demande (`CompositeExport`) part au **thread du compositeur** (`Request::{Preview, Export}` : seul l'aperçu le plus récent compte, **aucun export n'est jamais abandonné**), qui évalue le graphe, relit l'image en flottants linéaires et écrit. Taille = celle du rendu (jusqu'à 8192 px par côté, limite des réglages de rendu). Le résultat passe par la zone de notification existante (`image_exported` / `image_failed`).
- **Passes du traceur** (reste de P7.5) : la case « Avec les passes » écrit à côté de l'image `nom.depth.exr`, `.normal`, `.emission`, `.id`, `.ao`, **toujours en EXR 32 bits linéaire** (profondeur en unités du monde, identifiants exacts, normales signées : rien n'est courbé ni écrêté), et fait dessiner les passes (`passes_wanted`). Désactivé tant qu'elles ne sont pas prêtes ; erreur claire pour un rendu sur processeur.
- Extension imposée par le format ; chemin relatif → dossier des projets.

### Conséquences
- **L'évaluation du compositeur se fait en demi-flottants** (textures `rgba16float`) : un « EXR 32 bits » de l'image composée a la précision d'un demi-flottant (11 bits), pas celle d'un vrai 32 bits. Les **passes**, elles, sont écrites telles que le traceur les a calculées (flottants 32 bits exacts, vérifié bit à bit).
- Pas de barre de progression ni d'annulation de l'export (l'écriture d'une image 8K prend quelques secondes sur le thread du compositeur, l'aperçu attend) ; pas de fichier EXR multi-couches (un fichier par passe) ni de métadonnées (espace colorimétrique, caméra) ; alpha écrit tel que le compositeur le donne (non prémultiplié).
- Tests : aller-retour EXR **8K sans perte** (16 et 32 bits), courbes PNG, octets d'identifiants exacts, JPEG valide, nettoyage sur échec, export complet d'un vrai rendu avec ses passes relues bit à bit.


## ADR-0121 — Sélection de plusieurs faces : modèle, surbrillance, opérateurs, gizmo (extra E2.3a, issu de P2.3)
### Décision
- **Modèle** : la sélection de faces du shell est une **liste** (`Shell::faces: Vec<u32>`, ordre de sélection) ; la **dernière** est la « face active » (matériaux, scatter de greebles et surcouche d'information, qui restent à une face). Clic = remplace la sélection ; **Maj+clic** (mode Face) = ajoute / retire (`EditRequest::ToggleFace`) ; sur un autre objet, ça repart d'une sélection neuve. Quitter le mode Face vide la liste.
- **Opérateurs** (`space3d-core::edit_faces`, `transform_faces`, `faces_centroid` ; `edit_face` / `transform_face` restent comme cas d'une face) : extruder et insérer passent la liste à `extrude_faces` / `inset_faces` avec un **mode Région / Individuel** (bouton bascule dans la barre, visible seulement avec ≥ 2 faces, Région par défaut). **Biseauter** chanfreine le **contour de la sélection** (`space3d_mesh::region_border` : demi-arêtes d'une face choisie dont la voisine n'est pas choisie), donc les arêtes intérieures d'une région restent vives ; pour une face seule c'est ses 4 arêtes, comme avant. Une face listée deux fois compte une fois. La sélection d'après = les faces rendues par l'opérateur (extrusion, insertion) ou la sélection de départ (biseau).
- **Gizmo** : le pivot est la **moyenne des sommets distincts** de la sélection (`faces_centroid`) ; l'aperçu et la validation déplacent chaque sommet **une seule fois** même s'il est partagé. Un seul pas d'annulation, comme pour une face.
- **Surbrillance** : `DrawObject::faces: Arc<[u32]>` (remplace `face: Option<u32>`). Le shader lit un **champ de bits** (nombre de mots, puis les mots ; bit `f % 32` du mot `f / 32`) rangé **dans la table de faces existante** (`face_materials`), après les matériaux de l'objet ; le bloc d'objet (`params.y`) contient son décalage (−1 = aucune). Pas de nouveau binding ni de nouvelle disposition de pipeline ; coût par pixel = une lecture.

### Conséquences
- Les matériaux par face restent appliqués à la **face active** seulement (pas à toute la sélection) ; idem les greebles.
- La table de faces est reconstruite à chaque image (comme avant pour les matériaux) : une sélection de milliers de faces coûte un petit tableau de mots par image, à surveiller sur de très gros maillages.
- Les arêtes et sommets, le biseau à segments / profil arrondi et les raccourcis restent à faire (lignes E2.3b et suivantes de la feuille de route).

## ADR-0122 — Sélection d'arêtes et de sommets : modèle, picking, surimpression, biseau, gizmo (extra E2.3b, issu de P2.3)
### Décision
- **Modèle** (`space3d-core::element_ops`) : une arête se nomme par les **indices de ses deux sommets** (`EdgeKey`, petit en premier ; indépendant de la demi-arête regardée, stable tant que la topologie ne change pas, et il n'y a pas d'identifiant d'arête dans le maillage). `ElementSelection { node, edges, vertices }` : **un seul genre à la fois** (un mode = un genre) et **un seul nœud** ; `toggle` d'un autre genre ou nœud repart d'une sélection neuve ; vidée, elle oublie son nœud. Elle vit dans le shell à côté des faces (`Shell::elements`) ; `finish_edit` la vide si le nœud n'est plus sélectionné et retire les éléments qui n'existent plus (annulation, générateur).
- **Modes** : `SelectMode::{Edge, Vertex}`, touches **3** et **4** et boutons de la barre (Objet 1 · Face 2 · Arête 3 · Sommet 4). Changer de mode abandonne la sélection du mode quitté (`Select`).
- **Picking** : on prend la **face touchée** par le rayon (`pick`), puis, parmi ses arêtes (ou ses sommets), le plus proche du clic **à l'écran** s'il est à moins de 12 pt (16 pt pour un sommet). Pas de nouveau test de rayon, pas d'arête cachée sélectionnable. Clic = remplace ; **Maj+clic** = ajoute / retire ; un clic simple trop loin de tout vide les éléments (garde l'objet), Maj+clic dans ce cas ne fait rien.
- **Surimpression** (`viewport/elements.rs`) : lignes et points **egui**, aucune modification du moteur de rendu ni des shaders. Arêtes / sommets dont une face voisine regarde la caméra (test dans l'espace local : œil devant le plan de la face), en gris clair ; éléments **sélectionnés toujours dessinés** (orange, 3 pt / 5 pt). Au-delà de 20 000 demi-arêtes seule la sélection est dessinée. Le dessin suit le maillage d'aperçu pendant un glisser du gizmo.
- **Opérateurs** : **biseau des arêtes choisies** (`bevel_selected_edges` → `space3d_mesh::bevel_edges`, bouton + largeur dans la barre en mode Arête, `EditRequest::BevelEdges`) ; la sélection est vidée ensuite (les sommets ont changé). **Gizmo** : pivot = moyenne des sommets distincts (sélectionnés + extrémités des arêtes), `transform_elements` déplace chaque sommet **une fois** ; `PreviewElements` / `CommitElements`, un seul pas d'annulation, sélection conservée (topologie inchangée). Les requêtes de glisser passent par `drag_request` (objet / faces / éléments).

### Conséquences
- Le dessin et le picking travaillent sur le **maillage de base** : avec un miroir ou un réseau, les copies n'ont ni arêtes dessinées ni éléments sélectionnables (comme pour les faces).
- Un clic sur une arête vue de très loin ou rasante, ou à moins de quelques pixels du contour de l'objet, peut rater (le rayon ne touche aucune face).
- Pas de biseau de **sommets**, pas de rectangle de sélection, pas de sélection en boucle d'arêtes : E2.3c / E2.3d et suivants.

## ADR-0123 — Biseau à plusieurs segments, profil arrondi, arête isolée sur sommet de valence > 3 (extra E2.3c, issu de P2.3)
### Décision
- **Forme** : `space3d_mesh::BevelShape { segments, profile }` (défaut : 1 segment, profil 1). `segments` ∈ 1..=32 (`MAX_BEVEL_SEGMENTS`), `profile` ∈ [0, 1] ; hors bornes ou NaN → `MeshError::InvalidParameter`. `bevel_edges` reste le chanfrein plat (cas d'un segment, résultat **identique** à avant : testé) ; `bevel_edges_shaped` prend la forme. Le cœur (`bevel_selected_edges`, `edit_faces_shaped`) et le shell (`EditRequest::BevelEdges` / `MeshOp` portent `shape`) la transmettent ; `edit_faces` garde sa signature.
- **Profil** (`ops/profile.rs`) : à chaque bout d'arête, entre les deux coins (un sur chaque face voisine) et le sommet d'origine `V` où les tangentes se coupent, courbe **quadratique rationnelle** de point de contrôle `V` et de poids `cos(φ/2)` (φ = angle entre les tangentes) : un arc de cercle exact pour des bras égaux. Les points sont `lerp(segment droit, arc, profile)` : 0 = chanfrein droit coupé en N, 1 = arrondi. Paramétrage en t (pas en angle) : espacement légèrement inégal, écart de quelques % à 90°.
- **Soudure** : les points intermédiaires d'un bout sont créés **une fois** (`Rails`, clé = sommet d'origine + paire d'identifiants de coins triée, lus à l'envers au besoin) et partagés par la bande, la bande voisine quand deux arêtes biseautées se rejoignent (deux secteurs), la face qui reçoit une arête isolée, et le coin. Le sommet d'une arête isolée de valence 3 est toujours supprimé (la face du milieu reçoit l'arc).
- **Coins** (≥ 3 arêtes biseautées au même sommet) : 1 segment → polygone comme avant ; plusieurs segments avec profil > 0 → **éventail de triangles** autour d'un pôle = centroïde de l'anneau tiré de `0,3 × profil` vers le sommet d'origine (pour un coin de boîte à 90°, le pôle tombe à ~1 % d'une calotte de sphère ; testé). Profil 0 → polygone plat.
- **Valence > 3** : une arête biseautée seule peut finir sur un sommet de valence ≥ 3. Le sommet d'origine est **conservé** (valence > 3), les deux faces voisines de la bande reçoivent les nouveaux points sur leurs arêtes, et un polygone de remplissage (`V`, `a`, arc, `b`) ferme le trou ; il est ajouté aux faces renvoyées, après les bandes.
- **Interface** : champs « Seg. » (1-32) et « Profil » (0-1) à côté de Biseauer — dans la même ligne en mode Arête, sur une **seconde ligne** en mode Face (la première reste aussi étroite qu'avant). Valeurs conservées entre deux usages. FR/EN.

### Conséquences
- **Sommets de bord** toujours refusés (`Unsupported`) : le décalage d'un coin le long d'un bord ouvert demande un autre calcul (E2.3c suite).
- Le pôle des coins est une approximation (pas de grille de Blender) : les normales lissées d'un coin très arrondi peuvent montrer une légère facette. Plusieurs segments sur un coin de valence > 3 avec ≥ 3 arêtes ne sont validés que sur des cubes / sphères.
- La forme n'est pas enregistrée dans le projet (réglage d'outil, comme les autres montants) : formats inchangés.

## ADR-0124 — Biseau jusqu'au bord, biseau de sommets, coin à grille (extra E2.3c bis, issu de P2.3)
### Décision
- **Sommets de bord** (`bevel_edges_shaped`) : une arête biseautée peut finir sur un sommet de bord. Chaque secteur du sommet a une extrémité sur le bord ; son nouveau sommet **glisse le long de l'arête de bord** jusqu'à être à `width` de l'arête biseautée (`sector_point`) ; entre deux arêtes biseautées, décalage habituel. Les bandes finissent sur le bord (le bord gagne la coupe du profil, une arête par segment) ; **aucun coin à fermer** là. Refusé (`Unsupported`) quand l'arête biseautée prolonge en ligne droite une arête de bord (le point ne peut pas quitter sa ligne) ; une arête de bord elle-même reste refusée.
- **Biseau de sommets** (`space3d_mesh::bevel_vertices`, `ops/vertex_bevel.rs`) : un point par arête du sommet, à `width` **le long de l'arête** ; chaque face qui avait le sommet pour coin le coupe entre les points de ses deux arêtes (courbe du profil, mêmes `Rails` que le biseau d'arêtes → soudures identiques) ; l'anneau est fermé par un chapeau. Deux sommets choisis sur une même arête n'en prennent chacun que la moitié (sinon refusé). Sommet de bord : anneau ouvert, un polygone plat ; coin d'une seule face : rien à fermer. Cœur : `bevel_selected_vertices` ; requête `EditRequest::BevelVertices`, bouton « Biseauter » en mode Sommet (mêmes champs largeur / segments / profil).
- **Coin à grille** (`ops/cap.rs`, partagé par les deux biseaux) : pour un profil arrondi et un nombre de segments **pair**, le chapeau est une grille de quads : une grille de (n/2)² quads par secteur, centrée sur le point du secteur, séparées par des rayons droits du pôle vers le milieu de chaque arc ; points intérieurs par interpolation de Coons des quatre côtés. Un anneau impair ne se découpe pas en quads seuls : **éventail conservé** pour les segments impairs, polygone plat pour le profil 0.
### Conséquences
- Pôle toujours estimé (`0,3 × profil` vers le sommet d'origine) : la calotte est une sphère à ~9 % près pour un coin de boîte (test à 12 %).
- Un chapeau de sommet de bord est un polygone plat, pas une grille. La largeur d'un biseau de sommets se mesure le long des arêtes, celle d'un biseau d'arêtes dans les faces.
- Formats de projet inchangés.

## ADR-0125 — Matériaux et greebles sur toute la sélection de faces (extra E2.3d, issu de P2.3)
### Décision
- **Matériaux** : `AssignMaterial` et `AddMaterial` portent une **liste** de `MaterialTarget` (`AssignMaterial::many`, `AddMaterial::assigned_to_all`) ; les anciens constructeurs (`new`, `assigned_to`) restent. Tout ou rien : toutes les cibles et le matériau sont vérifiés avant la première écriture ; l'annulation remet les cases **dans l'ordre inverse** (une face listée deux fois retrouve son contenu d'origine). Un seul pas d'annulation, quel que soit le nombre de faces. `EditRequest::{AddMaterial, AddPreset, AssignMaterial}` portent donc `Vec<MaterialTarget>` (vide = rien à assigner pour `AddMaterial` / `AddPreset`).
- **Greebles** : `scatter_greebles_on(scene, node, &[faces], params)` (liste vide = toutes les faces) ; `scatter_greebles` (une face ou `None`) y renvoie. Le tri, le dédoublonnage et le refus d'une face inexistante restent dans `space3d_gen::scatter` (le résultat ne dépend pas de l'ordre de la sélection). `EditRequest::Scatter` porte `faces: Vec<u32>` (vide = tout l'objet).
- **Panneau Propriétés** : reçoit toute la sélection de faces (`&[u32]`, la dernière = face active). « + Nouveau » et les préréglages assignent à **toutes** les faces choisies ; la liste « N faces » assigne à toutes, même si le choix est celui que la face active a déjà ; l'éditeur de paramètres montre le matériau de la face active. Les greebles « Faces choisies » partent sur toute la sélection.
### Conséquences
- Une sélection de faces aux matériaux différents affiche celui de la face active dans la liste (pas d'état « mixte »).
- Formats de projet inchangés.

## ADR-0126 — Valeurs des opérateurs au glisser avec aperçu, raccourcis B / I / Maj+E (extra E2.3e, issu de P2.3)
### Décision
- **Aperçu** : `EditRequest::PreviewOp(Box<EditRequest>)` enveloppe une requête `MeshOp`, `BevelEdges` ou `BevelVertices` ; le shell (`shell/op_preview.rs`) calcule le résultat sur une copie et le met dans `face_preview` (le maillage montré à la place de celui du nœud, comme pour le glisser d'un gizmo). Rien n'est enregistré ; un calcul qui échoue (largeur trop grande en plein glisser) efface l'aperçu sans message d'erreur (log `debug`). Toute autre requête enveloppée est ignorée. Appliquer (`MeshOp`, `BevelEdges`, `BevelVertices`) vide l'aperçu.
- **Champs** : tant qu'un champ (montant, segments, profil) est glissé, l'aperçu de l'opérateur suit ; au relâchement l'aperçu disparaît (la valeur reste, le bouton applique). Le champ de segments / profil prévisualise le biseau.
- **Raccourcis modaux** (`viewport/modal.rs`) : **B** biseau, **I** insertion, **Maj+E** extrusion (E seul reste l'outil Rotation). Le pointeur règle la valeur à l'horizontale (100 points = 1 unité, arrondie au centième, point de départ = dernière valeur utilisée), aperçu à chaque changement, **clic ou Entrée** applique (et mémorise la valeur), **Échap** annule. Pendant le mode : ni gizmo, ni sélection au clic, ni autres raccourcis. Disponible seulement avec une sélection adaptée (faces : les trois ; arêtes / sommets : biseau).
- La construction de la requête est partagée (`face_tools::op_request`) entre boutons, aperçu de champ et mode modal.
### Conséquences
- La surbrillance des faces et la table de matériaux par face de l'aperçu utilisent les indices de l'ancien maillage : approximatifs pendant l'aperçu seulement.
- Raccourcis non configurables (P9.4).
### Complément (E2.3e bis) — molette, pas magnétique, saisie
- **Molette** : un cran = un segment de biseau (1 à 32, cumul des points de défilement pour les pavés tactiles) ; sans effet pour l'insertion / l'extrusion ; ne zoome pas la caméra pendant le mode. Les segments choisis sont gardés à l'application (ils servent au biseau suivant) et oubliés par Échap.
- **Ctrl** : la valeur du pointeur s'arrondit au dixième tant que la touche est tenue.
- **Saisie** : chiffres, un point (ou une virgule) et un « - » initial remplacent la valeur du pointeur ; Retour arrière efface un caractère et rend la main au pointeur quand le texte est vide. L'affichage montre le texte saisi suivi de « _ » et l'aide des touches sur une seconde ligne.
- Formats de projet inchangés.

### Complément (E2.3f) — état « mixte » des matériaux
- Le choix de matériau d'une sélection de faces (`properties/materials.rs`, `slot_choice`) compare le matériau **résolu** de chaque face (propre à la face, sinon celui de l'objet) : tous identiques → on le montre (ou « Comme l'objet » si aucun) ; sinon la liste affiche **« (Mixte) »** et ne surligne aucune entrée. Un choix s'applique toujours à toutes les faces. L'éditeur de paramètres en dessous reste celui du matériau de la **face active**.

## ADR-0127 — « Appliquer » la pile de modificateurs (extra E2.4b, issu de P2.4)
### Décision
- **Commande** `ApplyModifiers` (`space3d-core/src/apply_modifiers.rs`, `EditRequest::ApplyModifiers`) : les modificateurs **actifs** sont exécutés sur le maillage de base ; le résultat devient le nouveau maillage de base (`edited`) et quitte la pile. Le maillage évalué est réutilisé tel quel (même identité GPU : pas de ré-envoi).
- **Désactivés** : ils restent dans la pile, éteints (contrairement au booléen, ADR-0013, qui vide toute la pile) — on ne perd pas silencieusement un réglage que l'utilisateur a mis de côté. Ils agiront désormais sur le maillage cuit s'il les rallume.
- **Matériaux par face** : chaque face du résultat reprend la surcharge de la face de base dont elle vient (`Evaluation::source_faces`), copies de miroir / réseau comprises : l'image ne change pas. Le matériau d'objet est conservé.
- **Générateur** : détaché (la recette ne décrit plus le maillage), comme pour toute édition à la main ; rétabli à l'annulation.
- **Refus sans trace** : nœud non maillage, aucun modificateur actif, ou un modificateur inapplicable (même règle stricte que `SetModifiers`). Un seul pas d'annulation.
- **Shell** : annule l'aperçu de pile et vide la sélection de faces / d'éléments (les indices ont changé). **Panneau** : bouton « Appliquer » dans l'en-tête de la pile, inactif sans modificateur actif ou pendant un glissement en attente.
### Conséquences
- Formats de projet inchangés (le résultat est un maillage édité ordinaire).
- Pas d'application d'un seul modificateur (Blender le fait sur le premier de la pile) : à ajouter si le besoin se confirme.

## ADR-0128 — Réseau avec rotation / radial (extra E2.4c, issu de P2.4)
### Décision
- **Pas de nouveau type de modificateur** : le modificateur « Réseau » reçoit trois champs, `rotation_axis` (X / Y / Z de l'objet, Z par défaut), `angle` (degrés **par copie**, `-360..=360`, 0 = aucune rotation) et `pivot` (point de l'axe, en unités locales). La copie `i` est tournée de `i × angle` autour de l'axe passant par `pivot`, **puis** décalée de `i × (relatif × taille + constant)` : le décalage n'est pas tourné.
- **Radial** = décalage nul + `angle = 360 / nombre` (bouton « Cercle » du panneau) ; **spirale / hélice** = angle + décalage constant le long de l'axe. La rotation de la copie `i` est calculée directement (`i × angle`, pas par composition de la rotation précédente : pas de dérive) ; la copie 0 est l'original, intacte.
- La rotation conserve l'orientation des faces (pas de retournement) et `source_faces` est inchangé.
- **Format 22** : `rotation_axis`, `angle`, `pivot` ajoutés au modificateur `array`, absents quand ils valent leur défaut (axe z, 0, origine) ; migration 21 → 22 vide (un fichier 21 est un fichier 22 valide). Valeurs invalides (axe inconnu, angle hors bornes ou non fini, pivot non fini) : fichier refusé, jamais à moitié chargé.
### Conséquences
- Les copies d'un anneau complet ne sont **pas soudées** (la dernière ne rejoint pas la première) : « copies fusionnées » reste à faire.
- Le pivot s'exprime dans l'espace local de l'objet, pas autour d'un autre objet ni du curseur : à faire avec le miroir autour d'un objet.

## ADR-0129 — Copies fusionnées du réseau (extra E2.4d, issu de P2.4)
### Décision
- **Option du modificateur « Réseau »** (pas de nouveau type) : `merge` (désactivé par défaut) et `merge_distance` (0,001, ≥ 0, fini). Une fois toutes les copies construites (décalage, rotation), les sommets de copies **différentes** plus proches que la distance sont soudés (`modifiers/weld.rs`) ; deux sommets d'une même copie ne sont jamais soudés directement, pour ne pas écraser un petit maillage.
- **Global, pas seulement copie i / i+1** : le soudage porte sur toutes les copies, donc la dernière copie d'un anneau complet se ferme d'elle-même sur la première (pas d'option « première-dernière » à part).
- **Murs** : après soudage, les faces à moins de trois coins sont retirées, puis les **paires** de faces de même ensemble de sommets tournées en sens opposé (le mur entre deux copies qui se touchent). Deux faces superposées de même sens, ou un groupe de plus de deux, ne sont pas des murs : le maillage est alors refusé par la construction (non-variété) et le modificateur sauté avec son message, comme pour le miroir.
- **Détermination** : sommets visités par indice, grille de recherche (jamais d'itération de table de hachage pour décider), racine du groupe = plus petit indice ; paires de murs retrouvées via une table triée. `source_faces` suit les faces conservées.
- **Format 23** : `merge` et `merge_distance` ajoutés au modificateur `array`, absents quand ils valent leur défaut ; migration 22 → 23 vide. Distance négative ou non finie : fichier refusé.
### Conséquences
- Le soudage ne regarde que les sommets (pas les arêtes ni les faces qui se croisent) : deux copies qui se chevauchent sans partager de sommets ne sont pas fusionnées.
- Une chaîne de sommets proches (A–B–C) est soudée en un seul point même si A et C dépassent la distance ; si elle écrase une face de la même copie, la face disparaît.
- Coût : une passe sur tous les sommets avec 27 cellules voisines ; la limite de 1 000 000 de faces s'applique avant.


## ADR-0130 — Miroir autour d'un centre ou d'un autre objet (extra E2.4e, issu de P2.4)
### Décision
- **Position du plan** : le modificateur « Miroir » reçoit `offset` (unités locales, fini, 0 par défaut = plan par l'origine). Le plan reste **perpendiculaire à un axe** X / Y / Z de l'objet et coupe cet axe en `offset` : un sommet `x` devient `2·offset − x`, et la soudure / le retrait des faces dans le plan se font à `|x − offset| ≤ distance`. Un centre en trois coordonnées n'aurait rien changé (seule la coordonnée sur l'axe compte) ; si un plan oblique est ajouté plus tard, `offset` deviendra la distance le long de la normale.
- **Autour d'un autre objet** : bouton « Centrer sur un objet » (menu des autres objets, homonymes distingués par `#id`). Il lit **une fois** l'origine de l'objet choisi dans l'espace local du miroité (`Scene::origin_in_local_space` : inverse de la matrice monde × position monde, échelle et rotation comprises) et en recopie la coordonnée sur l'axe dans `offset`. Un seul pas d'annulation ; rien si la valeur ne change pas ; rien si la transformation n'est pas inversible.
- **Pas de lien vivant** : le plan ne suit pas l'objet s'il bouge ensuite. Un lien dynamique obligerait à réévaluer la pile (maillage en cache du nœud) de chaque objet qui en référence un autre à chaque déplacement ; reporté (voir conséquences).
- **Format 24** : `offset` ajouté au modificateur `mirror`, absent quand il vaut 0 ; migration 23 → 24 vide. Valeur non finie : refusée à l'écriture (`SetModifiers`) et au chargement.
### Conséquences
- Pas encore de plan oblique ni de miroir qui suive un autre objet (référence par identifiant + invalidation du cache d'évaluation) : à faire si le besoin se confirme.
- Le champ d'interface est dans `properties/mirror.rs` (champs de la carte déplacés depuis `properties.rs`).

---

## ADR-0131 — Plan de miroir oblique (extra E2.4f, issu de P2.4)
### Décision
- **Normale libre** : `MirrorParams.normal: Option<DVec3>`. `None` (défaut) = plan perpendiculaire à `axis`, comportement et formule `2·offset − x` inchangés au bit près (anciens projets identiques). `Some(n)` = plan perpendiculaire à `n` (n'importe quelle longueur, normalisée à l'évaluation) ; `offset` devient la distance à l'origine locale le long de `n` normalisée, comme annoncé dans l'ADR-0130. Sommet `v` → `v − 2·(n·v − offset)·n` ; soudure et retrait des faces dans le plan à `|n·v − offset| ≤ distance`. Normale refusée si non finie ou de longueur < 1e-9 (`check`, donc aussi à l'écriture et au chargement).
- **Plan d'un autre objet** : menu « Plan d'un objet », un bouton X / Y / Z par objet. `Scene::plane_in_local_space(node, other, axis)` prend l'axe local de `other` (direction monde), le ramène dans l'espace local du miroité avec la **transposée de la partie linéaire** de sa matrice monde (règle des normales : le plan reste le même plan sous une échelle non uniforme) et la distance de l'origine de `other` ; `None` si nœud inconnu, matrice non inversible ou axe écrasé. Relevé **une fois**, un seul pas d'annulation, rien si rien ne change.
- **Interface** : la liste d'axes gagne « Libre » (normale = l'axe courant, le plan ne bouge pas) ; en mode libre une ligne « Normale » à trois champs (un vecteur nul est refusé : on garde la dernière direction) ; choisir un axe efface la normale. « Centrer sur un objet » mesure désormais le long de la normale (axe ou libre) et garde l'orientation.
- **Format 25** : `normal` optionnel sur `mirror` (absent pour `None`) ; migration 24 → 25 vide.
### Conséquences
- Toujours **pas de lien vivant** : plan relevé une fois (E2.4g : référence par identifiant + invalidation du cache d'évaluation).
- Un plan oblique qui passe par des sommets sans les couvrir toute une face peut donner un maillage refusé (arête non variété) : le modificateur est alors sauté avec le message habituel.

## ADR-0132 — Lien vivant du plan de miroir (extra E2.4g, issu de P2.4)
### Décision
- **Le lien est un paramètre du miroir** : `MirrorParams.link: Option<PlaneLink { object: u64, axis }>` (le plan passe par l'origine de l'objet, perpendiculaire à l'un de ses axes locaux). Le crate maillage ne connaît pas les scènes : `object` est un identifiant opaque qu'il ignore ; l'évaluation reçoit toujours un plan déjà résolu (`normal` + `offset`).
- **Le plan enregistré est un cache du lien.** `Scene::resolve_links` recalcule le plan de chaque miroir lié (`linked_plane` = `plane_in_local_space`, règle de la transposée comprise) et, **seulement si le plan a changé**, réécrit `normal` / `offset` dans la pile et ré-évalue le nœud. Aucun pas d'annulation propre : annuler la modification qui a déplacé l'objet suivi replace aussi le plan. Si l'objet n'existe plus (supprimé, ou le nœud lui-même), ou si les transformations ne donnent pas de plan, le **dernier plan connu reste** et le lien est conservé (annuler la suppression le rétablit).
- **Quand** : `History::execute`, `undo` et `redo` appellent `resolve_links` après chaque succès, et le chargement d'un projet aussi. Toute modification passant par une commande (transformation, reparentage, suppression, annulation) est donc suivie sans que chaque commande y pense. Rien n'est touché (identité GPU du maillage gardée) tant que l'objet suivi ne bouge pas.
- **Interface** : menu « Suivre un objet » (X / Y / Z par objet, comme « Plan d'un objet ») ; ligne « Suit Mur (X) » + « Délier » (le plan reste où il est) ; tant que le lien existe, la liste d'axes, la normale, la position et les deux menus ponctuels sont désactivés (ils seraient écrasés au prochain déplacement).
- **Format 26** : `link { object, axis }` optionnel sur `mirror` ; migration 25 → 26 vide. Un lien vers un nœud absent du fichier se charge (plan enregistré conservé) ; un axe inconnu est refusé.
### Conséquences
- **Pendant le glisser** d'un gizmo, le miroir ne suit qu'au relâchement (la transformation n'entre dans la scène qu'avec la commande). À revoir avec un aperçu de transformation si ça gêne.
- Un lien est un identifiant de nœud : dupliquer l'objet miroité garde le lien vers l'objet d'origine ; dupliquer les deux ne relie pas la copie à la copie.
- Coût : un parcours de la scène après chaque commande + une résolution par nœud lié (rien pour une scène sans lien).

## ADR-0133 — Découpe (clip) du miroir (extra E2.4h, issu de P2.4)
### Décision
- **Sens retenu** : « découpe » = le maillage de base est **coupé au plan avant d'être reflété** ; ce qui dépasse de l'autre côté disparaît et le reflet du côté gardé le remplace. C'est la version non destructive d'un « symétriser » (objet posé à cheval sur le plan → symétrique). Le « clip » d'édition de Blender (empêcher un sommet de franchir le plan pendant qu'on le déplace) relève de la symétrie de modélisation, autre point de l'extra, et n'est pas traité ici.
- **Paramètre** : `MirrorParams.clip: ClipSide { Off, Positive, Negative }` (défaut `Off` = comportement inchangé au bit près). `Positive` garde le côté vers lequel pointe l'axe / la normale (distance signée > 0), `Negative` l'autre. Marche avec un axe, une normale libre, un décalage et un lien.
- **Algorithme** (`modifiers/clip.rs`, Sutherland-Hodgman par polygone) : un sommet à moins de `tolérance` du plan est « sur le plan » (gardé tel quel, jamais coupé) ; `tolérance` = `merge_distance` si la soudure est active (mêmes sommets que ceux soudés ensuite), sinon 1e-9. Un polygone avec un sommet gardé est rogné ; un polygone entièrement sur le plan est gardé (la soudure le retire ensuite) ; les autres disparaissent (en particulier ceux qui ne touchent le plan que par leur côté écarté : pas de face fantôme dans le plan). Le point de coupe d'une arête est calculé dans un sens canonique (plus petit indice d'abord) : les deux polygones qui partagent l'arête obtiennent le même sommet, au bit près, et restent joints.
- **Pas de bouchon** : les sommets de coupe sont dans le plan, la soudure du miroir les confond avec leur reflet et **ferme** le solide. Sans soudure, les deux moitiés restent ouvertes (rien ne les ferme non plus sans découpe).
- **Origine des faces** : chaque face de sortie garde la face d'entrée dont elle vient (`origin`), donc la sélection / la peinture de la base fonctionnent ; les faces de base entièrement supprimées n'ont plus de représentant.
- **Format 27** : `clip` (`"positive"` / `"negative"`) optionnel sur `mirror`, absent pour `Off` ; migration 26 → 27 vide ; valeur inconnue refusée au chargement.
- **Interface** : liste « Découpe » (Aucune / Garder le côté + / Garder le côté −) dans la carte du miroir, toujours active (même lié à un objet). Un pas d'annulation.
### Conséquences
- Pas de bouchon sur les faces coupées si la soudure est désactivée.
- Un maillage entièrement du côté écarté ne laisse aucune face : le modificateur est sauté avec le message habituel.
- Les polygones non plans ou non convexes sont rognés sommet par sommet (le résultat peut être non plan, comme avant pour un miroir) ; un polygone concave coupé en plusieurs morceaux par le plan donne un seul polygone (limite du rognage simple).

## ADR-0134 — Symétrie appliquée à la modélisation (extra E2.4i, issu de P2.4)
### Décision
- **Sens retenu** : un réglage d'éditeur « Symétrie X / Y / Z » (barre du viewport, en haut à gauche sous l'info de face, visible en modes face / arête / sommet) fait que **déplacer, extruder, insérer ou biseauter** une face, une arête ou un sommet agit aussi sur **son reflet**. Plan = perpendiculaire à l'axe, **par l'origine locale de l'objet** (le plan d'un « Miroir » appliqué avec « Appliquer »).
- **État d'interface, pas de format** : l'axe vit dans `ViewportPanel` (comme le mode de sélection), n'est pas enregistré dans le projet et ne change pas la version du format. Hors mode objet il est ignoré. Rien n'est stocké sur le maillage : les reflets sont **retrouvés par position**.
- **Appariement** (`space3d-core/model_symmetry.rs`) : pour chaque sommet, le sommet le plus proche de sa position reflétée à moins de `1e-6 × diagonale` (min 1e-9) ; grille de hachage, parcours des 27 cellules voisines, égalité départagée par le plus petit indice (déterministe, indépendant de l'ordre des sommets). Une face a pour reflet la face qui a exactement les sommets reflétés (elle-même si elle est sur le plan) ; une arête, l'arête entre les reflets de ses bouts si elle existe (jamais inventée).
- **Opérateurs** (extrusion, insertion, biseau) : la sélection est **étendue** à ses reflets (`mirrored_faces`, `mirrored_elements`) puis passée telle quelle aux opérateurs existants, sans changement de leur code. La sélection gardée après l'opération contient les deux côtés.
- **Gizmo** (`transform_faces_symmetric`, `transform_elements_symmetric`) : les sommets choisis suivent `delta`, leurs reflets **non choisis** suivent `R·delta·R` (R = réflexion du plan : un décalage vers +X du côté droit donne −X du côté gauche, une rotation tourne dans l'autre sens). Un sommet choisi **dont le reflet est aussi choisi** suit `delta` comme les autres (c'était voulu). Un sommet **sur le plan** y reste (sa composante le long de l'axe est remise à 0), ce qui évite de déchirer le maillage au centre.
- **Un seul pas d'annulation**, aperçu en direct inclus (les mêmes fonctions servent l'aperçu et la validation). Un maillage non symétrique n'a pas de reflets : l'édition se comporte comme sans symétrie.
### Conséquences
- Pas de surbrillance des faces / sommets reflétés dans le viewport (seule la sélection de l'utilisateur est dessinée) ; le résultat se voit au déplacement.
- Pas d'axe libre ni de plan décalé : seulement X / Y / Z par l'origine locale. Réglage non enregistré dans le projet, remis à « aucune » au prochain lancement.
- Coût d'un appariement par aperçu (O(n) avec grille) : non mesuré sur de très gros maillages.
- Pas de sélection symétrique au clic (cliquer une face ne sélectionne pas son reflet) ; seule l'édition est symétrisée.

## ADR-0135 — Surbrillance et sélection symétrique des reflets (extra E2.4j, suite de l'ADR-0134)
### Décision
- **La sélection reste d'un seul côté** : si les deux côtés d'une paire étaient sélectionnés, le gizmo les ferait suivre la même transformation (règle de l'ADR-0134 : un sommet choisi dont le reflet l'est aussi suit `delta`), et la symétrie serait perdue au déplacement. Les reflets sont donc *affichés* comme sélectionnés, pas *stockés* dans la sélection.
- **Surbrillance** : avec un axe actif (modes face / arête / sommet), les faces reflétées sont allumées par le moteur comme les faces choisies (même couleur : le rendu n'a qu'un seul jeu de faces allumées, une teinte distincte demanderait un second jeu dans le shader) ; les arêtes et sommets reflétés sont dessinés par la surcouche egui, **plus fins / plus petits et plus pâles** que la sélection (trait 2 contre 3, point 3,5 contre 5).
- **Clic sur un reflet** : Ctrl-clic sur le reflet d'un élément sélectionné **retire l'élément sélectionné** (le reflet a l'air sélectionné, le clic le désélectionne) ; Ctrl-clic ailleurs ajoute comme avant ; un clic simple sélectionne l'élément cliqué seul. Une paire déjà sélectionnée des deux côtés (avant d'activer la symétrie) se retire côté cliqué. Un élément d'un autre objet n'est jamais pris pour un reflet.
- Logique dans `shell/mirror_selection.rs` (hors `edit.rs`, déjà trop long) ; le dessin des reflets d'arêtes / sommets est calculé à chaque image (appariement O(n)), limité aux maillages de moins de 20 000 demi-arêtes comme le reste de la surcouche.
### Conséquences
- Les faces reflétées ne se distinguent pas de la sélection à l'écran (même couleur) ; les arêtes et sommets, si.
- Pas de rectangle / lasso : seul le clic existe.

## ADR-0136 — Glisser-déposer pour réordonner la pile de modificateurs (extra E2.4k)
### Décision
- **Poignée à gauche de chaque carte** (deux colonnes de points) ; on la saisit, on glisse, on relâche. Pendant le glisser : la carte saisie est assombrie et un **trait d'insertion** montre l'emplacement visé ; **rien n'est envoyé ni prévisualisé** (la pile n'est pas modifiée tant qu'on n'a pas lâché). Au relâchement : **un seul `SetModifiers`**, donc un seul pas d'annulation. Échap, un relâchement sur la place d'origine ou un clic sans mouvement ne font rien.
- **Emplacement** = nombre de cartes dont le milieu est au-dessus du pointeur (0 = avant la première, `n` = après la dernière) ; la carte va à `slot - 1` si on l'a descendue, `slot` sinon. Fonctions pures `drop_slot` / `destination` / `moved` dans `properties/reorder.rs`, testées seules.
- **Pas de `dnd_drag_source` d'egui** : sa charge utile est partagée avec tout le programme et il ne sait pas dessiner un trait entre deux cartes de hauteur variable ; l'état de saisie (`Grab { node, from }`) reste local au panneau. Un état périmé (autre objet, pile raccourcie, bouton déjà relâché) est oublié, jamais appliqué.
- Les boutons ^ / v et × restent (clavier / précision).
### Conséquences
- Pas de défilement automatique du panneau quand on glisse vers le bord d'une longue pile.
- Le glisser ne marche qu'à l'intérieur d'une pile (un seul objet à la fois).

## ADR-0137 — Aperçu du lien de miroir pendant le glisser du gizmo (extra E2.4l, suite de l'ADR-0132)
### Décision
- **Le plan se résout à l'affichage, pas dans la scène.** Pendant qu'un gizmo glisse une transformation (`Preview`), `scene_objects::collect` re-résout la pile de **chaque** nœud avec les matrices du glisser (`world_with_preview`) : `Scene::resolved_modifiers_with(node, pile, &world)`, la variante de `resolved_modifiers` qui reçoit les matrices monde au lieu de lire la scène. `Scene::plane_between(to_world, other_world, axis)` est le calcul du plan (règle de la transposée) extrait de `plane_in_local_space`, qui l'appelle : une seule formule pour l'enregistrement et l'aperçu.
- **Qui suit** : un miroir lié à l'objet glissé, à un de ses descendants, ou le nœud miroité lui-même (le plan change d'espace local quand lui bouge). Si la pile re-résolue est égale à celle enregistrée (rien n'a bougé, autre objet glissé), le maillage enregistré est gardé : **même identité, mêmes tampons GPU**. Sinon la pile est ré-évaluée sur le maillage de base, comme l'aperçu des paramètres (E2.4a) ; une pile en cours d'édition ou un maillage de face glissée sont re-résolus de même.
- **Rien n'est écrit** : la scène, le plan en cache et l'historique ne changent pas pendant le glisser ; au relâchement la commande entre dans l'historique et `resolve_links` (ADR-0132) écrit le même plan. Lien non résoluble : plan enregistré gardé, comme avant.
### Conséquences
- Coût : un parcours + la ré-évaluation des seuls nœuds liés, à chaque image du glisser (rien sans glisser ni sans lien).
- Reste hors aperçu : le glisser d'un **sommet / arête / face** de l'objet suivi (ce n'est pas une transformation de nœud) ; le plan n'est pas dessiné dans le viewport.

## ADR-0138 — Teinte distincte des faces reflétées (extra E2.4m, suite de l'ADR-0135)
### Décision
- **Second jeu de faces allumées dans le shader** : `DrawObject.mirror_faces` (les reflets des faces choisies qui ne le sont pas eux-mêmes). Dans la table des faces, le jeu des faces choisies est suivi du jeu des reflets (`highlight_table` : compte, mots, compte, mots ; le premier est présent même vide). **Le bloc uniforme ne change pas** (`OBJECT_SIZE` identique) : le décalage du second jeu se déduit du compte du premier. `mesh_lit.wgsl::face_highlight` rend 0 / 1 (choisie) / 2 (reflet) ; une face dans les deux jeux garde la teinte de la sélection.
- **Teinte** : orange de la sélection inchangé ; reflets en **bleu clair** (0,25 / 0,65 / 1,0, mélange 0,6), moins appuyé que la sélection. Un jaune a été écarté : lu comme orange.
- **Côté interface** : `SceneObject.faces` = faces choisies seules (plus les reflets), `SceneObject.mirror_faces` = leurs reflets ; `scene_objects::collect` reçoit `(choisies, reflets)` et applique à chacun la même correspondance face de base → face dessinée. `mirror_selection::mirror_images` remplace `highlighted_faces`.
### Conséquences
- Les arêtes et sommets reflétés (surcouche egui, ADR-0135) gardent leur teinte pâle de la sélection ; seules les faces changent de couleur.
- Le chemin tracé (path tracer) n'allume pas de faces : rien à changer.

## ADR-0139 — Plan de miroir visible dans le viewport (extra E2.4n)
### Décision
- **Un quadrilatère translucide + contour** (couleur d'accent, remplissage 14 %, trait 70 %) est dessiné par la surcouche egui (`viewport/mirror_plane.rs`) pour **chaque miroir actif de l'objet sélectionné**. Rien n'est stocké ni envoyé au moteur ; pas de test de profondeur (le plan se voit à travers l'objet, comme les contours de volumes).
- **Géométrie** : plan = (normale unitaire, décalage) du modificateur, normale libre ou axe ; le quad est centré sur le point du plan le plus proche du milieu de la boîte du maillage affiché, de demi-côté = demi-diagonale de la boîte × 1,15, puis passé par la matrice monde du nœud (échelle non uniforme comprise). Normale nulle ou non finie : rien.
- **Ce qui est suivi en direct** : la pile en cours d'édition (`ViewportContext.modifier_preview`, nouveau), les liens résolus avec les matrices du glisser (`Scene::resolved_modifiers_with`, ADR-0137, donc le plan d'un miroir lié suit l'objet glissé), le maillage glissé pour la taille.
- Un quad dont un coin passe derrière la caméra n'est pas dessiné (pas de découpe au plan proche).
### Conséquences
- Pas de réglage pour masquer le plan : il disparaît avec la sélection ou en désactivant le modificateur. Un interrupteur d'affichage pourra venir si le plan gêne.
- Pas de poignée : le plan se règle toujours dans le panneau des modificateurs.


## ADR-0140 — Booléens hors du thread de l'interface, avec progression et annulation (extra issu de P2.5)
### Contexte
Un booléen sur de gros maillages (jusqu'à 2 M de triangles, `MAX_BOOLEAN_TRIANGLES`) peut durer plusieurs secondes ; exécuté dans `apply`, il gelait l'interface. `manifold-rust` fournit déjà annulation (`CancelToken`) et progression (`ProgressReporter`) (ADR-0013).
### Décision
- **`space3d-mesh`** : `BooleanControl` (poignée clonable, partagée entre le thread de calcul et celui qui regarde : `cancel()`, `is_cancelled()`, `progress()` dans 0..=1) et `boolean_with_control(…, Option<&BooleanControl>)` ; `boolean` en est le cas sans poignée. **La bibliothèque reste invisible dans l'API** (jeton et rapporteur sont enveloppés). Nouvelle erreur `MeshError::Cancelled` (le moteur répond `Error::Cancelled`, rien n'est construit). Progression : 5 % la conversion des opérandes, 85 % le moteur (phases du moteur robuste à parts égales, 9 phases), 10 % la conversion du résultat ; monotone (`fetch_max` sur les bits d'un `f32`). Le moteur exact (`ExactBoolean`) ne donne pas de longueur : la barre reste à 5 % puis saute à 90 % (barre animée dans l'interface).
- **`space3d-core`** : `BooleanJob` = instantané des deux maillages **affichés** (`SharedMesh`, partagés, pas copiés) + matrice outil → cible + opération ; `run(control)` calcule hors de la scène, `same_inputs` compare identités de maillages, matrice et opération. `BooleanNodes::with_result(cible, outil, job, maillage)` applique un résultat précalculé **après avoir relu la scène** : si les entrées ne sont plus identiques (outil déplacé, pile de la cible changée, nœud supprimé), refus sans effet. Un seul pas d'annulation, comme avant.
- **`space3d-ui`** (`shell/boolean_job.rs`) : `EditRequest::Boolean` démarre un thread `boolean` ; chaque image le shell interroge le canal sans attendre (`try_recv`, redessin toutes les 50 ms) et affiche une **fenêtre de progression** (barre animée, pourcentage, **Annuler** ou **Échap**). Annuler abandonne la tâche tout de suite (le thread reçoit l'annulation, son résultat éventuel est jeté) ; message « Booléen annulé : la scène n'a pas changé ». Un seul booléen à la fois (sinon refus traduit). **Remplacer le projet (Nouveau / Ouvrir) annule la tâche** : les primitives ont des identités fixes, un résultat ne doit pas atterrir sur une scène neuve.
- La scène reste **modifiable pendant le calcul** (pas de fenêtre modale) : c'est la relecture des entrées à l'arrivée qui garantit la cohérence, plutôt qu'un verrou.
### Conséquences
- Rien n'est écrit dans la scène avant la fin : annuler ne laisse aucune trace (ni historique, ni indicateur de modifications).
- Les erreurs du moteur restent des textes anglais de la bibliothèque (`edit-failed`) : leur traduction relève de l'extra « messages d'erreur traduits ».
- Reste hors de cette étape : aperçu avant d'appliquer, booléen non destructif, import hors du thread (extras séparés de la roadmap).

## ADR-0141 — Garder le second objet d'un booléen (extra issu de P2.5, suite de l'ADR-0140)
### Décision
- **Case « Garder le second objet »** dans la section Booléen (`EditRequest::Boolean.keep_tool`, `BooleanNodes::keeping_tool(bool)`). Cochée, l'outil **n'est ni supprimé ni modifié** (nœud, transformation, matériaux, enfants) ; seule la cible reçoit le résultat. Toujours **un seul pas d'annulation** : annuler rend le maillage de la cible (et sa pile, ses matériaux, son générateur) sans toucher à l'outil.
- **Candidats** : sans la case, un outil avec enfants n'est pas proposé (il les emporterait dans sa suppression, ADR-0013) ; avec la case, tout autre maillage convient. Décocher retire de la sélection un outil qui ne serait plus permis.
- Le calcul, la progression, l'annulation et le contrôle de fraîcheur du résultat (ADR-0140) sont inchangés : l'outil est lu au départ et relu à l'arrivée, qu'il soit gardé ou non. La case est **mémorisée** d'une opération à l'autre (état d'interface, pas enregistré dans le projet). Pas de changement de format.
### Conséquences
- Le cas courant « découper plusieurs fois avec le même outil » n'exige plus de le dupliquer d'abord.
- L'outil gardé reste visible et se superpose à la cible : à l'utilisateur de le masquer ou de le déplacer (il n'y a pas encore de visibilité par objet).

## ADR-0142 — Aperçu d'un booléen avant de l'appliquer (extra issu de P2.5, suite des ADR-0140 / 0141)
### Décision
- Bouton **« Aperçu »** (bascule) à côté d'« Appliquer » : `EditRequest::PreviewBoolean` lance le **même calcul hors du thread** que l'application (fenêtre de progression, Annuler / Échap, un seul booléen à la fois), mais à l'arrivée le résultat est **gardé dans le shell** (`shell/boolean_preview.rs`) au lieu d'être enregistré. **La scène, l'historique et l'indicateur « modifié » ne bougent pas.**
- **Affichage** : `Shell::scene_objects` remplace le maillage de la cible par le résultat, retire l'outil de la liste dessinée (sauf s'il est gardé) et vide les faces sélectionnées / peintes (celles de l'ancien maillage). Pas de nouveau chemin de rendu : le `SharedMesh` du résultat est envoyé au GPU une seule fois.
- **Appliquer** avec le même choix et un aperçu encore valide **enregistre ce maillage tel quel** (`BooleanNodes::with_result`, un seul pas d'annulation) : aucun recalcul. Un autre choix calcule comme avant et abandonne l'aperçu.
- **Péremption** : l'aperçu garde le `BooleanJob` de son calcul ; chaque image, `BooleanJob::new(scène) .same_inputs(job)` (identités de maillages, matrice relative, opération : peu coûteux) et « la cible est sélectionnée ». Sinon l'aperçu est abandonné avec un message (« les objets ont changé »). Nouvelle ouverture / nouveau projet l'abandonne aussi. Le cœur est inchangé : `with_result` relit de toute façon la scène (garde-fou ultime).
- **Synchronisation avec le panneau** : le shell indique au panneau le choix prévisualisé (`set_boolean_preview`) ; si l'opération, l'objet ou la case changent, le panneau demande `CancelBooleanPreview` (l'image affichée ne correspondrait plus à « Appliquer »). Le panneau reste propriétaire du choix.
### Conséquences
- Pas d'aperçu en direct pendant qu'on change l'opération (chaque changement redemande un clic sur « Aperçu ») : un calcul par clic, par prudence sur les gros maillages.
- Un aperçu coûte un calcul complet ; appliquer ensuite est immédiat.
- Pas de changement de format ni de moteur.

## ADR-0143 — Booléen non destructif : un modificateur qui référence un autre objet (extra E2.5d, issu de P2.5)
### Décision
- **Modificateur** `ModifierKind::Boolean(BooleanParams { op, tool })` : `tool` est l'identifiant brut d'un nœud (comme le lien du miroir, ADR-0132) ; les paramètres restent `Copy`, un fichier n'embarque jamais le maillage de l'outil. Le maillage de l'outil est fourni **à l'évaluation** par un rappel `Fn(u64) -> Option<Tool { mesh, to_target }>` (`evaluate_with`, `Modifier::apply_with`) ; `evaluate` / `Modifier::apply` sans rappel sautent le booléen comme tout modificateur en échec. Le modificateur travaille sur le **résultat de la pile en amont** (un miroir avant lui est vu), avec la matrice outil → espace local de la cible.
- **Provenance** : le moteur ne dit pas de quelle face d'entrée vient chaque face de sortie. Les faces d'un booléen n'ont donc **pas de face de base** (`NO_SOURCE_FACE`, `Evaluated::base_face` → `None`, `Node::base_face` → `Option`). Conséquences voulues : peindre / sélectionner un élément sur ces faces est impossible (cliquer dessus sélectionne l'objet ; `Pick.face` devient `Option<FaceId>`), elles prennent le matériau de l'objet, et « Appliquer » les cuit sans matériau par face.
- **Évaluation avec la scène** (`space3d-core/boolean_modifier.rs`) : `Scene::evaluate_stack` lit l'outil (maillage **affiché**, donc ses propres modificateurs compris, et sa matrice monde). `Evaluated` garde un **tampon** par booléen (`ToolStamp` : identité du maillage de l'outil + matrice relative au bit près). `Scene::resolve_links` (appelé après chaque commande, annulation, rétablissement et chargement) compare ces tampons à la scène et ne recalcule **que** les nœuds dont l'outil a changé (outil déplacé, modifié, supprimé, ou ré-évalué lui-même : les outils sont synchronisés d'abord) ; sans changement, le maillage affiché garde son identité (pas de nouveau téléversement GPU).
- **Cycles** : un outil qui lit (directement ou par d'autres booléens **actifs**) le nœud lui-même est inutilisable ; `SetModifiers` le refuse (évaluation stricte, message « modifier N : … »), un fichier qui en contiendrait un se charge avec le booléen sauté. Un outil absent, non maillage ou identique à la cible est refusé de la même façon.
- **Outil supprimé** : le modificateur est gardé, sauté (maillage de base affiché, indice dans `Evaluated::skipped`, repère « sauté » existant) ; annuler la suppression le rétablit.
- **Format 28** : `{ "type": "boolean", "enabled", "op": "union|difference|intersection", "tool": <id> }` ; migration 27 → 28 vide ; opération inconnue refusée ; outil absent du fichier accepté.
- **Interface** : « Ajouter un modificateur ▸ Booléen avec… » liste les autres maillages (l'outil est choisi à l'ajout : pas d'état « sans outil ») ; la carte propose l'opération (Union / Différence / Intersection) et la liste de l'outil. Le panneau « Booléen » destructif (ADR-0013) reste inchangé.
### Conséquences
- Le calcul est **synchrone** (dans `resolve_links`, donc dans le fil de l'interface) : ~30 ms pour deux sphères de 4 000 triangles, ~0,4 s pour 2 × 65 000 (mesuré). Le calcul hors du fil (comme ADR-0140) et le glisser du gizmo de l'outil en direct sont des suites possibles ; le résultat suit l'outil au relâchement.
- Un résultat vide (outil qui englobe tout) est refusé à l'ajout, sauté ensuite (message habituel, en anglais).
- Un booléen dans une pile ralentit l'aperçu des opérations d'édition (chaque image réévalue la pile).
- Les faces issues du booléen n'ont plus de face de base : pour sélectionner / éditer des éléments de la cible, désactiver le booléen (case de la carte).

## ADR-0144 — Booléen-modificateur calculé hors du thread de l'interface (extra E2.5e, suite des ADR-0140 / 0143)
### Contexte
Le modificateur « Booléen avec… » (ADR-0143) calculait dans `resolve_links`, donc dans le fil de l'interface : ~0,4 s pour 2 × 65 000 triangles, jusqu'à plusieurs secondes sur de gros maillages, à chaque ajout, déplacement de l'outil, annulation / rétablissement.
### Décision
- **Mode différé de la scène** (`Scene::set_deferred_booleans`, défaut : faux, ce que veulent les tests et les outils sans interface ; le shell l'active pour chaque scène installée). Dans ce mode la scène **ne calcule jamais** un booléen : `SetModifiers` évalue la pile **sans** le booléen (rapide), refuse toujours ce qui est refusable sans calcul (autre modificateur en échec, outil absent / non maillage / soi-même / cycle), et enregistre l'évaluation comme **périmée** (aucun tampon d'outil). Un résultat déjà affiché reste affiché jusqu'à l'arrivée du nouveau (outil déplacé : l'ancienne découpe reste). Le mode est exclu de l'égalité des scènes (`Mode`).
- **Cœur** (`space3d-core/stack_job.rs`) : `Scene::next_stack_job()` donne l'**instantané** (`StackJob` : maillage de base, pile, maillages et matrices des outils, tampons) de la prochaine pile périmée ; une pile qui lit une autre pile périmée attend celle-ci (chaîne A→B→C calculée par le bout). `StackJob::run(control)` calcule sans toucher la scène. `Scene::apply_stack_result` installe le résultat **seulement si** `stack_job_current` (même maillage de base, même pile, mêmes tampons) : sinon refus sans effet. Il rend les modificateurs sautés avec leur raison. **Pas d'entrée d'historique** : c'est une valeur dérivée ; annuler / rétablir restaure la pile et l'évaluation en cache, la comparaison des tampons relance un calcul si besoin.
- **Maillage** : `evaluate_controlled` / `Modifier::apply_controlled` passent un `BooleanControl` (ADR-0140) jusqu'au booléen ; `MeshError::Cancelled` interrompt toute la pile (aucun résultat partiel). `evaluate_with` en est le cas sans poignée.
- **Interface** (`shell/stack_job.rs`) : chaque image, résultat lu sans attendre (`try_recv`), puis démarrage de la prochaine pile périmée ; **rien de modal** (l'utilisateur continue à travailler), pourcentage dans la barre d'état ; un thread dont l'instantané est périmé est **annulé** ; **Nouveau / Ouvrir** l'annule. Un modificateur sauté à l'arrivée (résultat vide…) est signalé dans la barre d'état (« Modificateur N sauté : … »).
### Conséquences
- Un booléen qui ne donne rien n'est plus **refusé à l'ajout** (on ne le sait qu'après calcul) : il est ajouté puis sauté avec un message ; le refus immédiat reste pour les cas détectables sans calcul.
- Restent **synchrones** : l'aperçu des éditions dans le viewport (`evaluate_stack`, réévalué à chaque image pendant un glisser), « Appliquer » le modificateur (cuisson), le chargement d'un fichier (la scène chargée calcule avant d'être installée), et les scènes headless.
- La progression d'une pile à plusieurs booléens n'est pas cumulée (le pourcentage ne reflète que le plus avancé).

## ADR-0145 — Aperçu en direct d'une pile avec booléen calculé hors du thread de l'interface (extra E2.5f, suite de l'ADR-0144)
### Contexte
Pendant un glisser (paramètre d'un modificateur, face, gizmo qui fait suivre un miroir lié), le viewport réévaluait la pile **à chaque image** (`Scene::evaluate_stack`). Avec un booléen dans la pile, chaque image coûtait le booléen entier (≈ 0,4 s pour 2 × 65 000 triangles) : le glisser saccadait.
### Décision
- **Cœur** : `Scene::preview_stack_job(nœud, base, pile)` donne un instantané (`StackJob`) pour une pile **non enregistrée** ; `StackJob::same_inputs` compare ce que deux instantanés lisent (nœud, maillage de base, pile, tampons des outils) ; `StackJob::evaluated` fait de la sortie de `run` une évaluation affichable ; `Scene::evaluate_without_booleans` donne la pile sans ses booléens (image de repli, rapide).
- **Dessin** (`scene_objects/live.rs`, `LiveStacks`) : pour une pile aperçue **qui contient un booléen actif**, dans une scène en mode différé, `collect_live` ne calcule plus rien : il rend le résultat dont l'instantané correspond à la demande ; sinon **le dernier résultat reçu pour ce nœud** (l'image précédente reste affichée), à défaut la pile sans booléen, et il note l'instantané voulu (un par nœud). Sans booléen, ou scène non différée (tests, outils sans interface), le chemin synchrone d'avant est inchangé.
- **Thread** (`shell/live_stack.rs`) : à chaque image, le shell lit le résultat (`try_recv`), puis démarre **un seul** thread `live-boolean` sur la dernière demande. Un calcul en cours n'est **pas interrompu** par une demande plus récente (un long glisser montre des résultats intermédiaires au lieu de ne rien montrer jusqu'à la pause) ; il est **annulé**, et tout le cache oublié, dès qu'il n'y a plus d'aperçu (relâchement, annulation, sélection, nouveau projet / ouverture).
- Rien n'est enregistré, aucune entrée d'historique, pas de changement de format ni de moteur.
### Conséquences
- Le résultat affiché peut retarder d'un calcul sur la valeur glissée ; il rattrape à la pause du curseur.
- À l'enregistrement de la pile, le thread de la scène (ADR-0144) recalcule le booléen : le résultat de l'aperçu n'est pas réutilisé (suite possible, comme pour « Appliquer » dans l'ADR-0142).
- Pendant le premier calcul d'un aperçu, l'objet s'affiche **sans** le booléen (pas de calcul de repli).
- Restent synchrones : « Appliquer » le modificateur (cuisson) et le chargement d'un fichier.

## ADR-0146 — Chargement d'un fichier et « Appliquer » les modificateurs hors du thread de l'interface (extra E2.5g, suite des ADR-0144 / 0145)
### Contexte
Restaient synchrones, dans le fil de l'interface : la **lecture d'un projet** (analyse du JSON, maillages, puis `resolve_links` qui calculait les booléens des piles avant d'installer la scène) et **« Appliquer »** les modificateurs d'un nœud (`ApplyModifiers` évaluait la pile en mode strict, booléens compris). Sur de gros maillages, la fenêtre se figeait.
### Décision
- **Chargement** : `scene_from_json_deferred` / `load_project_deferred` (même lecture, scène rendue en **mode différé**) : une pile qui contient un booléen est montrée **sans** lui (`Scene::show_pending_booleans`, un outil inutilisable garde l'évaluation du chargement, donc son « sauté ») et attend `next_stack_job`, c'est-à-dire les threads de l'ADR-0144. L'application lit le fichier sur un thread `open-project` et donne au shell le canal de la réponse (`Shell::project_loading`) ; le shell affiche une **fenêtre modale** (`egui::Modal`, barre animée, Annuler / Échap), bloque les raccourcis (rien n'est éditable sur une scène sur le point d'être remplacée) et installe la scène à l'arrivée (`install` : historique vidé, comme avant). Annuler jette la réponse (le thread finit seul) ; erreur ou thread mort : message dans la barre d'état, projet inchangé. `scene_from_json` / `load_project` (synchrones) restent pour les tests, la récupération d'autosauvegarde et `SPACE3D_OPEN_PROJECT`.
- **Appliquer** : `Scene::apply_stack_job(nœud)` donne l'instantané de la pile **seulement si un booléen actif** la rend lente (sinon la cuisson reste immédiate) ; `Scene::stack_settled` refuse de partir d'un outil encore en attente de son thread (message « réessayez dans un instant ») en suivant les outils des outils ; `ApplyModifiers::with_result(job, évaluation)` cuit un résultat calculé d'avance et **refuse** si la scène ne contient plus ce que le thread a lu (`stack_job_current`) ou si un modificateur a échoué. Le shell (`shell/apply_job.rs`) calcule sur un thread `apply-modifiers` avec fenêtre de progression et Annuler / Échap, enregistre **un seul pas d'annulation** à l'arrivée, vide la sélection de faces ; un seul calcul de ce genre ou booléen à la fois ; Nouveau / Ouvrir l'annule.
- Pas de changement de format ni de moteur.
### Conséquences
- Le chargement n'a pas de pourcentage (la lecture n'en rapporte pas) : barre animée seulement.
- Après l'ouverture d'un projet avec booléens, les objets apparaissent d'abord **sans** le booléen puis se creusent quand les threads ont fini ; « Appliquer » juste après est refusé tant que ce n'est pas fini.
- Si l'on a édité pendant l'« Appliquer », le résultat est refusé (message en anglais, comme l'ADR-0140).
- Restent synchrones : la récupération d'autosauvegarde au démarrage et l'ouverture par variable d'environnement (outils de développement).

## ADR-0147 — Réutiliser l'aperçu en direct à l'enregistrement d'une pile avec booléen (extra E2.5h, suite des ADR-0144 / 0145)
### Contexte
Au relâchement d'un glisser, la pile est enregistrée : le thread de la scène (ADR-0144) recalculait le booléen alors que le thread d'aperçu (ADR-0145) venait de le calculer pour les mêmes entrées, ou le calculait encore. Un calcul inutile, long sur de gros maillages.
### Décision
- **Cœur** : `Scene::apply_stack_evaluated(job, evaluated)` installe une évaluation déjà calculée pour un instantané, avec le même refus que `apply_stack_result` si la scène ne contient plus ce que l'instantané a lu (`stack_job_current`).
- **Cache** (`LiveStacks`) : à la fin des aperçus, `end()` n'oublie plus les résultats mais les **garde** (un par nœud, le dernier) à part, **sans les afficher** (un aperçu suivant repart du maillage enregistré, comme avant) ; `reusable(job)` cherche le résultat dont les entrées (`same_inputs`) sont exactement celles de la pile enregistrée. Le projet remplacé vide tout (`clear`).
- **Shell** : avant de lancer le thread `modifier-boolean` pour une pile périmée, `reuse_live` (1) installe le résultat gardé s'il correspond, (2) sinon **reprend à son compte le thread d'aperçu en cours** s'il lit les mêmes entrées (il n'est ni annulé ni recommencé : `Run` partagé entre les deux threads), (3) sinon rien : calcul normal. Un résultat qui a **sauté un modificateur** (booléen vide) n'est pas réutilisé : `Evaluated` ne garde pas la raison, le recalcul la donne au message d'erreur.
- Mêmes entrées ⇒ même résultat (calcul déterministe) : la réutilisation ne change aucune sortie. Pas de changement de format.
### Conséquences
- Relâcher après une pause du curseur n'attend plus rien ; relâcher pendant un calcul d'aperçu ne le perd plus.
- Un relâchement sur une valeur différente de la dernière calculée recalcule comme avant (le résultat partiel d'un autre jeu d'entrées n'est jamais utilisé).
- Un résultat gardé reste en mémoire (un maillage par nœud) jusqu'au prochain aperçu du nœud ou au changement de projet.

## ADR-0148 — Booléen destructif avec plusieurs outils à la fois (extra E2.5i, suite des ADR-0013 / 0140 / 0141 / 0142)
### Contexte
« Appliquer » ne combinait la cible qu'avec **un** autre objet : creuser trois trous demandait trois passes (trois fenêtres de progression, trois pas d'annulation). Le modificateur « Booléen avec… » accepte déjà plusieurs booléens dans la pile (un outil chacun) ; seul le chemin destructif était limité.
### Décision
- **Sémantique** : `cible op t1 op t2 …`, le même `op` **enchaîné** sur les outils (`((cible op t1) op t2) …`). Union, différence et intersection ne dépendent pas de l'ordre ; l'interface les donne dans l'ordre des identifiants (déterministe). Au moins un outil ; ni la cible, ni un doublon parmi les outils (refus, scène intacte).
- **Maillage** : `BooleanControl::stage(i, n)` donne une poignée qui partage jeton d'annulation et progression avec l'originale mais rapporte dans la tranche `i/n..(i+1)/n` : la barre couvre toute la chaîne et Annuler arrête chaque étape. Le moteur (`boolean_with_control`) est inchangé.
- **Cœur** : `BooleanJob::with_tools` (instantané : maillage de la cible + un opérande par outil avec sa matrice relative à la cible) ; `run` replie les étapes sur un thread ; `same_inputs` compare **tous** les outils (identité du maillage + matrice) et leur ordre. `BooleanNodes::many` / `many_with_result` ; un seul pas d'annulation ; sans « garder », **chaque outil** doit être sans enfant (sinon tout est refusé avant de supprimer quoi que ce soit) ; l'annulation remet les outils **dans l'ordre inverse** de leur retrait (ils retrouvent leur place). Les constructeurs à un seul outil (`new`, `with_result`, `BooleanJob::new`) restent.
- **Interface** : la liste déroulante devient une liste de **cases à cocher** (défilante au-delà de 130 px) ; `EditRequest::{Boolean, PreviewBoolean}.tools: Vec<NodeId>` ; l'aperçu (ADR-0142) porte tous les outils, les masque tous (sauf « garder ») et est abandonné si l'un d'eux bouge ; un autre jeu d'outils = nouveau calcul. Les cases sont décochées après « Appliquer ». Textes FR/EN passés au pluriel.
- Pas de changement de format ni de dépendance.
### Conséquences
- Une erreur au milieu de la chaîne (résultat vide après le 2ᵉ outil…) refuse **toute** l'opération sans dire quel outil en est la cause (message du moteur, en anglais comme avant).
- Chaque étape reconvertit son résultat : très gros maillages × beaucoup d'outils = plus lent qu'un moteur à n opérandes (non disponible dans la bibliothèque utilisée).
- Le modificateur (pile) n'a pas changé : plusieurs outils = plusieurs modificateurs, comme avant.

## ADR-0149 — Fusion des faces coplanaires par régions et retrait des sommets alignés (extra E2.5j, suite de l'ADR-0013)
### Contexte
Le résultat du moteur booléen est une soupe de triangles. L'ancienne fusion (glouton, un triangle à la fois) ne retirait **aucun sommet** : un sommet intérieur d'une région plane (éventail) bloquait la fermeture de l'éventail, un sommet aligné sur une arête restait, et un « L » pouvait finir en trois pièces au lieu de deux (coin découpé d'un cube : 14 faces dont 2 triangles, optimum 12 quads).
### Décision
- Module `space3d-mesh/ops/merge/` (l'ancien glouton y est déplacé tel quel, `greedy.rs`) :
  1. **Régions** (`regions.rs`) : les triangles sont regroupés en régions coplanaires maximales (plan du premier triangle, tolérance relative `1e-9`, même orientation). Si le contour est **une seule boucle convexe** (vérifiée aussi par l'aire : somme des triangles = aire du contour), la région devient **un seul polygone** ; ses sommets intérieurs disparaissent.
  2. **Région concave sans trou** (`concave.rs`) : retriangulation depuis le contour (découpe en oreilles, jusqu'à 16 points de départ, ≤ 200 coins) puis fusion gloutonne (Hertel–Mehlhorn) ; on garde le meilleur résultat, jamais pire que le glouton sur les triangles d'origine (le plus petit des deux est retenu). Région avec trou ou pincée : glouton seul, comme avant.
  3. **Sommets alignés** (`straight.rs`) : un sommet où **exactement deux faces** se rejoignent et qui est aligné (angle ≤ `1e-9`, pas de demi-tour) avec ses deux voisins est retiré des deux faces — jamais de jonction en T. Répété jusqu'à stabilité (suites de sommets alignés).
- Le résultat est validé comme avant ; en cas de refus, repli sur le glouton seul puis sur les triangles bruts. Déterministe (pas de hachage dans l'ordre de sortie, départs fixes). Pas de changement de format ni de dépendance.
### Conséquences
- Un coin de cube découpé passe de 14 à 12 faces (tous des quadrilatères) ; les sommets intérieurs d'une région plane et les sommets d'arête inutiles disparaissent.
- Ce n'est **pas** une partition convexe minimale prouvée (problème coûteux) : Hertel–Mehlhorn borne à 4× l'optimum, et les régions avec trous (un trou percé dans une face) restent au glouton.
- La tolérance est cumulative sur une longue suite de sommets presque alignés (≈ `n × 1e-9` d'écart relatif au pire).

## ADR-0150 — Erreurs du moteur de maillage et du booléen portées par des variantes, traduites dans l'interface (extra E2.5k, suite des ADR-0013 / 0140 / 0143 / 0148)
### Contexte
Les erreurs d'un booléen arrivaient à la barre d'état sous forme de **texte anglais du moteur** (`MeshError::Unsupported { reason }`, `SceneError::MeshEdit(String)`) : « the result of the boolean is empty », « modifier 2: … », « the second object has children… ». Impossible de les traduire sans comparer des chaînes.
### Décision
- **Maillage** : `MeshError::Boolean(BooleanError)` avec `OpenMesh`, `BadTransform`, `MissingTool`, `EmptyResult`, `Engine(String)` (le détail est pour le journal). Les anciens `Unsupported` / `InvalidParameter` / `Corrupt` du moteur booléen disparaissent ; les messages anglais (`Display`) sont conservés pour le journal.
- **Cœur** : `SceneError::Boolean(BooleanRefusal)` (`NeedsTool`, `SameObject`, `DuplicateTool`, `ToolHasChildren`, `Stale`), `SceneError::Mesh(MeshError)` (échec du moteur dans une édition) et `SceneError::Modifier { index, error }` (modificateur de pile inutilisable, indice à partir de 0). `Scene::apply_stack_result` rend les `MeshError` (et non plus des chaînes). Les autres `SceneError::MeshEdit(String)` (opérateurs de maillage, éléments, import…) sont **inchangés**.
- **Interface** : `strings/errors.rs` transforme chaque variante en phrase (clés `error-*`, FR + EN) ; `finish_edit` passe par `scene_edit_failed`, et le message « Modificateur N sauté » traduit sa raison. Les erreurs de thread mort deviennent `BooleanError::Engine`. Toute variante de `MeshError` a un texte (le `match` est exhaustif, un test les liste).
- Pas de changement de format ni de dépendance.
### Conséquences
- Un `MeshError::{InvalidParameter, InvalidSelection, Unsupported}` d'un **autre** opérateur garde sa raison en anglais (`&'static str`) à l'intérieur d'une phrase traduite ; les convertir demanderait des variantes pour chacun.
- Les erreurs `SceneError` autres que ces trois variantes restent affichées par leur message anglais (lot suivant si besoin).
- Une nouvelle erreur de booléen = une variante + deux textes, sinon le build échoue.

## ADR-0151 — Toutes les erreurs d'édition de la scène traduites ; `SceneError::MeshEdit(String)` supprimé (extra E2.5l, suite de l'ADR-0150)
### Contexte
Après l'ADR-0150, seules trois variantes de `SceneError` étaient traduites ; les autres (refus de sélection, nœud introuvable, génération…) et surtout `MeshEdit(String)` (qui mélangeait phrases du cœur, messages d'opérateurs et textes **déjà traduits** par l'interface) restaient en anglais dans la barre d'état.
### Décision
- **Cœur** : `MeshEdit(String)` disparaît. `SceneError::Selection(SelectionError)` (`NoFace`, `FaceMissing`, `NoEdge`, `EdgeMissing`, `NoVertex`, `VertexMissing`, `Nothing`), `NoModifierToApply`, `TooManyNodes { count, limit }`, `NotGenerated(NodeId)` ; les échecs d'opérateur deviennent `SceneError::Mesh(MeshError)` (donc traduits par `mesh_error`) ; `BooleanRefusal::{Busy, Waiting}` remplacent les phrases que l'interface glissait dans `MeshEdit`.
- **Interface** : `strings/scene_errors.rs` : `scene_error` fait un `match` **exhaustif** sur `SceneError` (clés `error-scene-*` / `error-selection-*`, FR + EN) ; `edit_failed` ne laisse plus de repli sur le message anglais. `errors.rs` ne garde que les erreurs du maillage.
- Pas de changement de format ni de dépendance.
### Conséquences
- Les raisons **textuelles** des vérifications (`Invalid*`, `Generation`) restent telles que la vérification les écrit, dans une phrase traduite (« Monde invalide : … ») ; les typer demanderait une variante par règle dans chaque crate.
- Une nouvelle `SceneError` ne compile pas côté interface sans texte ; un test en liste une de chaque et vérifie les deux langues.

## ADR-0152 — Erreurs d'ouverture, d'enregistrement, d'import et d'export traduites (extra E2.5m, suite de l'ADR-0151)
### Contexte
Les échecs de fichier (`ProjectIoError`, `ProjectError`, `ModelIoError`) arrivaient à la barre d'état par leur `Display` **anglais** (`open_failed(&dyn Display)`), et l'ouverture en arrière-plan transformait même l'erreur en `String` avant de la transmettre au shell. Plusieurs variantes de `ModelIoError` portaient des phrases (`Empty(&'static str)`, `TooLarge(String)`).
### Décision
- **`space3d-io`** : `ModelIoError::Empty(&str)` devient `NothingToImport` / `NothingToExport` ; `TooLarge(String)` devient `TooLarge(ModelLimit::{Vertices, Faces, Geometry})` ; nouvelles variantes `Mesh(MeshError)` (maillage refusé), `NotFinite { node: Option<String> }` (coordonnée NaN / infinie, à la lecture ou à l'écriture) et `Encode(String)`. Les messages anglais (`Display`) restent pour le journal.
- **Interface** : `FileFailure` (`Project`, `Model`, `Scene`, `WorkerStart`, `WorkerStopped`, avec `From` pour chaque erreur) ; `Shell::file_failed(op, impl Into<FileFailure>)` journalise le message anglais et affiche la phrase traduite. Le thread d'ouverture transmet la `ProjectIoError` **typée** (plus de `String`) ; un thread mort ou non démarré est une variante, pas une phrase. `strings/file_errors.rs` : `match` **exhaustif** sur `ProjectError`, `ProjectIoError`, `ModelIoError`, `ModelLimit`, `FileFailure` (clés `error-io-*`, `error-project-*`, `error-model-*`, `error-file-*`, FR + EN). L'import refusé par la scène passe par `scene_error`.
- **Erreurs du système** : traduites par `ErrorKind` (introuvable, accès refusé, existe déjà, dossier, disque plein, lecture seule, contenu illisible) ; les autres genres citent le message du système entre parenthèses (`ErrorKind` est `non_exhaustive`). Le chemin complet est conservé.
- Pas de changement de format ni de dépendance.
### Conséquences
- Ce que dit un analyseur d'un fichier (`ProjectError::{Malformed, Invalid, Migration}`, `ModelIoError::Invalid`, `Encode`) reste tel quel, en anglais, dans une phrase traduite : le typer demanderait une variante par règle.
- L'export d'**image** (`ImageIoError`, message `image-export-failed`) n'est pas couvert ; la version suivante peut suivre le même modèle.
- Une nouvelle variante d'erreur de fichier ne compile pas côté interface sans texte.

## ADR-0153 — Erreurs d'export d'image et de compositing traduites (extra E2.5n, suite de l'ADR-0152)
### Contexte
Les échecs d'un export d'image (tuiles de la vue, rendu enregistré, export du compositing) et d'une évaluation du compositing arrivaient à l'interface sous forme de `String` ou de `&dyn Display` **anglais** : `anyhow` côté export par tuiles, `to_string()` dans le thread du compositeur, phrases libres (« the passes are still being drawn »…). La barre d'état et le panneau du graphe affichaient donc de l'anglais dans une interface française.
### Décision
- **Interface** : `ImageFailure` (`Picture(ImageIoError)`, `Composite(CompositeError)`, `Tiles(TileFailure)`, `Passes(PassesProblem)`, `NoRender`, `NoPicture`, `WorkerStart(io::Error)`, `WorkerStopped`) avec `From` pour chaque erreur ; `Shell::image_failed(impl Into<ImageFailure>)` journalise le message anglais et affiche la phrase traduite. Le panneau du graphe garde l'`ImageFailure` (plus une `String`) et la traduit **à l'affichage** : un changement de langue s'applique au message déjà là.
- **`TileFailure`** reflète `ExportError` du moteur de rendu (l'interface ne dépend pas du moteur) en portant les limites (`MAX_SIDE`, `MAX_SAMPLES`, désormais exportées par `space3d-render`) ; `image_errors.rs` de l'appli fait la conversion par un `match` exhaustif, de même que pour les erreurs de l'encodeur PNG (`ImageIoError::{Io, Codec}`, chemin du fichier conservé).
- **Appli** : plus d'`anyhow` ni de `String` dans ces chemins (`Event::Failed(ImageFailure)`, `Outcome::{Failed, Exported}`, `Worker::spawn` → `io::Error`, `write_png` → `ImageFailure`, `PathRender::save`, `passes_unavailable() -> Option<PassesProblem>`).
- **Textes** : `strings/image_errors.rs`, `match` **exhaustif** sur `ImageFailure`, `ImageIoError`, `TileFailure`, `PassesProblem`, `CompositeError`, `LutError`, `GraphError` (clés `error-image-*`, `error-tiles-*`, `error-passes-*`, `error-composite-*`, `error-lut-*`, `error-graph-*`, FR + EN). Une taille vide ou trop grande et un nombre de valeurs faux (`ImageIoError::Size`) se lisent différemment. Le graphe de projet illisible (`GraphError`) a son message (`composite-graph-unreadable`). Erreurs du système : traduites comme à l'ADR-0152.
- Pas de changement de format ni de dépendance.
### Conséquences
- Ce que dit un codec ou un analyseur (`ImageIoError::Codec`, `LutError::{Read, Line}`, `GraphError::Parse`) reste en anglais dans une phrase traduite.
- L'erreur d'écriture d'une tuile (`TileFailure::Write`) ne porte pas de chemin (le moteur ne le donne pas) : elle cite le message du système.
- Une nouvelle variante d'erreur d'image ou de compositing ne compile pas sans texte.

## ADR-0154 — Erreurs du traceur traduites (extra E2.5o, suite de l'ADR-0153)
### Contexte
`RenderStatus.error` était une `String` : le panneau de rendu affichait en anglais le `Display` de `PtError`, de `DenoiseError`, la phrase de `Phase::Failed(String)` ou des messages libres de l'appli (carte sans traceur, thread impossible à lancer, scène non construite, passes interrompues).
### Décision
- **`space3d-pathtracer`** : `Phase::Failed(PtError)` (au lieu d'une `String`) ; `PtError` devient `Clone + PartialEq + Eq` et gagne `Crashed` (le thread de rendu a paniqué).
- **Interface** : `RenderFailure` (`NeedGpu`, `Size`, `TooLarge`, `Readback`, `Crashed`, `WorkerStart`, `BuilderStart`, `BuilderStopped`, `PassesStopped`, `Denoise(DenoiseFailure)`) et `DenoiseFailure` (`Size`, `OidnUnavailable`, `Oidn`) reflètent les erreurs du traceur (l'interface ne dépend pas de lui) ; `RenderStatus.error: Option<RenderFailure>`. Ce que dit le système ou OIDN voyage en texte (le statut reste copiable et comparable).
- **Textes** : `strings/render_errors.rs`, `match` **exhaustif** (clés `error-render-*`, `error-denoise-*`, FR + EN) ; `render_failed(&RenderFailure)`. Le journal garde le message anglais (`Display`).
- **Appli** : `path_render/failure.rs` (`pt_failure`, `denoise_failure`, `match` exhaustifs) ; plus de `String` dans `PassState::advance`, `PassJob`, `launch.rs`.
- Pas de changement de format ni de dépendance.
### Conséquences
- Ce que dit OIDN (`Oidn`, `OidnUnavailable`) et le système (échec de thread) reste tel quel dans une phrase traduite.
- Une nouvelle variante de `PtError` ou de `DenoiseError` ne compile pas côté appli sans conversion, ni côté interface sans texte.

## ADR-0155 — Régions planes à trou : ponts entre les trous et le contour (extra E2.5p, suite de l'ADR-0149)
### Contexte
L'ADR-0149 regroupe les triangles d'un booléen par régions coplanaires, mais une région **avec trou** (cylindre percé dans une face, plusieurs perçages) n'avait que le glouton : aucun sommet intérieur retiré, pas de retriangulation depuis le contour.
### Décision
- `regions.rs` extrait **toutes les boucles** du bord d'une région (contour anti-horaire + trous horaires) ; une région « pincée » (deux arêtes de bord sortent d'un même sommet) reste au glouton. Un contour sans trou garde le chemin de l'ADR-0149.
- `bridge.rs` (nouveau) : chaque trou est relié au contour — ou à un trou déjà relié — par un **pont de largeur nulle**, ce qui donne **un seul polygone faiblement simple** (sommets du pont présents deux fois) que `concave::split` découpe en oreilles (16 départs) puis fuse en convexes (Hertel–Mehlhorn), comme une région concave. Aucun sommet n'est ajouté : pas de jonction en T, le trou reste un trou.
- Pont = la **paire la plus courte** (sommet du trou, place dans l'anneau) qui sort de l'anneau vers l'intérieur de la région (angle strict) et ne rencontre aucune arête sauf à ses extrémités (anneau, trous encore à relier, trou courant) ; trous essayés dans l'ordre d'entrée, le premier qui voit l'anneau. Recherche exhaustive (≤ 200 coins au total, même limite que la découpe en oreilles) : simple et vérifiable, sans les cas limites d'un lancer de rayon.
- Le résultat est comparé au glouton sur les triangles d'origine : le plus petit nombre de faces est retenu (égalité = les ponts). En cas d'échec (pont introuvable, > 200 coins, oreilles bloquées) : glouton, puis triangles bruts comme avant. Déterministe, sans dépendance ni changement de format.
### Conséquences
- Mesuré : deux perçages dans un cube, 142 → 139 faces ; la plupart des trous « simples » (un cercle dans une face) étaient déjà à l'optimum du glouton (une face par arête du trou) et ne changent pas.
- Toujours **pas de partition convexe minimale prouvée** (Hertel–Mehlhorn ≤ 4 × l'optimum) ; le choix du pont est local (le plus court), pas optimisé globalement.
- Les contrôles « sort vers l'intérieur côté trou » et « aucun sommet sur le segment » n'existent pas : ils sont impliqués par le test d'intersection avec les arêtes (vérifié par mutation, équivalents).

## ADR-0156 — Raisons des vérifications `Invalid*` / `Unsupported` typées (extra E2.5q, suite de l'ADR-0150)
### Contexte
`MeshError::{InvalidParameter, InvalidSelection, Unsupported}` portaient des `&'static str` anglais (« must be positive », « face does not exist »…) que l'interface citait telles quelles dans une phrase traduite : texte à moitié anglais, et rien n'obligeait à traduire une nouvelle raison.
### Décision
- `space3d-mesh/src/problem.rs` : `Param` (27 paramètres de primitives, d'opérateurs et de modificateurs), `ParamProblem` (`NotPositive`, `NotFinite`, `Zero`, `Negative`, `NoDirection`, `OutOfRange { min, max }`, `NotSmallerThanMajor`, `CollapsesFace`, `CollapsesOrFlipsFace`, `ExceedsEdge`, `OffsetTooLarge`), `SelectionProblem` (9 variantes), `UnsupportedCase` (8 variantes). Chaque variante garde un message anglais (`thiserror`) pour le journal.
- `MeshError::InvalidParameter { param, problem }`, `InvalidSelection { problem }`, `Unsupported { case }`. Les assistants `positive`, `count`, `check_amount`, `check_vec` prennent un `Param` ; `check_not_flipped` reçoit le vrai paramètre (épaisseur ou largeur) au lieu d'un « amount » générique.
- Interface : `strings/problems.rs`, `match` **exhaustif** sur les quatre types (clés `error-param-*`, `error-problem-*`, `error-sel-*`, `error-case-*`, FR + EN) ; `mesh_error` n'insère plus aucun texte du moteur. `space3d-core` réexporte `Param` sous le nom `MeshParam`.
### Conséquences
- Un nouveau paramètre, une nouvelle raison ou un nouveau cas **ne compile plus** sans texte dans l'interface.
- Les bornes d'un `OutOfRange` sont des entiers (`i64`) : la plage du profil de chanfrein s'affiche « entre 0 et 1 ».
- Les raisons de `Corrupt(String)` et `BooleanError::Engine(String)` restent des chaînes (détails de diagnostic, journal seulement).
- Aucun changement de format ni de dépendance.

## ADR-0157 — Matériaux, normales et UV dans glTF (extra E2.6a, suite des ADR-0014 / 0015)
### Contexte
L'ADR-0014 ne faisait voyager que les positions ; les matériaux (ADR-0015, étendus au PBR en P5.1) restaient dans le projet. Un modèle exporté perdait sa peinture, un modèle importé arrivait gris.
### Décision
- **Export** : les sommets viennent de `HalfEdgeMesh::flat_mesh()` (ce que dessine le viewport) : un sommet glTF **par coin**, `NORMAL` = normale plate de la face, `TEXCOORD_0` = UV triplanaires. Les triangles sont groupés en **une primitive par matériau** (face affichée → face de base → surcharge, sinon matériau de l'objet ; les faces qu'un booléen construit prennent celui de l'objet). Un maillage glTF est écrit une fois par couple (maillage partagé, matériaux de l'objet et surcharges) : deux objets ne le partagent que si leur aspect est identique.
- **Matériau** (`gltf_material.rs`) : `pbrMetallicRoughness` (couleur, métal, rugosité), `emissiveFactor` + `KHR_materials_emissive_strength`, `KHR_materials_specular` (`specularFactor` = 2 × le niveau de la scène, le défaut glTF 1 = notre 0,5), `KHR_materials_clearcoat`. Une extension n'est écrite (et déclarée dans `extensionsUsed`) que si elle change quelque chose. Les couches de coque, la carte d'émission et le damier UV ne voyagent pas (pas d'équivalent glTF).
- **Import** : chaque matériau glTF **utilisé** devient un `Material` valide (valeurs bornées, nom ≤ 120 caractères, extension mal formée = défaut glTF, au plus `MAX_MATERIALS`). `build_mesh` renvoie pour chaque face le polygone d'origine (`kept`), donc la soudure et les faces dégénérées écartées ne décalent pas les matériaux. Règle exacte : si **toutes** les faces ont un matériau, le plus fréquent va à l'objet et les autres en surcharges ; sinon l'objet n'en a pas et chaque face peinte est surchargée (une face sans matériau ne peut pas se dire par surcharge).
- **Commande** : `ImportNodes::new(scene, roots, materials)` réserve les ids des matériaux, les ajoute à `apply`, les retire à `undo` (mêmes ids au rétablissement) : un seul pas d'annulation. `ImportedNode` gagne `material` et `face_materials` (positions dans la liste). Refus sans trace si un matériau est invalide ou si la bibliothèque dépasserait `MAX_MATERIALS`.
- Dépendance : fonction `extensions` de la caisse `gltf` déjà présente (lecture des extensions brutes) ; aucune nouvelle caisse.
### Conséquences
- Les fichiers exportés sont plus gros (un sommet par coin) ; relus par notre importeur, la soudure par position rend le maillage identique.
- Normales et UV **importées** sont ignorées : le modèle de maillage ne les stocke pas (ombrage plat, UV calculées). Les textures d'image ne sont ni lues ni écrites (la scène n'a pas d'images) : extra séparé.
- Un matériau importé est toujours **ajouté** (pas de fusion avec un matériau de même nom).
- OBJ n'a toujours ni normales, ni UV, ni matériaux (`.mtl` : extra séparé).

## ADR-0158 — OBJ : matériaux (`.mtl`), normales et UV (extra E2.6b, suite de l'ADR-0157)
### Contexte
L'OBJ n'écrivait que des positions et ne lisait que la géométrie : un modèle échangé en OBJ perdait sa peinture (alors que le glTF la garde depuis l'ADR-0157).
### Décision
- **Export** : `f v/vt/vn` avec une normale plate (`vn`) par face, portée dans le repère monde par la **transposée de l'inverse** de la matrice monde (une symétrie garde la normale vers l'extérieur, l'ordre des sommets étant déjà rétabli ; une matrice écrasée donne `Z`), un `vt` par coin (UV triplanaires du `flat_mesh`, comme le viewport et le glTF). Les positions restent partagées et exactes (`f64`). Chaque face annonce son matériau (`usemtl`, matériau affiché : surcharge de face → matériau de l'objet) seulement quand il change ; « aucun » s'écrit `usemtl off`.
- **Bibliothèque** : `<nom>.mtl` à côté du `.obj` (espaces du nom remplacés par `_`, `mtllib` en tête), écrite **avant** l'`.obj` (un échec ne laisse pas un `.obj` qui pointe dans le vide), et seulement si une face a un matériau. Noms de matériaux sans espace, **uniques** (`_2`, `_3`…), jamais `off`. Un `.mtl` existant du même nom est remplacé, comme le fait la convention OBJ.
- **Contenu** (`mtl.rs`) : `Kd` couleur, `Ks` niveau spéculaire (gris), `Ke` émission × force, `Pm` métal, `Pr` rugosité, `Ns` = (1 − rugosité)² × 1000 (pour les lecteurs qui ignorent `Pr`), `Pc` / `Pcr` vernis, `d 1`, `illum 2`. Textures (`map_*`), transparence, modèle d'illumination : ignorés (la scène n'a pas d'images).
- **Import** : `mtllib` / `usemtl` → matériaux de la scène, mêmes règles que le glTF (règle objet / surcharges de `assign`, `kept` pour ne pas décaler après une face dégénérée). `usemtl` est résolu **à la fin du fichier** (l'ordre `mtllib` / `usemtl` est libre). `Pr` l'emporte sur `Ns` (rugosité = 1 − √(Ns / 1000), la convention de Blender) ; `Ke` > 1 devient couleur normalisée + force ; `Ks` → moyenne des canaux. Nombres invalides = valeur par défaut, valeurs bornées. `ImportSummary.unresolved_materials` compte les noms qu'aucune bibliothèque ne définit (leurs faces restent sans matériau, pas d'erreur).
- **Sécurité** : un nom de `.mtl` doit être un chemin **relatif sans `..`** (un fichier hostile ne fait ouvrir rien d'autre) ; seuls les fichiers réguliers ≤ 16 Mo sont lus ; 8 `mtllib` au plus ; au plus `MAX_MATERIALS` matériaux définis et utilisés.
- Pas de nouvelle dépendance ni de changement de format de projet.
### Conséquences
- Aller-retour : couleur, métal, rugosité, spéculaire, vernis exacts ; l'émission l'est **en produit** (couleur × force), pas dans sa répartition.
- Normales et UV **importées** toujours ignorées (le maillage ne les stocke pas) ; pas de textures ; un matériau importé est toujours ajouté (pas de fusion par nom) ; le nom d'un matériau perd ses espaces à l'export (`Hull Plate` → `Hull_Plate`).
- Un `.obj` d'une autre appli avec un `.mtl` à un chemin absolu ou parent (`..`) arrive sans matériau (compté dans `unresolved_materials`).

## ADR-0159 — Unité et axe vertical des fichiers de modèle (extra E2.6e, suite des ADR-0014 / 0157 / 0158)
### Contexte
La scène est en mètres, Y vers le haut, repère direct. Un fichier de CAO ou de Blender (Z vers le haut), ou en centimètres / millimètres / pouces, arrivait couché et cent fois trop grand ; un export pour ces outils avait le même défaut.
### Décision
- `ModelConvention { unit, up }` (`space3d-io/src/convention.rs`) : `unit` = mètres de la scène dans **une unité du fichier** (0,01 pour des centimètres), `up` ∈ {`Y`, `Z`}. Défaut = la scène (rien ne change). Un import multiplie par `unit` ; un export divise. Les deux choix gardent le sens du repère (Z-up = quart de tour autour de X : `(x, y, z)` du fichier → `(x, z, -y)` de la scène).
- **Appliquée aux nœuds de premier niveau seulement** : échelle uniforme × rotation se composent exactement avec n'importe quelle transformation locale (translation × s·R, rotation R·r, échelle s·S), et la hiérarchie propage au reste. Aucun sommet n'est modifié : les maillages importés restent intacts, l'export travaille sur une copie de la scène (`Scene::with_root_transforms`, les maillages sont partagés) qui laisse l'originale telle quelle.
- API : `import_model_with`, `export_model_with`, `export_selection_with` ; les fonctions sans `_with` gardent leur signature (convention de la scène). `unit` hors de 1e-6 … 1e6 ou non fini → `ModelIoError::InvalidUnit` (texte FR/EN), rien n'est lu ni écrit.
- Interface : champs « Unité du fichier » (Mètre, Centimètre, Millimètre, Pouce, Pied ou facteur libre) et « Axe vertical du fichier » dans les dialogues d'import et d'export ; chaque sens retient son dernier choix pendant la session (pas écrit dans les réglages). `FileRequest::{Import, Export, ExportSelection}` portent la convention (donc plus `Eq`).
- Pas de nouvelle dépendance ni de changement de format de projet.
### Conséquences
- Le glTF impose Y-up et le mètre : choisir Z-up ou une autre unité à l'export produit un fichier qui sort de la spécification, à la demande de l'utilisateur ; les défauts restent conformes.
- Pas d'axes avant (forward) ni de repère gauche, ni `-Y` / `-Z` vers le haut : ajoutables comme variantes de `UpAxis` sans changer l'API.
- L'unité du fichier n'est pas déduite (OBJ n'en a pas ; glTF suppose le mètre) : c'est un réglage manuel.
- Un import d'un modèle déjà tourné ou mis à l'échelle porte la conversion sur ses racines : l'échelle d'un objet importé en centimètres vaut 0,01 (visible dans les propriétés).

## ADR-0160 — Sélecteurs de fichiers natifs (extra de P2.6, complète l'ADR-0007)
### Contexte
L'ADR-0007 avait écarté `rfd` (à l'époque GTK3 ou zbus/ashpd) : l'ouverture, l'enregistrement, l'import et l'export passaient par une fenêtre egui à champ de chemin. `rfd` 0.18 parle au portail `xdg-desktop-portal` sans GTK et sans `zbus` : l'arbre ajoute seulement `rfd` et `pollster` 1.0 (et `raw-window-handle`, déjà présent).
### Décision
- **Dépendance** : `rfd = "=0.18.0"` (MIT), `default-features = false` + `xdg-portal` + `wayland` ; jamais `gtk3` (LGPL). Windows : dialogues du système. `cargo deny` passe.
- **Où** : `space3d-platform/src/dialog.rs` (seul endroit de code OS). `pick(&PickSpec, parent)` construit `AsyncFileDialog` sur le thread appelant (fenêtre parente, filtres, dossier, nom proposé), l'attend sur un thread `file-dialog` (`pollster`) et renvoie un canal portant une `PickOutcome` : `Picked(path)`, `Cancelled`, `Unavailable`. `rfd` ne distingue pas « fermé » d'« aucun dialogue possible » (tous deux `None`) : une réponse vide en moins de 300 ms vaut `Unavailable`.
- **Interface** : le shell n'ouvre rien lui-même ; `FileRequest::Pick(PickSpec)` → l'appli appelle `dialog::pick` → `Shell::picker_opened(receiver)` / `picker_failed`. Le shell relève le canal à chaque image (comme l'ouverture de projet, ADR-0146) et affiche un **modal** (rien n'est modifiable : l'ouverture ne peut pas écraser des changements faits pendant que le sélecteur est ouvert ; « Annuler » ignore la réponse). Titres et noms de filtres via i18n (FR + EN).
- **Parcours** : Ouvrir et Enregistrer sous vont **directement** au sélecteur (confirmation des modifications non enregistrées avant, inchangée ; extension `.space3d` ajoutée si absente). Importer et Exporter gardent leur fenêtre (unité, axe, sélection seulement) avec un bouton « Parcourir… » qui remplit le champ de chemin. Filtre unique par dialogue : projets `.space3d` ; modèles `.glb`, `.gltf`, `.obj` (`rfd` ne dit pas quel filtre est choisi, l'extension tapée décide du format).
- **Repli** : la fenêtre à champ de chemin reste complète. `SPACE3D_NATIVE_DIALOGS=0` la force (CI, captures) ; `Unavailable` ou échec de lancement du thread l'active pour le reste de la session avec un message.
### Conséquences
- Linux sans portail ni service : un seul essai raté (Ctrl+O ouvre alors la fenêtre de l'appli). Un utilisateur qui ferme le dialogue en moins de 300 ms active ce repli par erreur (rare, sans perte).
- Non vérifié : Windows (dialogues système via `rfd`, CI seulement), Wayland avec fenêtre parente exportée.
- Pas de mémoire du dernier dossier, pas de sélecteur pour l'export d'image ni les LUT (champs de chemin conservés).

## ADR-0161 — Import de modèle hors du thread UI (extra de P2.6, calqué sur l'ADR-0146)
### Contexte
`FileRequest::Import` lisait et analysait le glTF / OBJ sur le thread de l'interface : un gros fichier (jusqu'à `MAX_MODEL_FILE_BYTES`, soudure des sommets, matériaux) figeait la fenêtre sans moyen d'annuler.
### Décision
- **Application** : `import_in_background` (`space3d-app/src/project_file.rs`) lance un thread `import-model` qui exécute `import_model_with` (lecture, analyse, conversion d'unité et d'axe) et envoie le `Result<ImportedModel, ModelIoError>` sur un canal ; `Shell::model_loading(path, receiver)` le reçoit. L'import au démarrage (`SPACE3D_IMPORT_MODEL`) reste synchrone.
- **Shell** (`shell/importing.rs`) : relève du canal à chaque image (`poll_importing`, sans attendre) ; à l'arrivée, `model_imported` ajoute le modèle comme **un seul pas d'annulation** (inchangé) ; échec ou thread mort → `file_failed(Import, …)`. Modal « Importation — Lecture de « nom »… » avec barre animée et « Annuler » / Échap : la réponse tardive est ignorée (le canal n'a plus de récepteur), la scène, l'historique et l'état « modifié » ne bougent pas. Raccourcis bloqués pendant la lecture.
- **Progression** : barre indéterminée (comme l'ouverture de projet) ; les lecteurs ne publient pas d'avancement. **Annulation** : on abandonne le résultat, le thread finit sa lecture en arrière-plan (bornée par les limites de taille déjà en place) ; pas d'interruption coopérative.
- Pas de nouvelle dépendance, pas de changement de format.
### Conséquences
- La scène n'est modifiée qu'au retour : rien à défaire en cas d'annulation. Un second import ou une ouverture ne peuvent pas démarrer pendant l'attente (modal).
- Un import annulé gaspille le calcul du thread jusqu'à sa fin (au plus quelques secondes aux limites actuelles).

## ADR-0162 — Réparation des maillages non manifold importés (extra de P2.6)
### Contexte
Un OBJ / glTF dont les faces ne forment pas une variété (arête partagée par 3 faces, voisines enroulées en sens opposés, sommet « nœud papillon ») était gardé en **polygones séparés** (aucun sommet partagé) : valide, mais plus de sélection d'arêtes ni d'opérateurs utiles, et même un seul défaut défaisait tout le maillage.
### Décision
- **`space3d_mesh::repair_polygons(positions, faces)`** (`space3d-mesh/src/repair.rs`, sans dépendance) : (1) chaque arête à deux faces les joint ; sur une arête à plus de deux faces, la première face et la première enroulée à l'opposé (sinon la deuxième) restent jointes, les autres sont détachées ; (2) parcours en largeur par pièce : les faces jointes sont retournées pour s'accorder (la plus petite face de la pièce garde son sens) ; une jointure impossible (ruban tordu) est abandonnée ; une pièce **fermée** de volume signé négatif est retournée entièrement (« à l'envers ») ; (3) autour de chaque sommet, les coins reliés par une arête jointe gardent un sommet (union-find), les autres groupes en reçoivent une copie. Faces dans le même ordre qu'en entrée (les matériaux par face suivent) ; sommets inutilisés écartés ; résultat indépendant de l'ordre de hachage.
- **`build_mesh`** : `from_polygons` d'abord ; sur refus (hors `TooLarge`), `repair_polygons` ; si elle est refusée à son tour (faces détachées qui retombent sur les mêmes copies d'une arête), **repli inchangé** sur les polygones séparés. `ImportSummary.repaired_meshes` (nouveau) et `split_meshes` (désormais : irréparables) ; un maillage dont seuls des sommets inutilisés ont été retirés ne compte pas comme réparé.
- **Messages** : `import-note-repaired` (« N objet(s) non « manifold » réparé(s). ») et `import-note-split` reformulé (« irréparable(s) ») ; FR + EN.
### Conséquences
- Les trous restent des trous (aucun bouchage) ; une nageoire détachée garde ses propres sommets ; un modèle dont les faces sont toutes enroulées du même côté d'une arête à 3+ faces est réparé au mieux, pas de façon unique.
- Pas de nouvelle dépendance, pas de changement de format de projet.

## ADR-0163 — Instances glTF conservées à l'import (extra de P2.6)
### Contexte
Plusieurs nœuds glTF peuvent référencer le même `mesh` (rangées de sièges, hublots, boulons). L'import en faisait une copie par nœud : mémoire multipliée, un tampon GPU par copie, et un ré-export qui réécrivait la géométrie N fois. Le moteur sait déjà partager : `SharedMesh` est un `Arc` à identité stable, clef des tampons GPU, et l'export glTF dédoublonne par identité.
### Décision
- **`ImportedNode.mesh` devient `Option<Arc<HalfEdgeMesh>>`** : les nœuds qui tiennent le même `Arc` sont des instances. `ImportNodes::new` donne **une seule `SharedMesh`** (`SharedMesh::from_arc`) par `Arc` distinct, y compris entre les arbres d'un même import ; la table garde les `Arc` vivants (une adresse ne peut pas être réutilisée).
- Le lecteur glTF convertit chaque `mesh` une fois et distribue des clones d'`Arc` ; l'OBJ emballe simplement ses maillages. Matériaux (objet et par face) inchangés : ils viennent du `mesh` glTF, donc identiques pour toutes les instances.
- **Modifier une instance** la détache : `SetMesh` installe un nouveau `SharedMesh`, les autres gardent l'ancien ; l'annulation remet le partage.
- `ImportSummary.shared_meshes` (nouveau, déjà compté dans `meshes` / `faces`) et note `import-note-instances` (FR + EN).
### Conséquences
- Mémoire et tampons GPU : un par `mesh` glTF, quel que soit le nombre de nœuds ; l'export les réécrit une fois (aller-retour glTF fermé).
- **Limite** : le fichier projet stocke encore un maillage par nœud (pas de dédoublonnage) ; à la réouverture les instances redeviennent des copies indépendantes. Dédoublonner à l'enregistrement = changement de format (à faire à part).
- Pas de nouvelle dépendance ; `ImportedNode.mesh` change de type (API interne, tests adaptés).

## ADR-0164 — Lumières glTF `KHR_lights_punctual` à l'import et à l'export (extra de P2.6)
### Contexte
Les fichiers glTF d'autres outils portent des lumières ; l'import les ignorait et l'export écrivait les nœuds de lumière comme des groupes vides (position perdue de sens, réglages perdus). La scène connaît trois sortes de lumière (soleil, point, rectangle) ; l'extension en connaît deux, plus les projecteurs.
### Décision
- **Correspondance** : `directional` ⇄ soleil, `point` ⇄ point, `spot` → point (compté « adapté »). Une lumière rectangle s'exporte en `point` (l'extension n'a pas de rectangle). La lumière brille vers `-Z` local dans les deux modèles : la transformation du nœud est reprise telle quelle.
- **Intensités non converties** (ni lux ni candela) : valeur reprise telle quelle puis **bornée** à ce que la scène accepte (30 soleil, 5000 point) ; couleur bornée à 0…1 ; une valeur ramenée dans les bornes compte comme « adaptée » (`ImportSummary.adjusted_lights`). Choix simple et sans perte pour nos propres fichiers ; un fichier en lux physiques (683) arrive donc saturé, la note le dit.
- **`extras.space3d`** sur chaque lumière écrite : `kind`, `size`, `height`. À la relecture ils rétablissent le rectangle, la taille du soleil et le rayon du point : un fichier Space3D fait l'aller-retour **exactement**. Valeurs hors bornes (fichier édité à la main) → aspect habituel du type.
- **Nœud à la fois maillage et lumière** : la lumière devient un enfant groupe « nom light » (dans la scène une lumière est un groupe). `ImportedNode.light` (nouveau) ; une lumière invalide laisse un groupe simple plutôt que de faire échouer l'import.
- Un fichier **sans maillage mais avec des lumières** s'importe et s'exporte (le document n'écrit alors ni `meshes`, ni `accessors`, ni `buffers`, interdits vides par glTF). `ExportSummary.lights`, `ImportSummary.lights`.
- Dépendance : aucune nouvelle ; features `KHR_lights_punctual` et `extras` de la crate `gltf` déjà épinglée (`=1.4.1`).
- Messages : `import-note-lights`, `import-note-lights-adjusted`, `export-note-lights` (FR + EN).
### Conséquences
- Seules les 8 premières lumières de la scène éclairent la Vue 3D (limite existante) : un fichier plus riche en garde davantage dans l'arbre.
- La portée (`range`) et les angles de projecteur sont perdus ; pas de projecteur dans le modèle de lumières.
- Les caméras restent à faire (la scène n'a qu'un objectif global, pas de nœud caméra) : décision à part.

## ADR-0165 — Caméra glTF : un point de vue, pas un nœud (extra de P2.6)
### Contexte
Un fichier glTF peut porter des caméras (perspective ou orthographique) comme nœuds. La scène n'a pas de nœud caméra : la Vue 3D a une caméra d'orbite (cible, distance, yaw, pitch, fov) et la scène un objectif global (`LensParams`). Les animations ne sont pas prévues, donc une caméra glTF se réduit à une pose et un champ de vision.
### Décision
- **Pas de nœud caméra.** La **première caméra en perspective** du fichier (ordre de la scène, parents d'abord) place la caméra de la vue ; les autres, et les orthographiques, sont ignorées et comptées (`ImportSummary.view_camera`, `ignored_cameras`).
- **Pose** : `ImportedCamera { eye, forward, yfov }` en espace monde (matrice du nœud composée avec celles de ses parents, `-Z` local = direction de visée), puis unité et axe vertical du fichier appliqués comme aux racines (`ModelConvention::camera_to_scene` ; un angle n'a pas d'unité). Le roulis est abandonné (la caméra d'orbite n'en a pas), ainsi que `znear` / `zfar`.
- **Vue** : `Camera::look_from(eye, forward, look_at)` (`space3d-render`) : yaw / pitch déduits de la direction (pitch tenu hors des pôles), œil exactement à la position demandée, cible à la profondeur du centre du modèle importé s'il est devant la caméra, sinon à la distance d'orbite courante. Transmis par `ViewportFrame.view_pose` (une seule fois, comme le cadrage) ; **prioritaire** sur `frame_bounds` (E2.6h). Le déplacement de la vue n'est pas annulable (comme tout mouvement de caméra).
- **Objectif** : `ImportNodes::with_yfov` règle la **focale** de `scene.lens` (`LensParams::focal_for_fov_y`, capteur 24 mm, bornée à 10…400 mm) **dans le même pas d'annulation** que l'import ; angle invalide = objectif inchangé.
- Messages : `import-note-camera`, `import-note-cameras-ignored` (FR + EN). Pas de nouvelle dépendance, pas de changement de format de projet.
### Conséquences
- Rien n'est stocké dans le projet : à la réouverture, la vue redevient celle de la session. Plusieurs plans de caméra nommés exigeraient de vrais nœuds caméra (autre ADR).
- Un angle de vue très large (> ~92°) ou très étroit sort des bornes de l'objectif : la focale est ramenée à l'extrémité, le champ de vision de la vue diffère alors de celui du fichier.
- Export d'une caméra (vue actuelle) : à faire à part (case dans le dialogue d'export).

## ADR-0166 — Export de la vue actuelle en caméra glTF (extra de P2.6)
### Contexte
L'import (ADR-0165) place la Vue 3D sur la première caméra perspective d'un fichier. Sens inverse : écrire le point de vue courant pour qu'un autre outil (Blender…) retrouve le cadrage.
### Décision
- **Case « Exporter la vue actuelle comme caméra »** dans le dialogue d'export, **décochée à chaque ouverture** (pas de mémoire entre deux ouvertures). Grisée sans vue dessinée ou si la cible est un `.obj` (pas de caméra en OBJ : ignorée, `ExportSummary.camera = false`).
- **Pose** : `ExportCamera { eye, forward, up, yfov }` en monde de la scène, lue sur `ViewportView` (`yfov = 2·atan(tan_half_fov)`). Nœud racine « Camera » ajouté en dernier, rotation = base `(droite, haut, -visée)` (`-Z` local = visée, `+Y` = haut de l'écran ; le haut est rendu perpendiculaire à la visée, le roulis est donc conservé). Caméra `perspective` sans `aspectRatio` (le lecteur choisit), `znear` fixe de 0,1 m, `zfar` absent (projection infinie, permise par glTF).
- **Convention du fichier** : même unité et même axe vertical que les racines (`ModelConvention::camera_to_file`, inverse exact de `camera_to_scene` ; `znear` suit l'unité). Un aller-retour export → import rend la même pose et le même champ.
- **Une caméra seule n'est pas un export** : une scène sans maillage ni lumière reste refusée (`NothingToExport`). Vue non finie, sans direction, haut le long de la visée ou champ hors de ]0, π[ → `NotFinite` sur « Camera », rien d'écrit.
- API : `export_model_with_camera` / `export_selection_with_camera` (les fonctions `_with` existantes délèguent avec `None`) ; `FileRequest::Export` / `ExportSelection` portent un `Option<ExportCamera>`. Message `export-note-camera` (FR + EN). Aucune dépendance, aucun changement de format de projet.
### Conséquences
- Le champ écrit est celui de la vue (la focale de l'objectif global), sans la bascule de l'objectif ni les bornes de 10…400 mm (voir ADR-0165).
- Une seule caméra ; plusieurs plans nommés exigeraient de vrais nœuds caméra. Le rapport d'aspect de la fenêtre n'est pas écrit.

## ADR-0167 — Dédoublonnage des maillages partagés dans le fichier projet (extra de P2.6)
### Contexte
Depuis ADR-0163, des nœuds peuvent tenir le même `SharedMesh` (instances glTF importées, copies partageant leur maillage). Le fichier projet écrivait pourtant un maillage complet par nœud : fichiers gonflés (boulons, hublots, rangées de sièges) et, à la réouverture, des copies indépendantes — mémoire et tampons GPU multipliés de nouveau.
### Décision
- **Format 29** : la scène gagne une bibliothèque `meshes` (même structure que `mesh` : positions + faces) et un nœud peut porter `mesh_ref` (indice dans cette bibliothèque) **à la place** de `mesh`. Les deux champs sont absents quand ils ne servent pas.
- **Écriture** : un maillage tenu par **au moins deux nœuds** (même identité `SharedMesh`) va dans la bibliothèque, une seule fois, dans l'ordre de première utilisation (sortie stable, aucune itération de table de hachage). Un maillage utilisé une fois reste en ligne : un fichier sans instances est identique à celui du format 28, hors numéro de version.
- **Lecture** : chaque entrée donne **un seul** `SharedMesh` ; tous les nœuds qui la nomment le reçoivent (même identité, même allocation, mêmes tampons GPU). Entrée invalide, indice inconnu, `mesh` et `mesh_ref` ensemble, ou maillage sur un nœud qui n'est pas un maillage → `ProjectError::Invalid`, rien de chargé.
- **Migration 28 → 29 vide** : un fichier 28 est un fichier 29 sans bibliothèque ; il se relit avec des copies indépendantes (aucune fusion de géométries identiques) et se réécrit au format 29. Un fichier 29 n'est pas lisible par une version antérieure (refusé « trop récent »).
- Code dans `project/mesh_doc.rs` (`MeshWriter`, `load_library`, `node_mesh`) ; `project.rs` perd la structure `MeshDoc` et ses deux fonctions.
### Conséquences
- Taille du fichier et mémoire à la réouverture : un maillage par groupe d'instances. Modifier une instance la détache comme avant (`SetMesh`).
- `Scene::eq` compare les maillages par identité : deux scènes rechargées ne sont jamais `==` dès qu'un maillage est édité (comme avant) ; les tests comparent le JSON.
- Deux maillages de géométrie identique mais d'identités distinctes ne sont pas fusionnés (pas de hachage de contenu).
- Pas de nouvelle dépendance.

## ADR-0168 — Raisons de refus d'un fichier modèle : un enum typé (extra de P2.6)
### Contexte
`ModelIoError::Invalid` portait un `message: String` écrit en anglais par nos propres lecteurs (OBJ : « line 3: a vertex needs three numbers » ; glTF : tampon manquant, URI refusée, indice hors bornes…). Le dialogue d'import affichait donc une phrase française entourant une raison anglaise, contrairement aux autres erreurs de fichier (ADR-0152).
### Décision
- `ModelIoError::Invalid { path, problem: ModelProblem }` ; `ModelProblem` (`space3d-io/src/model_problem.rs`, exporté) a une variante par raison : cinq pour l'OBJ (avec le numéro de ligne), onze pour le glTF (lecteur en échec, hiérarchie trop profonde, transformation non finie, indice hors bornes, bloc binaire absent, URI de données non base64 / base64 invalide, URI de tampon invalide / hors du dossier, tampon trop court).
- Les `Display` restent en anglais et **identiques à avant** (journal inchangé). `space3d-ui::strings::model_problems` traduit chaque variante par un `match` exhaustif (clés `error-model-obj-*`, `error-model-gltf-*`, etc., FR + EN) ; `error-model-invalid` prend `$reason` au lieu de `$detail`.
- Seul `ModelProblem::GltfParser(String)` cite tel quel ce que dit la crate `gltf` sur le document (non maîtrisé, comme les codecs d'image) dans une phrase traduite.
### Conséquences
- Plus de raison de refus anglaise écrite par notre code dans un message affiché. Ajouter une raison sans phrase FR/EN ne compile plus.
- Reste cité tel quel : le détail du parseur glTF, les analyseurs de LUT / de graphe, `Corrupt` / `Engine` des booléens, et ce que disent OIDN et le système.
- Aucune dépendance, aucun changement de format.

## ADR-0169 — Formats STL et PLY, import et export (extra de P2.6)
### Contexte
Impression 3D, numérisation et outils de maillage échangent surtout des `.stl` et des `.ply`. Les deux sont des fichiers de géométrie seule : pas de hiérarchie, de matériaux, de lumières ni de caméras.
### Décision
- **Aucune dépendance** : lecteurs et écrivains maison (`stl.rs`, `ply.rs`, `soup.rs` partagé) ; les maillages passent par `build_mesh` (soudure des sommets égaux, réparation non manifold, repli polygones séparés), comme l'OBJ. `ModelFormat::{Stl, Ply}`, `ModelFormat::holds_camera` (le dialogue d'export n'offre la caméra qu'au glTF).
- **STL import** : binaire reconnu par la taille (le fichier couvre au moins les `n` facettes annoncées ; l'en-tête peut commencer par « solid », des octets en trop sont ignorés) sinon ASCII commençant par `solid`. Binaire = un objet nommé d'après le fichier ; ASCII = un objet par `solid`. Normales de facettes ignorées (le sens des faces vient de l'enroulement). Sommets non multiples de trois, nombre illisible, fichier tronqué → `ModelProblem` traduit.
- **PLY import** : ASCII, binaire petit et gros boutiste ; tous les types scalaires ; seuls `x y z` et `vertex_indices` / `vertex_index` (liste de n'importe quelle taille) sont gardés, le reste (couleurs, normales, UV, autres éléments) est lu puis ignoré. Un élément sans propriété est sauté sans boucler ; les nombres annoncés sont bornés (`MAX_IMPORTED_FACES`, sommets) et ne réservent jamais plus que ce que les données contiennent.
- **Export** : tous les maillages visibles (modificateurs compris) fusionnés en un seul, en repère monde (`WorldSoup`), enroulement remis à l'endroit pour une transformation en miroir, unité et axe vertical du dialogue appliqués comme pour les autres formats. **STL binaire** (triangles en éventail, normale unitaire recalculée) ; **PLY binaire petit boutiste** (`float x y z`, faces `list uchar int`, polygones gardés ; une face de plus de 255 sommets est coupée en triangles). Coordonnées en `f32` (limite des deux formats) ; plus de 2 Gio → `ModelLimit::Geometry`.
- Un `.stl` / `.ply` refusé dit pourquoi : onze nouvelles variantes `ModelProblem`, FR + EN.
### Conséquences
- Un export aplatit la scène : plus de hiérarchie ni de noms à la relecture (un objet), `ExportSummary.faces` compte les triangles (STL) ou les faces (PLY), `lights` = 0.
- Matériaux, couleurs de sommets, UV et normales PLY ne sont pas repris. PLY ASCII n'est pas écrit (lecture seule). `.fbx` reste hors périmètre.
- La détection binaire / ASCII du STL ne confond pas les deux : les 4 octets où un fichier ASCII a du texte se lisent comme des centaines de millions de facettes, plus que la taille du fichier (limitée à 512 Mio).

## ADR-0170 — UV par coin stockées dans le maillage (extra de P2.6, tranche 1 des textures d'image)
### Contexte
Le maillage ne stockait pas d'UV : la Vue 3D, le traceur et les exports les recalculaient par projection triplanaire (`triplanar_uv`). Une texture d'image n'a de sens que si elle suit les UV du fichier importé. Le chantier « textures à l'import » est découpé en quatre tranches : **E2.6q** UV stockées (cet ADR), E2.6r bibliothèque d'images + carte de couleur de base dans le matériau (Vue 3D), E2.6s échantillonnage dans le traceur, E2.6t import / export des textures (glTF, `map_Kd`).
### Décision
- `HalfEdgeMesh.corner_uvs: Option<Vec<[f32; 2]>>`, **une UV par demi-arête** (le coin où elle commence), faces l'une après l'autre. Posée par `set_corner_uvs` (refus si le compte diffère ou si une valeur n'est pas finie, maillage inchangé), lue par `corner_uvs` / `corner_uv` / `has_corner_uvs` (`space3d-mesh/src/corner_uv.rs`).
- **Le maillage est immuable et tous les opérateurs le reconstruisent par `from_polygons`, qui démarre sans UV** : une édition de topologie retombe donc sur le triplanaire au lieu d'afficher des coordonnées périmées (limite connue : déplacer un sommet fait aussi perdre les UV importées).
- `FlatMesh.uvs` prend l'UV stockée, sinon la triplanaire : le viewport, le traceur CPU/GPU et les exports la lisent déjà par là, rien d'autre à changer. Le damier de contrôle, la coque et la carte d'émission, qui lisent `uv * uv_scale`, suivent donc les UV importées (échelle 1 = une cellule sur toute l'image).
- **Convention : `v` vers le haut, origine en bas à gauche** (OBJ, Blender, triplanaire). glTF compte `v` depuis le haut de l'image : import `v' = 1 - v`, export `v = 1 - v'` (pour tous les maillages, y compris triplanaires, qui sortent ainsi à l'endroit).
- Import : OBJ `vt` (indices positifs et négatifs, `v/vt/vn`), glTF `TEXCOORD_0` (toute largeur de composante normalisée). Les UV suivent leur coin à travers la soudure, la réparation (`Repaired.flipped` : une face retournée inverse l'ordre de ses UV) et le repli en polygones séparés (`build_mesh_with_uvs`, nouveau `build.rs`). Une référence `vt` inutilisable donne `[0, 0]` ; un fichier sans aucun `vt` / `TEXCOORD_0` n'a pas d'UV ; un glTF dont une primitive seulement en a donne `[0, 0]` aux autres. `ImportSummary.uv_meshes` + note `import-note-uvs` (FR + EN).
- Fichier projet **format 30** : champ optionnel `uvs` (liste à plat en ordre de demi-arête) d'un maillage en ligne ou de la bibliothèque ; absent = pas d'UV ; longueur fausse = fichier refusé. Migration 29 → 30 vide.
### Conséquences
- Un fichier 30 est refusé par une version antérieure. L'OBJ et le glTF exportés écrivent les UV stockées (jusque-là, les triplanaires seules).
- Les opérateurs (extrusion, biseau, booléen, miroir…) ne propagent pas les UV : à faire si les textures doivent survivre à l'édition (hors périmètre de cette tranche). STL / PLY ne portent pas d'UV.
- Une même position avec deux UV (couture) reste deux coins : rien n'est fusionné.

## ADR-0171 — Bibliothèque d'images et carte de couleur de base dans la Vue 3D (extra de P2.6, tranche 2 des textures d'image)
### Contexte
Les UV sont stockées (ADR-0170) ; il manque des images à y poser. Tranches : E2.6q UV (fait), **E2.6r** (cet ADR : bibliothèque d'images dans la scène + carte de couleur de base du matériau, vue dans la Vue 3D), E2.6s échantillonnage dans le traceur CPU / GPU, E2.6t import / export des textures (glTF, `map_Kd`).
### Décision
- **Aucune nouvelle dépendance** : `png` (MIT / Apache, déjà épinglée dans le workspace pour `space3d-io`) s'ajoute à `space3d-core` ; `base64.rs` passe de `space3d-io` à `space3d-core` (`pub mod base64`, `space3d-io` l'importe). Le JPEG n'est pas lu (il demanderait un décodeur : à décider en E2.6t).
- **Modèle** (`space3d-core/src/image_library.rs`, `image_commands.rs`) : `SceneImage` (nom, taille, RGBA 8 bits sRGB, lignes du haut vers le bas, pixels derrière un `Arc<[u8]>` : cloner une scène ne copie pas les images, un moteur reconnaît « même image » par l'identité), `ImageId` jamais réutilisé, `Scene.images` + `next_image`. Bornes : 32 images, côté ≤ 4096, fichier ≤ 64 Mio, nom ≤ 120 caractères. `from_png` accepte tous les types de couleur et profondeurs (16 bits coupés à 8, gris / palette étendus).
- `Material.base_map: Option<ImageId>` (multiplie `base_color`, sémantique glTF `baseColorTexture × baseColorFactor`, alpha ignoré). `AddMaterial` / `SetMaterial` refusent une image absente de la bibliothèque (`ImageNotFound`). Commandes `AddImage` (avec `used_by(matériau)` : l'image et son affectation = **un seul pas d'annulation**, l'ancienne carte revient à l'annulation) et `RemoveImage` (les matériaux qui l'utilisaient perdent leur carte, l'annulation les rétablit).
- **Projet, format 31** : `scene.images` (`id`, `name`, `png` = PNG en base64) + `next_image`, `base_map` optionnel dans un matériau. Lecture : doublons, trop d'images, PNG illisible, matériau vers une image inconnue → refusé. Migration 30 → 31 vide.
- **Vue 3D** (`space3d-render/src/base_maps.rs`) : les images sont les couches d'un `texture_2d_array` `Rgba8UnormSrgb` (groupe 2, liaisons 2 et 3 de `mesh_lit.wgsl`, toujours liées : couche blanche 1 × 1 sans image). Toutes les couches ont le même côté carré (puissance de deux ≥ au plus grand côté, ≤ 2048, réduit pour que le tableau reste sous 256 Mio) : une image est rééchantillonnée (moyenne par aire en réduction, bilinéaire en agrandissement), l'étirement s'annule à l'échantillonnage puisque les UV couvrent 0..1. Mips construits sur le CPU en moyennant en lumière linéaire ; échantillonneur linéaire + trilinéaire + anisotropie 8, adressage répété. Le tableau n'est reconstruit que lorsqu'une image est ajoutée, retirée ou remplacée (comparaison de l'identité des pixels, pas par image). `ViewportRenderer::set_images`, `MaterialParams.base_map: Option<u32>` (couche ; `coat.z = couche + 1`, 0 = rien ; une couche hors tableau se lit comme « aucune »).
- **Échantillonnage** : `st = uv * uv_scale`, puis `(st.x, 1 - st.y)` (UV `v` vers le haut, ligne 0 de l'image en haut ; l'échelle s'applique avant l'inversion, donc l'origine d'une répétition reste en bas à gauche), `textureSampleGrad` avec les dérivées des UV (la branche n'est pas en contrôle de flux uniforme). `uv_scale` règle donc aussi les images (1 = une image par unité d'UV) ; son champ est actif dès qu'une image ou le damier est choisi.
- **Interface** : ligne « Image » du matériau (liste « Aucune image » + bibliothèque, bouton « Ajouter… », taille, « Supprimer l'image »). « Ajouter… » ouvre le sélecteur système (filtre `.png`), à défaut la fenêtre de chemin (`PathMode::Image`) ; le fichier est lu et décodé sur un thread (`shell/image_loading.rs`), puis ajouté et affecté en un pas ; un refus va dans la barre d'état et le journal (`FileFailure::Picture`, FR + EN).
### Conséquences
- Le traceur (CPU / GPU) ignore encore la carte (E2.6s) : un rendu path-tracé montre la couleur de base seule. Les exports glTF / OBJ ne l'écrivent pas encore (E2.6t).
- Un fichier 31 est refusé par une version antérieure. Les images sont dans le projet (un PNG par image en base64, ~+33 %) : pas de fichiers liés, le projet reste autonome.
- Les mips sont moyennés en lumière linéaire, mais le rééchantillonnage au côté de la couche se fait sur les octets sRGB (écart négligeable pour un redimensionnement modéré). Une image très allongée perd de la résolution sur son grand côté (couches carrées).
- Les opérateurs de maillage perdent toujours les UV importées (ADR-0170) : l'image d'un objet importé retombe sur le triplanaire après une édition de topologie.

## ADR-0172 — La carte de couleur de base dans le traceur CPU et GPU (extra de P2.6, tranche 3 des textures d'image)
### Contexte
La Vue 3D montre la carte de couleur de base d'un matériau (ADR-0171) mais un rendu path-tracé l'ignorait : image et rendu final différaient. Cette tranche (E2.6s) apprend aux deux traceurs à la lire, avec la même sémantique que la Vue 3D.
### Décision
- **Aucune dépendance.** `PtScene.images: Vec<ImageData>` (sRGB 8 bits, lignes du haut vers le bas) et `PtMaterial.base_map: Option<u32>` (indice dans cette liste ; hors liste = pas d'image). `uv_scale` règle aussi les images, comme dans la Vue 3D (`st = uv * uv_scale`, `v` vers le haut, ligne 0 de l'image en haut, répétition). `ImageData`, `layer_side` et `resample` passent de `space3d-render` à `space3d-mesh` (`image_layers.rs`) pour que le traceur, qui ne dépend pas de `render` (ARCHITECTURE), partage le dimensionnement et le rééchantillonnage des couches ; `render` les ré-exporte.
- **GPU** (`space3d-pathtracer/src/base_maps.rs`, `pathtrace_layers.wgsl`) : les images sont les couches carrées d'un `texture_2d_array` `Rgba8UnormSrgb` (liaisons 12 et 13 ; huit tampons de stockage déjà pris, une texture n'en compte pas). Une couche blanche 1 × 1 sans image garde la liaison valide. L'entrée de matériau (112 octets) ne grandit pas : la couche + 1 est le flottant 19 (`hull1.w`), l'échelle le 27 (`emap1.w`). `textureSampleLevel` au niveau 0, bilinéaire, avant le damier et la coque, qui voient donc la couleur déjà teintée.
- **Pas de mips dans le traceur.** Un traceur moyenne déjà de nombreux échantillons décalés par pixel : cela filtre une image réduite mieux (et sans flou) qu'une chaîne préfiltrée. Le prix est du bruit à très peu d'échantillons sur une grande image lointaine.
- **CPU** (`cpu/base_map.rs`) : bilinéaire répété sur l'image **à sa taille** (pas de rééchantillonnage carré), décodage sRGB par table, UV interpolées aux coordonnées barycentriques du point touché ; le matériau du chemin est une copie à la couleur teintée. `CpuLimit::SurfaceLayers` ne compte donc pas la carte.
- **Application** : `SceneData.images` (la bibliothèque du projet) ; la couche d'une image est sa place dans la bibliothèque, comme pour la Vue 3D.
### Conséquences
- Un rendu path-tracé montre l'image sur les objets, GPU comme CPU ; un test les compare.
- Seule la couleur de base est lue (pas l'alpha, ni émission / rugosité / normales).
- Le CPU échantillonne l'image telle quelle, le GPU après passage au côté carré : à très forte non-uniformité de forme les deux diffèrent d'un texel.
- Les exports glTF / OBJ ne l'écrivent toujours pas (E2.6t).

## ADR-0173 — Textures de couleur de base dans glTF (extra de P2.6, tranche 4 des textures d'image)
### Contexte
La bibliothèque d'images (ADR-0171) et les deux traceurs (ADR-0172) lisent la carte de couleur de base d'un matériau, mais un fichier glTF ne la transportait pas. Cette tranche (E2.6t) l'importe et l'exporte ; `map_Kd` d'OBJ passe en E2.6u.
### Décision
- **Aucune dépendance, PNG seulement.** Pas de décodeur JPEG : en ajouter un (`zune-jpeg`, MIT / Apache / Zlib, ou équivalent) est une décision à part, à prendre avec l'utilisateur. Une texture JPEG, illisible, manquante, trop grande ou lisant un second jeu d'UV (`texCoord` ≠ 0) est **ignorée** : le matériau garde sa couleur unie, l'import réussit, `ImportSummary.skipped_images` compte les matériaux concernés et la barre d'état le dit.
- **Import** (`gltf_texture.rs`) : `pbrMetallicRoughness.baseColorTexture` → image PNG lue dans une vue de tampon, une URI `data:` ou un fichier voisin (mêmes règles de dossier que les tampons : pas de `..`, de chemin absolu ni de schéma). Chaque image glTF n'est lue qu'une fois même si plusieurs matériaux la partagent. Bornes : `MAX_IMAGES` images et 256 Mio de pixels décodés par import. La crate `gltf` panique (`unwrap`) sur une image en `bufferView` sans `mimeType` : l'appel `Image::source()` est protégé par `catch_unwind` pour que la texture seule soit perdue, pas le modèle.
- **Passage au scène** : `ImportedModel.images` + `base_maps` (par matériau, position dans `images`) ; `ImportNodes::with_images(scene, images, base_maps)` réserve les ids, pose `Material.base_map` et ajoute les images **dans la même étape d'annulation** (l'annulation les retire). Les images au-delà de la place restante (`MAX_IMAGES`) sont laissées de côté, leurs matériaux restent unis, `dropped_images()` les compte et la coque le journalise.
- **Export** : une image de la bibliothèque utilisée par un matériau exporté est écrite **une fois** en PNG dans le tampon binaire (vue sans `target`, alignée sur 4 octets), déclarée dans `images` (`mimeType: image/png`, `bufferView`) et `textures`, et le matériau reçoit `baseColorTexture.index`. Les images que personne n'utilise ne sont pas écrites ; un fichier sans image n'a ni `images` ni `textures` (glTF interdit les tableaux vides). `.gltf` et `.glb` : le PNG est dans le tampon (base64 pour `.gltf`).
- **Hors périmètre** : `sampler` (toujours répété, bilinéaire), `KHR_texture_transform`, alpha, autres cartes (émission, rugosité, normales).
### Conséquences
- Un modèle glTF texturé en PNG arrive avec son image dans le panneau Matériaux, la Vue 3D et les deux traceurs ; l'export puis la relecture rendent les mêmes pixels (alpha compris).
- Beaucoup de modèles réels utilisent du JPEG : ils s'importent sans leur texture tant que le décodeur n'est pas décidé.
- `ExportSummary.images` et deux notes FR/EN (`import-note-images`, `import-note-images-skipped`, `export-note-images`).

## ADR-0174 — `map_Kd` dans OBJ (extra de P2.6, tranche 5 des textures d'image)
### Contexte
Les textures PNG voyagent dans glTF (ADR-0173) ; un `.obj` n'a toujours que des couleurs unies. Dans OBJ, la couleur de base d'une image se dit `map_Kd` dans le `.mtl`, avec un fichier à côté.
### Décision
- **Aucune dépendance, format projet inchangé, PNG seulement** (comme glTF ; le décodeur JPEG reste à décider avec l'utilisateur).
- **Import** (`obj_texture.rs`, `mtl.rs`) : `map_Kd [options] fichier` → image PNG cherchée dans le dossier **du `.mtl` qui l'a écrite**. Les options (`-s`, `-o`, `-t`, `-clamp`, `-bm`…) sont sautées et ignorées (les images se répètent) ; le reste de la ligne est le nom (les espaces sont permis). `\\` est lu comme `/` (fichiers faits sous Windows) ; `./` est ignoré ; un chemin contenant `..` est **refusé** ; un chemin absolu (`C:\Users\…\bois.png`, `/home/…`) retombe sur **son dernier composant** cherché à côté du `.mtl` (cas courant des fichiers déplacés, sans possibilité de sortir du dossier). Seuls les matériaux **utilisés** par un `usemtl` chargent leur image ; une image nommée par plusieurs matériaux est lue une fois (clé : chemin résolu). Bornes : `MAX_IMAGES`, `MAX_IMAGE_FILE`, 256 Mio de pixels, fichier ordinaire seulement. Une image absente, illisible, non PNG ou au-delà des bornes est ignorée : le matériau reste uni et compte dans `skipped_images` (même note qu'en glTF). Une ligne `map_Kd` sans nom n'est pas un échec. Une redéfinition de matériau efface l'ancienne carte. Le nom de l'image est celui du fichier. Les `vt` d'OBJ ont déjà `v` vers le haut (ADR-0170) : aucune conversion.
- **Export** : chaque image utilisée par un matériau écrit est encodée une fois en PNG à côté du `.obj`, sous le nom `<nom du .obj>_<nom de l'image sans extension>.png` (sans espace, unique : `_2`, `_3`…), et le matériau reçoit `map_Kd <fichier>`. Le préfixe du `.obj` évite d'écraser une image sans rapport de l'utilisateur ; les images écrites sont les premières du lot, avant le `.mtl` et le `.obj` (un échec ne laisse pas de référence vers un fichier absent). Aucune image écrite si aucun matériau n'en utilise. `ExportSummary.images` les compte.
- **Hors périmètre** : autres cartes (`map_Ks`, `map_Bump`, `map_d`…), options de `map_Kd`, alpha.
### Conséquences
- Un `.obj` texturé en PNG arrive avec son image ; l'export puis la relecture rendent les mêmes pixels, sous le nom du fichier écrit (`modele_briques.png`) et non l'ancien nom.
- Un `.mtl` qui écrit `Kd 0 0 0` avec une carte (certains outils) donne une image noire : la couleur est multipliée par l'image comme partout dans l'appli.
- Une image d'un modèle sans PNG voisin (JPEG, fichier manquant) laisse le matériau uni avec la note existante.

## ADR-0175 — Mode Easy et mode Avancé (P9.1)
### Contexte
Le cahier des charges demande un « mode Easy » où une scène réussie s'obtient en ≤ 3 clics, puis un affinage en mode Avancé. L'interface actuelle (4 espaces de travail, une dizaine de panneaux) suppose de connaître le chemin vaisseau → planète → étoile → lumière → monde → rendu.
### Décision
- **Trois clics** : (1) un style de vaisseau (Militaire / Cargo / Élégant / Alien = les presets du générateur de vaisseaux), (2) une ambiance (Planète bleue / Géante gazeuse / Monde de glace / Nébuleuse), (3) « Rendre l'image ». Chaque choix **compose la scène entière** : vaisseau, étoile (visible, éclaire), lumière principale côté caméra, planète (sauf Nébuleuse), ciel (`WorldParams` propre à l'ambiance), halo (bloom), et place la caméra de la Vue 3D en trois-quarts. Les valeurs par défaut (Militaire + Planète bleue) font que deux clics suffisent.
- **Un seul pas d'annulation** par choix : nouvelle commande `Batch` (`space3d-core/src/batch.rs`, applique dans l'ordre, défait en sens inverse, annule ce qui a déjà tourné si l'une échoue). `compose` (`space3d-core/src/easy.rs`) renvoie ce `Batch` ; il est headless, déterministe (SplitMix64 sur « variation », jamais de RNG système) et testé sans UI.
- **Rien n'est perdu** : un nouveau choix remplace seulement la scène facile précédente (groupe reconnu à sa structure : un groupe dont le premier enfant est un vaisseau généré) et, au premier choix, le cube de départ *intact* ; les objets de l'utilisateur restent. Tout est annulable.
- **Les objets créés sont ordinaires** : le mode Avancé les édite tel quels (« Affiner en mode Avancé » ouvre l'espace Scène, le vaisseau reste sélectionné). Aucun changement du format projet.
- **Le mode est un réglage** (`Settings.ui_mode`, `easy` / `advanced`, défaut `advanced`, ancien fichier = Avancé) basculé par deux boutons de la barre du haut ; en Facile, la barre cache le menu Ajouter, les espaces de travail et « Réinitialiser la disposition », et le centre affiche l'assistant + la Vue 3D / l'Image (le panneau d'aperçu de rendu existant). Les layouts docking ne sont pas touchés. La Vue 3D n'y surligne ni n'accroche de gizmo (la sélection reste pour l'Avancé).
- **Hors périmètre** (P9.2+) : vignettes, modèles de scène à enregistrer, infobulles d'accueil, look du compositeur appliqué en un clic, réglages de qualité dans l'assistant.
### Conséquences
- Le mode par défaut reste Avancé : un utilisateur existant ne voit aucun changement ; un premier lancement sur Facile reste à décider (P9.3, onboarding).
- La mise en scène est fixée en proportions de la taille du vaisseau (`easy.rs`) ; un style de vaisseau très différent pourrait demander d'autres proportions.
- La Vue 3D du mode Facile garde sa barre d'outils d'édition et sa ligne d'aide (à épurer).

## ADR-0176 — Modèles de scène et galerie à vignettes (P9.2)
### Contexte
Le cahier des charges veut une « bibliothèque à vignettes de presets et modèles ». Le mode Facile (ADR-0175) compose déjà une scène entière depuis deux choix, mais il faut dix secondes de réglage pour retrouver une scène réussie, et rien ne montre à quoi elle ressemblera avant de la construire.
### Décision
- **Un modèle = un choix figé de l'assistant** (`space3d-core/src/templates.rs` : id, vaisseau, ambiance, variation ; 8 modèles). Catalogue de données seulement, sans dépendance ni changement du format projet : la scène est construite par `compose` (ADR-0175), donc déterministe sur tous les systèmes et en **un seul pas d'annulation**. Un modèle est un objet ordinaire pour le mode Avancé.
- **Vignettes** : 320 × 180, **embarquées dans l'exécutable** (`include_bytes!` de `assets/templates/<id>.png`), décodées et envoyées à la carte au premier affichage (`SceneImage::from_png`). Ce sont de vrais rendus **path-traçés** du modèle lui-même, faits par l'appli (`scripts/gen-template-thumbs.sh` : hook dev `SPACE3D_DEV_TEMPLATE`, capture, découpe de la zone d'image). L'export temps réel a été essayé d'abord et écarté : il dessine la grille d'édition. Un test vérifie que chaque modèle a sa vignette (16:9, taille bornée) et ses textes FR/EN.
- **Deux entrées** : une section « Modèles » (2 colonnes) sous l'assistant du mode Facile, et la fenêtre « Fichier → Nouveau depuis un modèle… » (4 colonnes) pour le mode Avancé. Un clic applique le modèle comme un choix de l'assistant : il remplace le cube de départ intact ou le modèle précédent, jamais les objets de l'utilisateur ; en Avancé, un espace Rendu ou Compositeur repasse sur Scène pour que la caméra se place.
- **Correctif de sortie** : une image jamais peinte (quitter, fin d'un export de dev) emportait des envois de textures non appliqués (une vignette chargée dans la même image) et faisait paniquer egui à la sortie ; `app.rs` vide maintenant ces envois avant de la jeter.
### Conséquences
- Changer un modèle, le générateur de vaisseaux, la composition Facile ou le traceur demande de relancer le script (≈ 2 minutes, GPU ou Vulkan logiciel) et de commiter les PNG (≈ 0,9 Mo en tout).
- Hors périmètre (à ajouter à la ROADMAP) : enregistrer ses propres modèles, vignettes pour les styles de vaisseau et les ambiances, modèles qui ne passent pas par l'assistant (ville, station), bibliothèque de matériaux à vignettes.

## ADR-0177 — Fenêtre d'accueil et infobulles de la barre du haut (P9.3)
### Contexte
Le mode Facile (ADR-0175) et les modèles (ADR-0176) existent, mais un premier lancement tombait sur l'interface Avancée sans explication, et la question « Facile ou Avancé au premier lancement ? » était restée ouverte. L'appli compte déjà environ 120 infobulles ; il manquait celles de la barre du haut et des entrées d'import / export.
### Décision
- **Le premier lancement ne choisit pas pour l'utilisateur** : une fenêtre « Bienvenue dans Space3D » présente les deux modes (une phrase chacun), trois conseils (infobulles, annuler, galerie de modèles) et deux boutons, « Commencer en mode Facile » / « … Avancé ». Fermer la fenêtre garde le mode courant (Avancé par défaut, donc un utilisateur qui l'ignore ne voit aucun changement d'interface).
- **Réglage `Settings.onboarded`** (booléen, défaut `false`) : mis à `true` par n'importe quelle réponse. Les fichiers de réglages d'avant P9.3 n'ont pas le champ : leur propriétaire voit l'accueil une fois (il présente les deux modes, c'est voulu), puis plus jamais. Le format du fichier de réglages garde sa version (champ ajouté avec défaut). Aucun changement du format projet.
- **L'accueil est ouvert par `Shell::set_settings`** (donc par l'appli au démarrage, jamais par `Shell::new` : les tests et les captures de dev ne sont pas masqués). Les hooks de dev `SPACE3D_DEV_*` le ferment.
- **Menu « Aide → Bienvenue… »** pour le rouvrir à tout moment ; premier élément d'un menu Aide qui pourra accueillir les raccourcis (P9.4).
- **Infobulles ajoutées** : menus Fichier et Ajouter, Réglages, Réinitialiser la disposition, Importer / Exporter le modèle, Exporter l'image. Textes FR/EN dans `strings/welcome.rs` (clés `welcome-*`, `hint-*`).
### Conséquences
- Pas de visite guidée pas à pas ni de surbrillance des éléments : l'accueil est une fenêtre unique, volontairement courte.
- Les autres boutons sans infobulle ne sont pas recensés automatiquement (pas de test qui les détecte) ; à compléter au fil des phases.
- Un clic réel sur les boutons de l'accueil n'est vérifié que par appels de méthodes (pas d'outil de clic sous Wayland ici).

## ADR-0178 — Palette de commandes et raccourcis configurables (P9.4)
### Contexte
Les raccourcis (Ctrl+Z / Y, Ctrl+N / O / S, Ctrl+1…4) étaient écrits en dur à trois endroits (`shell.rs`, `files.rs`, textes des infobulles) et le cahier des charges demande une palette de commandes et des raccourcis modifiables. Aucune dépendance n'est nécessaire.
### Décision
- **Un registre de commandes** (`space3d-ui/src/commands.rs`) : `Command` (21 : fichier, annuler / rétablir, supprimer, rendu, quatre espaces de travail, mode, disposition, réglages, accueil, palette), id stable (`save-as`), clé de texte `cmd-<id>` (FR + EN), raccourci par défaut. `Shell::run_command` fait la commande et renvoie `false` si elle n'a pas de sens (`command_enabled` : rien à annuler, pas d'espaces de travail en mode Facile…). Menu Fichier, boutons Annuler / Rétablir, infobulles et palette passent par là.
- **Palette** (`shell/palette.rs`) : Ctrl+K (ou le bouton « Commandes… » de la barre du haut), recherche sans casse ni accents (`match_score` : une suite de lettres contiguës bat des lettres éparses, un début de mot bat le milieu, court bat long), ↑ ↓ Entrée Échap, ne liste que les commandes possibles, raccourci affiché à droite.
- **Raccourcis modifiables** (`keymap.rs`, `shell/keymap_ui.rs`) : `Settings.keymap` ne garde que les écarts avec les défauts (`{"save": "Ctrl+W", "undo": ""}`, texte vide = aucun raccourci), donc un nouveau défaut atteint les anciens fichiers. Réglages > « Raccourcis clavier » : clic sur un raccourci, puis la nouvelle combinaison (Échap annule, Retour arrière retire), « Rétablir » par ligne et « Tout rétablir ». **Un raccourci doit contenir Ctrl ou Alt, ou être une touche F1–F12** : les touches nues et Maj+lettre restent à la saisie de texte et aux outils de la Vue 3D. Un raccourci déjà pris est refusé en nommant son propriétaire. Un fichier édité à la main est assaini à la lecture (commande inconnue, texte illisible ou trop lâche : défaut gardé ; deux commandes sur la même touche : la seconde de la liste perd la sienne), donc jamais deux commandes sur une touche.
- **Ordre d'essai** : egui ignore Maj et Alt en trop (Ctrl+Z accepterait Ctrl+Maj+Z), les raccourcis ayant le plus de modificateurs sont donc essayés d'abord. Rétablir répond aussi à Ctrl+Maj+Z tant que ces touches ne sont à personne d'autre. Ctrl+Z / Y / N / O / S sont ignorés pendant la saisie dans un champ texte ; les espaces de travail, la palette et le rendu (F12) restent actifs. Rien ne se déclenche pendant un dialogue de fichier, la palette ou le choix d'un raccourci.
- **Nouveaux défauts** : Ctrl+K palette, F12 rendu (à la Blender), Ctrl+virgule réglages.
### Conséquences
- Les touches de la Vue 3D (W / E / R, 1–4, Suppr, E / I / B, Maj+E) restent fixes et ne sont pas dans le registre : elles agissent sur l'état de la vue sous le pointeur (à traiter dans une phase à part).
- Le garde « champ texte » de `handle_shortcuts` n'est pas couvert par un test (focaliser un champ en test egui n'est pas simple).
- Un `Keymap` est dans `Settings` : le format du fichier de réglages gagne un champ optionnel (même version, ancien fichier = défauts).

## ADR-0179 — Passe de performance : mesure, culling des objets, mémoire (P9.5)
### Contexte
Le moteur temps réel avait déjà l'instanciation avec LOD à trois niveaux (maillages, boîte englobante, rien) et le culling par frustum des instances (P3.7), et libérait les maillages orphelins (`retain_meshes`). Mais rien ne mesurait une frame, les objets simples (hors instances) étaient tous dessinés même hors champ, et les tampons d'instances et d'objets ne faisaient que grandir : une ville supprimée gardait ses mégaoctets jusqu'à la fin de la session. Aucune dépendance, format projet inchangé.
### Décision
- **Mesurer** : `ViewportRenderer::frame_stats()` renvoie un `FrameStats` (`space3d-render/src/perf.rs`) : temps CPU total et de préparation des instances, appels de dessin et triangles de la passe principale (comptés par `ScenePass::encode`, pas estimés), objets dessinés / écartés, mémoire GPU des maillages (boîtes englobantes comprises) et des tampons par frame. Ce sont des **temps CPU** : le GPU travaille encore après `submit`. Pas de requêtes d'horodatage GPU (il faudrait demander la fonctionnalité à la création du périphérique, dans `space3d-platform`) : noté en ROADMAP.
- **Afficher** : commande « Afficher / masquer les performances » (palette, id `performance`, sans raccourci par défaut) et réglage `Settings.show_perf` (champ optionnel). Surimpression en haut à droite de la Vue 3D, sous les boutons d'outils (`space3d-ui/src/viewport/perf.rs`, `PerfReport` copié par l'application : l'UI ne touche pas au moteur). Elle ne coûte rien quand elle est masquée. Hook dev `SPACE3D_DEV_PERF=1`.
- **Culling des objets simples** (`perf::visible`) : un objet dont la sphère englobante est entièrement hors du frustum, ou qui couvre moins d'un demi-pixel, n'est pas dessiné dans la passe principale (beauté et passes de données). Jamais écartés : planètes et étoiles (impostors, sans bornes utiles), objets sélectionnés (le contour doit rester). Les ombres, halos, éclipses et atmosphères continuent de voir tous les objets : un objet hors champ peut les projeter dans l'image.
- **Mémoire** : `ShrinkGuard` rétrécit le tampon d'instances et celui des blocs d'objets (puissance de deux au-dessus du besoin, jamais sous le plancher de départ) quand ils restent au moins quatre fois trop grands pendant 5 s. Le délai évite de réallouer à chaque aller-retour d'une scène qui oscille.
### Mesures (RADV, build dev optimisé)
Préparation des instances (culling + LOD + tassement) : environ 6 ns par instance, soit **1,2 ms pour 100 000** et **6 ms pour 1 000 000**. Le coût CPU de la ville n'est donc pas dans `prepare` : un parallélisme (rayon) n'apporterait rien d'utile aujourd'hui et n'a pas été ajouté. Les écarts du total (1 à 30 ms) viennent de `submit` / `write_buffer`, qui attendent le GPU quand la frame précédente n'est pas finie (très net sous llvmpipe).
### Conséquences
- Les objets plus petits qu'un demi-pixel disparaissent de l'ID pass : ils ne sont pas sélectionnables dans cet état de caméra (ils le restent par l'Outliner).
- Après une grosse scène supprimée, la mémoire n'est rendue qu'au rendu suivant les 5 s (la Vue 3D ne se redessine pas à vide).
- Les cibles de rendu (textures) ne sont pas dans `mesh_bytes` / `buffer_bytes`.

## ADR-0180 — Bases d'accessibilité : contraste, taille du texte, AccessKit (P9.6)
### Contexte
Rien ne permettait de lire l'interface autrement qu'à la taille de conception, aucun test ne vérifiait les contrastes, et l'application n'exposait rien à un lecteur d'écran. egui sait produire l'arbre d'accessibilité (AccessKit) ; seul l'adaptateur de la fenêtre manquait.
### Décision
- **Dépendance** : feature `accesskit` de `egui-winit` (déjà épinglé en 0.36.0) → `accesskit_winit 0.32` (Apache-2.0), qui tire `accesskit_unix` / `atspi` / `zbus 5` sous Linux et UI Automation sous Windows. Licences : `cargo deny` OK (permissives). Trois avis « unmaintained » (`zbus_names`, `zvariant`, `zvariant_derive`, fusionnés dans zbus 6) sont ignorés dans `deny.toml` avec leur raison ; ce ne sont pas des failles. À revoir à la prochaine montée d'egui.
- **AccessKit** (`space3d-app/src/access.rs`) : la boucle winit porte un `AppEvent` (événements de l'adaptateur) ; l'adaptateur est créé fenêtre cachée puis la fenêtre est montrée **avant** la création de la surface GPU (une fenêtre Wayland cachée ne reçoit pas de demande de redessin). L'arbre n'est construit qu'une fois qu'un lecteur d'écran le demande (`enable_accesskit`), donc sans coût sinon.
- **Contraste** : `appearance::contrast_ratio` (WCAG 2) et des tests qui exigent ≥ 4,5 : 1 (AA) pour tous les textes (principal, secondaire, accent, erreur, avertissement) sur les quatre surfaces. Deux couleurs ont été éclaircies (`TEXT_DIM` 8a91a0 → 959cab, `ACCENT` 5b8cff → 6b97ff : sur la surface survolée elles étaient à 4,24).
- **Réglages** (`Settings.appearance`, champ optionnel) : `text_scale` (80–200 %, par pas de 5) et `high_contrast`. `Appearance` est appliquée par `Shell::sync_appearance` dès qu'elle change (aussi au démarrage). La taille agit sur tous les styles de texte, sur la hauteur minimale des widgets et sur les tailles écrites en dur (`theme::scaled`, 19 sites). **Contraste élevé** : texte blanc pur, texte secondaire ≥ 7 : 1, bordures de widgets ≥ 3 : 1, anneau de focus de 2 px ; `theme::text_dim()` / `text()` remplacent les constantes `TEXT_DIM` / `TEXT` dans le code d'affichage.
- **Mise en page** : au-delà de 120 % la barre du haut passe sur deux lignes (annuler / rétablir / réinitialiser sous les espaces de travail) et la première ligne peut passer à la ligne.
- **Nom accessible** : les boutons image de la galerie de modèles n'avaient aucun nom ; ils reçoivent le nom du modèle (`alt_text`). Un test parcourt l'arbre AccessKit (Facile et Avancé, FR et EN, avec les fenêtres ouvertes) et exige que chaque bouton ait un nom.
### Conséquences
- Le look est un état de processus (deux atomiques) : une seule fenêtre, pas de contexte à faire passer dans chaque aide de dessin. Les tests qui changent la taille ne doivent donc lire que le style du contexte egui, pas `theme::scaled`.
- Les couleurs d'état (erreur, avertissement, accent) restent au niveau AA en contraste élevé, pas AAA.
- Les panneaux du dock gardent leur largeur : à 150–200 % le panneau Propriétés se rogne (il se redimensionne à la main).
- Non vérifié avec un vrai lecteur d'écran (Orca / NVDA) : l'arbre est testé, pas la lecture.

## ADR-0181 — La grille d'édition n'est jamais dans une image exportée (E9.2a)
### Contexte
L'export d'image temps réel (Fichier → Exporter l'image, rendu par tuiles) passait par le même chemin de dessin que la Vue 3D : la grille d'édition y apparaissait. Rencontré en essayant d'en tirer les vignettes des modèles (ADR-0176) ; ce sera aussi le cas des vignettes des modèles de l'utilisateur.
### Décision
- `ViewportRenderer` a un drapeau `grid` (vrai par défaut, `set_grid` pour la Vue 3D). La grille est dessinée à quatre endroits selon les effets actifs (passe principale, avant la résolution TAA, après le flou de profondeur de champ, après un effet plein écran) : les quatre le consultent.
- `step_export` le coupe le temps de dessiner une tuile et le **rétablit ensuite** : la Vue 3D garde sa grille et aucun appelant n'a à y penser. L'export ne copie pas ce drapeau avec ses autres réglages parce que ce n'est pas un réglage de la scène.
### Conséquences
- Pas de changement de format, de dépendance ni d'interface. Un export temps réel est maintenant utilisable pour une vignette (sans le path tracer).
- Pas de réglage « grille » dans l'interface pour l'instant (`set_grid` n'est appelé par personne hors tests).

## ADR-0182 — Modèles de l'utilisateur (E9.2b)
### Contexte
La galerie (ADR-0176) n'offre que 8 modèles figés. L'utilisateur qui a mis une scène en place ne peut pas la remettre à disposition d'un clic, ni la retrouver avec une vignette.
### Décision
- **Un modèle de l'utilisateur est un fichier projet** `<config>/templates/<nom>.space3d` + une vignette `<nom>.png` (320 × 180) à côté. Aucun nouveau format, aucune dépendance : la scène entière est enregistrée par `save_project`, relue par `load_project_deferred`. `space3d_core::template_stem` donne le nom de fichier (mêmes règles partout : `/ \ : * ? " < > |` et caractères de contrôle → `-`, blancs et tirets fusionnés, ni point ni espace aux bouts, 60 caractères, noms réservés de Windows suivis d'un `_`) ; le nom affiché est ce nom de fichier.
- **La vignette est l'export d'image temps réel** (E9.2a, sans grille), demandé par la file d'export existante après l'écriture du projet : pas de second chemin de rendu. Comme la caméra vient de la Vue 3D, l'espace Rendu / Composition repasse sur Scène. Un échec ou une annulation de la vignette laisse le modèle, sans vignette (message dit).
- **Le shell ne touche toujours pas le disque** : quatre requêtes `FileRequest` (`SaveTemplate`, `OpenTemplate`, `DeleteTemplate`, `ListTemplates`) ; l'appli (`space3d-app/src/user_templates.rs`) liste le dossier (tri sans casse, vignette facultative) et répond par `Shell::set_user_templates`. Le dossier est donné par `set_user_templates_dir` (`None` = fonction éteinte). La suppression n'efface qu'un fichier projet directement dans ce dossier, avec sa vignette.
- **Ouvrir un modèle remplace la scène, comme « Nouveau »** : confirmation s'il y a des changements non enregistrés (`Guarded::UserTemplate`), puis lecture hors du fil (fenêtre annulable de l'ouverture) ; le projet reste **sans titre** et propre (`Opening.template`), donc Ctrl+S ne réécrit jamais le modèle. À la différence des modèles intégrés, il ne se superpose pas aux objets de l'utilisateur.
- **Interface** : section « Mes modèles » sous les modèles intégrés, dans la galerie d'Avancé et dans l'assistant Facile (mêmes cellules, `draw_cells`) ; bouton « Enregistrer la scène comme modèle… » et entrée « Fichier → Enregistrer comme modèle… ». Un nom déjà pris est remplacé (la fenêtre le dit et le bouton devient « Remplacer »). Suppression par clic droit → question de confirmation. Textes FR/EN.
### Conséquences
- Le dossier est dans la configuration (`~/.config/space3d/templates`, `%APPDATA%\Space3D\templates`) : il suit `SPACE3D_CONFIG_DIR`. Un projet de très grande taille donne un modèle aussi gros (pas de limite).
- La suppression au clic droit n'est pas accessible au clavier (à reprendre avec l'audit d'accessibilité) ; pas de renommage (enregistrer sous un autre nom, supprimer l'ancien).
- Pas de commande de palette « Enregistrer comme modèle » ; pas de modèles de ville / station, ni de vignettes pour styles, ambiances et matériaux (reste de l'extra de P9.2).

## ADR-0183 — Vignettes des choix de l'assistant Facile (E9.2c)
### Contexte
L'assistant Facile choisit un style de vaisseau et une ambiance avec des boutons de texte : il faut cliquer pour savoir à quoi ressemble « Alien » ou « Monde de glace ». La galerie de modèles (ADR-0176) a déjà des vignettes.
### Décision
- **8 vignettes** 320 × 180 dans `assets/easy/{ship,ambience}-<id>.png`, embarquées (`include_bytes!`), décodées au premier affichage. Ce sont de vrais rendus path-traçés de l'appli, rognés comme ceux des modèles : `scripts/gen-easy-thumbs.sh` (≈ 30 s). Les styles de vaisseau sont montrés devant la nébuleuse (pas de planète qui concurrence la coque), les ambiances avec le vaisseau par défaut (militaire).
- **Mêmes cellules que la galerie** (`draw_cells`), qui gagnent un drapeau `selected` : le choix courant est dessiné enfoncé. Une grille à 2 colonnes remplace les deux rangées de boutons ; le nom reste sous l'image (et sert de texte alternatif au lecteur d'écran). Le chargement de texture est factorisé (`upload_thumbnail`).
- **Matériaux : non fait ici.** Les 36 presets sont dans un menu, pas dans l'assistant, et leur vignette est un rendu d'échantillon (sphère sur fond neutre), pas une scène Facile : autre chaîne de rendu, donc ligne distincte de la feuille de route.
### Conséquences
- Une vignette ne se met pas à jour toute seule (relancer le script après un changement du générateur, de la composition ou du traceur). Un test vérifie que chaque choix a une image 16:9 qui se décode et que deux choix n'ont pas la même image.
- Ajouter un style ou une ambiance sans vignette fait échouer le test (la clé `ship-<id>` / `ambience-<id>` manque) ; en production, le bouton retombe sur le nom en texte.

## ADR-0184 — Vignettes des préréglages de matériaux (E9.2d)
### Contexte
Le menu « Matériau → Préréglages » (35 looks en 6 catégories) n'a que des noms : « Hull battle-damaged » ou « Lacquer blue » ne disent rien sans essai.
### Décision
- **Une vignette carrée 128 × 128 par préréglage** dans `assets/materials/<id>.png` (≈ 13 Ko, 450 Ko en tout), embarquée et décodée au premier affichage. Le menu de chaque catégorie est une grille de 4 colonnes de vignettes 64 pt avec le nom dessous (et en info-bulle / texte alternatif).
- **Rendu d'échantillon** : `space3d_core::material_sample` construit, comme `compose` pour l'assistant, un lot annulable en un pas : une sphère portant le préréglage, un soleil, deux lumières de surface (grande à gauche que les métaux reflètent, contre-jour froid) et un ciel clair neutre (sans étoiles ni teinte, pour ne pas colorer les échantillons). Déterministe. Le script `scripts/gen-material-thumbs.sh` (≈ 3 min, tous les préréglages ou ceux passés en argument) rend chaque échantillon par le vrai path tracer de l'appli (hook `SPACE3D_DEV_MATERIAL=<id>`, mode Facile pour le même cadrage que les autres vignettes) et rogne le carré central.
- **Code partagé** : le chargement d'une vignette (`crate::thumbnail::{bytes, upload}`) sort de la galerie de modèles pour servir aux trois usages (modèles, assistant, préréglages). `properties/preset_thumbs.rs` tient la liste, le cache et la grille ; les repères de test `preset-<id>` sont conservés.
- **Outil de dev** : `SPACE3D_SCREENSHOT_DELAY=<secondes>` retarde la capture (pour des clics scriptés avant).
### Conséquences
- Une vignette ne se met pas à jour toute seule ; un test vérifie que chaque préréglage a une image carrée qui se décode, légère, et que deux préréglages n'ont pas la même image. Ajouter un préréglage sans vignette fait échouer ce test ; en production le bouton retombe sur le nom en texte.
- Sur une sphère, les préréglages de coque (plaques) montrent un joint en croix aux pôles ; le chrome, qui ne reflète que le ciel et les lumières, reste sombre. Les noms longs sont tronqués (info-bulle).
- Reste de l'extra de P9.2 : modèles hors assistant (ville, station).

## ADR-0185 — Modèles de ville hors de l'assistant Facile (E9.2e)
### Contexte
Les 8 modèles de la galerie (ADR-0176) sont tous « un vaisseau devant un monde » : un choix de l'assistant Facile. Le reste de l'extra de P9.2 demandait des modèles hors de ce moule (ville, station). La station n'a pas encore de générateur (autre extra, issu de P4.7) : décision prise avec l'utilisateur de faire les villes d'abord.
### Décision
- **Un modèle sait ce qu'il construit** : `Template.scene` est un `TemplateScene` (`Ship(EasyChoice)` ou `City(CityChoice)`) ; le champ `choice` disparaît. La galerie, les vignettes, les textes (`template-<id>`, `template-<id>-hint`) et le script de vignettes restent les mêmes pour les deux sortes.
- **`space3d_core::compose_city`** (`city_scene.rs`) fait pour une ville ce que `compose` fait pour un vaisseau : un `Batch` (un seul pas d'annulation, déterministe, headless) qui remplace ce qu'on lui dit de remplacer, ajoute un groupe contenant la ville (générateur `city`, premier enfant), un vaisseau en vol stationnaire (préréglage du générateur de vaisseaux), l'étoile, la lumière principale, une planète éventuelle, le ciel et le bloom, et renvoie la caméra. 4 styles (`CityStyle`) : crépuscule, nuit néon, avant-poste, ciel de géante gazeuse ; chacun est une table de nombres (`Look`), pas de code propre. `EasyNames` gagne `city`.
- **Caméra au cœur de la ville**, pas au-dessus d'un îlot : vue de loin, la ville flotte dans le vide sans horizon et sans vaisseau lisible. L'œil est placé au sud, à une hauteur propre au style (fraction du plus haut immeuble), le vaisseau à quatre longueurs devant lui, un peu à gauche et plus haut.
- **Assistant Facile** : `EasyState.city` retient le style du dernier modèle de ville. « Nouvelle variation » varie alors la ville ; choisir un vaisseau ou une ambiance revient aux scènes de l'assistant (qui remplacent la ville). Les choix de vaisseau et d'ambiance précédents sont conservés.
- **Correctif de la Vue 3D** (`space3d-app/src/viewport.rs`) : une ville est construite hors du fil, et à son arrivée la Vue 3D recentrait la caméra sur elle (distance 1,5 × sa taille), écrasant le point de vue demandé par le modèle. Le point de vue demandé est maintenant retenu (`held_pose`) tant qu'une ville ou un champ est en construction, et rejoué à l'arrivée ; tout geste de caméra l'abandonne. Sans cela, ni la vignette ni l'utilisateur ne voient la caméra du modèle.
- **Correctif du hook de dev** (`app.rs`) : avec `SPACE3D_DEV_RENDER`, la capture partait avant le rendu quand une ville retardait la séquence (`dev_frames` restait à 0). Elle attend maintenant que le rendu ait été lancé.
### Conséquences
- Les vignettes des modèles de ville sont des rendus path-traçés de ≈ 40 s chacun (`scripts/gen-template-thumbs.sh <id>` n'en refait qu'un) ; elles ne se mettent pas à jour toutes seules.
- Une ville entière est un modèle de scène : le rendu est plus long que celui d'un vaisseau, et les modèles de ville utilisent 9 à 22 blocs seulement (le plafond de la ville est 512).
- Stations : toujours à faire, avec leur générateur (extra de P4.7) ; elles s'ajouteront comme un 3ᵉ `TemplateScene`.

## ADR-0186 — Générateur de stations spatiales (extra de P4.7)
### Contexte
Le kit spatial de `MASTER_PROMPT.md` listait des stations et des débris, laissés de côté à la fin du Step 4 (catalogue ≈ 22 assets). Les stations bloquaient aussi les modèles de scène « station » de l'extra de P9.2 (ADR-0185).
### Décision
- **Un générateur `station`** dans `space3d-gen` (`station.rs` : schéma et `Generate` ; `station_kinds.rs` : les trois dispositions ; `station_parts.rs` : cylindres d'axe quelconque, dalles orientées, ports d'amarrage, paires de panneaux solaires). Aucune dépendance ajoutée, aucun changement du format projet : une station est une recette comme le vaisseau ou le robot (menu Ajouter / Générateurs, panneau de paramètres construit depuis le schéma, textes FR/EN `gen-station-*`).
- **Trois types** : `wheel` (moyeu à ports et mât à balise, rayons, anneau d'habitation avec modules et fenêtres, panneaux), `spine` (ossature le long de X, modules cylindriques alternés de chaque côté avec port, grands panneaux verticaux aux extrémités, radiateurs, feux rouge à gauche / vert à droite), `hub` (noyau cylindrique avec flèche et balise, anneaux de fenêtres, bras radiaux terminés par un module d'amarrage, modules d'habitation répartis sur les bras, panneaux).
- **Paramètres** : `kind`, `size` (20 – 2000, diamètre ou longueur ; rien ne dépasse `±size/2` à l'horizontale), `modules` (0 – 16), `arms` (3 – 8 : rayons / bras), `panels`, `details`, `lights`. La graine fait varier tailles et espacements des modules. Centrée sur l'origine, axe de rotation Y (pas de « sol » : un objet de l'espace).
- **Réutilisation** : les pièces de `robot_parts` (tige, bloc, anneau de directions) servent aussi ici ; les étiquettes `Surface` existantes suffisent (coque, garniture, fenêtres, lueur des ports, balise, feux de position), donc les matériaux sont déjà fournis par l'éditeur.
### Conséquences
- Pas de présets de style pour les stations ni de rotation animée (non prévus). Les **débris** (autre moitié de l'extra) et les **modèles de scène « station »** restent à faire.
- Maillage grossier (16 côtés par cylindre) : une station pèse quelques centaines de faces, sans instanciation.

## ADR-0187 — Générateur de débris spatiaux (extra de P4.7)
### Contexte
Seconde moitié de l'extra de P4.7 (liste du kit de `MASTER_PROMPT.md`) : après les stations (ADR-0186), il manquait les débris.
### Décision
- **Un générateur `debris`** dans `space3d-gen` (`debris.rs` : schéma et `Generate` ; `debris_kinds.rs` : les trois types ; `debris_parts.rs` : orientation aléatoire, boîte tournée, fragment). Aucune dépendance, aucun changement du format projet : une recette comme la station (menu Ajouter / Générateurs, panneau construit depuis le schéma, textes FR/EN `gen-debris-*`).
- **Trois types** : `scrap` (nuage de plaques, tiges, réservoirs et blocs en rotation libre ; les dégâts l'étalent), `wreck` (épave : cockpit intact avec fenêtres, moteur à tuyère, nervures et longerons que les dégâts cassent, plaques de coque arrachées, fragments alentour), `satellite` (satellite mort : corps, un panneau intact et un autre plié et raccourci, antenne à balise, parabole désaxée, réservoirs, fragments).
- **Paramètres** : `kind`, `size` (1 – 2000, étendue totale : rien ne dépasse `±size/2` **sur les trois axes**), `pieces` (0 – 80 fragments ; la ferraille en a toujours au moins un), `damage` (0 – 1), `lights` (feux de secours rouges `Port` sur certains fragments et le cockpit, balise `Beacon` du satellite, tuyère `Glow` de l'épave). Mêmes étiquettes `Surface` que les stations : matériaux déjà fournis.
- **Déterminisme** : chaque fragment tire dans son propre sous-flux (`fork("shard", i)`), donc ajouter un fragment ne bouge pas les autres ; un point dans la boule utilise `sqrt` (exact en IEEE), pas `cbrt`.
### Conséquences
- Maillage grossier, pièces qui se chevauchent (coques séparées d'un même objet). Pas de présets de style ni de dérive animée.
- Reste du supplément : **modèles de scène « station »** (et pourquoi pas « épave »).


## ADR-0188 — Modèles de scène « station » (extra de P9.2)
### Contexte
Dernier point de l'extra de P9.2 : les générateurs `station` (ADR-0186) et `debris` (ADR-0187) existent, mais la galerie de modèles ne montrait que des vaisseaux (ADR-0181 à 0185) et des villes.
### Décision
- **3ᵉ variante `TemplateScene::Station(StationChoice)`** et `compose_station` (`space3d-core/src/station_scene.rs`), construit comme `compose_city` : un seul `Batch` (un pas d'annulation), déterministe, tout est un nœud ordinaire (structure = générateur `station` ou `debris`, vaisseau, étoile, lumière, planète éventuelle, ciel, bloom). La structure est à l'origine ; la caméra est sur un cercle autour d'elle (vue trois-quarts) et le vaisseau flotte entre les deux, à gauche de la ligne de visée.
- **4 modèles** (`StationStyle`) : `orbital-wheel` (roue sur monde bleu, yacht), `gas-giant-truss` (ossature devant une géante gazeuse, cargo), `nebula-hub` (noyau dans une nébuleuse, canonnière, sans planète), `derelict` (épave `debris` sur monde de glace, vaisseau alien). Vignettes path-traçées `assets/templates/*.png` (`scripts/gen-template-thumbs.sh`, reconnaît désormais `station(`), textes FR/EN.
- `EasyNames` gagne `station` et `debris` (nom des nœuds). Assistant Facile : `EasyState.station` ; « Nouvelle variation » varie la station après un modèle de station ; choisir un vaisseau / une ambiance revient aux scènes de l'assistant ; `easy_replaced` reconnaît aussi `station` et `debris`.
- Aucune dépendance, format projet inchangé.
### Conséquences
- Les vaisseaux sont petits sur les vignettes (la caméra cadre la structure) ; les vignettes ne se mettent pas à jour toutes seules.
- Clôt l'extra de P9.2.


## ADR-0189 — Visite guidée avec surbrillance (extra de P9.3)
### Contexte
L'accueil (ADR-0177) dit ce que sont les deux modes mais ne montre pas où est chaque chose. Le reste de l'extra de P9.3 : visite guidée avec surbrillance des éléments.
### Décision
- **`shell/tour.rs`** : un voile sombre sur la fenêtre, un trou autour de l'élément expliqué (cadre accent) et une carte (titre, texte, « Étape n sur N », Passer / Précédent / Suivant ou Terminer). **10 étapes en Avancé** (Fichier, Ajouter, espaces de travail, hiérarchie, Vue 3D, propriétés, annuler / rétablir, palette, Facile / Avancé, Aide), **6 en Facile** (assistant, Vue 3D, mode, historique, palette, Aide).
- **Les éléments sont repérés par le dessin lui-même** : le shell note (`Tour::note`) le rectangle de chaque élément à chaque image, la visite les retrouve en fin d'image. Pas de coordonnées en dur : la visite suit le redimensionnement, la taille du texte, la langue. Un élément absent (panneau fermé) donne une carte centrée sans surbrillance, jamais une erreur.
- **Placement de la carte** (`card_position`, fonction pure testée) : sous l'élément, sinon au-dessus, sinon à côté, sinon dedans (élément plein écran) ; toujours dans la fenêtre.
- **Pendant la visite** : le voile prend les clics, les raccourcis clavier dorment (`handle_shortcuts` n'est pas appelé), Échap quitte, → / Entrée suivant, ← précédent. En Avancé, le démarrage passe à l'espace « Modélisation » (celui qui a les panneaux cités). Changer de mode en cours de route termine la visite si l'étape n'existe plus.
- **Accès** : menu Aide > « Visite guidée », bouton dans l'accueil (qui se ferme et mémorise la réponse). Textes FR/EN par clé `tour-<étape>-title|body`. Hook de dev `SPACE3D_DEV_TOUR=<n>`.
- Aucune dépendance, format projet inchangé, rien n'est mémorisé de plus (la visite ne se lance jamais toute seule).
### Conséquences
- Le voile n'est pas un vrai « tutoriel interactif » : on ne demande pas à l'utilisateur de cliquer sur l'élément. Les cibles sont des rectangles : les éléments de menus ouverts ne sont pas montrables.
- Reste de l'extra de P9.3 : recenser les boutons sans infobulle (test), sélecteur de langue dans l'accueil.

## ADR-0190 — Recensement des boutons sans infobulle, par test (extra de P9.3)
### Contexte
Les infobulles (P9.3) sont ajoutées à la main, bouton par bouton ; rien n'empêchait un nouveau bouton d'icône sans explication, ni de savoir combien en manquent. Le reste de l'extra de P9.3 : recenser les boutons sans infobulle, par un test.
### Décision
- **`shell/tooltip_tests.rs`** (test seul, aucun code de production sauf un correctif) : on dessine le vrai shell (4 espaces de travail × 2 modes, un nœud de chaque type sélectionné dont tous les générateurs, 7 boîtes de dialogue), on lit tous les boutons / cases à cocher dans l'arbre d'accessibilité d'egui, on **survole chacun à la souris** (délai d'infobulle ramené à 0) et on lit `Response::is_tooltip_open`. Plus fiable qu'une lecture du code source : une infobulle posée seulement quand le bouton est actif, ou jamais atteinte, se voit. Un bouton que la souris ne peut pas atteindre (sous une fenêtre) est ignoré, pas compté contre le code.
- **Règle dure** : tout contrôle **sans libellé** (icône, case seule) a une infobulle. Elle a trouvé un vrai trou : la case des paramètres booléens des générateurs (corrigé : infobulle = nom du paramètre).
- **Règle de cliquet** : un bouton avec libellé sans infobulle doit figurer dans `NO_TOOLTIP_YET` (27 libellés anglais). La liste est exacte dans les deux sens : un nouveau bouton sans infobulle fait échouer le test, et un bouton listé qui a reçu son infobulle aussi (il faut le retirer) ; elle ne peut que rétrécir.
- **Non comptés** : les choix parmi des options (onglets, styles : le libellé est le choix), les en-têtes de sections repliables, les noms des nœuds dans la hiérarchie, le bouton de fermeture propre aux fenêtres egui, la palette de commandes. Pas de dépendance ; `Id::from_high_entropy_bits` (`unsafe` par contrat d'egui, pas pour la mémoire) sert à retrouver la réponse d'un nœud d'accessibilité.
### Conséquences
- Les 27 boutons de la liste sont de la dette connue, pas un jugement : « Annuler » / « Rétablir » n'ont d'infobulle que si le bouton est actif, « Appliquer », « Supprimer », « Lancer le rendu » mériteraient la leur. À traiter par lots, chaque retrait de la liste étant vérifié par le test.
- Les menus fermés ne sont pas ouverts par le test (leurs éléments ne sont donc pas recensés) ; le choix des états est une liste dans le test, à compléter si un nouveau panneau apparaît.
- Reste de l'extra de P9.3 : sélecteur de langue dans l'accueil.

## ADR-0191 — Sélecteur de langue dans l'accueil (extra de P9.3)
### Contexte
La langue ne se réglait que dans Réglages, une fenêtre qu'un utilisateur qui ne lit pas la langue affichée (OS en anglais, utilisateur francophone, ou l'inverse) n'a aucune raison d'ouvrir. Dernier reste de l'extra de P9.3 ; l'extra de P1.6 « sélecteur de langue au premier lancement » est couvert par le même changement.
### Décision
- **Une rangée « Langue » en tête de l'accueil** : trois choix `Langue du système / Français / English` (`LanguagePref`), sur la même liste et les mêmes libellés que la fenêtre Réglages (`LANGUAGE_CHOICES`, `language_label` partagés dans `shell/session.rs`). Chaque langue porte son propre nom, pour être retrouvée quelle que soit la langue affichée.
- **Bascule à chaud** : `Shell::set_language_pref` change le réglage et la langue du fil ; l'accueil se redessine aussitôt dans la nouvelle langue.
- **Choisir une langue n'est pas répondre à l'accueil** : il reste ouvert et `onboarded` n'est pas touché (d'où une méthode à part : `set_settings` rouvrirait l'accueil d'après `onboarded`). La langue est enregistrée avec le réglage au prochain enregistrement (réponse de mode ou fermeture).
- Une infobulle (`welcome-language-hint`, FR/EN) ; aucune dépendance, format projet et fichier de réglages inchangés.
### Conséquences
- Pas de nouvelle langue : le sélecteur suit `LanguagePref` (reste de l'extra de P1.6 : langues supplémentaires).
- Le libellé « Langue / Language » vient de la langue courante (`settings-language`), pas d'un texte bilingue en dur.


## ADR-0192 — `NO_TOOLTIP_YET` vidé : une infobulle aussi sur les contrôles désactivés (extra de P9.3)
### Contexte
Le recensement d'ADR-0190 laissait 27 libellés de boutons sans infobulle. Les vider était la dette annoncée.
### Décision
- **Les 27 libellés ont désormais une infobulle FR/EN** ; `NO_TOOLTIP_YET` est **vide** (`&[]`) et le cliquet reste actif : tout nouveau bouton avec libellé sans infobulle fait échouer le test. Pas de dépendance, format projet inchangé.
- **Piège d'egui** : `on_hover_text` n'affiche rien sur un contrôle **désactivé** ; il faut aussi `on_disabled_hover_text`. C'était la cause de plusieurs « sans infobulle » (Annuler / Rétablir sans historique, Précédent à la première étape, Exporter sans image, Appliquer sans modificateur, boutons ^ v × d'un modificateur seul, cases de l'export). Corrigé aux endroits concernés.
- **Textes** : module `strings/buttons.rs` (`ButtonHint` : Annuler, Fermer, Ouvrir, Importer, Enregistrer, Remplacer, Exporter, Charger, Parcourir, Exporter l'image, Supprimer, Lancer / Annuler le rendu, Aide, Ajouter (composition), Appliquer (booléen), Sauvegarde auto) ; hints de la visite dans `TourText`. « Annuler » passe par un seul helper `file_util::cancel_button` (11 boîtes de dialogue). Les styles de vaisseau, le menu Ajouter, Looks, les sections repliables réutilisent leurs textes d'aide existants.
- **Recensement élargi** : un nœud « cube avec un modificateur » et les boîtes Enregistrer sous / Importer / Exporter / Charger une image ont été ajoutés aux états dessinés (ils ont trouvé 2 vraies lacunes de plus : cases de l'export, boutons ^ v ×). La vérification « au moins 100 sans infobulle » est devenue « zéro » ; c'est le cliquet qui prouve que le détecteur voit un manque (mutations).
### Conséquences
- Limite : un bouton que la souris n'atteint pas dans le recensement (défilé hors de son panneau) n'est pas vérifié ; c'est le cas de « Appliquer » de la section Booléen, dont l'infobulle est ajoutée mais non prouvée par le test.
- Les menus fermés ne sont toujours pas ouverts par le test.

## ADR-0193 — Les touches de la Vue 3D dans le registre de commandes (extra de P9.4)
### Contexte
ADR-0178 avait laissé hors du registre les touches de la Vue 3D (W / E / R, 1–4, Suppr, Maj+E / I / B) : elles étaient écrites en dur dans `viewport.rs` et `viewport/modal.rs`. Elles n'étaient ni modifiables ni dans la palette. Aucune dépendance, format projet inchangé.
### Décision
- **10 commandes de plus** (`Command::{ToolMove, ToolRotate, ToolScale, ModeObject, ModeFace, ModeEdge, ModeVertex, Extrude, Inset, Bevel}`, textes FR/EN « Vue 3D : … ») ; `DeleteSelection` prend `Suppr` par défaut. Chaque commande a une **portée** (`Scope::{Global, Viewport}`) : globale = écoutée partout, donc Ctrl / Alt / touche F obligatoire (règle d'ADR-0178) ; Vue 3D = écoutée seulement quand le pointeur est sur la vue et qu'aucun champ texte n'a le clavier, donc **une touche nue est permise**. Réservées pour la Vue 3D : Échap, Entrée, Retour arrière, Tab (elles pilotent l'opérateur en cours et le focus) → `BindError::ReservedKey`.
- **Un seul espace de touches** : un raccourci Vue 3D et un raccourci global ne peuvent pas être identiques (`Taken`), la détection de conflit reste dans `Keymap::owner`. `Keymap::view_bindings` donne la partie Vue 3D (plus de modificateurs d'abord, donc Maj+E avant E).
- **Côté vue** : `viewport/keys.rs` (nouveau) remplace `handle_keys` / `start_modal_on_key`. Le shell donne le keymap à la vue à chaque image (`set_keys`, reconstruit seulement s'il a changé). `Shell::handle_shortcuts` saute les commandes de portée Vue 3D.
- **Palette** : une commande Vue 3D est mise en **file** (`ViewportPanel::queue`) et faite à la prochaine image dessinée de la vue ; la file est vidée si la vue n'était pas dessinée l'image d'avant (espaces Rendu / Compositing, onglet Image du mode Facile), pour qu'un ordre ne parte pas au retour. La palette ne propose ces commandes que si la vue est à l'écran ; les opérateurs exigent en plus une sélection hors mode Facile. Un opérateur lancé de la palette suit le pointeur à partir du **milieu de la vue** quand le pointeur est ailleurs.
### Conséquences
- Changement de comportement : `Suppr` est désormais la commande « Supprimer la sélection » (désactivée en mode Facile, où la vue n'a de toute façon aucune sélection).
- La palette ne sait pas si l'opérateur peut démarrer (c'est `op_request`, dans la vue, qui le décide) : sélection présente mais mode / éléments inadaptés → rien ne se passe, comme au clavier.
- Restent de l'extra de P9.4 : ajout d'objets et d'opérateurs de maillage dans la palette, test du garde « champ texte », menu Aide > Raccourcis.

## ADR-0194 — Aide > Raccourcis clavier (extra de P9.4)
### Contexte
L'info-bulle du menu Aide promettait déjà « et liste les raccourcis », mais seule la section de Réglages les montrait, au milieu d'un outil de modification. Aucune dépendance, format projet inchangé.
### Décision
- **Fenêtre en lecture seule** (`shell/shortcuts_help.rs`) ouverte par **Aide > Raccourcis clavier…**, par la commande `Command::Shortcuts` (palette) et par **F1** (défaut, modifiable ; elle marche aussi dans un champ texte). Deux sections, « Partout » et « Dans la Vue 3D », construites à partir du registre et du keymap **courant** (`shortcut_rows`) : un raccourci changé s'y lit aussitôt, une commande sans raccourci n'y figure pas. Le bouton « Modifier… » (avec infobulle) ferme la liste et ouvre Réglages, où se trouve l'édition.
- Rien n'est écrit en dur : une touche ajoutée au registre apparaît toute seule.
### Conséquences
- La liste ne montre que les commandes du registre : les gestes à la souris (orbite, zoom…) restent dans la barre d'état de la Vue 3D, et l'alias Ctrl+Maj+Z de « Rétablir » n'est pas listé.
- Les textes sont dans `KeysText` (FR/EN) ; la fenêtre est dans le recensement des infobulles.

## ADR-0195 — Temps GPU par passe et mémoire des cibles dans la surimpression (extra de P9.5)
### Contexte
L'ADR-0179 ne mesurait que des temps CPU : le GPU travaille encore après `submit`, et on ne savait pas ce que coûtaient les ombres ou la passe principale. Il notait qu'il faudrait des requêtes d'horodatage, donc demander la fonctionnalité à la création du périphérique. Aucune dépendance, format projet inchangé.
### Décision
- **Fonctionnalité demandée dans `space3d-platform`** : `optional_features(adapter.features())` renvoie `TIMESTAMP_QUERY | TIMESTAMP_QUERY_INSIDE_ENCODERS` si l'adaptateur offre les deux, sinon rien. `space3d-app/src/gpu.rs` l'ajoute au descripteur de périphérique d'egui-wgpu (on enveloppe `device_descriptor`). Les deux sont nécessaires car on tamponne entre des passes, pas dans une passe.
- **`gpu_timer.rs`** (moteur) : 4 marques par frame (début, après les cartes d'ombres, après la passe principale, fin) → `GpuTimes { shadows_ms, scene_ms, post_ms }` (le reste = atmosphères, flares, flou de profondeur, brouillard, bloom, TAA). Lecture **sans attente** : `map_async` + `poll(Poll)` ; `FrameStats::gpu` est la **dernière mesure terminée** (une ou deux frames de retard) et une frame n'est pas mesurée tant que la lecture précédente n'est pas revenue. Sans le support, `GpuTimer::new` renvoie `None` : aucun coût, `gpu = None`, la surimpression écrit « temps non mesurables sur cette carte ».
- **Mémoire des cibles** : `FrameStats::target_bytes` (couleur + scène + profondeur de la vue), ajoutée à la ligne mémoire, renommée « Mémoire GPU » pour ne pas se confondre avec la ligne des temps GPU.
### Conséquences
- Les cibles du post-traitement (historique TAA, chaîne du bloom) et les cartes d'ombres ne sont **pas** comptées dans `target_bytes`.
- Les marques de début / fin ne séparent pas finement les passes à l'intérieur d'un groupe (ex. bloom vs TAA) ; un découpage plus fin = d'autres marques.
- Des pilotes qui n'ont qu'une des deux fonctionnalités (certains Metal) n'auront pas de temps GPU : repli gracieux.


## ADR-0196 — LOD des maillages simples par regroupement de sommets (extra de P9.5)
### Contexte
Les instances avaient un LOD depuis P3.7 (ADR-0022) ; un objet isolé (vaisseau, astéroïde, import) était toujours dessiné en pleine résolution, même réduit à quelques pixels. Aucune dépendance, format projet inchangé.
### Décision
- **Simplification** (`space3d-mesh/src/lod.rs`, `FlatMesh::simplified(cells)`) : la boîte englobante est coupée en grille (`cells` cases sur le plus long côté) ; les sommets d'une case fusionnent en un seul (moyenne), les triangles dégénérés ou en double disparaissent. Les triangles survivants **gardent la normale, l'UV et l'identifiant de face** de leur source : ombrage plat, matériaux par face et mappage restent cohérents. Déterministe (numérotation par ordre d'apparition, aucune itération de table de hachage). Algorithme maison, sans quadriques : simple, linéaire, sans dépendance.
- **Niveaux** (`gpu_mesh.rs`) : à la création du maillage GPU, jusqu'à 4 versions (48, 24, 12, 6 cases). Seulement si le maillage a ≥ 300 triangles ; un niveau n'est gardé que s'il a ≤ 60 % des triangles du précédent et ≥ 8 triangles. Un niveau sert tant qu'une case couvre ≤ 3 pixels (`max_pixels = 3 × cases`, diamètre de la sphère englobante).
- **Choix** (`perf::detail`, remplace `visible`) : par objet, `None` (écarté) ou `Some(niveau)`. Planètes, étoiles et objets **sélectionnés** restent en niveau 0 (la sélection se modifie : contour, faces, sommets exacts). Les **ombres** voient toujours le maillage complet. La taille à l'écran se calcule sur l'image entière (`full`) : une tuile d'export choisit le même niveau que l'image entière.
- `ViewportRenderer::set_lod(bool)` (défaut : actif) pour comparer ou tout dessiner entier. `FrameStats::objects_reduced` ; la surimpression écrit « (dont N simplifiés) » seulement s'il y en a.
### Conséquences
- Mémoire des maillages ≈ +40 % pour les maillages denses (les niveaux s'additionnent), comptée dans `mesh_bytes`.
- Le calcul des niveaux se fait au téléversement, sur le fil d'appel (4 passes linéaires) : à surveiller pour des maillages de plusieurs millions de triangles.
- Les moyennes de cases rétrécissent un peu les formes convexes ; l'erreur reste de l'ordre de la case (≤ ~3 px par construction). Pas d'hystérésis : un objet à la frontière d'un seuil peut changer de niveau d'une image à l'autre (écart visuel faible).
- Pas de réglage dans l'interface (seuils en constantes) ; l'export en haute résolution choisit de lui-même les niveaux fins.


## ADR-0197 — Scène de référence chronométrée en CI (extra de P9.5)
### Contexte
P9.5 a ajouté des mesures (compteurs, temps CPU / GPU) et des optimisations (culling, LOD), mais rien n'empêchait une régression : un changement du culling ou du LOD qui dessine dix fois plus de triangles passait tous les tests. Aucune dépendance, format projet inchangé.
### Décision
- **Une scène fixe** (`space3d-render/tests/reference_scene.rs`) : ville de 60 × 60 blocs (≈ 12 000 bâtiments instanciés, graine 42), 48 vaisseaux (générés, graine 7) et 400 rochers posés par arithmétique entière, 960 × 540, vus de trois caméras fixes (vue d'ensemble, quartier, rue). Aucun aléa non déterministe ; la ville vient de `tests/common/city_scene.rs` (déplacée hors de `city.rs`, partagée).
- **Deux niveaux de contrôle** : (1) `reference_scene_counters_are_stable`, dans `cargo test` partout (Linux + Windows) : appels de dessin, triangles, objets dessinés / écartés / simplifiés, instances dessinées / écartées / trop petites, à ±2 % de la table `EXPECTED` (les valeurs sont identiques sur llvmpipe et RADV ; une évolution voulue du culling ou du LOD met la table à jour dans le même commit). (2) `reference_scene_timed`, `#[ignore]`, lancé par le job CI `perf` (Ubuntu, `llvmpipe`, `--release`) : médiane de 15 images, tableau Markdown dans le résumé du job (`$GITHUB_STEP_SUMMARY`, via `SPACE3D_PERF_REPORT`).
- **Budgets larges** : préparation CPU du moteur (`prepare_ms`) ≤ 20 ms (mesuré 0,3–0,4 ms) et durée murale par image ≤ 2,5 s (mesuré 47–90 ms sur llvmpipe) ; `SPACE3D_PERF_BUDGET_SCALE` les multiplie. Un coureur partagé avec un rastériseur logiciel est lent et bruité : on attrape un ordre de grandeur, pas 10 %. `total_ms` est rapporté mais pas budgété (avec llvmpipe, `submit` fait le dessin).
### Conséquences
- Pas de comparaison automatique avec le run précédent (pas de stockage d'historique) : le résumé du job se lit à l'œil ; un historique = un artefact à télécharger, à faire si les budgets larges s'avèrent trop laxistes.
- Pas de job Windows pour les temps (pas de GPU garanti sur le coureur) ; les compteurs, eux, y tournent.
- Les temps GPU (horodatages) ne sont pas disponibles sur llvmpipe ; ils s'affichent « n/a » ou la valeur du pilote logiciel.


## ADR-0198 — Panneau Journal en direct (extra de P1.6 / P9.6)
### Contexte
Le panneau Journal n'indiquait que l'emplacement du fichier `space3d.log` (P1.6) : pour voir un avertissement, il fallait ouvrir le fichier à la main. Aucune dépendance, format projet inchangé.
### Décision
- **Lecture de la fin seulement** (`space3d-ui/src/log_panel.rs`) : les 64 derniers Ko, 500 lignes au plus ; la première ligne est écartée si la fenêtre commence au milieu du fichier (octets UTF-8 coupés, lecture « lossy »). Le coût ne dépend pas de la taille du journal.
- **Relecture seulement si ça a bougé** : au plus deux regards par seconde (`request_repaint_after(500 ms)` tant que le panneau est visible), et relecture uniquement si la taille ou la date de modification a changé. La rotation (fichier renommé `.1` au démarrage, `space3d-app/src/logging.rs`) donne un fichier plus court : prise en compte sans cas particulier.
- **Affichage** : lignes en police à chasse fixe, `ScrollArea::show_rows` (seules les lignes visibles sont dessinées), défilement collé en bas (egui le relâche quand on remonte et le reprend en bas de liste), défilement horizontal sans retour à la ligne. ERROR en rouge, WARN en orange (niveau lu dans le 2ᵉ mot de la ligne `tracing`, pas dans le message). Bouton « Copier » (lignes affichées → presse-papiers).
- **Erreur de lecture** : message dans le panneau (rien n'est écrit dans le journal, sinon le panneau s'alimenterait lui-même) ; fichier absent = même message tant qu'il n'existe pas, puis reprise automatique.
- Lecture sur le fil d'interface : ≤ 64 Ko deux fois par seconde au plus, sans commune mesure avec une tâche longue.
### Conséquences
- Pas de filtre par niveau, pas de recherche, pas de lecture des anciennes lignes (`space3d.log.1`) : à ajouter si le besoin se confirme.
- Le panneau n'existe que dans l'espace de travail Rendu (disposition existante) ; l'ajouter ailleurs est une affaire de disposition, pas de code.
- Les lignes de plus de quelques milliers de caractères sont dessinées entières (défilement horizontal).


## ADR-0199 — Panneaux latéraux qui s'élargissent avec la taille du texte (extra de P9.6)
### Contexte
P9.6 (ADR-0180) agrandit le texte de 80 à 200 %, mais les séparations du dock sont des fractions de la fenêtre : à 150–200 % la Hiérarchie (20 %), les Propriétés (22 %) et le Journal (20 %) devenaient trop étroits pour être lisibles. Aucune dépendance ; format des dispositions : un champ ajouté, sans changement de version.
### Décision
- **Seul le changement d'échelle est appliqué** (`space3d-ui/src/layout_scale.rs`) : quand l'échelle du texte passe de `a` à `b`, chaque séparation « déséquilibrée » (côté étroit ≤ 35 %) voit son côté étroit multiplié par `b / a`, au plus 35 % de son parent (sans reprendre de place à un panneau déjà plus large), au moins 5 %. Les séparations équilibrées (> 35 % des deux côtés : Propriétés / Hiérarchie à 50 %, Composition à 55 / 45) ne bougent pas. Les glissements de l'utilisateur sont donc conservés : on ne recalcule jamais une disposition absolue.
- **Échelle mémorisée dans `layouts.json`** (`text_scale`, défaut 1.0 si absent) : `Layouts::fit_text_scale` ne fait rien si l'échelle est celle pour laquelle les fractions ont été réglées (pas de croissance à chaque image, pas de double application au redémarrage). Appelée depuis `Shell::sync_appearance` pour tous les espaces de travail, y compris au premier lancement (réglage à 150 %, disposition neuve ou ancienne → élargie une fois).
- **« Réinitialiser la disposition »** redonne la disposition par défaut déjà adaptée à l'échelle courante.
### Conséquences
- Le plafond rend l'aller-retour non exact : un panneau qui a touché 35 % ne retrouve pas sa taille initiale en revenant à 100 % (testé exact en dessous des plafonds, ×1,25).
- Heuristique sur la forme de l'arbre (pas sur le type de panneau) : une séparation déséquilibrée voulue par l'utilisateur sera aussi élargie. Les largeurs minimales exactes en pixels (selon le contenu) restent à faire si l'heuristique ne suffit pas.
- Les panneaux flottants / fenêtres détachées d'egui_dock ne sont pas traités (l'application n'en crée pas).


## ADR-0200 — Navigation au clavier : Tab et focus visible dans la Vue 3D (extra de P9.6)
### Contexte
La Vue 3D était déjà atteignable par Tab (`Sense::click_and_drag` est focusable), mais rien ne le montrait, et ses touches (outils, modes, opérateurs, Suppr) ne marchaient que sous le pointeur **et** si aucun widget n'avait le focus : une fois la vue focalisée au clavier, `egui_wants_keyboard_input()` (vrai dès qu'un widget a le focus) les coupait. Les flèches, elles, déplacent le focus d'egui vers le widget voisin. Aucune dépendance ; format projet inchangé.
### Décision
- `space3d-ui/src/viewport/focus.rs`. **Possession du clavier** (`owns_keyboard`) : personne n'a le focus et le pointeur est sur la vue, ou la vue a le focus et (pointeur dessus ou focus reçu par Tab / lecteur d'écran) ; un autre widget focalisé (champ de texte…) garde le clavier. Remplace le test `egui_wants_keyboard_input` des raccourcis du registre.
- **Anneau de focus** : double trait (sombre dehors, couleur de sélection dedans ; blanc 2 px en contraste élevé) autour de la vue + une ligne de rappel des touches en haut (FR/EN), seulement quand le focus a été donné au clavier (egui ne donne pas le focus au clic ; un appui du pointeur sur la vue masque l'anneau). Ni la couleur seule ni l'anneau seul ne porte l'information.
- **Caméra au clavier** (focus ou survol) : flèches = orbite, Maj+flèches = déplacement, `+` / `=` / `PgHaut` = zoom avant, `-` / `PgBas` = zoom arrière, `Début` = vue par défaut ; pas fixes (16 points, 40 de défilement), non reconfigurables (comme les gestes de souris). Un filtre d'événements (`set_focus_lock_filter`) garde les flèches pour la caméra ; **Tab et Échap restent libres** : le focus ne reste jamais piégé dans la vue.
- **Nom accessible** « Vue 3D » / « 3D view » sur la vue pour AccessKit.
### Conséquences
- L'ordre de Tab est celui de création des widgets d'egui (barre du haut, puis panneaux dans l'ordre du dock, la vue à sa place) ; un test parcourt tout le shell (Avancé et Facile, Tab et Maj+Tab) : le cycle revient à son point de départ et la vue est atteinte.
- Pas encore de sélection d'objet au clavier dans la vue elle-même (la Hiérarchie, atteignable par Tab, le permet) ni de déplacement du gizmo aux flèches ; à ajouter si l'usage le demande.
- Les flèches ne déplacent plus le focus quand la vue est focalisée : on en sort avec Tab / Maj+Tab.


## ADR-0201 — Commande « Aller à la Vue 3D » (extra de P9.6)
### Contexte
Depuis le haut de la fenêtre il faut 37 Tab pour atteindre la Vue 3D (ADR-0200) : trop pour un utilisateur qui n'a que le clavier ou un lecteur d'écran. Aucune dépendance ; format projet et réglages inchangés.
### Décision
- Nouvelle commande du registre `Command::FocusViewport` (id `focus-viewport`, libellés « Aller à la Vue 3D » / « Go to the 3D view »), listée par la palette (Ctrl+K), **sans raccourci par défaut** (aucun choix évident sans collision ; reliable dans Réglages > Raccourcis comme les autres).
- `ViewportPanel::request_focus` pose un drapeau ; à la prochaine image où la vue est dessinée, `track_focus` lui donne le focus egui et allume l'anneau + le rappel des touches (comme après un Tab). Même règle que les commandes en file : le drapeau est oublié si la vue n'était pas à l'écran, pour ne pas voler le focus quand on y revient plus tard.
- Activée seulement si la vue est à l'écran (comme les commandes de la vue) ; marche en Facile et en Avancé. Échap / Tab rendent le focus (ADR-0200).
### Conséquences
- Un utilisateur au clavier : Ctrl+K, quelques lettres, Entrée, puis les flèches pilotent la caméra, sans pointeur.
- Hors de l'espace Modélisation / Scène (vue absente), la commande n'est pas proposée plutôt que de changer d'espace de travail à sa place ; à revoir si l'usage le demande.

## ADR-0202 — Contraste élevé : couleurs d'état au niveau AAA (extra de P9.6)
### Contexte
ADR-0180 laissait l'accent, l'erreur et l'avertissement au niveau AA (4,5 : 1) même en contraste élevé : mesurés sur la pire des quatre surfaces, l'accent est à 4,79, l'erreur à 4,83 et l'avertissement à 7,13. Aucune dépendance ; réglages et formats inchangés.
### Décision
- Deux constantes ajoutées, `ACCENT_HC` (9fbcff) et `ERROR_HC` (ffa8a8), toutes deux ≥ 7 : 1 sur chaque surface (la pire est BG_HOVER). L'avertissement (f2b14a, 7,13) est déjà AAA et ne change pas.
- Fonctions `theme::accent()` et `theme::error()` qui suivent le réglage (comme `text()` / `text_dim()`) ; les 15 fichiers qui utilisaient les constantes `ACCENT` / `ERROR` pour du texte, un trait ou une bordure passent par elles. Le style egui (lien hypertexte) et celui du dock (onglet focalisé, séparateur tiré) les prennent aussi. Les remplissages translucides (`ACCENT.gamma_multiply`) gardent la constante : ce ne sont pas du texte.
- Test : texte principal, texte secondaire, accent, erreur et avertissement ≥ 7 : 1 sur les quatre surfaces ; les fonctions renvoient les couleurs AAA en contraste élevé et les normales ensuite.
### Conséquences
- Le niveau AA reste la règle du look normal (accent et erreur y sont inchangés).
- Les couleurs des axes du gizmo et des éléments dessinés dans la vue (maillage, marqueurs) ne sont pas du texte et ne sont pas concernées ; leur lecture sans la couleur reste un extra à part.

## ADR-0203 — Axes du gizmo : une lettre en plus de la couleur (extra de P9.6)
### Contexte
Les trois poignées du gizmo ne se distinguaient que par leur couleur (rouge / vert / bleu) : illisible pour une personne daltonienne, et pas mieux en contraste élevé. Aucune dépendance ; réglages et formats inchangés.
### Décision
- `space3d-ui/src/viewport/gizmo/labels.rs` : chaque poignée porte une lettre **X / Y / Z** sur une plaque sombre au contour de la couleur de l'axe (couleur d'activation quand la poignée est survolée ou glissée). Les lettres sont des symboles d'axes, non des textes traduits.
- Placement pur (testable sans fenêtre) : flèche ≈ 24 pt et carré d'échelle ≈ 17 pt **au-delà de la pointe**, dans le sens de la poignée à l'écran (vers le haut si elle est vue de bout) ; anneau de rotation : au point à mi-chemin des **deux autres axes**, le seul endroit propre à un anneau (les trois anneaux se croisent sur les directions des axes). Rien n'est dessiné si le point est derrière la caméra.
- Taille de la lettre = style `Body` d'egui, donc elle suit la taille du texte (80–200 %). Texte en `theme::text()` (suit le contraste élevé).
- Les formes restent distinctes par mode (flèche / anneau / carré) ; la lettre lève l'ambiguïté entre axes.
### Conséquences
- Test de dessin : chaque mode écrit X, Y, Z une fois ; plaques à l'écran et sans chevauchement (poignée survolée ou non) ; lettre de flèche hors de sa poignée et au-delà de son milieu ; lettre d'anneau sur son propre anneau et loin des autres ; rien derrière la caméra.
- Les couleurs des axes elles-mêmes ne suivent pas encore le contraste élevé (elles ne portent plus seules l'information). Le lecteur d'écran n'annonce toujours pas le gizmo (dessin direct, pas de widget) : lié à « gizmo au clavier » dans le ROADMAP.

## ADR-0204 — Sélection d'objet et gizmo au clavier dans la Vue 3D (extra de P9.6)
### Contexte
Depuis l'ADR-0200 la vue se pilote au clavier pour la caméra, les outils et les opérateurs, mais choisir l'objet et le déplacer exigeait encore la souris. Aucune dépendance ; format projet inchangé ; réglages inchangés (deux commandes de plus dans le registre).
### Décision
- **Sélection** : commandes `SelectNext` / `SelectPrevious` (ids `select-next` / `select-previous`, FR/EN, palette, portée Vue 3D) liées par défaut à `N` / `Maj+N` (une lettre sans AltGr sur AZERTY ; reliable dans Réglages). L'ordre est celui de la Hiérarchie (`Scene::walk`, parents avant enfants) avec **une case « rien » entre le dernier et le premier** : on peut aussi désélectionner au clavier. Désactivées en mode Facile (la vue y est « pour regarder », sans sélection ni gizmo ; `ViewportPanel::set_look_only`).
- **Gizmo** : `Ctrl` + flèches Droite / Gauche = axe X (+ / −), Haut / Bas = Y, `Pg↑` / `Pg↓` = Z, `Début` / `Fin` = les trois axes (échelle seulement). Pas fixes : déplacement 0,1 unité monde, rotation 5°, échelle ×1,1 ; `Maj` = grand pas (×10, 45°, ×1,1⁵). Mêmes formules qu'un glisser (`gizmo/nudge.rs` : espace du parent, axes monde pour déplacer / pivoter, axes locaux pour l'échelle) ; sur des faces / arêtes / sommets sélectionnés, même requête que le gizmo (`CommitFace` / `CommitElements`). **Un appui = un pas d'annulation** (`Commit`), sans aperçu intermédiaire. Ignoré pendant un glisser à la souris, avec `Alt`, sans objet sélectionné ou sans que la vue ait le clavier (mêmes règles que les autres touches de la vue).
- `Ctrl+Début` ne remet plus la caméra à zéro (le réglage « vue par défaut » reste sur `Début` seul).
- **Perceptible sans la vue** : le nom accessible de la vue devient « Vue 3D, <objet> · outil <outil> » (AccessKit), et la même ligne s'affiche au-dessus du rappel des touches quand la vue a le focus clavier ; le rappel liste les nouvelles touches.
### Conséquences
- Un utilisateur au clavier seul : Ctrl+K « aller à la vue », `N` jusqu'à l'objet, `W/E/R` pour l'outil, Ctrl+flèches pour agir, Ctrl+Z pour défaire.
- Pas de saisie numérique d'une valeur ni de pas réglable (fixes, comme les touches de caméra) ; les opérateurs (B / I / Maj+E) gardent leur mode « valeur au clavier ».
- Le gizmo reste invisible pour un lecteur d'écran en tant qu'objet à part (dessin direct) ; seule la ligne d'état le résume. Essai réel avec Orca / NVDA toujours à faire.
- Ctrl + `+` / `-` est pris par le zoom de l'interface d'egui : l'échelle uniforme est donc sur `Début` / `Fin`.

## ADR-0205 — Noms des contrôles pour les lecteurs d'écran, d'après un essai réel avec Orca (extra de P9.6)
### Contexte
Premier essai avec un vrai Orca 50 (Linux, X11, arbre AT-SPI lu par Orca lui-même) : les boutons et cases étaient bien lus, mais les 4 boutons de réglage (`DragValue`) et les 2 listes déroulantes (`ComboBox::from_id_salt`) n'avaient **aucun nom** (« liste déroulante », « bouton de réglage 4.00 »), et la fenêtre n'avait pas de titre (« cadre »). Aucune dépendance, format et réglages inchangés.
### Décision
- `space3d-ui/src/access_names.rs` : `name_controls(update, titre)` complète l'arbre AccessKit juste avant de le passer à la plateforme (`app.rs`, avant `handle_platform_output`). Il parcourt l'arbre en ordre de dessin et donne à chaque réglage / liste / curseur / champ **sans nom ni `labelled_by`** le texte du dernier libellé dessiné juste avant (les conteneurs de mise en page sont transparents, tout autre widget coupe le lien). Une liste lit « Style : Mixte » (Orca ne lit pas la valeur d'une liste). La fenêtre reçoit le titre du projet (`Running::title`, car winit ne sait pas relire un titre sous X11 / Wayland).
- Choisi plutôt que `labelled_by` à la main : 52 `DragValue` et 28 `ComboBox` à modifier dans une dizaine de fichiers, et tout nouveau réglage serait de nouveau muet. Contrepartie : c'est une heuristique, une rangée de contrôles (X / Y / Z) partage le même nom.
### Conséquences
- Un test sur la vraie interface (Avancé, FR + EN) échoue si un réglage ou une liste reste sans nom ; 6 tests unitaires sur la règle.
- Les contrôles qui ont déjà un nom ou un `labelled_by` ne sont pas touchés. Une rangée X / Y / Z devrait recevoir de vrais noms (préfixes) : à faire panneau par panneau.
- NVDA (Windows) non essayé : le même nom passe par UI Automation, non vérifié.

## ADR-0206 — Couleurs des axes du gizmo en contraste élevé (extra de P9.6)
### Contexte
ADR-0202 laissait de côté les couleurs des axes (rouge e5484d, vert 4cc36a, bleu 4f8cff) : ce ne sont pas du texte, mais en contraste élevé elles restaient à ~4–6 : 1 sur les surfaces de l'interface, et le gizmo est dessiné sur une scène dont le fond est inconnu (ciel clair, planète). Aucune dépendance ; réglages et formats inchangés.
### Décision
- Trois constantes `AXIS_X_HC` (ffa8aa), `AXIS_Y_HC` (7be6c8), `AXIS_Z_HC` (b0c1ff), toutes ≥ 7 : 1 sur les quatre surfaces et sur le noir ; `theme::axis_color(axis)` suit le réglage (comme `accent()`), `axis_color_for` pour les tests. Utilisées par le gizmo et par le soulignement X / Y / Z des champs de décalage (`properties/array.rs`).
- En contraste élevé seulement, un **halo noir** (`GIZMO_HALO`, +3 pt) est posé sous toutes les poignées avant de dessiner les poignées, puis les lettres : une poignée de couleur claire se lit sur un fond sombre (couleur) comme sur un fond clair (halo). Tous les halos d'abord, pour qu'un halo ne recouvre jamais une autre poignée.
- La poignée survolée garde le jaune `GIZMO_ACTIVE` (écart de couleur vérifié avec les trois axes).
- `gizmo::draw_with(…, high_contrast)` prend le réglage en paramètre (les tests ne dépendent pas de l'état global, voir E9.6g).
### Conséquences
- Look normal inchangé (pas de halo, couleurs d'origine).
- Les autres éléments dessinés dans la vue (maillage, marqueurs de lumière, plan miroir) n'ont pas de variante contraste élevé.

## ADR-0207 — Vrais noms X / Y / Z des champs de décalage pour les lecteurs d'écran (extra de P9.6)
### Contexte
ADR-0205 nommait les contrôles d'après le libellé dessiné juste avant : les trois nombres d'une rangée (Relatif, Constant, Normale du plan miroir) recevaient donc le même nom (« Relatif, bouton de réglage »). Orca ne distinguait pas X de Y ni de Z ; seul le soulignement coloré les séparait, ce qui ne sert qu'à l'œil. Aucune dépendance ; réglages et formats inchangés.
### Décision
- `properties/array.rs::offset_row` (utilisé aussi par le plan miroir libre) donne à chaque nombre un nom propre via `accesskit_node_builder` : « Relatif, axe X » / « Relative, X axis » (clé i18n `axis-field`, FR + EN, `strings::axis_field`). Le nom est posé à la source, donc `name_controls` (qui ne touche pas un contrôle déjà nommé) le laisse tel quel.
- La règle générale de `access_names` ne change pas : une rangée sans nom propre partage toujours son libellé.
### Conséquences
- Un nom unique par champ pour les trois rangées X / Y / Z de l'appli ; le soulignement coloré reste en plus.
- Les autres rangées de nombres (taille, couleur…) n'existent pas sous forme X / Y / Z ; si une apparaît, elle doit passer par `strings::axis_field`.
- NVDA (UI Automation) non essayé : même nom d'accessibilité, non vérifié.

## ADR-0208 — Thème clair (extra de P9.6)
### Contexte
L'interface n'avait qu'un look sombre (+ contraste élevé, ADR-0192/0202). Un thème clair aide les personnes gênées par un fond sombre (photophobie, astigmatisme, éclairage fort). Aucune dépendance ; `Appearance` gagne `light: bool` (`#[serde(default)]`, donc les anciens `settings.json` restent sombres), format de projet inchangé.
### Décision
- **Palette par look** (`space3d-ui/src/palette.rs`) : `Palette::of(light, high_contrast)` donne les 4 palettes (sombre, sombre HC, clair, clair HC) : quatre surfaces, bordure, texte, texte atténué, accent, erreur, avertissement, surbrillance, couleurs X / Y / Z des surfaces. Les constantes sombres existantes servent de source à la palette sombre (rien ne change en sombre). Les fonctions `theme::bg_deep()`, `border()`, `warning()`, `highlight()`… remplacent les constantes dans les panneaux.
- **Contrastes vérifiés par test sur les 4 looks, sur les 4 surfaces de chacun** : texte AA (4,5 : 1) en normal, AAA (7 : 1) en contraste élevé ; marques non textuelles ≥ 3 : 1 ; bordure ≥ 3 : 1 en contraste élevé. Clair : surfaces `dde1e8 / f3f4f7 / ffffff / e8ebf1`, texte `1b1f27` (noir pur en HC).
- **`Visuals::light()` + `set_theme`** : le réglage de l'appli gagne sur le thème du système (sinon egui basculait seul avec l'OS).
- **Ce qui est dessiné sur la scène 3D reste en palette sombre** (`theme::scene()` : gizmo, marqueurs de lumière, plan miroir, contours de volumes, arêtes éditées) : la scène est sombre quel que soit l'interface. Les barres d'outils flottantes de la vue (`theme::over_scene(ui)`) gardent des widgets sombres. Les plaquettes de texte de la vue (aide, perf, lettres du gizmo, saisie modale) suivent le look : fond et texte de la même palette.
- Courbes du compositeur : canal « maître » = couleur du texte, R / V / B = couleurs X / Y / Z du look (elles étaient claires en dur).
- Réglage : case « Thème clair » dans Réglages → Accessibilité, à côté du contraste élevé.
### Conséquences
- Pas de suivi automatique du thème du système (à ajouter si demandé : lire `ctx.system_theme()`).
- Les rendus (Rendu, Composition) ne dépendent pas du thème : seuls les cadres d'interface changent.
- Toute nouvelle couleur dessinée sur une surface passe par `theme::palette()` ; sur la scène, par `theme::scene()`.

## ADR-0209 — Le gizmo lu par un lecteur d'écran (extra de P9.6)
### Contexte
Le gizmo est dessiné (peinture directe) : pour un lecteur d'écran il n'existait pas. ADR-0204 le résumait seulement dans le nom de la vue (« Vue 3D, Cube · outil Déplacer ») ; on pouvait le piloter au clavier sans rien entendre du résultat. Aucune dépendance ; format projet et réglages inchangés ; deux textes de plus par langue (FR + EN, ~25 clés `gizmo-*`).
### Décision
- **Le gizmo devient un objet** de l'arbre AccessKit, enfant de la vue : une **liste** « Gizmo Déplacer, Cube » avec un **élément par poignée** (« Axe X : position 0,00 », description « Ctrl+Flèche droite : +0,1 ; Ctrl+Flèche gauche : -0,1 ; Maj : grand pas »). Avec l'outil Échelle, un 4ᵉ élément « Les trois axes » (Ctrl+Début / Fin). Valeurs = celles du Transform local de l'objet, comme le panneau Propriétés (position, rotation XYZ en degrés, échelle). Sur des faces / arêtes / sommets, **aucune valeur** (le repère du gizmo n'est pas celui de l'objet : pas de nombre plutôt qu'un nombre faux) et le nom le dit.
- **Annonce après chaque pas au clavier** : une région vivante polie (`Role::Status`, `Live::Polite`) dont le texte est « Déplacé sur X de +0,1. Position 0,10 ; 0,00 ; 0,00 » (rotation : « Tourné autour de Y de +5°. Rotation … » ; échelle : « Échelle uniforme, ×1,10. Échelle … » ; faces : l'action seule). Calculée à partir de la transformation demandée (pas de la scène, qui n'a pas encore changé). Conservée tant que le même objet reste sélectionné, retirée sinon. « Polie » : ne coupe pas la lecture en cours (UIA `LiveRegionChanged`, AT-SPI `Announcement`, tous deux gérés par accesskit 0.24).
- **Aucun de ces nœuds n'est focalisable ni ne reçoit le pointeur** : rectangles de taille nulle, `Sense::hover`, donc l'ordre de Tab (37 arrêts, ADR-0200) et la propriété du clavier par la vue sont inchangés (test).
- Un `Ui` enfant d'egui a déjà un nœud (conteneur) : on le transforme en liste / région vivante au lieu d'en empiler un second, sinon les éléments ne seraient pas enfants directs de la liste.
- Nombres dits dans la langue (virgule en français), jamais « -0,00 » (`strings::number`).
- Les pas viennent d'une source unique (`nudge::step_size`) utilisée par le calcul des pas et par les textes.
### Conséquences
- Un utilisateur de lecteur d'écran sait où est le gizmo, ce que fait chaque touche et entend le résultat de chacune.
- L'état n'est lisible qu'en parcourant l'arbre (navigation objet / revue plate d'Orca) ; il n'y a pas de poignée focalisable à activer.
- Deux pas identiques de suite qui redonnent exactement la même phrase (ex. pas, annuler, même pas) ne sont pas ré-annoncés : le texte n'a pas changé.
- Un glisser à la souris n'est pas annoncé (les lecteurs d'écran n'ont pas de pointeur utile) ; les valeurs se relisent dans la liste.
- NVDA / Windows (UIA) non essayé.

## ADR-0210 — Thème selon le système (extra de P9.6)
### Contexte
ADR-0208 laissait le thème clair / sombre au seul réglage (« pas de suivi automatique du thème du système »). Beaucoup d'utilisateurs veulent que l'appli suive le bureau (bascule jour / nuit de KDE, GNOME, Windows). winit donne le thème de la fenêtre sous Windows, **mais pas sous Linux** (ni Wayland ni X11 : `Window::theme()` = `None`, constaté avec le portail à « sombre » et l'appli restée sur le réglage).
### Décision
- **Option** `Appearance.follow_system` (`#[serde(default)]` = faux : les anciens `settings.json` gardent leur choix ; défaut sombre inchangé). Case « Suivre le thème du système » dans Réglages → Accessibilité ; « Thème clair » est grisée tant qu'elle est cochée.
- **`Appearance::resolved(système)`** : suivi activé et système connu → `light` vient du système ; système muet → `light` mémorisé sert de repli ; suivi désactivé → système ignoré. `Shell::sync_appearance` compare et applique le réglage **résolu**, donc une bascule du bureau en cours de session est appliquée à l'image suivante (contraste élevé et taille du texte inchangés).
- **Lecture sous Linux** (`space3d-platform/src/system_theme.rs`, seul endroit à code propre à l'OS) : portail XDG `org.freedesktop.portal.Settings`, espace `org.freedesktop.appearance`, clé `color-scheme` (1 = sombre, 2 = clair, 0 = sans préférence → « ne dit rien »). Un fil `system-theme` lit la valeur puis écoute le signal `SettingChanged`. Sans bus de session ni portail : journal `debug`, repli sur le réglage. Windows et autres : rien ici, winit fournit le thème de la fenêtre.
- **Côté appli** (`space3d-app/src/system_theme.rs`) : le fil réveille la boucle par `AppEvent::DesktopTheme` ; à chaque image, le thème du bureau, s'il existe, remplace `RawInput.system_theme` (sinon ce que winit a dit reste).
- **Dépendance** : `zbus 5.19` (MIT) en dépendance directe de `space3d-platform`, Linux seulement, `blocking-api` + `async-io`. **Déjà dans l'arbre** via AccessKit (AT-SPI) : aucune brique nouvelle au build, une ligne de plus dans `Cargo.lock`.
### Conséquences
- L'appli suit le bureau sous Linux (KDE, GNOME : tout ce qui sert le portail) et Windows, si l'utilisateur le demande.
- Le thème du bureau n'est lu qu'au démarrage et à chaque signal : une première image peut être dessinée avec le réglage mémorisé avant que le fil n'ait répondu (une image, pas de scintillement durable).
- Si le bureau cesse de « dire » (portail qui s'arrête), egui garde le dernier thème reçu.
- macOS n'est pas une cible (CLAUDE.md).

## ADR-0211 — Normales d'ombrage importées (extra de P2.6)
### Contexte
Un OBJ (`vn`) ou un glTF (`NORMAL`) dit comment son maillage doit être ombré : surface lisse, arête vive. L'import les jetait : la Vue 3D montrait des facettes (une normale par face) et le traceur relissait la surface à sa façon (angle de pli), d'où un maillage lisse importé vu à facettes et un bord vif lissé à tort. Même chantier que les UV (ADR-0170), mêmes limites.
### Décision
- **Aucune dépendance.** `HalfEdgeMesh.corner_normals: Option<Vec<[f32; 3]>>`, **une normale par demi-arête** (le coin où elle commence), faces l'une après l'autre (`set_corner_normals` / `corner_normals` / `corner_normal` / `has_corner_normals`, `space3d-mesh/src/corner_normal.rs`). Refus (maillage inchangé) si le compte diffère ou si une composante n'est pas finie ; chaque normale est normalisée, **sauf si elle l'est déjà** (sinon un enregistrement / relecture changerait le dernier bit) ; une normale nulle veut dire « celle de la face ».
- Comme les UV, la couche fait partie du maillage immuable : tout opérateur le reconstruit par `from_polygons`, qui repart **sans normales** (retour à l'ombrage à facettes après une édition de topologie, plutôt que des directions périmées).
- `FlatMesh.normals` prend la normale stockée du coin, sinon celle de la face ; la Vue 3D (qui ombrait déjà avec la normale du sommet) et les exports la lisent sans autre changement. Par face, si la somme des produits scalaires (normale du coin · normale de la face) est négative, les normales de la face sont **toutes retournées** (fichier bobiné à l'envers, face retournée par la réparation) ; une normale nulle prend celle de la face. Nouveau `FlatMesh.custom_normals` : vrai quand ce sont celles du fichier.
- **Traceur** (`space3d-pathtracer/src/normals.rs`) : un maillage `custom_normals` garde ses normales (CPU et GPU, même `packed_normals`) ; l'angle de pli ne sert plus qu'à décider des maillages sans normales, et `<= 0` (ombrage à facettes réglé par l'utilisateur) coupe toujours le lissage.
- **Import** : OBJ `vn` (indices positifs et négatifs, `v/vt/vn` et `v//vn` ; un `vn` illisible garde sa place et ne dit rien), glTF `NORMAL` (zéro sur une primitive qui n'en a pas, quand une autre en a). Les normales suivent leur coin à travers la soudure, la réparation (coins inversés avec ceux d'une face retournée) et le repli en polygones séparés : `build.rs` généralise les UV en `Layer<T>` + `build_mesh_with_corners`. `ImportSummary.normal_meshes` + note `import-note-normals` (FR + EN).
- **Export** : l'OBJ écrit **un `vn` par coin** pour un maillage qui a ses normales (un par face sinon, comme avant ; `obj_normal::write_normals`, sorti de `obj.rs`) ; le glTF écrivait déjà `flat.normals`, donc les normales lisses.
- **Projet, format 32** : champ optionnel `normals` (liste à plat en ordre de demi-arête) d'un maillage en ligne ou de la bibliothèque ; absent = ombrage à facettes ; longueur fausse = fichier refusé. Migration 31 → 32 vide.
### Conséquences
- Un fichier 32 est refusé par une version antérieure. La normale écrite est celle du maillage local ; la matrice des normales (inverse transposée) la porte à l'export.
- Les opérateurs de maillage (extrusion, biseau, booléen, miroir…), tout comme les UV, **perdent les normales** : un objet importé lisse redevient à facettes après une édition de topologie. À reprendre (recalcul lissé par angle de pli) si le besoin se confirme.
- STL / PLY ne portent pas de normales lues (les exports écrivent celles des faces).

## ADR-0212 — Installeur Windows 11 : NSIS, par utilisateur (P10.1)
### Contexte
Step 10 livre l'appli. L'exécutable est **autonome** : shaders, textes `.ftl`, vignettes (matériaux, assistant, modèles) sont embarqués par `include_str!` / `include_bytes!` ; le seul fichier externe possible est la bibliothèque Intel OIDN, chargée à l'exécution (ADR-0053, `OpenImageDenoise.dll` cherchée d'abord à côté de l'exe). Windows ne se vérifie pas depuis la machine de dev Fedora (CLAUDE.md).
### Décision
- **Outil : NSIS 3** (licence **zlib**, outil de build uniquement, **aucune dépendance Cargo**). Raisons : permissif, script texte relisible, interface multilingue (FR/EN) avec Modern UI 2, installation silencieuse (`/S`) pour la CI, installé par `choco install nsis`, et `makensis` existe aussi sous Linux (le script peut être compilé ici). Écartés : WiX (MSI, XML lourd, Windows seulement, licence changeante), Inno Setup (Windows seulement, licence propre, non OSI).
- **Installation par utilisateur** (`RequestExecutionLevel user`, `%LOCALAPPDATA%\Programs\Space3D`, clé de désinstallation sous `HKCU`) : pas d'élévation UAC, pas de droits administrateur. Raccourci du menu Démarrer toujours ; raccourci Bureau et DLL OIDN en sections optionnelles (OIDN seulement si `-OidnDir` est donné au build : jamais téléchargée par le script).
- **Désinstallation** : retire les fichiers installés, les raccourcis, la clé ; **ne touche jamais aux données utilisateur** (`%LOCALAPPDATA%\Space3D` : réglages, disposition, journal, sauvegarde automatique) ni aux fichiers que l'utilisateur aurait mis dans le dossier d'installation (`RMDir` sans `/r`).
- **CRT statique** (`-C target-feature=+crt-static`, fixé par `build.ps1` pour ce seul build) : Windows 11 n'a pas le redistribuable VC++ par défaut ; l'exe n'en a pas besoin.
- **Sous-système Windows en release** (`#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]`) : pas de console derrière la fenêtre. Les erreurs vont déjà dans `space3d.log` (`App::fail`).
- **Version** lue dans `[workspace.package]` de `Cargo.toml` (une seule source) ; sortie `out/Space3D-<version>-setup.exe`.
- **CI** : `.github/workflows/windows-installer.yml` (sur changement de `packaging/windows/**`, push sur `main`, manuel) construit l'installeur puis `smoke.ps1` l'installe et le désinstalle en silence en vérifiant fichiers, raccourci, clé de registre, nettoyage ; l'installeur est déposé en artefact. La CI de release (P10.3) réutilisera `build.ps1`.
### Conséquences
- Pas d'icône dans l'exe ni d'association de fichier `.space3d` : l'appli n'ouvre pas encore un fichier passé en argument ; une association ouvrirait une fenêtre vide. À faire avec une phase « ouvrir depuis la ligne de commande ». Pas de signature de code (SmartScreen avertira).
- Les mentions légales des dépendances (MIT / Apache / BSD demandent de redistribuer leur texte) ne sont pas encore générées : installeur = `LICENSE` + `NOTICE` seulement. À faire avant toute publication (P10.3, par exemple `cargo-about`).
- Non éprouvé : l'installeur n'a jamais tourné sur un vrai Windows 11 (voir PROGRESS).

## ADR-0213 — Linux : AppImage d'abord (P10.2)
### Contexte
P10.2 propose « Flatpak / AppImage et/ou RPM ». L'exécutable est autonome (shaders, textes, vignettes embarqués) et ne lie que `libc` / `libm` / `libgcc_s` : Vulkan, Wayland, X11, xkbcommon et le portail de fichiers sont chargés **à l'exécution** depuis le système (pilote GPU de la machine, indispensable). Sur la machine de dev : `appimagetool` et `flatpak-builder` présents, pas de `rpmbuild`.
### Décision
- **Un AppImage x86_64**, **aucune dépendance Cargo** (outil de build : `appimagetool`, MIT). Raisons : un seul fichier, aucun bac à sable à configurer (le Flatpak demande un accès GPU / fichiers à régler et des sources Cargo vendorisées hors ligne), vérifiable en entier ici. Flatpak et RPM restent à faire si le besoin se confirme (voir ROADMAP).
- `packaging/linux/` : `build-appimage.sh` (version lue dans `Cargo.toml`, build release, AppDir, sortie `out/Space3D-<version>-x86_64.AppImage`, `OIDN_DIR` pour embarquer `libOpenImageDenoise.so*` dans `usr/lib`, trouvée par `AppRun` via `LD_LIBRARY_PATH`), `space3d.desktop`, `space3d.metainfo.xml` (AppStream), `space3d.svg` (icône), `smoke.sh` (contenu + validité du lanceur ; `SMOKE_LAUNCH=1` lance vraiment l'appli 10 s).
- **Identité de fenêtre** : `space3d_platform::with_app_id` (`app_id` Wayland et `WM_CLASS` X11 = `space3d`, `winit` ajouté à `space3d-platform`, déjà dans l'arbre) pour que le bureau relie la fenêtre au lanceur et à l'icône ; un test vérifie que `.desktop` et `.metainfo.xml` disent la même chose.
- **CI** : `.github/workflows/linux-appimage.yml` sur Ubuntu 22.04 (glibc la plus ancienne visée : un AppImage a besoin au moins de la glibc de la machine qui l'a construit), smoke test sous Xvfb + pilote Vulkan logiciel.
### Conséquences
- Un AppImage construit sur Fedora récent ne démarrera pas sur une distribution à glibc plus ancienne : le construire en CI.
- Identifiant AppStream non « rdns » (`space3d`) et pas de page d'accueil : `appstreamcli` avertit ; à régler avec le Flatpak (id `org.…`) et la publication (P10.3).
- Pas de mise à jour automatique (zsync), pas de signature, pas d'intégration au menu sans outil tiers (AppImageLauncher) ; mentions légales des dépendances toujours à générer (P10.3).

## ADR-0214 — CI de release et mentions légales des dépendances (P10.3)
### Contexte
P10.1 / P10.2 produisent l'installeur Windows et l'AppImage dans deux workflows séparés (déclenchés par un changement de `packaging/`). Il manque : un pipeline qui les construit ensemble pour une version donnée, les dépose en un endroit où l'utilisateur les récupère, et les **mentions légales des dépendances** (MIT / Apache / BSD / MPL… obligent à redistribuer leur texte ; ADR-0212 et ADR-0213 les avaient repoussées à cette phase).
### Décision
- **`.github/workflows/release.yml`** : déclenché par un tag `vX.Y.Z` ou à la main. Jobs : `prepare` (tag = version de `Cargo.toml` via `scripts/release-version.sh`, `cargo deny`, génération des mentions), `linux` (Ubuntu 22.04, `build-appimage.sh` + `smoke.sh` avec lancement sous Xvfb), `windows` (`build.ps1` + `smoke.ps1`), `publish` (tags seulement : `SHA256SUMS.txt`, **version brouillon** de GitHub Releases avec installeur, AppImage et mentions). Le workflow ne publie jamais : c'est l'utilisateur qui publie le brouillon. Un lancement manuel construit et vérifie tout, rien n'est créé, les fichiers restent dans les artefacts du run. Relance d'un tag : les fichiers du brouillon existant sont remplacés.
- **Mentions légales : `cargo-about` 0.9.3** (MIT OR Apache-2.0), **outil de build uniquement, aucune dépendance Cargo** (installé en CI par `cargo install --locked`). `about.toml` (licences acceptées = liste `allow` de `deny.toml`, crates du workspace ignorées, cibles Linux + Windows, dépendances de dev / de build exclues), gabarit texte `packaging/notices/third-party.txt.hbs`, `scripts/notices.sh` → `out/THIRD_PARTY_LICENSES.txt` (une section par licence, avec la liste des crates, 6 674 lignes ≈ 322 Ko pour 352 crates). Une licence hors liste fait échouer la génération ; un test (`space3d-platform/tests/release_pipeline.rs`) garde `about.toml` et `deny.toml` identiques.
- **Les mentions sont obligatoires en release** : `build-appimage.sh` (`REQUIRE_NOTICES=1`) et `build.ps1` (`-RequireNotices`) refusent de construire sans le fichier, `smoke.sh` / `smoke.ps1` vérifient qu'il est dans l'AppImage / installé. Hors release (CI de packaging, essai local) le fichier est inclus s'il existe, sinon ignoré. Installé à côté de `LICENSE` / `NOTICE` (`usr/share/doc/space3d/` ; dossier d'installation Windows, retiré par le désinstalleur).
- **`appimagetool` épinglé** à la version 1.9.1 (au lieu de `continuous`) dans les deux workflows Linux.
- **Pas de signature** de l'installeur ni de l'AppImage, pas de mise à jour automatique, pas de numérotation automatique : la version se change à la main dans `Cargo.toml` (une seule source), puis tag `v<version>`.
### Conséquences
- Publier = bump de version, commit, `git tag vX.Y.Z`, push du tag, relire le brouillon, le publier. Le push est fait par l'utilisateur (CLAUDE.md).
- Les mentions couvrent les crates Rust ; OIDN (Apache-2.0, embarquée seulement si fournie à la main) et les pilotes GPU du système ne sont pas couverts : à traiter si OIDN est un jour embarquée par la CI.
- Les actions GitHub sont référencées par version majeure (`@v4`, `@v2`) et non par empreinte de commit.

## ADR-0215 — Scènes d'acceptation : des modèles de scène, pas de nouvelle fonction (E10.5)
### Contexte
Le MASTER_PROMPT demande de reproduire dans l'appli l'**esprit** de 3 images de référence : (1) méga-vaisseau sur désert sous deux lunes, (2) vaisseau rétro pictural à traînées orange, (3) mégapole au coucher du soleil avec un vaisseau en vol stationnaire. Les images ne sont **pas dans le dépôt** : on ne peut comparer qu'à leur description. L'appli sait déjà composer une scène en un pas d'annulation (Easy, villes, stations) et appliquer des looks de composition.
### Décision
- Une scène d'acceptation est un **modèle de scène** de la galerie (`TEMPLATES`) + un look du compositeur, rien de nouveau dans l'architecture. Une scène sans équivalent est ajoutée comme une famille de plus de `TemplateScene`.
- **Scène 1** : `TemplateScene::Desert` (`space3d-core/src/desert_scene.rs`, id `desert-megaship`) : un plan de sable (matériau rugueux), un vaisseau `cargo` du générateur à l'échelle d'un quartier (1 200 unités, plus de sections, de panneaux et de mâts), deux lunes, un soleil bas derrière la caméra, un brouillard poussiéreux, un ciel brun. `EasyNames.ground` (champ ajouté). La caméra est au sol et regarde le vaisseau en travers.
- **Scènes 2 et 3** : modèles existants (`courier` / `yacht` + look *Rétro Berkey* ; `megalopolis` + look *Mégapole au crépuscule*), à vérifier et à ajuster dans les phases suivantes.
- La vérification est un **rendu réel** dans l'appli (`SPACE3D_DEV_RENDER`) regardé par l'humain ou par moi, doublé de tests de composition (structure, échelle, annulation, déterminisme). Un test ne juge pas la beauté.
### Conséquences
- Le vaisseau du désert est le générateur de vaisseau agrandi : une coque lisse à panneaux, **sans mâts de train d'atterrissage, sans greebles denses ni modules** ; le sol est un **plan** (pas de dunes). C'est « l'esprit » en première version, pas la référence.
- `EasyNames` gagne un champ : tout code qui le construit à la main doit le remplir.

## ADR-0216 — Structure modulaire du vaisseau : colliers, trappes, pieds, nacelles (E10.5b)
### Contexte
Les images de référence (retrouvées par l'utilisateur, `docs/references/`) montrent des coques en **modules octogonaux** très détaillés, posées sur de vrais pieds, avec nacelles cylindriques. Le générateur de vaisseau (`space3d-gen`, ADR-0016+) fabriquait une coque lisse lofée avec quelques plaques : la scène 1 (ADR-0215) en était très loin.
### Décision
- **4 paramètres facultatifs** du générateur `ship`, tous à zéro par défaut (un vaisseau fait avant reste identique au bit près ; les 4 préréglages les nomment à zéro) : `modules` (0–8 **colliers**, anneaux légèrement plus gros entre les modules), `greebles` (0–1, **trappes et conduits** : chaque quad du dessus et des flancs est découpé en grille, chaque cellule peut porter une plaque de hauteur propre), `legs` (0–4 paires de **pieds** : pylône évasé + patin plat, le point le plus bas du maillage est un patin), `pods` (0–2 rangées de **nacelles** cylindriques sur les flancs).
- Code : `space3d-gen/src/ship_modules.rs`, bâti sur les sections et quads de la coque (suit toute silhouette) ; `plate` / `quad` de `ship_details.rs` passent `pub(crate)`. **Symétrie gauche/droite exacte** : tout est poussé en paire miroir, le dessus n'est découpé que sur sa moitié droite. Textes FR/EN.
- La scène du désert pose maintenant le vaisseau **sur ses pieds** (patin le plus bas à y = 0).
- Les préréglages Easy (`military`, `cargo`, `sleek`, `alien`) **ne changent pas** dans cette phase : leurs vignettes et les 16 modèles de la galerie restent ce qu'ils étaient.
### Conséquences
- Ni bande de couleur ni usure différenciée (il faudrait une nouvelle `Surface`, donc des matériaux et des textes), ni tourelles ni tours d'antennes élaborées : à faire.
- Densité de plaques : un grand vaisseau avec `greebles` = 1 a plusieurs milliers de faces ; non mesuré côté performance du rendu.
