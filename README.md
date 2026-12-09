# BikeCraft Studio

BikeCraft Studio 1.5.0 is a parametric bicycle design tool. Start with a frame, fit wheels and components, and see how dimensions and clearances change as you edit the drawing. Check fit and handling geometry, then prepare scaled drawings, tube-cut templates and workshop cut lists.

[Open BikeCraft Online](https://bikecraft-online.jebysblog.workers.dev/) · [User guide in English](https://bikecraft-online.jebysblog.workers.dev/guide-en)

![A selected seat tube in Studio, with its floating inspector and dimensions on the drawing](src/bikecraft/studio_assets/guide-figures/tube.webp)

## Choose an edition

The same BikeCraft JSON project opens in either edition. Use **Save JSON** to keep a portable copy or move a design from Online to Self-hosted for 3D export.

| Capability | Online | Self-hosted |
| --- | --- | --- |
| Where it runs | Open Studio in a browser without an account. WebAssembly calculates on your device. | Run Studio in a browser against a Python host with a native Rust core on your computer or server. |
| Design and drawings | Full 2D editing, studies, scaled SVG and PDF sheets, 2D DXF and image export | Same 2D workspace and exports |
| Project revisions | Archive in this browser, up to 24 revisions or 4 MB | On-disk archive on the host, shared by Studio, CLI and MCP |
| 3D CAD | — | Direct STEP with bundled OCP. Optional SolidCraft native files and 3D preview, or FreeCAD exports. |
| Automation | — | `bikecraft` CLI and `bikecraft-mcp` stdio server |
| Setup and access | Hosted static site. Project data stays in the browser. | Loopback launcher or password-authenticated Docker Compose service with a persistent data volume. |

Online stores revisions, preferences and your parts library in site storage. Clearing site data removes those copies. Download JSON for projects you want to keep. [Online edition](docs/deploy/online.md) · [Online privacy notice](https://bikecraft-online.jebysblog.workers.dev/privacy?lang=en)

## Design in Studio

- **Start with a preset or the bike wizard.** Choose a bike use and frame topology, then add rider measurements if you have them. Edit diamond, step-through and mixte frames, plus tandem, longtail, low-deck long-john and cargo frames with a deck above the front wheel. Both wheels stay on a common ground line, even with different diameters. Lock ground dimensions to keep them during compatible edits. [User guide](src/bikecraft/studio_assets/guide-en.html) · [Frame topologies](docs/specs/frame-topology.md)
- **Work through 18 panels with dimensioned diagrams.** The frame group covers topology, primary dimensions, tubes and construction, seatstays and chainstays. The cockpit and seating group covers fork, headset, stem, handlebar, saddle and seatpost. The running gear group covers wheels, drivetrain and brakes. The last group covers accessories, mass and loads, rider and project. Select a letter in a diagram to reach its field. [Panel inventory](docs/specs/studio-panels.md)
- **Arrange the workspace.** Wide panels show diagrams beside the fields. Primary dimensions, Headset and Fork start compact at the left edge of the drawing. On desktop the panels float over the drawing and can be moved, resized from the edges or corners, and pinned. The drawing keeps its scale and framing. The list of open panels belongs to this tab and survives a reload. This browser saves custom positions, sizes and pins across tabs for the same Studio site. In Preferences, select **Reset panel layout** and **Save preferences** to clear those settings and restore automatic placement for open panels. On phones, **Show drawing** folds the bottom sheet and **Resume editing** returns to the same field and scroll position. [Panel layout](docs/specs/studio-panels.md)
- **Edit directly on the drawing.** Select a tube or mounted component to bring up its inspector. Drag a joint or enter an editable dimension beside the part. On supported frames, add a tube between two attachment points or remove a tube you added. Shape supported bends directly in the chainstay and seatstay planes. The tube inspector shows available center-to-center and developed lengths, section and wall thickness, stock, cuts and clearances. [Direct editing](docs/specs/direct-editing.md)
- **Read frame geometry at a glance.** The side view starts with standard dimensions such as seat tube length (ST), effective top tube (ETT), head and seat angles (HA and SA), Stack, Reach, bottom bracket drop (BBD) and wheelbase (WB). The same abbreviations appear in the geometry table. The phone preset shows Stack, Reach, BBD, WB, HA and SA. Use **Visible parts** to toggle standard dimensions or the dash-dot frame and fork centerlines. Open **Drawing settings** there to choose individual dimensions. Centerline visibility also applies to SVG drawings and SVG/PDF sheets. Per-tube shading distinguishes overlapping members and stays consistent when tubes are added or removed. [1.2.0 changelog](CHANGELOG.md) · [Geometry abbreviations](src/bikecraft/studio_assets/standard-dimensions.js)
- **Use a keyboard, mouse or touch.** Tab to drawing handles and resize controls, use the arrow keys to adjust them, and press Esc to cancel an active drag. The drawing supports zoom and pan, including touch gestures. The interface and guide are available in English, Italian, German, Spanish, French and Portuguese. [Studio accessibility and interaction](docs/specs/studio-ux.md) · [Release checks](docs/verification/release-1.2.md)

## Fit, check and prepare for the workshop

- **Model tubes and assemblies.** Choose catalog tubing with published dimensions and source references, or define custom sections, wall thickness and bends for supported tubes. Set stock orientation and end trims. Configure wheels and tyres, cockpit, seating, rim or disc brakes, and accessories such as bottles, fenders, racks and bags. Check gear ratios and chainline, and estimate chain or belt length. Lay out internal and external cable or hose routes and clips. Save reusable parts and transfer the parts library between installations. [Catalog and sources](docs/CATALOGO.md) · [Advanced tubing](docs/specs/advanced-tubing.md) · [Parts library](docs/specs/component-library.md) · [Drivetrain](docs/specs/drivetrain-assembly.md) · [Cable routing](docs/specs/cable-routing.md)
- **Study fit and clearances.** Use a rider avatar to study pedalling posture, compare fit targets, and inspect tyre, chainring and toe clearance where the model provides them. Sample steering positions and study lean for pedal and crank ground clearance and first contact. Run partial UCI road geometry checks with published limits and a report that identifies where each measurement came from. Review the bill of materials, estimated mass, center of mass and load distribution. [Rider and fit](docs/specs/rider-study.md) · [Fit advisor](docs/specs/fit-advisor.md) · [Steering](docs/specs/steering-study.md) · [Lean](docs/specs/lean-study.md) · [UCI checks](docs/specs/uci-checks.md) · [Mass and loads](docs/specs/mass-bom.md)
- **Import, compare and reuse designs.** Open BikeCraft frame or assembly JSON, including legacy frame files. Import geometry from CSV tables, `.bcad` files, or compatible geometry calculator exports and share links. Keep source references with imported dimensions. Compare revisions as overlaid drawings with dimension differences, or align a local photograph using two points. Save project and drawing templates and export an encrypted copy of an archived revision. [Project formats](docs/SPECIFICATIONS.md) · [CSV presets](docs/IMPORT_PRESETS.md) · [.bcad import](docs/specs/bcad-import.md) · [Comparison](docs/specs/drawing-comparison.md) · [Templates](docs/specs/project-templates.md) · [Revision archive](docs/specs/project-archive.md)
- **Export drawings.** Add dimensions and notes to the side view. Save drawing SVG, 1:1 DXF and PNG, JPG or BMP images. Lay out A4, A3 or Letter sheets to scale with a title block and optional grid. Export vector SVG and PDF, collect sheets in a multipage PDF, or export separate sheets as a ZIP. Export GIFs for compatible geometry revisions, pedalling or steering. [Annotations](docs/specs/drawing-annotations.md) · [Scaled sheets and drawing exports](docs/specs/drawing-sheet.md) · [GIF export](docs/specs/drawing-morph.md)
- **Prepare tube cuts and fixture settings.** Examine supported joints and print 1:1 miter templates as SVG, PDF or DXF. Export fixture coordinates, cut lists and construction tables as CSV. The CNC study exports simulation-only G-code for backplotting. [Miter templates](docs/specs/miter-templates.md) · [Workshop reports](docs/specs/workshop-report.md) · [Construction tables](docs/specs/construction-table.md) · [CNC simulation](docs/specs/miter-cnc.md)

## 3D and automation in Self-hosted

- **Generate STEP directly.** The packaged OCP backend exports solids for supported frame profiles without a separate CAD application. CAD and STEP commands are unavailable for the editable front-cargo topologies in 1.5.0. [Supported STEP geometry](docs/specs/step-ocp.md) · [Release notes](CHANGELOG.md)
- **Work with SolidCraft or FreeCAD.** Install SolidCraft CLI 0.48.1 or later on the host for native SolidCraft output and the Studio mesh preview. **Open in SolidCraft web** downloads the native file and opens the editor. Select it with **File → Open from computer**. For supported FreeCAD `.FCStd` and STEP exports, configure a local FreeCAD runtime. The supplied Docker image includes OCP. SolidCraft and FreeCAD require separate compatible runtimes. [SolidCraft integration](docs/specs/solidcraft-web-export.md) · [FreeCAD export](docs/specs/freecad-export.md) · [CAD setup](docs/deploy/self-hosting.md#integrazioni-cad)
- **Automate work from the terminal or an MCP client.** The CLI and stdio MCP server expose geometry solving, catalog queries and provenance, drawings, workshop reports, project revisions and CAD builds. [CLI and source development](README-BIKECRAFT.md) · [MCP setup and tools](docs/MCP.md)

## Self-hosted deployment — quick start

Build Self-hosted archives and Docker images locally from a checkout of the public BikeCraft repository. [Source code on GitHub](https://github.com/SebastianMalara/BikeCraft)

### Build and run the archive from source

The archive runs on Apple Silicon macOS or Linux arm64/x86_64 with the matching CPython version and `venv`/pip. The example below uses **CPython 3.12 on Apple Silicon**. For Linux runtime libraries and distribution compatibility, see the [complete Self-hosting guide](docs/deploy/self-hosting.md).

To build, have Python 3.12, Rust 1.93 or later with the `wasm32-unknown-unknown` target, and `wasm-bindgen` **0.2.106** on your PATH or selected with `BIKECRAFT_WASM_BINDGEN`. Run these commands from the root of a fresh checkout.

```sh
python3.12 -m venv build/package-env
build/package-env/bin/python -m pip install hatchling==1.27.0
build/package-env/bin/python scripts/build_selfhost_wheel.py --out-dir build/selfhost/wheels
build/package-env/bin/python scripts/package_selfhost.py \
  --wheel build/selfhost/wheels/bikecraft-*.whl --out-dir build/selfhost

cd build/selfhost
shasum -a 256 -c bikecraft-selfhost-*.tar.gz.sha256
mkdir install
tar -xzf bikecraft-selfhost-*.tar.gz -C install
cd install/bikecraft-selfhost-*/
./start.sh
```

Open **http://127.0.0.1:8769**. The first launch installs the bundled dependencies into `.runtime/` without downloading anything. If the port is busy, use `./start.sh --port 8879` with a free port and open the corresponding URL. Press Ctrl+C to stop Studio. The maintainer workflow in `scripts/release_selfhost.py` builds and tests the distribution matrix and collects the release manifests and corresponding sources. [Distribution build guide](docs/deploy/self-hosting.md#preparare-i-pacchetti-da-distribuire)

`package_selfhost.py` uses the builder's pip settings, including `PIP_INDEX_URL`, `PIP_EXTRA_INDEX_URL` and pip configuration files, to collect platform-specific wheels. For a restricted index, configure the mirror or pass `--wheelhouse /absolute/path/to/wheels` to use a local collection offline. The collection must contain the dependency wheels listed for your platform in the audited inventory (Apple Silicon with CPython 3.12 or Linux arm64/x86_64 with CPython 3.11). The builder verifies their pinned hashes before resolving dependencies offline. If fetching fails, check the mirror or wheelhouse for the reported wheel and hash. If offline resolution fails after collection succeeds, check the BikeCraft wheel's platform and dependency constraints. [Audited dependency inventory](docs/deploy/selfhost-runtime-inputs.json)

### Build and run with Docker Compose

Use Docker with Buildx and Compose on a Linux arm64/x86_64 server or Docker on Mac. Docker supplies Python and the build toolchain. Run these commands from the checkout root.

```sh
export COMPOSE_FILE=deploy/selfhost/compose.yaml
docker compose -p bikecraft build
docker compose -p bikecraft up --no-build -d --wait
```

Open **http://127.0.0.1:8769** on the Docker host. Sign in as **bikecraft**, using the password generated on first launch in the container’s `/data/studio.password`. For another local port, set both `BIKECRAFT_PORT` and `BIKECRAFT_PUBLIC_ORIGIN` to match. Use `docker compose -p bikecraft down` to stop the service. The named volume persists across restarts. The full guide covers reading the password and connecting over SSH or an HTTPS reverse proxy. [Docker setup](docs/deploy/self-hosting.md#docker-sul-server) · [Remote access](docs/deploy/self-hosting.md#accesso-da-un-altro-computer-opt-in)

### Install a distributed archive when available

Get the archive and its matching `.tar.gz.sha256` file from the distributor. Choose the archive for your platform and the CPython minor version in its name. Keep the two files in the same folder. Verify the checksum with `shasum -a 256 -c` on macOS or `sha256sum -c` on Linux, passing the checksum filename. Extract into an empty directory and follow the bundled `README.md` to start Studio or run the installed CLI and MCP server. [Archive quick start](docs/deploy/archive-quick-start.md)

For a backup, stop Studio and any CLI or MCP writers and copy the package’s `data/` directory or the Docker `/data` volume, along with any JSON files downloaded in the browser. [Archive updates and restore](docs/deploy/self-hosting.md#backup-ripristino-e-aggiornamento-dellarchivio) · [Docker updates and restore](docs/deploy/self-hosting.md#backup-ripristino-e-aggiornamento-docker)

## License and development

The original BikeCraft project, including its name, logo and interface, is available under MIT OR Apache-2.0. See the distribution inventory for third-party components, corresponding sources and catalog data provenance. [MIT](LICENSE-MIT) · [Apache-2.0](LICENSE-APACHE) · [Notices](NOTICE) · [License inventory](docs/deploy/licenses.md)

[Changelog](CHANGELOG.md) · [Develop from source](README-BIKECRAFT.md) · [Local verification](docs/planning/LOCAL-VERIFICATION.md) · [1.2.0 verification report](docs/verification/release-1.2.md)
