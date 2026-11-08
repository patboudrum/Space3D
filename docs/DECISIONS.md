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
