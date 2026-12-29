# Online Waves 4–6: egui-only Online and retired web Studio

**Status: green and deployed on 13 December 2026.** Production Online serves
the egui Studio built from `fd46c556` (Worker version
`12e01b44-10fc-4a72-b483-86ba3e0ef593`). The egui preview Worker answers 301
to production (version `428a2026-217a-4242-8052-c0f77a16e778`).

The candidate is GitHub `main` at `18174649` (Waves 4–6) plus the branch
`ghostex/online-w46`, which holds the four commits below. Under the change of
plan of 13 December 2026, Online retires the web Studio. Online serves only the
egui Studio, and every old Studio path answers 301 to the start page. The
egui preview Worker answers 301 to production. No push to `main`, tag, GitHub
release, Self-hosted archive, Docker image or issue change was made. The
version number is still 1.6.1, because a bump needs a push to `main`.
`version.json` says `"version": "1.6.1"` with `"studio": "egui"`. Bulky
evidence is in the `ghostex-prove/online-w46` archive.

## Branch commits

| Commit | Change |
| --- | --- |
| `6116de1a` | Old Studio paths answer 301 to the egui start page; the preview Worker publishes only a 301 to production |
| `87a73854` | The Online release smoke clicks the Reach field and PDF button where Waves 4–6 put them |
| `25998c3a` | The old Studio's public manifest also answers 301 |
| `fd46c556` | The egui import labels name the formats, not another program (Q216) |

## Gate

| Check | Result |
| --- | --- |
| Root Rust 1.93.0: fmt, Clippy (`-D warnings`) | Passed (macOS) |
| Root Rust tests | 406 passed, 0 failed |
| egui Rust 1.100.0: fmt, Clippy native and wasm32 | Passed at `18174649` (Dell lane) and at `fd46c556` (macOS) |
| egui tests | Dell lane at `18174649`: 451 passed. The 5 failures are the known Dell-only cases: 4 headless save tests and a 1.4e-14 mesh normal. Their three test files passed 31 of 31 on macOS. macOS at `fd46c556`: 456 of 456 passed |
| Python 3.11.13 standard suite | 2,916 passed, 384 skipped (367 of them integrations, run under 3.12), 0 failed |
| Python 3.12.12 with Rust, FreeCAD, SolidCraft CLI 0.59.0 and OCP 8.0.1.1 | 3,279 passed, 17 skipped, 4 failed: the 3 known SolidCraft STEP reopen failures (#304) and one environment failure, replayed green (below) |
| Startup WASM (Brotli) | 4,218,823 bytes, 81,177 under the 4,300,000-byte budget |
| Online release driver `--privacy-final` | `--no-deploy` green at `87a73854` and `fd46c556`; the deploy run repeated every local step before publishing |
| Export comparisons, desktop | 34 of 34 identical (17 files × light and dark) on the `87a73854` and `fd46c556` bundles, 0 errors, no lazy request at startup |
| `examples/` | Tree `3b967033` identical to `9f98c30e` |
| Neutral-names scan | Red at `18174649`: the egui import menu, Start card and link dialog named another program in all six languages. Fixed in `fd46c556`, checked by a UX reviewer before and after. Visible text in the repository and in the deployed bundle: 0 hits |

The Python 3.12 run used a native core built with `--features step`, so the
OCP acceptance tests ran instead of skipping. The 3.11 run skipped 367
runtime-dependent tests: 153 Rust integration, 139 SolidCraft, 69 FreeCAD
and 6 native STEP. All of them ran under 3.12.

- The #304 failures are `test_miter_jobs_verify_exports_revisions_and_option_snapshot`,
  `test_oval_cuts_survive_native_and_step_reopen[down]` and
  `test_custom_frame_three_sections_two_bends_and_native_revision`. They are
  the same three tests as in the [1.6.1 verification](release-1.6.1.md), with
  the same error: SolidCraft reports invalid bounds, volume or closure after
  the STEP reopen.
- `test_rider_body_profile.py::test_v2_cli_and_mcp_diagnostics` looks for
  the `bikecraft` CLI next to `BIKECRAFT_CORE_BINARY`. The STEP core's target
  folder held only the core. With the CLI built there, the test passed in
  the same environment.
- None of the 17 skips concerns FreeCAD, SolidCraft or OCP. Eight need the
  retired static Studio bundle. The others are optional: a wheel or guide
  wheel, LinuxCNC, and `ezdxf`.

## Browser checks

All local checks ran against the production bundle as Wrangler serves it.

- Desktop 1650×962: open, Road starter, Reach 385 → 391, save, reopen,
  first PDF from a cold export worker, failed-startup recovery
  (`scripts/egui_release_smoke.cjs`). The same smoke ran on the live address.
- Phone with iPhone touch and mobile emulation, portrait 390×844 and
  landscape 844×390: open, Road starter, Reach 385 → 391.02 saved, all 17
  exports identical to the fixtures. These include the seat wrap PDF
  (37,663 bytes) and the tube shop sheets PDF (61,768 bytes).
- Chromium's device-scale emulation leaves `devicePixelContentBoxSize`
  unscaled: a 300 CSS px box reports 300 device px at DPR 2 and 3. eframe
  then draws at 1/DPR of the real width, so the UI looks 2–3× larger and the
  portrait side DXF changes. The phone checks therefore run at DPR 1.
- In phone portrait the top bar has no Save button. Search → Save works.
- The new import labels were seen in English, French and Italian on the
  Start card, its menu and the share-link dialog.

## Old Studio data

The web Studio of 1.6.1 keeps data only in `localStorage` and
`sessionStorage`. It uses no IndexedDB, OPFS or service worker. A real 1.6.1
session on the live address left two keys: the project archive
`bikecraft-static-demo-archive-v1` and the recovery copy
`bikecraft:studio-recovery:v1`. The egui Studio reads the archive key in the
same format and never deletes it. After the deploy, the same browser profile
opened the live address. The egui archive listed the 1.6.1 revision and
reopened it. The saved JSON was identical to the archived document, and the
archive was unchanged afterwards. The egui Studio does not read the
recovery copy.

The 301 on the egui preview Worker strands the data that testers saved on the
preview address, such as its archive, recent projects and settings. No page
there can reach it any more. The owner was offered a temporary hidden export
page and chose to deploy without it (Q213), accepting that the 1.6.1 recovery
copy and the preview address's data stay behind.

## Redirects

Production, `https://bikecraft-online.jebysblog.workers.dev`: these paths
answer 301 to `/` (`RETIRED_STUDIO` in `scripts/stage_egui_online.py`).

- `/index.html`, `/index`
- `/favicon.svg`, `/README.txt`, `/serve-static.mjs`
- `/static-demo-config.json`, `/bikecraft-static-manifest.json`
- `/miter-cnc-example.json`, `/miter-cnc-drill-example.json`
- `/_studio/*`, the whole 1.6.1 runtime (`/_studio/9fd2ca84…/`, 134 files)

Each of the 170 files that 1.6.1 served was requested from the new bundle.
142 answer 301 to `/`. 27 answer 200 because the egui bundle still carries
them: guides and their figures, privacy page, licences and notices,
`version.json`, `third-party-sources.tsv` and `404.html`. The remaining file,
`_headers`, is never served. `/` itself answers 200 with the egui Studio
through the internal rewrite. A redirect therefore takes one hop and never
leads to another. Cloudflare keeps the incoming query string on the
`Location` (`/index.html?lang=de` → `/?lang=de`); no rule adds one.

Preview, `https://bikecraft-egui-preview.jebysblog.workers.dev`: every path
(`/*`) answers 301 to `https://bikecraft-online.jebysblog.workers.dev/`.

## Deploy

| Worker | New version | Rollback target |
| --- | --- | --- |
| `bikecraft-online` (production) | `12e01b44-10fc-4a72-b483-86ba3e0ef593`, build `d00bec94468e2ba24f86` | `2e143f31-7666-4904-ba92-483702c32992` (1.6.1 web Studio) |
| `bikecraft-egui-preview` | `428a2026-217a-4242-8052-c0f77a16e778` | `cd6f2ee3-8ef9-401e-b51f-0811cf944201` |

Production went out through `scripts/release_online.py --privacy-final` with
Wrangler 4.168.0. The live check found the following:

- `version.json` names build `d00bec94468e2ba24f86` of `fd46c556`.
- The page answers 200 with all seven `_headers` values.
- Both WASM files are byte-identical to the bundle.
- `privacy.html?lang=de` answers 200.
- The 10 retired rules answer 301.
- The desktop smoke edited, saved, reopened and downloaded the first PDF
  (45,071 bytes).

The preview was published from `apps/bikecraft-egui` with
`deploy/wrangler.preview.jsonc`. Seven sample paths, with and without a query,
answer 301 to production. Following the redirect lands on production with
200 after one hop.

Roll back with the same token and `CLOUDFLARE_ACCOUNT_ID`:

```sh
npx --yes wrangler@4.168.0 rollback 2e143f31-7666-4904-ba92-483702c32992 \
  --config wrangler.jsonc -m 'Restore the previous BikeCraft online' --yes
cd apps/bikecraft-egui && npx --yes wrangler@4.168.0 rollback \
  cd6f2ee3-8ef9-401e-b51f-0811cf944201 --config deploy/wrangler.preview.jsonc \
  -m 'Restore the egui preview' --yes
```

## Not verified

- Real phones and tablets, Safari and Firefox. Phone checks used Chromium
  emulation at DPR 1, locally, not on the live address.
- The 34 export comparisons and the phone checks ran on the local bundle,
  not on the live address. The live bundle is the same build, and the live
  check compared the WASM files byte for byte.
- `README.md` and `docs/MCP.md` keep the neutral "geometry calculator"
  wording and the `geometry_import_bikegeocalc` command identifier. The
  scan counts these but they are not product names in the UI.
- Self-hosted and the native apps were not touched.
