# Novità di BikeCraft

## Unreleased

- Commit one-finger datum drags on the phone canvas while preserving page scrolling and two-finger view gestures.
- Give the mounted headset a labelled target in Side view so the headset, head tube and head datums can be selected independently.
- Choose ground or frame-reference entry in Primary dimensions, compare both, and review previously entered targets that move after an edit.
- Studio palettes: Primary dimensions, Headset and Fork open compact beside the frame. On phones, Show drawing folds the palette and Resume editing returns to the current field and scroll position.
- Panel arrangement: Reset panel layout takes effect when you save Preferences. The header lock explains how to lock or unlock both movement and resizing.
- Studio imports bikegeocalc JSON exports and share links in both editions. Review the measurements and defaults before creating a new project. Share links are decoded locally. Self-hosted also supports the same import through CLI and MCP.
- Bent-stay catalog: apply six Dedacciai steel stays as documented shapes. Studio shows the developed length and labels rows with no published blank length as partial dimensions. The stay model supports bends in two planes.
- Different stays per side (#136, #137): the chain and seat stay cards and the plan views offer **Different stays per side**. Off, every edit reaches both stays, mirrored; on, the drive and non-drive stays get their own section, bends, attachment points at the BB or seat cluster and at the dropout, and catalogue bent stay with its slide and cuts. Turning it off copies the selected side onto the other. A clearance table gives tyre, chainring and disc or caliper gaps for each side; the construction table adds the drive-side cuts and the developed length of each stay. Projects saved before open unchanged; projects whose stays already differ open with the option on.
- Added opt-in Self-hosted multi-user Studio with a SQLite archive, named project sharing, personal rider profiles, account administration, personal MCP access, and fair CAD scheduling.
- The Road wizard offers a frame or a generic starter assembly with fork and cockpit, saddle and drivetrain. The step, selected use and navigation stay visible while the options scroll.
- Studio previews Gravel tyres and touring equipment on the open project. Apply archives the original and creates one undoable edit. Choose either mudguard or the rear rack while keeping existing equipment and frame dimensions.
- Workshop and fabrication (#159): one named destination, reachable from Go to a task › "Prepare for fabrication", from More and from Tubes › Workshop, opens the scaled drawing sheet, the jig and construction dimensions with the cut list, the construction table CSV and a 1:1 miter template with the print PDF already selected. Each output keeps its own dialog and the active drawing view; closing it returns focus to the launcher. In Export drawing, "Scaled drawing sheet" is now a command that opens the sheet for the same view, and the sheet dialog names that view. Tubes › Miters › Study a joint is unchanged.
- Archive revisions (#162): Archive current revision takes an optional revision note (up to 120 characters; type it and press Enter), and every row shows the note and the frame dimensions changed since the previous revision with the same name, for example "Since 0b75c30a2f2c: Reach 385 → 392 mm", or "First revision with this name". The note and summary are metadata: the content fingerprint, Open, Compare, Share encrypted and Download JSON are unchanged, and a repeated save keeps the stored entry. Compare opens an archived revision with its dimension differences expanded. CLI `bikecraft archive save --note`, MCP `project_archive_save(document, note)` and both editions return `note` and `changes`; archives from earlier releases are upgraded in place and their rows show neither.
- Cable routing (#122): every cable line can be set to internal, external, clip-on or mixed directly in its row of Accessories › Cable and hose routing (also reached from Tubes, Brakes and Drivetrain), as one undoable change; mixed opens the line editor for its internal sections. Clip-on is new: the line runs outside the tubes on bolt-on clips, so it may reference only clips (a port, braze-on guide or stop is refused with an explanation). Side and plan drawings and scaled sheets draw clip-on lines with their own dotted green style and legend, and list every classified line with purpose, routing, fittings and nominal length. The BOM CSV gains a `routing` column for cable rows in both editions, solved routes report their `fittings`, and the CLI (`bikecraft cables`), MCP (`assembly_cables`) and WASM share the contract. Projects without a routing open and save unchanged.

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
