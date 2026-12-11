# Drivetrain catalog contract

Both Studio hosts return the same `catalog_references.components` and
`catalog_references.sources` in the project bootstrap. Self-hosted also exposes
them through MCP `catalog_search` and `catalog_sources`, and the CLI `catalog`.
Join `source_ids` and `field_sources` to source records by ID. Source records
identify the document, URL, edition year when published, and page or section.
The SQLite projection uses the same component and source IDs.

### Source precedence and unofficial values

Use an official manufacturer document first, then SheldonBrown.com, then
another named third-party source. When both report the same quantity,
the official value is the active value. A third-party figure can remain
as a reference note. Cite independent measurements only for the identified
configuration, and keep measurements with an unidentified variant as
reference notes.

An unofficial source record has `official: false`, `url`, `publisher`,
`title`, and `reviewed_on` (access date), plus `published_on` when the
publication date is known. Omitted `official` preserves older source records.
Each component's `unofficial_values` object keys entries by the existing
qualified catalog field, for example `drivetrain.ratios` or `dimensions_mm.old`.
An entry contains `value`, `note_only`, and ordered `citations`. Each citation
has a `source_id` and the exact `printed` number or numbers, including an
approximation or units when the source provides them. Join the ID to the
source record. The first citation is primary. A false `note_only` entry
matches the active field and its `field_sources` in the same record.
Reference notes are kept out of the active field and its citations.

Resolved drivetrain catalog entries include the full source record in
`citations[].source`. `gearing_status: "unofficial"` and
`internal_ratio_provenance: "third_party"` mark computed gearing that uses
such a table. The OLD check identifies a third-party fit input and uses an
unofficial match reason. Partial Pinion endpoints and steps are shown as
metadata. They leave the discrete gear table unfilled.

Studio adds a localized **Unofficial value** mark beside affected
values. The tooltip names the source and a keyboard-accessible disclosure
provides the exact printed figure, publisher, date and source link.
Self-hosted assembly exports keep the same evidence in the CAD plan and
mass-report JSON. BOM CSV includes catalog rows with the value, localized
notice and full citations. A reference-only row carries the
`reference_only` status. Studio uses its interface language when
generating the BOM. Machine identifiers and the original source wording
stay stable across languages.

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

## Cassettes and chainring sets

The catalog lists 8- to 13-speed cassettes and chainring sets for road,
gravel and MTB, as published by each maker. Every record has a
`drivetrain` block. All of these records are `metadata_only` with
`geometry_quality: metadata`. They supply tooth counts and interfaces for
gearing, not cog or ring geometry.

A `cassette` record has:

- `interfaces.sprocket_teeth`, the full cog sequence from smallest to
  largest, repeated in `drivetrain.cassette_teeth`.
- `interfaces.speeds` and `drivetrain.rear_speeds`. These always equal the
  number of cogs.
- `interfaces.freehub`, the driver standard as printed, for example
  `SRAM XDR`, `Shimano Micro Spline`, `Campagnolo N3W` or `Shimano HG L2
  (Linkglide)`.
- `interfaces.chain` and `interfaces.shift_system`, the chain and the
  ecosystem or cable pull, where published.
- `drivetrain.family`, the ecosystem name, or `<brand> <n>-speed` when the
  maker gives none.
- `drivetrain.product_line`.
- Official `mass_g` with `mass_conditions`, where published.

`variant` starts with the range (`11–34T`). It adds a driver or
mid-sequence suffix only when two records would otherwise read the same.

A chainring set is a `crankset` record with:

- `interfaces.chainring_combination`, rings from largest to smallest
  (`50-34T`).
- `interfaces.front_difference_teeth`, on multi-ring sets only.
- `interfaces.chainring_mount`, the BCD or direct-mount standard as printed.
- `interfaces.speeds` and `interfaces.chain`.
- `drivetrain.front_speeds`, which equals the number of rings, and
  `drivetrain.rear_speeds`.

Each crankset model and ring combination is one record. Crank lengths stay
options of the model. Single rings are one record per mount, shape (round
or oval) and tooth count. A ring sold for several speeds keeps the printed
list in `interfaces.speeds` (`10/11/12`) and has no `rear_speeds`. One ring
of a 2x pair sold on its own is not listed.

Each field cites the page or product sheet it was read from. Every new
source is an official manufacturer document; no value in this set uses
`unofficial_values`. Some official pages are only reachable as Web Archive
snapshots (e*thirteen, Box Components, TRP, older Praxis and SRAM pages),
and the snapshot URL is cited. Some Wolf Tooth and Race Face ring sizes were
read from the store data behind the official product page, and the source
says so.
One Campagnolo 2017 catalogue is the manufacturer's PDF hosted by an
authorised distributor. Shimano rows come from the 2026–2027
Specifications Handbook v3.0, cited by PDF page.

### Cassette and chainring coverage matrix

| Maker | 8s | 9s | 10s | 11s | 12s | 13s | Chainring sets |
|---|---:|---:|---:|---:|---:|---:|---:|
| absoluteBLACK |  |  |  |  |  |  | 79 |
| Box Components | 2 | 6 |  |  |  |  |  |
| Campagnolo |  |  | 7 | 6 | 7 | 17 | 56 |
| Classified |  |  |  | 2 | 7 | 2 |  |
| e*thirteen |  |  |  | 2 | 7 |  |  |
| Garbaruk |  |  |  | 6 | 9 | 1 |  |
| microSHIFT | 14 | 11 | 18 | 16 |  |  | 8 |
| Praxis |  |  | 1 |  |  |  | 120 |
| Race Face |  |  |  |  |  |  | 53 |
| Rotor |  |  |  |  |  | 4 | 18 |
| Shimano | 20 | 22 | 21 | 28 | 20 |  | 239 |
| SRAM | 2 | 9 | 23 | 17 | 23 | 2 | 68 |
| SunRace | 2 | 6 | 1 | 5 | 6 |  |  |
| TRP |  |  |  |  | 1 |  | 8 |
| Wolf Tooth |  |  |  |  |  |  | 170 |

FSA has two chainring sets without a `drivetrain` block; they are not
counted in the matrix.

Studio's drivetrain wizard sorts these records by speeds, then by range.
It groups them under a localized speed heading; a printed speed list such
as `10/11/12` gets its own heading.

### Cassette and chainring gaps

A model is left out when its maker publishes only the range, or when the
printed sequence cannot be checked. The open gaps:

- SRAM PG-990 11–32: the current product page skips 13 and 16. SRAM's
  2006 Technical Specifications and 2010 Technical Manual both print
  11-12-14-16-18-21-24-28-32, and the catalog uses that sequence.
- SRAM XG-1080 and XG-1099 11–36 print 21, 26, 28 at the top. Only
  sram.com product pages print a sequence, so they are left out.
- SRAM XG-1099 11–32 is left out: the current and the 2015 product pages
  print different sequences.
- SRAM PG-990 11–34 follows the product page and the 2006 sheet; the 2010
  manual prints 21 as the fifth cog. The record notes this.
- Campagnolo Ekar CS21-EK13 10–44 uses the sequence printed by three
  spare-parts catalogues. The product page prints 20-23-27 in place of
  19-22-26, and the record notes this.
- SunRace: many models publish only the range.
- Rotor 12-speed: range only. TRP VISTAR: range only.
- Praxis lists one discontinued cassette (10-speed 11–40); its site shows
  no other cassette.
- microSHIFT makes no 12-speed cassette.
- absoluteBLACK: the Race Face CINCH, SRAM direct-mount, SRAM AXS and round
  road ring pages could not be read. Race Face publishes no 2x or gravel
  rings, and its cranksets are sold without rings.
- Wolf Tooth sells no 2x road or gravel sets. FSA chainrings are not
  listed.
- Shimano FC-M8000-B1, FC-M640 and FC-M645: their handbook cells are not
  read.
- Campagnolo prints no numeric bolt circle for most Ultra-Torque and
  Power-Torque cranksets, so their mount field is left empty.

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
| Campagnolo | Athena Mechanical 11s (2013) | Athena 11s | Athena 11s |
| Campagnolo | Centaur Mechanical 10s (2013) | Centaur 10s | Centaur 10s |
| Campagnolo | Centaur Mechanical 11s | CFDCENTAURBLACK11S | CRDCENTAURBLACK11S |
| Campagnolo | Chorus Mechanical 11s | Chorus 11s | Chorus 11s |
| Campagnolo | Chorus Mechanical 11s (2013) | Chorus 11s | Chorus 11s |
| Campagnolo | Chorus Mechanical 12s | CFDCHORUS12S | CRDCHORUS12S |
| Campagnolo | Ekar | Coverage gap | RD21-EK13 |
| Campagnolo | Ekar GT | Coverage gap | RD25-EK13 |
| Campagnolo | Potenza Mechanical 11s | Potenza 11s | Potenza 11s |
| Campagnolo | Record 13 | FD03-IRE13WRL, FD03-RE13WRL | Coverage gap |
| Campagnolo | Record 2x13 | Coverage gap | RD03-IRE13DHWRL, RD03-RE13DHWRL |
| Campagnolo | Record Mechanical 11s | Record 11s | Record 11s |
| Campagnolo | Record Mechanical 11s (2013) | Record 11s | Record 11s |
| Campagnolo | Record Mechanical 12s | CFDRECORD12S | CRDRECORD12S |
| Campagnolo | Record Nano Clutch | Coverage gap | RD03-RE13DHWRLC |
| Campagnolo | Record X | 1× family | RD03-REX13WRL |
| Campagnolo | Super Record 13 | FD02-SR13WRL | Coverage gap |
| Campagnolo | Super Record 2x13 | Coverage gap | RD02-SR13DHWRL, RD02-SR13WRL |
| Campagnolo | Super Record Mechanical 11s | Super Record 11s | Super Record 11s |
| Campagnolo | Super Record Mechanical 11s (2013) | Super Record 11s | Super Record 11s |
| Campagnolo | Super Record Mechanical 12s | CFDSUPERRECORD12S | CRDSUPERRECORD12S |
| Campagnolo | Super Record Nano Clutch | Coverage gap | RD02-SR13WRLC |
| Campagnolo | Super Record S Wireless | FD01 | Coverage gap |
| Campagnolo | Super Record Wireless | FD23-SR12WRL, FD26-13W | RD23-SR12WRL, RD26-13W2R |
| Campagnolo | Super Record X | 1× family | RD02-SRX13WRL |
| Campagnolo | Veloce Mechanical 10s (2013) | Veloce 10s | Veloce 10s |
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
| SRAM | Apex 1 | 1× family | RD-APX-1-A1 |
| SRAM | Apex 10-speed | FD-APX-A1 | RD-APX-A1 |
| SRAM | Apex Eagle Mechanical | 1× family | RD-APX-152-D1 |
| SRAM | Apex XPLR | Coverage gap | RD-APX-1E-D1 |
| SRAM | Apex XPLR Mechanical | 1× family | RD-APX-1-D1 |
| SRAM | Eagle 70 Transmission | 1× family | RD-70-A1 |
| SRAM | Eagle 90 Transmission | 1× family | RD-90-A1 |
| SRAM | Eagle AXS S500 | 1× family | RD-S500-E-B1 |
| SRAM | Eagle S100 | 1× family | RD-S100-B1 |
| SRAM | Eagle S200 | Coverage gap | RD-S200-B1 |
| SRAM | Force 1 | 1× family | RD-FRC-1-A2 |
| SRAM | Force 22 | FD-FRC-B1 | RD-FRC-B1 |
| SRAM | Force AXS | FD-FRC-E-D2, FD-FRC-E-E1 | RD-FRC-E-D2, RD-FRC-E-E1 |
| SRAM | Force AXS Wide | FD-FRC-EW-D1, FD-FRC-EW-D2 | Coverage gap |
| SRAM | Force Mechanical (2010) | Force 10-speed | Force 10-speed |
| SRAM | Force XPLR | Coverage gap | RD-FRC-1E-D2, RD-FRC-1E-E1 |
| SRAM | GX 10-speed Low Direct | FD-GX-LD-A1 | Coverage gap |
| SRAM | GX 2x11 | Coverage gap | RD-GX-11-A1 |
| SRAM | GX Eagle | Coverage gap | RD-GX-1-B1 |
| SRAM | GX Eagle AXS | Coverage gap | RD-GX-1E-A1 |
| SRAM | GX Eagle Transmission | Coverage gap | RD-GX-E-B1 |
| SRAM | NX Eagle | Coverage gap | RD-NX-1-B1 |
| SRAM | RED 10-speed | Coverage gap | RD-RED-B1 |
| SRAM | RED 22 | FD-RED-C2 | RD-RED-C1 |
| SRAM | RED AXS | FD-RED-E-E1 | RD-RED-E-E1 |
| SRAM | RED Mechanical (2010) | RED 10-speed | RED 10-speed |
| SRAM | RED XPLR | Coverage gap | RD-RED-1E-E1 |
| SRAM | Rival 1 | 1× family | RD-RIV-1-A2 |
| SRAM | Rival 22 | FD-RIV-B1 | RD-RIV-B1 |
| SRAM | Rival AXS | FD-RIV-E-D1, FD-RIV-E-E1 | RD-RIV-E-D1, RD-RIV-E-E1 |
| SRAM | Rival AXS Wide | FD-RIV-EW-D1 | Coverage gap |
| SRAM | Rival Mechanical (2010) | Rival 10-speed | Rival 10-speed |
| SRAM | Rival XPLR | Coverage gap | RD-RIV-1E-E1 |
| SRAM | S1000 Eagle Transmission | Coverage gap | RD-S1000-E-A1 |
| SRAM | SX Eagle | Coverage gap | RD-SX-1-B1 |
| SRAM | X0 Eagle Transmission | Coverage gap | RD-X0-E-B1 |
| SRAM | X01 Eagle | 1× family | RD-X0-1-B2 |
| SRAM | X01 X-HORIZON | 1× family | RD-X0-1-A2 |
| SRAM | X5 | Coverage gap | RD-X5-A1 |
| SRAM | X7 | Coverage gap | RD-X7-A1 |
| SRAM | X9 | Coverage gap | RD-X9-A1 |
| SRAM | XX DH Transmission | Coverage gap | RD-XX-DHE-A1 |
| SRAM | XX Eagle Transmission | Coverage gap | RD-XX-E-B1 |
| SRAM | XX SL Eagle Transmission | Coverage gap | RD-XX-SLE-B1 |
| SRAM | XX1 Eagle | 1× family | RD-XX-1-B2 |
| SRAM | XX1 X-HORIZON | 1× family | RD-XX-1-A2 |

The catalog lists the source for each datum. The principal additions come from these editions.

- Campagnolo mechanical 12s front mounting, tooth limits, and setup clearance come from the [Front Derailleur Manual, Rev. 01/08-2019, pp. 1–3 and 11](https://media.campagnolo.com/seecommerce/original/C-FD-SUPER-RECORD-12S-TM1EN#page=1). Rear tooth limits by cage marking and standard hanger offsets come from the [Rear Derailleur Manual, Rev. 09/07-2025, pp. 3–5](https://media.campagnolo.com/seecommerce/original/C-RD-CHORUS-12S-TM1EN#page=3).
- Campagnolo mechanical 11s family coverage uses the [Front Derailleur Manual, Rev. 04/08-2017, pp. 1–4](https://media.campagnolo.com/seecommerce/original/C-FD-CENTAUR-BLACK-11S-TM1EN#page=1) and the [Rear Derailleur Manual, Rev. 04/09-2026, pp. 3–4](https://media.campagnolo.com/seecommerce/original/C-RD-CENTAUR-BLACK-11S-TM1EN#page=3).
- Earlier Super Record, Record, Chorus, Athena, Centaur and Veloce entries use Campagnolo's own [2013 Product Catalogue, pp. 127–137](https://www.campagnolo-sirer.cz/img/cms/Produktove_katalogy_Campagnolo/2013_Campagnolo%20product%20catalogue.pdf#page=127). It publishes rear pulley-axle spacing and front clamp and chainring limits for the applicable variants. Campagnolo identifies Šírer, which hosts the PDF, in its [2017 sales network, PDF p. 66](https://www.campagnolo-sirer.cz/img/cms/Produktove_katalogy_Campagnolo/2017_Campagnolo%20product%20catalogue.pdf#page=66).
- Campagnolo Platform 13 front, direct hanger, and X codes use the [2027 Preview Spare Parts Catalogue A, July 2026 edition, pp. 16–23](https://media.campagnolo.com/seecommerce/original/C-CL-RECORD-1X13-SP1#page=16). Standard, direct-mount and UDH drawings and dimensioned front projections come from the [Platform 13 Dimensional Specifications, Rev. 02/11-2026, pp. 6–11](https://media.campagnolo.com/seecommerce/original/C-CS-SUPER-RECORD-13-TM3EN#page=6).
- SRAM mechanical road models and variants use the [2024+ Road Compatibility Map, Rev. A, pp. 4–7](https://www.sram.com/globalassets/document-hierarchy/compatibility-map/road/road-compatibility-map-2024.pdf#page=4), individual SRAM Service specifications, and the [2026 Spare Parts Catalog, Rev. C, pp. 11 and 51–53](https://www.sram.com/globalassets/document-hierarchy/spare-parts/spare-parts-catalog/2026-sram-spare-parts-catalog.pdf#page=11). Contemporary hanger dimensions, front mounting heights, chainlines, and clearance projections come from the [Road Frame Fit Specifications, Rev. J, pp. 17–24, 28 and 31–33](https://www.sram.com/globalassets/document-hierarchy/frame-fit-specifications/road/2024-road-frame-fit-specifications.pdf#page=17). Earlier RED, Force and Rival hanger, front-clearance and clamp drawings and the 44.5 mm chainline are from the [2010 SRAM Technical Manual, pp. 6 and 9–10](https://www.sram.com/globalassets/document-hierarchy/user-manuals/sram-mtb/drivetrain/2010-sram-technical-manual.pdf#page=6).

`dimensions_mm` and `angles_deg` retain the vendor drawing datums and applicability.
For example, Campagnolo's mechanical `hanger_to_first_sprocket_max`,
Platform 13 `direct_mount_section_aa_sprocket_clearance_max`, and SRAM's
`hanger_x_at_l26_min` define different measurements. SRAM's `outline_f`
through `outline_k` use the labelled dimensions of its front clearance
drawing. `pulley_axle_spacing` measures between the two rear pulley axes.
The projections and dimensions can support a manual clearance review.
Exact moving outlines, standalone B-knuckle geometry, and complete pivot
and cage drawings for many models are still open. Several Campagnolo
mechanical rows use the family name on the edition's drawing because the
same document gives no retail SKU. SRAM's pre-Eagle model pages sometimes
list several speeds or cage lengths together. The catalog leaves their
unmapped combinations and other variant-dependent data open.

## Internal drive fit

`drivetrain.system_type` identifies `hub`, `cvt_hub`, or `gearbox`.
`drivetrain.ratio_range_percent` is the published total range. For a record
with `ratio_convention: "input_over_output"`, the engine divides by each
published ratio. The computed `internal_ratio` always uses output per input.
This preserves the original units and precision of manufacturer tables, such
as Pinion's calculator. When published separately, `drivetrain.first_gear_ratio`,
`drivetrain.last_gear_ratio` and `drivetrain.gear_step_percent` are display
metadata with their own field citations. The ratio endpoints follow the
row's `ratio_convention`. Gear calculations use the full `ratios` array.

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
| Shimano | Current ALFINE and NEXUS, plus SG-S500, historic INTER-7 and INTER-8 including VS and coaster variants, and the SG-4C35 exploded view | NEXUS INTER-4 uses Sheldon Brown. Some early and regional models and model-specific washer/dropout fit and chainline remain open. |
| Pinion | Classic P-Line and C-Line discrete tables, Ci-Line Smart.Shift end ratios and steps, and MGU E1.9/E1.12 ranges and mounting dimensions including S variants | Complete individual ratios for Ci Smart.Shift and E-Line MGU remain unverified. E1.9 and E1.12 have press-published endpoints and steps. Clearance against model-specific drawings remains a declared check. |
| Rohloff | Standard CC/TS and A12, XL/XXL variants, OEM and OEM2 selections and published 14-speed ratios | PM, standard torque-arm variants and sprocket/carrier-specific chainline are incomplete. An OEM2 anchor still requires the approved frame arrangement. |
| Enviolo | Urban, City, Trekking, Heavy Duty, Extreme and Utility hub families, by applicable model year and axle width | Continuously variable ranges have no discrete gears. Modular axle/thread and retention combinations and some sprocket configurations require variant-specific confirmation. |
| Kindernay | VII integrated torque arm and 148 mm universal torque arm, XIV 12 mm hub, both official ratio tables | Remaining XIV widths and every OEM mount option are not enumerated. |
| Sturmey-Archer | S-RF3 and CS-RF3, S80 Wide, C50, rotary 3-speed, and S2/S2C, with ratio and axle/OLD variants where published | Earlier and regional hub series, and some axle-part, brake, chainline and torque-reaction combinations remain open. |
| SRAM | Automatix coaster, freewheel, disc, and roller-brake variants, including both coaster ratios | Sheldon Brown supplies the unofficial freewheel, disc and roller-brake ratios. The 36-hole freewheel OLD and axle length are retail data for that configuration. |
| Effigear | MIMIC Evo 6- and 9-speed, legacy Mimic and Original | Legacy individual ratios and installation dimensions are incomplete. |

Shimano's archive tables are in the [2005 edition, p. 162](https://productinfo.shimano.com/pdfs/product/archive/2005_SPECIFICATION.pdf#page=162), the [2008 edition, pp. 167 and 170](https://productinfo.shimano.com/pdfs/product/archive/2008_SPECIFICATION.pdf#page=167), and the [2009 edition, p. 160](https://productinfo.shimano.com/pdfs/product/archive/2009_SPECIFICATION.pdf#page=160). The [SG-4C35 exploded view, 1855A, p. 1](https://si.shimano.com/en/pdfs/ev/SG-4C35-1855/EV-SG-4C35-1855A.pdf#page=1) gives axle length. Sturmey-Archer's new ratio and axle data come from its [2014–2015 catalogue, pp. 65, 68 and 77](https://www.sturmey-archer.com/files/catalogs/Sturmey-Archer-2014-2015-Catalogue.pdf#page=65) and [2016–2017 catalogue, p. 76](https://www.sturmey-archer.com/pdf/Sturmey-Archer-Catalogue-2016-2017.pdf#page=76). The latter prints a 242% total range for C50.

The [Pinion C-Line calculator](https://pinion.eu/en/c-line-calculator/) lists the individual ratios for the mechanical C1.12, C1.9XR and C1.6. The [Workshop Manual Classic, 2024, p. 22](https://pinion.eu/wp-content/uploads/2024/03/Workshop-Manual_Classic_web-1.pdf#page=22) prints both end ratios and the step for each C1(i) pair. It has no list of every Ci gear. MGU ranges are published by [Pinion under MGU options](https://pinion.eu/en/e-drive/) and by [FIT for the E-Line and S variants](https://www.fit-ebike.com/en-en/technology/pinion-mgu/). Pinion gives 55.7 mm chainline and 58.2 mm beltline, and 174 mm Q-factor and 148 mm I-factor with the standard forged cranks, in the [MGU User Manual, 26 September 2024, pp. 22–23](https://pinion.eu/wp-content/uploads/2024/09/MGU_Benutzerhandbuch_2024-09-26_Web.pdf#page=22).

The manufacturer-authored [SRAM Comfort Newsletter, 04/2011, p. 1](https://cx-sport.de/sites/default/files/PR_Comfort_Automatix_D.pdf#page=1), survives as a PDF hosted by CX-Sport. It explicitly gives the two coaster ratios as 1:1 and 1:1.37. The same page gives an inconsistent overall range of 124%, which is omitted. The [SRAM service manual, Rev. A, p. 5](https://www.sram.com/globalassets/document-hierarchy/service-manuals/sram-urban/automatix-service-manual.pdf#page=5) shows the other versions but gives no ratios or OLD.

### Imported third-party values

| Component or family | Candidate value | Source |
| --- | --- | --- |
| Shimano NEXUS INTER-4 | 1.000, 1.244, 1.500, 1.843. Applied to the SG-4R31, SG-4R35 and SG-4C35 covered by Sheldon Brown’s family table. | [Sheldon Brown, Shimano Nexus 4-Speed Hubs, ratio table](https://sheldonbrown.com/nexus4.html), [BikeForums, 2011, post 3](https://www.bikeforums.net/12457152-post3.html) |
| SRAM Automatix | 1.00 and 1.36 (64/47). Active for disc, roller brake and freewheel. The coaster value remains an alternative to SRAM’s 1.37. | [Sheldon Brown, The SRAM Automatix 2-speed Bicycle Hub, Overview](https://www.sheldonbrown.com/automatix.html) |
| SRAM Automatix freewheel, 36-hole | 130 mm OLD and 178 mm axle Scoped to the listed 36-hole freewheel configuration. | [Vélo Station, SRAM Automatix 36H hub listing](https://www.velostation.com/shop/sram-moyeu-automatic-2-vit-roue-libre-36h-130-old-178-axle-50321) |
| Pinion MGU E1.9 and E1.12 | Both lowest ratios 1.82. Highest ratios 0.32 and 0.30 respectively. Pinkbike reports about 24% and 17.7% steps. | [Pinkbike first ride, 2023](https://www.pinkbike.com/news/first-ride-pinion-e-drive-system.html), [E-MOUNTAINBIKE first ride, 2023, specification table](https://ebike-mtb.com/en/pinion-mgu-e1-9-e1-12-motor-transmission-review-2/) |
| SRAM Rival mechanical rear cage | About 75 mm pulley-centre spacing. Reference-only measurement for a Rival long cage with an unidentified model code. | [Reddit measurement, August 2025](https://www.reddit.com/r/bicycling/comments/1mmdrwh) |

The historical Sturmey-Archer additions include older two-, three-, four-,
five-, seven- and eight-speed entries, with the original percentages
recorded in each citation. The display and engine normalize the published
percentages to output/input multipliers ordered from lowest gear. Later
manufacturer tables take precedence where verified, including AW, AWC (II),
SAB3, S-RK3 and S2K. The Shimano archives supply both SG-C6000-8CD and
SG-C6061-8CD tables. [Sheldon Brown’s Sturmey-Archer cribsheet](https://www.sheldonbrown.com/cribsheet_s-a-hubs.html)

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

For a combined catalog after integrating parallel work, regenerate both
SQLite files from the merged JSON with `bikecraft export-db <new-path>`.
The CLI deliberately refuses to overwrite an existing destination.

## Single-cable drivetrain lab

The post-1.5.0 lab stores an optional `drivetrain_lab` study on an
assembly v1, or downloads it as `bikecraft-drivetrain-lab-v1` for a bare
frame or a portable comparison. One study is active per project. It
keeps the hub/joint, selected control and Equal hardware, personal
margin and explicit overrides. Saving records the installed hub and
drive type as a baseline for review on reopen. A project copy can omit
the lab for earlier readers. Study saves leave installed parts unchanged.

`drivetrain.lab.analyze` supplies the exact equipment selection, linked
provenance and the evidence snapshot selected by `evidence_version`.
The original Alfine sequence is a separately sourced family reference.
Numeric overrides retain their original reference, and the same
adjustment offset is shared across available pull and release data.
Both engagement windows and uncertainty are required for an affirmative
modeled engagement result. The pulley check compares the total available stroke with the
first-to-last gear cable span. Any shortfall fails and surplus travel
is usable headroom. The optional desired reserve is informational.
The 7% policy applies to derailleur range only. Existing studies
retain their saved margin for that use.

The Equal is friction-held and the click plate provides tactile gear
positions. Enter `overrides.detent_deg` per gear as cumulative pulley
rotation from the released stop. The solver converts each known angle
to cable take-up using `effective_radius_mm` or half the nominal pulley
diameter and the angle in radians. It checks lever stops and fits one
offset for all available positions before comparing the uncertainty
intervals with engagement windows. Validating supplied positions is
separate from generating a plate. Incomplete indexing data returns
“Indexing to verify”, even when the pulley has sufficient travel.
A Growtac stock listing describes the published application separately.

The Self-hosted MCP wrappers are `drivetrain_lab_analyze`,
`drivetrain_lab_save` and `drivetrain_lab_export`. Save returns a new
assembly without writing a file. Export returns portable study JSON,
a report with source details, or per-gear CSV. The two Studio editions
use those same Rust operations. The source snapshot is local to the
engine and the calculations do not make network requests.

[Implementation sequence and decisions](../planning/epic-183-drivetrain-lab.md)
