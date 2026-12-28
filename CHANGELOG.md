# BikeCraft changelog

## Unreleased

- Tube materials for the head tube and the stays: a project can now save a per-member material choice (steel, aluminium, titanium or carbon) for the head tube, each chainstay and seat stay, the chainstay and seat-stay bridges, and the Long John steering column. The choices travel with the frame through family changes and survive Undo; a member that is removed (a bridge, the steering column) loses its choice and starts unset if it is added again, naming a tube the frame does not have is refused, and a geometry template brings its own. Older versions refuse the new `member_materials` key; update before opening a project that uses it.
- Before upgrading from Self-hosted, use the last published Self-hosted release to export the projects you want to keep. In multi-user installations, sign in with each account that owns projects and export its required revisions as project JSON. Open those files in Online or a native desktop app.
- BikeCraft now has two editions, Online and native desktop. Retired the old JavaScript Studio, Python HTTP service, Docker and archive packages, and static-folder download. Older releases remain in GitHub release history.

## 0.3.0

- My parts (#310, #311): keep straight tubes and forks you measured, copied from the catalog or took from a project in a local library (browser storage Online, a file natively), with drafts, revisions, sources, export and import, and use them from Parts in Studio. A project pins a copy of every part it uses. Online, My parts loads on first use.
- Local parts CLI and MCP (#312): the CLI and the Rust MCP server work with the local parts library; a part drafted from a datasheet waits for a person to review it, and MCP frame geometry accepts pinned parts.
- Chainstay bends in the plan view (#269): drag an existing chainstay bend in the Project plan view.
- Screen readers (#306): Studio controls, tables, field errors and status messages expose names, roles and states through AccessKit natively and through the browser accessibility tree Online.
- Size runs and workshop paper (#308): polished size-run checks and workshop exports; size-run cuts stay within their tube ends.

## 0.2.0

- The egui app replaces the web Studio on Online. Old Studio and preview links redirect to the start page. Download a project JSON to keep a portable copy.
- [Wave 4](https://github.com/SebastianMalara/BikeCraft/milestone/5) adds project templates and workshop sheets. [Wave 5](https://github.com/SebastianMalara/BikeCraft/milestone/6) adds tube stock, section editing and coped 3D ends. [Wave 6](https://github.com/SebastianMalara/BikeCraft/milestone/7) adds size runs, shifter bosses and rider measurements.
- Unsigned native builds include STEP export on macOS arm64 (ad-hoc signature only), Linux x86_64 and Windows x64.

- Every printed wrap (PDF and SVG) now includes fixed 0.10 mm paper compensation. Align the TOP lines with the printed side out and reprint at 100% if the gap or overlap exceeds 1 mm. DXF and CNC retain nominal dimensions.

## 1.6.1

- Expanded the official drivetrain catalog to 355 cassettes and 824 chainring sets. The picker groups chainrings by their published speed lists. Saved projects retain their gearing when the SRAM XG-1099 11–32T entry is retired due to conflicting specifications.
- The Online post-deploy check retries missing fingerprinted WebAssembly assets during propagation.

## 1.6.0

- Studio fills the viewport in both editions. The Measurements and results bar starts collapsed and opens upward without scrolling the page.
- Move standard side-view dimensions with a pointer, touch, or arrow keys. The project saves the lane adjustments and supports Undo and Reset dimension layout. Studio drawing and scaled-sheet exports use the saved layout when standard dimensions are included.
- Authored tube sections (#181): the top, down and seat tube profiles are now authored at the tube's own nodes. Studio's profile editor sets the shape and sizes at the start, middle and end nodes and at up to 13 more stations, which can be added, moved and removed along the developed centreline. The shape presets are round, square, rectangular, oval and teardrop, and each illustrates its parameters and the section axes. Consecutive stations of different shapes are joined by a ruled point-by-point loft; one section along the whole tube is a sweep. The editor previews the join, its transitions and a longitudinal section with the inner profile, and explains each refusal: a wall that closes the bore, a shape change too abrupt for the distance between its stations, or a teardrop bore that leaves the axis. A material (steel, aluminium, titanium or generic carbon) is saved per tube and gives an estimated mass. The inspector shows a dimensioned cross-section at each station, the longitudinal section, the join, the material and the sampled minimum wall. Views, drawings, the cut list, SolidCraft, OCP STEP and FreeCAD all use the same resolved sections. Profiles measured on the stock remain available and open unchanged.
- Curved teardrop volume: a teardrop tube on a bend reported a volume about 0.005 % too large, because the integration windows next to a bend took the bend's correction for the off-axis centroid. Each window now uses the segment that holds its midpoint. Round, oval and rectangular tubes are unchanged.
- OCP STEP and FreeCAD loft a straight shape change between its end planes only, which keeps exports of authored tubes within the FreeCAD time limit.
- Component exports (#175): select mounted parts or whole component groups for an inventory CSV, a drawing or a scaled sheet. Self-hosted Studio also downloads individual STEP bodies from verified SolidCraft jobs and the exact OBJ mesh displayed in the CAD preview.
- Metal starters (#182) add six editable aluminium and steel archetypes in sizes S, M and L to Studio's purpose, archetype and size chooser. Both editions use the same nominal wheel and fork dimensions and save the assumptions with the project. The CLI and MCP expose the same projects.
- Drivetrain lab (#183): compare the Alfine 11 cable sequence, Shimano, Jtek and Microshift controls, and Equal pulleys and stock click plates. Both editions keep sourced data separate from saved study overrides, and check full hub cable travel separately from click-plate indexing.
- Studio import uses neutral .bcad file labels in all six languages.
- The drivetrain wizard shows catalog specifications, filters for compatibility, and lists the required values, component limits, and verdicts. Fit findings remain advisory when applying a configuration.
- The drivetrain catalog includes 353 cassettes and 402 chainring sets. The wizard groups both by speed count.

## 1.5.0

- Use format names in Studio import labels and documentation.
- Non-round stays (#166): a chain or seat stay can have an oval section or a round tip widening linearly into an oval, with a rotation about its centreline, from **Section shape** in the stay card; project files accept up to eight section stations per stay. The Dedacciai MPO240C2024 and MPO240C2022 chain stays now apply their published 30 × 16 mm oval and 270 mm taper; Columbus stays apply their printed taper and oval and list the properties the tables do not publish. The side, chain-plane and seat-plane views draw each section, tyre, chainring and brake clearances use both axes, and SolidCraft, the web handoff, OCP STEP and FreeCAD build the oval solid. OCP STEP and FreeCAD also export the custom tube profiles they used to refuse (rectangular and teardrop sections, ovals whose larger axis changes, tapers along a bend) and round or oval bridges. Round projects open and export unchanged.
- Stay crimps and dimples (#167): the chain and seat stay cards add **Crimps and dimples**, up to four local pressings per stay with their position from the tip, length, depth, face and transition, as a flat crimp or a round-die dimple. Linked stays share them; per-side stays can be pressed on one side only. The views draw the pressed outline and mark each pressing, tyre, chainring and brake clearances measure the pressed tube, and SolidCraft, the web handoff, OCP STEP and FreeCAD build it. OCP STEP and FreeCAD now join profiled stays by sewing, which makes those exports several times faster. Tyre and chainring clearances of oval stays are now measured on the section outline. Projects without crimps or dimples open unchanged.
- Drivetrain catalog (#170): Shimano, SRAM and Campagnolo derailleur references include manufacturer citations, published specifications, saved bindings and fit checks in both editions.
- Internal drives (#171): choose sourced Pinion gearboxes and internal-gear hubs, compute published internal gearing, and compare the selected variant with declared dropout, axle, torque reaction and gearbox mounts.
- Drivetrain catalog sources (#170, #171): added older Campagnolo and SRAM mechanical groups, Platform 13 variants, historical Shimano and Sturmey-Archer hubs, and SRAM Automatix coaster gearing. The catalog includes published frame-fit dimensions, chainlines, and partial Pinion specifications with their own citations.
- Drivetrain provenance (#170, #171): additional historical gearing and fit data retain their third-party citations, with localized marks in Studio and assembly exports. Official values take precedence.
- Classified Powershift (#172): sourced 142 and 148 mm hub variants, cassettes, two-mode gearing and rear interface checks are available through the shared drivetrain catalog. Projects retain hub, cassette and gear selections.
- Schlumpf (#173): sourced Speed, Mountain and High-Speed Drive variants apply both ratios and check bottom bracket, mount and chainring fit.
- Gates Carbon Drive (#174): sourced belt and sprocket options feed branded sizing, with mounting, belt opening, beltline, centre distance and tensioning checks. The generic sizing mode stays available.
- Drivetrain setup (#179): the compact empty card opens a guided setup with a compatibility review. Change configuration starts from the installed setup, Restore previous configuration preserves other project edits, and selected ring and cog tooth counts remain directly editable.
- Installed gearing (#168): every chainring and sprocket is visible and selectable in the drivetrain card. The two sets sit side by side when they both fit and stack at smaller widths. The tooth-count ruler remains available for drag editing and presets.
- Rider side drawing from saved body measurements (#177): saving `bikecraft-body-v1` measurements now derives documented ANSUR II (NATICK/TR-15/007, December 2014) sagittal avatar segment estimates (`avatar_basis: "profile_estimated"`) and updates the side drawing and Rider posture panel immediately, while protecting directly entered and legacy joint-centre values from silent replacement (with an explicit opt-in action to apply profile estimates). When saddle, cockpit or drivetrain are missing, Studio names each missing component with direct routes to its controls, explains that the rider is side-view only (with a switch back from plan views), and offers one-click recovery when the Visible parts filter hides the rider. Also fixes double ground-pitch rotation of the side-view rider overlay.
- Rider anthropometric prefill from height and M/F (#178): Rider profile and the bike wizard can prefill inseam, torso, arm and foot measurements from stature and the ANSUR II male/female reference group (`ansur2-height-quantile-p50-v1`, height-conditioned 50th percentile fitted by median regression, supported ranges 1491–1993 mm M and 1409–1829 mm F, full source/table citations in code, data and UI). Estimates are labelled distinctly from entered values, remain editable, preserve manual overrides on reopen and recalculation unless the builder chooses to replace them, and run identically in Online and Self-hosted editions.
- Studio on phones and tablets (#169): a localized portrait prompt keeps the open project and returns to the current controls when the device rotates to landscape.
- Drawing settings (#176): the side-view dimension choices have readable names and abbreviations, grouped by fit, frame and front end.
- Step-through frames (#180): new frames use a low top tube parallel to the down tube at 1.5 top-tube diameters, measured centre to centre. Topology lets you change the spacing and both joins, add a bridge, or choose No top tube. Saved single-tube frames reopen with their original layout.

## 1.4.0

- Geometry entry (#151): Primary dimensions takes reach, stack and the other driving dimensions on the ground or on the frame reference, shows both side by side, and lists previously entered targets that an edit moves, with the signed drift, Undo and a way back to the field. Field names state their reference.
- Drawing on phones and the headset (#152, #153): a one-finger drag of a datum handle commits as one undoable edit, while page scrolling and two-finger pan and pinch keep working. In Side view the fitted headset has its own target, so the headset, the head tube and the head datums can each be selected by pointer or keyboard.
- Palettes and arrangement (#157, #158): Primary dimensions, Headset and Fork open compact beside the frame. On narrow screens Show drawing folds the sheet and Resume editing returns to the same field and scroll position, and the sheet keeps room for its controls at 200% browser zoom. Reset panel layout takes effect when Preferences is saved, and the header lock explains movement and resizing.
- Geometry calculator import (#127): Studio reads supported JSON exports and share links locally in both editions, then shows which dimensions were read, derived or assumed. The CLI and single-user MCP also support this import.
- Catalogue bent stays (#165): six Dedacciai 2025 steel stays apply as documented shapes, with angles measured from the pair axis, bends in two planes, the developed length and a rotation. Rows without a published blank length are labelled as partial dimensions, without cuts or slide.
- Different stays per side (#136, #137): the chain and seat stay cards and the plan views offer **Different stays per side**. Off, every edit reaches both stays, mirrored; on, the drive and non-drive stays each get their own section, bends, attachment points, catalogue stay (Columbus or Dedacciai) with its slide, cuts or rotation. Turning it off copies the selected side onto the other. Tyre, chainring and disc or caliper clearances are given for each side, and the construction table adds the drive-side cuts and the developed length of each stay. Earlier projects open unchanged; projects whose stays already differ open with the option on.
- Road wizard and use variants (#155, #156): the Road wizard creates a frame or a starter assembly with fork, cockpit, saddle and drivetrain. Use variant previews Gravel tyres or touring mudguards and rack on the open project, keeping the frame and the existing equipment; Apply archives the original once and makes one undoable edit. Also in CLI and MCP.
- Fabrication (#159): Prepare for fabrication, from Go to a task, More and Tubes › Workshop, opens the scaled drawing sheet, jig and construction dimensions with the cut list, the construction table CSV and a 1:1 miter template ready for print. Export drawing opens the scaled sheet of the same view.
- Archive revisions (#162): an archived revision can carry a note of up to 120 characters, and each row shows the frame dimensions changed since the previous revision with the same name. Note and summary do not change the fingerprint; a repeated save keeps the stored entry. Studio, CLI (`bikecraft archive save --note`), MCP and both editions return `note` and `changes`; earlier archives are upgraded in place.
- Cable routing (#122): each cable line can be internal, external, clip-on or mixed from its row in Cable and hose routing. Clip-on lines run on bolt-on clips, are drawn with their own style and legend in drawings and scaled sheets, and appear in the BOM CSV, which gains a `routing` column. Core, Python, WASM, CLI and MCP share the contract; projects without a routing open unchanged.
- Multi-user Self-hosted (#126): an opt-in mode (`--multi-user`) gives a workshop or school named accounts with a private SQLite project archive, named read or edit sharing, personal rider profiles, a server-wide parts library managed by administrators, account administration and password reset, a personal-token MCP bridge for the archive, and fair CAD scheduling. Archive notes and change summaries work per account, and saving an identical private revision returns the existing one. A data folder migrated to multi-user requires multi-user Studio. The bridge exposes the archive only; the other MCP tools stay single-user.

## 1.3.3

- Studio and the privacy notice link to the public BikeCraft source repository in both editions, with labels in all six interface languages.

## 1.3.2

- Saving: Save JSON keeps a safety copy of the saved revision in the browser until the next save, because a page cannot tell whether a blocked or cancelled download reached the disk. After a restart, or when you open an older project, Studio offers Restore the copy or Discard the copy; reopening the same revision or a newer file ends the offer. When the browser refuses to start the download, or allows no room for the copy, the changes stay unsaved and Studio offers Download again and Copy JSON.
- Recovery from failed loads: when BikeCraft Online cannot load its import module or engine (offline, or a stale cache after a deploy), the open design stays, the import dialog shows the reason the browser gave and retries with the same files, and "Keep the project and reload" reopens the design after the reload. The same action appears beside Retry when the engine cannot start, in both editions.
- Workshop exports: Export drawing and Scaled sheet offer "Include the chosen standard dimensions" and list what goes into the file. The drawing SVG, images and DXF carry the readings Studio draws; the sheet and its PDF carry the chosen set at sheet scale and in sheet units. Exported SVGs leave out editor handles, focus, selection and button roles, and state their units and scale.
- Construction CSV: each measure that depends on a coordinate reference gains a trailing `<id>_reference` column, `frame` (nominal frame axes) or `ground` (both tyres on the ground; assemblies use the mounted pose with sag). Existing columns keep their names, order and values; a parser that requires an exact column count must accept the new columns. The field catalog adds `reference`.
- Self-hosted caching: Studio reuses unchanged application assets across reloads under fingerprinted addresses and checks for a new version at the entry page. Project data and exports stay out of HTTP caches.
- Reliability: the Rider panel stays open when reopened quickly from Tasks. Studio browser tests click real pointer targets and report keyboard navigation failures after a fixed number of steps.

## 1.3.1

- Language: a project Studio names for you follows the interface language ("Blank / custom" in English, "Vuoto / personalizzato" in Italian) on first launch and from the wizards; a name you typed, or the name of a project you open, is never translated. Workshop downloads are named in the interface language too: scaled drawing sheets (sheet-side-view.pdf), miter templates in SVG, PDF and DXF (miter-top-tube-head-tube-a4.pdf), the frame-bag template, the cut list and the fixture dimensions.
- Clear labels: More › "Back to <field>" names the field it returns to and is hidden until there is one. The bike wizard describes diamond, step-through, mixte and branched by their tube layout in six languages, and keeps the note about the front of a special frame for special frames.
- Checks you can act on: a mudguard overlap gives the signed clearance above the tread and opens that mudguard's editor on the control to change (gap, fixed radius, or width and edge depth). On Self-hosted, a STEP export blocked by a schematic yoke names Chainstays › Chainstay layout, explains what two tubular stays would change, leaves the project as it is and offers to show that control.
- Number entry: numeric fields accept the decimal comma in Italian, German, French, Spanish and Portuguese, typed or pasted, alongside the point; in English a comma is refused with a message. A frame value outside the model's range states the admissible range at the field before any solve, and a ground measurement that cannot be reached names locks only when some are engaged.
- Phones and reading size: below 761 px the component strip adds an "Open a panel…" chooser naming all 18 panels by family. "Larger editor text" enlarges the side-view measurement readings without changing the model scale or making them collide, and keeps the strip captions on one line at 1366 × 768.
- Self-hosted diagnostics: passwords, Basic headers, cookies and tokens stay out of server responses, reprs and logs. An unexpected failure answers with a stable code and a recovery hint for that operation in six languages, with the traceback only in the local log; MCP and CAD job errors use safe summaries.
- Self-hosted archive: an English quick start for Studio, CLI and MCP with English launcher and recovery messages; builds can collect hash-pinned dependencies from a configured pip index or a local wheelhouse.
- Documentation: the guide and README explain that open panels survive a reload in the same tab while a fresh tab starts with none open, that each panel's position, size and pin are saved in the browser, and how to reset them. The 1.0, 1.1 and 1.2 release evidence now links to files available outside the maintainer workstation.

## 1.3.0

- Catalog-driven stock and parts in Studio, with every branded value traced to an official manufacturer document (edition, page and file fingerprint), and archived editions labelled as such.
- Tubes and construction: the top and down tube pickers filter straight round stock by supplier, series and code. The catalog grows to 197 tubes: nominal generic design sizes, Reynolds OEM, Dedacciai steel, titanium and aluminium, and Columbus; per-source counts are validated.
- Component panels: "From catalog" applies published vendor measurements (34 Deda, FSA, Ritchey, Shimano, SRAM and Columbus variants) in eight panels, flags edits that depart from the applied preset and restores the saved preset values.
- Chain and seat stays: 23 Columbus single, double and triple bend stays can be chosen by family and size. The drawing follows their locked shape; slide it along the stay to choose both cuts, pick the bend plane, and read the cuts and warnings for short stock or bends inside the dropout or joint, or unlock it into a custom bent stay. The cut list and the construction table report the code and the cuts.

## 1.2.0

- Le mezzerie tratto-punto seguono i tubi del telaio e della forcella. Parti visibili consente di spegnerle nel disegno e nelle tavole esportate.
- Le sfumature del telaio nel disegno di Studio distinguono i tubi anche quando si incrociano. Ogni tubo mantiene la sfumatura quando se ne aggiungono o rimuovono altri.
- La vista laterale mostra le quote standard di geometria dal primo avvio, con sigle richiamate dalla tabella e linee e testo attenuati. Sul telefono il preset mostra fino a sei quote, inclusi gli angoli di sterzo (HA) e sella (SA). In Parti visibili si può disattivare il preset o nascondere una singola quota.
- Le schede di Studio sostituiscono l’aggancio della 1.1.0 con finestre galleggianti centrate e sfalsate quando si sovrappongono. Il disegno mantiene dimensioni e scala. Le schede si spostano, si ridimensionano da bordi e angoli e si possono fissare. Il browser conserva le disposizioni personali, ripristinabili dalle Preferenze.

## 1.1.0

- Le 13 schede di Studio più ricche di campi, griglie e schemi (fra cui Trasmissione, Dimensioni primarie, Topologia, Tubi, Foderi, Forcella, Manubrio, Sella, Freni, Accessori, Masse e Ciclista) si aprono in formato orizzontale su schermo largo (≥ 900 CSS px), agganciate sotto il disegno con schema a lato e campi su più colonne per ridurre lo scorrimento verticale.
- Le cinque schede brevi (Serie sterzo, Attacco, Reggisella, Ruote e Progetto) mantengono il formato alto compatto sul margine destro; sotto 900 CSS px e su telefono tutte le schede conservano il formato alto esistente.
- Quando è aperta una scheda orizzontale, il disegno utilizza l’intera larghezza dell’area di lavoro e si riadatta sopra la scheda senza sovrapposizioni né copertura della parte selezionata.
- Il menu «Altro» della barra delle viste si adatta all’altezza delle voci, resta accanto al pulsante entro la finestra e offre bersagli di almeno 44 px su telefono.

## 1.0.0

- Progetta in Studio Online nel browser oppure installa Studio Self-hosted da archivio o con Docker Compose. Lo stesso file JSON si apre in entrambe le edizioni.
- La barra compatta raccoglie 18 schede con schemi quotati. Seleziona una lettera nello schema per raggiungere il campo. Trasmissione ha la sua scheda con corone, pignoni e pedivelle.
- I preset partono in piano e le due ruote poggiano sempre sulla stessa linea di terra, anche con diametri diversi. I lucchetti conservano il valore delle quote a terra durante le modifiche compatibili.
- Modifica ogni telaio con le maniglie e regola tubi e componenti montati nella stessa scheda compatta. Le quote contestuali mostrano distanze e angoli vicino alla parte scelta. Puoi inserire i valori sul disegno, aggiungere tubi con due agganci ed eliminare quelli aggiunti.
- Tieni premuto Alt per ingrandire con la rotella o spostare il disegno trascinandolo. Usa Tab e le frecce per muovere una maniglia da tastiera ed Esc per annullare il gesto.
- Crea tandem, longtail, long-john a pianale basso e cargo con pianale sopra la ruota come telai modificabili nel disegno. Cambia famiglia da Topologia e controlla quali dati conserverai prima di confermare.
- Apri i piani dei foderi orizzontali e verticali per inserire e regolare le pieghe. Regola la sporgenza del tubo sella e il nodo di attacco dei foderi verticali, ribassato nel preset Gravel.
- Configura il passaggio interno, esterno o a clip dei cavi e conserva la scelta nel progetto.
- Con la Self-hosted genera STEP con OCP o un file nativo con SolidCraft 0.48.1. Puoi aprire il file nativo in SolidCraft web dai risultati 3D.
- Per i due cargo anteriori CAD e STEP sono indisponibili perché mancano i perni del rinvio dello sterzo. Su questi telai «Aggiungi tubo» è disattivato. Il pieghevole, il telaio a trave e il gruppo motore e batteria restano studi.
