//! #294: every miter template in one PDF, drawn by the export worker.
//!
//! The app prepares one [`Pack`] as JSON: the contents rows in build order, the
//! project's paper choice, the interface strings, and each template's 1:1
//! geometry in millimetres (the core's `template_geometry`). This module lays the
//! templates out on the paper exactly as the single-joint PDF does (same margins,
//! 15 mm tile overlap, registration crosses and 100 mm bar), writes a contents
//! page first, and puts the project, joint, tube, end, page and tile in the header
//! of every page. The page drawing lives here, outside the startup module: the
//! browser builds load it in the export worker on the first export.
//!
//! The layout is plain SVG pages (millimetres) handed to [`crate::encode_pages`],
//! so the text uses the same DejaVu faces as every other export.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::Sheet;

/// Templates can tile over several sheets; the pack is capped here.
pub const MAX_PAGES: usize = 120;

use bikecraft_core::tile::{prints, FOOTER, LIST_LINES, LIST_STEP, MARGIN, OVERLAP, TOP};
const LINE_STEP: f64 = 1.45;

/// How many sheets the pack takes (tests and the progress card).
pub fn page_count(data: Value) -> Result<usize, String> {
    let pack: Pack =
        serde_json::from_value(data).map_err(|e| format!("Invalid miter pack: {e}"))?;
    Ok(pages(&pack)?.len())
}

/// One combined templates PDF.
pub fn encode(data: Value) -> Result<Vec<u8>, String> {
    let pack: Pack =
        serde_json::from_value(data).map_err(|e| format!("Invalid miter pack: {e}"))?;
    let pages = pages(&pack)?;
    crate::encode_pages(&pages, MAX_PAGES)
}

/// The paper, the interface strings and the rows the app sends.
#[derive(Deserialize, Serialize)]
struct Pack {
    project: String,
    #[serde(default)]
    stamp: String,
    paper: String,
    #[serde(default)]
    ink: Option<[[u8; 3]; 3]>,
    #[serde(default)]
    notes: Vec<String>,
    /// The interface language of the project: the page text below.
    language: String,
    rows: Vec<Row>,
    templates: Vec<Template>,
    /// #293: the project for the tube shop sheets, printed right after the
    /// contents page (the worker draws them; without the feature it skips them).
    #[serde(default)]
    shop_sheets: Option<ShopSheets>,
}

#[derive(Deserialize, Serialize)]
struct ShopSheets {
    document: Value,
    catalog: Value,
}

/// The page text, in the project's language. Printed output follows the
/// template PDFs the core writes, which keep their own translations too.
struct Words {
    title: &'static str,
    contents: &'static str,
    page: &'static str,
    tile: &'static str,
    print: &'static str,
    print_check: &'static str,
    align: &'static str,
    joint: &'static str,
    tube: &'static str,
    end: &'static str,
    pages: &'static str,
    status: &'static str,
    skipped: &'static str,
    range: &'static str,
    top: &'static str,
    bottom: &'static str,
    no_pages: &'static str,
    shop: &'static str,
    /// The contents rows of the cuts that have no template: bottom bracket
    /// shell, seat tube top, head tube.
    square: [&'static str; 3],
    front: &'static str,
    back: &'static str,
    asymmetric: &'static str,
}

fn words(language: &str) -> Words {
    match language {
        "en" => Words {
            title: "All miter templates 1:1",
            contents: "Contents",
            page: "Page {page} of {total}",
            tile: "Tile row {row} of {rows}, column {column} of {columns}",
            print: "Print at 100% / Actual size. Turn off Fit to page. Measure both axes before cutting.",
            print_check: "Print check: 100 mm",
            align: "Align crosses. Content overlap: {overlap} mm.",
            joint: "Joint",
            tube: "Tube",
            end: "End",
            pages: "Pages",
            status: "Status",
            skipped: "Skipped joints",
            range: "{from}–{to}",
            top: "TOP",
            bottom: "BOTTOM",
            no_pages: "—",
            shop: "Tube shop sheets: pages {range}",
            square: [
                "BB shell · Square cut · see cut list",
                "Seat tube · End 2 · Square cut",
                "Head tube · Square cut · see cut list",
            ],
            front: "FRONT",
            back: "BACK",
            asymmetric: "Asymmetric cope: put FRONT on the forward side of the tube.",
        },
        "de" => Words {
            title: "Alle Ausklinkschablonen 1:1",
            contents: "Inhalt",
            page: "Seite {page} von {total}",
            tile: "Kachel Zeile {row} von {rows}, Spalte {column} von {columns}",
            print: "Bei 100 % drucken. Nicht an die Seite anpassen. Beide Achsen vor dem Schnitt messen.",
            print_check: "Druckkontrolle: 100 mm",
            align: "Passkreuze ausrichten. Überlappung: {overlap} mm.",
            joint: "Verbindung",
            tube: "Rohr",
            end: "Ende",
            pages: "Seiten",
            status: "Status",
            skipped: "Übersprungene Verbindungen",
            range: "{from}–{to}",
            top: "OBEN",
            bottom: "UNTEN",
            no_pages: "—",
            shop: "Rohr-Werkstattzeichnungen: Seiten {range}",
            square: [
                "Tretlagergehäuse · Gerader Schnitt · siehe Zuschnittliste",
                "Sitzrohr · Ende 2 · Gerader Schnitt",
                "Steuerrohr · Gerader Schnitt · siehe Zuschnittliste",
            ],
            front: "VORN",
            back: "HINTEN",
            asymmetric: "Asymmetrische Ausklinkung: VORN auf die Vorderseite des Rohrs legen.",
        },
        "es" => Words {
            title: "Todas las plantillas de entallado 1:1",
            contents: "Contenido",
            page: "Página {page} de {total}",
            tile: "Mosaico fila {row} de {rows}, columna {column} de {columns}",
            print: "Imprime al 100 % / Tamaño real. Desactiva Ajustar a la página. Mide ambos ejes.",
            print_check: "Control de impresión: 100 mm",
            align: "Alinea las cruces. Solape del contenido: {overlap} mm.",
            joint: "Unión",
            tube: "Tubo",
            end: "Extremo",
            pages: "Páginas",
            status: "Estado",
            skipped: "Uniones omitidas",
            range: "{from}–{to}",
            top: "ARRIBA",
            bottom: "ABAJO",
            no_pages: "—",
            shop: "Planos de taller de tubos: páginas {range}",
            square: [
                "Caja de pedalier · Corte recto · ver lista de corte",
                "Tubo del sillín · Extremo 2 · Corte recto",
                "Tubo de dirección · Corte recto · ver lista de corte",
            ],
            front: "DELANTERO",
            back: "TRASERO",
            asymmetric: "Entallado asimétrico: DELANTERO va en el lado delantero del tubo.",
        },
        "fr" => Words {
            title: "Tous les gabarits de grugeage 1:1",
            contents: "Sommaire",
            page: "Page {page} sur {total}",
            tile: "Tuile ligne {row} sur {rows}, colonne {column} sur {columns}",
            print: "Imprimez à 100 % / Taille réelle. Désactivez Ajuster à la page. Mesurez les deux axes.",
            print_check: "Contrôle d’impression : 100 mm",
            align: "Alignez les croix. Chevauchement : {overlap} mm.",
            joint: "Jonction",
            tube: "Tube",
            end: "Extrémité",
            pages: "Pages",
            status: "État",
            skipped: "Jonctions ignorées",
            range: "{from}–{to}",
            top: "HAUT",
            bottom: "BAS",
            no_pages: "—",
            shop: "Fiches de coupe des tubes : pages {range}",
            square: [
                "Boîtier de pédalier · Coupe droite · voir liste de coupe",
                "Tube de selle · Extrémité 2 · Coupe droite",
                "Douille de direction · Coupe droite · voir liste de coupe",
            ],
            front: "AVANT",
            back: "ARRIÈRE",
            asymmetric: "Grugeage asymétrique : placez AVANT sur le côté avant du tube.",
        },
        "pt" => Words {
            title: "Todos os moldes de entalhe 1:1",
            contents: "Conteúdo",
            page: "Página {page} de {total}",
            tile: "Mosaico linha {row} de {rows}, coluna {column} de {columns}",
            print: "Imprima a 100 % / Tamanho real. Desative Ajustar à página. Meça os dois eixos.",
            print_check: "Controlo de impressão: 100 mm",
            align: "Alinhe as cruzes. Sobreposição: {overlap} mm.",
            joint: "Junção",
            tube: "Tubo",
            end: "Extremidade",
            pages: "Páginas",
            status: "Estado",
            skipped: "Junções ignoradas",
            range: "{from}–{to}",
            top: "CIMA",
            bottom: "BAIXO",
            no_pages: "—",
            shop: "Folhas de oficina dos tubos: páginas {range}",
            square: [
                "Caixa do movimento pedaleiro · Corte reto · ver lista de corte",
                "Tubo do selim · Extremidade 2 · Corte reto",
                "Tubo da direção · Corte reto · ver lista de corte",
            ],
            front: "FRENTE",
            back: "TRÁS",
            asymmetric: "Recorte assimétrico: FRENTE fica no lado da frente do tubo.",
        },
        _ => Words {
            title: "Tutte le dime intestature 1:1",
            contents: "Contenuti",
            page: "Pagina {page} di {total}",
            tile: "Riquadro riga {row} di {rows}, colonna {column} di {columns}",
            print: "Stampa al 100% / Dimensioni effettive. Disattiva Adatta alla pagina. Misura entrambi gli assi.",
            print_check: "Controllo stampa: 100 mm",
            align: "Allinea le croci. Sovrapposizione del contenuto: {overlap} mm.",
            joint: "Giunzione",
            tube: "Tubo",
            end: "Estremità",
            pages: "Pagine",
            status: "Stato",
            skipped: "Giunzioni saltate",
            range: "{from}–{to}",
            top: "ALTO",
            bottom: "BASSO",
            no_pages: "—",
            shop: "Schede di taglio dei tubi: pagine {range}",
            square: [
                "Scatola movimento · Taglio dritto · vedi lista di taglio",
                "Piantone · Estremità 2 · Taglio dritto",
                "Tubo sterzo · Taglio dritto · vedi lista di taglio",
            ],
            front: "ANTERIORE",
            back: "POSTERIORE",
            asymmetric: "Sgolatura asimmetrica: ANTERIORE va sul lato anteriore del tubo.",
        },
    }
}

/// One joint of the pack: every joint the window offers is a row.
#[derive(Deserialize, Serialize)]
struct Row {
    joint: String,
    tube: String,
    spec: String,
    end: String,
    status: String,
    #[serde(default)]
    reason: Option<String>,
    #[serde(default)]
    end_rows: Vec<usize>,
}

/// One template to draw, and the row it belongs to.
#[derive(Deserialize, Serialize)]
struct Template {
    row: usize,
    joint: String,
    tube: String,
    end: String,
    geometry: Geometry,
}

/// The core's `template_geometry`: 1:1 paths and their captions.
#[derive(Deserialize, Serialize)]
struct Geometry {
    width: f64,
    depth: f64,
    clock: [[[f64; 2]; 2]; 5],
    #[serde(default)]
    notes: Option<Notes>,
    #[serde(default)]
    hatching: Vec<[[f64; 2]; 2]>,
    #[serde(default)]
    tab: Vec<[[f64; 2]; 2]>,
    outer: Vec<[f64; 2]>,
    inner: Vec<[f64; 2]>,
    #[serde(default)]
    mark: Vec<[f64; 2]>,
    #[serde(default)]
    mark_caption: String,
    #[serde(default)]
    mark_at: Option<[f64; 2]>,
    #[serde(default)]
    hole_paths: Vec<Vec<[f64; 2]>>,
    #[serde(default)]
    hole_labels: Vec<HoleLabel>,
    #[serde(default)]
    hole_list: Vec<String>,
    #[serde(default)]
    flat: bool,
    /// #295: the seat tube's FRONT and BACK generators, in wrap millimetres.
    #[serde(default)]
    frame_plane: Option<FramePlane>,
    #[serde(default)]
    sides: [String; 2],
    #[serde(default)]
    header: String,
    #[serde(default)]
    direction: String,
    #[serde(default)]
    bend: Option<f64>,
}

#[derive(Deserialize, Serialize, Clone, Copy)]
struct FramePlane {
    front: f64,
    back: f64,
    asymmetric: bool,
}

#[derive(Deserialize, Serialize)]
struct Notes {
    labels: Vec<(f64, f64, f64, String)>,
    strokes: Vec<(Vec<[f64; 2]>, bool)>,
    quarters: [String; 5],
    body: String,
    tape: String,
    legend: String,
    print: String,
}
/// One printed line by a hole, not one hole: broken words are several lines,
/// each placed and clipped on its own.
#[derive(Deserialize, Serialize)]
struct HoleLabel {
    center: Option<[f64; 2]>,
    #[serde(default)]
    centered: bool,
    text: String,
    x: f64,
    y: f64,
    /// The box of the whole caption this line belongs to.
    frame: [f64; 4],
}

/// One template tile on the paper.
struct Plan {
    row: usize,
    column: usize,
    line: usize,
    columns: usize,
    lines: usize,
    origin: [f64; 2],
    has_hole: bool,
    /// The height of the list of numbered holes, above the template body.
    head: f64,
    /// The first line of a page that carries only the list, too long to share
    /// a tile with the tube.
    list_from: Option<usize>,
}

/// The list lines one page of its own takes.
fn list_room(paper: [f64; 2]) -> usize {
    ((paper[1] - TOP - 20.) / LIST_STEP) as usize
}

fn paper_size(id: &str) -> Result<[f64; 2], String> {
    match id {
        "a4" => Ok([210., 297.]),
        "a3" => Ok([297., 420.]),
        "letter" => Ok([215.9, 279.4]),
        _ => Err(format!("Unknown paper size {id}")),
    }
}

fn paper_label(id: &str) -> String {
    match id {
        "letter" => "Letter".into(),
        other => other.to_uppercase(),
    }
}

/// How many sheets `span` millimetres take at `space` per sheet.
fn count(span: f64, space: f64) -> usize {
    1 + (((span - space).max(0.) / (space - OVERLAP)).ceil() as usize).min(MAX_PAGES)
}

/// The tile plan of every template, in build order.
fn plans(pack: &Pack) -> Result<(Vec<Plan>, [f64; 2]), String> {
    let paper = paper_size(&pack.paper)?;
    let viewport = [paper[0] - 2. * MARGIN, paper[1] - TOP - FOOTER];
    let mut seen = vec![false; pack.rows.len()];
    let mut out = Vec::new();
    for template in &pack.templates {
        let Some(claimed) = seen.get_mut(template.row) else {
            return Err("Invalid miter pack: a template has no contents row.".into());
        };
        if std::mem::replace(claimed, true) {
            return Err("Invalid miter pack: two templates on one contents row.".into());
        }
        let columns = count(
            template.geometry.width
                + if template.geometry.tab.is_empty() {
                    0.
                } else {
                    10.
                },
            viewport[0],
        );
        let listed = template.geometry.hole_list.len();
        let own_pages = if listed > LIST_LINES { listed.div_ceil(list_room(paper)) } else { 0 };
        let head = if own_pages > 0 { 0. } else { LIST_STEP * listed as f64 };
        let body = viewport[1] - head;
        let lines = count(template.geometry.depth + 5., body);
        // Leave room for the contents before allocating a tile per page.
        if out.len() + columns * lines + own_pages >= MAX_PAGES {
            return Err(format!("The template pack exceeds {MAX_PAGES} pages."));
        }
        for index in 0..columns * lines {
            let (column, line) = (index % columns, index / columns);
            let origin = [
                column as f64 * (viewport[0] - OVERLAP),
                line as f64 * (body - OVERLAP),
            ];
            let has_hole = template
                .geometry
                .hole_labels
                .iter()
                .filter_map(|h| h.center)
                .any(|center| {
                    (0..2)
                        .all(|axis| (0. ..=[viewport[0], body][axis]).contains(&(center[axis] - origin[axis])))
                });
            out.push(Plan {
                row: template.row,
                column,
                line,
                columns,
                lines,
                origin,
                has_hole,
                head,
                list_from: None,
            });
        }
        for page in 0..own_pages {
            out.push(Plan {
                row: template.row,
                column: 0,
                line: 0,
                columns,
                lines,
                origin: [0.; 2],
                has_hole: false,
                head: 0.,
                list_from: Some(page * list_room(paper)),
            });
        }
    }
    Ok((out, paper))
}

/// The contents page (or pages) and every template page.
fn pages(pack: &Pack) -> Result<Vec<Sheet>, String> {
    let (plans, paper) = plans(pack)?;
    if plans.is_empty() {
        return Err("Nothing to print.".into());
    }
    let shop = shop_sheets(pack, paper);
    // A row's page numbers need the contents page count, and the contents page
    // count does not depend on the numbers themselves: lay it out once, then
    // again with the first page after it known.
    let words = words(&pack.language);
    let first = paginate(
        contents_blocks(pack, &words, &plans, 0, shop.len()),
        paper[1],
    );
    let blocks = contents_blocks(pack, &words, &plans, first.len() + 1, shop.len());
    let contents_pages = paginate(blocks, paper[1]);
    debug_assert_eq!(contents_pages.len(), first.len());
    let total = contents_pages.len() + shop.len() + plans.len();

    if total > MAX_PAGES {
        return Err(format!("The template pack exceeds {MAX_PAGES} pages."));
    }
    let ink = Ink::new(pack.ink);
    let mut sheets = Vec::with_capacity(total);
    for (index, blocks) in contents_pages.iter().enumerate() {
        sheets.push(contents_sheet(
            pack,
            &words,
            &ink,
            paper,
            index + 1,
            total,
            blocks,
        ));
    }
    #[cfg(feature = "shop-sheets")]
    for mut sheet in shop {
        crate::shop::number(&mut sheet, &pack.language, sheets.len() + 1, total);
        sheets.push(sheet);
    }
    for plan in &plans {
        let page = sheets.len() + 1;
        sheets.push(template_sheet(pack, &words, &ink, paper, plan, page, total));
    }
    Ok(sheets)
}

/// #293: the tube shop sheets on the pack's paper. They are an addition to the
/// templates: a project they cannot draw still gets its templates.
#[cfg(feature = "shop-sheets")]
fn shop_sheets(pack: &Pack, paper: [f64; 2]) -> Vec<Sheet> {
    let Some(request) = &pack.shop_sheets else {
        return Vec::new();
    };
    bikecraft_core::Resources::from_catalog(&request.catalog)
        .map_err(|error| error.message)
        .and_then(|resources| {
            crate::shop::drawings(
                &request.document,
                &resources,
                &pack.language,
                paper.map(|mm| mm as f32),
                None,
                &pack.stamp,
            )
        })
        .unwrap_or_default()
}

#[cfg(not(feature = "shop-sheets"))]
fn shop_sheets(_: &Pack, _: [f64; 2]) -> Vec<Sheet> {
    Vec::new()
}

/// "Page n of N" in the pack's words, also the shop sheets' footer.
#[cfg(feature = "shop-sheets")]
pub(crate) fn page_label(language: &str, page: usize, total: usize) -> String {
    words(language)
        .page
        .replace("{page}", &page.to_string())
        .replace("{total}", &total.to_string())
}

// ----- contents -------------------------------------------------------------------------------

/// A line of the contents page, in millimetres from the left margin.
#[derive(Clone)]
struct Line {
    x: f64,
    right: Option<f64>,
    size: f64,
    text: String,
    dim: bool,
    bold: bool,
}

impl Line {
    fn new(x: f64, size: f64, text: impl Into<String>) -> Self {
        Self {
            x,
            right: None,
            size,
            text: text.into(),
            dim: false,
            bold: false,
        }
    }
    fn right(mut self, right: f64) -> Self {
        self.right = Some(right);
        self
    }
    fn dim(mut self) -> Self {
        self.dim = true;
        self
    }
    fn bold(mut self) -> Self {
        self.bold = true;
        self
    }
    fn height(&self) -> f64 {
        self.size * LINE_STEP
    }
}

#[derive(Clone)]
struct Block {
    /// One entry per printed row; a table row has one line per column.
    rows: Vec<Vec<Line>>,
    /// The column titles, repeated when the table breaks across pages.
    table_header: bool,
    /// A table row (its header is repeated when the table continues).
    table_row: bool,
}

impl Block {
    fn line(line: Line) -> Self {
        Self {
            rows: vec![vec![line]],
            table_header: false,
            table_row: false,
        }
    }
    fn header(lines: Vec<Line>) -> Self {
        Self {
            rows: vec![lines],
            table_header: true,
            table_row: false,
        }
    }
    fn row(lines: Vec<Line>) -> Self {
        Self {
            rows: vec![lines],
            table_header: false,
            table_row: true,
        }
    }
    fn height(&self) -> f64 {
        self.rows.iter().map(|row| row_height(row)).sum()
    }
}

fn row_height(row: &[Line]) -> f64 {
    row.iter().map(Line::height).fold(0., f64::max)
}

/// Split `text` into lines of at most `width` millimetres.
pub(crate) fn wrap(text: &str, width: f64, size: f64) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let next = if line.is_empty() {
            word.to_string()
        } else {
            format!("{line} {word}")
        };
        if text_width(&next, size) <= width {
            line = next;
            continue;
        }
        if !line.is_empty() {
            lines.push(std::mem::take(&mut line));
        }
        if text_width(word, size) <= width {
            line = word.to_string();
        } else {
            // A word longer than the column: break it.
            let mut piece = String::new();
            for c in word.chars() {
                if text_width(&format!("{piece}{c}"), size) > width && !piece.is_empty() {
                    lines.push(std::mem::take(&mut piece));
                }
                piece.push(c);
            }
            line = piece;
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// A rough DejaVu Sans advance width: enough to keep text inside its column.
fn text_width(text: &str, size: f64) -> f64 {
    text.chars()
        .map(|c| if c.is_whitespace() { 0.3 } else { 0.55 })
        .sum::<f64>()
        * size
}

/// Left edges of the table's columns: joint, tube (name and section), end,
/// pages (right-aligned) and status.
fn columns(paper: [f64; 2]) -> [f64; 5] {
    let width = paper[0] - 2. * MARGIN;
    [
        MARGIN,
        MARGIN + 0.35 * width,
        MARGIN + 0.63 * width,
        MARGIN + 0.79 * width,
        MARGIN + 0.88 * width,
    ]
}

fn contents_blocks(
    pack: &Pack,
    words: &Words,
    plans: &[Plan],
    after_contents: usize,
    shop_pages: usize,
) -> Vec<Block> {
    let paper = paper_size(&pack.paper).expect("validated paper");
    let [x0, x1, x2, x3, x4] = columns(paper);
    let width = paper[0] - 2. * MARGIN;
    // Pages of each row: its template's first page and tile count.
    let mut first_page = vec![None; pack.rows.len()];
    let mut page_count = vec![0usize; pack.rows.len()];
    let mut next = after_contents + shop_pages;
    for plan in plans {
        first_page[plan.row].get_or_insert(next);
        page_count[plan.row] += 1;
        next += 1;
    }
    let mut blocks = Vec::new();
    if pack.shop_sheets.is_some() {
        for label in words.square {
            blocks.push(Block::line(Line::new(x0, 3.2, label)));
        }
    }
    if shop_pages > 0 {
        let range = if shop_pages == 1 {
            after_contents.to_string()
        } else {
            words
                .range
                .replace("{from}", &after_contents.to_string())
                .replace("{to}", &(after_contents + shop_pages - 1).to_string())
        };
        blocks.push(Block::line(
            Line::new(x0, 3.2, words.shop.replace("{range}", &range)).bold(),
        ));
        blocks.push(Block::line(Line::new(x0, 2.4, "")));
    }
    blocks.push(Block::header(vec![
        Line::new(x0, 3.2, words.joint).dim().bold(),
        Line::new(x1, 3.2, words.tube).dim().bold(),
        Line::new(x2, 3.2, words.end).dim().bold(),
        Line::new(x3, 3.2, words.pages).right(x4 - 2.).dim().bold(),
        Line::new(x4, 3.2, words.status).dim().bold(),
    ]));
    for (index, row) in pack.rows.iter().enumerate() {
        let pages = match (first_page[index], page_count[index]) {
            (None, _) => words.no_pages.to_string(),
            (Some(first), 1) => first.to_string(),
            (Some(first), count) => words
                .range
                .replace("{from}", &first.to_string())
                .replace("{to}", &(first + count - 1).to_string()),
        };
        let columns = [
            (x0, x1, row.joint.as_str()),
            (x1, x2, &row.tube),
            (x2, x3, &row.end),
            (x4, width + MARGIN, &row.status),
        ];
        // A drill row may refer to both ends. Point only to tiles carrying a centre.
        let page_line = |text| Line::new(x3, 3.2, text).right(x4 - 2.);
        let mut block = Block::row(vec![page_line(pages)]);
        if !row.end_rows.is_empty() {
            block.rows = plans
                .iter()
                .enumerate()
                .filter(|(_, p)| p.has_hole && row.end_rows.contains(&p.row))
                .map(|(i, _)| vec![page_line((after_contents + shop_pages + i).to_string())])
                .collect();
        }
        for (x, right, cell) in columns {
            // Leave extra space for wide capitals and arrows in the joint name.
            let gutter = if x == x0 { 6. } else { 3. };
            let mut lines = wrap(cell, right - x - gutter, 3.2);
            if x == x1 && row.spec != words.no_pages {
                lines.extend(wrap(&row.spec, right - x - 3., 3.2));
            }
            for (i, s) in lines.into_iter().enumerate() {
                if i == block.rows.len() {
                    block.rows.push(Vec::new());
                }
                block.rows[i].push(Line::new(x, 3.2, s));
            }
        }
        blocks.push(block);
    }
    // Skipped joints each with their reason in plain words.
    let skipped: Vec<&Row> = pack
        .rows
        .iter()
        .filter(|row| row.reason.is_some())
        .collect();
    if !skipped.is_empty() {
        blocks.push(Block::line(Line::new(x0, 2.4, "")));
        blocks.push(Block::line(Line::new(x0, 3.6, words.skipped).bold()));
        for row in skipped {
            blocks.push(Block::line(Line::new(x0, 3.2, row.joint.clone()).bold()));
            for line in wrap(row.reason.as_deref().unwrap_or_default(), width, 3.2) {
                blocks.push(Block::line(Line::new(x0, 3.2, line).dim()));
            }
        }
    }
    for note in &pack.notes {
        blocks.extend(
            wrap(note, width, 3.2)
                .into_iter()
                .map(|line| Block::line(Line::new(x0, 3.2, line))),
        );
    }
    blocks
}

/// Split the blocks into pages, repeating the table header after a page break.
fn paginate(blocks: Vec<Block>, paper_height: f64) -> Vec<Vec<Block>> {
    let body = paper_height - 82.;
    let table_header = blocks.iter().find(|block| block.table_header).cloned();
    let mut pages: Vec<Vec<Block>> = vec![Vec::new()];
    let mut used = 0f64;
    for block in blocks {
        if used > 0. && used + block.height() > body {
            pages.push(Vec::new());
            used = 0.;
            if block.table_row {
                if let Some(header) = &table_header {
                    used += header.height();
                    pages.last_mut().expect("a page").push(header.clone());
                }
            }
        }
        used += block.height();
        pages.last_mut().expect("a page").push(block);
    }
    pages
}

/// What every page header needs: the pack, its language, the ink and the paper.
struct Page<'a> {
    pack: &'a Pack,
    words: &'a Words,
    ink: &'a Ink,
    paper: [f64; 2],
}

fn contents_sheet(
    pack: &Pack,
    words: &Words,
    ink: &Ink,
    paper: [f64; 2],
    page: usize,
    total: usize,
    blocks: &[Block],
) -> Sheet {
    let mut svg = String::new();
    root(&mut svg, paper);
    let title = if page == 1 {
        words.title.to_string()
    } else {
        words.contents.to_string()
    };
    header(
        &mut svg,
        &Page {
            pack,
            words,
            ink,
            paper,
        },
        &title,
        page,
        total,
    );
    let mut y = 44.;
    for block in blocks {
        for row in &block.rows {
            let baseline = y + row.iter().map(|line| line.size).fold(0., f64::max);
            for line in row {
                let color = if line.dim {
                    ink.dim.as_str()
                } else {
                    ink.text.as_str()
                };
                draw_text(&mut svg, line, baseline, color);
            }
            y += row_height(row);
        }
    }
    footer_note(&mut svg, ink, paper, words.print);
    bar(&mut svg, ink, paper, words.print_check);
    svg.push_str("</g></svg>");
    Sheet {
        svg,
        page_mm: [paper[0] as f32, paper[1] as f32],
    }
}

/// The first two lines of every page: the title, the project, the paper and the
/// page number of the pack.
fn header(svg: &mut String, page: &Page, title: &str, number: usize, total: usize) {
    let right = page.paper[0] - MARGIN;
    folio(
        svg, page.pack, page.words, page.ink, page.paper, number, total,
    );
    svg.push_str(&format!(
        r#"<text x="{MARGIN}" y="17" font-size="4.6" fill="{}">{}</text>"#,
        page.ink.text,
        esc(title)
    ));
    let project = format!("{} · {}", page.pack.project, paper_label(&page.pack.paper));
    for (i, line) in wrap(&project, right - MARGIN, 3.6).iter().enumerate() {
        draw_text(
            svg,
            &Line::new(MARGIN, 3.6, line),
            24. + 5. * i as f64,
            &page.ink.text,
        );
    }
    svg.push_str(&format!(
        r#"<text x="{right}" y="17" font-size="5.2" fill="{}" text-anchor="end">1:1</text>"#,
        page.ink.text
    ));
}

fn folio(
    svg: &mut String,
    pack: &Pack,
    words: &Words,
    ink: &Ink,
    paper: [f64; 2],
    page: usize,
    total: usize,
) {
    let n = words
        .page
        .replace("{page}", &page.to_string())
        .replace("{total}", &total.to_string());
    let text = format!("{} · {} · {n}", pack.project, pack.stamp);
    for (i, line) in wrap(&text, paper[0] - 126., 3.2).iter().enumerate() {
        draw_text(
            svg,
            &Line::new(115., 3.2, line),
            paper[1] - 20. + 4. * i as f64,
            &ink.text,
        );
    }
}

fn template_sheet(
    pack: &Pack,
    words: &Words,
    ink: &Ink,
    paper: [f64; 2],
    plan: &Plan,
    page: usize,
    total: usize,
) -> Sheet {
    let template = pack
        .templates
        .iter()
        .find(|t| t.row == plan.row)
        .expect("a template for the plan");
    let mut svg = String::new();
    root(&mut svg, paper);
    let right = paper[0] - MARGIN;
    folio(&mut svg, pack, words, ink, paper, page, total);
    let mut sub = paper_label(&pack.paper);
    if plan.columns * plan.lines > 1 && plan.list_from.is_none() {
        let tile = words
            .tile
            .replace("{row}", &(plan.line + 1).to_string())
            .replace("{rows}", &plan.lines.to_string())
            .replace("{column}", &(plan.column + 1).to_string())
            .replace("{columns}", &plan.columns.to_string());
        sub.push_str(&format!(" · {tile}"));
    }
    let geometry = &template.geometry;
    if let Some(notes) = &geometry.notes {
        for (x, y, size, s) in &notes.labels {
            let mut line = Line::new(*x, *size * 25.4 / 72., s);
            line.bold = *size >= 14.;
            draw_text(&mut svg, &line, *y, &ink.text);
        }
        for (points, ghost) in &notes.strokes {
            path(
                &mut svg,
                points,
                &ink.text,
                0.45,
                if *ghost { "1.5 1" } else { "" },
            );
        }
        draw_text(&mut svg, &Line::new(MARGIN, 3.2, &sub), 65.5, &ink.text);
    } else {
        draw_text(
            &mut svg,
            &Line::new(MARGIN, 4.2, &pack.project),
            17.,
            &ink.text,
        );
        let title = format!("{} · {} · {}", template.joint, template.tube, template.end);
        for (i, line) in wrap(&title, right - MARGIN, 3.6).iter().enumerate() {
            draw_text(
                &mut svg,
                &Line::new(MARGIN, 3.6, line),
                25. + i as f64 * 5.,
                &ink.text,
            );
        }
        draw_text(&mut svg, &Line::new(MARGIN, 3.2, &sub), 36., &ink.text);
    }
    if let Some(from) = plan.list_from {
        for (i, line) in template.geometry.hole_list.iter().skip(from).take(list_room(paper)).enumerate() {
            draw_text(&mut svg, &Line::new(MARGIN, 3.2, line), TOP - 6. + LIST_STEP * i as f64, &ink.text);
        }
        svg.push_str("</g></svg>");
        return Sheet { svg, page_mm: [paper[0] as f32, paper[1] as f32] };
    }
    // The list of numbered holes opens its own space above the body.
    let top = TOP + plan.head;
    let viewport = [paper[0] - 2. * MARGIN, paper[1] - top - FOOTER];
    svg.push_str(&format!(
        r#"<defs><clipPath id="sheet"><rect x="{}" y="{top}" width="{:.3}" height="{:.3}"/></clipPath></defs>"#,
        MARGIN - 0.3, viewport[0] + 0.6, viewport[1]
    ));
    let map = |[x, y]: [f64; 2]| [MARGIN + x - plan.origin[0], top + y - plan.origin[1]];
    svg.push_str(r#"<g clip-path="url(#sheet)" fill="none">"#);
    for (lines, color) in [(&geometry.hatching, "#d9d9d9"), (&geometry.tab, "#969696")] {
        for line in lines {
            path(&mut svg, &line.map(map), color, 0.25, "");
        }
    }
    // The development's clock lines, the socket mark, the cut and the hole wraps.
    if !geometry.flat {
        for (i, line) in geometry.clock.iter().enumerate() {
            if i == 0 || i == 4 {
                path(&mut svg, &line.map(map), &ink.text, 0.6, "");
            } else {
                path(&mut svg, &line.map(map), &ink.dim, 0.27, "4 1.5");
            }
        }
        if let Some(at) = geometry.bend {
            path(
                &mut svg,
                &[[0., at], [geometry.width, at]].map(map),
                &ink.mark,
                0.35,
                "3 1",
            );
        }
    }
    path(
        &mut svg,
        &geometry.outer.iter().copied().map(map).collect::<Vec<_>>(),
        &ink.text,
        0.27,
        "",
    );
    path(
        &mut svg,
        &geometry.inner.iter().copied().map(map).collect::<Vec<_>>(),
        &ink.text,
        0.27,
        "1.5 1",
    );
    if !geometry.mark.is_empty() {
        path(
            &mut svg,
            &geometry.mark.iter().copied().map(map).collect::<Vec<_>>(),
            &ink.mark,
            0.27,
            "4 1 1 1",
        );
    }
    for outline in &geometry.hole_paths {
        path(
            &mut svg,
            &outline.iter().copied().map(map).collect::<Vec<_>>(),
            &ink.text,
            0.27,
            "",
        );
    }
    for label in &geometry.hole_labels {
        let [x, y] = map([label.x, label.y]);
        if prints(label.frame, plan.origin, viewport) {
            // Where the layout checked it: no clamp moves it after.
            let anchor = if label.centered { r#" text-anchor="middle""# } else { "" };
            svg.push_str(&format!(
                r#"<text x="{x:.3}" y="{y:.3}"{anchor} font-size="3.2" fill="{}">{}</text>"#,
                ink.mark,
                esc(&label.text)
            ));
        }
    }
    if let Some(at) = geometry.mark_at {
        let y = top + at[1] - plan.origin[1];
        let width = 0.65 * 3.2 * geometry.mark_caption.chars().count() as f64;
        if prints([2., at[1] - 4.2, 2. + width, at[1]], [0., plan.origin[1]], viewport) {
            svg.push_str(&format!(
                r#"<text x="{:.3}" y="{:.3}" font-size="3.2" fill="{}">{}</text>"#,
                MARGIN + 2.,
                y + 1.,
                ink.mark,
                esc(&geometry.mark_caption)
            ));
        }
    }
    // #295: the seat tube's frame-plane generators, as on the single template.
    if let Some(plane) = geometry.frame_plane {
        for x in [plane.front, plane.back] {
            path(
                &mut svg,
                &[[x, 0.], [x, geometry.depth]].map(map),
                &ink.mark,
                0.4,
                "",
            );
        }
    }
    svg.push_str("</g>");
    // Above the body, so outside its clip.
    if plan.head > 0. {
        for (i, line) in geometry.hole_list.iter().enumerate() {
            draw_text(&mut svg, &Line::new(MARGIN, 3.2, line), TOP - 6. + LIST_STEP * i as f64, &ink.text);
        }
    }
    if let Some(notes) = &geometry.notes {
        if !geometry.flat {
            let bottom = map([0., geometry.depth + 5.])[1].min(top + viewport[1]);
            for (i, (line, word)) in geometry.clock.iter().zip(&notes.quarters).enumerate() {
                let step = if i % 2 == 1 && geometry.width < 82. {
                    3.5
                } else {
                    0.
                };
                for (p, y) in [(line[0], top - 2. - step), (line[1], bottom + 4. + step)] {
                    let [x, _] = map(p);
                    if (MARGIN - 0.01..=right + 0.01).contains(&x) {
                        let place = (x - text_width(word, 3.2) / 2.)
                            .clamp(if y > top { 11. } else { 7. }, right - 10.);
                        draw_text(&mut svg, &Line::new(place, 3.2, word), y, &ink.text);
                    }
                }
            }
            let y = bottom + 10.;
            if plan.column + 1 == plan.columns && plan.line + 1 == plan.lines {
                let x = map([geometry.width, 0.])[0].clamp(64., right - 24.);
                draw_text(&mut svg, &Line::new(x, 3.2, &notes.tape), y + 6., &ink.text);
            }
            path(
                &mut svg,
                &[
                    [16., y],
                    [16., y + 8.],
                    [14., y + 6.],
                    [16., y + 8.],
                    [18., y + 6.],
                ],
                &ink.text,
                0.6,
                "",
            );
            draw_text(
                &mut svg,
                &Line::new(20., 3.5, &notes.body),
                y + 6.,
                &ink.text,
            );
            for (i, line) in wrap(&notes.legend, right - MARGIN, 3.2).iter().enumerate() {
                draw_text(
                    &mut svg,
                    &Line::new(MARGIN, 3.2, line),
                    paper[1] - 36. + i as f64 * 4.,
                    &ink.text,
                );
            }
        }
        footer_note(
            &mut svg,
            ink,
            paper,
            if notes.print.is_empty() {
                words.print
            } else {
                &notes.print
            },
        );
    } else {
        if geometry.frame_plane.is_some_and(|plane| plane.asymmetric) {
            svg.push_str(&format!(
            r#"<text x="{MARGIN}" y="40" font-size="3.4" fill="{}" font-weight="bold">{}</text>"#,
            ink.mark,
            esc(words.asymmetric)
        ));
        }
        // Orientation labels, on each tile: FRONT/BACK on a seat tube.
        let [first, middle] = if geometry.frame_plane.is_some() {
            [words.front, words.back]
        } else {
            [words.top, words.bottom]
        };
        if !geometry.flat {
            svg.push_str(&format!(r#"<text x="{MARGIN}" y="37" font-size="3.2" fill="{}">{}</text><text x="{MARGIN}" y="{}" font-size="3.2" fill="{}">↓ {}</text>"#,ink.text,esc(&geometry.header),paper[1]-7.,ink.text,esc(&geometry.direction)));
            let zero = format!("{first} 0°");
            for (index, label) in [
                (0, zero.as_str()),
                (1, &geometry.sides[0]),
                (2, middle),
                (3, &geometry.sides[1]),
                (4, first),
            ] {
                let x = MARGIN + geometry.clock[index][0][0] - plan.origin[0];
                if (MARGIN..MARGIN + viewport[0]).contains(&x) {
                    svg.push_str(&format!(
                        r#"<text x="{:.3}" y="{:.3}" font-size="3" fill="{}">{}</text>"#,
                        x.clamp(MARGIN, paper[0] - MARGIN - 14.),
                        top - if index % 2 == 0 { 1. } else { 5. },
                        ink.dim,
                        esc(label)
                    ));
                }
            }
        }
    }
    // Crosses where the next tile repeats, so neighbouring sheets line up.
    if plan.columns * plan.lines > 1 {
        svg.push_str(&format!(r#"<g stroke="{}" stroke-width="0.27">"#, ink.mark));
        for [x, y] in tile_marks(plan, viewport).into_iter().map(map) {
            svg.push_str(&format!(
                r#"<path d="M{:.3} {y:.3} h4 M{x:.3} {:.3} v4"/>"#,
                x - 2.,
                y - 2.
            ));
        }
        svg.push_str("</g>");
        let note = words.align.replace("{overlap}", &format!("{OVERLAP:.0}"));
        svg.push_str(&format!(
            r#"<text x="{MARGIN}" y="{:.3}" font-size="3.2" fill="{}">{}</text>"#,
            paper[1] - 40.5,
            ink.dim,
            esc(&note)
        ));
    }
    bar(&mut svg, ink, paper, words.print_check);
    svg.push_str("</g></svg>");
    Sheet {
        svg,
        page_mm: [paper[0] as f32, paper[1] as f32],
    }
}

/// The registration crosses of a tile, in template coordinates.
fn tile_marks(plan: &Plan, viewport: [f64; 2]) -> Vec<[f64; 2]> {
    let [x, y] = plan.origin;
    let [w, h] = viewport;
    let mut marks = Vec::new();
    for edge in [
        plan.column.checked_sub(1).map(|_| x),
        (plan.column + 1 < plan.columns).then_some(x + w - OVERLAP),
    ]
    .into_iter()
    .flatten()
    {
        marks.extend([
            [edge + OVERLAP / 2., y + 6.],
            [edge + OVERLAP / 2., y + h - 6.],
        ]);
    }
    for edge in [
        plan.line.checked_sub(1).map(|_| y),
        (plan.line + 1 < plan.lines).then_some(y + h - OVERLAP),
    ]
    .into_iter()
    .flatten()
    {
        marks.extend([
            [x + 6., edge + OVERLAP / 2.],
            [x + w - 6., edge + OVERLAP / 2.],
        ]);
    }
    marks
}

// ----- drawing --------------------------------------------------------------------------------

struct Ink {
    text: String,
    dim: String,
    mark: String,
}

impl Ink {
    fn new(palette: Option<[[u8; 3]; 3]>) -> Self {
        let [text, dim, mark] =
            palette.unwrap_or([[0x17, 0x2d, 0x26], [0x6c, 0x77, 0x71], [0x1d, 0x4f, 0x91]]);
        Self {
            text: hex(text),
            dim: hex(dim),
            mark: hex(mark),
        }
    }
}

fn hex([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

fn root(svg: &mut String, [w, h]: [f64; 2]) {
    svg.push_str(&format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}mm" height="{h}mm" viewBox="0 0 {w} {h}"><rect width="100%" height="100%" fill="white"/><g font-family="DejaVu Sans">"#
    ));
}

fn draw_text(svg: &mut String, line: &Line, y: f64, color: &str) {
    let (anchor, x) = match line.right {
        Some(right) => (" text-anchor=\"end\"", right),
        None => ("", line.x),
    };
    let weight = if line.bold {
        r#" font-weight="bold" stroke="currentColor" stroke-width=".11""#
    } else {
        ""
    };
    svg.push_str(&format!(
        r#"<text x="{x:.3}" y="{y:.3}" font-size="{:.2}" fill="{color}"{anchor}{weight}>{}</text>"#,
        line.size,
        esc(&line.text)
    ));
}

/// A polyline in page millimetres.
pub(crate) fn path(svg: &mut String, points: &[[f64; 2]], color: &str, width: f64, dash: &str) {
    if points.len() < 2 {
        return;
    }
    let mut d = String::new();
    for (index, [x, y]) in points.iter().enumerate() {
        if index == 0 {
            d.push_str(&format!("M{x:.3} {y:.3}"));
        } else {
            d.push_str(&format!(" L{x:.3} {y:.3}"));
        }
    }
    let dash = if dash.is_empty() {
        String::new()
    } else {
        format!(r#" stroke-dasharray="{dash}""#)
    };
    svg.push_str(&format!(
        r#"<path d="{d}" fill="none" stroke="{color}" stroke-width="{width}"{dash}/>"#
    ));
}

/// The print note at the bottom of a contents page.
fn footer_note(svg: &mut String, ink: &Ink, paper: [f64; 2], note: &str) {
    svg.push_str(&format!(
        r#"<text x="{MARGIN}" y="{:.3}" font-size="3.6" fill="{}">{}</text>"#,
        paper[1] - 26.,
        ink.text,
        esc(note)
    ));
}

/// The 100 mm check on every sheet.
fn bar(svg: &mut String, ink: &Ink, paper: [f64; 2], label: &str) {
    let y = paper[1] - 19.;
    svg.push_str(&format!(
        r#"<path d="M8 {y} v-100 h2 h-4" stroke="{}" stroke-width=".35" fill="none"/>"#,
        ink.text
    ));
    svg.push_str(&format!(
        r#"<path d="M8 {y:.3} h100 M8 {:.3} v4 M{:.3} {:.3} v4" stroke="{}" stroke-width="0.25" fill="none"/>"#,
        y - 2.,
        108.,
        y - 2.,
        ink.text
    ));
    svg.push_str(&format!(
        r#"<text x="{MARGIN}" y="{:.3}" font-size="3.2" fill="{}">{}</text>"#,
        paper[1] - 12.,
        ink.text,
        esc(label)
    ));
}

pub(crate) fn esc(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn geometry(width: f64, depth: f64) -> Geometry {
        Geometry {
            width,
            depth,
            notes: None,
            hatching: vec![],
            tab: vec![],
            clock: std::array::from_fn(|i| {
                let x = width * i as f64 / 4.;
                [[x, 0.], [x, depth]]
            }),
            outer: vec![[0., 0.], [width, 0.], [width, depth]],
            inner: vec![[0., 2.], [width, 2.]],
            mark: Vec::new(),
            mark_caption: String::new(),
            mark_at: None,
            hole_paths: Vec::new(),
            hole_labels: Vec::new(),
            hole_list: Vec::new(),
            flat: false,
            frame_plane: None,
            sides: Default::default(),
            header: String::new(),
            direction: String::new(),
            bend: None,
        }
    }

    fn pack(paper: &str, templates: Vec<(f64, f64)>) -> Pack {
        let rows = (0..templates.len())
            .map(|index| Row {
                joint: format!("Joint {index}"),
                tube: "Top tube".into(),
                spec: "Ø 31.8 × 0.9 mm".into(),
                end: "Head tube end".into(),
                status: "Ready".into(),
                end_rows: vec![],
                reason: None,
            })
            .chain(std::iter::once(Row {
                joint: "Seatstay → dropout".into(),
                tube: "Left seatstay".into(),
                spec: "Ø 14 × 0.7 mm".into(),
                end: "Dropout end".into(),
                status: "Skipped".into(),
                end_rows: vec![],
                reason: Some("The miter is incomplete. Check the mating cylinder.".into()),
            }))
            .collect();
        let templates = templates
            .into_iter()
            .enumerate()
            .map(|(index, (width, depth))| Template {
                row: index,
                joint: format!("Joint {index}"),
                tube: "Top tube".into(),
                end: "Head tube end".into(),
                geometry: geometry(width, depth),
            })
            .collect();
        Pack {
            project: "Albarda M".into(),
            stamp: String::new(),
            paper: paper.into(),
            ink: None,
            notes: Vec::new(),
            language: "en".into(),
            rows,
            templates,
            shop_sheets: None,
        }
    }

    /// Round 20, S9: a braze mark's number by the seam prints where the layout
    /// checked it, not where a clamp would move it.
    #[test]
    fn a_caption_by_the_seam_prints_where_it_was_checked() {
        let mut pack = pack("a4", vec![(100., 80.)]);
        pack.templates[0].geometry.hole_labels =
            vec![HoleLabel { center: None, centered: true, text: "7".into(), x: 1.8, y: 40., frame: [0.7, 37., 2.9, 41.] }];
        let svg: String = pages(&pack).unwrap().iter().map(|page| page.svg.as_str()).collect();
        let tag = svg.split("<text ").find(|t| t.contains(">7</text>")).expect("the number is drawn");
        assert!(tag.starts_with(&format!(r#"x="{:.3}""#, MARGIN + 1.8)), "{tag}");
    }

    /// F-R16-01: the contents table's headers, as drawn, stand apart.
    #[test]
    fn the_contents_table_s_headers_stand_apart_in_every_language() {
        use crate::header_tests::{apart, drawn};
        for language in ["it", "en", "de", "es", "fr", "pt"] {
            for paper in ["a4", "a3", "letter"] {
                let mut pack = pack(paper, vec![(100., 80.)]);
                pack.language = language.into();
                let words = words(language);
                let titles = [words.joint, words.tube, words.end, words.pages, words.status];
                let texts = drawn(&pages(&pack).unwrap()[0]);
                // The header is the first line that holds them all.
                let top = texts.iter().find(|t| t.0 == words.joint).unwrap().1;
                let head: Vec<_> = texts.iter().filter(|t| t.1[1] < top[3] && top[1] < t.1[3]).collect();
                assert!(titles.iter().all(|title| head.iter().any(|t| t.0 == *title)), "{language} {paper}: {head:?}");
                apart(&head, paper_size(paper).unwrap()[0] - MARGIN, &format!("{language} {paper}"));
            }
        }
    }

    #[test]
    fn italian_drive_side_rows_keep_diameter_wall_and_unit_together() {
        for paper in ["a4", "letter"] {
            let mut pack = pack(paper, vec![(120., 90.); 4]);
            pack.language = "it".into();
            for (i, row) in pack.rows[..4].iter_mut().enumerate() {
                let stay = if i < 2 { "basso" } else { "alto" };
                row.tube = format!("Fodero {stay} destro (saldato e rifinito)");
                row.spec = if i < 2 {
                    "Ø 19 × 0,9 mm"
                } else {
                    "Ø 16 × 0,8 mm"
                }
                .into();
            }
            let index = &pages(&pack).unwrap()[0].svg;
            for spec in ["Ø 19 × 0,9 mm", "Ø 16 × 0,8 mm"] {
                assert_eq!(
                    index.matches(&format!(">{spec}<")).count(),
                    2,
                    "{paper} {spec}"
                );
            }
        }
    }

    #[test]
    fn merged_drill_row_points_to_the_tile_with_the_cross() {
        let mut pack = pack("a4", vec![(120., 250.)]);
        let row = &mut pack.rows[1];
        row.end_rows = vec![0];
        row.status = "On end wrap".into();
        row.reason = None;
        pack.templates[0].geometry.hole_labels.push(HoleLabel {
            center: Some([30., 210.]),
            centered: false,
            text: "Port".into(),
            x: 40.,
            y: 205.,
            frame: [40., 202., 60., 206.],
        });
        // A brazing position on the first tile is not a drilling target.
        pack.templates[0].geometry.hole_labels.push(
            serde_json::from_str(r#"{"text":"R +20.0 deg","x":30,"y":110,"centered":true,"frame":[30,107,80,111]}"#)
                .unwrap(),
        );
        let sheets = pages(&pack).unwrap();
        assert!(sheets[0].svg.contains(">3<"));
        assert!(!sheets[0].svg.contains(">2<"));
        assert!(sheets[1].svg.contains("R +20.0 deg"));
        assert!(sheets[2].svg.contains("Port"));
    }

    /// N9: `hole_labels` are printed lines. A caption of two lines across the
    /// edge of a sheet prints both, and the list of numbered holes is above
    /// the body of every sheet.
    #[test]
    fn a_caption_across_a_sheet_edge_prints_every_line_beside_the_list() {
        let mut pack = pack("a4", vec![(120., 250.)]);
        let geometry = &mut pack.templates[0].geometry;
        for (text, y) in [("First line", 150.), ("Second line", 154.)] {
            geometry.hole_labels.push(HoleLabel {
                center: Some([30., 145.]),
                centered: false,
                text: text.into(),
                x: 40.,
                y,
                frame: [40., 147.6, 75., 155.],
            });
        }
        geometry.hole_list = vec!["1 = a listed hole".into()];
        let sheets = pages(&pack).unwrap();
        let tiles = &sheets[1..];
        assert!(tiles.len() > 1);
        // Its lines are together: the tile that holds the caption whole has both.
        let has = |line: &str| tiles.iter().map(|sheet| sheet.svg.contains(line)).collect::<Vec<_>>();
        assert!(has("First line").contains(&true));
        assert_eq!(has("First line"), has("Second line"));
        assert!(tiles.iter().all(|sheet| sheet.svg.contains("1 = a listed hole")));
        assert!(tiles.iter().all(|sheet| sheet.svg.contains(r#"y="84" width="#)), "the body starts under the list");
    }

    #[test]
    fn contents_is_the_first_page_and_page_numbers_match_the_tiles() {
        let pack = pack("a4", vec![(120., 90.), (400., 250.)]);
        let pages = pages(&pack).unwrap();
        // A4: the 400 mm template takes 3 columns and the 300 mm one 2 rows.
        assert_eq!(pages.len(), 1 + 1 + 6);
        assert!(pages[0].svg.contains("All miter templates 1:1"));
        assert!(pages[0]
            .svg
            .contains("Print at 100% / Actual size. Turn off Fit to page."));
        assert!(pages[0].svg.contains("Seatstay → dropout"));
        assert!(pages[0].svg.contains("The miter is incomplete."));
        assert!(pages[0].svg.contains("Ø 31.8 × 0.9 mm"));
        // The small template is page 2; the tiled one takes pages 3–8.
        assert!(pages[1].svg.contains("Page 2 of 8"), "{}", pages[1].svg);
        assert!(
            pages[0].svg.contains(">2<"),
            "the small template's page: {}",
            pages[0].svg
        );
        assert!(pages[0].svg.contains("3–8"));
        assert!(pages[7].svg.contains("Page 8 of 8"));
        assert!(pages[2].svg.contains("Tile row 1 of 2, column 1 of 3"));
        assert!(pages[3].svg.contains("column 2 of 3"));
        // The registration crosses meet at their centre (the single PDF's shape).
        assert!(
            pages[2].svg.contains("M188.500 86.000 h4"),
            "{}",
            pages[2].svg
        );
        assert!(pages[2].svg.contains("M190.500 84.000 v4"));
        assert!(pages[1].svg.contains("Top tube"));
        assert!(pages[1].svg.contains("Head tube end"));
    }

    #[test]
    fn a3_needs_fewer_tiles_and_every_page_keeps_the_100_mm_check() {
        let a4 = pages(&pack("a4", vec![(400., 250.)])).unwrap();
        let a3 = pages(&pack("a3", vec![(400., 250.)])).unwrap();
        assert!(
            a3.len() < a4.len(),
            "A3 {} pages, A4 {}",
            a3.len(),
            a4.len()
        );
        for (index, sheet) in a4.iter().chain(&a3).enumerate() {
            assert!(
                sheet.svg.contains(r#"d="M8 "#) && sheet.svg.contains(" h100"),
                "page {}: 100 mm bar",
                index + 1
            );
            assert!(sheet.svg.contains("Print check: 100 mm"));
        }
        // The sheet is exactly the paper: that is what keeps 1:1 printing.
        assert!(a4[0].svg.contains(r#"width="210mm" height="297mm""#));
        assert!(a3[0].svg.contains(r#"width="297mm" height="420mm""#));
    }

    /// #293 in #294: the tube shop sheets follow the contents page, which
    /// lists them, and the template pages shift after them.
    #[cfg(feature = "shop-sheets")]
    #[test]
    fn shop_sheets_follow_the_contents_and_shift_the_template_pages() {
        let mut pack = pack("a4", vec![(400., 250.)]);
        let catalog = include_str!("../../../src/bikecraft/data/catalog.json");
        let document = include_str!("../../../tests/fixtures/core_contract/v1/dropout_miters.json");
        pack.shop_sheets = Some(ShopSheets {
            document: serde_json::from_str(document).unwrap(),
            catalog: serde_json::from_str(catalog).unwrap(),
        });
        let sheets = pages(&pack).unwrap();
        let shop = sheets.len() - 1 - 6;
        assert!(shop >= 2, "{shop} shop sheets");
        let total = sheets.len();
        let range = |from: usize, to: usize| format!("{from}–{to}");
        assert!(sheets[0]
            .svg
            .contains(&format!("Tube shop sheets: pages {}", range(2, shop + 1))));
        assert!(
            sheets[0].svg.contains(&range(shop + 2, total)),
            "template pages"
        );
        assert!(sheets[1].svg.contains("shop-100mm"));
        assert!(sheets[1].svg.contains(&format!("Page 2 of {total}")));
        assert!(sheets[shop + 1]
            .svg
            .contains(&format!("Page {} of {total}", shop + 2)));
        assert!(sheets[total - 1]
            .svg
            .contains(&format!("Page {total} of {total}")));
        assert!(crate::encode_pages(&sheets, MAX_PAGES)
            .unwrap()
            .starts_with(b"%PDF-"));
        // An empty legacy specification is a valid default frame. Use an unsupported
        // document version to exercise the fallback to template pages alone.
        pack.shop_sheets.as_mut().unwrap().document["schema_version"] = serde_json::json!(0);
        assert_eq!(pages(&pack).unwrap().len(), 1 + 6);
    }

    /// The square cuts have no template: the contents page names them in the
    /// project's language.
    #[cfg(feature = "shop-sheets")]
    #[test]
    fn square_cuts_are_listed_in_the_pack_language() {
        let catalog = include_str!("../../../src/bikecraft/data/catalog.json");
        let document = include_str!("../../../tests/fixtures/core_contract/v1/dropout_miters.json");
        for (language, head) in [
            ("it", "Tubo sterzo · Taglio dritto"),
            ("en", "Head tube · Square cut"),
            ("de", "Steuerrohr · Gerader Schnitt"),
            ("es", "Tubo de dirección · Corte recto"),
            ("fr", "Douille de direction · Coupe droite"),
            ("pt", "Tubo da direção · Corte reto"),
        ] {
            let mut pack = pack("a4", vec![(400., 250.)]);
            pack.language = language.into();
            pack.shop_sheets = Some(ShopSheets {
                document: serde_json::from_str(document).unwrap(),
                catalog: serde_json::from_str(catalog).unwrap(),
            });
            let contents = &pages(&pack).unwrap()[0].svg;
            assert!(contents.contains(head), "{language}: {head}");
        }
    }

    /// The 100 mm bar, with its end ticks, keeps clear of every line of text.
    #[test]
    fn no_text_touches_the_100_mm_bar() {
        for language in ["it", "en", "de", "es", "fr", "pt"] {
            for paper in ["a4", "a3"] {
                let mut pack = pack(paper, vec![(120., 90.); 30]);
                pack.language = language.into();
                for (page, sheet) in pages(&pack).unwrap().iter().enumerate() {
                    let at = |tag: &str, name: &str| -> f64 {
                        let from = tag.find(&format!(" {name}=\"")).unwrap() + name.len() + 3;
                        tag[from..].split('"').next().unwrap().parse().unwrap()
                    };
                    // The upright bar: `M{x} {y} v-100 h2 h-4`.
                    let end = sheet.svg.find(" v-100 h2 h-4").expect("the bar");
                    let start = sheet.svg[..end].rfind("d=\"M").unwrap() + 4;
                    let (x, y) = sheet.svg[start..end].split_once(' ').unwrap();
                    let (x, y): (f64, f64) = (x.parse().unwrap(), y.parse().unwrap());
                    for text in sheet.svg.split("<text ").skip(1) {
                        let tag = format!(" {}", text.split('>').next().unwrap());
                        if tag.contains("text-anchor") {
                            continue;
                        }
                        let (left, base, size) = (at(&tag, "x"), at(&tag, "y"), at(&tag, "font-size"));
                        let (top, bottom) = (base - size, base + 0.3 * size);
                        let words = text.split('>').nth(1).unwrap_or_default();
                        let upright = bottom > y - 101. && top < y && left < x + 2. + 1.5;
                        let level = bottom > y - 2.5 && top < y + 2.5 && left < x + 101.;
                        assert!(!upright && !level, "{language} {paper} page {}: {left} {base} {words}", page + 1);
                    }
                }
            }
        }
    }

    /// The pack calls the shop sheets what the app calls them, and in Spanish it
    /// addresses the reader as the app does.
    #[test]
    fn the_pack_uses_the_apps_words() {
        let table: Value = serde_json::from_str(include_str!("../../../apps/bikecraft-egui/app/assets/i18n/shell-officina.json")).unwrap();
        for language in ["it", "en", "de", "es", "fr", "pt"] {
            let name = table["shop.tubeSheets"][language].as_str().unwrap();
            assert!(words(language).shop.starts_with(name), "{language}: {} is not {name}", words(language).shop);
        }
        for source in [include_str!("miter_pack.rs"), include_str!("shop.rs"), include_str!("../../bikecraft-core/src/miter_exports.rs")] {
            // Formal forms that are no Portuguese word.
            for formal in [concat!("Mi", "da "), concat!("Desac", "tive "), concat!("Ali", "nee "), concat!("Compr", "uebe ")] {
                assert!(!source.contains(formal), "{formal}");
            }
        }
    }

    /// The pack tells how to print with the words the single wrap uses.
    #[test]
    fn the_pack_print_note_is_the_wraps() {
        for (language, note) in [
            ("it", "Stampa al 100% / Dimensioni effettive. Disattiva Adatta alla pagina. Misura entrambi gli assi."),
            ("en", "Print at 100% / Actual size. Turn off Fit to page. Measure both axes before cutting."),
            ("de", "Bei 100 % drucken. Nicht an die Seite anpassen. Beide Achsen vor dem Schnitt messen."),
            ("es", "Imprime al 100 % / Tamaño real. Desactiva Ajustar a la página. Mide ambos ejes."),
            ("fr", "Imprimez à 100 % / Taille réelle. Désactivez Ajuster à la page. Mesurez les deux axes."),
            ("pt", "Imprima a 100 % / Tamanho real. Desative Ajustar à página. Meça os dois eixos."),
        ] {
            assert_eq!(words(language).print, note);
        }
    }

    /// #295: a seat-tube cope keeps its FRONT/BACK lines and, when the cope is
    /// asymmetric, says which side goes forward.
    #[test]
    fn a_seat_tube_template_marks_front_and_back() {
        let mut pack = pack("a4", vec![(120., 90.)]);
        pack.templates[0].geometry.frame_plane = Some(FramePlane {
            front: 0.,
            back: 60.,
            asymmetric: true,
        });
        let sheets = pages(&pack).unwrap();
        let svg = &sheets[1].svg;
        assert!(
            svg.contains(">FRONT<") && svg.contains(">BACK<") && !svg.contains(">TOP<"),
            "{svg}"
        );
        assert!(
            svg.contains("M12.000 80.000 L12.000 170.000")
                && svg.contains("M72.000 80.000 L72.000 170.000"),
            "{svg}"
        );
        assert!(svg.contains("Asymmetric cope"));
        pack.templates[0]
            .geometry
            .frame_plane
            .as_mut()
            .unwrap()
            .asymmetric = false;
        assert!(!pages(&pack).unwrap()[1].svg.contains("Asymmetric cope"));
    }

    #[test]
    fn excessive_tile_counts_are_rejected_before_rendering() {
        let huge = pack("letter", vec![(1e30, 1e30)]);
        assert!(plans(&huge).is_err());
        let many = pack("a4", vec![(1., 1.); MAX_PAGES]);
        assert!(plans(&many).is_err());
    }

    #[test]
    fn a_pack_without_a_template_is_refused() {
        let mut pack = pack("a4", vec![]);
        pack.rows.clear();
        assert!(pages(&pack).is_err());
    }

    #[test]
    fn a_pack_encodes_as_one_pdf_with_the_contents_page_first() {
        let pack = pack("a4", vec![(120., 90.), (400., 250.)]);
        let data = serde_json::to_value(&pack).unwrap();
        let bytes = encode(data).unwrap();
        assert!(bytes.starts_with(b"%PDF"));
        assert!(bytes.len() > 2_000);
    }

    /// The stays of a road frame with these ports on the left chainstay, as the
    /// core answers for its wrap.
    fn stay_wrap(ports: &[(String, f64, f64)], format: &str, paper: &str, language: &str) -> Result<serde_json::Value, serde_json::Value> {
        use serde_json::{json, Value};
        let catalog: Value = serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
        let resources = bikecraft_core::Resources::from_catalog(&catalog).unwrap();
        let road: Value = serde_json::from_str(include_str!("../../../tests/fixtures/core_contract/v1/road.json")).unwrap();
        let call = |operation: &str, payload: Value| {
            let response = bikecraft_core::execute(&json!({"contract_version":1,"operation":operation,"payload":payload}), &resources);
            if response["ok"] == true {
                Ok(response["result"].clone())
            } else {
                Err(response["errors"].clone())
            }
        };
        let stays = call("project.rear_triangle", json!({"document":road})).unwrap();
        let guides: Vec<Value> = ports
            .iter()
            .map(|(id, station, angle)| {
                json!({"id":id,"kind":"port","tube":"chain_left","length_mm":6,"width_mm":4,"channels":1,"stand_off_mm":0,
                    "placement":{"reference":"start","offset_mm":station,"around":"angle","angle_deg":angle}})
            })
            .collect();
        let fitted = call("assembly.cables", json!({"document":stays["document"],"changes":{"guides":guides,"routes":[]}})).unwrap();
        let mut request = json!({"document":fitted["document"],"joint":"drill:chain_left","template_language":language,
            "template_format":format,"include_template_geometry":true});
        if format == "pdf" {
            request["paper"] = paper.into();
        }
        call("frame.miter", request)
    }

    /// How much of the own ink of `wanted`, drawn alone, shows on the sheet, and
    /// how many of its pixels fall on something else: (1.0, 0) is a text that is
    /// on the page, cut by no clip and over nothing.
    fn seen(svg: &str, wanted: &[&str]) -> (f64, usize) {
        let xml = roxmltree::Document::parse(svg).unwrap();
        let mut ranges = Vec::new();
        for line in wanted {
            let node = xml.descendants().find(|n| n.has_tag_name(("http://www.w3.org/2000/svg", "text")) && n.text() == Some(line));
            ranges.push(node.unwrap_or_else(|| panic!("{line} is not on the sheet")).range());
        }
        ranges.sort_by_key(|r| r.start);
        let mut without = svg.to_owned();
        for range in ranges.iter().rev() {
            without.replace_range(range.clone(), "");
        }
        let root = &svg[..svg.find('>').unwrap() + 1];
        let texts: String = ranges.iter().map(|r| &svg[r.clone()]).collect();
        let draw = |svg: &str| crate::raster::render(svg, crate::raster::Size::Width { width_px: 1240 }).unwrap().bytes;
        let white = r#"<rect width="100%" height="100%" fill="white"/>"#;
        let empty = draw(&format!("{root}{white}</svg>"));
        let alone = draw(&format!(r#"{root}{white}<g font-family="DejaVu Sans" font-size="3.2">{texts}</g></svg>"#));
        let (all, rest) = (draw(svg), draw(&without));
        let pixels = |bytes: &[u8]| bytes.chunks(4).map(<[u8]>::to_vec).collect::<Vec<_>>();
        let (empty, alone, all, rest) = (pixels(&empty), pixels(&alone), pixels(&all), pixels(&rest));
        // Faint edge pixels are left out: their shade depends on the ink's colour.
        let dark = |p: &[u8]| p[..3].iter().map(|&c| u32::from(c)).sum::<u32>() < 600;
        let ink: Vec<usize> = (0..alone.len()).filter(|&i| alone[i] != empty[i] && dark(&alone[i])).collect();
        assert!(!ink.is_empty(), "{wanted:?} draws nothing");
        let shown = ink.iter().filter(|&&i| all[i] != rest[i]).count();
        let over = ink.iter().filter(|&&i| dark(&rest[i])).count();
        (shown as f64 / ink.len() as f64, over)
    }

    fn long_ports(count: usize) -> Vec<(String, f64, f64)> {
        (0..count)
            .map(|i| {
                // The widest letters a long id can have, then ordinary ones.
                let letter = if i == 0 { 'w' } else { (b'a' + (i % 26) as u8) as char };
                let id = format!("{}{i:02}", letter.to_string().repeat(30));
                (id, 40. + 30. * (i / 2) as f64, if i % 2 == 0 { 100. } else { -100. })
            })
            .collect()
    }

    /// F-R18-01: the list of numbered holes is seen on every sheet, not only
    /// written in the file.
    #[test]
    fn the_list_of_numbered_holes_is_seen_on_every_sheet() {
        let mut wrong = Vec::new();
        for (count, paper, language) in [(2, "a4", "it"), (2, "letter", "de"), (8, "a4", "en"), (8, "letter", "fr")] {
            let mut ports = long_ports(count);
            ports.push(("far".into(), 320., 0.));
            let wrap = stay_wrap(&ports, "pdf", paper, language).unwrap();
            let geometry: Geometry = serde_json::from_value(wrap["template_geometry"].clone()).unwrap();
            let list = geometry.hole_list.clone();
            assert!(!list.is_empty());
            let lines: Vec<&str> = list.iter().map(String::as_str).collect();
            let numbers: Vec<String> = list.iter().filter_map(|line| line.split_once(" = ")).map(|(n, _)| n.to_owned()).collect();
            let count = numbers.len();
            let mut pack = pack(paper, vec![(100., 100.)]);
            pack.language = language.into();
            pack.templates[0].geometry = geometry;
            let sheets = pages(&pack).unwrap();
            assert!(sheets.len() > 2, "the tube is split over sheets");
            let mut shown = vec![false; count];
            for (page, sheet) in sheets.iter().enumerate().skip(1) {
                let (share, over) = seen(&sheet.svg, &lines);
                if share < 0.98 || over > 0 {
                    wrong.push(format!("pack {count} {paper} page {page}: list {share:.2} seen, {over} px over ink"));
                }
                for (i, number) in numbers.iter().enumerate() {
                    if sheet.svg.contains(&format!(">{number}</text>")) {
                        shown[i] |= seen(&sheet.svg, &[number]).0 >= 0.98;
                    }
                }
                for bad in ["-0,0", "-0.0", "deg<", "deg "] {
                    if sheet.svg.contains(bad) {
                        wrong.push(format!("pack {count} {paper} page {page} prints {bad:?}"));
                    }
                }
            }
            if shown.contains(&false) {
                wrong.push(format!("pack {count} {paper}: a number is seen on no sheet: {shown:?}"));
            }
            // The standalone sheet, as the app's SVG download.
            let wrap = stay_wrap(&ports, "dxf", paper, language).unwrap();
            let svg = wrap["template_svg"].as_str().unwrap();
            let xml = roxmltree::Document::parse(svg).unwrap();
            let listed: Vec<&str> = xml
                .descendants()
                .filter_map(|n| n.text().filter(|_| n.attribute("x") == Some("14")))
                .filter(|t| t.contains("aaaa") || t.contains("wwww") || t.contains(" = ") || t.contains("bbbb"))
                .collect();
            assert!(!listed.is_empty(), "{svg}");
            let (share, over) = seen(svg, &listed);
            if share < 0.98 || over > 0 {
                wrong.push(format!("svg {count} {paper}: list {share:.2} seen, {over} px over ink"));
            }
            if svg.contains("-0,0") || svg.contains("-0.0") {
                wrong.push(format!("svg {count} {paper} prints a negative zero"));
            }
        }
        assert!(wrong.is_empty(), "{}: {:#?}", wrong.len(), &wrong[..wrong.len().min(30)]);
    }

    /// A list too long to share a sheet with the tube takes a page of its own,
    /// after the tiles: nothing is refused, and every page count is the file's.
    #[test]
    fn a_long_list_takes_a_page_of_its_own() {
        let ports = long_ports(24);
        for paper in ["a4", "letter"] {
            let answer = stay_wrap(&ports, "pdf", paper, "it").unwrap();
            let export = &answer["template_export"];
            let pdf = bytes_of(export["content_base64"].as_str().unwrap());
            let count = |mark: &[u8]| pdf.windows(mark.len()).filter(|w| *w == mark).count();
            let pages = export["pages"].as_u64().unwrap() as usize;
            assert_eq!(count(b"/Type /Page\n"), pages);
            assert!(pages > export["tile_rows"].as_u64().unwrap() as usize * export["tile_columns"].as_u64().unwrap() as usize);

            let geometry: Geometry = serde_json::from_value(answer["template_geometry"].clone()).unwrap();
            let list = geometry.hole_list.clone();
            assert!(list.len() > LIST_LINES);
            let mut pack = pack(paper, vec![(100., 100.)]);
            pack.templates[0].geometry = geometry;
            let sheets = super::pages(&pack).unwrap();
            let last = &sheets.last().unwrap().svg;
            for line in [&list[0], &list[list.len() - 1]] {
                let (share, over) = seen(last, &[line]);
                assert!(share >= 0.98 && over == 0, "{paper} {line}: {share} {over}");
                assert!(sheets[..sheets.len() - 1].iter().all(|sheet| !sheet.svg.contains(line.as_str())));
            }
            assert!(!last.contains("clipPath"));
        }
        // SVG grows its paper and DXF is unbounded: both list every hole.
        let answer = stay_wrap(&ports, "dxf", "a4", "it").unwrap();
        let listed = |texts: &[String]| texts.iter().filter(|t| t.contains(" = ") || t.ends_with(" =")).count();
        assert_eq!(listed(&dxf_texts(&answer)), 24);
        assert_eq!(answer["template_svg"].as_str().unwrap().matches(" = ").count(), 24);
    }

    /// The wrap of a road frame's left chainstay with these (id, station, angle,
    /// length, width) ports, in Italian.
    fn stay_answer(ports: &[(&str, f64, f64, f64, f64)], joint: &str, language: &str) -> Result<serde_json::Value, serde_json::Value> {
        use serde_json::{json, Value};
        let catalog: Value = serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
        let resources = bikecraft_core::Resources::from_catalog(&catalog).unwrap();
        let road: Value = serde_json::from_str(include_str!("../../../tests/fixtures/core_contract/v1/road.json")).unwrap();
        let call = |operation: &str, payload: Value| {
            let response = bikecraft_core::execute(&json!({"contract_version":1,"operation":operation,"payload":payload}), &resources);
            if response["ok"] == true {
                Ok(response["result"].clone())
            } else {
                Err(response["errors"].clone())
            }
        };
        let stays = call("project.rear_triangle", json!({"document":road})).unwrap();
        let guides: Vec<Value> = ports
            .iter()
            .map(|(id, station, angle, length, width)| {
                json!({"id":id,"kind":"port","tube":"chain_left","length_mm":length,"width_mm":width,"channels":1,"stand_off_mm":0,
                    "placement":{"reference":"start","offset_mm":station,"around":"angle","angle_deg":angle}})
            })
            .collect();
        let fitted = call("assembly.cables", json!({"document":stays["document"],"changes":{"guides":guides,"routes":[]}})).unwrap();
        call("frame.miter", json!({"document":fitted["document"],"joint":joint,"template_language":language,
            "template_format":"dxf","include_template_geometry":true}))
    }

    const WIDE: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

    fn bytes_of(content: &str) -> Vec<u8> {
        // Four letters of base64 are three bytes.
        let code = content.trim_end_matches('=');
        let (mut bits, mut held, mut bytes) = (0_u32, 0, Vec::new());
        for letter in code.bytes() {
            let value = match letter { b'A'..=b'Z' => letter - b'A', b'a'..=b'z' => letter - b'a' + 26, b'0'..=b'9' => letter - b'0' + 52, b'+' => 62, _ => 63 };
            bits = bits << 6 | u32::from(value);
            held += 6;
            if held >= 8 {
                held -= 8;
                bytes.push((bits >> held) as u8);
            }
        }
        bytes
    }

    /// The text entities of a DXF.
    fn dxf_texts(answer: &serde_json::Value) -> Vec<String> {
        let bytes = bytes_of(answer["template_export"]["content_base64"].as_str().unwrap());
        String::from_utf8(bytes).unwrap().split("\n0\nTEXT\n").skip(1).filter_map(|t| t.split("\n1\n").nth(1)?.lines().next().map(str::to_owned)).collect()
    }

    /// M1: no number and no words inside a cut-out or across its edge.
    #[test]
    fn a_hole_number_is_never_in_cut_material() {
        let answer = stay_answer(&[(WIDE, 55., 135., 15., 15.)], "drill:chain_left", "it").unwrap();
        let geometry = &answer["template_geometry"];
        let points = |path: &serde_json::Value| -> Vec<[f64; 2]> { path.as_array().unwrap().iter().map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()]).collect() };
        let holes: Vec<Vec<[f64; 2]>> = geometry["hole_paths"].as_array().unwrap().iter().map(points).filter(|p| p.len() > 4).collect();
        assert!(!holes.is_empty());
        for label in geometry["hole_labels"].as_array().unwrap() {
            let [x, y] = [label["x"].as_f64().unwrap(), label["y"].as_f64().unwrap()];
            let letters = label["text"].as_str().unwrap().chars().count() as f64;
            let [cx, cy] = [x + 0.325 * 3.2 * letters, y - 0.3 * 3.2];
            for hole in &holes {
                let inside = hole.windows(2).filter(|s| (s[0][1] > cy) != (s[1][1] > cy))
                    .filter(|s| cx < s[0][0] + (cy - s[0][1]) / (s[1][1] - s[0][1]) * (s[1][0] - s[0][0])).count() % 2 == 1;
                assert!(!inside, "{} is printed inside a hole at {cx:.1} {cy:.1}", label["text"]);
            }
        }
    }

    /// M2: a hole has one number, its own, on every sheet of its tube.
    #[test]
    fn a_hole_keeps_its_number_on_every_sheet() {
        let far = "cccccccccccccccccccccccccccccccc";
        // The first hole's words fit the sheet; the second is its tube's hole 2.
        let one = stay_answer(&[("a", 55., 100., 6., 4.), (far, 320., 0., 6., 4.)], "drill:chain_left", "it").unwrap();
        let both = stay_answer(&[(WIDE, 55., 100., 6., 4.), (far, 320., 0., 6., 4.)], "drill:chain_left", "it").unwrap();
        for answer in [&one, &both] {
            let list = answer["template_geometry"]["hole_list"].to_string();
            assert!(list.contains("2 = cccc"), "{list}");
            assert!(answer["template_svg"].as_str().unwrap().contains(">2 = cccc"));
            assert!(dxf_texts(answer).iter().any(|t| t.starts_with("2 = cccc")), "{:?}", dxf_texts(answer));
        }
    }

    /// M3: a caption refusal carries the same machine value in every language.
    #[test]
    fn a_caption_refusal_has_a_stable_subcode() {
        let ids: Vec<String> = (0..6).map(|i| char::from(b'a' + i).to_string().repeat(32)).collect();
        let ports: Vec<_> = ids.iter().enumerate().map(|(i, id)| (id.as_str(), 100., -150. + 60. * i as f64, 60., 8.5)).collect();
        let (it, de) = (stay_answer(&ports, "drill:chain_left", "it").unwrap_err(), stay_answer(&ports, "drill:chain_left", "de").unwrap_err());
        assert_eq!(it[0]["subcode"], "caption_room", "{it}");
        assert_eq!(de[0]["subcode"], it[0]["subcode"]);
        assert!(it[0]["message"] != de[0]["message"]);
    }
}
