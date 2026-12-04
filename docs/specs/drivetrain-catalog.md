# Drivetrain catalog contract

Both Studio hosts return the same `catalog_references.components` and
`catalog_references.sources` in the project bootstrap. Self-hosted also exposes
them through MCP `catalog_search` and `catalog_sources`, and the CLI `catalog`.
Join `source_ids` and `field_sources` to source records by ID. Source records
identify the document, URL, edition year when published, and page or section.
The SQLite projection uses the same component and source IDs.

An internal transmission is a component of kind `internal_drive`.
`drivetrain.family` names its manufacturer family. The ordered
`drivetrain.ratios` array is the output revolutions per input revolution.
`drivetrain.gear_count` may be present with or without a full ratio table.

Save `drivetrain.catalog.internal_drive = { "id": "<component id>",
"gear_index": 0 }` on the assembly, via `project_geometry` (MCP) or the
same `drivetrain_changes` object passed through Studio's project edit API.
The engine resolves published values by ID. A gear index is zero-based and
optional. Defaults to the first published ratio. An unknown ID or an explicit
index outside the published table is rejected.

Gearing multiplies the ring-to-cog ratio by the selected internal ratio.
`metrics.combinations` expands each external pair across the published gears,
adding `internal_gear_index` and `internal_ratio` to each row. When the selected
record has no discrete ratios, `metrics.selected` is null,
`metrics.combinations` is empty and `catalog.internal_drive.gearing_status`
is `unknown`. Existing projects without a catalog binding use the existing
external-pair gearing and document format.

## Classified Powershift

Select a hub using `internal_drive` and a cassette by its `cassette_id`
in the same drivetrain catalog object. Copy `drivetrain.cassette_teeth`
into the modeled sprockets. The selection supplies the driver and published
teeth for verification. Cog offsets and thicknesses remain project inputs.
The two gear indices select direct drive and 0.686 reduction, respectively.

Set `frame_fit.rear_dropout` to `closed_thru` and `frame_fit.rear_axle` to
`thru_bolt` when these interfaces have been confirmed. Declare the actual
torque support with `rear_torque_reaction` (`classified_its`,
`classified_flat_mount`, or `classified_post_mount`). For single-sprocket
models the catalog has no Classified sprocket ID. Confirm the interface
with `rear_sprocket_interface: "9_spline"`. Declare electric application
through `ebike` and any applicable mid-drive torque in `motor_torque_nm`.
The assembly returns named fit checks under `catalog.internal_drive.checks`.
These cover the configured interfaces. Axle thread and length, hardware
installation and physical clearance still depend on the actual frame.

## Schlumpf

Speed Drive, Mountain Drive and High-Speed Drive use the same
`internal_drive` binding. Gear 0 is direct. Gear 1 applies 1.65, 0.4 or 2.5
output revolutions per input revolution, respectively. Select an integrated
ring or the applicable bolt circle. The Mountain Drive can also be selected
with the frame-mounted torque arm.

Shell width is taken from the frame. Use `frame_fit` to supply the shell
standard (`bsa`), mount type (`toothed_cone` or `torque_arm`), chamfer
presence or measured bore and chamfer diameters where required. For the torque
arm use `bb_torque_arm_attached`. For spider variants use `chainring_bcd_mm`.
Use `installed_chainline_mm` for the chainline of the actual drive with its axle,
ring and spacers. The manufacturer does not publish one absolute chainline for
these configurations. Cone material, shell wall thickness, and torque arm
anchor geometry require inspection of the actual frame.

## Gates Carbon Drive

Search for `belt` and `belt_sprocket` records in the shared catalog. A row
has a published `sku`, a `drivetrain.product_line`, `tracking_profile`,
pitch and tooth count, with sprocket side and mounting interface under
`interfaces`. CDX:BLACK, CDX:EXP and CDX:SL are sprocket lines using CDX
belts. The catalog also includes SideTrack, which cannot use CenterTrack parts.
The Gates MY27 components module identifies CDN rear sprockets for three-lobe,
nine-spline/ISO six-bolt hybrid, and threaded freewheel interfaces. The
CDX/CDN pairings remain subject to CDN application limits whenever a CDN
belt or sprocket is selected.

Save the selection under `drivetrain.sizing` with `mode: "belt"` and
`gates.product_line`. Supply `belt_part_number` to limit the result to one
documented belt, and `front_sprocket_part_number` and
`rear_sprocket_part_number` for the installed sprockets. Use their
`interfaces.mount` values for the observed `front_mount` and `rear_mount`.
The assembly computes part compatibility against the modeled tooth counts.

Declare `frame_opening` and `tensioner_kind` for the configured frame.
A modeled slider supplies its measured travel from the dropout geometry.
For other tensioners, use `adjustment_shorter_mm` and
`adjustment_longer_mm` relative to the modeled centre distance. Set
`application` and, where applicable, `motor_torque_nm` and
`frame_test_passed`. The output is `metrics.sizing`. The check requires
coplanar beltlines and reaches the estimated nominal centre distance with
Gates's 10 mm of installation slack and 2 mm of tensioning travel.
`verified` means the modeled checks passed. Physical stiffness, installation
tension, clearance and runout still require checking on the actual frame.
Without `sizing.gates`, use the generic sizing inputs and results.

The MY27 components module supplies the CDN and CDC belt descriptions and
confirms sizes through 143T. CDX sizes and lengths agree with the MY27 module.
The 2023 price sheet supplies the blue jacket descriptions for those CDX rows.
At 128T the pitch length follows the technical manual and MY27 module.
