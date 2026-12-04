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
