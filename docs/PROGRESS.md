# Journal de passation

Une session neuve doit pouvoir reprendre avec `CLAUDE.md` + ce fichier. Ajouter une entrée après chaque phase.

## P1.2 — Thème, docking, 4 workspaces (2026-11-08) — branche `step-1-foundation`
- **Fait** : thème sombre (`theme.rs`), barre de workspaces Modélisation/Scène/Rendu/Composition + Ctrl+1..4, un `DockState` egui_dock par workspace (8 panneaux placeholder), bouton « Réinitialiser la disposition », barre d'état GPU. Layouts sauvegardés dans `layouts.json` (versionné, écriture atomique, repli sur défauts si fichier invalide), cf. ADR-0004. Outil dev `SPACE3D_SCREENSHOT=out.png`. Captures : `docs/screenshots/p1.2-{model,scene,render,composite}.png`.
- **Vérifié (Linux)** : `./scripts/check.sh` OK (dont `cargo deny`) ; 6 tests UI (layouts par défaut, aller-retour, reset, version/JSON invalides, shell headless dans les 4 workspaces) ; app lancée sous Wayland/RADV : layout sauvegardé à la sortie puis restauré (workspace actif inclus), fichier corrompu → défauts + warning, `llvmpipe` OK.
- **Non vérifié** : Windows/CI ; glisser-déposer d'onglets à la souris (non automatisable ici — la sérialisation après modification est couverte par test, pas le geste) ; ligne de bas d'écran 4K/HiDPI.
- **À valider par l'utilisateur** : jalon visuel de l'UI (captures ci-dessus ; ou `cargo run -p space3d-app`).
- **Suite** : P1.3 — viewport 3D (grille, caméra, capacités GPU).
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
