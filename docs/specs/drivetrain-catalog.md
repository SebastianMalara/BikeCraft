# Drivetrain catalog contract

Both Studio hosts return the same `catalog_references.components` and
`catalog_references.sources` in the project bootstrap. Self-hosted also exposes
them through MCP `catalog_search` and `catalog_sources`, and the CLI `catalog`.
Join `source_ids` and `field_sources` to source records by ID. Source records
identify the document, URL, edition year when published, and page or section.
The SQLite projection uses the same component and source IDs.

An internal transmission is a component of kind `internal_drive`.
`drivetrain.family` names its manufacturer family. The ordered
`drivetrain.ratios` array uses output revolutions per input revolution by default.
An explicit `ratio_convention` can preserve the manufacturer’s inverse data.
`drivetrain.gear_count` may be present with or without a full ratio table.

Save `drivetrain.catalog.internal_drive = { "id": "<component id>",
"gear_index": 0 }` on the assembly, via `project_geometry` (MCP) or the
same `drivetrain_changes` object passed through Studio's project edit API.
The engine resolves published values by ID. A gear index is zero-based and
optional. Defaults to the first published ratio. An unknown ID or an explicit
index outside the published table is rejected.

Gearing multiplies the ring-to-cog ratio by the selected internal speed multiplier.
`metrics.combinations` expands each external pair across the published gears,
adding `internal_gear_index` and `internal_ratio` to each row. When the selected
record has no discrete ratios, `metrics.selected` is null,
`metrics.combinations` is empty and `catalog.internal_drive.gearing_status`
is `unknown`. Existing projects without a catalog binding use the existing
external-pair gearing and document format.

## Derailleurs

Search kinds `front_derailleur` and `rear_derailleur`. Bind
`drivetrain.catalog.front_derailleur_id` and `rear_derailleur_id` with
`project_geometry`. Optional declarations `front_derailleur_mount`,
`rear_derailleur_mount` and `front_clamp_diameter_mm` describe the actual
frame. Use a published `drivetrain.mounts` token for the mount. The project
does not infer an interface from the generic derailleur envelope.

Each entry in the resolved `drivetrain.catalog` contains `id`, `status`, and
named `checks` with status and reason. A compatible result means the
evaluated requirements agree. `manufacturer_geometry_status` separately
describes exact component geometry, which is unknown for these records.
`study_preset` contains only transferable published fields. Studio's
`component.catalog_apply` operation accepts the derailleur kind as `slot`
and a `snapshot` containing the catalog `id`. It binds the reference and
applies a published mount family or pulley tooth counts to the generic
study when available. Generic dimensions remain editable study inputs.

### Derailleur coverage matrix

| Maker | Family | Front models | Rear models |
|---|---|---|---|
| Campagnolo | Ekar | 1× family | RD21-EK13 |
| Campagnolo | Ekar GT | 1× family | RD25-EK13 |
| Campagnolo | Record 2x13 | Coverage gap | RD03-RE13DHWRL |
| Campagnolo | Record Nano Clutch | Coverage gap | RD03-RE13DHWRLC |
| Campagnolo | Super Record 2x13 | Coverage gap | RD02-SR13WRL |
| Campagnolo | Super Record Nano Clutch | Coverage gap | RD02-SR13WRLC |
| Campagnolo | Super Record S Wireless | FD01 | Coverage gap |
| Campagnolo | Super Record Wireless | FD23-SR12WRL, FD26-13W | RD23-SR12WRL, RD26-13W2R |
| SRAM | Apex XPLR | 1× family | RD-APX-1E-D1 |
| SRAM | Force AXS | FD-FRC-E-D2, FD-FRC-E-E1 | RD-FRC-E-D2, RD-FRC-E-E1 |
| SRAM | Force AXS Wide | FD-FRC-EW-D1, FD-FRC-EW-D2 | Coverage gap |
| SRAM | Force XPLR | 1× family | RD-FRC-1E-D2, RD-FRC-1E-E1 |
| SRAM | GX Eagle | 1× family | RD-GX-1-B1 |
| SRAM | GX Eagle AXS | 1× family | RD-GX-1E-A1 |
| SRAM | GX Eagle Transmission | 1× family | RD-GX-E-B1 |
| SRAM | NX Eagle | 1× family | RD-NX-1-B1 |
| SRAM | RED AXS | FD-RED-E-E1 | RD-RED-E-E1 |
| SRAM | RED XPLR | 1× family | RD-RED-1E-E1 |
| SRAM | Rival AXS | FD-RIV-E-D1, FD-RIV-E-E1 | RD-RIV-E-D1, RD-RIV-E-E1 |
| SRAM | Rival AXS Wide | FD-RIV-EW-D1 | Coverage gap |
| SRAM | Rival XPLR | 1× family | RD-RIV-1E-E1 |
| SRAM | S1000 Eagle Transmission | 1× family | RD-S1000-E-A1 |
| SRAM | SX Eagle | 1× family | RD-SX-1-B1 |
| SRAM | X0 Eagle Transmission | 1× family | RD-X0-E-B1 |
| SRAM | XX DH Transmission | 1× family | RD-XX-DHE-A1 |
| SRAM | XX Eagle Transmission | 1× family | RD-XX-E-B1 |
| SRAM | XX SL Eagle Transmission | 1× family | RD-XX-SLE-B1 |
| Shimano | DEORE | FD-M4100-D, FD-M4100-E, FD-M4100-M, FD-M5100-D, FD-M5100-E, FD-M5100-M, FD-M6000-D, FD-M6000-E, FD-M6000-H, FD-M6000-L, FD-M6000-M, FD-M6025-D, FD-M6025-H, FD-M6025-L, FD-M618-E, FD-T6000-H3, FD-T6000-L3, FD-T6000-L6 | RD-M5100-SGS, RD-M5120-SGS, RD-M5130-GS, RD-M6000-GS, RD-M6000-SGS, RD-M6100-SGS, RD-M6200-SGS, RD-M6250-SGS, RD-M6260-11L, RD-M6260-12, RD-M7200-SGS, RD-M7230-SGS, RD-T6000-SGS |
| Shimano | DEORE XT | FD-M8070, FD-T8000-H-3, FD-T8000-L-3, FD-T8000-L-6 | RD-M8000-SGS, RD-M8050-GS, RD-M8100-GS, RD-M8100-SGS, RD-M8120-SGS, RD-M8130-SGS, RD-M8150-11, RD-M8150-12, RD-M8200-GS, RD-M8200-SGS, RD-M8230-SGS, RD-M8250-GS, RD-M8250-SGS, RD-M8260-11L, RD-M8260-12, RD-T8000-SGS |
| Shimano | DURA-ACE | FD-R9100-B, FD-R9100-F, FD-R9150, FD-R9250 | RD-R9250 |
| Shimano | GRX | FD-RX400-F, FD-RX810-F, FD-RX810-F-LE, FD-RX815-F, FD-RX820, FD-RX825 | RD-RX400, RD-RX717-SGS, RD-RX810, RD-RX810-LE, RD-RX812, RD-RX812-LE, RD-RX815, RD-RX817, RD-RX820, RD-RX822-GS, RD-RX822-SGS, RD-RX825, RD-RX827-SGS, RD-RX829 |
| Shimano | SAINT | Coverage gap | RD-M820-SS |
| Shimano | SHIMANO 105 | FD-R7000-B, FD-R7000-F, FD-R7100-B, FD-R7100-F, FD-R7150 | RD-R7000-GS, RD-R7000-SS, RD-R7100, RD-R7150 |
| Shimano | SHIMANO CLARIS | FD-R2000-B, FD-R2000-F, FD-R2030-B, FD-R2030-F | RD-R2000-GS, RD-R2000-SS |
| Shimano | SLX | FD-M7025-11-D, FD-M7025-11-H, FD-M7025-11-L | RD-M670-GS, RD-M670-SGS, RD-M7000-10-SGS, RD-M7100-SGS |
| Shimano | SORA | FD-R3000-B, FD-R3000-F | RD-R3000-GS, RD-R3000-SS |
| Shimano | TIAGRA | FD-4700-B, FD-4700-F, FD-4703-B, FD-4703-F, FD-R4000-B, FD-R4000-F | RD-4700-GS, RD-4700-SS, RD-R4000 |
| Shimano | ULTEGRA | FD-R8000-B, FD-R8000-F, FD-R8050, FD-R8150 | RD-R8000-GS, RD-R8000-SS, RD-R8150 |
| Shimano | ULTEGRA RX | Coverage gap | RD-RX805-GS |
| Shimano | XTR | Coverage gap | RD-M9050-SGS, RD-M9100-GS, RD-M9100-SGS, RD-M9250-GS, RD-M9250-SGS, RD-M9260-11L, RD-M9260-12 |

Sources are listed per model in the catalog. Shimano specifications come from
the November 2026 Shimano Specifications Handbook v3.0. SRAM road and Eagle
Transmission references use the 2026 AXS compatibility map and the official
installation documentation. SRAM Eagle references also use model service
specifications. Campagnolo references use the 2024 Ekar and Ekar GT manuals and
compatibility table, the 2025 wireless technical manuals, and the November 2026
Platform 13 specifications.

Common gaps include OEM cage geometry and clearance profiles. SRAM conventional
hanger declarations, exact supported chainring and cassette pairings, and the
full mechanical and discontinued range are incomplete. Campagnolo mechanical
12-speed/cage variants, the complete Platform 13 front and off-road variant
inventory, and some numeric installation constraints remain coverage gaps.
The Shimano handbook has conditional tooth counts and variant combinations.
Only single, unambiguous fields were imported from mixed cells.

## Internal drive fit

`drivetrain.system_type` identifies `hub`, `cvt_hub`, or `gearbox`.
`drivetrain.ratio_range_percent` is the published total range. For a record
with `ratio_convention: "input_over_output"`, the engine divides by each
published ratio. The computed `internal_ratio` always uses output per input.
This preserves the original units and precision of manufacturer tables, such
as Pinion's calculator.

Declare the frame side of those requirements under project
`drivetrain.catalog.frame_fit`:

| Field | Frame-side declaration |
| --- | --- |
| `rear_dropout` | `open_slot`, `closed_thru`, `rohloff_oem_slot` or another documented profile |
| `rear_axle` | `solid_nut`, `thru_bolt` or `quick_release` |
| `rear_axle_diameter_mm` | Declared nominal axle fit. A modeled closed dropout bore takes precedence. |
| `rear_torque_reaction` | Installed provision, e.g. `shimano_non_turn_washers`, `rohloff_oem2`, `kindernay_universal`, or `none`. For Shimano this means the matching washer pair for the actual dropout geometry. |
| `gearbox_mount` | Mounted frame interface, e.g. `pinion_classic`, `pinion_mgu` or `none` |
| `gearbox_clearance_verified` | True or false after checking the matching manufacturer envelope against the frame, otherwise omit |
| `drive_line` | `chain` or `belt` for line comparisons |
| `gearbox_stock_sprocket` | True when the nominal manufacturer sprocket referenced by the published chainline is used |

The engine checks OLD against the geometry. Axle fixing and dropout profile
are distinct checks even when OLD matches. Torque provisions are evaluated
against the catalog variant. The clearance field records the project author's
check. Its result has reason `project_clearance_check` when supplied. Hub
sprocket chainline or gearbox sprocket chainline is checked when one external
pair is configured and the manufacturer has published the applicable line.
Missing data returns an unknown result per check.

### Internal drive coverage and gaps

The JSON catalog groups selectable variants by brand and family. Read the
individual source links there to match a model code, installation option,
physical dimension or ratio table.

| Manufacturer | References | Gaps |
| --- | --- | --- |
| Shimano | Current 2026–2027 ALFINE and NEXUS, including Di2 and INTER-5E, plus 2021–2022, 2015–2016 and 2013–2014 handbook variants, the 2006 line-up and legacy exploded diagrams | This is not a complete historical model census. Regional and older exploded views may lack complete ratios, axle fit, washer type and chainline. |
| Pinion | Classic P-Line and C-Line with published discrete ratios, Ci-Line Smart.Shift, E1.9/E1.12 MGU including S variants | The public classic calculator does not identify Ci or MGU ratio tables. Clearance against model-specific mounting drawings remains a declared check. |
| Rohloff | Standard CC/TS and A12, XL/XXL variants, OEM and OEM2 selections and published 14-speed ratios | PM, standard torque-arm variants and sprocket/carrier-specific chainline are incomplete. An OEM2 anchor still requires the approved frame arrangement. |
| Enviolo | Urban, City, Trekking, Heavy Duty, Extreme and Utility hub families, by applicable model year and axle width | Continuously variable ranges have no discrete gears. Modular axle/thread and retention combinations and some sprocket configurations require variant-specific confirmation. |
| Kindernay | VII integrated torque arm and 148 mm universal torque arm, XIV 12 mm hub, both official ratio tables | Remaining XIV widths and every OEM mount option are not enumerated. |
| Sturmey-Archer | S-RF3 published variants and F30 CS-RF3 | Some axle-part variants and other Sturmey-Archer series are outside the current inventory. |
| SRAM | Automatix coaster, freewheel, disc, and roller-brake variants | The cited service documents do not provide full ratio and OLD tables. |
| Effigear | MIMIC Evo 6- and 9-speed, legacy Mimic and Original | Legacy individual ratios and installation dimensions are incomplete. |

For a combined catalog after integrating parallel work, regenerate both
SQLite files from the merged JSON with `bikecraft export-db <new-path>`.
The CLI deliberately refuses to overwrite an existing destination.
