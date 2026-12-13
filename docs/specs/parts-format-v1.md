# Parts format v1

Phase 1 of the parts library (#309, #310). This page is the reference for the
`bikecraft.part` and `bikecraft.parts-bundle` files, their validation and how a
part becomes part of a project. The reasoning and owner decisions are in
[the parts library study](../planning/parts-library-study.md).

Everything here lives in `bikecraft-core` (`crates/bikecraft-core/src/parts.rs`
and `parts/`). Studio, the CLI and MCP call the same functions and operations,
so a part validates and maps the same way everywhere.

## Files

| File | Format | Schema |
| --- | --- | --- |
| `*.bcpart.json` | `bikecraft.part`, `format_version: 1` | `parts/part-v1.schema.json`, `$id` `https://bikecraft.app/schemas/bikecraft.part/v1.json` |
| `*.bcparts.json` | `bikecraft.parts-bundle`, `format_version: 1` | `parts/parts-bundle-v1.schema.json`, `$id` `https://bikecraft.app/schemas/bikecraft.parts-bundle/v1.json` |

`parts::json_schema("part" | "parts-bundle")` returns them. The JSON Schemas
describe the structure that every profile accepts: field names, types, and
`null` for an unknown number. Readiness, citations and the physical rules are
checked by the validator, not by the schemas.

A file with a newer `format_version` is refused with `newer_format`. It is
never read partly.

### Part envelope

| Field | Meaning |
| --- | --- |
| `format`, `format_version` | `bikecraft.part`, `1` |
| `type` | `tube` (a `record` shaped like a catalog tube) or `component` (shaped like a catalog component) |
| `status` | `draft` or `ready`. Only a `ready` part can be used in a project. |
| `revision` | Whole number from 1, counted by the library. Not part of the digest. |
| `updated_on` | `YYYY-MM-DD` |
| `licence` | `private` (default) or `CC0-1.0`. A contribution must be CC0. |
| `derived_from` | `{catalog_id, catalog_digest}` when the part started as a copy of a catalog record |
| `upstream` | `{catalog_id, release}` once the Community catalog has accepted it |
| `declaration` | `{text_version, accepted_on}`: the contributor declaration |
| `record` | The tube or component record |
| `sources` | The sources the record cites |
| `private_notes` | Free text. Never leaves the device: projects and contributions leave it out. |
| `draft_input` | Field name → the text as typed, kept while a draft has values that cannot be read yet |

### Sources

Every source has an `id`, a `title` and a `reviewed_on` date. `kind` is one of:

- **`document`** (the default): a datasheet, catalog, drawing or web page.
  It is located again by `url`, `page_numbering` or `filename` (the file
  name only: a folder is refused, so local paths never travel). `url` is a
  web address starting with `http://` or `https://`, in every profile: a
  `file:` URL or a drive path is refused, and so is a link that carries a
  user name, password, access token or signature, in the query or in the
  `#` fragment (`url_token`). A document may
  also carry `sha256`, `publisher`, `published_on`, `edition`,
  `redistribution`, `catalog_year`, `catalog_status` (`current` or
  `archived`) and `official`. `tube_supplier` names the maker of tube stock
  as free text.
- **`measurement`**: a reading the user took. `measurement` holds
  `{instrument, method, resolution_mm, uncertainty_mm, datum, covers}`. A
  measured value is accepted, and it is shown as measured, not as published.
  `covers` lists the record values the reading covers, as dotted fields
  (`["thickness.1", "lengths.2"]`); a thickness survey along the tube names
  the zones it read. An end-face reading or an overall length covers only
  what it names. Each entry names a value of the record (`unknown_path`), and
  a contribution checks it as shared text.
- **`design`**: a value the user chose ("my design value"). It is accepted for
  local use. It is never shared.

### Tube record

The tube record uses the catalog tube fields: `code`, `family`, `od`,
`length`, `thickness` (3 walls: end A, centre, end B), `lengths` (5 zones,
end A first), `source_id`, `source_page` and `transition_model`. It adds:

- `maker` (free text, or taken from the main source's `tube_supplier`), `label`, `material`, `mass_g`, `sku`.
- `end_a`: how to tell physical end A (zone 1) on the stock, for example "printed label end".
- `field_sources`: the evidence for each field. Keys are array-level (`thickness`, `lengths`) or index-level (`thickness.1`, `lengths.2`). An index entry overrides the array entry. A value with no entry inherits `source_id`, the main source.
- `printed`: the value as printed on the source, for example `{"od": "1 1/8 in"}`.
- `notes`.

Unknown values are `null`. A draft keeps them, and a ready part cannot have any.

A wall changes along a taper. A ready tube whose transition zone (`lengths.1`
or `lengths.3`) is 0 mm between two different walls is refused with
`zero_transition`; equal walls with zero-length zones stay a plain tube.

`material` is free text. Joining checks and mass read its family (steel,
aluminium, titanium or carbon) from it: `parts::tube_material(record)`. A
pinned tube whose material names none of them gets the joining diagnostic
`unknown_material`, which is reported and never assumed to be steel.

### Component record

The component record uses the catalog component fields (`id`, `kind`, `brand`,
`name`, `source_ids`, `field_sources`, `dimensions_mm`, `angles_deg`,
`interfaces`, `mass_g`, …). It adds `printed`, `datums` and `derived`:

- `datums` marks how a fork's axle-to-crown was read:
  `{"dimensions_mm.axle_to_crown": "direct" | "axial"}`. **Direct** is the
  span from the axle to the crown race seat; projects use it. **Axial** is
  the same span measured along the steerer axis.
- `derived` records an explicit conversion:
  `{"dimensions_mm.axle_to_crown": {"formula": "direct_from_axial", "inputs": {"axial_mm": …, "offset_mm": …}}}`.
  The direct span is `sqrt(axial² + offset²)`.

An axial reading is never converted silently. The `local` profile refuses it
with `axial_span`, and the fix gives the direct span.
`parts::convert_axial_span(part)` performs the conversion and keeps the
reading as its input.

### Bundle

`{format, format_version, purpose, bikecraft_version, catalog_digest, declaration, parts}`.
`purpose` is `backup`, `share` or `contribution`. A contribution bundle
validates each part under the contribution profile and holds at most 20 parts.
Two parts with the same id give `duplicate_id` if their digests differ, and
`duplicate_part` (a warning) if they are the same part. Tubes and components
share one namespace (both become `user:<id>`), so a tube and a fork with one
id conflict too. A bundle's `declaration`, when present, has the same form
as a part's.

### Digest

`parts::digest(part)` is `sha256:` followed by the SHA-256 of the canonical
JSON of `{record, sources}`. The canonical JSON is the one `bikecraft-core`
uses for revisions: sorted keys, JS-compatible numbers. Key order, and
`395` versus `395.0`, do not change the digest. `revision`, `status`,
`private_notes` and `draft_input` do not enter it.

### Lengths as typed or printed

`parts::parse_length(text)` reads `28.6`, `28,6 mm`, `1 1/8 in`, `1-1/8"` and
`1.125"` as millimetres. It refuses mixed separators (`1,234.5`) and a zero
denominator with an example of what to write. The validator uses it to
compare `printed` text with the stored value (`printed_differs`).

## Validation

```rust
parts::validate(&part, Profile::Local) -> Report { valid, profile, digest, errors, warnings }
parts::validate_bundle(&bundle, Profile::Local) -> {valid, profile, errors, warnings, parts: [Report]}
```

Every issue is `{code, path, message, fix}`; `fix` is always filled, with
the rule's own advice or the default of its code. `path` is a JSON pointer
into the file. `code` and `path` are the contract: hosts translate the English
`message` and `fix` and match on `code`.

The structure the JSON Schemas fix (types, enumerations, array lengths) is
checked in every profile, drafts included, with `invalid_type` or
`invalid_value` at the exact path.

### Profiles

| Profile | Use | Blocks on |
| --- | --- | --- |
| `draft` | Half-filled parts and agent drafts | Wrong JSON types, unknown fields, wrong or newer format. Readiness problems are warnings, so a draft always saves. |
| `local` | Parts used in projects | All of the above, plus every readiness problem. |
| `contribution` | Records offered to the Community catalog | `local`, plus the public rules: CC0 and the declaration, no design sources, `official` set explicitly, https links with a page, stated measurement uncertainty, plain text with no personal data (measurement details included), no private notes or draft input, 32 KB at most, and evidence for internal walls. |

### Codes

| Code | Profiles | Meaning |
| --- | --- | --- |
| `wrong_format` | all | Not a `bikecraft.part` / `bikecraft.parts-bundle` file |
| `newer_format` | all | Made by a newer BikeCraft; not read |
| `unknown_field` | all | A field the format does not define |
| `invalid_type` | all | Wrong JSON type, or wrong array length (a null `conflicts` or `unofficial_values` too; only `drivetrain` and `envelope_mm` may be null) |
| `invalid_value` | all | A value outside its enumeration or form (dates, hashes, datums, a folder in `filename`, a `url` that is not a web address; `official` on a measurement in contributions) |
| `url_token` | all | A link carries a user name, password, access token or signature |
| `invalid_id` | all for ids containing `:`, otherwise local | Ids are lowercase letters, digits and hyphens. `:` is reserved for `user:` and `catalog:` references. |
| `duplicate_source` | all | A source id is defined or cited twice |
| `unknown_kind` | all | Not a catalog kind |
| `missing_field` | local (a source without id: all) | A required value or text is missing |
| `not_ready` | local | `status` is still `draft` |
| `kind_not_supported` | local | The kind cannot be used in projects yet. The message names the phase that enables it. |
| `unknown_source` | local | A citation names a source the part does not list |
| `unknown_path` | local | A citation or printed value names a field the record does not have |
| `missing_citation` | local | A component dimension has no `field_sources` entry |
| `not_positive` | local | A size, wall, mass or zone length at or below zero |
| `unknown_wall`, `unknown_zone` | local | A wall or zone length is still `null` |
| `wall_too_thick` | local | Twice the wall reaches the outside diameter |
| `zones_sum` | local | The zone lengths do not add up to the tube length |
| `zero_transition` | local | A 0 mm transition zone between two different walls |
| `axial_span` | local | The fork's axle-to-crown was read axially and has not been converted |
| `derived_mismatch` | local | A recorded derivation does not reproduce the stored value, or its axial input is not above zero |
| `impossible_value` | local | The fork offset is not below its axle-to-crown span |
| `licence` | contribution | Not CC0 |
| `declaration_missing` | contribution | No contributor declaration |
| `design_source` | contribution | The record uses a design value |
| `official_unset` | contribution | A source does not say whether it is official |
| `source_locator_missing` | contribution (warning in all) | A document has no https link and page or section (warning: no locator at all) |
| `uncertainty_missing` | contribution (warning in all) | A measurement lacks resolution or uncertainty |
| `insecure_url` | contribution | A link is not https |
| `private_data` | contribution | `private_notes` or `draft_input` present |
| `text_too_long`, `html_in_text`, `embedded_file`, `personal_data` | contribution | Public text rules |
| `assumed_internal_wall` | contribution | The centre wall (and, for butted stock, zones 2–4) is not backed by a document, or by measurements cited for that index whose `covers` names it. End readings support only the ends. |
| `too_large` | contribution | Part over 32 KB |
| `too_many_parts` | contribution bundle | More than 20 parts |
| `duplicate_id` | bundle | Two different parts with one id, tube or component |
| `printed_differs` | warning | Printed text and stored value disagree |
| `unusual_value` | warning | Outside the usual range of the kind table |
| `wall_profile_unverified` | warning | The centre wall is a design value; mass and cuts are estimates |
| `duplicate_part` | warning, bundle | The same part twice |

A traceable caliper value is accepted, local and shared: a measurement
source with instrument, method, resolution and uncertainty, cited for the end
it was read at (`thickness.0`, `thickness.2`).

## Kinds

`parts::KINDS` (operation `part.kinds`) is the one table that drives the Studio
form, the validator's required fields and plausibility ranges, and the
record-to-project mapping. Each kind has its record type, slots, the phase of
#309 that enables authoring, and fields with unit, datum, range and
`maps_to`, the project field the value is applied to.

Phase 1 authors **tubes** (slots `top_tube`, `down_tube`) and **forks** (slot
`fork`). Headset, stem, handlebar, seatpost, rotor, hub, caliper, crankset and
cassette rows carry their existing mapping so that catalog records apply as
before. Their authoring opens in later phases.

`parts::reference_snapshots(record, sources)` turns a catalog or user
component record into the `catalog_version: 1` snapshots that
`component.catalog_apply` mounts. The Studio component form uses the same
function, so a user fork and a catalog fork with the same values give the
same geometry.

## Parts in projects

### `parts_used`

A project pins every part it uses in its frame geometry: `geometry` of a
frame document, or `frame.geometry` of an assembly. The geometry already
carries custom stock (`tube_overrides`). Every host that reads the geometry
gets the pinned stock too, including Studio drawing, templates, size runs and
PDF sheets. The Rust MCP frame schema accepts these snapshots and the tube
assignment revisions. The core checks the copies when it reads the project. See the [CLI and MCP review
flow](../MCP.md#local-parts-library-rust-cli-and-mcp).

```json
"geometry": {
  "top_tube": {"code": "user:acme-tt-286-700@sha256:…", "trim_start": 0, "reverse": false},
  "parts_used": {
    "user:acme-tt-286-700@sha256:…": {"origin": "user", "part": { …portable envelope… }}
  }
}
```

- The key is `<reference>@<digest>`. The reference is `user:<id>` for a user
  part, or `catalog:<id>` for a Community record (Community records share the
  catalog namespace).
- `part` is the portable copy: the envelope without `private_notes` and
  `draft_input`. Source file names carry no folder (see Sources).
- Whenever the geometry is read, the core checks each key and each entry:
  the copy must still be a ready part under `local` (so also its format and
  status), carry no `private_notes` or `draft_input`, and match its digest. A
  changed copy is refused.

A pinned tube assignment uses the pin key as its `code`, and so does the
stock in the solved tubes, the cut list and the stock plan: two revisions of
one id are different stock and never share a bar. The 80-character limit of
a stock spec in hand counts the reference, not the `@sha256:` digest
(`bikecraft_stock::spec_fits`). People read the stock by
its reference (`user:acme-tt-286-700`): `parts::label(code)`, used by the
sheets, miter templates and Studio tables.
`parts::stock(parts_used, code, resources)` returns the stock an assignment
names: the pinned copy, or the catalog tube. Studio uses it for the tube
inspector, the default profile draft and bends.

`part.apply` refuses a tube slot the frame omits, or one that has a custom
profile (`tube_overrides`): the solver would keep the old tube. Remove the
custom profile first.

A component binding carries the reference as `id` and
`part: {origin, revision, digest}` next to the usual snapshot fields. When
an assembly is read, each such binding must equal what its pinned copy gives
(`parts::pinned_binding`), so a preset edited by hand is refused; restoring
the preset rebuilds it from the copy. A `catalog_version: 1` preset whose id
holds the reserved `:` needs that `part` link, so the check cannot be
skipped by removing it. `component.catalog_apply` refuses a pinned snapshot
whose copy the project lacks. The current geometry stays free to adjust. A
components template carries the copies its bindings name. A geometry
template carries only the tubes' copies; applying it keeps the target's
component copies, and a locked frame compares the geometry with them in
place.

Each slot keeps the revision it was given. A tube assignment records it as
`revision`; a binding in `part.revision`. Updating a part on one slot with
other values adds a new key and leaves the other slots on theirs. A new
revision with the same values (one digest) keeps the copy already pinned and
changes only that slot's `revision`. Mass records compare the physical
geometry only: a pinned tube counts by its physical values (diameter,
length, walls, zones, transition, material), so a new revision that changes
only a source title, and the slot revisions, do not make a filled-in mass
stale. `parts::prune` drops pins nothing refers to any more; `part.apply`
calls it. Other edits, such as choosing a catalog tube for a slot, leave the
old copy until the next `part.apply`. The copy is then unused but valid.

A project with `parts_used` reopens without the library: the cut list,
miters and mass come from the pinned copies.

### Operations

| Operation | Payload | Result |
| --- | --- | --- |
| `part.validate` | `part` or `bundle`, `profile` (default `local`) | The report |
| `part.kinds` | optional `kind` | The kinds table, or one kind |
| `part.apply` | `document`, `slot`, `part`, `origin` (`user` or `community`, default `user`), `trim_start`, `reverse`, `gear_rows` | `{document, pin}` |

`part.apply` validates the part under `local`, checks the kind and the slot,
pins the portable copy and applies it: a tube through the geometry edit, and a
fork through `component.catalog_apply`. Without `trim_start` and `reverse`,
a tube keeps the slot's current trim and orientation.

### Tube ends

`parts::tube_ends(part, reverse)` tells which physical end sits at the start
of the member, with its wall and cited sources. Reversing the stock swaps the
positions. The evidence stays with the physical end.

## Catalog validation

`bikecraft_core::catalog::validate(catalog)` is the curated catalog
validator, moved from the CLI so that every host shares it. Catalog tube
codes, component ids and bent stay codes cannot contain `:`, which is
reserved for references. `Resources::from_catalog`, which Studio and
WebAssembly load catalogs through, applies the same rule to tube codes and
component ids.

## Fixtures and tests

- `tests/fixtures/parts/v1/`: valid parts and a share bundle. Each passes its
  profile and the JSON Schemas.
- `tests/fixtures/parts/v1/negative/`: one file per rule. `manifest.json`
  lists the profile, code and path each one must fail with.
- `crates/bikecraft-core/src/parts/tests.rs`: the #310 acceptance tests,
  listed in `docs/specs/core-operations-v1.json`.
