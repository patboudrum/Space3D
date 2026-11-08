# MASTER PROMPT — Space3D

## 0. How to talk to me
- I am a French-speaking developer. **Talk to me in French** (questions, explanations, progress reports, documentation meant for me). Keep code, identifiers, commit messages and code comments in **English**.
- The app UI must be translatable (French + English at minimum, via an i18n system from day one; default to the OS language).
- Be concise. Don't paste large code blocks in chat; write them to files.
- When a decision is genuinely mine to make (technology, scope, UX trade-off), **ask me** with a short multiple-choice question and give your recommendation first. Otherwise pick a sensible default, tell me in one line, and continue.

## 1. Mission
Build **Space3D**: a modern, easy-to-use **desktop application** to create **science-fiction images**. One app, one workflow:

1. **Model** — generate and edit 3D assets (spaceships, buildings/megastructures/cities, robots, greebles).
2. **Compose a scene** — place assets, planets, lights, cameras, space backgrounds.
3. **Render** — real-time viewport first, then a high-quality GPU path tracer for final images.
4. **Composite** — post-process render passes into the final image (glow, streaks, color grading, painterly looks…).

Target platforms: **Windows 11** and **Linux (primary dev machine: Fedora KDE Plasma, Wayland + X11)**. Both must build and run from the same codebase. Machines have unknown GPUs (NVIDIA / AMD / Intel): detect capabilities at startup, degrade gracefully (e.g. CPU fallback or lower quality), never crash on missing features.

## 2. What the final images look like (visual targets)
I attached 3 reference images; study them and treat them as **acceptance targets** for the finished app:
1. **Hard-surface mega-vessel on an alien desert** — huge modular hull made of segmented panels, dense greebles, antennas, landing struts, haze, large planets/moons in the sky.
2. **Retro painterly spaceship** (Syd Mead / John Berkey look) — smooth cream hull with colored stripes, strong motion streaks/trails in warm orange/red, a planet behind, rich color grading, painterly feel.
3. **Dense sci-fi megacity** — kitbashed towers, huge curved megastructures, a hovering ship, warm sunset sky, volumetric clouds/haze, cinematic grading.

## 3. Features the app must eventually have
Inspired by 3 attached screenshots of Blender add-ons. **Implement your own algorithms; never copy code from those add-ons (licensing).**

- **Spaceship Generator**: from a simple low-poly blockout (or fully random from a seed) → detailed ship: hull segmentation, extruded panels, greebles, antennas, hangars, engines with emissive glow, window/light strips (orange emissive accents), left/right symmetry, style presets (military, industrial cargo, sleek/retro, alien), seed + parameter sliders, "re-roll" and lock/unlock parameters.
- **Greebles / kitbash engine**: scatter/instance detail parts on selected faces of any mesh (density, scale, style, seed).
- **Building / megastructure / city generator**: towers, arcs, bridges, modular blocks, street-level density, city-scale instancing (must stay fast via instancing/LOD).
- **Robot generator**: parametric humanoid/mech/drone builder from parts library.
- **Procedural Space Kit (20+ assets)**: planets (terrain/gas giants/ice, atmosphere glow, clouds, city lights on night side), rings (Saturn-like), moons, asteroid fields/belts, suns/stars with flares, space stations, debris.
- **Space Nebula / procedural world shader**: procedural nebulae (volumetric-looking noise-based colors), starfields (varied magnitude/color), galaxies; editable palette, seed, density, glow. Usable as the scene's world background and as lighting.
- **Basic mesh editing (light)**: primitives, transform gizmos, select (object/face), extrude, inset, bevel, mirror, array, boolean, merge, simple UV/triplanar mapping. Not a full Blender clone.
- **Materials**: PBR (metal/rough/emissive), procedural hull plating, panel lines, wear/dirt, paint presets, emissive light maps.
- **Scene**: cameras (focal length, DOF), sun/area/point lights, atmosphere/fog, scale from "ship" to "planet" (use a numerically robust scale strategy, e.g. camera-relative rendering / reversed-Z / large-world coordinates).
- **Render**: (a) real-time PBR viewport with bloom, shadows, AO, fog/atmosphere; (b) progressive **GPU path tracer** with denoiser for final renders; render passes (beauty, depth, normal, emission, object-ID masks, AO).
- **Compositor**: layer/node based, with live preview. Nodes/effects: glare/bloom, lens flare, directional streaks/motion trails, chromatic aberration, vignette, depth fog/haze, DOF blur, color grading (curves, LUT, split-toning), film grain, sharpen, blend modes, masks from ID passes, gradient overlays, painterly/stylize filter. Shipped **"Look presets"** (e.g. "Retro Berkey", "Cinematic hard-surface", "Sunset megacity").
- **Project & I/O**: save/load project file (versioned format), undo/redo everywhere, import/export glTF 2.0 + OBJ, export images PNG/JPEG/**OpenEXR (16/32-bit)** up to 8K, batch re-render.
- **UX**: modern dark theme (light theme optional), dockable panels, 4 workspaces (**Model → Scene → Render → Composite**), command palette / search, tooltips, keyboard shortcuts, thumbnails library of presets/templates, an **"Easy mode"** where a user can get a good-looking spaceship scene in ≤ 3 clicks, then refine in "Advanced mode". Interface must be fluid (never freeze: long tasks run in background with progress + cancel).

## 3b. Non-goals (for now)
Animation/timeline, physics simulation, full sculpting, texture painting, plugin marketplace, online services. Keep the architecture open to them but don't build them.

## 4. STEP 0 — Technology proposal (NO CODE YET)
You must **propose the best possible technology stack for this project**, and **let me choose before any application code is written**.

Procedure:
1. Research current options (use web search if available; check versions/maintenance status, Linux + Windows support, Wayland, packaging). Do not rely only on memory.
2. Evaluate at least **3–4 candidate stacks**. Non-exhaustive starting points (you may add or reject, with reasons):
   - **Rust + wgpu (Vulkan/DX12/Metal) + egui or Slint** (single binary, safe, compute shaders for generation/path tracing)
   - **C++ + Qt 6 (QML/Widgets) + Vulkan** (native KDE integration, mature, heavy toolchain)
   - **C++ + Dear ImGui + Vulkan/bgfx** (fast iteration, utilitarian UI)
   - **Tauri or Electron + TypeScript + Three.js/WebGPU (+ three-gpu-pathtracer)** (modern UI easiest, WebGPU maturity/perf limits on Linux to verify)
   - **Python + PySide6 + moderngl / Taichi / Vulkan bindings** (fastest to prototype, performance/packaging risks)
   - **Godot 4 (or similar engine) as host** (editor/UI/render free, but constrains custom path tracer/compositor)
3. Score each option on: modern & beautiful UI achievable · ease for an AI agent to write/debug in small steps (ecosystem docs, compile times, error messages) · 3D/compute performance · path tracing feasibility on unknown GPUs (Vulkan RT vs compute-shader tracer vs CPU fallback) · Windows 11 + Fedora KDE/Wayland support · packaging (Windows installer; Flatpak/AppImage/RPM) · library licensing (prefer MIT/Apache/BSD/MPL; flag GPL/LGPL implications) · long-term maintainability · risk.
3b. For the rendering side specifically, compare: wgpu/Vulkan compute path tracer, Vulkan ray-tracing extensions, OptiX/HIP (vendor-locked), embedding an existing open-source renderer, and a CPU path tracer fallback. Recommend one primary path + one fallback.
4. Write `docs/TECH_PROPOSAL.md` (in French): comparison table, your **single recommended stack** with justification, main risks and mitigations, proposed repository layout, list of key third-party libraries (with licenses), and an estimate of relative effort per roadmap step.
5. **Stop and ask me to choose** (use the AskUserQuestion tool: your recommendation first, then alternatives). Do not write application code until I answer.
6. Record my decision in `docs/DECISIONS.md` as an ADR (context, options, decision, consequences). Every later major decision gets a new ADR.

## 5. Working method — steps, phases, and context hygiene
The project is built in **Steps** (big milestones). Each Step is split into small **Phases** that fit in **one focused session** (target: a phase touches ≲ 8 files, ≲ 500 changed lines, and can be finished and verified before the context gets long).

**At the start of the project (after my tech choice), create:**
- `CLAUDE.md` (≤ 150 lines): project summary, chosen stack, build/run/test/lint commands for Windows and Linux, architecture map (one line per module), code conventions, the phase protocol below, and "do/don't" rules. Keep it current; it's what you'll re-read each session.
- `docs/ROADMAP.md`: all Steps and Phases as checkboxes, each with a one-sentence goal and a definition of done.
- `docs/PROGRESS.md`: a short handoff log. After every phase append: what was done, what's next, known issues, exact commands to resume. A fresh session must be able to continue from `CLAUDE.md` + `PROGRESS.md` alone.
- `docs/ARCHITECTURE.md`: module boundaries and data flow (kept brief and updated).

**Phase protocol (follow it every time):**
1. Read `CLAUDE.md`, `docs/PROGRESS.md`, and only the roadmap section for the current phase. Don't read the whole codebase; search targeted (grep/glob, subagents for broad exploration).
2. Announce in French (3–5 lines): phase goal, files you expect to touch, how you'll verify.
3. Implement **only that phase**. No drive-by refactors, no features from later phases. If you discover necessary extra work, add it to the roadmap instead.
4. Verify for real: build on the current OS, run unit tests, **launch the app** and check the feature works (take a screenshot or render a test image when possible). Fix problems before declaring done. If you couldn't verify something (e.g. Windows build), say so explicitly.
5. Add/adjust tests (geometry generators: deterministic by seed; file format round-trips; compositor nodes with reference images).
6. Update `PROGRESS.md` (and `ROADMAP.md` checkboxes, `ARCHITECTURE.md` if needed); **commit** (Conventional Commits, one commit per phase, on a branch per Step).
7. **Stop.** Report in French in ≤ 10 lines: done / verified / not verified / next phase. Then wait for my "go" (I may `/clear` the context between phases — that's expected and fine).

**Context-size rules:**
- Keep source files small (aim < 400 lines) and modules decoupled so a phase never requires reading unrelated code.
- Prefer a **vertical slice first** (end-to-end minimal version), then widen.
- Don't paste logs/files into chat unnecessarily; summarize.
- Pin dependency versions; no new heavy dependency without telling me (name, license, why).
- Performance and cross-platform issues are handled when they appear, in the phase that introduces them, not postponed to the end.
- Never delete or overwrite my files/work without asking. Don't push to remotes; commit locally only.

## 6. Roadmap (adjust the phase breakdown after the tech choice, ask me before changing Steps)
**Step 0 — Discovery & decision**: P0.1 research + `TECH_PROPOSAL.md` · P0.2 my decision + ADR · P0.3 repo scaffold, `CLAUDE.md`, `ROADMAP.md`, CI/build scripts for Linux & Windows.

**Step 1 — Foundation & UI shell**: P1.1 empty window builds and runs on Linux + Windows · P1.2 modern theme, docking layout, 4 workspaces · P1.3 3D viewport (grid, orbit/pan/zoom camera, GPU capability detection) · P1.4 scene graph + undo/redo command system · P1.5 project save/load (versioned) · P1.6 settings + i18n (FR/EN) + logging.

**Step 2 — Modeler core**: P2.1 mesh data structure + primitives · P2.2 selection + transform gizmos · P2.3 extrude/inset/bevel · P2.4 mirror/array · P2.5 booleans · P2.6 import/export glTF + OBJ · P2.7 basic materials assignment.

**Step 3 — Procedural generators**: P3.1 generator framework (seeded, parametric, UI auto-generated from parameter schema, re-roll/lock) · P3.2 greebles/kitbash engine + parts library · P3.3 spaceship generator v1 (hull blockout) · P3.4 spaceship v2 (panels, details, engines, lights, symmetry) · P3.5 ship style presets · P3.6 building/megastructure generator · P3.7 city scatter with instancing/LOD · P3.8 robot generator.

**Step 4 — Space kit**: P4.1 starfield + procedural nebula world shader · P4.2 procedural planets (surface) · P4.3 atmospheres + clouds · P4.4 rings + moons · P4.5 asteroid fields · P4.6 suns/stars + lens glow · P4.7 large-scale coordinates (ship ↔ planet scales).

**Step 5 — Materials & lighting**: P5.1 PBR material system + preset library · P5.2 procedural hull/panel/wear shaders · P5.3 emissive lights workflow · P5.4 lights/camera/DOF · P5.5 fog/atmosphere/volumetrics.

**Step 6 — Real-time render quality**: shadows, AO, bloom, TAA, high-res offscreen export, render passes.

**Step 7 — Path tracer**: P7.1 minimal progressive tracer (BVH, PBR) · P7.2 emissive + env lighting · P7.3 volumetrics/atmosphere · P7.4 denoiser · P7.5 passes (depth/normal/ID/emission) · P7.6 fallback path for weak GPUs/CPU · P7.7 background rendering with cancel/progress.

**Step 8 — Compositor**: P8.1 compositing graph engine + live preview · P8.2 glare/bloom/streaks · P8.3 color grading (curves/LUT) · P8.4 DOF/fog/vignette/chromatic aberration/grain · P8.5 masks from ID passes + blend modes · P8.6 painterly stylize · P8.7 Look presets · P8.8 EXR/PNG export.

**Step 9 — UX polish**: Easy mode wizard (≤ 3 clicks scene), templates & thumbnail library, onboarding/tooltips, shortcuts, command palette, performance pass, accessibility basics.

**Step 10 — Packaging & release**: Windows 11 installer, Linux packages (Flatpak/AppImage and/or RPM for Fedora), CI builds, user docs.

**Milestone acceptance scenes** (must be reproducible inside the app by the end): re-create the *spirit* of the 3 reference images — (1) desert mega-vessel under twin moons, (2) retro painterly ship with orange streaks, (3) sunset megacity with hovering ship.

## 7. Quality bar
- Beautiful, modern, uncluttered UI; sensible defaults; every generator produces a good result on first click.
- Deterministic generation by seed; reproducible renders.
- Responsive UI; heavy work off the UI thread; clear errors (never silent failures); crash-safe autosave.
- Clean, documented, tested code; no secrets; no network access required.
- Windows 11 and Fedora KDE are both first-class: no OS-specific code outside a thin platform layer.

## 8. Start now
Begin **Step 0 / P0.1 only**: read this prompt, check the (possibly empty) repository, research, write `docs/TECH_PROPOSAL.md`, then ask me (in French) which technology stack I choose. Write no application code before my answer.
