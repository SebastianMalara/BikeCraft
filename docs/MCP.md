# BikeCraft MCP

BikeCraft's Rust MCP server works with bicycle project JSON. An agent can start a frame, resolve fits and clearances, inspect provenance, make drawings, and build checked STEP files. Tools that propose an edit return a new document for you to review and save. Keep the saved project as the working copy.

## Quick start

No native installer containing this version of the Rust server has been published yet. If you have a native build that bundles the CLI, set your MCP client's command to its absolute path. On macOS that is typically /Applications/BikeCraft.app/Contents/MacOS/bikecraft-cli, on a Debian install /usr/bin/bikecraft-cli, and on Windows bikecraft-cli.exe beside BikeCraft.exe.

From a checkout, build the CLI with STEP support:

```sh
cargo build --release --locked -p bikecraft-cli --features step
```

Configure the client to launch the executable as a subprocess over standard input and output. For example, in a client that accepts an mcpServers object:

```json
{
  "mcpServers": {
    "bikecraft": {
      "command": "/absolute/path/to/BikeCraft/target/release/bikecraft-cli",
      "args": ["mcp"]
    }
  }
}
```

Initialize the connection and use `tools/list` for argument schemas. In a terminal, `bikecraft-cli tools` shows the same registry. The server uses stdout for protocol messages and stderr for diagnostics. Run `bikecraft-cli skill bikecraft-mcp` for a short built-in guide.

For a new design, start with `project_presets` and `project_new`. Edit the returned document with `project_geometry`, resolve the frame with `frame_solve`, and use `assembly_solve` for a built-up bicycle. Compare revisions with `spec_compare`. Read warnings and check the sources before committing to dimensions.

## Allowed folders

MCP is read-only by default. To allow writes, start it with `bikecraft-cli mcp --allow-path /absolute/path/to/output`. Repeat `--allow-path` for each existing root you want to grant. If a folder is missing when the server starts, create it and restart the server before writing there. Paths containing `..` are refused. Pass project JSON through tool arguments. For inline tool calls, `bikecraft-cli call` supports tools that do not need a write grant.

- CAD exports use the requested output directory, then `BIKECRAFT_OUTPUT_DIR`, then `build/bikecraft` relative to the server's working directory. Persistent jobs use the `jobs` subfolder of that root.
- Private archives use Studio's local data directory. Set `BIKECRAFT_DATA_DIR` to select a different one. Grant that folder to save snapshots or archive task reports. Snapshot reads need no write grant. A retired multi-user database marker causes archive operations to be refused.
- CSV presets use `BIKECRAFT_PRESET_DIR` as given. Otherwise, they use the `presets` subfolder of `BIKECRAFT_OUTPUT_DIR`, then `BIKECRAFT_DATA_DIR`, then the CLI's platform data directory. On Linux the platform default is `$XDG_DATA_HOME/BikeCraft/presets` or `~/.local/share/BikeCraft/presets`. Grant the preset folder or an existing parent to save presets.

## Parts library

Select a library with `bikecraft-cli --parts-dir /absolute/path/to/Parts mcp`. The fallback is `BIKECRAFT_PARTS_DIR`, then `~/Documents/BikeCraft/Parts`. CLI and MCP share this library. Grant its folder for MCP draft saves or imports.

1. Get units, required fields and mounting datums with `parts_kinds`. In a [part envelope](specs/parts-format-v1.md), keep the printed reading in `record.printed` and cite the value in `record.field_sources`. Record the document title, page or section, URL or bare filename, official status and hash when available. Keep sources for different fields separate. Leave unknown facts absent. For a measurement, `measurement.covers` lists the values it supports, such as `thickness.1`.
2. Check readiness with `parts_validate` and its local profile. Save an incomplete record with `parts_draft_create` and revise it with `parts_draft_update`, passing the current revision. Unknown fields can warn during drafting and block confirmation.
3. Review and confirm the draft with `bikecraft-cli parts confirm user:my-fork` in a terminal. The review groups readings by their cited sources and asks for acknowledgement of geometry drivers, conversions and conflicts. Ready records can be selected in `parts_list`. Use `part_apply` to propose an installation. Review the returned document and warnings before saving; the project keeps its own pinned part copy.
4. Use `parts_export` for portable bundles and `parts_import_preview` to check conflicts. `parts_import` creates drafts and protects ready records. Keep private notes and draft inputs in a personal CLI backup. Ordinary sharing leaves those fields out.

Datasheet URLs use HTTP or HTTPS without credentials. Only an unknown measured value in mm may be null. A reviewer can use `bikecraft-cli parts show user:my-fork --json --review` to get its revision and review tokens, then pass the revision and each reviewed `--check` to `parts confirm --json`. Use `--convert-axial` when importing a fork measurement marked as axial with its offset recorded.

## Tools by job

### Frame

| Tool | Job |
| --- | --- |
| `project_presets` | List editable starting geometries. |
| `project_new` | Create a versioned project with explicit assumptions. |
| `spec_normalize` | Validate or migrate a specification and make conventions explicit. |
| `project_geometry` | Edit frame or assembly geometry and its persistent locks. |
| `frame_solve` | Resolve frame centreline points and tube cuts. |
| `spec_compare` | Compare saved geometry and evidence separately. |
| `project_evidence` | Replace evidence for selected dimensions without changing geometry. |
| `project_size_run` | Preview or apply an editable size family. |
| `project_use_variant` | Return an independent variant of an ordinary bike. |
| `project_rear_triangle` | Propose generic stays and dropout plates. |
| `frame_connectivity` | Show nominal connections and datums in a frame. |
| `project_connectivity` | Show nominal connections in a frame, assembly or saved study. |
| `frame_interfaces` | Report named assembly datums, axes and their sources. |
| `frame_to_graph` | Convert supported straight round-tube geometry and report exclusions. |
| `project_joining` | Read or edit joining choices at frame and joint level. |
| `project_template_extract` | Capture a reusable template from a project. |
| `project_template_apply` | Apply a template while preserving unrelated groups. |
| `project_review` | Return Studio's review findings. |
| `tube_cut` | Clip the stock profile and keep the original butting dimensions. |
| `frame_workshop` | Report fixture coordinates and cut-list lengths. |
| `frame_miter` | Study a supported tube-end joint. |
| `frame_miter_cnc` | Return a simulation of round-tube miters and optional boss drilling. |

### Components

| Tool | Job |
| --- | --- |
| `assembly_solve` | Resolve wheel, ground and component fit references. |
| `assembly_front_end` | Add or edit the fork, headset, stem and handlebar. |
| `assembly_seating` | Add or edit the saddle and seatpost. |
| `assembly_drivetrain` | Add or edit drivetrain envelopes and gearing. |
| `assembly_brakes` | Add or edit nominal rim or disc brake envelopes. |
| `assembly_accessories` | Replace tube-relative boss patterns and resolve equipment. |
| `assembly_cables` | Edit cable fittings and resolve paths. |
| `assembly_cargo` | Edit a frame bag or rear-rack load envelope. |
| `assembly_fenders` | Edit fenders and report tire clearance. |
| `assembly_pump` | Position a pump and check tube clearance. |
| `assembly_rack` | Position a rear rack and check tire and fender clearance. |
| `assembly_mass_properties` | Apply explicit mass evidence and return an analysis. |
| `component_place` | Calculate a rigid placement between two datums. |
| `front_stack_check` | Check steerer reach to the stem and report missing inputs. |
| `component_library` | List reusable component parts and generic presets. |
| `component_library_validate` | Validate a portable preset library without installing it. |
| `component_preset_validate` | Validate one preset and its field sources. |
| `component_preset_extract` | Copy a mounted component into a portable preset. |
| `component_preset_apply` | Preview applying a preset to a project. |
| `component_presets_inspect` | Compare installed components with their pinned presets. |
| `component_catalog_apply` | Apply published catalog fields and pin the snapshot to the project. |
| `parts_kinds` | List part kinds, units, datums and project mappings. |
| `parts_list` | List and filter the local parts library. |
| `parts_get` | Read a local or catalog envelope with its sources. |
| `parts_validate` | Validate a part, bundle or library reference. |
| `parts_draft_create` | Save a draft for human review. |
| `parts_draft_update` | Replace a draft if its revision matches. |
| `parts_export` | Return a portable bundle and suggested filename. |
| `parts_import_preview` | Preview bundle validation and conflicts. |
| `parts_import` | Import valid records as drafts. |
| `part_apply` | Propose changes using a ready user part or catalog record. |

### Drawings

| Tool | Job |
| --- | --- |
| `project_appearance` | Replace frame colors and tube-relative decals. |
| `project_annotations` | Replace the side-view annotation list. |
| `project_drawing` | Render the project as SVG. |
| `frame_draw` | Draw a scale-preserving frame profile or rear triangle. |
| `assembly_draw` | Draw an assembly side, stay or cockpit view. |
| `drawing_sheet` | Render a physical SVG sheet with a ruler and revision. |
| `drawing_dxf` | Export the resolved view as 1:1 metric DXF. |
| `drawing_pdf` | Export ordered vector PDF pages. |
| `drawing_image` | Return a view or physical sheet as a Base64 image. |
| `drawing_batch` | Export a set of drawings as a ZIP. |
| `drawing_compare` | Compare aligned side views, datum points and revision IDs. |
| `photo_calibration` | Calibrate a photo overlay with two known points. |
| `construction_fields` | List construction measurement columns and units. |
| `construction_table` | Export construction measurements as CSV and structured rows. |
| `component_bom` | Export selected assembly inventory rows as CSV. |
| `frame_bag_template` | Export the nominal bag outline as 1:1 SVG. |
| `frame_bag_template_pdf` | Export the nominal bag outline as a PDF at actual size. |
| `morph_gif` | Animate intermediate side views of compatible projects. |
| `steering_gif` | Animate steering poses from a fixed top view. |
| `rider_gif` | Animate a pedal revolution from a fixed side view. |

### Studies

| Tool | Job |
| --- | --- |
| `project_rider` | Study rider motion and bike contacts. |
| `assembly_rider` | Save or remove rider settings in an assembly. |
| `project_fit` | Compare current fit against reference measurements or targets. |
| `project_fit_apply` | Apply one fit target to a project. |
| `project_uci` | Screen selected road mass-start dimensions and report missing evidence. |
| `project_lean` | Study rigid lean and first crank or pedal ground contact. |
| `project_steering` | Study rigid steering about the head axis. |
| `project_cable_steering` | Sample cable paths while steering. |
| `project_fork_travel` | Check tire clearance through fork travel. |
| `project_fork_steering_envelope` | Bound modeled clearance over travel and steering together. |
| `project_boss_access` | Check a declared tool envelope against modeled obstructions at bosses. |
| `kinematics_solve` | Sample rear suspension motion and progression. |
| `kinematics_pose` | Resolve one rear suspension pose. |
| `project_kinematics_apply` | Save or clear a validated rear suspension study. |
| `drivetrain_lab_analyze` | Compare single-cable hub positions and available pulley travel. |
| `drivetrain_lab_export` | Export drivetrain study JSON or gear-by-gear CSV. |
| `drivetrain_lab_save` | Save a drivetrain study while retaining the installed components. |
| `project_special_frame_catalog` | List special frame families, variants and inputs. |
| `project_special_frame_apply` | Build or convert a project to a supported frame family. |
| `project_longtail` | Resolve a longtail cargo deck over an ordinary frame. |
| `project_longtail_apply` | Propose a connected longtail project and report rear tire clearance. |
| `project_tandem` | Study tandem stations, wheelbase and theoretical chain circuits. |
| `tandem_document_create` | Capture the frame and settings in a portable tandem study. |
| `tandem_document_load` | Validate and normalize a saved tandem study. |
| `tandem_document_solve` | Resolve a saved tandem study. |
| `project_bakfiets` | Study a long-john frame and steering linkage. |
| `bakfiets_document_create` | Capture settings and pose in a portable cargo study. |
| `bakfiets_document_load` | Validate and normalize a saved cargo study. |
| `bakfiets_document_solve` | Resolve a saved cargo study. |
| `beam_document_create` | Capture a beam study with optional fixed rear plates and axle. |
| `beam_document_load` | Validate and normalize a saved beam study. |
| `beam_document_solve` | Resolve beam members and nominal fit datums. |
| `project_power_unit` | Study motor or gearbox, battery and mount envelopes. |
| `power_unit_document_create` | Capture the project and resolved drive settings in a portable study. |
| `power_unit_document_load` | Validate and normalize a saved drive study. |
| `power_unit_document_solve` | Resolve a saved drive study in its original bike context. |
| `power_unit_document_apply_battery` | Apply battery envelope dimensions while retaining the mount pose. |
| `power_unit_document_apply_housing` | Apply housing envelope dimensions while retaining the mounts. |
| `project_task_change_stem` | Propose a stem change and check solved length, angle and clamp displacement. |
| `project_task_check_cage` | Check the boss alignment of an existing generic cage. |

### Imports

| Tool | Job |
| --- | --- |
| `geometry_import_bcad` | Preview supported frame controls from a supplied UTF-8 .bcad file. |
| `geometry_import_bikegeocalc` | Preview a project from supplied geometry calculator JSON or a share link. |
| `geometry_import_csv` | Map one CSV row to frame dimensions in mm and degrees. |
| `import_preset_save` | Save a validated CSV recipe by its content hash. |
| `import_preset_list` | List saved CSV recipes and report invalid files. |
| `geometry_import_preset` | Import up to 100 CSV rows using the saved units and angle convention. |

### Archive and sharing

| Tool | Job |
| --- | --- |
| `project_archive_save` | Archive a private snapshot with an optional note. |
| `project_archive_list` | Find local revisions by name, newest first. |
| `project_archive_get` | Retrieve one exact saved revision. |
| `project_task_get` | Retrieve an archived task and optionally its original STEP bytes. |
| `project_share_export` | Encrypt an offline copy and return its file and separate key. |
| `project_share_open` | Authenticate and open an offline copy with its key. |

### Brakes

| Tool | Job |
| --- | --- |
| `brake_mount_check` | Check a specific published brake measurement or report and return its evidence and limits. |

### CAD and long jobs

| Tool | Job |
| --- | --- |
| `project_cad_plan` | Return the typed plan for a supported project or saved study. |
| `project_cad_step` | Export and reopen the STEP for the whole plan or one body, returning validation. |
| `frame_build` | Publish a checked STEP bundle from a legacy frame spec. |
| `document_build` | Publish a checked STEP bundle from a versioned project. |
| `assembly_build` | Publish a checked STEP bundle with the frame, wheels, front end and modeled attachments. |
| `power_unit_build` | Publish a checked STEP bundle with the frame and solved drive envelopes. |
| `tandem_build` | Publish a checked STEP bundle for a nominal tandem. |
| `bakfiets_build` | Publish a checked STEP bundle for a nominal cargo frame and linkage. |
| `beam_document_build` | Publish the declared beam bodies and rear support as checked STEP. |
| `build_job_start` | Start a persistent native STEP job and return its ID. |
| `build_job_status` | Poll the job and verify artifact hashes when complete. |
| `build_job_bodies` | List verified bodies of a completed job. |
| `build_job_body_step` | Export one verified job body as Base64 STEP in assembly coordinates. |
| `build_job_cancel` | Request cancellation and poll for the terminal state. |
| `build_job_retry` | Start the next attempt under the same ID. |
| `tandem_document_build` | Start a STEP job from a saved tandem study. |
| `bakfiets_document_build` | Start a STEP job from a saved cargo study. |
| `project_task_import_yoke` | Check supplied STEP as one closed solid against declared dimensions. |
| `project_task_mount_supplied_yoke` | Position a supplied yoke at a declared datum in a separate study. |
| `project_task_mount_supplied_accessory` | Position a supplied accessory and check declared tool or fastener clearances. |
| `project_task_mount_catalog_reference` | Position a reviewed bundled asset at a project datum. |
| `tube_interior_check` | Check one section of a tube from a verified STEP bundle. |
| `tube_interior_check_stations` | Check one to eight sections independently and report unverified stations. |

### Catalogue

| Tool | Job |
| --- | --- |
| `catalog_search` | Find sourced tubes and component records. |
| `catalog_sources` | Read catalog source references, hashes and limits. |
| `catalog_coverage` | Summarize declared catalog and preset coverage. |
| `catalog_manifest` | Return reproducible catalog and source fingerprints. |
| `catalog_validate` | Validate a candidate catalog without installing it. |
| `catalog_source_verify` | Verify supplied source bytes against a recorded hash. |
| `component_asset_verify` | Verify the supplied STEP bytes and declared metadata. |
| `core_execute` | Run a versioned, read-only native core or presentation request. |

## Limits and safety

- Pass the full pinned tube key as `stock.pieces[].spec` in `frame_workshop` to match stock in hand. In `assembly_mass_properties`, put `ground_uncertainty` inside changes to declare symmetric axle X/Z and tire-radius bounds in mm. Null clears those bounds.
- For a frame with `topology.omit_seat_tube`, use `frame_connectivity` or `project_connectivity` for its nominal connections. Tools that require ordinary frame geometry refuse this topology. See the [special-topology matrix](specs/special-topology-connectivity.md) for supported outputs.
- Use millimetres and degrees. Distinguish published and measured evidence from assumed values. Catalog information, nominal geometry, clearance studies and brake checks do not certify manufacturing, fit, strength or safety. A graph may omit the frame's material choices and rear-stay proxies. Check the conversion report.
- Verification tools take supplied bytes. They do not fetch URLs. Normal protocol input frames are limited to 4 MiB. Source and component-asset verification can additionally carry Base64 for up to 16 MiB of supplied bytes. Mapped CSV input is limited to 1,000,000 characters. Drawings in a PDF or ZIP batch are limited to 20 entries.
- Native builds need the STEP feature. Published CAD bundles contain document.json, plan.json, frame.step, validation.json and manifest.json. Check the omitted list and limitations before relying on the result. For example, supported seat sleeves are built and sliding dropout plates can be left out. A CAD section check needs a verified native STEP bundle. It measures the chosen station and does not establish a minimum across the tube.
- CLI and MCP share the same [persistent job runner](specs/build-jobs.md) for cancellation, retries and recovery after restart. An idempotency key returns the existing job for the same request and engine inputs. The build limit is 300 seconds and `BIKECRAFT_BUILD_TIMEOUT_SECONDS` can lower it. A stalled filesystem can delay status and cancel calls during the final rename and state write. Retries keep earlier attempts for diagnosis. Poll for the final state before using outputs.
- `source_job_id` is retired and non-null values are refused. Edit the project document and start a fresh job to build the revised design.
- The private snapshot archive allows 24 entries, 4,000,000 bytes total and 512,000 bytes per project. Offline share plaintext also has a 512,000-byte limit. Send the share key separately from the encrypted file.

## Moving from the Python server

Change your client's command to the Rust CLI and set its arguments to `["mcp"]` plus any needed path grants. Recheck schemas with `tools/list`. The Rust CLI uses Studio's local archive format; older SQLite snapshots stay with the legacy tools. Prefer saved project JSON to move designs across.

To move projects from Self-hosted 1.6.1 or earlier to BikeCraft Online or the native app, export each project as JSON from that release and open it in the current edition. See the [project-moving instructions](../README.md#run-the-egui-studio) for single-user archives and older downloads.

| Previous Python tools | Current workflow |
| --- | --- |
| `project_wizard` | Retired. Use `project_presets`, `project_new` and `project_geometry` to start and edit a project. |
| `catalog_export_database` | Retired. Use `catalog_search` for records and `catalog_manifest` for fingerprints. There is no MCP database export. |
| `frame_plan` | Use `project_cad_plan` with your project document. |
| `freecad_step` | Use `project_cad_step` to return verified STEP. |
| `freecad_build` | Retired. For a checked STEP bundle, use `document_build` or `assembly_build`. For saved tandem or long-john studies use `tandem_document_build` or `bakfiets_document_build`, respectively. Use `project_cad_step` to return verified STEP directly. |
| `brake_bolt_projection_check`, `brake_boss_spacing_check`, `brake_front_flat_mount_bracket`, `brake_front_flat_thru_slots` | Call `brake_mount_check` with the old name in check and its parameters in inputs. |
| `brake_is_fork_axle_check`, `brake_is_fork_hole_check`, `brake_is_fork_thickness_check`, `brake_is_rear_mount_report` | Same brake check workflow. |
| `brake_paul_racer_reach_check`, `brake_post_mount_lateral_check`, `brake_post_mount_thread_check`, `brake_zipp_rotor_seat_check` | Same brake check workflow. |
| `brake_rear_flat_mount_height`, `brake_rear_flat_mount_lateral`, `brake_rear_flat_mount_report`, `brake_rear_flat_mount_thickness` | Same brake check workflow. |
| `project_public_list`, `project_public_open`, `project_public_publish`, `project_public_unpublish` | Retired with the Self-hosted edition. There is no public relay. |
| `project_share_fetch`, `project_share_grant`, `project_share_grants`, `project_share_index`, `project_share_publish`, `project_share_revoke`, `project_share_revoke_grant`, `project_share_search`, `project_share_unindex` | Retired with the Self-hosted edition. Use `project_share_export` and `project_share_open` for offline sharing. |
