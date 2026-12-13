# User parts library and community contributions: study

Design study, no code. Base: `main` at `18174649` (13 December 2026).
Scope covers egui Studio in **Online** and **Self-hosted** (package and
Docker), the Rust CLI and MCP. Desktop interaction means using Studio with a
mouse and keyboard. There is no separate desktop deliverable. References to
native code in the baseline describe the checkout only.

## Direction

A builder can measure stock at the bench, finish the record later, fit it
to a project and reopen that project elsewhere. Publication is a separate,
deliberate action. Start with straight round tubes and forks. Extend through
every family in §6. The 13 December owner decisions are settled in §7.
The independent pre-development UX review is in §2.6. A hands-on walkthrough
remains part of acceptance after implementation.

- Carry each real part and its sources in a versioned envelope. Keep generic
  shape presets separate. Move record mapping into the core for consistent
  Studio, CLI and MCP results.
- Keep a private local library with file transfer and portable project
  snapshots. Copies have new identities. Updates require review.
- Share factual records under CC0 1.0 via a prefilled issue and maintainer
  intake, or a PR with the contributor's own `gh`. Run GitHub Actions checks.
  Keep Community data separate and distinguish measured fields at every step.

## 0. Starting point at `18174649`

Line numbers refer to this commit. Form paths start under
`apps/bikecraft-egui/app/src/`.

| Area | Fact |
| --- | --- |
| Curated catalog | `src/bikecraft/data/catalog.json`, schema v1, contains 1,887 components in 22 kinds, 198 straight tubes, 29 bent stays and 776 sources. It is 3,164,091 B on disk and 101–106 KB Brotli q11. The counts in `docs/CATALOGO.md` (60 components) are stale. |
| Schema | `catalog_schema.py` (pydantic, strict: unknown fields are refused); its Rust twin is the validator in `crates/bikecraft-cli/src/catalog.rs:239`. |
| Schema limits for user parts | `Component.kind` is a closed list with no `saddle`, `rim`, `tire` or `pedals`. `Source.tube_supplier` allows only `generic`, `columbus`, `dedacciai` and `reynolds`, so a tube from any other maker cannot be written down today. A `Tube` has at most three wall zones (3 thicknesses, 5 lengths). |
| Provenance | Component records support `source_ids`, `field_sources` for each qualified field, `unofficial_values` with exact printed citations (only for `drivetrain.*` and `dimensions_mm.*`) and `conflicts`. An `official: false` source needs a publisher and an HTTPS URL. |
| Source precedence | `docs/specs/drivetrain-catalog.md` §Source precedence ranks sources: an official manufacturer document first, then SheldonBrown.com, then another named third party. An independent measurement is cited only for the configuration it identifies. |
| Reusable presets | `component_library.json` (`library_version: 1`) has 44 families and 122 presets. Each value carries evidence (`assumed`, `declared`, `measured` or `imported`). These are generic study envelopes made of generator parameters, not records of real parts. |
| egui personal presets | The **Parts library** window (`forms/componenti.rs:2187`) already stores personal presets. Native writes them to `<data dir>/BikeCraft/component-library.json` (`:2015`). Online writes them to `localStorage` under `bikecraft:component-library:v1` (`:2071`). Import and export go through a JSON text field, with no file dialog. |
| egui catalog picking | The **From catalog** window (`componenti.rs:1771`) offers 13 slots: fork, headset, stem, handlebar, seatpost, hub ×2, rotor ×2, caliper ×2, crankset, cassette. `reference_snapshots` (`:1574`) maps record dimensions to project fields. The core applies the result with `component.catalog_apply` and stores a `catalog_version: 1` snapshot in `component_presets[slot]`. The inspector shows matching or modified. Restore and the sources table are in From catalog. |
| Tubes in egui | `forms/tubi.rs:138`: a supplier and code picker, for the top tube and down tube only. The project stores `{code, trim_start, reverse}`. The workshop stock list (`bikecraft.stock.v1`) is separate: it holds free-text specs with lengths and quantities. |
| Online loading | The startup budget is 4,300,000 B Brotli and covers **only** `bikecraft_bg.wasm.br` (`apps/bikecraft-egui/tools/check-startup-size.sh`). `catalog.json` is a separate fingerprinted file fetched at startup. Embedded in the module: `component_library.json` (~7 KB Brotli). The last recorded module size was 4,272,457 B (README, 2026-12-11), about 27 KB under the budget. |
| Browser storage | Online uses `localStorage` only; there is no IndexedDB. The project archive alone may use up to 4 MB, so little room is left for anything else. |
| Native packaging | macOS only for now: an unsigned `.app` with bundle id `com.bikecraft.app`. No `dirs` or `directories` crate; paths are hand-rolled. File dialogs use `rfd`. |
| CLI and MCP | The Rust `bikecraft` binary (`crates/bikecraft-cli`, clap + rmcp) has 84 tools, including `catalog_search` and the `component_*` preset tools. The Python CLI and MCP still have `catalog_validate`, `catalog_source_verify` and `component_asset_verify`. New commands belong in Rust. |
| Repository | Public (checked with `gh` on 2026-12-13). Actions workflows are manual-only by the owner's choice; the comment in `web.yml` still calls the repository private. There are no issue templates, and the PR template is about Studio UX. `NOTICE` already describes the catalog as factual data and gives a correction and removal path. |

## 1. Local user library

### 1.1 Where it lives

**Studio in both editions.** The library belongs to this browser profile
and site. A second host, port or browser has a separate library. Moving a
project does not install its parts. Use Add or transfer a bundle.

- `localStorage` key `bikecraft:parts:v1`, written through the app's
  `store` abstraction. The current personal library calls `localStorage`
  directly; the new store should not.
- Use a 1 MB application cap with a meter. The project archive and other
  site data compete for space. Even the first write can fail. On a quota,
  permissions or storage error keep the unsaved form, leave the prior record
  intact, say “Not saved in this browser” and offer Download draft and Retry.
  Recheck the revision before replacing a record edited in another tab.
- Offer Delete with the part name, explain that projects retain their copies
  and provide a keyboard-accessible Undo in the library.
- **Export** downloads `my-parts.bcparts.json` through the existing Blob
  download path. **Import** uses the existing file input. Drag and drop is
  not in the first slice; the app has none today.
- Show “Last export requested” with the date or “Never”. A download request cannot prove the user kept the file. Remind the user after ten changes (§2.6).
- The privacy page and `tests/test_privacy_bundle.py` list the new key.

**CLI and MCP.**

- The CLI uses one `<id>.bcpart.json` per part under
  `Documents/BikeCraft/Parts` by default, with `--parts-dir` or
  `BIKECRAFT_PARTS_DIR` for another location. Create on first save, lock
  and replace via a temporary file. MCP uses its configured library.
  Transfer bundles explicitly between the CLI and Studio.
- MCP tools pass parts as JSON and never take file paths. This follows the
  existing rule that MCP does not read arbitrary host paths.

### 1.2 File format

A single part is a `*.bcpart.json` file. Several parts (export, sharing,
contribution) go in a `*.bcparts.json` bundle with
`format: "bikecraft.parts-bundle"`, `format_version: 1` and a `parts` array.

Measured fork, as saved by the app:

```json
{
  "format": "bikecraft.part",
  "format_version": 1,
  "type": "component",
  "status": "ready",
  "revision": 3,
  "updated_on": "2026-12-13",
  "licence": "private",
  "derived_from": null,
  "record": {
    "id": "own-lugged-steel-fork-395-45-k7q2",
    "kind": "fork",
    "brand": "Own build",
    "name": "Lugged steel fork 395/45",
    "geometry_status": "published_dimensions_only",
    "geometry_quality": "dimensioned",
    "source_ids": ["m-2026-12-13", "c-2026-12-13"],
    "dimensions_mm": {"axle_to_crown": 395.0, "offset": 45.0, "steerer_upper": 25.4},
    "field_sources": {
      "dimensions_mm.axle_to_crown": ["m-2026-12-13"],
      "dimensions_mm.offset": ["m-2026-12-13"],
      "dimensions_mm.steerer_upper": ["c-2026-12-13"]
    },
    "printed": {"dimensions_mm.steerer_upper": "1 in"}
  },
  "sources": [{
    "id": "m-2026-12-13",
    "kind": "measurement",
    "title": "Own measurement",
    "reviewed_on": "2026-12-13",
    "measurement": {
      "instrument": "Steel rule",
      "resolution_mm": 0.5,
      "uncertainty_mm": 1.0,
      "method": "Direct axle centre to crown race seat centre, offset perpendicular to steerer axis"
    }
  }, {
    "id": "c-2026-12-13", "kind": "measurement",
    "title": "Steerer OD", "reviewed_on": "2026-12-13",
    "measurement": {
      "instrument": "Digital calipers", "resolution_mm": 0.01,
      "uncertainty_mm": 0.05, "method": "Outside diameter at upper clamp"
    }
  }],
  "private_notes": "Bought used; on the green tourer"
}
```

Tube from a maker's datasheet (`"type": "tube"`). The record is an extended schema v1
`Tube`:

```json
{
  "format": "bikecraft.part", "format_version": 1, "type": "tube",
  "status": "ready", "revision": 1, "updated_on": "2026-12-13",
  "licence": "private", "derived_from": null,
  "record": {
    "code": "acme-tt-286-08-05-08-x7p4", "family": "Acme 4130 double-butted",
    "od": 28.6, "length": 600, "thickness": [0.8, 0.5, 0.8],
    "lengths": [80, 40, 360, 40, 80], "source_id": "acme-2025", "source_page": 4,
    "transition_model": "linear_assumption", "end_a": "Marked end",
    "field_sources": {
      "od": ["acme-2025"], "length": ["acme-2025"],
      "thickness": ["acme-2025"], "lengths": ["acme-2025"]
    }
  },
  "sources": [{"id": "acme-2025", "kind": "document", "title": "Acme tubing catalogue 2025",
    "url": "https://example.com/acme-2025.pdf", "page_numbering": "PDF page 4",
    "reviewed_on": "2026-12-13", "official": true, "tube_supplier": "Acme"}]
}
```

Envelope rules:

- **`format_version`** is an integer. A file with a higher version is
  refused with "made by a newer BikeCraft". Migrations only go forward.
- A **ready record** validates against the extended catalog schema.
  Drafts allow missing fields and keep unfinished input separately from
  parsed numbers. Normalize source ids and publication metadata at intake.
  The app fills the legacy `geometry_status` automatically.
- **`sources`** sit inside the file, so each part stands on its own. Source
  ids only need to be unique within the file.
- **`status`** is `draft` or `ready`. A draft is saved but cannot be picked
  for a project. This is how an agent hands a part to a human (§5.4).
- **`revision`** goes up by one on every save. The **digest** is SHA-256 of
  the canonical JSON of `record` and `sources`, computed rather than stored.
- **`licence`** is `private` (the default) or `CC0-1.0`, which is set only
  on the public copy after declaration (§3).
- **`derived_from`** is `{catalog_id, catalog_digest}` for a copy of a
  catalog part. The digest is the existing `catalog_manifest` digest.
- **`upstream`** (optional) is `{catalog_id, release}`, set when a
  contribution of this part has shipped.
- **`private_notes`** never leave the device in a contribution bundle;
  sharing the part with a person is the user's choice.

Additive schema changes. All of them are additions to the v1 records, used
first by user parts and the community layer:

| Change | Why |
| --- | --- |
| `Source.kind`: `document` (default), `measurement` or `design` | Caliper readings and the user's own design values need a source type. A `measurement` source carries instrument, resolution, uncertainty and method; using two instruments means two sources. `design` means "my own value" and is local only. |
| `Source.tube_supplier`: free text instead of four fixed values | Tubes from any maker. Pickers group by the text. |
| `Component.printed` and `Tube.printed`: the value as the source prints it | Keeps "1 1/8 in", fractions and rounding visible for review. The existing `unofficial_values[].citations[].printed` keeps its role. |
| Tube `end_a`, `field_sources` and per-index overrides for `thickness` and `lengths` | Tie stock orientation to a physical mark. Array citations cover all elements unless overridden. Legacy tubes inherit `source_id`. Extend measured citations to tube values, including individual zones. |
| Measurement evidence | Keep dated readings, position, datum, instrument, resolution, uncertainty and method. Record derived values with inputs and formula. Allow local measurements without a published URL. |
| Further kinds in §6 | Extend the schema together with project mappings, including assembly references and shaped stock. |
| Rule: a catalog id or code never contains `:` | Keeps the `user:` prefix unambiguous. No current id has one; 21 tube codes contain `/`, which is why `/` is not used as the separator. |

### 1.3 Validation profiles

One validator in `bikecraft-core` with three profiles, used by the app, the
CLI, MCP and maintainers alike.

| Profile | Used for | Rules |
| --- | --- | --- |
| `draft` | Half-filled parts, drafts from agents | JSON types and units only. Every problem is listed, and nothing blocks saving. |
| `local` (`ready`) | Parts that can be used in projects | Catalog schema v1. The minimum fields for the kind (§2.4). Physical checks: positive sizes, signed or zero values where the field permits, wall below the radius, zone lengths adding up to the stock length, angles in range. Every value has a source, and a `design` source is allowed. Plausibility ranges give warnings, never errors, so unusual bikes still work. |
| `contribution` | Bundles for the shared catalog | Everything in `local`, plus the rules in §3.5. |

Errors are plain sentences that name the field and say how to fix it. For
example: "Zone lengths add up to 598 mm but the tube is 600 mm long. Change
one zone or the length." Each error has a stable `code` (`zones_sum`,
`wall_too_thick`, `missing_field`, …). The app translates the message; the
CLI and MCP give it in English.

### 1.4 How user parts and catalog parts coexist

1. **Two namespaces.** `catalog:<id>` is shipped and read-only; `user:<id>`
   is the user's. A bare id means the catalog, so every existing CLI call,
   MCP call and saved project keeps working.
2. **Ids never collide.**
   - A user id is a slug of brand, name and variant plus a four-character
     random suffix, for example `own-lugged-steel-fork-395-45-k7q2`.
   - Ids are checked against the catalog when a part is created or
     imported, and never change after that.
   - Check the suffix for collisions locally. Resolve imported conflicts as below.
3. **No overrides.** To change a catalog part, use *Copy to My parts*. The
   copy gets a new id and `derived_from`.
   - Show both together. The copy reads "My copy of …".
   - Any field the user changes loses the maker's citation and takes the
     user's document, measurement or design source. A changed value never keeps the
     original citation.
   - Shadowing by id would make a project mean different things on
     different machines.
4. **Merged lists.**
   - Pickers show catalog and user parts together, with *Mine* and *Community* labels and
     a filter (All · Curated · Community · Mine).
   - The tube picker adds "My tubes" as a supplier group.
   - Drafts never appear in pickers.
5. **Projects carry what they use.**
   - A new document map, `parts_used`, stores portable copies indexed by
     reference and digest for user and Community records. Exclude private
     notes, local paths and draft buffers. Keep evidence and revision.
     Two slots can pin different revisions of the same stock.
   - Bindings and tube assignments point to it. Identical revisions share one copy.
   - Bindings record `{origin, id, revision, digest}` next to the
     existing snapshot fields.
   - The core resolves a `user:` tube code from `parts_used`, so the cut
     list, miters and mass work without the library.
   - This is the existing promise ("restore uses the saved snapshot even
     when the catalog no longer has the variant"), extended to user parts.
6. **No silent updates.**
   - When the library has a newer revision, the inspector shows "Newer in
     My parts (rev 2 → 3): Update · Keep".
   - When the part is missing from this library (a project from someone
     else), it shows "Not in My parts: Add".
7. **Import conflicts.** An import is previewed first.
   - Same id and digest skip unchanged facts. Preserve local notes and flag differing private metadata before skipping.
   - Same id, different digest: the two revisions appear side by side with
     **Keep mine**, **Use imported** or **Keep both**. Keep both gives the
     imported part a new id with `derived_from` pointing to the original.
   - Invalid parts are listed with their errors, and the button reads
     "Import N valid parts". The CLI imports all or nothing by default, with
     `--skip-invalid` to change that.
8. **After a contribution ships.**
   - The community record stores the digest of submitted public facts
     before id normalization (`submitted_digest`). The app compares that
     digest with the public projection of local parts and marks matches "In the community catalog since <release>", with no manual
     step.
   - The user may delete their copy. Projects keep their snapshots, and
     the inspector offers "Switch to the catalog record" but never switches
     by itself.

### 1.5 The existing Parts library presets

The 44-family preset library (`library_version: 1`) holds generic study
envelopes. Users extract them from the mounted part, and each value has an
evidence basis. It is about *shapes the app draws*. User parts are about
*facts on real parts*. Keep both, without migrating either:

- Rename **From catalog** to **Parts**. Keep the existing slot, brand and
  variant path. Add **My parts** within Parts for drafts, editing and transfer.
- Rename the preset window **Saved shapes**. Retain placement, personal
  presets and their transfer path, with a cross-link explaining both formats.
- **Save as my part** starts a draft from mounted values. Mark uncited or
  modified parameters *Design*. Keep evidence only for unchanged facts.

## 2. Authoring in egui

### 2.1 Entry points

- **Parts window → My parts → New part.** Choose the kind, then the route:
  blank, copy of the selected catalog part, or measured.
- **From a picker** (the tube stock picker, the Fork panel): "Not in the
  list? Add your own" opens New part with the kind already set. For a fork,
  *Start from current values* fills in the project's axle-to-crown and
  offset.
- **From a catalog row:** *Copy to My parts*.
- **From the inspector** of a project binding: *Save as my part*, or *Add*
  when the part is missing.
- **Drafts list:** parts created by an agent or the CLI wait here for
  review (§5.4).

### 2.2 Creation routes

| Route | What the form does |
| --- | --- |
| Blank | An empty form for the kind. Sources start empty, and a visible default source selector above the fields offers *Document*, *My measurement* or *My design value*. |
| Copy of a catalog part | All fields and sources are filled in, with `derived_from` set. Every edited field switches to a source the user picks; untouched fields keep the maker's citation. |
| Measured | A measurement source is created first (date, instrument, resolution, method). The form shows a small measuring guide for each field and distinguishes accessible readings from unknown internal zones. |
| From a datasheet | Not a separate UI in the first slice. The user types the values and records the URL and page in a Document source. Automated reading is the agent route (§5.4), which arrives in the app as a draft to review. |

### 2.3 The form

One compact window in the style of the existing component cards, following
the Studio UX SOP (`docs/specs/studio-ux.md`): one main path, details on
request, errors where they happen.

1. **Kind and identity.**
   - Brand (free text, suggested from catalog brands, "Own build" allowed
     locally), name, model, variant or size.
   - Optional: SKU and material.
2. **Dimensions.**
   - The required fields come first; optional ones sit under *More
     dimensions*.
   - A labelled schematic next to the fields shows each datum: for a fork,
     axle-to-crown to the crown race seat and offset perpendicular to the
     steerer axis; for a tube, OD, walls and the five zones. This matches
     the product goal of labelled schematics beside the parameters, and
     prevents datum mistakes such as the `crown_width` note in the SEIDO
     record.
   - Number fields take `28.6`, `1 1/8 in`, `1.125"` and similar. An inch
     value is converted on the spot ("= 28.575 mm"), and the typed text
     goes to `printed`.
   - Common nominal sizes appear as chips. For example, the explicit nominal choice
     “1 1/8 in nominal” displays and stores 28.6 mm. Typing 1 1/8 in keeps 28.575 mm.
   - Each value has a small source chip (the default is the part's main
     source) and a measured/declared/design mark.
3. **Sources.** A list with *Add source*:
   - *Document*: title, URL, page or section, edition or date, official or
     not, publisher.
   - *Measurement*: date, instrument, resolution, uncertainty, method.
   - *My design value*: local only.
4. **Notes** (public, plain English if contributed) and **Private notes**
   (never exported for contribution).
5. **Footer:**
   - A live validation summary ("2 problems") that jumps to the first
     field with a problem.
   - **Save draft** keeps incomplete work private. **Mark ready** validates
     and saves. Editing a ready item preserves the last ready revision until
     the replacement passes review.
   - From a slot, **Review and use** opens the change preview (§2.6). Only
     **Apply to [slot]** commits the project change. Save the ready revision
     first. If apply fails, report “Saved in My parts, project unchanged”.
   - Errors block readiness, warnings remain visible. Cancel keeps the
     project untouched and offers Save draft, Discard or Continue editing
     for dirty work.

### 2.4 Minimum fields for each kind

"Required" here means what the kind needs to be usable in a project today.
That is the proposed minimum for each mapped kind. Later rows illustrate the rollout in §6.

| Kind | Required for *ready* | Applied to the project (existing mapping) | Optional facts |
| --- | --- | --- | --- |
| Straight round tube | Maker (free text), series, code or label, OD, stock length, wall profile: plain (one wall) or butted (three walls, five zone lengths adding up to the stock length), and which end is zone 1 | Top tube and down tube stock: cut list, miters, butt positions, mass | Material, mass of the stock length, notes |
| Fork | Brand, name, direct `axle_to_crown`, `offset`, `steerer_upper` | `fork_length`, `fork_offset`, `steerer_diameter_mm`; `fork_hub_old_mm` and `fork_axle_diameter_mm` when given | `crown_race_seat`, `uncut_steerer`, `hub_spacing`, `axle_diameter`, tyre clearance, steerer standard, brake mount, mass |
| Headset (Phase 5) | `upper_stack_height`, `lower_stack_height` | Upper and lower stack | SHIS codes, mass |
| Stem (Phase 5) | `length`, rise or included angle, `clamp_diameter`, `steerer_upper` | `stem_*` fields | `clamp_height`, mass |
| Drop handlebar (Phase 5) | `clamp_diameter`, `reach`, `drop`, `width_at_initial_bend` | `drop_*` and the clamp | Flare, widths outside-to-outside and at the tails, mass |
| Seatpost (Phase 5) | `diameter`, `setback` | `post_*` | `minimum_insertion`, stock length |
| Hub (Phase 6) | `hub_spacing`, `axle_diameter` | `hub_old_mm`, `axle_diameter_mm` | Flange and spoke dimensions, rotor mount |
| Rotor (Phase 8) | `rotor_diameter`, `rotor_thickness` | `rotor_*` | Mount |
| Crankset (Phase 7) | Crank length or lengths, `chainline`, `q_factor`, `spindle_diameter`, chainring combination | `crank_*`, chainring teeth | BCD or mount, mass |
| Cassette (Phase 7) | Sprocket sequence, speeds, freehub | `cassette_teeth` | Chain, mass |
| Saddle (5), rim and tyre (6), new kinds | Only once their mapping exists | The existing `saddle`, `rim` and `tire` preset fields | — |

For each kind, the field list, units, datums, plausibility ranges, measuring
hints and project mapping are **one data table in the core**. The form,
`bikecraft parts kinds` and MCP `parts_kinds` read the same table. Adding a
kind needs a table entry, schematic, measuring guide, tests and a real
project mapping. New structures can require additional editors.

- For own builds, use the display name and local id as snapshot fallbacks
  when model and variant are absent. Do not invent a public variant.
- Encode verified plain stock as three equal walls and lengths
  `[0, 0, stock_length, 0, 0]`. For butted stock, name the three walls
  and two transitions from A to B. Preserve the source's transition model.
- Unknown butting stays unknown in a draft. An explicit local design
  approximation can model plain stock at a chosen wall. Keep the actual
  readings separately, label derived mass and cuts as estimates and show
  “Wall profile unverified” through export. Never publish the approximation.
  Accept measured facts with traceable evidence (§2.6, §3.3).

### 2.5 The first slice and why

**Straight round tubes and forks**, with the blank, copy and measured routes,
export and import, and use in the existing tube stock picker and Fork panel.

- **Tubes** are what a builder holds and BikeCraft computes with: cut list,
  miters, butt positions and mass. The catalog covers three makers plus
  generic sizes; anything else (another maker, old stock, a local supplier)
  cannot be expressed today, because `tube_supplier` is a closed list.
- **Forks** locate the front axle and affect trail. Builders often design a frame around a fork they already
  have. The catalog has 5 forks.
- Both have a picking path and a mapping. A butted tube also needs
  evidence for the entire profile beyond the accessible end readings.
- Not in the slice: other kinds, contributions, a datasheet UI, bent stays,
  and oval, tapered or bent tubes. The tube picker stays limited to the top
  and down tubes, as today.

### 2.6 UX review

Independent, pre-development review, 13 December 2026. This is a task
walkthrough against the source at `18174649`, the [Studio interaction
guide](../specs/studio-ux.md) and the 25 checks in *Workshop reality*
(12 December). The checks below are for implementation. No user test,
accessibility certification or print run is implied.

#### Findings by task

| Task | What works | Where it fails | Change to test |
| --- | --- | --- | --- |
| Find or add stock | Supplier and code are familiar in `forms/tubi.rs:138`. The current code stays visible. | Filtering by supplier can hide a new part. A code and OD alone cannot distinguish two wall profiles. | Keep independent filters per member. Search code, maker, series and OD. Show OD × walls, stock length, origin and assigned state. After save reveal the new row without changing the other member. Keep inventory quantity separate. |
| Find or add a fork | The Fork card already highlights crown and axle (`forms/componenti.rs:124`). | Picking lives in a separate slot/brand/variant window (`:1771`). A new builder may edit project geometry just to start a record. | Link directly to Parts with Fork selected. Keep slot, query and scroll on return. No results offers Clear filters and Add fork. Use stable references across lazy loads, never a row number. |
| Start blank or transcribe a sheet | Required dimensions first and a lettered drawing reduce lookup. | A prompt on the first keystroke interrupts a measurement. Hidden optional errors can prevent saving. | Choose a reusable source inline. Keep a text badge beside each value and a one-line datum hint on focus. Expand for instrument, uncertainty or document edition/page. Reveal invalid groups from a linked error summary. |
| Copy a record or mounted values | Copies preserve lineage. | A corrected OD could inherit official authority. A mounted fork may contain project overrides. | Compare with the original, mark edited values “Source needed” until reassigned and restore the old citation on Revert. Keep project-only values as Design. |
| Measure a straight tube | A profile drawing relates walls to zones. | End readings cannot establish mid-wall thickness or which end may be trimmed. A plain default invents a profile. | Use the bench sequence below. Keep unknowns open and make any local approximation explicit. |
| Measure a fork | Three main dimensions fit a compact card. | The original example used the axial projection as the direct span. A nominal steerer selection could round a measured value. | Label both datums and preview conversions. Keep nominal, measured and calculated values distinct. |
| Review an agent draft | Printed text and a source link make checking possible. | One blanket confirmation hides omissions. Checking every uncontroversial row creates repetitive work. | Review source groups together. Require individual acknowledgement of geometry drivers, conversions and conflicts. Missing required facts block readiness. Invalidate affected checks after edits. |
| Save, apply, restore or update | Matching and Modified already appear in the inspector (`:1401`). | Adaptive Save conceals readiness. A newer library revision can coexist with a modified mount. The current fork mapping clears suspension (`component_catalog.rs`, fork branch). | Keep Save draft independent. Show mounted versus proposed values, units, source, unchanged fields and removals. Require explicit approval for loss of travel or compression. Keep Restore saved, Update from library and Add to My parts distinct. |
| Transfer or remove | Portable snapshots protect past builds. | A JSON text field in the preset window (`:2187`) is difficult to use with dirty hands. Same-name imports and browser cleanup risk data loss. | Use file controls. Show record counts, errors and revision differences, default to Keep mine and make replacement reversible. Confirm private-note inclusion only for a personal backup. Offer recovery on storage failure (§1.1). |
| Share by issue | A prefilled form avoids manual formatting. | Opening a URL already transmits data. Lost login, blocked tabs and truncation can discard a contribution. | Keep review local. Name the destination, disclosure and credit before transfer. Offer copy/download and retry without re-entry. Never claim an issue exists on opening a tab. |
| Submit by CLI | The contributor controls their GitHub account. | An unexpected fork or retry can publish twice or as the wrong account. | Preview repository, acting handle, files and declaration. Confirm before writes. Return the PR link, reuse an existing submission and explain how to resume after partial failure. |
| Intake, checks and release | One validator and one file per part make review tractable. | A green check cannot verify a physical datum. A submitter needs to know which reading failed and whether the part shipped. | Report record, field, reason and correction. Show duplicate candidates and evidence side by side. Keep human review, credit preview, issue/PR linkage and release matching distinct. |

#### At the bench

1. **Keep the piece in hand.** Start from Top tube or Down tube. Mark
   physical ends A and B, record the maker's marking and draw a continuous
   TOP reference. Read stock end to end with a rule. Record the caliper
   instrument, date, method, resolution and estimated uncertainty once for
   related readings. Resolution alone does not establish uncertainty.
   Keep the default source visible and switch it when the instrument changes.
2. **Capture what is accessible.** On clean, round stock take OD readings
   at named stations in two perpendicular directions. Keep differing readings
   for comparison. Measure wall at each accessible end with suitable jaws
   or a wall gauge. If using concentric round OD and ID at the same section,
   label `(OD − ID) / 2` as derived and retain both inputs. Never infer a
   thin centre from equal ends. A tube with 0.8 mm ends may have a 0.5 mm
   centre. Show Unknown until a drawing or an appropriate thickness survey
   identifies the internal zones. Do not silently average or coerce oval stock.
3. **Map the stock to the joint.** Show A wall, transition, centre,
   transition, B wall with cumulative stations and remaining length.
   For 600 mm stock try 80 + 40 + 340 + 40 + 100 mm. A 338 mm centre
   must flag 2 mm unaccounted for. Never stretch a zone automatically.
   Reuse `forms/tubi/section.rs:130` station selection and longitudinal
   section. Show which end faces the head tube, the maker's permitted trim
   end, and the remaining butt at each joint after trim. Reverse swaps
   installed ends while the original evidence stays with A/B. Distinguish
   trim end from cut order. Show `butt_short` with joint and deficit in mm,
   then offer Adjust trim, Reverse or Choose longer stock and recalculate.
   The current section inspector can fall back to steel density
   (`forms/tubi/section.rs`, mass calculation). Use the stated material
   for the estimate, show the assumption or mark mass unknown. Test a
   titanium tube alongside steel of the same dimensions.
4. **Read the fork drawing.** A is the direct line from axle centre to
   the steerer axis at the crown race seat. B is perpendicular axle offset.
   C is the upper steerer OD at the clamp. Exclude lower headset stack.
   `crates/bikecraft-core/src/geometry.rs:358` computes axial projection
   as `sqrt(A² − B²)`. For A = 395 mm and B = 45 mm it is 392.43 mm.
   If a sheet gives 395 mm **axial**, show a derived A of 397.56 mm
   before accepting. Keep the original value and datum. Require clarification
   of ambiguous spans and show unloaded versus compressed state.
5. **Leave and resume.** Accept decimal comma or point, mixed fractions,
   explicit mm/in and paste. Reject ambiguous separators and zero denominators
   with a repair example. Keep raw text and canonical mm across unit toggles.
   Do not round a 0.55 mm wall to 0.6 mm. Let Tab move through readings
   and Enter commit a field without applying the part. Keep a large Save
   draft and resume at the next missing field. Offer a printable blank or
   filled measurement card with A/B marks, units, provenance, space to write
   and “NOT TO SCALE”. A shop can work on paper with gloves on.

#### Desktop, web and WCAG 2.2 AA acceptance

Use [Apple's data entry guidance](https://developer.apple.com/design/human-interface-guidelines/entering-data)
for defaults, paste and validation, [Windows keyboard guidance](https://learn.microsoft.com/en-us/windows/apps/develop/input/keyboard-interactions)
for predictable focus and [WAI's dialog pattern](https://www.w3.org/WAI/ARIA/apg/patterns/dialog-modal/)
for modal review. Apply the following [WCAG 2.2](https://www.w3.org/TR/WCAG22/)
checks to each interactive path, including failure and cancellation.

- Follow the card's reading order with Tab and Shift+Tab. Arrows navigate
  options, Space or Enter selects. Support normal text editing, clipboard
  and undo keys. Suppress canvas shortcuts while typing. Keep palettes
  non-modal. In a true modal move focus inside, contain it, let Esc cancel
  the innermost step and return focus to the invoker. Keep focused fields
  visible above sticky actions and the on-screen keyboard (2.1.1–2,
  2.4.3, 2.4.7, 2.4.11).
- Pair each schematic letter with a named field and text equivalent.
  Focus highlights both ways. Expose label, role, value, units, state,
  source and error association to assistive technology. Announce results,
  saves and failures once without moving focus on every keystroke.
  Check the actual accessibility tree and complete a screen-reader run
  with VoiceOver and Orca in both editions. Track the existing canvas gap
  in [#306](https://github.com/SebastianMalara/BikeCraft/issues/306)
  (1.1.1, 1.3.1, 2.5.3, 4.1.2–3).
- In both themes require 4.5:1 normal text, 3:1 large text and 3:1 for
  essential graphic and control boundaries. Write status in words. Provide
  tap alternatives to dragging and hover. Use at least 24 × 24 CSS px
  targets, aiming for 44 × 44 on bench actions as a product choice
  (1.4.1, 1.4.3, 1.4.11, 2.5.7–8).
- Check 1366 × 768, 390 × 844, 200% text resizing and reflow at 320 CSS
  px (1280 at 400%). Stack the schematic and comparison rows. Keep forms
  free of horizontal scrolling, including long translated errors (1.4.4,
  1.4.10). Label required fields persistently. Validate complete entries,
  preserve work and show a fix beside each error. Avoid repeat entry and
  provide review or reversal for changes to stored data (3.2.2, 3.3.1–4,
  3.3.7).
- Previewing, changing filters and cancelling leave geometry and history
  intact. Apply or Restore creates one undoable project edit. Keep existing
  tube trim and orientation visible, show any incompatible custom override
  and require a decision before replacement. Recheck the target project
  and revision if the user switched documents while editing.
- At first save show “Saved in this browser on this site. Clearing site
  data removes My parts. Export a backup.” After ten unexported changes
  show “10 changes since your last export” with Export and Later. Keep a
  permanent backup action. Never require dismissal to continue measuring.

#### Paper handoff

Exercise existing workshop exports with the applied snapshot, including
offline reopen and reversal. The measurement card is a reference. Only
the workshop wrap provides a cutting pattern. Use this regression checklist
for the relevant outputs, without building a second print engine.

| Bench checks | Acceptance with library stock |
| --- | --- |
| 1–5, 18 | Print through the browser at Actual size, Fit off. Check 100 mm in both directions on every workshop page (100 ± 0.2 mm at 254 dpi), separate from reduced drawings marked NOT TO SCALE. Show OD, paper compensation or none, wrap length, full TOP seams and an external tape tab. Reject a gap or overlap on the tube. |
| 6–10 | On each wrap label TOP, BOTTOM, drive and non-drive, printed side out, body direction, waste and the solid outer/dashed inner filing rule. Keep one TOP across ends. Name member, end and mate. Test a mirrored pair when stays land. |
| 11–17, 19 | Match the cut list within 0.1 mm. Show OD × wall, material and profile, rough including allowance, final tip-to-tip, TOP and BOTTOM edge spans and centre-to-centre separately. Preserve signed phase with viewpoint, angle, cutter OD, offset, joining method and gap per end. Show first cut, butt lengths, trim direction, shortfall and Square cut where applicable. |
| 20–25 | Print A4, A3 and Letter in greyscale with 6 mm margins, titles ≥12 pt, key numbers ≥4 mm, labels ≥3 mm, cut lines ≥0.25 mm. One member per sheet. Check tile numbers, row/column and registration, contents in build order, project and revised issue/date on every page. Mark units, show lengths to 0.1 mm and wrap to 0.01 mm, preserve wall precision. |

**Needs the owner.** None of these corrections changes a settled decision.
Keep the curated catalog's existing terms unchanged.

## 3. Community contribution

### 3.1 The contribution bundle

Offer **Review for sharing** on ready parts. List missing evidence, design
assumptions and exact or likely duplicates with links to the affected
fields. A failed contribution check leaves the private record usable.
Allow the contributor to return to editing or cancel without network access.

Build a public copy of `bikecraft.parts-bundle` with purpose
`contribution`, `bikecraft_version`, `catalog_digest`, up to 20 parts and
their evidence. Use an allowlist. Exclude private notes, local paths,
draft buffers, local timestamps and credentials in links. Keep measurement
dates. Reject suspect public text before copying or transmitting it.
Show a readable summary, including measured fields and uncertainty, then
the exact payload and what has been excluded. Each accepted copy gets
`CC0-1.0` and `declaration: {text_version, accepted_on}` after a human
accepts §4.3. Changes invalidate acceptance.

### 3.2 Routes

**A. Prefilled issue and maintainer intake.**

1. Provide `.github/ISSUE_TEMPLATE/part-contribution.yml` with kind
   (including mixed), summary, a `bundle` textarea rendered as JSON,
   optional notes and four required, initially unchecked declarations
   (§4.3). Apply `area:catalog` and provision `contribution:part` in Phase 4.
2. **Open GitHub form in new tab** sends the approved title and public
   bundle to SebastianMalara/BikeCraft. Explain that this puts data in
   the URL and possibly browser history before posting. Use
   [form field ids](https://docs.github.com/en/communities/using-templates-to-encourage-useful-issues-and-pull-requests/syntax-for-githubs-form-schema)
   with `issues/new?template=part-contribution.yml&title=…&bundle=…`.
   Always offer a title-only prefill and manual paste. Prefer that fallback
   above 6,000 encoded characters (a heuristic), after sign-in, or if
   truncated. Provide Copy JSON on request, selectable text and Download
   if clipboard access fails. Keep a direct link for blocked pop-ups.
3. The user verifies the payload and declarations and posts on GitHub.
   Opening the form leaves Studio at “Form opened, finish on GitHub”.
   Preserve the prepared copy offline. Studio never holds GitHub tokens.
4. `bikecraft parts intake <issue> [--dry-run]` reads the issue with the
   maintainer's `gh`, validates the JSON and declarations, and previews
   the contributor, evidence, duplicates, credit and files. Recheck the
   issue revision before writing. Commit with §3.6 credit on a branch,
   open a PR with `Closes #N` and return its URL. Reuse an existing PR on
   retry. A dry run performs no writes.

**B. Contributor pull request.**

`bikecraft parts submit <ref>... [--dry-run]` builds the same public
records, previews the files and PR body, and checks the user's own `gh`
identity before publishing. Report missing authentication with a recovery
step. Show the account, target and fork, obtain confirmation, create or
reuse a fork and branch from upstream main, write the files and open the
PR. Return the URL. Detect earlier attempts by submission digest and
offer resume. Dry run works locally without credentials or network.
MCP only prepares a proposal.

**C. GitHub Actions** runs §3.5 for both paths. Identify validation
failures separately from a check that failed to run. Link to the result
and explain how to correct and retry. A maintainer still reviews evidence.

### 3.3 Where contributions live and how they ship

- **One file per record**:
  `catalog/community/<kind>/<catalog-id>.json`, holding the record, its
  sources, `submitted_digest`, declaration and licence. Contributions never edit
  the 3.16 MB `catalog.json`. Each part has a small, independent diff.
- **A separate runtime layer.**
  `bikecraft catalog build` folds `catalog/community/**` into
  `catalog-community.json`. It uses the same schema, keeps ids unique
  across both layers, and refuses collisions. The layer has these benefits:
  - It is one file under one licence (CC0).
  - It shows a *Community* label in pickers, search and inspectors.
  - Both editions load it on first use. If unavailable, show Retry,
    keep Curated and Mine usable and resolve existing project snapshots.
  - It can be switched off or rolled back without touching the curated
    catalog.
- **Caliper measurements are accepted.** Show *Measured* independently
  from *Community*. A record may mix measured OD with documented wall
  zones. Show datum, method, date, instrument, resolution, uncertainty and
  source in the field details and carry them through apply and restore.
  Use `official: false` for measurements, with “BikeCraft community” as
  publisher and an HTTPS issue or PR reference in published metadata. Allow a pending reference before publication.
  Resolve it at build time outside the submitted digest.
  - Use the extended `unofficial_values` model for measured numeric
    citations. Keep a differing measurement visible as `note_only` when
    an official source governs that field on the same variant. Never
    overwrite a mounted revision automatically.
  - Require evidence for each claimed zone. Accept documented or suitably
    measured profiles. End readings alone support only those sections.
- **Cadence.** Community records ship with app releases, because the
  catalog is bundled. There are no live updates outside a release: Online
  stays static and usable offline, and every release keeps its own
  verification.
  - Batch the merges per minor release, or monthly if contributions
    arrive faster.
  - The release notes list the parts added.
- **Online size.**
  - Measure this external file separately from the startup WASM (§6.2).
  - The whole curated catalog compresses to about 101 KB Brotli, but
    community records repeat less. Estimate 200–400 B Brotli per record
    with its source, so 1,000 records come to about 0.2–0.4 MB.
  - Give `catalog-community.json` its own limit of 500 KB Brotli, checked
    by `release_online.py`.

### 3.4 Review rules for maintainers

1. **Identity.** The brand, model and variant exist and the variant is
   exact (size, edition or year when values changed). It is not a
   duplicate: `parts check` lists near matches by brand, kind and key
   dimensions.
2. **Sources.** Every value traces to an official document (URL reachable
   at review time, page or section) or a measurement source (instrument,
   method, datum, uncertainty, identified variant).
   - Official beats measured for the same field.
   - Treat third-party references as context for review.
3. **Spot check.** Re-read the fields that drive geometry against the
   source: for a fork, axle-to-crown, offset and steerer; for a tube, OD,
   walls and zones.
   - For measured parts, compare with similar records.
   - If in doubt, request the datum, instrument and repeat readings in words.
4. **Content.**
   - No copied text, logos, images, PDFs or CAD.
   - Notes are short, original and in English.
   - No prices, availability or shop links: the catalog already excludes
     them.
   - No personal details in the part text. Credit belongs on the commit.
5. **Licence.**
   - All four declarations are accepted.
   - A bulk transcription (more than 20 rows of one maker's table, or a
     copy of another compilation) gets a short rights check before merging
     (§4.1).
6. **Function.** `bikecraft parts check` passes, and for kinds with a slot,
   the part applies in a sample project.
7. **Decision.**
   - Accept, ask for changes, or close with a reason code: `duplicate`,
     `unverifiable_source`, `out_of_scope`, `licence` or `personal_data`.
   - Aim to answer within two weeks.

### 3.5 Automated checks (`bikecraft parts check`)

The same command serves contributors (before submitting), maintainers
(intake) and GitHub Actions. It checks:

- **Format:** schema v1 and envelope v1, strict about unknown fields.
- **Values:** units and physical rules, and the minimum fields for the kind.
- **Provenance:**
  - Every value has `field_sources`, and every source is complete for its
    kind.
  - No `design` sources, and `official` is set explicitly.
- **Ids:** unique across the curated and community layers, slug format, no
  `:`, no `user:` prefix.
- **Duplicates:** the same brand, model and variant fails. Near matches
  (same brand and kind, key dimensions within tolerance) give a warning.
- **Licence:** `CC0-1.0`, with the declaration present.
- **Files:** only `.json` under `catalog/community/`, at most 32 KB per
  file, no base64 blobs or `data:` URIs, `https` URLs only, and a flag on
  URLs that carry access tokens or signatures.
- **Text:** length limits, no HTML, and no e-mail addresses or phone
  numbers in public fields.
- **Size:** `catalog-community.json` stays within its Brotli limit.
- **Source URLs:** reachability is checked only at review time. It needs
  the network, so it is not part of the offline check.

**GitHub Actions is required.** Run the same schema, duplicate, provenance
and licence checks on labelled contribution issues (including edits) and
`pull_request` changes to `catalog/community/**`. Use a trusted validator
and read-only permissions, no secrets and no `pull_request_target`.
Treat contributions as data. Return a check summary with record, field,
cause and remedy. Keep network-dependent manual source review separate.

### 3.6 Credit

Every intake commit includes a [GitHub co-author trailer](https://docs.github.com/en/pull-requests/how-tos/commit-changes/creating-a-commit-with-multiple-authors)
using the contributor's GitHub noreply address. Preview
`Co-authored-by: HANDLE <ID+HANDLE@users.noreply.github.com>` for that
address format. Verify the address against the contributor's GitHub
identity, including older formats. Resolve uncertainty before committing.
Do not trust arbitrary metadata in a bundle. Keep addresses out of the
shipped data. Preserve the trailer through merge.

## 4. Legal and data

### 4.1 Facts and documents

Accept factual dimensions, identifiers, links and original short notes.
Keep copied text, drawings, logos, images, PDFs and CAD out of the data.
Retain the correction and removal path in `NOTICE`. Review bulk and
repeated transcriptions for third-party rights, including
[Directive 96/9/EC, Article 7](https://eur-lex.europa.eu/legal-content/EN/TXT/?uri=CELEX:31996L0009).
The bundle size limit is an operational limit. It does not settle rights.
Retain the planned review of the declaration before public intake.

### 4.2 Licence for contributed data

[CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/) applies to
community contributions. Keep the existing curated data and code terms.
Commit credit is a project practice.

### 4.3 Contributor declaration

Use the same four statements on the issue form and PR. Version the text
and show it before the user sends data to GitHub.

- I cite the official document or describe my own measurements.
- I include only facts, links and original notes, without copied material.
- I release my contribution under CC0 1.0.
- I understand that my submission and GitHub handle are public and an
  intake commit credits me with my GitHub noreply address in Git history.

### 4.4 Personal data

Document the browser key, loss on clearing site data, export choices,
clipboard and URL exposure, and the difference between withdrawing a
shipped record and the persistence of public history. Review public notes
and links before sending. Redaction applies to the actual payload,
including nested sources, query parameters and metadata.

## 5. CLI and MCP

The logic lives in Rust:

- **`bikecraft-core`:** the envelope, the validator and its three profiles,
  the table of kinds, the record-to-project mapping, and `part.apply`.
- **`bikecraft-host`:** the library store (with no file-system assumption,
  as the Rust plan asks), bundles, import and export.

Both editions of Studio and the `bikecraft` binary call the same
functions. No new Python commands are planned.

### 5.1 CLI (`bikecraft parts …`)

| Command | Does |
| --- | --- |
| `parts kinds [--kind K] [--json-schema]` | Kinds, fields, units, datums, required and optional fields, project mapping and measuring hints. With `--json-schema`, prints the JSON Schema of the envelope. |
| `parts list [--kind K] [--status draft\|ready] [--query Q] [--json]` | The user's parts |
| `parts show <ref> [--json]` | One part, either `user:<id>` or `catalog:<id>` |
| `parts new --kind K [--from catalog:<id>] [--file part.json\|-]` | Creates a **draft**: blank, a copy of a catalog part, or from JSON on stdin or in a file |
| `parts validate <ref\|file> [--profile draft\|local\|contribution] [--json]` | Validation result; writes nothing |
| `parts confirm <ref>` | Turns a draft into a ready part after showing every value with its source. This is the human step. |
| `parts delete <ref>` | Moves the part to `.deleted/` |
| `parts import <file> [--on-conflict keep\|replace\|both] [--skip-invalid] [--dry-run]` | Imports a bundle or a single part |
| `parts export [<ref>...\|--all] -o <file> [--contribution]` | Writes a bundle. `--contribution` validates, strips private data and asks for the declaration. |
| `parts submit <ref>... [--dry-run]` | Route B (§3.2) |
| `parts check <files>...` | Contribution checks (§3.5), for contributors and maintainers |
| `parts intake <issue> [--dry-run]` | Maintainer: issue to branch and PR (§3.2) |

Global options are `--parts-dir` and `BIKECRAFT_PARTS_DIR`. Exit codes: 0
success, 1 validation failed, 2 usage error, 3 conflict. Applying a part to a
project uses the existing project commands with a part reference (see
`part_apply` below).

### 5.2 MCP tools

The names follow the existing `catalog_*` and `component_*` style.

| Tool | Input | Output | Writes |
| --- | --- | --- | --- |
| `parts_kinds` | `kind?` | The table of kinds (same as the CLI) | No |
| `parts_list` | `kind?`, `status?`, `query?` | `[{ref, kind, brand, name, status, revision, digest, licence}]` | No |
| `parts_get` | `ref` | Envelope | No |
| `parts_validate` | `part` (envelope) or `ref`, `profile` | Validation result (§5.3) | No |
| `parts_draft_create` | `part` | `{ref, status: "draft", validation}` | Yes: always a draft |
| `parts_draft_update` | `ref`, `revision`, `part` | Same; refused if `revision` is not the current one | Yes: drafts only |
| `parts_export` | `refs`, `purpose`: `share` or `contribution` | `{bundle, filename}` | No |
| `parts_import_preview` | `bundle` | Status and conflicts for each part | No |
| `parts_import` | `bundle`, `on_conflict` | Result for each part | Yes |
| `parts_submit_prepare` | `refs` | `{bundle, issue_url?, issue_body, pr_files, pr_body, commands}` | No: never contacts GitHub |
| `part_apply` | `document`, `ref` (`user:` or `catalog:`), `slot` | `{document, changes, warnings}`: a proposal, like `component_preset_apply` | No |

On purpose, MCP has no `confirm`, `delete` or `submit`. An agent can prepare
everything, but a person marks a part ready, deletes it or publishes it.
`part_apply` also closes today's gap: the CLI and MCP cannot apply a catalog
record to a project.

### 5.3 JSON contracts

- **Envelope:** §1.2. Its JSON Schema comes from
  `bikecraft parts kinds --json-schema`.
- **Bundle:** `{format: "bikecraft.parts-bundle", format_version: 1,
  purpose, bikecraft_version, catalog_digest, declaration?, parts:
  [envelope]}`.
- **Reference:** `user:<id>` or `catalog:<id>`; a bare id means the catalog.

Validation result:

```json
{
  "valid": false,
  "profile": "contribution",
  "digest": "sha256:9f2c…",
  "errors": [
    {"code": "zones_sum", "path": "/record/lengths",
     "message": "Zone lengths add up to 598 mm but the tube is 600 mm long.",
     "fix": "Change one zone or the stock length."}
  ],
  "warnings": [
    {"code": "unusual_value", "path": "/record/dimensions_mm/axle_to_crown",
     "message": "Axle-to-crown 300 mm is unusual for a 622 mm wheel. Check the datum."}
  ]
}
```

`code` and `path` (a JSON pointer) are stable; `message` is English in the
CLI and MCP and translated in the app.

### 5.4 Agent flow: import from a datasheet, with a human check

1. The person gives the agent a datasheet (PDF or URL) and names the part.
2. The agent calls `parts_kinds {kind: "fork"}` to learn the fields, units
   and datums.
3. The agent reads the document and builds an envelope:
   - every value has its page in a Document source;
   - the exact printed text goes in `printed`;
   - `official` is set to true or false;
   - `sha256` is set when the agent has the file.
   - **Missing values stay missing.** The agent never guesses to fill a
     required field: the draft profile lists the gap.
4. `parts_validate` with the `local` profile, then the agent fixes its own
   transcription errors.
5. `parts_draft_create` saves a **draft** in the configured library.
   Export the draft and import it into My parts for review in Studio.
6. The person reviews in the app (Drafts → Review) or with
   `bikecraft parts show` and `parts confirm`.
   - Each value sits next to its printed text and a link to its page.
   - Group by source and require individual checks as in §2.6. Missing
     values or sources have text labels and links to repair them.
   - Only the person turns the part into *ready*.
7. Optionally, the person shares it with `parts_submit_prepare`, then the
   app's *Review for sharing* or `bikecraft parts submit`.

A golden test uses an invented datasheet, MCP draft creation and CLI
confirmation. MCP imports create drafts and cannot replace ready records
or accept a declaration. Its contribution outputs are unsigned previews.

## 6. Plan

The first four phases establish the common paths. Split the former “more
kinds” phase into six independently verifiable groups. The order follows
existing mappings and mating interfaces. Dependencies are the minimum
required to start each group.

| Phase | Depends on | Scope | Exit check |
| --- | --- | --- | --- |
| 1. Core | — | Envelopes, schema, shared validation, mappings and portable snapshots | Existing projects and catalogs pass. Identical values give identical geometry. |
| 2. My parts in Studio | 1 | Straight round tubes and forks, browser storage, file transfer, inspector and print handoff | Complete §2.6 on both editions with a clean-profile reopen. |
| 3. CLI and MCP | 1 | Local commands, draft exchange, review and application proposals | Golden datasheet test with human confirmation. |
| 4. Community intake | 1–3 | Prefilled issue, intake, CLI PR, Actions and separate CC0 layer | Exercise both paths through a fixture release. Check credit, labels and matching. |
| 5. Cockpit, seating and suspension forks | 4 | Headsets, stems, flat, riser and drop handlebars, grips, extensions, seatposts, saddles and suspension forks. | Compare centre-to-centre and outside bar widths. Round-trip a signed stem angle, saddle setback and insertion limit. Replace a suspension fork with a rigid one only after reviewing the lost settings. Undo restores them. |
| 6. Wheel assemblies and their parts | 4 | Front and rear hubs, drivers, axles, rims, tyres, tubes, spokes, nipples and complete wheels. | Fit different front and rear wheels. Swap the rear rim and tyre and review changed dimensions without changing the front. Reopen offline with every nested part and measurement condition intact. |
| 7. Cranks, chainrings and drivetrain | 6 | Bottom brackets, spindles, crank arms, cranksets, individual chainrings and sets, pedals, sprockets, cassettes, freewheels, chains, shifters, front and rear derailleurs, internal drives, gearboxes, belts and belt sprockets. | Test a single ring change, a multi-ring crankset, a cassette reorder, an internal hub and a belt drive. Preview any added or removed rows. Preserve gear order, chainline, clearances and ratios after reopen. |
| 8. Brakes and controls | 6 | Disc and rim brakes, calipers, rotors, brake levers and combined controls, pads, adapters, mounts, cables and hoses. | Change only the front rotor on a mixed build. Verify the rear binding remains unchanged. Test a rim brake against its rim track and a combined lever without losing the shifting fields. |
| 9. Frame parts, shaped stock and fittings | 4 | Frames, remaining straight members, head and seat tubes, BB shells, bent stays, oval, tapered and curved stock, dropouts, hangers, yokes, bridges, lugs, sleeves, gussets, bosses, ports, trunnions, pivots, shocks and linkage hardware. | Reverse asymmetric stock and test paired stays, a square end and a short butt. Check signed phase, waste, trimming and revised A4/A3/Letter sheets and wraps against the cut list and §2.6. |
| 10. Accessories and full coverage audit | 5–9 | Racks and loads, fenders, bags, panniers, bottles and cages, pumps, fasteners, accessory bosses, cable guides, stops, ports and clips, batteries, power housings, lights and remaining equipment. | Mount multiple accessories of one kind at distinct points. Move one and reopen offline. Verify placement and mass without double counting. Require a coverage table and a passing apply fixture per part type, with no unmapped parts. |

### 6.1 Shared exit checks

- Inventory the 22 component kinds and 44 preset families at the baseline,
  plus straight and bent stock, project slots and assembly children. Keep a
  matrix by real part type, including aliases and newly discovered gaps.
  Preserve generic presets. Reconcile the current inventory again in Phase 10.
- For each kind deliver the schema, source rules, units, datums, illustrated
  measuring guide, picker, real project mapping and inspector. Include
  blank, copy, measured and agent draft paths. Test contribution checks,
  apply, undo and reopen without a library across Studio, CLI and MCP
  (proposal only for MCP). A search-only entry is incomplete.
- Walk through each group with keyboard, assistive technology and a
  workshop user in both editions. Record actual results against §2.6,
  including print checks when geometry affects paper.
- Keep the URL of the contribution repository in one place. Document
  correction and removal routes, and log source review separately from CI.

### 6.2 Risks and limits

- Run `apps/bikecraft-egui/tools/check-startup-size.sh` in every phase affecting Studio and
  record the Brotli size of `bikecraft_bg.wasm.br`. The hard ceiling is
  **4,300,000 B**. If the library UI would exceed it, **lazy-load that UI
  as a separate module** on first use. Never raise the budget. Recheck
  the startup artifact and verify the split module is absent from initial
  requests. Keep project snapshot resolution independent of opening Parts.
  Test loading, failure, retry and offline reuse after caching.
- Keep the separate Community data budget (§3.3) visible in release checks.
  A lazy data file alone does not solve excess startup code.
- Mitigate bad measurements with visible field evidence and review, quota
  failures with recovery downloads, and conflicts with pinned revisions.
  Keep intake manageable with one file per record and common checks.

### 6.3 Scheduling

Stage kinds within their assigned phase if needed. Keep both submission
paths, Actions, credit, measurement guidance and full family coverage in
the plan.

### 6.4 What not to build

- Accounts, a BikeCraft parts server, cloud sync, ratings or comments, a
  public parts website.
- Signing in to GitHub inside the app, or holding GitHub tokens.
- Catalog updates outside app releases.
- Overriding catalog records by id.
- Images, PDFs or STEP/CAD files in community contributions. Authorised
  assets stay the maintainer-only `exact_asset` flow.
- PDF parsing, OCR or AI extraction inside the app. The agent route covers
  datasheets.
- Averaging or merging conflicting values automatically. Conflicts stay
  visible, as today.
- Compatibility verdicts from user parts. Search still reports
  `compatibility: not_evaluated`.
- A free-form "any parameters" part with no kind: if no mapping exists, the
  part has no use.
- Anything in the old web Studio.

## 7. Owner decisions settled on 13 December 2026

- Community data uses **CC0 1.0**. Build a separate `catalog-community.json` and show a **Community** label in search, pickers and inspectors.
- Accept caliper readings. Mark each measured value **Measured** and keep its provenance visible, including the instrument, method, datum and uncertainty.
- Provide a prefilled GitHub issue form with maintainer `bikecraft parts intake`, and `bikecraft parts submit` opening a PR with the contributor's own `gh`. Run GitHub Actions checks for schema, duplicates, provenance and licence.
- Credit the contributor on the intake commit with `Co-authored-by` and their GitHub noreply address.
- Start with straight round tubes and forks. Cover every part type in the phased plan.
- Keep startup WASM at or below **4,300,000 B Brotli**. If the library UI would cross that limit, lazy-load it as a separate module. Never raise the budget.

## 8. Issue bodies (ready to paste)

### Umbrella

```markdown
**Title:** User parts library and community contributions

Build a private library of real bicycle parts in Online and Self-hosted Studio (package and Docker). Let builders measure stock at the bench, review what will change, reuse parts offline and choose what to share. Keep generic shape presets separate. Use the same records in the Rust CLI and MCP.

Design study in `docs/planning/parts-library-study.md`, §§1–7. The independent pre-development UX review is complete. Hands-on testing belongs to implementation. This is a backlog plan.

**Settled on 13 December 2026**
- Community data uses **CC0 1.0**. Build a separate `catalog-community.json` and show a **Community** label in search, pickers and inspectors.
- Accept caliper readings. Mark each measured value **Measured** and keep its provenance visible, including the instrument, method, datum and uncertainty.
- Provide a prefilled GitHub issue form with maintainer `bikecraft parts intake`, and `bikecraft parts submit` opening a PR with the contributor's own `gh`. Run GitHub Actions checks for schema, duplicates, provenance and licence.
- Credit the contributor on the intake commit with `Co-authored-by` and their GitHub noreply address.
- Start with straight round tubes and forks. Cover every part type in the phased plan.
- Keep startup WASM at or below **4,300,000 B Brotli**. If the library UI would cross that limit, lazy-load it as a separate module. Never raise the budget.

**Across phases**
- Keep private records local. Pin the applied facts and sources in the project. Never silently replace a mounted part.
- Distinguish nominal sizes from actual readings. Unknown internal wall zones stay unknown. Preview changes and provide Undo.
- Verify WCAG 2.2 AA with keyboard and screen readers, including the canvas work in #306. Verify workshop output on paper.
- Keep public records to factual data, links and original notes. No copied material, in-app GitHub tokens, live catalog updates or automatic compatibility verdicts.

**Phases**
- [ ] Phase 1 · Core format, validation and record-to-project mapping (#310)
- [ ] Phase 2 · My parts in Studio for straight tubes and forks (#311)
- [ ] Phase 3 · Local CLI, MCP and human review of datasheet drafts (#312)
- [ ] Phase 4 · Community contributions, intake and GitHub Actions (#313)
- [ ] Phase 5 · Cockpit, seating and suspension forks (#314)
- [ ] Phase 6 · Wheel assemblies and their parts (#315)
- [ ] Phase 7 · Cranks, chainrings and drivetrain (#316)
- [ ] Phase 8 · Brakes and controls (#317)
- [ ] Phase 9 · Frame parts, shaped stock and fittings (#318)
- [ ] Phase 10 · Accessories and full coverage audit (#319)
```

### Phase 1

```markdown
**Title:** Parts library 1/10 · Core format, validation and record-to-project mapping

Part of #309. Study §§1–2.6 and 5.

**Scope**
- Define `bikecraft.part` and `bikecraft.parts-bundle` v1 JSON Schemas. Move catalog validation into `bikecraft-core`. Keep draft, local and contribution profiles with stable code, path, message and fix.
- Add document, measurement and local design sources, free-text tube suppliers, printed input, field and zone evidence, physical end A, canonical units and digest. Keep unknowns in drafts.
- Move `reference_snapshots` from egui into the core. Share the kinds table and project mapping with the CLI and MCP. Preserve existing slots. Enable authoring for straight round tubes and forks first.
- Resolve `user:` stock and Community parts via portable `parts_used` snapshots pinned by reference and digest. Keep private notes and paths out. Preserve distinct revisions per slot.

**Acceptance**
- [ ] A user fork and a catalog fork give identical geometry. A direct 395 mm span with 45 mm offset projects to 392.43 mm. Axial input requires explicit conversion.
- [ ] Reversing asymmetric stock preserves end citations. Reject impossible walls, inconsistent zone sums and contributions based on assumed internal walls. Accept traceable caliper values.
- [ ] Two slots sharing stock reopen without the library with identical cut list, miters and mass. Updating one leaves the other pinned.
- [ ] Old projects, existing catalog and negative fixtures pass. Run workspace tests, clippy and web build. Record startup size under the fixed budget in the umbrella.
```

### Phase 2

```markdown
**Title:** Parts library 2/10 · My parts in Studio for straight tubes and forks

Part of #309. Depends on Phase 1. Study §§1–2.6.

**Scope**
- Extend From catalog as Parts with My parts and keep presets in Saved shapes. Reuse the two independent stock pickers, Fork card, station schematic and binding inspector. Preserve filters, target and keyboard focus.
- Offer blank, copy, mounted and measured starts. Show lettered datums and per-field provenance. Edited copies lose stale citations. Keep Save draft, Mark ready and Review and use distinct.
- Preview values, sources, removed suspension settings, tube trim and project overrides. Apply in one undoable edit. Distinguish Restore saved, Update, Keep and Add.
- Use `bikecraft:parts:v1` through the browser store, a 1 MB cap, backup reminders and file transfer. Update the privacy page and its tests. Provide a printable measurement card.

**Acceptance**
- [ ] Measure a tube with calipers and a rule. Keep A/B ends and unknown centre separate. Reverse asymmetric stock and show remaining butt and `butt_short` at the correct joint. The section inspector can fall back to steel density. Compare equal-size titanium and steel tubes, show the material assumption and flag unknown density. Check the cut list, shop sheets and wraps on A4, A3 and Letter per §2.6.
- [ ] Compare direct and axial fork spans. Accept decimal comma/point and fractional inches. Keep 1 1/8 in as 28.575 mm unless the explicit nominal 28.6 mm option is chosen.
- [ ] Save, resume and reopen in a clean profile across Online and Self-hosted. Recover a failed write with a draft download. Test Keep mine, Use imported, Keep both, Undo and private-note exclusion.
- [ ] Complete the UX walkthrough with keyboard, screen readers (#306), 200% text, 320 CSS px reflow, visible focus, announced errors and 44 px bench actions. Validate both themes and gloved use.
- [ ] Run `apps/bikecraft-egui/tools/check-startup-size.sh`. Above 4,300,000 B Brotli, lazy-load the library UI as a separate module and retest. Never raise the limit.
```

### Phase 3

```markdown
**Title:** Parts library 3/10 · Local CLI, MCP and human review of datasheet drafts

Part of #309. Depends on Phase 1 and can proceed alongside Phase 2. Study §5.

**Scope**
- Provide Rust `bikecraft parts` kinds, list, show, new, validate, confirm, delete, import and export with directory overrides, JSON contracts, exit codes and conflict preview.
- Expose matching query, draft and transfer tools plus `part_apply` proposals for user and catalog references. Keep MCP path-free. Exchange files explicitly with the browser library.
- Show original text, units, conversion, source and page alongside parsed values. Group review by source and require individual checks for geometry drivers, conversions and conflicts. Document the flow in `docs/MCP.md`.

**Acceptance**
- [ ] A synthetic datasheet with a missing dimension becomes a draft. The reviewer can find, repair and confirm it from the CLI. Editing evidence invalidates the relevant checks.
- [ ] CLI and MCP validation and proposed project changes match for the same input. Stale revision writes fail without data loss.
- [ ] MCP cannot confirm, replace ready records via import, delete, accept a declaration or publish. Unconfirmed drafts never appear in project pickers.
```

### Phase 4

```markdown
**Title:** Parts library 4/10 · Community contributions, intake and GitHub Actions

Part of #309. Depends on Phases 1–3. Study §§2.6–5.

**Scope**
- Add the prefilled GitHub issue form, versioned declarations and maintainer `bikecraft parts intake`. Credit the contributor via `Co-authored-by` using their verified GitHub noreply address on the intake commit.
- Add `bikecraft parts submit` for PRs with the user's own `gh`. Preview account, target and files. Offer dry runs and resumable retries. MCP only prepares.
- Preview exactly what becomes public before opening GitHub. Warn about URL history. Exclude private notes, paths, credentials and copied media. Provide manual copy, download and title-only prefill for long URLs, failed prefill, blocked tabs or clipboard denial.
- Run `bikecraft parts check` locally and in GitHub Actions for contribution issues and PRs. Check schema, duplicates, provenance, CC0 1.0 licence, physical rules and content. Use a trusted validator, read-only permissions and no secrets.
- Build `catalog/community/<kind>/<id>.json` records into a separate lazy `catalog-community.json` with a 500 KB Brotli data limit. Keep curated data unchanged. Document the review checklist, declaration and removal path in `CONTRIBUTING-PARTS.md`.

**Acceptance**
- [ ] Exercise issue → intake → PR and direct PR through checks and a fixture release. Both produce the same public facts. Verify credit survives merge, retry avoids duplicates and the local copy matches by submitted digest.
- [ ] Accept measured caliper values. Show Community on records and Measured beside relevant values with method, instrument, uncertainty and datum. Reject unsupported assumptions and prove private content never enters URLs, files or clipboard.
- [ ] Test malformed data, duplicate variants, missing evidence and missing licence. Return field-specific corrections. Record manual evidence and declaration reviews before opening intake.
- [ ] On failed Community load, existing projects and private records remain usable. Verify the separate data and fixed startup budgets.
```

### Phase 5

```markdown
**Title:** Parts library 5/10 · Cockpit, seating and suspension forks

Part of #309. Depends on Phase 4. Study §§2.6 and 6.

**Scope**

Headsets, stems, flat, riser and drop handlebars, grips, extensions, seatposts, saddles and suspension forks.

Use existing stack, stem, drop and post mappings first. Add clamp and width datums, bar sweep, rail position, insertion limits and separate unloaded fork dimensions from travel and compression.

**Acceptance**
- [ ] Compare centre-to-centre and outside bar widths. Round-trip a signed stem angle, saddle setback and insertion limit. Replace a suspension fork with a rigid one only after reviewing the lost settings. Undo restores them.
- [ ] For every type, add a schema, required fields, units, datums, measuring guide, labelled schematic, picker, inspector and working project mapping. Update the coverage matrix.
- [ ] Create blank, copied and measured records and review an agent draft. Preserve visible provenance and test Community validation under CC0 1.0.
- [ ] Verify Studio, CLI and MCP proposal parity. Test apply, undo and clean-profile reopen in both editions. Complete the keyboard, screen-reader and bench walkthrough in §2.6 and check the fixed startup budget.
```

### Phase 6

```markdown
**Title:** Parts library 6/10 · Wheel assemblies and their parts

Part of #309. Depends on Phase 4. Study §§2.6 and 6.

**Scope**

Front and rear hubs, drivers, axles, rims, tyres, tubes, spokes, nipples and complete wheels.

Map hubs before rims and tyres, then assemble wheels with pinned subpart revisions. Distinguish axle diameter, over-locknut spacing, bead seat and effective rim diameters, nominal tyre size and measured inflated dimensions with pressure and rim conditions.

**Acceptance**
- [ ] Fit different front and rear wheels. Swap the rear rim and tyre and review changed dimensions without changing the front. Reopen offline with every nested part and measurement condition intact.
- [ ] For every type, add a schema, required fields, units, datums, measuring guide, labelled schematic, picker, inspector and working project mapping. Update the coverage matrix.
- [ ] Create blank, copied and measured records and review an agent draft. Preserve visible provenance and test Community validation under CC0 1.0.
- [ ] Verify Studio, CLI and MCP proposal parity. Test apply, undo and clean-profile reopen in both editions. Complete the keyboard, screen-reader and bench walkthrough in §2.6 and check the fixed startup budget.
```

### Phase 7

```markdown
**Title:** Parts library 7/10 · Cranks, chainrings and drivetrain

Part of #309. Depends on Phase 6. Study §§2.6 and 6.

**Scope**

Bottom brackets, spindles, crank arms, cranksets, individual chainrings and sets, pedals, sprockets, cassettes, freewheels, chains, shifters, front and rear derailleurs, internal drives, gearboxes, belts and belt sprockets.

Build from crank and chainring interfaces to complete drives. Capture chainline reference, Q-factor, crank length, tooth counts, mounting pattern, ordering, driver and ratio convention. Preserve manually entered measurements during replacement.

**Acceptance**
- [ ] Test a single ring change, a multi-ring crankset, a cassette reorder, an internal hub and a belt drive. Preview any added or removed rows. Preserve gear order, chainline, clearances and ratios after reopen.
- [ ] For every type, add a schema, required fields, units, datums, measuring guide, labelled schematic, picker, inspector and working project mapping. Update the coverage matrix.
- [ ] Create blank, copied and measured records and review an agent draft. Preserve visible provenance and test Community validation under CC0 1.0.
- [ ] Verify Studio, CLI and MCP proposal parity. Test apply, undo and clean-profile reopen in both editions. Complete the keyboard, screen-reader and bench walkthrough in §2.6 and check the fixed startup budget.
```

### Phase 8

```markdown
**Title:** Parts library 8/10 · Brakes and controls

Part of #309. Depends on Phase 6. Study §§2.6 and 6.

**Scope**

Disc and rim brakes, calipers, rotors, brake levers and combined controls, pads, adapters, mounts, cables and hoses.

Reuse the front and rear rotor and disc caliper slots. Add mounting standard, rotor thickness and diameter, pad reach, rim track and lever interface. Identify side and wheel in the picker and drawing.

**Acceptance**
- [ ] Change only the front rotor on a mixed build. Verify the rear binding remains unchanged. Test a rim brake against its rim track and a combined lever without losing the shifting fields.
- [ ] For every type, add a schema, required fields, units, datums, measuring guide, labelled schematic, picker, inspector and working project mapping. Update the coverage matrix.
- [ ] Create blank, copied and measured records and review an agent draft. Preserve visible provenance and test Community validation under CC0 1.0.
- [ ] Verify Studio, CLI and MCP proposal parity. Test apply, undo and clean-profile reopen in both editions. Complete the keyboard, screen-reader and bench walkthrough in §2.6 and check the fixed startup budget.
```

### Phase 9

```markdown
**Title:** Parts library 9/10 · Frame parts, shaped stock and fittings

Part of #309. Depends on Phase 4. Study §§2.6 and 6.

**Scope**

Frames, remaining straight members, head and seat tubes, BB shells, bent stays, oval, tapered and curved stock, dropouts, hangers, yokes, bridges, lugs, sleeves, gussets, bosses, ports, trunnions, pivots, shocks and linkage hardware.

Extend profile and assembly schemas where scalar mappings fall short. Preserve station order, stock orientation, side, local axes, joint references and independent left and right measurements.

**Acceptance**
- [ ] Reverse asymmetric stock and test paired stays, a square end and a short butt. Check signed phase, waste, trimming and revised A4/A3/Letter sheets and wraps against the cut list and §2.6.
- [ ] For every type, add a schema, required fields, units, datums, measuring guide, labelled schematic, picker, inspector and working project mapping. Update the coverage matrix.
- [ ] Create blank, copied and measured records and review an agent draft. Preserve visible provenance and test Community validation under CC0 1.0.
- [ ] Verify Studio, CLI and MCP proposal parity. Test apply, undo and clean-profile reopen in both editions. Complete the keyboard, screen-reader and bench walkthrough in §2.6 and check the fixed startup budget.
```

### Phase 10

```markdown
**Title:** Parts library 10/10 · Accessories and full coverage audit

Part of #309. Depends on Phases 5–9. Study §§2.6 and 6.

**Scope**

Racks and loads, fenders, bags, panniers, bottles and cages, pumps, fasteners, accessory bosses, cable guides, stops, ports and clips, batteries, power housings, lights and remaining equipment.

Map placement, attachment points, envelopes, load and mass separately. Reconcile all catalog kinds, stock types, preset families and project slots. Track aliases and assembly children explicitly. Implement every remaining part type here.

**Acceptance**
- [ ] Mount multiple accessories of one kind at distinct points. Move one and reopen offline. Verify placement and mass without double counting. Require a coverage table and a passing apply fixture per part type, with no unmapped parts.
- [ ] For every type, add a schema, required fields, units, datums, measuring guide, labelled schematic, picker, inspector and working project mapping. Update the coverage matrix.
- [ ] Create blank, copied and measured records and review an agent draft. Preserve visible provenance and test Community validation under CC0 1.0.
- [ ] Verify Studio, CLI and MCP proposal parity. Test apply, undo and clean-profile reopen in both editions. Complete the keyboard, screen-reader and bench walkthrough in §2.6 and check the fixed startup budget.
```
