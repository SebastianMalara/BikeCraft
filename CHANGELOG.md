# Novità di BikeCraft

## Unreleased

- A new project Studio names for you is titled in the interface language (for example "Blank / custom" in English, "Vuoto / personalizzato" in Italian), on first launch and from the wizards, in both editions. A name you typed, or the name of a project you open, is never translated.
- More › "Back to <field>" names the field it returns to and is hidden until there is one; it replaces the generic "Return to editor".
- The bike wizard describes each ordinary topology by its tube layout (diamond, step-through, mixte, branched) in six languages; the note about the front of a special frame appears only for special frames.
- Self-hosted STEP: when a schematic yoke blocks the export, Studio names it as in Chainstays › Chainstay layout, explains what choosing two tubular stays would change, and offers to show that control. The project is left unchanged.
- Mudguard overlap: Checks to review and the Accessories summary give the signed clearance above the tread, and the check opens that mudguard's editor with the control to change in focus (gap, fixed radius, or width and edge depth when the sides cut into the tyre).
- Numeric fields accept the decimal comma in Italian, German, French, Spanish and Portuguese, typed or pasted, and still accept the point; in English a comma is refused with a message instead of being dropped.
- A frame value outside the model's range states the admissible range at the field before any solve (for example "Head angle must be more than 45° and less than 90°"). A ground measurement that cannot be reached names the locked dimensions only when some are engaged, and says the drawing keeps the last valid geometry.
- On phones and narrow touch screens the component strip adds an "Open a panel…" chooser that names all 18 panels by family before opening one; the icons, their keyboard names and the drawing size are unchanged.
- "Larger editor text" also enlarges the side-view measurement readings (12 → 15 px) without changing the model scale and keeps them clear of each other; the component strip captions stay on one line at 1366 × 768. Centrelines, layers and exported drawings are unchanged.
- Workshop downloads are named in the interface language: scaled drawing sheets (sheet-side-view.pdf), miter templates in SVG, PDF and DXF (miter-top-tube-head-tube-a4.pdf), the frame-bag template, the cut list and the fixture dimensions.
- Self-hosted Studio keeps passwords and request credentials out of server diagnostics. Unexpected errors show a recovery hint for the affected operation, with tracebacks in the local log. MCP and CAD job errors use safe summaries.
- The Self-hosted archive includes an English quick start for Studio, CLI and MCP, with English launcher and recovery messages.
- Self-hosted archive builds can collect hash-pinned dependencies from a configured pip index or a local wheelhouse.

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
