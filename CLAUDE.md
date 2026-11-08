# Space3D — agent guide

License: PolyForm Noncommercial 1.0.0 (ADR-0002; source-available, not OSI open source) — keep `LICENSE`/`NOTICE`, never add GPL/LGPL deps.
Desktop app (Windows 11 + Linux/Fedora KDE, Wayland+X11) to create sci-fi images: procedural modeling → scene → real-time + GPU path-traced render → compositing. Full spec: `docs/MASTER_PROMPT.md`. Stack rationale: `docs/TECH_PROPOSAL.md`, `docs/DECISIONS.md` (ADRs).

## Talking to the user
- User is a French speaker: **talk and write docs in French**. Code, identifiers, comments, commit messages in **English**.
- Be concise; no big code blocks in chat. Ask (short multiple choice, recommendation first) only for decisions that are genuinely theirs; otherwise pick a default, say it in one line, continue.

## Stack (ADR-0001)
Rust (pinned in `rust-toolchain.toml`, edition 2024) + **wgpu** + **egui** (egui-wgpu, egui_dock) + winit. Path tracer: WGSL compute + own BVH (primary), CPU/rayon (fallback), Intel OIDN denoise. UI toolkit is isolated in `space3d-ui`.

## Commands
| Task | Linux | Windows (PowerShell) |
|---|---|---|
| Full check (fmt, clippy, test, build, deny) | `./scripts/check.sh` | `./scripts/check.ps1` |
| Run app | `cargo run -p space3d-app` | same |
| Tests | `cargo test --workspace` | same |
| Lint | `cargo clippy --workspace --all-targets -- -D warnings` | same |
| Format | `cargo fmt --all` | same |

Dev machine: Fedora, AMD Radeon 890M (RADV) + `llvmpipe` (software Vulkan, use for GPU-less tests). Windows cannot be verified locally → say so explicitly in reports; CI (`.github/workflows/ci.yml`) covers it.

## Architecture map (see `docs/ARCHITECTURE.md`)
- `space3d-app` — binary `space3d`: window, main loop, wiring.
- `space3d-ui` — egui theme, docking, workspaces, panels, command palette.
- `space3d-core` — scene graph, commands + undo/redo, versioned project model.
- `space3d-mesh` — half-edge mesh, primitives, operators (extrude/inset/bevel/mirror/array/boolean).
- `space3d-gen` — seeded generators (framework, greebles, ships, buildings, cities, robots).
- `space3d-spacekit` — planets, rings, nebulae, asteroids, stars.
- `space3d-render` — real-time wgpu renderer, passes, offscreen export.
- `space3d-pathtracer` — BVH, GPU/CPU path tracer, denoising.
- `space3d-compositor` — node graph compositing, effects, looks.
- `space3d-io` — glTF/OBJ, PNG/JPEG/EXR, project files.
- `space3d-i18n` — Fluent FR/EN. `space3d-platform` — the ONLY place for OS-specific code, GPU capability detection.
- `shaders/` WGSL · `assets/` presets, looks, fonts, icons, `.ftl` · `tests/` golden images · `packaging/` installers.

## Code conventions
- Core crates (mesh, gen, spacekit, core, io, compositor) must NOT depend on egui/winit; keep them headless-testable.
- Generators are **deterministic by seed** (same seed + params ⇒ same output on every OS); use explicit PRNG (`rand_pcg`/`rand_chacha`), never thread RNG or hash-map iteration order.
- Files < 400 lines; modules decoupled so a phase never needs unrelated code. Public items documented (`missing_docs` is a warning).
- Errors: `thiserror` in libs, `anyhow` in app; never fail silently; user-visible errors go through UI + log (`tracing`).
- Long tasks run off the UI thread with progress + cancel. All scene edits go through undo-able commands.
- UI strings only via i18n keys (FR + EN). No hard-coded user-facing text.
- Large-scale scenes: f64 on CPU, camera-relative rendering, reversed-Z.
- Never copy code from the Blender add-ons referenced in the spec (licensing); write own algorithms.
- Dependencies: pin versions, permissive licenses only (MIT/Apache/BSD/MPL; no GPL/LGPL), `cargo deny`. Tell the user (name, license, why) before adding any heavy dependency.

## Phase protocol (every phase)
1. Read `CLAUDE.md`, `docs/PROGRESS.md`, and only the current phase in `docs/ROADMAP.md`. Targeted search only; no full-codebase reads.
2. Announce in French (3–5 lines): goal, files to touch, how to verify.
3. Implement **only that phase** (≲ 8 files, ≲ 500 lines). No drive-by refactors; extra work → add to ROADMAP.
4. Verify for real: build, tests, **launch the app**, screenshot/test render when possible. State explicitly what could not be verified (e.g. Windows).
5. Add/adjust tests (seed determinism, format round-trips, compositor nodes vs reference images).
6. Update `PROGRESS.md` (done / next / known issues / resume commands), `ROADMAP.md` checkboxes, `ARCHITECTURE.md` if boundaries moved. Commit: Conventional Commits, one commit per phase, branch per Step (`step-N-name`).
7. **Stop.** Report in French in ≤ 10 lines: done / verified / not verified / next phase. Wait for the user's "go".

## Do / Don't
- DO write an ADR in `docs/DECISIONS.md` for every major decision.
- DO handle performance and cross-platform issues in the phase that introduces them.
- DO degrade gracefully on missing GPU features; never crash.
- DON'T push to remotes; commit locally only. DON'T delete/overwrite the user's files without asking.
- DON'T change Steps in the roadmap without asking.
- Git identity is not configured globally: commit with `git -c user.name="boutinpatrick" -c user.email="patboudrum@hotmail.com" commit ...` unless the user has set it up.
- Commit trailer: `Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>`.
