# Journal de passation

Une session neuve doit pouvoir reprendre avec `CLAUDE.md` + ce fichier. Ajouter une entrée après chaque phase.

## P1.5 — Sauvegarde/chargement projet (2026-11-08) — branche `step-1-foundation`
- **Fait** : format `.space3d` (JSON versionné, `format` + `version`, ADR-0007) : modèle et migrations dans `space3d-core/project.rs` (`scene_to_json` / `scene_from_json`, chaîne `MIGRATIONS` vide pour l'instant, rejets typés `ProjectError`) ; `space3d-io` : `save_project` (écriture atomique) / `load_project` ; UI : menu Fichier (Nouveau / Ouvrir / Enregistrer / Enregistrer sous, Ctrl+N/O/S/Maj+S), `*` dans le titre de la fenêtre, confirmation avant d'abandonner des modifications, dialogue à champ de chemin + liste des projets de `Documents/Space3D`. Outil dev : `SPACE3D_OPEN_PROJECT=fichier` ouvre un projet au démarrage ; `SPACE3D_PROJECTS_DIR` change le dossier proposé. Capture : `docs/screenshots/p1.5-open-project.png`.
- **Vérifié (Linux)** : `./scripts/check.sh` OK (fmt, clippy, tests, build, deny) ; 12 tests core (aller-retour exact : transformations f64, noms Unicode, ordre des enfants, compteur d'ids après undo ; ancien/récent/étranger/tronqué/incohérent rejetés ; migrations en chaîne, échec ou absence de migration), 6 tests io sur disque (aller-retour, dossiers créés, échec d'écriture sans toucher l'ancien fichier, NaN refusé sans écrire, fichier absent/binaire/version 99), 11 tests UI (dirty, Ctrl+S, Entrée/Échap dans le dialogue, liste des projets, confirmation, chargement) ; app lancée sous Wayland/RADV : projet à 4 nœuds ouvert (hiérarchie correcte), projet « version 99 » refusé avec message dans la barre d'état et le log, scène inchangée.
- **Non vérifié** : Windows/CI ; clics souris réels dans le menu Fichier et le dialogue (non automatisable ici ; Entrée/Échap/raccourcis simulés par tests egui) ; enregistrement dans la vraie app (couvert par tests io + tests UI, pas de script de capture) ; titre de fenêtre vu par le compositeur.
- **Suite** : P1.6 — réglages + i18n FR/EN + logs (+ autosave de base) ; l'autosave pourra réutiliser `save_project`.
- **Problèmes connus** : pas de confirmation à la fermeture de la fenêtre si modifications non enregistrées (à traiter avec l'autosave, P1.6) ; pas de sélecteur de fichiers natif (cf. ADR-0007) ; message d'erreur de la barre d'état tronqué si le chemin est long ; « dirty » = modifié depuis l'enregistrement, même si un undo revient à l'état sauvegardé ; undo non sauvegardé ; textes FR en dur dans `strings.rs` jusqu'à P1.6.
- **Reprendre** : `cd /data/Devel/PROJETS_VIBE/Space3D && git switch step-1-foundation && ./scripts/check.sh && cargo run -p space3d-app`

## P1.4 — Scene graph + undo/redo (2026-11-08) — branche `step-1-foundation`
- **Fait** : `space3d-core` : `Scene` (arène, ids stables, transforms f64, `world_matrix`), trait `Command` + `History` (piles, profondeur 500), commandes `AddNode/RemoveNode/RenameNode/SetTransform/ReparentNode` ; cf. ADR-0006. UI : panneau Hiérarchie (arbre, sélection, double-clic = renommer, menu contextuel, + Cube / + Groupe / Supprimer), boutons Annuler/Rétablir dans la barre du haut, Ctrl+Z, Ctrl+Y / Ctrl+Maj+Z (ignorés pendant la saisie de texte), erreurs d'édition loguées + affichées dans la barre d'état. La scène démarre avec un « Cube » (état initial, non annulable). Capture : `docs/screenshots/p1.4-outliner.png`.
- **Vérifié (Linux)** : `./scripts/check.sh` OK ; 12 tests d'intégration core (aller-retour add/remove/rename/transform/reparent, ordre et ids restaurés, cycle refusé sans trace dans l'historique, redo purgé, profondeur bornée, déterminisme) ; 4 tests UI (raccourcis Ctrl+Z/Y/Maj+Z via événements egui, édition → undo → redo, erreur signalée) ; app lancée sous Wayland/RADV, workspace Scène, capture contrôlée.
- **Non vérifié** : Windows/CI ; clics souris réels dans la Hiérarchie (menu contextuel, double-clic, saisie du nom : non automatisable ici) ; focus clavier pendant le renommage (le garde `egui_wants_keyboard_input` n'est pas testé).
- **Suite** : P1.5 — sauvegarde/chargement projet (format versionné + migrations) : la `Scene` devra devenir sérialisable (ids, `next_id`).
- **Problèmes connus** : le cube du viewport est toujours le cube de démo, non lié aux nœuds de la scène (Step 2) ; pas de glisser-déposer pour re-parenter (commande `ReparentNode` testée, UI = « Placer à la racine » seulement) ; pas de fusion de commandes ; textes FR en dur dans `strings.rs` jusqu'à P1.6.
- **Reprendre** : `cd /data/Devel/PROJETS_VIBE/Space3D && git switch step-1-foundation && ./scripts/check.sh && cargo run -p space3d-app`

## P1.3 — Viewport 3D (2026-11-08) — branche `step-1-foundation`
- **Fait** : viewport rendu hors-écran par `space3d-render` (grille infinie à 3 niveaux, axes X rouge / Z bleu, cube éclairé posé sur le plan, caméra orbite f64 relative à l'œil, reversed-Z, shaders dans `shaders/`), affiché dans le panneau « Vue 3D » ; gestes : clic milieu / Alt+clic = orbite, Maj = déplacement, molette = zoom, Début = reset ; `space3d_platform::GpuCapabilities` loguées au démarrage ; cf. ADR-0005. Captures : `docs/screenshots/p1.3-viewport-{radv,llvmpipe}.png`.
- **Vérifié (Linux)** : `./scripts/check.sh` OK (fmt, clippy, tests, build, deny) ; tests : caméra (pôles, zoom, pan, reversed-Z, précision à 1e9 unités), géométrie du cube, rendu hors-écran réel avec relecture de pixels (cube éclairé, axe rouge, positions de caméra extrêmes), gestes souris simulés dans egui, capacités GPU ; app lancée sous Wayland/RADV, X11 (XWayland) et `llvmpipe` forcé (rendu identique, avertissement « rasteriseur logiciel » loggé).
- **Non vérifié** : Windows/CI (DX12) ; gestes à la **vraie souris/pavé tactile** (non automatisable ici : couvert par tests egui simulés, pas le geste réel) ; comportement HiDPI ; redimensionnement interactif de la fenêtre.
- **Suite** : P1.4 — scene graph + commandes undo/redo *(fait, voir ci-dessus)*.
- **Problèmes connus** : pas de MSAA (arêtes du cube crénelées) ; une seule caméra partagée entre workspaces ; le cube est du code de démonstration (`cube.rs`, `globals.rs`) à remplacer par les maillages de scène ; aide des gestes affichée en dur (i18n en P1.6).
- **Reprendre** : `cd /data/Devel/PROJETS_VIBE/Space3D && git switch step-1-foundation && ./scripts/check.sh && cargo run -p space3d-app` (forcer le GPU logiciel : `SPACE3D_ADAPTER=llvmpipe`).

## P1.2 — Thème, docking, 4 workspaces (2026-11-08) — branche `step-1-foundation`
- **Fait** : thème sombre (`theme.rs`), barre de workspaces Modélisation/Scène/Rendu/Composition + Ctrl+1..4, un `DockState` egui_dock par workspace (8 panneaux placeholder), bouton « Réinitialiser la disposition », barre d'état GPU. Layouts sauvegardés dans `layouts.json` (versionné, écriture atomique, repli sur défauts si fichier invalide), cf. ADR-0004. Outil dev `SPACE3D_SCREENSHOT=out.png`. Captures : `docs/screenshots/p1.2-{model,scene,render,composite}.png`.
- **Vérifié (Linux)** : `./scripts/check.sh` OK (dont `cargo deny`) ; 6 tests UI (layouts par défaut, aller-retour, reset, version/JSON invalides, shell headless dans les 4 workspaces) ; app lancée sous Wayland/RADV : layout sauvegardé à la sortie puis restauré (workspace actif inclus), fichier corrompu → défauts + warning, `llvmpipe` OK.
- **Non vérifié** : Windows/CI ; glisser-déposer d'onglets à la souris (non automatisable ici — la sérialisation après modification est couverte par test, pas le geste) ; ligne de bas d'écran 4K/HiDPI.
- **À valider par l'utilisateur** : jalon visuel de l'UI (captures ci-dessus ; ou `cargo run -p space3d-app`).
- **Suite** : P1.3 — viewport 3D (grille, caméra, capacités GPU) *(fait, voir ci-dessus)*.
- **Problèmes connus** : textes FR en dur dans `strings.rs` jusqu'à P1.6 ; menus contextuels d'egui_dock en anglais (traductions à brancher en P1.6) ; panneaux non fermables, pas de menu « Panneaux » (ajouté au besoin).
- **Reprendre** : `cd /data/Devel/PROJETS_VIBE/Space3D && git switch step-1-foundation && ./scripts/check.sh && cargo run -p space3d-app` (config isolée : `SPACE3D_CONFIG_DIR=/tmp/x`).

## P1.1 — Fenêtre egui + wgpu (2026-11-08) — branche `step-1-foundation`
- **Fait** : fenêtre winit 0.30 + wgpu 30 + egui 0.36 (`space3d-app` : `main.rs`, `app.rs`, `gpu.rs` ; `space3d-ui` : thème sombre + panneau placeholder) ; versions gelées dans `[workspace.dependencies]` (ADR-0003, egui 0.36 car egui_dock 0.21 l'exige) ; logs `tracing` ; test UI headless ; capture `docs/screenshots/p1.1-wayland.png`.
- **Vérifié (Linux)** : `./scripts/check.sh` OK ; app lancée sous **Wayland** (RADV) et **X11** (XWayland), plus `llvmpipe` forcé ; sortie propre (5 lancements Wayland sans crash).
- **Non vérifié** : Windows (build, DX12/Vulkan) et CI GitHub (pas de remote). `cargo deny` installé et vert localement (3 ajustements dans `deny.toml`, cf. ADR-0003).
- **Suite** : P1.2 — thème moderne, docking (egui_dock), 4 workspaces ; textes via i18n à partir de P1.6 (le panneau actuel n'affiche que marque + infos GPU).
- **Problèmes connus** : segfault Wayland si l'état egui est détruit après la boucle d'événements (corrigé dans `exiting`, cf. ADR-0003) ; pas de redessin tant qu'aucun événement n'arrive (normal, egui réactif).
- **Reprendre** : `cd /data/Devel/PROJETS_VIBE/Space3D && git switch step-1-foundation && ./scripts/check.sh && cargo run -p space3d-app`

## P0.3 — Scaffold dépôt (2026-11-08) — branche `step-0-discovery`
- **Fait** : workspace Cargo (12 crates vides + binaire `space3d`), `rust-toolchain.toml` (1.98.0), `rustfmt.toml`, lints workspace, `deny.toml`, `.gitignore`, `scripts/check.sh` + `check.ps1`, `.github/workflows/ci.yml` (Ubuntu + Windows + cargo-deny), `CLAUDE.md`, `ROADMAP.md`, `ARCHITECTURE.md`.
- **Vérifié (Linux)** : `cargo fmt --check`, `clippy -D warnings`, `cargo test`, `cargo build`, `cargo run -p space3d-app` OK.
- **Non vérifié** : build Windows et workflow CI (pas de remote, pas de Windows) ; `cargo deny` (non installé localement).
- **Suite** : P1.1 — fenêtre egui + wgpu ; figer et vérifier ensemble les versions wgpu 30.x / egui(-wgpu) 0.37 / egui_dock / winit ; installer éventuellement `cargo-deny`.
- **Problèmes connus** : identité git non configurée (commits avec `-c user.name/email`) .
- **Reprendre** : `cd /data/Devel/PROJETS_VIBE/Space3D && git switch step-0-discovery && ./scripts/check.sh`

## Licence (2026-11-08) — branche `step-0-discovery`
- **Fait** : ADR-0002 (PolyForm Noncommercial 1.0.0), `LICENSE` (texte officiel), `NOTICE`, champ `license` dans le workspace et les crates.
- **À faire par l'utilisateur** : confirmer le nom du titulaire du copyright (`NOTICE`) ; décider si les images produites peuvent être utilisées commercialement.
