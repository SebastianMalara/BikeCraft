# BikeCraft Roadmap

Updated 13 December 2026 · Baseline: [`origin/main` (`18174649`)](https://github.com/SebastianMalara/BikeCraft/commit/18174649)

BikeCraft is moving to **one Rust + egui codebase** (`apps/bikecraft-egui`) delivered in **two ways**:

1. **Online** — static WebAssembly hosted on Cloudflare (and downloadable as a static folder to host on any web server).
2. **Native desktop apps** — standalone macOS, Linux, and Windows builds carrying native STEP export (Open CASCADE via `cadrum`), the `bikecraft` CLI, and the MCP server.

On 13 December 2026, the owner decided to retire the legacy JavaScript web Studio and the Python Self-hosted server edition. All six post-parity egui waves (Waves 1–6) are now merged on `main` (`18174649`). Immediate work switches Online to the egui build, ships unsigned native desktop packages (with Apple signing/notarization to follow), removes the retired legacy Studio and remaining Python consumers, and finishes the community parts-library study.

---

## Where We Are Now (Shipped on `main` `18174649`)

| Area | What is on `main` | Key issue links / references |
| --- | --- | --- |
| **Core engine & 1.6.x baseline** | Pure-Rust geometry, drawings, PDF/DXF/SVG exports (`crates/`), 6 interface languages (`it`, `en`, `de`, `es`, `fr`, `pt`), authored multi-station tube sections and materials, component-only exports, six brand-neutral metal starters, expanded drivetrain catalog (355 cassettes, 824 chainring sets), and the initial Alfine 11 / Equal stock-plate drivetrain lab slice. | [#175](https://github.com/SebastianMalara/BikeCraft/issues/175), [#181](https://github.com/SebastianMalara/BikeCraft/issues/181), [#182](https://github.com/SebastianMalara/BikeCraft/issues/182), [#183](https://github.com/SebastianMalara/BikeCraft/issues/183) (initial slice), [CHANGELOG.md](../../CHANGELOG.md) |
| **Unified Rust + egui app (U0–U5 + K1)** | Full three-workspace UI (`Project`, `Drawing`, `3D`) with floating panels, direct drawing edits, `bikecraft-host` project/import/undo layer, lazy WebAssembly export worker inside the 4.30 MB Brotli startup budget, native STEP export via `cadrum` + OCCT 8.0.2 (`bikecraft-cad`), initial Rust CLI + MCP server (`bikecraft-cli`, 84 registered tools), and the K1 planar full-suspension kinematics study. | [#253](https://github.com/SebastianMalara/BikeCraft/issues/253), [apps/bikecraft-egui/README.md](../../apps/bikecraft-egui/README.md), [native-step-occt.md](../deploy/native-step-occt.md), [k1-plan.md](k1-plan.md) |
| **Waves 1–3 (merged through 11 Dec)** | Bike wizard, CSV geometry import, browser revision archive, encrypted sharing, drivetrain configurator with gain ratio; fine frame features (bosses, cable ports, BB shells, vents, hole tables, 3D/STEP holes); per-joint joining methods (TIG, fillet brazing, lugs, bonding, sleeves, joint sheets); dropout DXF export, stock cut planning, tube labels, finished-frame inspection, seat-tube slots, gussets, reaming/facing allowance, and kickstand plates. | [#188](https://github.com/SebastianMalara/BikeCraft/issues/188), [#198](https://github.com/SebastianMalara/BikeCraft/issues/198)–[#200](https://github.com/SebastianMalara/BikeCraft/issues/200), [#224](https://github.com/SebastianMalara/BikeCraft/issues/224), [#237](https://github.com/SebastianMalara/BikeCraft/issues/237) ([#225](https://github.com/SebastianMalara/BikeCraft/issues/225)–[#231](https://github.com/SebastianMalara/BikeCraft/issues/231)), [#238](https://github.com/SebastianMalara/BikeCraft/issues/238) ([#232](https://github.com/SebastianMalara/BikeCraft/issues/232)–[#236](https://github.com/SebastianMalara/BikeCraft/issues/236)), [#239](https://github.com/SebastianMalara/BikeCraft/issues/239)–[#246](https://github.com/SebastianMalara/BikeCraft/issues/246) |
| **Wave 4 (merged 12–13 Dec)** | Audit P3 performance and hardening fixes, reusable project templates, coped tube ends on 2D sheets, combined all-wraps PDF, `seat_bb` miter wrap, bench-ready shop sheets and wraps, and the Online egui release driver. | Milestone 5 (8/8 closed): [#201](https://github.com/SebastianMalara/BikeCraft/issues/201), [#274](https://github.com/SebastianMalara/BikeCraft/issues/274), [#289](https://github.com/SebastianMalara/BikeCraft/issues/289)–[#291](https://github.com/SebastianMalara/BikeCraft/issues/291), [#293](https://github.com/SebastianMalara/BikeCraft/issues/293)–[#295](https://github.com/SebastianMalara/BikeCraft/issues/295), [#301](https://github.com/SebastianMalara/BikeCraft/issues/301) |
| **Wave 5 (merged 13 Dec)** | Workshop tube stock inventory, true holes/slots on curved and lofted tubes, cable-pull rear-shifting checks, mini tube-section sketcher and tube inspector, boolean-coped 3D/STEP tube ends, stay plan views, wrapped inspector layouts, partial CAD previews with refusal diagnostics, axial feature handles, plate previews, joining dimension guides, rider/shoe diagrams, and full miter/drill wrap coverage. | Milestone 6 (18 closed, 1 held): [#247](https://github.com/SebastianMalara/BikeCraft/issues/247), [#248](https://github.com/SebastianMalara/BikeCraft/issues/248), [#262](https://github.com/SebastianMalara/BikeCraft/issues/262)–[#268](https://github.com/SebastianMalara/BikeCraft/issues/268), [#270](https://github.com/SebastianMalara/BikeCraft/issues/270)–[#273](https://github.com/SebastianMalara/BikeCraft/issues/273), [#296](https://github.com/SebastianMalara/BikeCraft/issues/296)–[#298](https://github.com/SebastianMalara/BikeCraft/issues/298), [#300](https://github.com/SebastianMalara/BikeCraft/issues/300), [#302](https://github.com/SebastianMalara/BikeCraft/issues/302) |
| **Wave 6 (merged 13 Dec)** | Parametric size runs generated from any drawn frame (with per-size checks, previews, and workshop packs), paired down-tube shifter trunnion bosses with cable routing and lever clearance, optional measured leg segments and shoulder width, and the endurance-road starter miter fix. | Milestone 7 (4 closed, 2 open): [#299](https://github.com/SebastianMalara/BikeCraft/issues/299), [#303](https://github.com/SebastianMalara/BikeCraft/issues/303), [#305](https://github.com/SebastianMalara/BikeCraft/issues/305), [#307](https://github.com/SebastianMalara/BikeCraft/issues/307) |

---

## Next Steps (in Execution Order)

### 1. Online Cutover to egui *(In progress)*

- **Goal:** Serve only the egui WebAssembly app on BikeCraft Online and publish the matching static self-hostable bundle.
- **Scope:**
  - Build and stage `main` (`18174649`, Waves 1–6) via `scripts/release_online.py`, replacing the legacy JS Studio on Cloudflare (`bikecraft-online.jebysblog.workers.dev`).
  - Include the static-folder self-host download smoke (serving `dist/bikecraft-online/` from a generic static HTTP server with zero Python or backend API).
  - Land the four small Wave 6 polish fixes in [#308](https://github.com/SebastianMalara/BikeCraft/issues/308) either in the cutover patch or immediately after.
- **Gate / check:**
  - `python3 scripts/release_online.py --no-deploy --expect-commit <sha>` passes cleanly (manifest SHA-256 inventory, local Wrangler serve, Chromium open/edit/save/reopen, cold export-worker PDF download, startup recovery, privacy route, and Wrangler dry run).
  - Startup WASM stays within the 4,300,000 B Brotli budget (`apps/bikecraft-egui/tools/check-startup-size.sh`).
  - Post-deploy `scripts/release_online.py --live-only` passes and the previous Worker version ID is recorded for rollback.
- **Dependencies:** Waves 1–6 on `main` (done); Cloudflare deploy credentials and release window.

### 2. Native Desktop Apps — macOS, Linux, Windows *(2a in progress · 2b later)*

#### 2a. Unsigned development packages *(In progress)*

- **Goal:** Produce runnable native desktop bundles for macOS, Linux, and Windows that carry the egui app, built-in native STEP export (`cadrum` + OCCT 8.0.2), and the `bikecraft` CLI/MCP binary.
- **Scope:**
  - macOS: finalize unsigned `BikeCraft.app` / archive using `apps/bikecraft-egui/packaging/macos/build-app.sh` (source-built OCCT 8.0.2, ad-hoc signature for Apple Silicon, bundled LGPL 2.1 notices, corresponding OCCT + BikeCraft source, and relink instructions).
  - Linux and Windows: add matching packaging recipes (e.g. AppImage/tarball for Linux, portable zip/installer for Windows) bundling the `bikecraft` CLI/MCP executable and the same OCCT LGPL 2.1 corresponding-source and relink materials.
- **Gate / check:**
  - Clean build, launch, open/save/export, and 3D view verified on each target OS.
  - Native STEP parity gate passes on each target (`--verify-step` / `crates/bikecraft-cad/tests/step_parity.py`, matching `step_ocp` within 0.1% volume and zero invalid B-reps).
  - Every distributed native artifact passes the OCCT LGPL 2.1 + relink checklist in [docs/deploy/native-step-occt.md](../deploy/native-step-occt.md).
- **Dependencies:** `main` (`18174649`); build environments for macOS, Linux, and Windows.

#### 2b. Signing, notarization, and public distribution *(Later)*

- **Goal:** Ship signed, trusted native desktop releases without OS security warnings.
- **Scope:**
  - Sign and notarize the macOS universal app using the owner's Apple Developer account.
  - Decide and implement Windows code signing and Linux package publishing/checksums (plus an optional update check and release checksums).
- **Gate / check:**
  - `codesign --verify --deep --strict`, `spctl --assess`, and notarization staple verification pass on macOS; OCCT relink kit remains intact after signing.
  - Clean-machine install and launch checks pass on each shipped OS.
- **Dependencies:** Step 2a green; owner signing certificates/credentials and release sign-off.

### 3. Retire Legacy Web Studio and Remaining Python Consumers *(Next — Rust R & Rust 7)*

Follows Phases **R** and **7** of [docs/planning/full-rust-native.md](full-rust-native.md).

#### 3a. Remove legacy web Studio and Self-hosted server code (Rust R)

- **Goal:** Delete the retired JavaScript Studio, the Python Self-hosted HTTP/Docker stack, and obsolete experiments so only one UI and one web delivery pipeline exist.
- **Scope:**
  - Remove `src/bikecraft/studio_assets/` (154 files), `static_demo/` (5 files), `deploy/selfhost/` (Docker, Compose, archive launchers), legacy DOM Playwright smokes (`scripts/studio_*_smoke.cjs`, 96 files), Self-hosted release/packaging scripts (`scripts/release_selfhost.py`, `scripts/package_selfhost*.py`, `scripts/build_static_bundle.py`), `pilot/` (retired Leptos pilot), and `prototypes/` (Phase 0 prototypes).
  - Replace the legacy `scripts/verify-local.sh` wrapper with a Rust + egui + WebAssembly local verification gate (`cargo test`, `egui_kittest`, startup WASM budget, and Online bundle smoke).
  - Update deployment docs (`docs/deploy/online.md`, `docs/deploy/self-hosting.md`) to document the static self-host download and native apps.
- **Gate / check:**
  - Online build (`scripts/release_online.py --no-deploy`), static self-host smoke, and native desktop builds all pass with zero references to `studio_assets/`, `static_demo/`, or `deploy/selfhost/`.
- **Dependencies:** Step 1 (Online cutover live and verified) and Step 2a (native apps available for local CAD/CLI/MCP users).

#### 3b. Migrate or retire remaining Python consumers and oracle tests (Rust 7)

- **Goal:** Remove the Python runtime package (`src/bikecraft/`, 119 `.py` files) and Python test suite (`tests/`, 246 `.py` files) once every retained consumer lives in Rust.
- **Scope:**
  - Audit the remaining ~86 Python FastMCP/CLI tools not yet in `crates/bikecraft-cli` (84 of 170 tools are already ported; see [crates/bikecraft-cli/README.md](../../crates/bikecraft-cli/README.md)): drop server-only multi-user/relay tools that have no server edition, and port every retained local tool (archive, study documents, `.bcad`/CSV imports, catalog validation, brake evidence, and CAD/STEP builds) into `bikecraft-host`, `bikecraft-cad`, and `bikecraft-cli`.
  - Keep optional FreeCAD `.FCStd` generation running inside FreeCAD's own interpreter using a standalone plan JSON + worker script, with zero BikeCraft Python runtime (`full-rust-native.md` §5.1).
  - Freeze the 47 Python reference-oracle test suites into versioned JSON golden fixtures checked directly by Rust tests.
  - Remove `src/bikecraft/`, `pyproject.toml`, `requirements-dev.lock`, `hatch_build.py`, and `tests/*.py`.
- **Gate / check:**
  - Rust CLI/MCP golden suite passes against the frozen tool responses before Python removal.
  - All frozen-oracle parity fixtures pass under `cargo test --workspace` and `apps/bikecraft-egui` tests.
  - Repository builds, tests, and packages Online + native apps with no Python runtime dependency on the product path.
- **Dependencies:** Step 3a (legacy Studio/Self-hosted removed) and owner confirmation of which server-era MCP tools (e.g. relay/public archive) are dropped versus ported.

### 4. Community Parts Library & PR Contributions *(Study in progress)*

- **Goal:** Enable frame builders to create custom parts locally and contribute verified components back to a community parts library via GitHub pull requests—from Studio, the `bikecraft` CLI, and MCP.
- **Scope:**
  - Complete the ongoing design study covering:
    - Versioned part/component schema (parametric geometry, datums, units, tolerances, provenance, and licensing/attribution rules).
    - Separation between private user libraries (local/browser storage) and the curated community repository library.
    - Automated validation rules (schema, datum integrity, provenance/license checks, collision/envelope sanity) runnable locally via `bikecraft` CLI, MCP tools, and PR checks.
    - End-to-end contribution workflow: author or import a part in Studio/CLI/MCP, validate it, export a PR-ready bundle, and review/merge it cleanly without inflating Online's 4.30 MB Brotli startup WASM budget (lazy catalog/index loading).
- **Gate / check:**
  - Study document reviewed and approved by the owner with an explicit schema contract, governance/licensing rules, validation spec, and phased implementation plan before coding starts.
- **Dependencies:** Owner approval of the study; align CLI/MCP tool design with Step 3b so new tools ship directly in Rust `bikecraft-cli`.

### 5. Post-Cutover Quality & Web Accessibility *(Later)*

- **Goal:** Close remaining UX polish and screen-reader accessibility gaps on the unified egui app.
- **Scope:**
  - Complete [#308](https://github.com/SebastianMalara/BikeCraft/issues/308) if not already folded into Step 1 (trimmed Gravel size-run intersection checks, 1-decimal joint sheet formatting, non-splitting wrap revision IDs, translated family check line breaks).
  - Implement [#306](https://github.com/SebastianMalara/BikeCraft/issues/306) (screen-reader names, roles, states, and live-region status/error announcements in egui Studio; scope updated to Online + native, dropping the retired Self-hosted edition).
- **Gate / check:**
  - For `#308`: unit/integration tests covering all four items pass in `cargo test`.
  - For `#306`: UX-expert review approved before implementation; Chromium accessibility tree lists named buttons, inputs, and selects with states; VoiceOver (macOS) and Orca (Linux) announce actions and export errors distinctly; startup WASM stays ≤ 4,300,000 B Brotli.
- **Dependencies:** Step 1 (Online cutover) and UX design review for `#306`.

---

## Open GitHub Issues (Complete Inventory — 6 Open as of 13 Dec 2026)

Every currently open issue (`gh issue list --state open --limit 200`) is placed below. *No tracker changes are made by this document; closing or milestone moves are proposals for the owner.*

| Issue | Current milestone / labels | Placement | Rationale & next action |
| --- | --- | --- | --- |
| [#308 — Size run and workshop paper polish after the Wave 6 UX re-check](https://github.com/SebastianMalara/BikeCraft/issues/308) | Wave 6 · `enhancement`, `area:ui` | **Next** (Step 1 / Step 5) | Four small, concrete non-blocking polish fixes found on `18174649` (`size_run/engineering.rs`, `forms/officina.rs`, `miter_exports.rs`, `family_files.rs`). Fast win right after (or inside) Online cutover. |
| [#306 — Expose names, roles and status messages to screen readers in Studio](https://github.com/SebastianMalara/BikeCraft/issues/306) | Wave 6 · `enhancement`, `area:ui` | **Later** (Step 5) | Real WCAG 2.2 AA (4.1.2 / 4.1.3) gap on canvas-rendered egui Online. Needs UX review before implementation and must fit the 4.30 MB Brotli WASM budget. Update issue scope to Online + native (remove retired Self-hosted wording). |
| [#304 — SolidCraft 0.59.0 STEP round trip reopens some tubes as open shells](https://github.com/SebastianMalara/BikeCraft/issues/304) | *(none)* · `bug` | **Propose closing** | Upstream SolidCraft CLI 0.59.0 defect reproducible without BikeCraft. BikeCraft's primary STEP path is now native Rust `cadrum` + OCCT 8.0.2 (verified closed in both FreeCAD and OCP, [native-step-occt.md](../deploy/native-step-occt.md)), and the three failing integration tests live in the retiring Python Self-hosted CAD suite (Step 3b). Re-check only as an external dependency note when a newer SolidCraft CLI releases. |
| [#269 — Drag an existing chainstay bend in a Project plan view](https://github.com/SebastianMalara/BikeCraft/issues/269) | Wave 5 · `enhancement`, `backlog`, `area:geometry`, `area:ui` | **Backlog / held** *(needs owner authorization)* | Explicitly marked *"Backlog: do not develop until the user says."* Stay plan views landed in Wave 5 ([#266](https://github.com/SebastianMalara/BikeCraft/issues/266)); keep direct plan-view drag on hold until authorized. |
| [#183 — Epic: Advanced drivetrain lab](https://github.com/SebastianMalara/BikeCraft/issues/183) | *(none)* · `enhancement`, `backlog`, `P4` | **Backlog / held** *(needs owner authorization)* | The Alfine 11 and Equal stock-plate slice shipped in 1.6.0 and is ported in egui. Remaining sub-works (custom click-plate generation/export, deeper rear/front overshoot, mechanical indexing, derailleur-analysis integration) stay on hold until authorized. |
| [#22 — `[BC-022][P3]` Advanced analysis, rules and CNC postprocessor](https://github.com/SebastianMalara/BikeCraft/issues/22) | Future — Estensioni · `backlog`, `area:validation`, `P4` | **Backlog / held** *(needs owner authorization)* | Road UCI checks and virtual LinuxCNC interpreter/planner verification are on `main`. Broader UCI/ISO standards licensing, structural benchmarks, and real machine/fixture CNC qualification stay on hold until authorized. |

### Open GitHub Milestones — Housekeeping Proposals *(no changes made)*

| Milestone | Open / Closed | Proposal |
| --- | ---: | --- |
| [1 · v0.2 — Fondamenta verificabili](https://github.com/SebastianMalara/BikeCraft/milestone/1) | 0 / 6 | Close (all issues done). |
| [2 · v0.3 — Albarda assemblata e verificabile](https://github.com/SebastianMalara/BikeCraft/milestone/2) | 0 / 8 | Close (all issues done). |
| [3 · v0.4 — Progettazione e documentazione](https://github.com/SebastianMalara/BikeCraft/milestone/3) | 0 / 5 | Close (all issues done). |
| [5 · Wave 4: audit P3, copes, templates](https://github.com/SebastianMalara/BikeCraft/milestone/5) | 0 / 8 | Close (all issues done). |
| [6 · Wave 5: inspector, drawing and workshop backlog](https://github.com/SebastianMalara/BikeCraft/milestone/6) | 1 / 18 | Move held backlog item [#269](https://github.com/SebastianMalara/BikeCraft/issues/269) to Milestone 4 (`Future — Estensioni`), then close Wave 5. |
| [7 · Wave 6: parametric size run](https://github.com/SebastianMalara/BikeCraft/milestone/7) | 2 / 4 | Close after [#308](https://github.com/SebastianMalara/BikeCraft/issues/308) lands and [#306](https://github.com/SebastianMalara/BikeCraft/issues/306) moves to a post-cutover milestone. |
| [4 · Future — Estensioni](https://github.com/SebastianMalara/BikeCraft/milestone/4) | 1 / 2 | Keep as the held/future backlog bucket. |

---

## Backlog & Held Items Requiring Owner Authorization

None of the items below should be started without explicit authorization from the owner:

| Item | Status | Scope held | Reference |
| --- | --- | --- | --- |
| **[#22](https://github.com/SebastianMalara/BikeCraft/issues/22) — Advanced rules, structural analysis & CNC** | Held *(owner authorization required)* | ISO 4210-2 / additional UCI disciplines, structural benchmarks, real CNC machine/controller/fixture qualification. | [BACKLOG.md](BACKLOG.md) (`BC-022`) |
| **[#183](https://github.com/SebastianMalara/BikeCraft/issues/183) — Remaining Advanced Drivetrain Lab sub-works** | Held *(owner authorization required)* | Unverified Alfine bench/data extensions, expanded Equal matching, custom detent-plate generation/export, deeper rear/front fit & overshoot, mechanical indexing, derailleur-analysis port. | [epic-183-drivetrain-lab.md](epic-183-drivetrain-lab.md) |
| **[#269](https://github.com/SebastianMalara/BikeCraft/issues/269) — Chainstay bend drag in Project plan view** | Held *(owner authorization required)* | Opt-in plan-view direct drag handle for existing chainstay bends. | [#269](https://github.com/SebastianMalara/BikeCraft/issues/269) |
| **BC-023 — UI themes beyond light and dark** *(no GitHub issue yet)* | Held *(owner authorization required)* | Additional built-in palettes (high-contrast, colour-vision variants), custom accent/theme files, and per-user viewport backgrounds beyond light/dark/system + accent. | [BACKLOG.md](BACKLOG.md), [backlog.json](backlog.json) |
| **Full-suspension kinematics K2–K4** | Held *(owner authorization required)* | Concentric-pivot and twin-link presets/overlay/export (K2), high-pivot routed idler and optional anti-squat/anti-rise indices (K3), and six-bar solver (K4) beyond shipped K1. | [full-suspension-kinematics.md](full-suspension-kinematics.md) |
| **iOS / iPadOS native app** | Held *(owner authorization required)* | Native mobile/tablet app after desktop signing and distribution (tablets use Online in the meantime). | [full-rust-native.md](full-rust-native.md) (§6) |
| **Manual drivetrain catalog batches (e.g. FSA chainrings)** | Held *(owner authorization required)* | Manufacturer-sourced FSA enrichment and future brand batches (evaluate folding into the Step 4 community parts-library PR workflow). | [roadmap-proposal.md](roadmap-proposal.md) |
| **Repository transfer** *(if still planned)* | Held *(owner authorization required)* | Separate authorized maintenance window with named destination, credential/remote inventory, and post-transfer verification. | [roadmap-proposal.md](roadmap-proposal.md) |

---

## Supporting Planning & Architecture Docs

- [full-rust-native.md](full-rust-native.md) — Rust migration architecture, Phases 0–7 and Phase R, and optional FreeCAD integration without a BikeCraft Python runtime.
- [ui-solidcraft-style.md](ui-solidcraft-style.md) — Unified egui workspace, ribbon, floating-panel ergonomics (§3.7), and U0–U6 design decisions.
- [k1-plan.md](k1-plan.md) & [full-suspension-kinematics.md](full-suspension-kinematics.md) — Shipped K1 kinematics contract and held K2–K4 extensions.
- [native-step-occt.md](../deploy/native-step-occt.md) & [online.md](../deploy/online.md) — Native STEP/OCCT LGPL 2.1 release checklist and Online Cloudflare deployment driver.
- [BACKLOG.md](BACKLOG.md) & [backlog.json](backlog.json) — Historical BC-001–BC-023 product backlog (GitHub issues remain the live tracker).
- [roadmap-proposal.md](roadmap-proposal.md) & [PRODUCT-COMPLETION.md](PRODUCT-COMPLETION.md) — Historical planning snapshots superseded by this document.
