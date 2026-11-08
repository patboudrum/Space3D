# Journal de passation

Une session neuve doit pouvoir reprendre avec `CLAUDE.md` + ce fichier. Ajouter une entrée après chaque phase.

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
