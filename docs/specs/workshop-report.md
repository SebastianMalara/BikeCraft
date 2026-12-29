# Quote d’officina e distinta di taglio

> Web Studio passages here (screens, `/api/` routes, `scripts/` smokes, `tests/test_studio*`) are history, at revision `v1.6.1`; the current Studio is the [egui app](../../apps/bikecraft-egui/README.md).

In Studio aprire **Tubi e costruzione → Officina → Quote e distinta**. La vista **Attrezzaggio** mostra le coordinate della dima. **Distinta di taglio** confronta lunghezza centro-centro, lunghezza sviluppata e grezzo. Il dettaglio per tubo mostra fonte, inversione, rifili e profili calcolabili. Le due viste hanno CSV separati. Il rapporto è in sola lettura. Le impostazioni della dima si possono cambiare nel dialogo durante la sessione.

## Workshop and fabrication destination

**Go to a task → Prepare for fabrication**, **More → Workshop and fabrication** and **Tubes → Workshop → Workshop and fabrication** open the same dialog. It links the four workshop outputs without duplicating them: **Scaled drawing sheet** (the active drawing view, which the sheet dialog names), **Dimensions and cut list** (this report), **Construction table CSV** (the section of Export drawing, opened and focused) and **1:1 miter template** (the miter study with the print PDF preselected; choose a joint, calculate and download). An output that is unavailable for the project stays disabled with a note. In **Export drawing**, the scaled-sheet reference is a button that closes the export dialog and opens the sheet for the same view. **Tubes → Miters → Study a joint** remains the contextual joint route. [Smoke](https://github.com/SebastianMalara/BikeCraft/blob/06291d9b1b360a26029d28c8083b7f934b150130/scripts/studio_fabrication_smoke.cjs)

Da CLI, `bikecraft workshop progetto.json` restituisce il rapporto JSON. Per salvare la tabella di attrezzaggio o la distinta, usare `--format fixture-csv` o `--format cutlist-csv`. In MCP, `frame_workshop` accetta il documento, le stesse impostazioni e `output=report|fixture_csv|cutlist_csv`. Il rapporto MCP contiene i dati strutturati e ogni CSV è disponibile su richiesta.

## Drilling list (#228)

For an assembly document the report adds `drilling.holes`: one row per hole the workshop drills, each boss of a mount and each port (cable entries and exits, grommets, vents, drains), shell holes included. A row gives the feature and hole ids, `kind` (`boss` or `port`), the `host`, `station_mm`, `angle_deg` and `perimeter_mm` in the shared placement convention ([feature-placement.md](feature-placement.md)), the surface point and drilling axis, `diameter_mm` and `thread` for a boss, `length_mm` × `width_mm`, fitting, tool angle and `port_status` for a port, and `shell_footprints` for a hole on the shell. `drilling_csv` is the same list with the project in the first column; `bb_shell` names the shell standard or carries the generic warning. CLI: `bikecraft workshop project.json --format drilling-csv`; MCP: `frame_workshop(..., output="drilling_csv")`. A frame without features has an empty list.

## Riferimenti di attrezzaggio

- Il sistema del telaio ha origine al centro del movimento, X verso l’avantreno, Y a sinistra e Z verso l’alto. Per la dima si può scegliere il centro dell’asse posteriore come origine. L’inclinazione positiva ruota le coordinate nel piano XZ e alza la direzione verso l’avantreno. È indipendente dall’assetto delle ruote a terra.
- I centri delle facce inferiore e superiore dello sterzo sono riferimenti del telaio. Le prolunghe spostano gli appoggi lungo l’asse dello sterzo. Un valore positivo va verso l’esterno della faccia. Il calcolo verifica che gli appoggi non si invertano.
- Battuta nominale mozzo e piani dichiarati dei forcellini sono righe distinte. Se il carro ha uno slider, le coordinate dei piani dichiarati seguono il supporto dei forcellini. Le misure reali delle attrezzature e delle superfici di appoggio richiedono riscontro in officina.
- I centri dei due giunti dell’orizzontale hanno coordinate proprie. La sommità del piantone resta un riferimento separato. Il rapporto distingue corda del piantone e tangente superiore. Gli angoli della dima sono misurati dalla direzione X negativa verso Z positiva. Il BB drop e il carro orizzontale restano espressi nel sistema del telaio.

```sh
bikecraft workshop progetto.json --origin rear_axle --tilt-deg 12 --head-lower-extension-mm 15 --format fixture-csv
```

## Lunghezze e perimetro

| Misura | Significato |
| --- | --- |
| Centro-centro | Corda fra gli estremi di riferimento risolti. |
| Sviluppata | Lunghezza lungo l’asse del tubo, comprese le curve modellate. Per un tubo diritto coincide con la corda. |
| Grezzo, rifili e inversione | Assegnazione di catalogo o profilo personalizzato con riferimento e stazioni. Per i foderi di studio il grezzo resta vuoto. |
| Distanza locale fra i tagli | Intervallo calcolato su punti corrispondenti dei contorni interni ed esterni, alla stessa posizione lungo lo sviluppo. |
| Ingombro assiale campionato | Distanza fra gli estremi assiali rimasti dopo i due tagli modellati, anche quando appartengono ad angoli diversi. |

Le due ultime quote sono disponibili quando i due profili campionati sono completi, allineati e raggiungono l’estremità del tubo senza lasciare un intervallo iniziale. Per una sezione ovale costante, i contorni sono accoppiati sulle stesse posizioni lungo l’ellisse e il passo angolare tondo rimane vuoto. Nel caso Strada, l’obliquo ha corda 616,00 mm, distanza locale 566,18–583,40 mm e ingombro assiale 592,01 mm. L’orizzontale riporta entrambi i giunti. Con un grezzo da 28 mm e 25 mm di risalto, il caso Strada ha corda di circa 532,62 mm e consente la misura fra i due tagli. Quando il contatto sul piantone è incompleto, la distinta lascia vuote le quote fra i tagli. Il contatto al bordo e le sezioni fuori perimetro restano visibili. Per il capo inferiore dell’obliquo la distinta usa la sgolatura composta con scatola e piantone. I margini di saldatura rimangono da modellare.

Le prove confrontano le coordinate con formule trigonometriche indipendenti, verificano le curve e gli intervalli di taglio e controllano i campi CSV. [Test](../../tests/test_workshop.py)


Per due tagli abbinabili, la distinta JSON e CSV riporta anche `outer_top_span_mm` e `outer_bottom_span_mm`. Sono le distanze assiali fra i due tagli lungo le generatrici esterne di alto e basso, nel piano laterale del telaio. In Studio sono nel dettaglio del tubo. Se manca un taglio utilizzabile, i campi restano vuoti. Le quote sono distinte dagli estremi campionati su tutta la sezione.


Per un carro dichiarato la distinta riporta separatamente le sgolature dei foderi alti verso il piantone e dei foderi bassi verso il movimento. La colonna finale riporta la dima al forcellino quando il lato ha un cilindro dichiarato, altrimenti resta `not_modeled`. Per un fodero diritto con due profili utilizzabili sono disponibili anche le distanze fra i tagli. Per un fodero curvo si riportano i due profili locali senza accoppiarli attraverso la piega. [Dime dei foderi](miter-templates.md#dime-dei-foderi-del-carro)

Un settore dichiarato per il singolo fodero prevale sul cilindro comune. Se la traccia supera il settore o raggiunge il bordo laterale, la distinta lascia vuote le distanze fra i tagli. Il dettaglio Studio e il campo JSON `flange_status` distinguono il motivo. Il CSV riporta lo stato del taglio. [Dime lato forcellino](miter-templates.md#dime-lato-forcellino)

## Joint methods: finished and cut lengths (#235)

Each modeled cut row also gives the joint method's cut from the miter study's `cut_profile` ([Joint method cuts](miter-templates.md#joint-method-cuts-233)): `method` (`null` when not set), `kind` (`miter`, `square` or `partial`), `gap_mm`, and for a lug or sleeve `depth_mm` with `depth_kind` (`socket` or `overlap`).

When both cuts of a member pair up, `lengths` is the length contract for allowances, stock and labels:

| Field | Meaning |
| --- | --- |
| `center_to_center_mm` | As the member row. |
| `finished_mm` | The visible tube between the joints: long point to long point of a miter, or from the lug mouth or sleeve end of a socket end. |
| `cut_mm` | The length to cut from stock: the axial envelope between the two cuts, which is the finished length plus each end's socket depth or overlap. A square socket cut sits at the deepest point of the zero-gap miter. |
| `end_depths_mm` | The socket depth or overlap at the member's start and end (0 for a miter). |

With no method, or TIG and fillet brazing at a zero gap, `cut_mm` and `finished_mm` equal the legacy `axial_envelope_mm`. A fit-up gap shortens both by at least the gap at each end.

**Butting.** For a butted wall (catalogue or custom stock whose wall varies by more than 0.01 mm), the thin middle starts at the first wall station, counted from the joint centre (`wall_stations_from_joint_mm`), where the wall reaches its minimum. The joint reaches the deepest point of its cut, plus the socket depth or overlap for a lug or sleeve. When the thin middle starts before that, the member's `diagnostics` and the report's `cutlist.diagnostics` carry `butt_short` with `member`, `joint`, `thin_wall_from_joint_mm`, `joint_extent_mm`, `shortfall_mm` and a message naming the tube, the joint and the shortfall.

The cut list CSV appends `finished_mm`, `cut_mm`, the start and end `method`, `kind` and `depth_mm`, and `butt_short_mm` (the largest shortfall of the member). In the egui app the cut list shows **Finished** and **Cut** columns, the method's cut for each end in the tube detail and each butt warning as a note. [Tests](../../crates/bikecraft-core/src/workshop.rs) cover a lugged top tube, a sleeved top tube end at the seat tube, a mixed frame and the butt warning.

## Joint sheet (#236)

The report's `joints` is the joint sheet: method and parameters (gap, fillet radius, socket depth or overlap, filler alloy), hard material diagnostics, the joint's tube angle and wall, and advisory fabrication notes per joint. Fields, notes and thresholds are in [Joint sheet](joining.md#joint-sheet-236). In the egui app the **Joint sheet** view of the workshop window shows it and exports it as a PDF.

## Fillers (#234)

With `"fillers": true` in the payload (native builds), a project that sets joining gets `fillers`: each TIG bead's and brazed fillet's nominal volume and filler mass, and the total `mass_g`. The CLI and the MCP tool always ask for it. Details and limits in [Fillet and filler](joining.md#fillet-and-filler-234).

## Facing and reaming allowance (#245)

Head tubes and BB shells are cut long and faced or reamed after welding. The workshop setup takes that stock per end: `head_top_allowance_mm`, `head_bottom_allowance_mm`, `bb_left_allowance_mm` and `bb_drive_allowance_mm` (0 to 50 mm, default 0). The `head_tube` and `bb_shell` rows then carry `lengths` with `finished_mm` equal to the declared head tube length or shell width, `cut_mm` equal to that plus both allowances, and `allowance_mm` as `[top, bottom]` or `[left, drive]`. The cut list CSV fills their `finished_mm` and `cut_mm` columns. The drawing, the sheet and every other row keep the finished dimensions, and the tube purchase CSV of #208 keeps its own, separate procurement allowance on the developed length. In the egui app the **Cut list** view of the workshop window has the four fields and **Apply**; the tube detail shows the allowance. CLI: `--head-allowance-mm TOP BOTTOM --bb-allowance-mm LEFT DRIVE`; MCP: `head_allowance_mm` and `bb_allowance_mm`. The allowance is a workshop setting, like the fixture setup: it does not change the project.

## Cutting stock plan (#240)

`frame.workshop` also returns `stock_plan` and `stock_csv`. The optional payload `stock` gives the saw kerf (`kerf_mm`, 0 to 10 mm, default 2.5) and the pieces in hand (`pieces`: `spec`, `length_mm`, optional `quantity`, `id` and `location`). Each member with declared stock (catalogue or custom) is a part. Its specification is the catalogue code, or `CUSTOM` and the stock source. Its length is `lengths.cut_mm`, including any socket depth or allowance, else the developed length. Parts are placed longest first, each on the first piece that fits:

- **Butted, tapered or bent stock** (`stock.fixed_layout`: a catalogue wall that varies, a custom section or bend, a catalogue stay) keeps its declared trims and orientation, alone on a piece of its catalogue length. The cut starts at the trim plus the shallowest point of the miter at the stock start. For a reversed tube, the member's end trim is at the stock start. A piece of another length, or one already cut, is not used even when it is long enough.
- **Plain-gauge stock** packs end to end from the piece start.
- Each cut takes one kerf after it. `offcut_mm` = piece length − end of the last cut − kerf (the whole piece when unused).
- Parts that fit no piece in hand open a new piece of the catalogue length (`source: buy`). A part longer than that goes to `buy` (to order to length). Members without declared stock (head tube, BB shell, study stays) are listed in `unplanned` with their cut length.

`stock_plan.pieces` has one row per piece: `id`, `spec`, `length_mm`, `source` (`hand` or `buy`), `location`, `cuts` (`member`, `from_mm`, `to_mm` from the piece start, `reversed`) and `offcut_mm`. `stock_plan.buy` (`source: special_order`) and `stock_plan.unplanned` (`source: no_stock`) use the same row shape with one cut, `member` and its length as `to_mm`, and no id, piece length or offcut. `specs` lists the specifications in cut-list order and `kerf_mm` the kerf used. The plan is a non-consuming estimate: nothing is reserved, and the same piece never takes two overlapping cuts. `stock_csv` has one row per piece, then one per part to order and one per member without stock. In the egui app the **Cut plan** view of the workshop window takes the lengths in hand per specification (separated by semicolons) and the kerf, shows the table, and downloads the CSV or prints the same rows as an A4 PDF. The planner lives in `crates/bikecraft-stock`: the core adds `stock_plan` only with its `stock-plan` feature (on in the core CLI, off in the app), and the app sends the cut list and the typed pieces to the lazy export worker (`Job::StockPlan`), which also prints the plan and label PDFs (`Job::CutPlan`, `Job::Labels`), so none of this is in the startup download. CLI: `--stock stock.json --format stock-csv`; MCP: `stock=` and `output="stock_csv"`. The cases in `tests/fixtures/workshop_wave3/stock-240.json` are replayed by `crates/bikecraft-stock/src/lib.rs`.

## Tube-end labels (#241)

The **Cut list** view of the workshop window prints a sticker per cut tube end: one label for each cut of `cutlist.members` with its joint. A label names the tube, the end (the joint, as the miter window names it), the side for drive and non-drive members, and the cut length (`lengths.cut_mm`, else the developed length). Its ▲ 0° arrow carries the word the miter template prints at its seam origin (wrap x = 0, the upper seam, `TOP` in English): stuck with the arrow on that line, the label keeps the tube's orientation from cutting to tacking. The labels are a PDF at 1:1 on A4 sheets of 24 labels of 70 × 37 mm (3 × 8) or US Letter sheets of 10 labels of 4 × 2 in (2 × 5). A unit test in `apps/bikecraft-egui/app/src/forms/officina.rs` compares the arrow word with the template's seam word for the same end in all six languages.

## Finished-frame inspection

The report also carries the finished-frame readings of the project (#242): `inspection.design` with the current design values, `inspection.records` with each record's design, measured value, signed deviation, tolerance and result, and `inspection_csv`. In the egui app the **Inspection** view of the workshop window lists them and downloads the CSV. The readings, their datum and how records stay bound to the measured revision are in [Finished-frame inspection](frame-inspection.md).
