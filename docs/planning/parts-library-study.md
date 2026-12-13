# User parts library and community contributions: study

Design study, no code. Base: `main` at `18174649` (13 December 2026).
Scope: the egui app (Online in the browser and native), the `bikecraft` CLI
and the MCP server. The old web Studio is being retired and gets nothing.

A separate UX expert reviews the authoring flow (section 2) before any
development starts, and again after it with a real-use walkthrough.

## Recommendation

1. **One record format everywhere.** A user part is a catalog record: the
   same schema v1 `Component` or `Tube` record and its `Source` records,
   wrapped in a small versioned envelope (`bikecraft.part`, version 1). A
   part moves into the shared catalog by copy and review, with no conversion.
2. **Local first, no accounts.**
   - Native: one JSON file per part in `Documents/BikeCraft/Parts`. The
     folder can be changed, so a synced folder gives multi-device use for
     free.
   - Online: browser storage, plus export and import of a bundle file.
   - No BikeCraft server.
3. **No shadowing.**
   - User parts live in their own namespace (`user:<id>`).
   - "Change a catalog part" means "copy it into My parts", which records
     where the copy came from.
   - A project keeps a full copy of every user part it uses, so it opens
     and solves the same way on any machine.
4. **First slice for frame builders: straight round tubes and forks.**
   - Create one from scratch, from a catalog copy, or from caliper
     measurements, with live validation.
   - Use it in the existing tube stock picker and the existing Fork panel.
   - Importing from a datasheet starts as an agent flow (CLI and MCP) that
     ends in a human review in the app. It is not a UI feature in the first
     slice.
5. **Contributions go through GitHub, not through BikeCraft.**
   - The app exports a contribution bundle and opens a prefilled GitHub
     issue form. This works from Online and native, with no tokens in the
     app.
   - Git users and agents can run `bikecraft parts submit`, which opens a
     pull request with the user's own `gh`.
   - A maintainer turns accepted issues into pull requests with
     `bikecraft parts intake`. The same checks run locally, and optionally
     in a free workflow on the public repository.
6. **Facts only, CC0.**
   - Contributed records hold numbers, identifiers, original notes and
     links, and are released under CC0 1.0.
   - No copied text, images, PDFs or CAD files.
   - Credit is opt-in and uses the GitHub handle only.
7. **Core first.** The rules that turn a catalog record into project fields
   live in the egui form today (`reference_snapshots`). They move into
   `bikecraft-core`, so egui, the CLI and MCP apply catalog parts and user
   parts the same way. This also closes a gap: today the CLI and MCP cannot
   apply a catalog record to a project.

## 0. Starting point at `18174649`

Facts checked in the code for this study. Line numbers refer to this commit.

| Area | Fact |
| --- | --- |
| Curated catalog | `src/bikecraft/data/catalog.json`, schema v1, contains 1,887 components in 22 kinds, 198 straight tubes, 29 bent stays and 776 sources. It is 3,164,091 B on disk and 101–106 KB Brotli q11. The counts in `docs/CATALOGO.md` (60 components) are stale. |
| Schema | `catalog_schema.py` (pydantic, strict: unknown fields are refused); its Rust twin is the validator in `crates/bikecraft-cli/src/catalog.rs:239`. |
| Schema limits for user parts | `Component.kind` is a closed list with no `saddle`, `rim`, `tire` or `pedals`. `Source.tube_supplier` allows only `generic`, `columbus`, `dedacciai` and `reynolds`, so a tube from any other maker cannot be written down today. A `Tube` has at most three wall zones (3 thicknesses, 5 lengths). |
| Provenance | Each record has `source_ids`, `field_sources` for each qualified field, `unofficial_values` with exact printed citations (only for `drivetrain.*` and `dimensions_mm.*`) and `conflicts`. An `official: false` source needs a publisher and an HTTPS URL. |
| Source precedence | `docs/specs/drivetrain-catalog.md` §Source precedence ranks sources: an official manufacturer document first, then SheldonBrown.com, then another named third party. An independent measurement is cited only for the configuration it identifies. |
| Reusable presets | `component_library.json` (`library_version: 1`) has 44 families and 122 presets. Each value carries evidence (`assumed`, `declared`, `measured` or `imported`). These are generic study envelopes made of generator parameters, not records of real parts. |
| egui personal presets | The **Parts library** window (`forms/componenti.rs:2187`) already stores personal presets. Native writes them to `<data dir>/BikeCraft/component-library.json` (`:2015`). Online writes them to `localStorage` under `bikecraft:component-library:v1` (`:2071`). Import and export go through a JSON text field, with no file dialog. |
| egui catalog picking | The **From catalog** window (`componenti.rs:1771`) offers 13 slots: fork, headset, stem, handlebar, seatpost, hub ×2, rotor ×2, caliper ×2, crankset, cassette. `reference_snapshots` (`:1574`) maps record dimensions to project fields. The core applies the result with `component.catalog_apply` and stores a `catalog_version: 1` snapshot in `component_presets[slot]`. The inspector shows matching or modified, with a Restore button. Sources appear only in the From catalog window. |
| Tubes in egui | `forms/tubi.rs:138`: a supplier and code picker, for the top tube and down tube only. The project stores `{code, trim_start, reverse}`. The workshop stock list (`bikecraft.stock.v1`) is separate: it holds free-text specs with lengths and quantities. |
| Online loading | The startup budget is 4,300,000 B Brotli and covers **only** `bikecraft_bg.wasm.br` (`tools/check-startup-size.sh`). `catalog.json` is a separate fingerprinted file fetched at startup. Embedded in the module: `component_library.json` (~7 KB Brotli). The last recorded module size was 4,272,457 B (README, 2026-12-11), about 27 KB under the budget. |
| Browser storage | Online uses `localStorage` only; there is no IndexedDB. The project archive alone may use up to 4 MB, so little room is left for anything else. |
| Native packaging | macOS only for now: an unsigned `.app` with bundle id `com.bikecraft.app`. No `dirs` or `directories` crate; paths are hand-rolled. File dialogs use `rfd`. |
| CLI and MCP | The Rust `bikecraft` binary (`crates/bikecraft-cli`, clap + rmcp) has 84 tools, including `catalog_search` and the `component_*` preset tools. The Python CLI and MCP still have `catalog_validate`, `catalog_source_verify` and `component_asset_verify`. The Python edition retires with Self-hosted (Q81), so new commands should be Rust only. |
| Repository | Public (checked with `gh` on 2026-12-13). Actions workflows are manual-only by the owner's choice; the comment in `web.yml` still calls the repository private. There are no issue templates, and the PR template is about Studio UX. `NOTICE` already describes the catalog as factual data and gives a correction and removal path. |

## 1. Local user library

### 1.1 Where it lives

**Native app.**

- The default folder is `<Documents>/BikeCraft/Parts/`:
  - macOS: `~/Documents`
  - Windows: the Documents known folder, which may be on OneDrive
  - Linux: the XDG documents directory
- Use the small `dirs` crate for the Documents path; hand-rolling it is
  wrong on Windows and Linux. Without a Documents folder, fall back to the
  app data folder.
- There is one file per part: `<id>.bcpart.json`. This means:
  - People can see the files and back them up.
  - One part can be e-mailed, attached or committed as it is.
  - A sync service or a shared folder gives multiple devices or a whole
    workshop the same library, with no BikeCraft server.
  - A broken file breaks one part, not the library.
- The app creates the folder on the **first save**, not at launch. macOS
  shows a one-time prompt the first time an app opens `~/Documents`, and it
  should appear while the user is saving a part.
- The folder can be changed in Settings → Work → Catalogs → *My parts
  folder*, which also has an "Open folder" button.
- The library is read again when the window gains focus, and with a Refresh
  button. A file watcher is not needed.
- Writes reuse the lock, temp-file and rename pattern that the preset
  library already uses (`componenti.rs:2042`).
- Delete asks once, moves the file to `Parts/.deleted/` and offers Undo in
  the toast.

**Online.**

- `localStorage` key `bikecraft:parts:v1`, written through the app's
  `store` abstraction. The current personal library calls `localStorage`
  directly; the new store should not.
- A frame builder's tubes and forks are tens of parts at about 1.5 KB each,
  which fits easily. Total `localStorage` is about 5 MB per origin, shared
  with the archive (up to 4 MB), so My parts is capped at 1 MB, about 500
  parts.
  - The library header shows how much of the cap is used.
  - Saving past the cap is refused, with a message that offers an export.
  - IndexedDB is added only if people hit the cap, because it is new code
    and a new privacy entry.
- **Export** downloads `my-parts.bcparts.json` through the existing Blob
  download path. **Import** uses the existing file input. Drag and drop is
  not in the first slice; the app has none today.
- The header shows "Last exported: never / <date>". After 10 changes that
  have not been exported, a reminder suggests an export, because clearing
  browser data deletes the library.
- The privacy page and `tests/test_privacy_bundle.py` list the new key.

**CLI and MCP.**

- They use the same folder as the native app, overridden by `--parts-dir`
  or `BIKECRAFT_PARTS_DIR`.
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
    "source_ids": ["m-2026-12-13"],
    "dimensions_mm": {"axle_to_crown": 395.0, "offset": 45.0, "steerer_upper": 25.4},
    "field_sources": {
      "dimensions_mm.axle_to_crown": ["m-2026-12-13"],
      "dimensions_mm.offset": ["m-2026-12-13"],
      "dimensions_mm.steerer_upper": ["m-2026-12-13"]
    },
    "printed": {"dimensions_mm.steerer_upper": "1 in"}
  },
  "sources": [{
    "id": "m-2026-12-13",
    "kind": "measurement",
    "title": "Own measurement",
    "reviewed_on": "2026-12-13",
    "measurement": {
      "instrument": "Digital calipers and steel rule",
      "resolution_mm": 0.5,
      "uncertainty_mm": 1.0,
      "method": "Fork on a surface plate; axle-to-crown along the steerer axis to the crown race seat"
    }
  }],
  "private_notes": "Bought used; on the green tourer"
}
```

Tube from a maker's datasheet (`"type": "tube"`). The record is a schema v1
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
    "transition_model": "linear_assumption"
  },
  "sources": [{"id": "acme-2025", "kind": "document", "title": "Acme tubing catalogue 2025",
    "url": "https://example.com/acme-2025.pdf", "page_numbering": "PDF page 4",
    "reviewed_on": "2026-12-13", "official": true, "tube_supplier": "Acme"}]
}
```

Envelope rules:

- **`format_version`** is an integer. A file with a higher version is
  refused with "made by a newer BikeCraft". Migrations only go forward.
- **`record`** validates with the catalog schema, so moving it into the
  catalog is a copy. The app fills the legacy `geometry_status` itself; the
  user never sees it.
- **`sources`** sit inside the file, so each part stands on its own. Source
  ids only need to be unique within the file.
- **`status`** is `draft` or `ready`. A draft is saved but cannot be picked
  for a project. This is how an agent hands a part to a human (§5.4).
- **`revision`** goes up by one on every save. The **digest** is SHA-256 of
  the canonical JSON of `record` and `sources`, computed rather than stored.
- **`licence`** is `private` (the default) or `CC0-1.0`, which is set only
  in the contribution dialog (§3).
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
| Later: `kind` values `saddle`, `rim` and `tire` | Only when their project mapping exists (Phase 5). |
| Rule: a catalog id or code never contains `:` | Keeps the `user:` prefix unambiguous. No current id has one; 21 tube codes contain `/`, which is why `/` is not used as the separator. |

### 1.3 Validation profiles

One validator in `bikecraft-core` with three profiles, used by the app, the
CLI, MCP and maintainers alike.

| Profile | Used for | Rules |
| --- | --- | --- |
| `draft` | Half-filled parts, drafts from agents | JSON types and units only. Every problem is listed, and nothing blocks saving. |
| `local` (`ready`) | Parts that can be used in projects | Catalog schema v1. The minimum fields for the kind (§2.4). Physical checks: positive values, wall below the radius, zone lengths adding up to the stock length, angles in range. Every value has a source, and a `design` source is allowed. Plausibility ranges give warnings, never errors, so unusual bikes still work. |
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
   - A user id is a slug of brand, name and variant plus a 4-character
     random suffix, for example `own-lugged-steel-fork-395-45-k7q2`.
   - Ids are checked against the catalog when a part is created or
     imported, and never change after that.
   - The suffix keeps ids apart when two users exchange parts.
3. **No overrides.** To change a catalog part, use *Copy to My parts*. The
   copy gets a new id and `derived_from`.
   - The two show side by side; the copy reads "My copy of …".
   - Any field the user changes loses the maker's citation and takes the
     user's measurement or design source. A changed value never keeps the
     original citation.
   - Shadowing by id would make a project mean different things on
     different machines.
4. **Merged lists.**
   - Pickers show catalog and user parts together, with a *Mine* badge and
     a filter (All · Catalog · Mine).
   - The tube picker adds "My tubes" as a supplier group.
   - Drafts never appear in pickers.
5. **Projects carry what they use.**
   - A new document map, `parts_used`, maps each `user:<id>` to the full
     envelope at the revision applied.
   - Bindings and tube assignments point to it. A tube used for both the
     top and down tube is stored once.
   - Bindings record `{origin: "user", id, revision, digest}` next to the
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
   - Same id, same digest: "already in My parts", skipped.
   - Same id, different digest: the two revisions appear side by side with
     **Keep mine**, **Use imported** or **Keep both**. Keep both gives the
     imported part a new id with `derived_from` pointing to the original.
   - Invalid parts are listed with their errors, and the button reads
     "Import N valid parts". The CLI imports all or nothing by default, with
     `--skip-invalid` to change that.
8. **After a contribution ships.**
   - The community record stores the digest of what was submitted
     (`submitted_digest`). The app matches local parts by that digest and
     marks them "In the community catalog since <release>", with no manual
     step.
   - The user may delete their copy. Projects keep their snapshots, and
     the inspector offers "Switch to the catalog record" but never switches
     by itself.

### 1.5 The existing Parts library presets

The 44-family preset library (`library_version: 1`) holds generic study
envelopes. Users extract them from the mounted part, and each value has an
evidence basis. It is about *shapes the app draws*. User parts are about
*facts on real parts*. Keep both, without migrating either:

- The real-part flow (catalog plus My parts) lives in the **From catalog**
  window and the pickers.
- The preset flow stays in **Parts library** for generic shapes and
  accessories that have no catalog kind (fenders, racks, bags, bosses and
  similar).
- Names are for the UX expert. A suggestion: "From catalog" becomes
  **Parts**, and "Parts library" becomes **Saved shapes**. Two windows both
  called "library" would confuse people.
- Later, if needed: "Save as my part" on a configured fork or stem could
  create a user part with `design` sources from the project values.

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
| Blank | An empty form for the kind. Sources start empty, and the first value typed asks which source it comes from: *Document*, *My measurement* or *My design value*. |
| Copy of a catalog part | All fields and sources are filled in, with `derived_from` set. Every edited field switches to a source the user picks; untouched fields keep the maker's citation. |
| Measured | A measurement source is created first (date, instrument, resolution, method). The form shows a small measuring guide for each field and marks the fields that cannot be measured without cutting (internal tube butting). |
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
   - Common nominal sizes appear as chips. For example, 1 1/8 in nominal
     is stored as 28.6 mm, as in the catalog.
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
   - **Save** stores a draft when the part is incomplete and a ready part
     otherwise.
   - **Save and use** applies the part to the slot the form was opened
     from.
   - Errors block *ready*, warnings never do.

### 2.4 Minimum fields for each kind

"Required" here means what the kind needs to be usable in a project today.
That is the existing mapping in `reference_snapshots` and the tube picker.

| Kind | Required for *ready* | Applied to the project (existing mapping) | Optional facts |
| --- | --- | --- | --- |
| Straight round tube | Maker (free text), series, code or label, OD, stock length, wall profile: plain (one wall) or butted (three walls, five zone lengths adding up to the stock length), and which end is zone 1 | Top tube and down tube stock: cut list, miters, butt positions, mass | Material, mass of the stock length, notes |
| Fork | Brand, name, `axle_to_crown`, `offset`, `steerer_upper` | `fork_length`, `fork_offset`, `steerer_diameter_mm`; `fork_hub_old_mm` and `fork_axle_diameter_mm` when given | `crown_race_seat`, `uncut_steerer`, `hub_spacing`, `axle_diameter`, tyre clearance, steerer standard, brake mount, mass |
| Headset (Phase 5) | `upper_stack_height`, `lower_stack_height` | Upper and lower stack | SHIS codes, mass |
| Stem (Phase 5) | `length`, rise or included angle, `clamp_diameter`, `steerer_upper` | `stem_*` fields | `clamp_height`, mass |
| Drop handlebar (Phase 5) | `clamp_diameter`, `reach`, `drop`, `width_at_initial_bend` | `drop_*` and the clamp | Flare, widths outside-to-outside and at the tails, mass |
| Seatpost (Phase 5) | `diameter`, `setback` | `post_*` | `minimum_insertion`, stock length |
| Hub (Phase 5) | `hub_spacing`, `axle_diameter` | `hub_old_mm`, `axle_diameter_mm` | Flange and spoke dimensions, rotor mount |
| Rotor (Phase 5) | `rotor_diameter`, `rotor_thickness` | `rotor_*` | Mount |
| Crankset (Phase 5) | Crank length or lengths, `chainline`, `q_factor`, `spindle_diameter`, chainring combination | `crank_*`, chainring teeth | BCD or mount, mass |
| Cassette (Phase 5) | Sprocket sequence, speeds, freehub | `cassette_teeth` | Chain, mass |
| Saddle, rim, tyre (Phase 5, new kinds) | Only once their mapping exists | The existing `saddle`, `rim` and `tire` preset fields | — |

For each kind, the field list, units, datums, plausibility ranges, measuring
hints and project mapping are **one data table in the core**. The form,
`bikecraft parts kinds` and MCP `parts_kinds` read the same table. Adding a
kind means adding a table row, a schematic and tests, with no new form code.

Measuring tubes: OD, length and the walls at the cut ends can be measured.
The internal butt profile cannot, unless the tube is sectioned. The form
offers *Butting: from the maker's document* or *Unknown: model it as plain
at the measured end wall*.

- *Unknown* is saved as a `design` value, so it is local only, and the
  inspector shows it.
- A contributed tube needs a document for its butt profile.

### 2.5 The first slice and why

**Straight round tubes and forks**, with the blank, copy and measured routes,
export and import, and use in the existing tube stock picker and Fork panel.

- **Tubes** are what a builder holds and BikeCraft computes with: cut list,
  miters, butt positions and mass. The catalog covers three makers plus
  generic sizes; anything else (another maker, old stock, a local supplier)
  cannot be expressed today, because `tube_supplier` is a closed list.
- **Forks** set the front end: axle-to-crown and offset drive head angle,
  trail and stack. Builders often design a frame around a fork they already
  have. The catalog has 5 forks.
- Both need 3–5 numbers, both can be measured with calipers and a rule, and
  both already have a picker and a mapping. The slice therefore tests the
  format, the store, the form, project portability and validation on the
  smallest surface.
- Not in the slice: other kinds, contributions, a datasheet UI, bent stays,
  and oval, tapered or bent tubes. The tube picker stays limited to the top
  and down tubes, as today.

### 2.6 Questions for the UX expert

1. One window that merges catalog and user parts, or a separate *My parts*
   tab? And the naming of the two windows (§1.5).
2. Should the source chip on each value be visible by default, or only
   after choosing "Show sources"?
3. In the measured route, how much measuring guide fits next to the
   schematic, and where does the uncertainty field go?
4. Save as draft versus Save: is one button that adapts to the part's state
   clearer than two buttons?
5. How the agent-draft review should look (§5.4): confirm field by field,
   or one confirmation for all with the unconfirmed fields highlighted.
6. Wording of the Online "parts live in this browser, export a copy"
   notice and the export reminder.

## 3. Community contribution

### 3.1 The contribution bundle

*Share with the community* is offered on a ready part that passes the
`contribution` profile. It builds a `bikecraft.parts-bundle` with:

- `purpose: "contribution"`, `bikecraft_version`, and `catalog_digest` (the
  catalog the user saw, so duplicates can be checked).
- The parts, with `licence: "CC0-1.0"`. Private notes, file paths and local
  timestamps are stripped.
- `credit`: a GitHub handle or `null`, chosen by the user.
- `declaration: {text_version, accepted_on}`.

At most 20 parts per bundle; each part is about 2 KB.

The dialog shows the exact JSON that will be published before anything
leaves the device.

### 3.2 Routes

| Route | Who it suits | What it needs | Verdict |
| --- | --- | --- | --- |
| **A. GitHub issue form**, prefilled from the app | Anyone with a GitHub account, Online and native | A browser | **Default** |
| **B. `bikecraft parts submit`**, which opens a pull request with the user's own `gh` | Git users, agents | `gh` installed and signed in | **Second route** |
| C. Sign in to GitHub inside the app, then fork and open a PR | Everyone | An OAuth app and token storage. Online also needs a proxy Worker, because GitHub's token endpoints do not allow browser calls. | Do not build |
| D. BikeCraft's own web form and backend that files issues with a bot token | People without GitHub | A server, a secret, spam handling and a privacy policy change | Do not build now |
| E. Send the bundle by e-mail | Anyone | Inbox triage, personal data in mailboxes | No |

**Route A in detail.**

- Add `.github/ISSUE_TEMPLATE/part-contribution.yml` with these fields:
  - kind (dropdown)
  - one-line summary
  - `bundle` (textarea, `render: json`)
  - four required checkboxes: "values come from the cited official
    document or my own measurement"; "no copied text, images, PDFs or CAD";
    "I release this contribution under CC0 1.0"; "I understand the issue,
    the data and my GitHub handle are public and stay in the project's
    history"
  - optional notes
- The template applies the labels `area:catalog` and `contribution:part`.
- The app opens
  `https://github.com/SebastianMalara/BikeCraft/issues/new?template=part-contribution.yml&title=…&bundle=…`.
  GitHub fills issue form fields from query parameters named after the
  field id.
  - If the URL would pass about 6,000 characters, the app copies the bundle
    to the clipboard and opens the form with a "paste here" hint.
  - The native app opens the system browser; Online opens a new tab.
  - BikeCraft never holds a GitHub token.

**Route B in detail.** `bikecraft parts submit <ref>... [--dry-run]`:

1. Validates with the `contribution` profile and builds the bundle.
2. Checks `gh auth status`.
3. Forks once with `gh repo fork --clone=false`.
4. Creates a branch from upstream `main` and writes the files with the
   GitHub contents API (`gh api`). This avoids cloning a large repository.
5. Opens the PR with `gh pr create`, using a generated body and checklist.

`--dry-run` prints the files and the PR body instead. The MCP tool only
*prepares* a submission (§5.2); pushing stays a human step.

**Issue to pull request (maintainer).** `bikecraft parts intake <issue>`:

1. Reads the issue with the maintainer's `gh`, takes the JSON block and
   runs the contribution checks.
2. Writes the records under `catalog/community/` on a branch.
3. Opens a PR "Add <part> (from #N)" with `Closes #N`.
4. Credits the contributor with a `Co-authored-by` trailer that uses their
   GitHub noreply address, only if they asked for credit.

A maintainer can also hand this command to an agent.

### 3.3 Where contributions live and how they ship

- **One file per record**:
  `catalog/community/<kind>/<catalog-id>.json`, holding the record, its
  sources, `submitted_digest`, credit and licence. Contributions never edit
  the 3.16 MB `catalog.json`. Pull requests then do not conflict, and each
  diff is one small file.
- **A separate runtime layer.**
  `bikecraft catalog build` folds `catalog/community/**` into
  `catalog-community.json`. It uses the same schema, keeps ids unique
  across both layers, and refuses collisions. The layer has these benefits:
  - It is one file under one licence (CC0).
  - It shows a *Community* badge in pickers and search.
  - Online loads it lazily, when a picker or search opens, and it gets its
    own size line.
  - It can be switched off or rolled back without touching the curated
    catalog.
  - A record can graduate into the curated catalog when a maintainer
    re-verifies it.
- **Measured values in the shared catalog** use the existing model.
  - The active field cites the measurement source through `unofficial_values`
    (`note_only: false`, printed "395 ± 1 mm"). At intake, the source becomes
    `official: false` with the issue URL and the contributor's handle (or
    "BikeCraft community contributor") as publisher.
  - When an official document later gives the same field, the official
    value becomes active and the measurement becomes a `note_only`
    reference. This is the existing precedence rule.
  - Community tubes need a maker's document, because the butt profile
    cannot be measured.
- **Cadence.** Community records ship with app releases, because the
  catalog is bundled. There are no live updates outside a release: Online
  stays static and usable offline, and every release keeps its own
  verification.
  - Batch the merges per minor release, or monthly if contributions
    arrive faster.
  - The release notes list the parts added.
- **Online size.**
  - The data never counts toward the 4.3 MB module budget. Only the UI code
    does.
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
   - SheldonBrown.com is preferred among published non-official sources.
   - Retail pages are marked as such.
3. **Spot check.** Re-read the fields that drive geometry against the
   source: for a fork, axle-to-crown, offset and steerer; for a tube, OD,
   walls and zones.
   - For measured parts, compare with similar records.
   - If in doubt, ask in the issue for a photo of the measuring setup. The
     photo stays in the issue and is never committed.
4. **Content.**
   - No copied text, logos, images, PDFs or CAD.
   - Notes are short, original and in English.
   - No prices, availability or shop links: the catalog already excludes
     them.
   - No personal data beyond the optional handle.
5. **Licence.**
   - The CC0 box is ticked.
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
(intake) and an optional workflow. It checks:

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

**CI.**

- The repository is public, so GitHub-hosted Actions on standard runners
  cost nothing. The "no budget" note in `web.yml` dates from when the
  repository was private.
- A small workflow with two triggers would be enough:
  - On `pull_request` for `catalog/community/**`: run `parts check` with a
    read-only token and no secrets. Never use `pull_request_target`.
  - On new `contribution:part` issues: comment the result.
- Whether to enable it is the owner's decision (§7). Without it,
  `parts intake` runs the same checks locally.

### 3.6 Credit

- Credit is opt-in. The GitHub handle goes in the community record
  (`credit`) and appears in the part details as "Contributed by @handle".
- The `Co-authored-by` trailer on the intake commit makes the contribution
  show on GitHub.
- The release notes say "Parts added in this release", with handles.
- There is no real name, e-mail address or avatar in the shipped data.

## 4. Legal and data

This section describes risk and how to reduce it. It is not legal advice.
Before intake opens to the public, a lawyer should review the declaration
text and the licence choice for the EU market.

### 4.1 Facts and documents

- **Copyright protects expression, not facts.** Dimensions, tooth counts,
  standards and part numbers are facts. Datasheet text, drawings, photos,
  page layouts, PDFs and CAD files are expression.
  - Records stay numbers, identifiers, short original notes and links.
  - This is already the catalog practice (`NOTICE`, `vendor-components.md`
    §Ingresso dei dati e redistribuzione).
- **EU database right** (Directive 96/9/EC, art. 7). The maker of a
  database who invested substantially in *obtaining, verifying or
  presenting* its contents can stop extraction of a substantial part. It
  also covers repeated, systematic extraction of small parts.
  - The Court of Justice held that investment in *creating* the data does
    not count (C‑203/02, *British Horseracing Board v William Hill*,
    2004). A maker's own specification table is largely data the maker
    created, which weakens such a claim.
  - That is a mitigating factor, not a conclusion.
  - Practical rules: contributions are scoped to parts people use; bulk
    transcriptions get a rights check (§3.4); the removal path in `NOTICE`
    stays.
  - The same question applies to the curated catalog's full-table
    transcriptions, for example 99 Reynolds rows. The owner may want it in
    the same legal review.
- **Trademarks.** Brand and model names are used descriptively, with no
  logos. `NOTICE` already states there is no affiliation.

### 4.2 Licence for contributed data

| Option | For | Against |
| --- | --- | --- |
| **CC0 1.0 (recommended)** | Waives copyright and, where possible, the database right. No attribution chain inside the app, the BOM CSV or exports. Compatible with the MIT/Apache code and with any reuse. | Credit is voluntary (§3.6 gives it anyway). |
| CC BY 4.0 | Requires credit, and covers the database right explicitly | Every redistribution must carry attribution, including exports and derived catalogs. This is a lasting burden for small facts. |
| ODbL | Keeps derived databases open | Share-alike conflicts with the project's permissive licensing |

The curated catalog has no data licence stated today; `NOTICE` describes it
as facts and the code is MIT or Apache-2.0. Deciding both together avoids
two rules for one picker.

### 4.3 Contributor declaration

The declaration is the four boxes in the issue form, repeated in the PR
template for route B and versioned with `text_version`. It is lighter than a
DCO sign-off, and it holds the same intent for data:

- the values come from the cited source or the contributor's own
  measurement;
- nothing was copied: no text, images or files;
- the contribution is released under CC0 1.0;
- the issue, the data and the handle are public, and the project's history
  is permanent.

### 4.4 Personal data

- **What can be personal:** the GitHub handle, a name in free text, the
  e-mail address in commit metadata, and photos with location data.
- **Rules:**
  - Credit is opt-in and uses the handle only.
  - The app strips private notes and paths from bundles.
  - The checks refuse e-mail addresses and phone numbers in public text.
  - No photos are committed.
  - Intake commits use the contributor's GitHub noreply address, never a
    real e-mail.
- **Erasure:** on request, the credit is removed from the shipped data and
  the record stays. Git history keeps old commits, and the declaration
  says so up front.
- **Online:** nothing leaves the browser unless the user exports or clicks
  *Share with the community*. That click opens GitHub with the bundle in
  the URL or the clipboard. The privacy page gains one paragraph on this,
  plus the new storage key.

## 5. CLI and MCP

The logic lives in Rust:

- **`bikecraft-core`:** the envelope, the validator and its three profiles,
  the table of kinds, the record-to-project mapping, and `part.apply`.
- **`bikecraft-host`:** the library store (with no file-system assumption,
  as the Rust plan asks), bundles, import and export.

The egui app (native and WASM) and the `bikecraft` binary call the same
functions. No new Python code: the Python CLI and MCP retire with
Self-hosted.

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
| `parts_submit_prepare` | `refs`, `credit?` | `{bundle, issue_url?, issue_body, pr_files, pr_body, commands}` | No: never contacts GitHub |
| `part_apply` | `document`, `ref` (`user:` or `catalog:`), `slot` | `{document, changes, warnings}`: a proposal, like `component_preset_apply` | No |

On purpose, MCP has no `confirm`, `delete` or `submit`. An agent can prepare
everything, but a person marks a part ready, deletes it or publishes it.
`part_apply` also closes today's gap: the CLI and MCP cannot apply a catalog
record to a project.

### 5.3 JSON contracts

- **Envelope:** §1.2. Its JSON Schema comes from
  `bikecraft parts kinds --json-schema`.
- **Bundle:** `{format: "bikecraft.parts-bundle", format_version: 1,
  purpose, bikecraft_version, catalog_digest, credit?, declaration?, parts:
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
5. `parts_draft_create`. The part is now in My parts as a **draft**.
6. The person reviews in the app (Drafts → Review) or with
   `bikecraft parts show` and `parts confirm`.
   - Each value sits next to its printed text and a link to its page.
   - Values without a source are highlighted.
   - Only the person turns the part into *ready*.
7. Optionally, the person shares it with `parts_submit_prepare`, then the
   app's *Share with the community* or `bikecraft parts submit`.

A golden test covers this flow with an invented fixture datasheet and part
(no real maker), from draft to confirmed, in both the CLI and MCP.

## 6. Plan

Sizes follow the Rust plan's convention: **S** ≤ 1 week, **M** 2–4 weeks,
**L** 1–3 months, with agent-assisted work.

| Phase | Content | Size | Depends on | Exit check |
| --- | --- | --- | --- | --- |
| **Before Phase 1** | Owner decisions (§7). UX expert review of §2. | — | — | Decisions recorded on the umbrella issue |
| **1. Core: format, validation, mapping** | The `bikecraft.part` envelope and bundle v1 with their JSON Schema. Validator profiles in `bikecraft-core`: catalog validation moves from `bikecraft-cli/src/catalog.rs` into the core. The table of kinds. The additive schema changes (§1.2). `reference_snapshots` moves from egui into the core (`part.snapshot`), and egui calls it. `parts_used` in documents, `origin` on bindings, `user:` tube codes resolved in the core. | M | — | Golden tests: user parts and catalog parts give identical projects. Old projects open unchanged. Catalog validation passes in Rust. The startup wasm grows by less than 15 KB Brotli (the validator moves into the module). |
| **2. My parts in egui (first slice)** | The store: native folder, Online `localStorage` with a cap. A My parts view. The New part form for tubes and forks (blank, copy, measured), with a schematic, inch entry, source chips and live validation. Merged pickers with the *Mine* badge. Inspector states: newer revision, missing part, Add. File export and import. The privacy page entry. | M | 1, UX review | UX expert real-use walkthrough. Native and Online smoke: create, apply, save, reopen in a clean profile on another machine, same geometry. Module size within budget (§6.2). |
| **3. CLI and MCP** | The `parts` commands and tools in §5, drafts and confirm, `part_apply`, the agent golden test, and docs in `docs/MCP.md`. | S–M | 1; can run alongside 2 | The CLI and MCP give identical results. The golden test passes. |
| **4. Community intake** | The issue form, the contribution profile and `parts check`, `parts submit`, `parts intake`, the `catalog/community/` layer with `catalog build` and its Online size line, the *Community* badge, credit, `CONTRIBUTING-PARTS.md` with the review checklist, and the declaration text. Optional: the public-repo workflow. | M | 1–3, owner's legal decisions | Dry run from start to finish: a contributor on Online, then an issue, intake, PR, checks, merge and a release build. The part shows the Community badge, and the contributor's local copy reads "In the community catalog". |
| **5. More kinds** | Headset, stem, drop handlebar, seatpost, hub, rotor, crankset and cassette, which already have mappings. Then the new kinds saddle, rim and tyre, which need schema and mapping. Then BB shell and dropout, which need project fields. Each kind is one table row, a schematic, a measuring guide and tests. | M overall; S per kind | 1–2 | Each kind applies in the app, CLI and MCP; walkthrough per group |

### 6.1 Dependencies

- U3 has already ported From catalog and Parts library to egui, so Phase 2
  extends existing windows rather than waiting.
- Phase 1 must land before the Python reference retires (Rust phase 7). The
  Python schema does not need to change: the new fields appear only in user
  parts and the community layer, which Rust validates.
- If the repository moves to another owner (deferred after 1.6), the issue
  form URL in the app must follow. GitHub redirects old URLs, but the app
  should read the URL from one constant.

### 6.2 Risks

| Risk | Mitigation |
| --- | --- |
| **Module budget**: about 27 KB left at the last measurement. The form, store and validator could add 25–50 KB Brotli. | Measure in Phase 1. Reuse core code. Keep schematics as vector drawings with no images. If still over, the owner decides: raise the budget again or move something out of the module. |
| Wrong measured values spread to others | Visible provenance and badges, official values first, review, uncertainty kept with the value |
| Maintainer load | One file per record, the `intake` command, reason codes, merges batched per release |
| Legal exposure (copyright, database right) | Facts only, CC0 declaration, bulk-transcription check, the existing removal path, lawyer review before intake opens |
| Online data lost when the browser is cleared | The cap and meter, the export reminder, "Last exported" |
| A project depends on a part that is not on this machine | `parts_used` snapshots in the document |
| Schema drift between Rust and Python while both exist | New fields only in Rust-validated files; one validator in the core |
| Spam on a public issue form | A template with required boxes and labels, GitHub moderation, no server |
| Scope creep: kinds, CAD files, photos, ratings | The "do not build" list below |

### 6.3 What to cut first if time is short

1. Phase 5's new kinds (saddle, rim, tyre); keep only kinds that already
   have mappings.
2. `parts intake` automation: a maintainer with an agent can do it by hand
   for the first contributions.
3. Route B (`parts submit`): the issue form is enough.
4. *Keep both* on import: Keep mine or Use imported only.
5. Drawn measuring guides: plain text hints first.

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

## 7. Open questions for the owner

1. **Licence:** CC0 1.0 for community records (recommended) or CC BY 4.0?
   And should the curated catalog get a stated data licence at the same
   time?
2. **Layer:** a separate `catalog-community.json` with a *Community* badge
   (recommended), or community records merged into `catalog.json`?
3. **Measured values:** may the shared catalog accept a contributor's
   measurements (as non-official values for an identified variant), or
   only values from official documents?
4. **Routes and CI:** issue form plus maintainer intake (recommended), and
   also the `gh` PR route? Enable a small free workflow on the public
   repository for contribution checks, or keep checks local?
5. **Credit:** may intake commits carry a `Co-authored-by` trailer with the
   contributor's GitHub noreply address? This is different from the rule
   against agent co-author lines.
6. **First slice:** tubes and forks (recommended), or another pair?
7. **Module budget:** if Phase 1–2 pushes the startup wasm over 4.3 MB,
   raise the budget again or offset it elsewhere?

## 8. Issue bodies (ready to paste)

### Umbrella

```markdown
**Title:** User parts library and community contributions

Users can build their own library of real parts (tubes, forks, then stems, handlebars, cranks, wheels, saddles and drivetrain parts) and, if they choose, share parts as community catalog data. Everything is reachable from the egui app (Online and native), the `bikecraft` CLI and MCP, so an agent can import a datasheet with a human confirming the result.

Design: `docs/planning/parts-library-study.md`.

**Principles**
- A user part is a catalog schema v1 record and its sources, in a versioned `bikecraft.part` envelope. Moving it into the catalog is a copy.
- Local first: native files in `Documents/BikeCraft/Parts`, Online browser storage with file export and import. No accounts, no server.
- User parts never override catalog ids (`user:<id>`). Projects carry a copy of every user part they use.
- Contributions go through GitHub (issue form, or a PR with the user's own `gh`). The app never holds tokens.
- Facts only, under CC0 1.0. No copied text, images, PDFs or CAD.

**Decisions before Phase 1** (study §7)
- [ ] Licence for community records (and for the curated catalog)
- [ ] Separate community layer or merged into catalog.json
- [ ] Accept contributors' measured values or only official documents
- [ ] Routes (issue form, `gh` PR) and an optional free CI workflow on the public repository
- [ ] `Co-authored-by` credit for contributors
- [ ] First slice: tubes and forks
- [ ] What to do if the startup wasm goes over 4.3 MB
- [ ] UX expert review of the authoring flow (study §2)

**Phases**
- [ ] Phase 1: core format, validation and mapping (#…)
- [ ] Phase 2: My parts in egui, first slice: tubes and forks (#…)
- [ ] Phase 3: CLI and MCP (#…)
- [ ] Phase 4: community intake (#…)
- [ ] Phase 5: more kinds (#…)

**Out of scope:** accounts or a parts server, signing in to GitHub in the app, live catalog updates, overriding catalog ids, images or CAD in contributions, in-app PDF or AI extraction, compatibility verdicts, the old web Studio.
```

### Phase 1

```markdown
**Title:** Parts library 1/5: core format, validation and record-to-project mapping

Part of #… (umbrella). Study: `docs/planning/parts-library-study.md` §1–§2.4, §5.

**Scope**
- `bikecraft.part` and `bikecraft.parts-bundle` v1 envelopes, and their JSON Schema (`bikecraft-core`).
- One validator in the core with the profiles `draft`, `local` and `contribution`. Catalog validation moves from `crates/bikecraft-cli/src/catalog.rs` into the core; the CLI keeps calling it. Errors carry a stable `code`, a JSON pointer `path`, a `message` and a `fix`.
- Additive schema changes: `Source.kind` (`document`, `measurement`, `design`) with a measurement block; `tube_supplier` as free text; `printed` on components and tubes; catalog ids must not contain `:`.
- A table of kinds in the core: fields, units, datums, required and optional fields, plausibility ranges, measuring hints, project mapping. It starts with tube and fork, plus the existing 13 catalog slots.
- Move `reference_snapshots` from `apps/bikecraft-egui/app/src/forms/componenti.rs` into the core (`part.snapshot`), and make egui call it.
- Documents get `parts_used` (`user:<id>` mapped to the envelope); bindings get `origin`, `revision` and `digest`; the core resolves `user:` tube codes from `parts_used`.
- Digest: SHA-256 of the canonical `record` and `sources`.

**Acceptance**
- [ ] A user fork and a catalog fork with the same values produce identical project geometry.
- [ ] A project using a user tube for the top and down tube gives the same cut list, miters and mass after `parts_used` is the only copy (no library present).
- [ ] Projects saved before the change open unchanged (golden fixtures).
- [ ] Catalog validation passes in Rust on the current `catalog.json`, and the current invalid-catalog cases are refused.
- [ ] Startup wasm growth is measured and recorded; target under 15 KB Brotli.
- [ ] `cargo test --workspace`, clippy and the web build pass.
```

### Phase 2

```markdown
**Title:** Parts library 2/5: My parts in egui, first slice (tubes and forks)

Part of #… (umbrella). Depends on Phase 1 and the UX expert review. Study §1.1, §1.4, §2.

**Scope**
- Store: native `Documents/BikeCraft/Parts/<id>.bcpart.json` (created on the first save; the folder can be changed in Settings; lock, temp and rename writes; delete goes to `.deleted/` with Undo). Online: `localStorage` `bikecraft:parts:v1` through `app.store`, a 1 MB cap with a usage meter, "Last exported" and an export reminder.
- A My parts view (list, filter, drafts) and merged pickers with a *Mine* badge. The tube picker gets a "My tubes" supplier group.
- The New part form for **tube** and **fork**: blank, copy of a catalog part (`derived_from`; edited fields lose the maker's citation) or measured (measurement source first, measuring hints, unknown butting as a local design value). Labelled schematic next to the fields, inch entry with `printed`, source chips, live validation with field errors, Save (draft or ready) and Save and use.
- Inspector: "Newer in My parts: Update · Keep", "Not in My parts: Add", provenance line (measured, declared or design).
- Export and import of `.bcparts.json` with a preview and conflict choices (Keep mine, Use imported, Keep both).
- Privacy page and `tests/test_privacy_bundle.py` list the new key.

**Acceptance**
- [ ] UX expert real-use walkthrough passes (create, measure, copy, apply, export, import).
- [ ] Native and Online: create a fork and a tube, apply them, save the project, open it in a clean profile with no library: same geometry, and Add works.
- [ ] Import with a conflict shows both revisions; each choice behaves as described.
- [ ] Online cap and reminder work; nothing is written outside the listed key.
- [ ] Keyboard, 200% zoom and narrow window checks from the Studio UX SOP.
- [ ] `tools/check-startup-size.sh` passes (or the owner's budget decision is recorded).
```

### Phase 3

```markdown
**Title:** Parts library 3/5: `bikecraft parts` CLI and MCP tools

Part of #… (umbrella). Depends on Phase 1; can run alongside Phase 2. Study §5.

**Scope**
- CLI: `parts kinds`, `list`, `show`, `new`, `validate`, `confirm`, `delete`, `import`, `export`, with `--parts-dir` and `BIKECRAFT_PARTS_DIR`, and exit codes 0, 1, 2 and 3.
- MCP: `parts_kinds`, `parts_list`, `parts_get`, `parts_validate`, `parts_draft_create`, `parts_draft_update`, `parts_export`, `parts_import_preview`, `parts_import`, `part_apply`. No confirm, delete or submit over MCP. Tools pass JSON and never take paths.
- `part_apply` works for both `user:` and `catalog:` refs, and returns a proposal like `component_preset_apply`.
- Docs: `docs/MCP.md` section and the agent datasheet flow (study §5.4).

**Acceptance**
- [ ] The CLI and MCP give identical results for the same inputs (golden tests).
- [ ] Agent golden test with an invented fixture datasheet: draft created by MCP, missing values left missing, confirmed by the CLI, applied with `part_apply`.
- [ ] MCP cannot turn a draft into ready, delete or publish.
```

### Phase 4

```markdown
**Title:** Parts library 4/5: community contributions (issue form, PR route, intake, community layer)

Part of #… (umbrella). Depends on Phases 1–3 and the owner's licence decisions. Study §3–§4.

**Scope**
- `.github/ISSUE_TEMPLATE/part-contribution.yml` with kind, summary, the `bundle` JSON field, four required declaration boxes and notes; labels `area:catalog` and `contribution:part`.
- App: *Share with the community* builds a contribution bundle (CC0, private notes stripped, optional handle), shows the exact JSON, then opens the prefilled issue form (clipboard fallback above about 6,000 characters).
- `bikecraft parts check`: contribution checks (schema, physical rules, provenance, ids, duplicates, licence, files, text, size).
- `bikecraft parts submit`: fork, branch and PR with the user's own `gh`, with no clone, and `--dry-run`.
- `bikecraft parts intake <issue>`: maintainer flow from issue to branch and PR, with `Closes #N` and an optional `Co-authored-by` trailer.
- `catalog/community/<kind>/<id>.json`, built by `bikecraft catalog build` into `catalog-community.json` (unique ids across layers), loaded lazily Online with a 500 KB Brotli limit in `release_online.py`. A *Community* badge, and matching of local parts by `submitted_digest`.
- `CONTRIBUTING-PARTS.md`: the review checklist and reason codes, the declaration text, the privacy page paragraph.
- Optional (owner decision): a workflow on `pull_request` for `catalog/community/**` and on new contribution issues, with a read-only token, no secrets and no `pull_request_target`.

**Acceptance**
- [ ] End-to-end dry run: a contribution from Online, then an issue, intake, PR, checks, merge and a release build; the part appears with the Community badge, and the contributor's copy shows "In the community catalog".
- [ ] `parts check` refuses copied media, missing sources, duplicates, personal data in text and over-size files.
- [ ] The issue form and `parts submit` produce byte-identical records.
- [ ] Legal review of the declaration and licence recorded before the form is announced.
```

### Phase 5

```markdown
**Title:** Parts library 5/5: more part kinds

Part of #… (umbrella). Depends on Phases 1–2. Study §2.4.

**Scope** (each kind: a row in the table of kinds, a schematic, measuring hints, tests)
- Existing mappings: headset, stem, drop handlebar, seatpost, hub, rotor, crankset, cassette.
- New kinds (schema and mapping): saddle, rim, tyre, matching the existing `saddle`, `rim` and `tire` preset fields.
- Later, with new project fields: BB shell, dropout.

**Acceptance**
- [ ] Each kind can be created (blank, copy, measured), validated and applied in the app, the CLI and MCP.
- [ ] Projects using each kind reopen identically without the library.
- [ ] A UX walkthrough for each group of kinds (front end, seating, wheels, drivetrain).
```
