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
"gear_index": 0 }` on the assembly, via `project_assembly` (MCP) or the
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
