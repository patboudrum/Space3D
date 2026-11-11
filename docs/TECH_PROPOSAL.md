# Space3D — Proposition technologique (P0.1)

> Statut : **proposition, en attente de décision** (voir `DECISIONS.md` une fois le choix fait).
> Date de la recherche : 8 novembre 2026. Aucun code applicatif n'a été écrit.

## 1. Contexte et contraintes retenues

- Application de bureau **Windows 11 + Linux (Fedora KDE, Wayland + X11)**, même code source.
- GPU inconnus (NVIDIA / AMD / Intel) → détection des capacités, dégradation gracieuse, jamais de crash.
- Pipeline complet : modélisation procédurale → scène → rendu temps réel → path tracer GPU + débruitage → compositing → export (PNG/JPEG/EXR 16/32 bits jusqu'à 8K).
- Développement **par petites phases** (≲ 8 fichiers, ≲ 500 lignes) par un agent IA : la stack doit avoir des erreurs de compilation claires, des temps de build raisonnables, une bonne documentation, et rester testable sans interface (générateurs déterministes par seed).
- Machine de dev constatée : Fedora 44, **AMD Radeon 890M (Mesa RADV, Vulkan 1.4)** + `llvmpipe` (Vulkan logiciel, utile pour tests/CI sans GPU), Rust 1.98, GCC 16.2, CMake 4.3, Node 24, Python 3.14.

## 2. État de l'écosystème (recherche web, nov. 2026)

| Brique | Version / état constaté | Remarque |
|---|---|---|
| **wgpu** | 30.0.1 (22 août 2026), très actif (≈ 48 M de téléchargements) | Vulkan/DX12/Metal/GL. Lancer de rayons : **`ray_query` expérimental** (utilisable depuis un compute shader, BLAS/TLAS) ; **pas de ray-tracing pipelines**. v30.0.0 ajoute les BLAS AABB procéduraux. |
| **egui / egui-wgpu** | egui-wgpu 0.37.0 (15 oct. 2026), 0.36.x en août | Backend wgpu officiel. Cadence de release élevée (rupture d'API fréquente → pinner). |
| **egui_dock** | 0.21.1 (6 août 2026) | Docking à onglets/splits. Compatibilité exacte avec egui 0.37 **à vérifier en P1.1**. |
| **Slint** | 1.17 ; licences : GPLv3 / *Royalty-free* (attribution obligatoire) / commerciale | Interop wgpu présente mais marquée *unstable*. |
| **Qt** | 6.11 (mars 2026), 6.11.x en cours | LGPLv3 (liaison dynamique) ; outils/modules commerciaux au-delà. |
| **Godot** | 4.7 (18 juin 2026), MIT | Wayland + Vulkan solides ; premier support Vulkan RT (en progression). |
| **Bevy** | 0.19 (juin 2026) ; 0.20 annoncée oct. 2026 (source secondaire) | Éditeur officiel **non livré** ; *Feathers* = widgets d'éditeur, jeunes. |
| **Dear ImGui** | 1.92.9 (branche docking) | Multi-viewport **limité sous Wayland** (issue ouverte #9370). |
| **Tauri (Linux)** | WebKitGTK ; problèmes de rendu NVIDIA/DMABUF documentés | WebGPU sous WebKitGTK : **aucune confirmation fiable trouvée**. |
| **Electron/Chromium WebGPU Linux** | WebGPU Linux encore « expérimental » (flag Vulkan) selon la page d'état GPUWeb (mai 2026) | Firefox vise Linux en 2026. Statut Electron précis non confirmé. |
| **Intel OIDN** | 2.5.x (juin 2026), Apache 2.0 (source secondaire, à reconfirmer) | Débruiteur CPU + GPU (CUDA, HIP, SYCL, Metal). Crate Rust `oidn` (liaison dynamique). Interop graphique directe seulement CUDA/HIP → pour wgpu : readback CPU. |

Points **non vérifiés** (à lever pendant les phases concernées) : compatibilité egui_dock ↔ egui 0.37 ↔ wgpu ; maturité réelle de `ray_query` sous RADV/NVIDIA/Intel ; licence exacte des bibliothèques de booléens de maillage (P2.5) ; statut WebGPU d'Electron sous Linux.

## 3. Candidats évalués

| ID | Stack | Idée |
|---|---|---|
| **A** | **Rust + wgpu + egui (egui-wgpu, egui_dock)** | Un seul binaire, un seul langage, compute shaders WGSL pour génération / path tracing. |
| **A2** | Rust + wgpu + Slint | Variante A avec UI déclarative plus « jolie ». |
| **B** | C++20 + Qt 6 (QML/Widgets, QRhi/Vulkan) | UI native mature, intégration KDE parfaite. |
| **C** | C++ + Dear ImGui + Vulkan (ou bgfx) | Contrôle total, UI utilitaire. |
| **D** | Tauri ou Electron + TypeScript + Three.js/WebGPU (+ three-gpu-pathtracer) | UI web moderne. |
| **E** | Python + PySide6 + moderngl / wgpu-py | Prototypage rapide. |
| **F** | Godot 4.7 comme hôte (GDScript/C#/gdext Rust) | Éditeur, UI, rendu temps réel fournis. |

Écartés d'emblée : **Bevy** (éditeur/UI d'outil encore immatures, API qui bouge à chaque release, moteur ECS orienté jeu — mais ses crates restent réutilisables) ; **Unity/Unreal** (licences, poids, non adaptés).

### 3.1 Notation (1 = mauvais, 5 = excellent ; pour « Risque », 5 = risque faible)

| Critère | A Rust+wgpu+egui | A2 +Slint | B C++/Qt6 | C C++/ImGui/Vk | D Web/Three | E Python/Qt | F Godot |
|---|:-:|:-:|:-:|:-:|:-:|:-:|:-:|
| UI moderne et belle | 3 | 4 | **5** | 2 | **5** | 4 | 4 |
| Facilité pour un agent IA (petits pas, erreurs claires, build) | 4 | 3 | 2 | 2 | **5** | **5** | 3 |
| Perf 3D / compute | 4 | 4 | **5** | **5** | 3 | 2 | 4 |
| Path tracing sur GPU inconnus | 4 | 4 | 4 | **5** | 3 | 3 | 3 |
| Windows 11 + Fedora/Wayland | 4 | 4 | **5** | 4 | 2 | 4 | **5** |
| Packaging (installeur Win, Flatpak/AppImage/RPM) | 4 | 4 | 3 | 4 | 3 | 2 | 4 |
| Licences (MIT/Apache/BSD/MPL privilégiées) | **5** | 2 | 3 | **5** | **5** | 3 | **5** |
| Maintenabilité long terme | 4 | 3 | 4 | 3 | 3 | 3 | 4 |
| Risque (5 = faible) | 3 | 2 | 3 | 3 | 2 | 3 | 3 |
| **Total /45** | **35** | 30 | 34 | 33 | 31 | 29 | 35 |

Lecture honnête : A, B et F sont proches. Le total brut ne tranche pas ; ce qui départage est (1) la maîtrise de la chaîne rendu/compositing dont tu as besoin de A à Z, (2) la testabilité en ligne de commande (générateurs/compositeur sans fenêtre), (3) la vitesse de développement par un agent.

### 3.2 Commentaires par candidat

- **A — Rust + wgpu + egui** : *pour* — un seul langage et un seul outil (`cargo`), erreurs de compilation très informatives (idéal pour un agent), pas de GC ni de comportement indéfini, wgpu abstrait Vulkan/DX12 et cible naturellement les GPU NVIDIA/AMD/Intel, WGSL identique partout, crates matures pour glTF/EXR/maths, tests headless faciles, licences MIT/Apache. *Contre* — egui donne par défaut une UI « outil » ; atteindre un rendu soigné demande un thème sur mesure (polices, icônes, espacements) ; pas de widgets avancés natifs (courbes, nœuds → à écrire ou via `egui_node_graph`/équivalent) ; écosystème egui/wgpu à cadence rapide (pinner les versions, mises à jour groupées) ; décorations de fenêtre côté client sous Wayland (rendu acceptable, KDE supporte `xdg-decoration`).
- **A2 — Slint** : UI plus jolie et déclarative, mais licence « royalty-free » avec **obligation d'attribution** (ou GPLv3) → en conflit avec ta préférence MIT/Apache/BSD ; interop wgpu *unstable* ; docking absent (à construire). Rejeté.
- **B — C++/Qt 6** : meilleure UI desktop et intégration KDE ; Qt est LGPL (liaison dynamique obligatoire, packaging à surveiller). Mais : toolchain lourde (CMake, moc, QML), compilations longues, erreurs C++/templates verbeuses, rendu Vulkan custom via QRhi (moins documenté que wgpu), UB possibles. Pour un agent qui travaille en petits pas, c'est le plus coûteux en itérations. Bon choix **si l'UI prime sur tout**.
- **C — C++/ImGui/Vulkan** : le plus de contrôle (vrai Vulkan RT/OptiX possibles) mais énormément de boilerplate Vulkan, UI utilitaire, docking multi-viewport limité sous Wayland. Pire rapport effort/résultat pour ce projet.
- **D — Web (Tauri/Electron)** : UI la plus riche et itérations les plus rapides ; mais WebGPU sous Linux reste fragile (WebKitGTK pour Tauri : non fiable ; Electron : dépend du Chromium embarqué et de flags Vulkan), limites mémoire GPU/buffers, EXR 32 bits, OIDN natif et gros maillages pénibles, Electron lourd. Contredit « GPU inconnus, ne jamais crasher » sur Linux. Rejeté pour le cœur rendu.
- **E — Python** : prototypage ultra rapide mais perf (génération de maillages/villes, compositing) et packaging (installeur Windows, Flatpak) risqués ; PySide6 = LGPL. Rejeté.
- **F — Godot 4.7** : donne gratuitement UI, viewport temps réel PBR, import/export glTF, Wayland/Vulkan, MIT. Mais : tu construirais un « outil dans un jeu » — path tracer et compositeur doivent passer par `RenderingDevice` (possible, moins contrôlable), coordonnées « planétaires » nécessitent un build double précision, format de projet/undo-redo/éditeur de maillage à greffer sur le scene tree, débogage de shaders custom moins direct. **La meilleure alternative si la vitesse vers un premier résultat visible prime sur le contrôle total.**

## 4. Rendu : primaire + repli

| Option | Portabilité GPU inconnus | Perf | Effort | Verdict |
|---|---|---|---|---|
| **Path tracer en compute shader WGSL (wgpu) avec BVH maison** | Excellente (tout GPU Vulkan/DX12, même iGPU) | Moyenne (≈ plusieurs × plus lent que le RT matériel) | Moyen | **Primaire** |
| Extensions Vulkan RT (`VK_KHR_ray_query`) — via wgpu `ray_query` expérimental ou `ash` | Moyenne (GPU RT requis : RDNA2+, RTX, Arc) | Très bonne | Moyen/Élevé (API expérimentale) | **Évolution future** derrière un feature flag, dans le même tracer |
| OptiX (NVIDIA) / HIP RT (AMD) | Verrouillé constructeur, SDK propriétaire/lourds | Excellente | Élevé ×2 (deux backends) | Rejeté |
| Embarquer un moteur existant (Cycles standalone / LuxCore, Apache 2.0) | Bonne (CUDA/HIP/oneAPI) | Excellente | Très élevé (build C++ énorme, FFI, intégration de nos passes/scènes) | Rejeté (perd le contrôle, packaging lourd) |
| Path tracer CPU (Rust + `rayon`, BVH partagé ; Embree en option) | Universelle | Faible | Faible/Moyen | **Repli** (GPU faible/absent, tests de référence) |

**Recommandation : primaire = compute-shader WGSL sur wgpu ; repli = même algorithme sur CPU (Rust, `rayon`).** Les deux partagent structures de scène, construction du BVH (SAH, côté CPU) et logique de matériaux, et un test de cohérence compare leurs images. Le **débruitage** : Intel OIDN (readback CPU → débruitage → re-upload ; entrées albedo+normal fournies par nos passes), avec un filtre à-trous maison en secours si la lib est absente.

Contraintes à anticiper : limites de buffers/bindings wgpu (pas de bindless → atlas / tableaux de textures), watchdog GPU Windows (TDR) → dispatch par tuiles, `llvmpipe` pour tests sans GPU. Échelle « vaisseau ↔ planète » : rendu relatif à la caméra, coordonnées f64 côté CPU, reversed-Z infini côté GPU (P4.7).

## 5. Stack recommandée (unique)

**Rust (stable, édition 2024) + wgpu + egui (egui-wgpu, egui_dock) + winit**

Justification : meilleur compromis entre vélocité de l'agent IA, robustesse (mémoire sûre, tests déterministes, build reproductible), contrôle total du pipeline rendu → compositing, portabilité GPU, licences permissives et packaging simple (binaire statique + OIDN dynamique). Le point faible (esthétique de l'UI) est borné et traité tôt : P1.2 est dédiée au thème, aux polices, aux icônes et au docking, avec un « test visuel » (capture d'écran) avant d'aller plus loin. Si tu juges ce résultat insuffisant, la couche UI est isolée dans une crate : le cœur (maillage, générateurs, rendu, compositeur) reste indépendant du toolkit.

### Risques principaux et mitigations

| Risque | Gravité | Mitigation |
|---|---|---|
| UI egui jugée trop « outil » | Moyenne | Thème sur mesure + P1.2 en jalon de validation visuelle ; UI isolée dans `space3d-ui`. |
| Ruptures d'API egui/wgpu (releases rapides) | Moyenne | Versions pinnées (`Cargo.lock` commité), mises à jour groupées dans une phase dédiée, `cargo deny`. |
| `ray_query` wgpu encore expérimental | Faible | Non requis : tracer compute + BVH maison ; RT matériel = optimisation ultérieure. |
| Perf du path tracer sur iGPU | Moyenne | Tuiles, résolution adaptative, preview temps réel ; repli CPU ; budget qualité par GPU détecté. |
| Booléens de maillage robustes (P2.5) | Moyenne | Évaluer Manifold (Apache 2.0, FFI) vs crate Rust pure ; ADR dédié avant la phase. |
| OIDN : distribution de la lib native | Faible | Liaison dynamique, binaires officiels embarqués au packaging ; filtre à-trous de secours. |
| Nodes/courbes de compositing absents d'egui | Faible | Widgets maison (éditeur de nœuds et de courbes), isolés. |
| Wayland : décorations/DPI | Faible | winit gère Wayland+X11 ; tests sur KDE ; `xdg-decoration`. |
| Build Windows non vérifiable depuis Fedora | Moyenne | CI GitHub Actions (Windows) en P0.3 ; cross-check explicite dans chaque rapport de phase. |

## 6. Structure de dépôt proposée

```
Space3D/
├─ Cargo.toml                 # workspace
├─ CLAUDE.md  docs/{TECH_PROPOSAL,DECISIONS,ROADMAP,PROGRESS,ARCHITECTURE}.md
├─ crates/
│  ├─ space3d-app/            # binaire : fenêtre, boucle, câblage
│  ├─ space3d-ui/             # thème, docking, workspaces, panneaux, command palette
│  ├─ space3d-core/           # scene graph, commandes + undo/redo, projet versionné
│  ├─ space3d-mesh/           # maillage half-edge, primitives, extrude/inset/bevel/mirror/array/boolean
│  ├─ space3d-gen/            # framework de générateurs (seed, schéma de paramètres), vaisseaux, villes, robots, greebles
│  ├─ space3d-spacekit/       # planètes, anneaux, nébuleuses, astéroïdes, étoiles
│  ├─ space3d-render/         # rendu temps réel (wgpu), passes, export hors-écran
│  ├─ space3d-pathtracer/     # BVH, tracer GPU (WGSL) + repli CPU, débruitage
│  ├─ space3d-compositor/     # graphe de nœuds, effets, looks
│  ├─ space3d-io/             # glTF, OBJ, PNG/JPEG/EXR, projet
│  ├─ space3d-i18n/           # fluent FR/EN
│  └─ space3d-platform/       # seul endroit avec du code spécifique à l'OS, détection GPU
├─ shaders/                   # WGSL (partagés render / pathtracer / compositor)
├─ assets/                    # presets, looks, LUT, polices, icônes, i18n (.ftl)
├─ tests/                     # golden images, round-trips
└─ packaging/{windows,linux}/ # NSIS/WiX, Flatpak, AppImage, RPM
```

## 7. Bibliothèques clés (versions à figer en P1.1)

| Rôle | Crate / lib | Licence |
|---|---|---|
| GPU | `wgpu` (30.x) + `naga` | MIT/Apache-2.0 |
| Fenêtre | `winit` | Apache-2.0 |
| UI | `egui`, `egui-wgpu`, `eframe` (ou intégration winit directe), `egui_dock` | MIT/Apache-2.0 ; MIT |
| Gizmos | `transform-gizmo-egui` (ou équivalent) | MIT/Apache-2.0 |
| Maths | `glam` (f32) + `glam` f64 / `DVec3` pour les grandes échelles | MIT/Apache-2.0 |
| Parallélisme | `rayon` | MIT/Apache-2.0 |
| RNG déterministe | `rand` + `rand_pcg`/`rand_chacha` | MIT/Apache-2.0 |
| Bruit procédural | `noise` ou implémentation maison (WGSL + Rust) | MIT/Apache-2.0 |
| glTF | `gltf` | MIT/Apache-2.0 |
| OBJ | `tobj` | MIT |
| Images | `image`, `exr` (OpenEXR 16/32 bits) | MIT/Apache-2.0 ; BSD-3 |
| Débruitage | `oidn` (Intel OIDN 2.5) | Apache-2.0 |
| Booléens | `manifold-rust` (portage pur Rust de Manifold, ADR-0013) | Apache-2.0 |
| Sérialisation | `serde`, `ron`/`serde_json` (+ `zstd` optionnel) | MIT/Apache-2.0 |
| i18n | `fluent` / `fluent-bundle` + `sys-locale` | Apache-2.0/MIT |
| Logs / erreurs | `tracing`, `thiserror`, `anyhow` | MIT/Apache-2.0 |
| Dialogues fichiers | `rfd` | MIT |
| Tests | `insta` (snapshots), `approx`, golden images maison | MIT/Apache-2.0 |
| Qualité | `clippy`, `rustfmt`, `cargo-deny` (licences) | — |

Aucune dépendance GPL/LGPL prévue. Seule dépendance native hors Rust : OIDN (Apache-2.0, liaison dynamique).

## 8. Effort relatif par Step (stack recommandée)

Unité : nombre de phases « une session » ; effort relatif S < M < L < XL ; risque technique.

| Step | Contenu | Phases | Effort | Risque |
|---|---|:-:|:-:|:-:|
| 0 | Recherche, décision, scaffold, CI | 3 | S | Faible |
| 1 | Fondation + UI (thème, docking, viewport, undo, projet, i18n) | 6 | L | Moyen (esthétique UI) |
| 2 | Modeleur (half-edge, extrude/inset/bevel, booléens, glTF/OBJ) | 7 | **XL** | Moyen-élevé (booléens, gizmos) |
| 3 | Générateurs (vaisseaux, villes, robots, greebles) | 8 | **XL** | Moyen (qualité visuelle) |
| 4 | Space kit (nébuleuses, planètes, anneaux, grandes échelles) | 7 | L | Moyen (précision numérique) |
| 5 | Matériaux & éclairage | 5 | M | Faible |
| 6 | Qualité temps réel (ombres, AO, bloom, TAA, passes) | 5–6 | L | Moyen |
| 7 | Path tracer (BVH, PBR, volumes, OIDN, passes, repli CPU) | 7 | **XL** | **Élevé** (perf, limites GPU) |
| 8 | Compositeur (graphe, glare, grading, masques, looks, EXR) | 8 | L | Moyen |
| 9 | UX (mode Easy, templates, palette de commandes) | 6 | M | Faible |
| 10 | Packaging & release | 4 | M | Moyen (Windows non testé localement) |

Total ≈ 65 phases. Chemin critique : Step 1 → 2 → 3 (premiers vaisseaux visibles), en parallèle logique Step 4/7 pour la qualité visuelle.

## 9. Recommandation

**A — Rust + wgpu + egui** ; alternatives dans l'ordre : **F (Godot 4.7)** si tu préfères voir des résultats vite au prix du contrôle, **B (C++/Qt 6)** si l'UI native prime, **D (Web)** déconseillé sous Linux pour le cœur de rendu.

## Sources

- [wgpu releases (GitHub)](https://github.com/gfx-rs/wgpu/releases) · [wgpu sur crates.io](https://crates.io/crates/wgpu) · [egui-wgpu](https://crates.io/crates/egui-wgpu) · [egui_dock](https://crates.io/crates/egui_dock)
- [Slint — licence royalty-free](https://slint.dev/agreements/slint-royalty-free-license.pdf)
- [Annonce Qt 6.11](https://lists.qt-project.org/pipermail/development/2026-March/047011.html)
- [Tauri — problèmes graphiques Linux](https://v2.tauri.app/develop/debug/linux-graphics/) · [GPUWeb — état d'implémentation](https://github.com/gpuweb/gpuweb/wiki/Implementation-Status)
- [Dear ImGui #9370 (multi-viewport Wayland)](https://upd.dev/ocornut/imgui/issues/9370)
- [Intel OIDN](https://github.com/RenderKit/oidn) · [crate `oidn`](https://docs.rs/oidn)
- [Godot 4.7 (Phoronix/GamingOnLinux)](https://gamingonlinux.com/2026/06/godot-engine-4-7-is-out-bringing-a-new-asset-store-hdr-support-steam-frame-support) · [Bevy 0.19](https://gamefromscratch.com/bevy-0-19-released/)
