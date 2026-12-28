# Collegare un agente a BikeCraft

Il server usa l’SDK Python MCP ufficiale 1.30.0, stdio. Il client deve avviare il processo; non serve un servizio HTTP. Ogni richiesta di build apre il proprio SolidCraft headless: più richieste non condividono un documento CAD.

Esempio per un client che accetta `mcpServers`: sostituire **entrambi** i percorsi `/PERCORSO/AL/CHECKOUT` con lo stesso checkout assoluto, dopo aver installato l’ambiente e compilato il core nativo:

```json
{
  "mcpServers": {
    "bikecraft": {
      "command": "/PERCORSO/AL/CHECKOUT/.venv/bin/python",
      "args": [
        "-m",
        "bikecraft.server"
      ],
      "env": {
        "PYTHONPATH": "/PERCORSO/AL/CHECKOUT/src"
      }
    }
  }
}
```

Il file `examples/mcp-server.json` contiene questo modello da adattare. `PYTHONPATH` lega il processo a quel checkout anche se la venv è stata installata in modalità editable da un’altra copia. Non viene applicata automaticamente alle impostazioni personali del client. Il server è stato verificato con un client MCP reale via stdio.

## Local parts library (Rust CLI and MCP)

Build the Rust CLI with `cargo build --release --locked -p bikecraft-cli`.
Configure the client to launch the resulting `bikecraft` binary over stdio,
with arguments `["--parts-dir", "/path/to/library", "mcp"]`. The library
directory is selected by `--parts-dir`, then `BIKECRAFT_PARTS_DIR`, then
`~/Documents/BikeCraft/Parts`. CLI and MCP use the same directory and keep
one `<id>.bcpart.json` per record. MCP clients exchange JSON values and
references. The launch configuration controls the directory.

### Review a datasheet draft

1. Use `parts_kinds` with `kind: "fork"` or `"tube"` to get units, datums,
   required fields and project mappings. Create a [v1 part envelope](specs/parts-format-v1.md)
   with the printed reading in `record.printed`, the parsed value and its
   citation in `record.field_sources`. Attach the document title, page or
   section, URL or bare filename, official status and hash if available.
   Use separate source entries for fields on different pages. Document URLs
   use HTTP or HTTPS and carry no credentials. For a measurement, use
   `measurement.covers` to list measured values present in the record,
   such as `thickness.1`. Unknown fields are warnings while drafting and
   block confirmation. Leave missing facts absent; only a measured value
   in mm may be null while it is unknown.
2. Run `parts_validate` with the `local` profile to find readiness errors.
   Call `parts_draft_create` or run
   `bikecraft parts new --kind fork --file draft.bcpart.json`. A draft may
   retain missing values. Use `parts_draft_update` with the current
   revision to repair it from MCP.
3. Find it with `bikecraft parts list --status draft` and inspect it with
   `bikecraft parts show user:my-fork`. To edit, save the envelope with
   `show user:my-fork --json`, then run
   `bikecraft parts update user:my-fork --revision 1 --file repaired.bcpart.json`
   using the actual revision. Add `--convert-axial` when the supplied
   envelope marks axle-to-crown as axial and records its offset.
4. Run `bikecraft parts confirm user:my-fork` in a terminal. The review
   groups values by their cited sources and shows the original text, parsed
   value, units, page and any recorded conversion or conflict. Acknowledge
   each geometry driver, conversion and conflict individually. Acknowledgements
   for other fields are grouped by source. Missing required facts block
   confirmation. For a script operated by the reviewer, `show --json --review`
   returns the current revision and check tokens. Pass the revision and
   each reviewed token as a separate `--check` to `confirm --json`.
   Changed evidence invalidates the affected tokens.
5. Filter by `status: "ready"` when choosing user parts for a project. The
   CLI `bikecraft parts apply project.json user:my-fork fork` and MCP
   `part_apply` both return a proposed `document`, `changes` and
   `warnings`. Review the proposal before saving it. A reference can
   also be `catalog:<id>` or a bare catalog ID. Choose `variant` when
   a curated component has several project variants. Project tool schemas
   accept the `geometry.parts_used` snapshots and tube assignment revisions
   carried by proposals. A pinned tube keeps its digest as part of its stock
   key and uses its declared material. Pass the full key as `stock.pieces[].spec`
   in `frame_workshop` to match stock in hand. A stock tube can be applied to
   an existing slot after removing any custom profile for that slot. A
   pinned preset carries its `part` link and the corresponding project
   copy. Use `part_apply` to mount the part in another project and pin its
   copy there.

### Transfer and storage

Export with `bikecraft parts export user:my-fork -o my-parts.bcparts.json`
or supply `--all`. Download the MCP export's `bundle` as JSON with the
returned filename, then import that file into Studio's My parts library.
Export a file from Studio to move it back. Browser profiles keep separate
libraries. Use `--backup` only for personal backups that carry private notes
and draft inputs. Ordinary sharing leaves those fields out.

Use `bikecraft parts import my-parts.bcparts.json --dry-run` to preview
validation, local and incoming records, and conflicts. The CLI keeps identical
facts and their local notes. Pass `--on-conflict keep|replace|both` for changed
facts and `--skip-invalid` to import the valid entries from a structurally
valid bundle. Without it, invalid entries stop the batch. MCP imports create
drafts and protect ready records from replacement. A CLI delete moves a
record to `.deleted/`, which also keeps the previous revision after an
import replacement. Projects retain their pinned copies.

`parts kinds --json-schema` prints the envelope schema.
`parts validate --json` returns the core validation report.
CLI exit codes are `0` for success, `1` for validation or incomplete review,
`2` for usage or I/O errors, and `3` for conflicts or stale revisions.
An unreadable or invalid library file is skipped and reported by filename on
standard error (the MCP server log). Operations on other parts keep their
usual exit codes. A command that targets the unreadable file exits with
`2` and preserves the file for repair.
For details on fields and bundle format, see [Parts format v1](specs/parts-format-v1.md).

| Rust MCP tool | Input | Result |
| --- | --- | --- |
| `parts_kinds` | `kind?` | Fields, units and datums |
| `parts_list` | `kind?`, `status?`, `query?` | Summaries with references, revisions and digests |
| `parts_get` | `ref` | Part envelope |
| `parts_validate` | One of `part`, `bundle`, `ref`, with optional `profile` | Validation report |
| `parts_draft_create` | `part` | New draft reference, revision and validation |
| `parts_draft_update` | `ref`, `revision`, `part` | Updated draft or conflict |
| `parts_export` | `refs`, `purpose?` (`share` or `contribution`) | Bundle, filename and optional contribution validation |
| `parts_import_preview` | `bundle`, `on_conflict?` | Proposed action for each entry |
| `parts_import` | `bundle`, `on_conflict?` | Import result; saved records are drafts |
| `part_apply` | `document`, `ref`, `slot`, `variant?`, `trim_start?`, `reverse?`, `gear_rows?` | Proposed project and diff |

MCP contribution exports are unsigned previews. The CLI's
`parts export --contribution` validates the public copy and asks the person
running it to accept the contributor declaration before writing the file.
The Rust MCP tool list contains draft and transfer operations. Confirmation,
deletion and declaration acceptance are local CLI actions. Publication is a
separate workflow.

## Rust MCP project and study tools

| Rust MCP tool | Input | Result |
| --- | --- | --- |
| `project_joining` | `document`, `changes?` | Joining report and project. Null defaults or joint overrides in `changes` clear those settings. |
| `beam_document_create` | `document`, `rear_support?` | Portable beam study captured from a reference assembly |
| `beam_document_load` | `study` | Validated and normalized beam study |
| `beam_document_solve` | `study` | Declared beam members, connectivity and abstract fit datums |
| `tandem_document_create` | `document`, `configuration?` | Portable tandem study with resolved settings |
| `tandem_document_load` | `study` | Validated tandem study, including any declared rear bottom bracket |
| `tandem_document_solve` | `study` | Tandem stations, connectivity and theoretical chain circuits |
| `bakfiets_document_create` | `document`, `handlebar_deg`, `configuration?`, `bucket_wall_mm?` | Portable long-john study at the chosen steering pose |
| `bakfiets_document_load` | `study` | Validated long-john study with its saved pose and options |
| `bakfiets_document_solve` | `study` | Resolved steering, linkage and cargo geometry |
| `power_unit_document_create` | `document`, `configuration?` | Portable power-unit study from a frame or assembly |
| `power_unit_document_load` | `study` | Validated power-unit study and preset bindings |
| `power_unit_document_solve` | `study` | Motor and battery envelopes, clearances and mount alignment |
| `power_unit_document_apply_battery` | `study`, `preset` | Study with new battery dimensions and the existing mount pose |
| `power_unit_document_apply_housing` | `study`, `preset` | Study with new housing dimensions and the existing mount pose |
| `project_special_frame_catalog` | None | Frame families, variants and launch parameters |
| `project_special_frame_apply` | `family`, `variant?`, `document?`, `configuration?`, `geometry?`, `name?`, `change_type?` | Frame project for a family marked as applicable in the catalog. For conversion, provide the existing document, destination family and variant, and `change_type: true`. Use `ordinary` to return to a standard frame. |
| `project_longtail_apply` | `document?`, `configuration?`, `geometry?`, `topology?` | Project with generated longtail members and rear tire clearance |
| `kinematics_solve` | `study`, `sample_count?` (2–201, default 101) | Rear suspension poses across the declared sweep |
| `kinematics_pose` | `study`, `fraction` (0–1) | One rear suspension pose at a fraction of driver rotation |
| `project_kinematics_apply` | `document`, `study` (or null) | Project with the study saved or cleared |
| `component_catalog_apply` | `document`, `slot`, `snapshot`, `gear_rows?` | Project with published fields applied and the catalog snapshot saved |
| `frame_to_graph` | `document` | Nominal graph of straight, uniform round frame members and a list of excluded proxies. Rust reports conversion refusal reasons that Python reports as a generic error. |
| `catalog_validate` | `payload` | Candidate catalog validation and source, tube, and component counts |
| `catalog_source_verify` | `source_id`, `content_base64` (up to 16 MiB decoded), `catalog?` | SHA-256 comparison of supplied bytes against the recorded source digest |
| `component_asset_verify` | `content_base64` (up to 16 MiB decoded), `metadata` | STEP hash, millimetre unit, and metadata checks |
| `geometry_import_bcad` | `bcad_text`, `preset`, `name?` | Native frame document, mapped properties, assumptions, and source hash |
| `geometry_import_csv` | `csv_text`, `column_map`, `row?` (JSON integer), `delimiter?` | One frame from explicit mm and degree columns, with mapping evidence |
| `geometry_import_preset` | `csv_text`, `preset_id`, `rows?` | Up to 100 row documents with explicit unit conversion and evidence |
| `import_preset_save` | `preset` | Atomically save a validated recipe by content hash, reusing identical saves |
| `import_preset_list` | None | Saved recipes and an error list for invalid files |
| `brake_mount_check` | `check` (one of the 16 Python brake tool names), `inputs` (the original argument object) | Measurement or report against the cited brake drawing, with evidence and reference limits. Results match the Python checks as parsed JSON values, and refusal text matches exactly. |
| `project_archive_save` | `document`, `note?` | Save an immutable snapshot in the local Studio archive. A repeated save returns the original entry. |
| `project_archive_list` | `query?`, `limit?`, `before?` | List revision metadata by project name, with `next_before` for pagination. |
| `project_archive_get` | `revision` | Retrieve the project after verifying the stored bytes against the revision. |
| `project_task_change_stem` | `document`, `parameters`, `context`, `archive?` | Proposed stem change and nominal clamp and handlebar measurements. |
| `project_task_check_cage` | `document`, `parameters`, `context`, `archive?` | Nominal cage boss alignment report. |
| `project_task_get` | `revision`, `include_step?` | Verify and reopen a task report, optionally returning its archived STEP bytes. |
| `project_share_export` | `document` | Seal a normalized project as `file_base64` and a separate `key`. Treat the key as sensitive. |
| `project_share_open` | `file_base64`, `key` | Authenticate and normalize an offline Studio share, then return `document`. |
| `project_cad_plan` | `document`, `space?`, `cope_tube_ends?` | Resolve the typed native CAD body plan of a frame, supported assembly or saved study. |
| `project_cad_step` | `document`, `space?`, `body_name?`, `cope_tube_ends?` | Return STEP text and the reopen validation report for the plan or one body. |
| `frame_build` | `spec`, `cope_tube_ends?`, `output_dir?` | Build a validated STEP bundle from legacy frame geometry. |
| `document_build` | `document`, `cope_tube_ends?`, `output_dir?` | Build a STEP bundle from a versioned frame or supported assembly and keep the document evidence. |
| `tandem_build` | `document`, `configuration?`, `output_dir?` | Build the nominal tandem study. |
| `bakfiets_build` | `document`, `configuration?`, `handlebar_deg?`, `output_dir?` | Build the nominal cargo frame and linkage at the selected angle. |
| `beam_document_build` | `study`, `output_dir?` | Build declared beam bodies, rear plates and axle when specified. |
| `power_unit_build` | `document`, `configuration?`, `output_dir?` | Build the frame without its bottom-bracket shell and the motor or gearbox housing and battery as rectangular envelopes at their solved poses. |
| `assembly_build` | `document`, `cope_tube_ends?`, `miter_joints?`, `output_dir?` | Build an assembly's frame, wheels and front end. Attached sections the CAD plan does not model are left out and listed in `omitted`. |
| `build_job_start` | `document`, `idempotency_key?`, `cope_tube_ends?`, `study?` | Start a persistent STEP build job for a frame, supported assembly or frame-only tandem or cargo study. `source_job_id` is retired. |
| `build_job_status` | `job_id` | Job state. A complete job is checked again against its artifact hashes. |
| `build_job_bodies` | `job_id` | Body names verified in the job's STEP. |
| `build_job_body_step` | `job_id`, `body` | One verified body as Base64 STEP in assembly coordinates and millimetres. |
| `build_job_cancel` | `job_id` | Request cancellation. Poll the status until it reports `cancelled`. |
| `build_job_retry` | `job_id` | Start the next attempt of a failed, cancelled or interrupted job under the same ID. |
| `tandem_document_build` | `study`, `idempotency_key?` | Start a job from a portable tandem study. |
| `bakfiets_document_build` | `study`, `idempotency_key?` | Start a job from a portable cargo study. |
| `project_task_import_yoke` | `document`, `parameters`, `step_base64`, `context`, `archive?` | Measure a supplied millimetre STEP as one closed solid against its declared size. `archive: true` keeps the report and the STEP for `project_task_get`. |
| `project_task_mount_supplied_yoke` | `document`, `parameters`, `target`, `step_base64`, `check_rear_tire?`, `chainring_id?`, `check_crank_arms?`, `check_crank_sweep?`, `check_chainstay_crank_sweep?`, `output_dir?` | Place the supplied STEP at the target datum in a separate STEP study, optionally checking the rear tire, the chainring's declared outer envelope (`chainring_id`), the crank arms (`check_crank_arms`) and their full revolution against the yoke (`check_crank_sweep`) or the explicit chainstays (`check_chainstay_crank_sweep`). |
| `project_task_mount_supplied_accessory` | `document`, `kind`, `parameters`, `target`, `step_base64`, `corridor_check?`, `capsule_check?`, `fastener_check?`, `output_dir?` | The same for a cage or adapter, with tool and fastener clearances at one boss. |
| `project_task_mount_catalog_reference` | `document`, `component_id`, `target?`, `output_dir?` | Place the reviewed `openframe-dl0009-v02` dropout at the left rear axle in a separate STEP study. |
| `tube_interior_check` | `bundle`, `role`, `fraction?` | Split one round tapered custom tube of a native build folder and check the section annulus on both halves. |
| `tube_interior_check_stations` | `bundle`, `role`, `fractions` | The same at 1 to 8 stations, each reported as verified or unverified. |

Rust catalog validation requires JSON numbers in numeric fields, dates in `YYYY-MM-DD` format, and IDs without `:`. Saved-study axes require JSON numbers. STEP datum coordinates refuse numeric strings with digit separators such as `"1_0"`.

Rust MCP is read-only by default. Start it with `bikecraft-cli mcp --allow-path DIR` to allow writes under an existing directory. Repeat the flag for additional directories. If an allowed folder is missing at startup, the server can still handle reads. Create the folder and restart MCP to allow writes there.

Archive tools use the native Studio data directory (`BIKECRAFT_DATA_DIR` overrides it). They can list and read the local archive without a write grant. Studio caps the archive at 24 snapshots, 4 MB total, and 512 kB per snapshot. Python uses its own SQLite archive without those Studio caps. Task reports live alongside the snapshots and are written only when `archive: true` is requested.

Rust counts the 120-unit limit for notes and search queries in UTF-16 code units. Python counts Unicode code points. Rust `archived_at` timestamps end in `Z`. Python writes the equivalent UTC offset as `+00:00`. Rust hashes Studio’s canonical JSON, so revision IDs can differ from Python’s for the same project or report. JSON values such as `100` and `100.0` are numerically equal, but their text differs. Use the revision ID returned by the server that saved the record.

Share tools exchange the encrypted file and key through MCP values. The client handles local files and delivers the key separately.
Share export returns the encrypted file and key, and share open returns the authenticated project without writing any files, so `--allow-path` does not apply to either tool.

CSV presets use `BIKECRAFT_PRESET_DIR` when set, then `BIKECRAFT_OUTPUT_DIR/presets` when configured, otherwise the `presets` folder under the CLI data directory (`BIKECRAFT_DATA_DIR` or the per-user BikeCraft data directory).


### Native CAD and STEP

Native packages include `bikecraft-cli` with the `step` feature. A source build needs `--features step` for these nine tools, the job tools below and the STEP task tools. `project_cad_plan` and `project_cad_step` return their results directly over MCP. Use `project_cad_plan` in place of `frame_plan`. Use `project_cad_step` in place of `freecad_step` and open its STEP in FreeCAD for the `freecad_build` workflow.

The seven folder-building tools publish `document.json`, `plan.json`, `frame.step`, `validation.json` and a `manifest.json` with SHA-256 hashes. Start MCP with `--allow-path DIR` and select `output_dir` under that directory. The default destination comes from `BIKECRAFT_OUTPUT_DIR`, or `build/bikecraft` under the server’s working directory. Each build publishes a new folder after validation. A missing `output_dir` is created only when a build passes, so a refused call leaves no folders. Job lookups never create folders. The reports name unsupported or omitted geometry where applicable.

`power_unit_build` takes the project and the optional power-unit configuration of `project_power_unit`. It builds the solved frame and two rectangular bodies, `power_unit_housing` and `power_unit_battery` (the battery only when a battery mount is set), as one STEP, and does not model the mounting plate. A saved study that declares `mounting_support` keeps its plate-only plan: `project_cad_plan` of that study returns the plate, and `power_unit_build` never sets it. As Python does, every solved box is checked against its reopened solid before anything is written: world bounds within 0.1 mm and volume within 0.1 % of length × width × height. A mismatch refuses the build and publishes nothing; the rows (`body`, `expected_bbox_mm`, `max_error_mm`, `expected_volume_mm3`, `relative_volume_error`, `closed`, `passed`) are in `validation.json` and in the response as `power_unit_checks`. A document that cannot host the configured battery is refused, as `project_power_unit` refuses it. As in Python, the build leaves out the bottom-bracket shell, where the housing sits.

`assembly_build` builds the frame, wheels and front end of an assembly. The CAD plan builds the `seating`, the `drivetrain`, the `brakes`, the `fenders`, the `pump`, the `rack` and the `cargo` as bodies named `seating_<id>`, `drivetrain_<id>`, `brakes_<id>`, `fenders_<id>`, `pump_<id>`, `rack_<id>` and `cargo_<id>`, as Python does. Every attached section is modelled natively; a build that does not model one (the web preview models none) leaves it out. An assembly that populates such a section is built without it, and the result, the plan, `validation.json` and the STEP header name every section left out in `omitted` and in the limitations. Python built them. Check `omitted` before treating a build as complete: `document_build` refuses such an assembly instead. Each omitted section's Python bodies are named `<section>_<id>`: the parity fixtures tie every body Python builds and Rust leaves out to its omitted section, for each of those sections alone and all seven together. **Bridge brake holes.** A rear bridge with a brake hole and a nut recess is built like Python's: the lofted bridge with the round hole through both walls and the recess cut, its volume the intact bridge less the removed wall, The rim brake's `brakes_rear_rim_stud` and `brakes_rear_rim_recessed_nut` are built only when the mount declares the stud and nut hardware and the bridge's nut recess is on the face opposite the brake. The native preview and `project.cad_mesh` draw the bridge without its hole and recess and say so: `omitted` names `bridge_brake_holes` and a limitation line states that only the STEP export cuts them. The web preview still refuses such a bridge, as it leaves out every attached section.

**Python's reports.** `power_unit_build` and `assembly_build` return Python's `status`, `directory`, `step`, `body_count`, `limitations` and `warnings` (the solved geometry's warnings). The `limitations` are Python's, in its words and order, for the geometry the Rust build produces: the frame limitations, then for an assembly the simplified wheels (spokes, bearings, drive and brake interfaces omitted) and the front end (simplified cylindrical fork, headset, stem and handlebar; no bores, fasteners or compatibility certification). Sections the plan leaves out add one line ("Attached sections the CAD plan does not model are left out: ...") in place of Python's lines for them: the tests remove exactly those lines from Python's list and compare the rest line for line, so a dropped line of a section the plan builds fails them, and a cut left plain adds its own line. They return `miter_joints` when joints are cut: the joints actually cut in Python's order (`top_seat`, `top_head`, `down_head`, `down_bb_seat`) followed by `extra:<id>:start|end` for each fitted extra tube. Python refuses a selection that holds a joint it cannot cut completely; the Rust tools cut the others, name the plain end in `limitations` and list only the joints they cut. They also return `kind`, `bodies`, `profile`, `omitted` and `total_reopened_volume_mm3`, and `power_unit_build` the `power_unit_checks`. Three keys of Python's report are not returned:

- `native` (the `.solidcraft` file): the Rust build writes no SolidCraft design.
- `mass_report` and `bom` (`mass-report.json`, `BOM.csv`, written when the assembly has mass properties): the bundle keeps its five files. Use `assembly_mass_properties` and `component_bom` for the same numbers.
- `update_summary` and `update_report`: they belong to Python's update-from-source builds; Rust updates go through `build_job_start`.

These two tools also keep Python's body names, so a client that selects bodies by name works on both: `Head_tube_PROXY`, `BB_shell_PROXY`, `Bent_seat_tube_PROXY` (`seat_tube_CUSTOM` for a custom seat tube), `Left_chainstay_PROXY`, `Drive_chainstay_PROXY`, `Left_seatstay_PROXY`, `Drive_seatstay_PROXY`, `wheel_front_*`, `wheel_rear_*` and `extra_tube_<id>` (dashes in the id become underscores). The other build tools (`frame_build`, `document_build`, `tandem_build`, `bakfiets_build`, `beam_document_build`) and the plan tools name the same bodies `head_tube`, `bb_shell`, `seat_tube`, `chainstay_left`, `chainstay_drive`, `seatstay_left`, `seatstay_drive`, `front_wheel_*`, `rear_wheel_*` and `extra_<id>`, and do not return `warnings` or `miter_joints`. Known gap: these five tools keep the internal body names and omit both keys until a follow-up lane gives them Python's, as `power_unit_build` and `assembly_build` have.

**Errors.** A build that fails returns one of three fixed messages and no detail, in place of Python's exception text (an input the tool's schema rejects gets Python's own "BikeCraft tool failed. Check the inputs or local server log and retry."): "The native core rejected the request. Check the input document and tool parameters." (invalid input), "The geometry could not be resolved. Check the dimensions and component choices." or "Could not publish a validated CAD build. Check the output directory and try again." (the build or one of its checks failed, as a power-unit box that differs from its solved primitive). Both servers refuse the same invalid documents and configurations. Python also builds a partial `miter_joints` selection; the Rust tools refuse one with "Partial or unsupported miter selection. Set cope_tube_ends to true for all supported tube ends, or false for none."

For ordinary frames, `cope_tube_ends: true` requests all supported top- and down-tube cuts. `false` is the default. `miter_joints` also accepts a boolean, an empty list, or the complete set `top_seat`, `top_head`, `down_bb_seat` and `down_head`. A partial list or another joint is refused. Use one field per request.

### STEP tasks

`project_task_import_yoke`, the three `project_task_mount_*` tools and the two `tube_interior_check*` tools also need the `step` feature. They measure and check STEP files with the same native kernel as the build tools. Mounts and section checks need `--allow-path`; the import does too only with `archive: true`.

A mount builds the project's STEP, places the supplied or reviewed solid by the datum placement of `component_place`, checks the requested clearances on the solids read back from the written file, and publishes a new folder under `output_dir` like a build: `reference.step`, `reference-report.json` with the SHA-256 and size of each file, and `source.step` (accessory) or `LICENSE.txt` (catalog). The report names the folder, the STEP and the report file. A refused or failed task writes nothing. `output_dir` follows the build tools.

Where the native tasks differ from the Python ones:

- **No native study.** Python also wrote a SolidCraft study. The reports have no `native`, `native_reopened` or `reference.solidcraft`; STEP evidence is `step_reopened` and the files above. A client that read the native file has to read `reference.step`. `cad_backend` is a string naming the kernel, not Python's `{version, sha256}`.
- **Section checks read native bundles.** `tube_interior_check*` read a build folder written by the Rust build tools (`frame_build` and the others) inside an `--allow-path` directory. A Python bundle, which has `frame.solidcraft` and a different manifest, fails the manifest check as "Invalid or incompatible CAD bundle"; rebuild it with the Rust tool. The check reads the folder through the directory handle that `--allow-path` opened, never by path again, so a folder swapped after that point is not followed. Each file is opened relative to the handle and a symlink is refused. On Unix the open also does not follow links, does not wait on a FIFO and must reach the file just named, so a file swapped after the check is not read. Only `document.json`, `plan.json`, `frame.step` and `validation.json` are read, within 256 MiB together, and a manifest over 1 MiB is refused. On Windows the symlink is refused by name before the open, but there is no check that the opened file is the one named, so a file swapped between the two can still be read. The manifest hashes do not protect against this: the manifest is an unsigned file in the same folder, so whoever can swap a file can also rewrite the hashes. Do not point `--allow-path` at a folder that an untrusted local user can write. This is not covered by a Windows test. The witness has `step` (left and right annulus) and no `native`. It is Rust STEP evidence: it checks the radii, the area and the planarity of both split faces, not Python's signed normals, circular edge types and full angular coverage.
- **Drivetrain clearances.** `chainring_id`, `check_crank_arms`, `check_crank_sweep` and `check_chainstay_crank_sweep` of `project_task_mount_supplied_yoke` need an assembly with a drivetrain (a chainring has an envelope only with a declared `outer_diameter_mm`), and the chainstay sweep an explicit rear triangle; otherwise they return `task_refused` with Python's message. The reports are Python's: `chainring_envelope`, `crank_arm_clearance`, `crank_sweep_clearance` and `chainstay_crank_sweep_clearance`, each side with its own status and distance. The envelope body names are fixed (`chainring_envelope`, `crank_sweep_envelope`) where Python's carry a random suffix.
- **Projects with attached parts are refused.** All three mounts refuse a frame whose CAD plan omits parts (sliding dropouts and dropout plates): a study of it would hide missing parts. Frames with seat sleeves are mounted: the sleeves are bodies of the baseline, as in Python. Remove the parts in a study copy; the bodies come with the assembly build.
- **Body names.** `rear_tire_clearance.envelope_body` is Python's `wheel_rear_tire`. `reference_body` is the reference's real name in `reference.step`: `Supplied_yoke_reference`, `Supplied_cage_reference`, `Supplied_adapter_reference`, or the catalog component ID. A section of `seat_tube` is reported with `body: "seat_tube_CUSTOM"`, as Python does; the role input stays `seat_tube`. The study STEP itself names the tire body `rear_wheel_tire` as the Rust build does.
- **Archive.** `archive: true` on the import behaves as in Python: the report and the supplied STEP go to the task archive and `project_task_get` returns them with `include_step: true`. The mounts have no archive option.
- **Errors.** Rejected input is `task_refused` (or `invalid_section`) and a failed task `task_failed` (or `section_failed`); the message is the one the tool returns.
- **Catalog asset.** The reviewed STEP and licence are embedded in the CLI, and each run checks the SHA-256 and that the asset is one closed solid.

### Persistent CAD jobs

The eight job tools also need the `step` feature and `--allow-path`. Jobs live in `jobs/` under the same output root as the build tools, so the server, its restarts and its workers must use the same `BIKECRAFT_OUTPUT_DIR`. The server checks the document plan, saves the request and returns at once. A separate `bikecraft-cli cad-worker` process builds the STEP and keeps running if the server stops. The server hands the worker the `jobs` folder it opened as an open handle on standard input, so the worker never reopens the output path and cannot be redirected outside `--allow-path`.

Each job folder holds `request.json`, `job.json` and `worker.log`. A completed attempt also has an `attempt-NNNN/` folder with the same five files as a build folder. Its manifest also records the job ID, attempt number, request hash and the engine and catalog identity. The status reports `queued`, `running`, `cancelling`, `complete`, `failed`, `cancelled` or `interrupted`, with `error` set to `null` or to `{code, message}`. Each attempt is saved as `queued` before its worker starts. A worker that stops without finishing leaves the job `interrupted`, and so does a queued attempt whose worker has not started after 20 seconds, for example after the server stopped while starting it. If a completed file no longer matches its hash, the job becomes `failed` with `artifact_corrupt`. In both cases, use `build_job_retry` to start the next attempt under the same ID. Earlier attempt folders stay in place for diagnosis. Jobs are never deleted automatically.

An `idempotency_key` of 1 to 200 characters sets the job ID. Repeating the same request, engine, catalog and timeout returns the existing job in any state. A different request under the same key is refused. Without a key, every call starts a new job. A retry is refused once the engine or catalog has changed. `BIKECRAFT_BUILD_TIMEOUT_SECONDS` lowers the 300 second build limit. The limit covers writing the files: the worker writes them into a hidden `.attempt-NNNN-*` folder, checks cancellation and the deadline once more, and only then renames it to `attempt-NNNN`. A worker stopped before that rename can leave the hidden folder behind. The server never reads or removes these folders and has no cleanup, so repeated crashes use disk space; you can delete them by hand while no worker of that job runs. Known limit: the final rename and the `job.json` write still run under the jobs lock, so on a stalled filesystem they can hold up status and cancel calls and end after the deadline.

`study` takes `kind` (`tandem` or `bakfiets`) and `configuration`. For a cargo bike it also takes `handlebar_deg`, which defaults to 0, and `bucket_wall_mm`. A study job never has tube end cuts.

`source_job_id` is retired. In Python, it updated a copy of a verified SolidCraft native model of an earlier job. The Rust jobs build new STEP bodies and do not keep a native model, so any non-null value is refused. To change a design, start a new job.


## Strumenti

| Strumento | Input principale | Risultato |
|---|---|---|
| `catalog_search` | query, kind, dimensions, interface, geometry_status opzionali | Record filtrati; compatibilità non valutata |
| `catalog_coverage` | nessuno | Conteggi dichiarati per tipo, famiglia e provenienza; fonti e compatibilità non verificate |
| `catalog_validate` | payload catalogo | Validazione schema, unità, ID e riferimenti alle fonti; nessuna installazione |
| `catalog_sources` | nessuno | Fonti e criteri di cura |
| `tube_cut` | codice, lunghezza, taglio iniziale, inversione | Stazioni/spessori e volume |
| `geometry_import_csv` | testo CSV, mappa colonne, riga, separatore | Spec, campi importati e default espliciti |
| `project_review` | document | Elenca gli stessi controlli da rivedere mostrati in Studio, con codici e riferimenti stabili. [Perimetro](specs/studio-ux.md#controlli-di-studio-da-cli-e-mcp) |
| `project_archive_save` | document | Archiviazione locale idempotente, con nome, tipo, data e identificatore della revisione. [Contratto](specs/project-archive.md) |
| `project_archive_list` | query, limit, before facoltativi | Metadati filtrati per nome, dal più recente, con cursore per la pagina successiva. |
| `project_archive_get` | revision | Progetto archiviato completo dopo verifica dell’impronta. |
| `project_share_export` | document | Cifra un progetto per la consegna offline. Restituisce file Base64 e chiave sensibile separati. [Contratto](specs/project-archive.md#condivisione-privata-offline) |
| `project_share_open` | file_base64, key | Autentica e riapre un progetto cifrato. [Contratto](specs/project-archive.md#condivisione-privata-offline) |
| `project_task_change_stem` | document, parameters, context, archive facoltativo | Propone il cambio di attacco manubrio e verifica lunghezza, angolo e spostamento del morsetto. |
| `project_task_check_cage` | document, parameters, context, archive facoltativo | Verifica l’allineamento nominale di un portaborraccia rispetto agli attacchi. |
| `project_task_import_yoke` | document, parameters, step_base64, context, archive facoltativo | Importa e misura uno yoke STEP in SolidCraft isolato. |
| `project_task_mount_supplied_accessory` | document, kind, parameters, target, step_base64, corridor_check o capsule_check facoltativo | Verifica quote e hash di una gabbia o di un adattatore STEP fornito, lo posiziona in uno studio CAD separato e conserva il file sorgente. Può verificare il cilindro o la capsula di approccio nominale di un boss dichiarato. [Contratto](harnesses/project-tasks.md#gabbia-o-adattatore-step-fornito-dallutente) |
| `project_task_mount_supplied_yoke` | document, parameters, target, step_base64, chainring_id, check_rear_tire, check_crank_arms, check_crank_sweep e check_chainstay_crank_sweep facoltativi | Verifica e posiziona uno STEP fornito. Può confrontarlo con la corona dichiarata, lo pneumatico posteriore e le pedivelle modellate nella posa salvata o sul giro completo. Il giro può essere confrontato anche con i foderi bassi espliciti. [Contratto](harnesses/project-tasks.md#yoke-step-fornito-dallutente) |
| `project_task_mount_catalog_reference` | document, component_id, target facoltativo | Inserisce uno STEP del catalogo in una copia CAD allineata al datum. Restituisce STEP, SolidCraft, rapporto e licenza. [Contratto](harnesses/project-tasks.md#riferimento-step-del-catalogo) |
| `project_task_get` | revision, include_step facoltativo | Riapre un rapporto di task e può restituire lo STEP originale. [Contratto](harnesses/project-tasks.md) |
| `project_template_extract` | document, kind | Template versionato per progetto, geometria, componenti, quote, note, livrea o impostazioni del ciclista. [Contratto](specs/project-templates.md) |
| `project_evidence` | document, changes | Sostituisce le evidenze delle quote numeriche di telaio indicate, con modifica atomica. [Contratto](SPECIFICATIONS.md#aggiornare-le-fonti-delle-quote) |
| `project_template_apply` | document, template | Progetto aggiornato con un solo gruppo sostituito e convalidato. |
| `project_rider` | document, configuration, phase_deg e include_frames opzionali | Calcola la postura sagittale e gli intervalli angolari campionati. Con `include_frames=true` restituisce anche le 72 pose ordinate del giro. [Studio](specs/rider-study.md) |
| `assembly_rider` | document, configuration | Salva le impostazioni del manichino nel documento, oppure le rimuove con `null`. [Studio](specs/rider-study.md) |
| `project_fit` | document, scheme e measurements opzionali | Confronta quote di sella, cockpit, pedivella e manichino, con misure mancanti o stimate, scarti e applicabilità. `scheme="rider-direct"` seleziona il rilievo del ciclista. [Fit](specs/fit-advisor.md) |
| `project_fit_apply` | document, target, scheme e measurements opzionali | Applica un obiettivo con i vincoli del progetto. `rider_anatomy` aggiorna le sole misure indicate nello schema. [Fit](specs/fit-advisor.md) |
| `project_uci` | document, profile e measurements facoltativi | Controllo dimensionale UCI parziale, con limiti e origine delle misure. [Contratto](specs/uci-checks.md) |
| `frame_solve` | spec | Punti, tubi, assetto, avvertenze |
| `frame_workshop` | document, origine, inclinazione e prolunghe opzionali | Quote d’attrezzaggio e distinta di taglio, anche come CSV. [Convenzioni](specs/workshop-report.md) |
| `frame_miter_cnc` | document, joint, machine, end_joint e head_diameters_mm opzionali | Traccia e G-code LinuxCNC X/A di sola simulazione (`scope` `simulation_only`) per un’estremità tonda. Con `end_joint` restituisce due programmi in `programs` per un tubo diritto. Con `machine.drill` aggiunge `drill` con coordinate degli attacchi e programma di foratura separato per il backplot. [Profilo e limiti](specs/miter-cnc.md) |
| `frame_miter` | document, joint, head_diameters_mm, output e paper opzionali | Riepilogo per sorgente diritta circolare o ovale a sezione costante. `top_seat` studia il giunto dell’orizzontale sul piantone e usa `seat_joint_inset` dal progetto. `seat_bb` sviluppa la sgolatura del piantone sul movimento, con la linea del piano del telaio e la tangente inferiore per un piantone piegato. `down_bb_seat` combina movimento e tratto inferiore del piantone. `svg`, `pdf` o `dxf` per la dima 1:1. `profile` per i punti campionati. [Convenzioni](specs/miter-templates.md) |
| `project_annotations` | document, annotations | Sostituisce quote e note della vista laterale. [Contratto](specs/drawing-annotations.md) |
| `drawing_sheet` | document e impostazioni facoltative | Tavola SVG fisica con scala, revisione, carattere e lingua del cartiglio. Accetta anche un template di tavola da Studio. [Contratto](specs/drawing-sheet.md) |
| `drawing_dxf` | document, view opzionale | Vista DXF 1:1 in millimetri con revisione e livelli di linework |
| `drawing_pdf` | pages (document, vista e impostazioni per pagina) | PDF vettoriale in Base64 e metadati ordinati per pagina. [Contratto](specs/drawing-sheet.md#pdf-vettoriale) |
| `drawing_image` | documento, vista, formato e larghezza oppure impostazioni tavola e dpi | PNG, JPG o BMP in Base64 con dimensioni e revisione. [Contratto](specs/drawing-sheet.md#png-jpg-e-bmp) |
| `drawing_batch` | pages e formato SVG o PDF | Archivio ZIP con una tavola per elemento e indice con revisioni. [Contratto](specs/drawing-sheet.md#esportazione-in-blocco) |
| `construction_fields` | — | Quote di costruzione, unità e colonne predefinite. [Contratto](specs/construction-table.md) |
| `construction_table` | documents, fields facoltativo | CSV configurabile e righe strutturate con revisione per 1–1000 progetti. [Contratto](specs/construction-table.md) |
| `drawing_compare` | current, reference, anchor e language facoltativi | Livelli laterali, revisioni, allineamento e differenze di quota. Con un riferimento include il CSV delle differenze. [Contratto](specs/drawing-comparison.md) |
| `photo_calibration` | dimensioni, due punti in pixel, due punti X/Z e language facoltativa | Matrice di similarità per sovrapporre la foto. [Contratto](specs/drawing-comparison.md#calibrazione) |
| `morph_gif` | start, end, language e impostazioni facoltative | GIF geometrico in Base64 con revisioni e quote campionate. [Contratto](specs/drawing-morph.md) |
| `rider_gif` | document, configuration, phase_deg, frame_count, width_px, delay_ms e repeat facoltativi | GIF laterale di un giro con revisione, configurazione effettiva, camera e fasi campionate. [Contratto](specs/drawing-morph.md#gif-della-pedalata) |
| `steering_gif` | documento, angoli e opzioni facoltative | GIF in pianta con revisione, camera e pose campionate. [Contratto](specs/drawing-morph.md#gif-dello-sterzo) |
| `project_drawing` | document, view e chainline opzionali | SVG con annotazioni laterali o quote di linea catena in pianta (`active` o `mean`) |
| `frame_draw` | spec, view: `side` o `top` | Disegno SVG generato dalla stessa geometria del CAD |
| `assembly_mass_properties` | document, changes opzionale | Inventario e baricentro con incertezze di massa, posizione e appoggi. [Convenzioni](specs/mass-bom.md) |
| `assembly_drivetrain` | document, changes opzionale | Trasmissione generica, riferimenti e rapporti; [convenzioni](specs/drivetrain-assembly.md) |
| `assembly_front_end` | document telaio/assieme, changes opzionale | Aggiunta o modifica di forcella e cockpit generici. `changes.suspension` accetta corsa e compressione in mm. [Convenzioni](specs/parametric-components.md#forcella-sospesa) |
| `front_stack_check` | document assieme, measurements facoltative | Riporta lo sviluppo assiale nominale fino alla sommità dell’attacco e identifica le misure mancanti. [Riferimento](specs/parametric-components.md#sviluppo-assiale-fino-alla-sommità-dellattacco) |
| `project_boss_access` | document, configuration | Capsula utensile dichiarata per boss e limiti rispetto a borracce, tubi del telaio e anelli gabbia opzionali; piantone standard curvo esplicitamente non valutato. [Contratto](specs/accessory-mounts.md#accesso-nominale-ai-boss) |
| `project_cable_steering` | document, configuration | Campiona i percorsi delle guaine dichiarati intorno all’asse di sterzo. Restituisce stati per posa e inviluppi dei campioni fattibili. [Contratto](specs/cable-routing.md#studio-di-sterzata-campionata) |
| `brake_bolt_projection_check` | configuration, bolt_1 e bolt_2 facoltativi | Confronta le due sporgenze dichiarate delle viti del Flat Mount posteriore SRAM diretto. [Riferimento](specs/disc-brake-assembly.md#sporgenza-delle-viti-flat-mount-posteriori-sram) |
| `brake_post_mount_thread_check` | configuration, boss_1 e boss_2 facoltativi | Confronta le profondità dichiarate di filetto completo nei due supporti Post Mount SRAM della forcella o del telaio selezionato. [Riferimento](specs/disc-brake-assembly.md#profondità-di-filetto-dei-supporti-post-mount-posteriori-sram) |
| `brake_post_mount_lateral_check` | configuration, hub_standard, offset_mm, uncertainty_mm, evidence facoltativi | Confronta la quota laterale X dichiarata del Post Mount posteriore con il nominale SRAM per il mozzo selezionato. [Riferimento](specs/disc-brake-assembly.md#posizione-laterale-dellattacco-post-mount-posteriore-sram) |
| `brake_zipp_rotor_seat_check` | configuration, hub_standard, offset_mm, uncertainty_mm, evidence facoltativi | Confronta la faccia di appoggio del rotore dei mozzi posteriori Zipp a sei viti con la quota D di fonte. [Riferimento](specs/disc-brake-assembly.md#faccia-di-appoggio-del-rotore-sui-mozzi-posteriori-zipp-a-sei-viti) |
| `brake_rear_flat_mount_height` | rotor_diameter_mm, datums | Misura la quota A dall’asse posteriore alle facce di appoggio Flat Mount e confronta il nominale SRAM. [Riferimento](specs/disc-brake-assembly.md#altezza-delle-facce-flat-mount-posteriori-sram) |
| `brake_rear_flat_mount_thickness` | nominal_thickness_mm, datums | Confronta lo spessore dei due boss Flat Mount posteriori tra sede rondella e appoggio pinza. [Riferimento](specs/disc-brake-assembly.md#spessore-dei-boss-flat-mount-posteriori-sram) |
| `brake_rear_flat_mount_lateral` | hub_spacing_mm, datums | Misura la quota C dalla battuta lato freno al centro delle cave Flat Mount posteriori secondo SRAM. [Riferimento](specs/disc-brake-assembly.md#offset-laterale-delle-cave-flat-mount-posteriori-sram) |
| `brake_front_flat_mount_bracket` | rotor_pair, datums | Misura A e B della forcella SRAM Flat Mount con staffa anteriore. Confronta anche l’offset laterale e la profondità del filetto completo se dichiarati. [Riferimento](specs/disc-brake-assembly.md#quote-a-e-b-del-flat-mount-anteriore-sram) |
| `brake_front_flat_thru_slots` | datums | Confronta le due quote di sezione delle cave della forcella SRAM Flat Thru. [Riferimento](specs/disc-brake-assembly.md#dimensioni-delle-cave-flat-thru-anteriori-sram) |
| `brake_rear_flat_mount_report` | request | Raccoglie A, C, interasse e spessore boss su datumi condivisi, separando nominali, tolleranze e verifiche mancanti. [Riferimento](specs/disc-brake-assembly.md#rapporto-cumulativo-flat-mount-posteriore) |
| `brake_is_fork_hole_check` | configuration, spacing, upper_bore e lower_bore facoltativi | Confronta interasse e diametri dei due fori dell’attacco IS della forcella secondo SRAM. [Riferimento](specs/disc-brake-assembly.md#fori-dellattacco-is-della-forcella-secondo-sram) |
| `brake_is_rear_mount_report` | request | Confronta interasse, fori, distanze dall’asse, spessori e battute di un attacco IS posteriore con la tavola Shimano C-074. [Riferimento](specs/disc-brake-assembly.md#attacco-is-posteriore-secondo-shimano) |
| `brake_paul_racer_reach_check` | reach_mm, uncertainty_mm, evidence | Confronta la portata diagonale dichiarata del Paul Racer Center Mount con la scheda prodotto. [Riferimento](specs/disc-brake-assembly.md#portata-del-paul-racer-center-mount) |
| `brake_is_fork_axle_check` | configuration, datums facoltativi | Confronta le distanze degli assi misurati dei due fori dall’asse ruota con il disegno SRAM IS anteriore. [Riferimento](specs/disc-brake-assembly.md#posizione-dei-fori-is-rispetto-allasse-ruota) |
| `brake_is_fork_thickness_check` | configuration, upper_lug e lower_lug facoltativi | Confronta gli spessori dichiarati delle alette IS della forcella secondo SRAM. [Riferimento](specs/disc-brake-assembly.md#spessore-delle-alette-is-della-forcella) |
| `project_steering` | document, analysis, angle_deg, step_deg, tolerance_mm e mounted_clearance facoltativi | Posa e limiti di sterzata per scarpe o avantreno. `mounted` confronta sfere delle mani e capsule delle leve dichiarate con borracce fisse, con `include_frame_bag` la borsa modellata se presente e, con `include_frame_tubes`, con sterzo, orizzontale e obliquo. [Contratto](specs/steering-study.md#mani-leve-e-borracce-sul-telaio) |
| `project_fork_steering_envelope` | document, from_deg, to_deg, max_step_deg, max_step_mm e tolerance_mm facoltativi | Limiti continui conservativi gomma–obliquo su sterzo e compressione, con limite di 256 pose. [Contratto](specs/steering-study.md#sterzo-e-compressione-congiunti) |
| `project_fork_travel` | document, max_step_mm, tolerance_mm e steering_angle_deg facoltativi | Campioni e intervalli lungo tutta la corsa, a un angolo di sterzo fisso (0° per default), per gomma–obliquo e gomma–corona. [Contratto](specs/steering-study.md#corsa-completa-della-forcella) |
| `project_rear_triangle` | document, configuration completa opzionale | Carro generico, OLD e riferimenti distinti, [ponticelli opzionali](specs/rear-triangle.md#ponticelli-dei-foderi) |
| `assembly_solve` | document | Profili delle ruote montate, riferimenti agli assi e assetto a terra |
| `assembly_draw` | document, view: `side`, `top` o `cockpit` (con avantreno) | Disegno SVG dell'assieme |
| `assembly_build` | document | Assieme SolidCraft, STEP e verifiche dimensionali |
| `project_wizard` | action, draft, answers, move e version facoltativi | Avvio, ripresa, modifica e conferma della [bozza portabile](specs/project-wizard.md); `version: 2` avvia il wizard bici (uso, topologia, profilo del ciclista, preferenza di postura) |
| `frame_build` | spec | Percorsi dei nuovi artefatti e stato |
| `tube_interior_check` | bundle, role, fraction opzionale | Sezione interna di un tubo tondo rastremato su copie temporanee del nativo e STEP; prova limitata alla stazione scelta. [Contratto](specs/advanced-tubing.md#sezione-interna-cad-su-copia) |
| `tube_interior_check_stations` | bundle, role, fractions | Fino a otto sezioni indipendenti, con esito locale o non verificabile; nessuna prova del minimo globale. |
| `build_job_start` | document, idempotency_key, source_job_id e miter_joints opzionali | Job persistente nuovo o aggiornamento da una sorgente verificata, con [tagli opzionali](specs/miter-templates.md#tagli-opzionali-nel-modello-cad); [contratto](specs/cad-revision-updates.md). Rust MCP retires `source_job_id`: see [Persistent CAD jobs](#persistent-cad-jobs). |
| `build_job_status` | job_id | Stato del job e verifica degli artefatti |
| `build_job_cancel` | job_id | Richiesta di annullamento; attendere lo stato terminale |
| `build_job_retry` | job_id | Nuovo tentativo con lo stesso ID, se motore e input coincidono |
| `catalog_export_database` | nessuno | Nuovo SQLite in cartella univoca |
| `frame_interfaces` | spec | Datum del telaio e convenzioni degli assi |
| `frame_connectivity` | document | Componenti del grafo nominale dei membri, attacchi dichiarati e datum astratti; non verifica contatti o resistenza. [Contratto](specs/frame-topology.md#connettività-nominale) |
| `frame_to_graph` | document | Deriva un documento grafo generale da un telaio salvato con tubi rettilinei uniformi; elenca i membri rappresentati e i proxy esclusi, rifiuta con tutte le cause la geometria non rappresentabile. Nominale. [Contratto](specs/general-graph.md#derivazione-da-un-telaio-salvato) |
| `project_connectivity` | document, kind, configuration e handlebar_deg facoltativi | Grafo nominale di telaio, assieme o studio salvato; gli studi scelgono tipo e opzioni. Per frame, tandem, cargo, power_unit e beam include la vista comune `nominal_graph`; tandem e cargo conservano anche `front_frame` e `base_frame`. Il tipo `graph` accetta un documento generale di membri, giunzioni e datum ed è un’operazione core/WASM. [Formato](specs/special-topology-connectivity.md#formato-comune-nominal_graph) |
| `component_place` | request con source/target | Trasformazione rigida; compatibilità non valutata |

`spec` è validata tramite Pydantic: i campi sconosciuti e le misure non finite vengono rifiutati. `{}` seleziona il caso dimostrativo Albarda; i default non sono misure universali di biciclette. Usare il JSON completo per una build riproducibile.

Esempio:

```json
{"spec":{"name":"Albarda M, prova reach +20","reach":402}}
```

Per un tubo il lato iniziale corrisponde all’estremità verniciata Columbus; con `reverse=true` è l’estremità opposta. `trim_start` e `trim_end` sono rimozioni dal grezzo orientato, non percentuali di scala.

Il server non espone shell, codice Python libero o comandi CAD arbitrari. I comandi CAD sono prodotti internamente. Una build crea sempre una cartella nuova, ha un timeout di cinque minuti e registra lo stato di fallimento; gli artefatti parziali non sono risultati validati.

## CSV imports

BikeCraft accepts tables with headers and one bicycle per row. Mapping presets also support vertical tables keyed by measurement label. Use millimetres and degrees, a decimal point, and comma, semicolon or tab delimiters. Enter numeric values without unit suffixes.

Mappa di esempio per `examples/geometry-table.csv`:

```json
{"Reach":"reach","Stack":"stack","HA":"head_angle","HT":"head_length","SA":"seat_angle","ST":"seat_length","CS":"chainstay","Drop":"bb_drop"}
```

Il risultato elenca i campi completati con default. Non accettarli come quote rilevate dal file.

Il contratto dei nuovi datum e del posizionamento è descritto in [INTERFACES.md](INTERFACES.md). L’elenco aggiornato è disponibile attraverso `tools/list` del server.

Gli strumenti `spec_normalize`, `spec_compare` e `document_build` gestiscono documenti versionati e preservano la provenienza. Vedere [SPECIFICATIONS.md](SPECIFICATIONS.md). I vecchi strumenti che ricevono `FrameSpec` restano disponibili.

`geometry_import_bikegeocalc(source, kind)` previews a new project from a geometry calculator JSON export (`kind: "file"`) or a complete share link (`kind: "link"`), decoded locally, with the measurements read, derived and assumed. [Import contract](specs/geometry-calculator-import.md)

`import_preset_save`, `import_preset_list` e `geometry_import_preset` aggiungono preset persistenti, conversioni di unità esplicite e import multi-riga. Formato e limiti: [IMPORT_PRESETS.md](IMPORT_PRESETS.md).

I [job persistenti](specs/build-jobs.md) espongono cancellazione, ripetizione e recupero dopo il riavvio, con i limiti di timeout e piattaforma dichiarati. CLI, Studio e MCP condividono lo stesso gestore.

## Libreria e provenienza

`component_library`, `component_preset_validate`, `component_library_validate`, `component_preset_extract`, `component_preset_apply` e `component_presets_inspect` elencano e riusano preset generici. L’applicazione restituisce documento proposto, differenze e avvisi senza sovrascrivere file; il progetto conserva la revisione applicata. `component_asset_verify` riceve bytes STEP base64 limitati, mai un percorso host arbitrario: controlla hash, unità supportate e datum dichiarato, senza certificare geometria, fedeltà vendor o diritti. `catalog_manifest` e `catalog_source_verify` espongono impronte e confronto con bytes forniti, senza verificare URL online. [Contratto e limiti](specs/component-library.md).

## Carro posteriore per un agente

`project_rear_triangle` riceve `document` e, facoltativamente, una `configuration` **completa**. Senza configurazione crea una proposta generica modificabile a partire dal progetto; restituisce `{"document": ...}` e non salva file. Un assieme risolto con `assembly_solve` espone carro, piani dei forcellini e report in `geometry.rear_triangle`; le righe di distanza sono in `geometry.rear_triangle.clearance.rows`. Le piastre e i foderi sono geometrie di studio, non pezzi OEM o verifiche di conformità UDH/T-Type.

Different stays per side (#136, #137): the four stays are always resolved independently. `configuration.chain_stays_per_side` and `configuration.seat_stays_per_side` (also accepted in `project_geometry` `changes.rear_triangle`) declare that a family differs per side; they are written only when true and change no geometry. Without them Studio keeps the two stays mirrored, unless they already differ. Each side has its own rows in `clearance.rows`, cut list member and STEP solid. [Contract](specs/rear-triangle.md#different-stays-per-side)

Per il giro completo delle pedivelle, filtrare le righe con `target_kind: "crank_sweep"`. Le righe `"crank_proxy"` mantengono la posizione attuale. Il report riguarda gli ingombri parametrici e restituisce intervalli per ciascun fodero basso. [Contratto](specs/rear-triangle.md#distanze-di-studio)

Una voce di `changes.chainrings` o `changes.cassette` in `assembly_drivetrain` può dichiarare `outer_diameter_mm`. `assembly_solve` restituisce le verifiche del cilindro esterno con `target_kind: "sprocket_outer_envelope"`. Lo spessore della voce è centrato sulla linea catena. [Contratto](specs/drivetrain-assembly.md#diametro-esterno-per-la-luce-dal-carro)

Una corona può dichiarare `bolt_heads` in `changes.chainrings`. `assembly_solve` distingue i cilindri nella fase corrente in `drivetrain.primitives` dalle righe di distanza `chainring_bolt_sweep` sull’intero giro. [Contratto](specs/drivetrain-assembly.md#teste-dei-bulloni-della-corona)

Per una dima lato forcellino, dichiarare il cilindro misurato in `configuration.dropouts.hoods.left` o `drive`. Poi chiamare, ad esempio, `frame_miter(document, joint="chain_left_dropout", output="pdf")`. `frame_workshop` riporta anche il taglio posteriore e, su un fodero diritto con due profili utilizzabili, le distanze fra i tagli. [Campi e limiti](specs/miter-templates.md#dime-lato-forcellino)

Se la flangia occupa un settore, impostare `configuration.stays.<fodero>.dropout_flange` con `cylinder`, `center_angle_deg` e `sweep_deg`. Il settore prevale sul cilindro comune. `frame_miter` restituisce `target.flange_sector` e rende disponibile la dima solo con un profilo compatibile. `frame_workshop` restituisce l’esito in `flange_status` e sospende le quote fra i tagli se il profilo supera il settore. [Contratto del settore](specs/miter-templates.md#dime-lato-forcellino)

`target.flange_sector` include gli intervalli di stazione `stock_start_station_range_mm` e `contact_station_range_mm`, riferiti a `target.start_mm`. Lo stato `axial_edge` sospende la dima e la distanza fra i tagli anche se il superamento del bordo cade fra due campioni. [Convenzione delle stazioni](specs/miter-templates.md#dime-lato-forcellino)

Per includere il solido della flangia nei file CAD, dichiarare `configuration.stays.<fodero>.dropout_flange.wall_mm`. Il piano CAD Python genera il corpo `rear_flange_<fodero>`. Il solido resta separato dalla piastra e dal tubo. [Generazione delle flange](specs/miter-templates.md#dime-lato-forcellino)


Esempio Python con un client MCP reale: legge l'assieme fornito nel repository, attiva il carro generico, imposta uno slider e legge il rapporto. Eseguire dalla radice del repository nell’ambiente Python del progetto: il server parte dalla sorgente di questo checkout.

```python
import asyncio
import copy
import json
import sys
from pathlib import Path

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
from bikecraft.solidcraft import decode_result

async def main():
    document = json.loads(Path("examples/albarda-custom-assembly.json").read_text())
    server = StdioServerParameters(
        command=sys.executable, args=["-m", "bikecraft.server"],
        env={"PYTHONPATH": str(Path("src").resolve())},
    )
    async with stdio_client(server) as (read, write):
        async with ClientSession(read, write) as session:
            await session.initialize()
            # Omettere configuration inizializza le ipotesi generiche esplicite.
            created = decode_result(await session.call_tool(
                "project_rear_triangle", {"document": document}
            ))
            document = created["document"]
            config = copy.deepcopy(document["frame"]["geometry"]["rear_triangle"])
            config["dropouts"].update(
                mode="slider", slider_min_mm=0, slider_max_mm=10,
                slider_position_mm=5,
            )
            changed = decode_result(await session.call_tool(
                "project_rear_triangle", {"document": document, "configuration": config}
            ))
            solved = decode_result(await session.call_tool(
                "assembly_solve", {"document": changed["document"]}
            ))
            rear = solved["geometry"]["rear_triangle"]
            print(rear["dropouts"]["reference_spacing_mm"])
            for row in rear["clearance"]["rows"]:
                print(row["stay_id"], row["target_id"], row["status"],
                      row["lower_mm"], row["upper_mm"])

asyncio.run(main())
```

Il valore OLD del mozzo e i piani dei forcellini sono distinti; i valori iniziali del carro generico sono ipotesi, non misure. A telaio libero la regolazione mantiene la quota carro pilotante e sposta il carrier; con telaio bloccato sposta asse, ruota e cassetta mantenendo i foderi fermi, salvo un blocco esplicito della quota carro. Le righe `unknown` e `inconclusive` non attestano spazio sufficiente; `overlap` riguarda l'inviluppo conservativo della geometria dichiarata, non prova il contatto di componenti reali. Le corone sono anelli al raggio primitivo senza denti e le pedivelle sono box alla fase corrente. [Contratto e limiti](specs/rear-triangle.md).

Per un protocollo versionato con errori strutturati, `core_execute` riceve l'oggetto `{"request": {"contract_version": 1, "request_id": "rear-1", "operation": "project.rear_triangle", "payload": {"document": document}}}`; `document` è l'oggetto JSON del progetto, non una stringa o un percorso. Il risultato mantiene ID richiesta, motore ed errori nell'envelope. `tools/list` rimane la fonte degli schemi effettivi.

`project_geometry` accetta sia un documento telaio sia un assieme; l’agente può usare `changes` per aggiornare il carro esistente e `constraints` per i blocchi. La regressione CLI e stdio di scoperta, modifica e recupero ha passato 2 test in [test_rear_triangle_channels.py](../tests/test_rear_triangle_channels.py).

Per mantenere insieme distanza ruota–piantone e altezza da terra, passa `values.rear_wheel_gap` e `values.bb_height` a `project_geometry`. Con trasmissione montata puoi usare `values.pedal_axle_height` al posto di `values.bb_height`. Negli edit successivi puoi omettere i target per mantenere quelli del documento, anche con BB drop. Usa `wheel_changes.rear.tire_height_mm` per modificare lo pneumatico montato. [Geometria, esempio e limiti](specs/rear-wheel-gap.md)

Per togliere l’orizzontale o aggiungere tubi a un telaio, passa `changes.topology` a `project_geometry`. Gli attacchi seguono una frazione della lunghezza sviluppata dei tubi ospiti. Passa `topology: null` per ripristinare la configurazione standard. [Campi, esempio e limiti](specs/frame-topology.md#automazione-e-salvataggio)

`project_bakfiets` usa il progetto come riferimento per carro e asse manubrio. Risolve il tirante fra i due assi, la posa della forcella e l’assetto neutro. Accetta `handlebar_deg` e `configuration` e lascia invariato il progetto. [Parametri, CLI e limiti](specs/bakfiets-study.md#cli-e-mcp)

`project_longtail` legge un telaio e due ruote dichiarate e risolve il piano posteriore longtail: assetto a terra con raggi diversi, interasse, sbalzo, quota del piano, distanza ruota-piano e vista laterale in polilinee. La configurazione dichiara il piano; non aggiunge membri al telaio e non verifica il carico. Un piano davanti al movimento centrale viene rifiutato come long john e rimanda a `project_bakfiets`. `bikecraft longtail ... --svg` esporta la vista 2D. [Contratto, fonti e limiti](specs/cargo-longtail.md)

`bakfiets_document_create` riunisce telaio, configurazione risolta e posa esplicita in un documento di studio versionato distinto. L'opzione `bucket_wall_mm` aggiunge un cassone aperto nominale separato; non verifica i fissaggi. `bakfiets_document_load` e `bakfiets_document_solve` lo validano e risolvono; `bakfiets_document_build` avvia un job CAD persistente, consultabile con `build_job_status`. [Formato e limiti](specs/bakfiets-study.md#documento-portabile-dello-studio-cad)

`project_tandem` risolve due postazioni e i circuiti di sincronizzazione e trasmissione finale. Accetta il progetto di riferimento e una configurazione facoltativa separata. [Parametri, CLI e limiti](specs/tandem-study.md#cli-e-mcp)

`tandem_build` usa lo stesso progetto e la stessa configurazione per creare un modello CAD nominale dei tubi. Restituisce la cartella STEP e il rapporto di verifica separati dal progetto. [Contratto e limiti](specs/tandem-study.md#studio-cad-nominale)

`tandem_document_create` raccoglie telaio e configurazione risolta in un documento di studio versionato distinto; `tandem_document_load` e `tandem_document_solve` lo validano e lo risolvono. `tandem_document_build` avvia un job CAD persistente verificato, consultabile con `build_job_status`. [Formato e limiti](specs/tandem-study.md#documento-portabile-dello-studio-cad)

`beam_document_create`, `beam_document_load`, `beam_document_solve` e `beam_document_build` operano su uno studio beam distinto con tubi dichiarati e datum sella indipendente. `beam_document_create` accetta facoltativamente `rear_support` con piastre, asse e attacchi nominali dichiarati. La build sincrona omette il piantone e gli altri corpi non dichiarati. [Contratto e limiti](specs/beam-study.md)

`project_power_unit` calcola ingombri, riferimenti e scostamenti dei punti dichiarati. `power_unit_build` genera il modello di studio in SolidCraft e STEP. Entrambi accettano il progetto e una configurazione facoltativa. [Parametri ed esempio](specs/power-unit-study.md#cli-mcp-e-cad)

`project_connectivity` è l'accesso comune ai rapporti nominali: per un telaio o assieme richiede `kind`, mentre un documento di studio salvato seleziona da sé tipo, configurazione e posa e rifiuta override o un `kind` diverso. Per frame, tandem, cargo, power_unit e beam la risposta include `nominal_graph`, la vista comune composta dai sottografi risolti; il tipo `graph` restituisce un grafo dichiarato indipendente dai ruoli telaio, con datum separati e nessun corpo CAD, validate dal core; il telaio conserva i propri ID, tandem e cargo fondono solo i corpi dichiarati condivisi e i datum astratti restano ancoraggi. Nel power_unit la vista è di sola posa, senza archi; nel beam i nodi nominali e le piastre virtuali sono espliciti. Un telaio con
`topology.omit_seat_tube` è supportato solo da `frame_connectivity` e
`project_connectivity`; gli altri tool che richiedono la geometria ordinaria
restituiscono un errore esplicito. Per bakfiets e tandem il grafo conserva anche i campi additivi `base_frame` e `front_frame`. La [matrice delle topologie speciali](specs/special-topology-connectivity.md#formato-comune-nominal_graph) elenca fixture, canali e limiti; i collegamenti restano nominali e non sono giunti fisici.

### Tolleranze degli appoggi

In `assembly_mass_properties` passa `ground_uncertainty` dentro `changes`. Le coppie degli assi sono scostamenti simmetrici X/Z in millimetri nel riferimento del telaio. Usa zero per fissare una quota. `ground_uncertainty: null` rimuove le tolleranze.

```json
{
  "ground_uncertainty": {
    "front_axle_xz_mm": [1, 1],
    "rear_axle_xz_mm": [1, 1],
    "front_radius_mm": 2,
    "rear_radius_mm": 2,
    "source": "Tolleranze di montaggio e misure gomme"
  }
}
```
