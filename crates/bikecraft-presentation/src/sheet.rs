//! Physical SVG sheets for the native host and the offline browser.
use bikecraft_core::joining::{Effective, Method};
use bikecraft_core::{CoreError, CoreResult, Resources};
use serde::Deserialize;
use serde_json::{json, Value};
use std::fmt::Write;

const MARGIN: f64 = 10.;
const FOOTER: f64 = 34.;
const V1_TEMPLATE_FIELDS: usize = 9;
/// #236: the width of the joint table beside the drawing.
const JOINT_TABLE: f64 = 82.;
const SCALES: [u16; 13] = [1, 2, 3, 4, 5, 8, 10, 15, 20, 25, 50, 100, 200];

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Paper {
    #[default]
    A4,
    A3,
    Letter,
}

impl Paper {
    fn size(self) -> [f64; 2] {
        match self {
            Self::A4 => [210., 297.],
            Self::A3 => [297., 420.],
            Self::Letter => [215.9, 279.4],
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::A4 => "A4",
            Self::A3 => "A3",
            Self::Letter => "Letter",
        }
    }
}

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Orientation {
    Portrait,
    #[default]
    Landscape,
}

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Units {
    #[default]
    Mm,
    In,
}

#[derive(Clone, Copy, Default, Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
enum Font {
    #[default]
    Sans,
    Mono,
}

impl Font {
    fn family(self) -> &'static str {
        match self {
            Self::Sans => "system-ui,sans-serif",
            Self::Mono => "DejaVu Sans Mono,monospace",
        }
    }
}

#[derive(Clone, Copy, Default, Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Language {
    #[default]
    It,
    En,
    De,
    Es,
    Fr,
    Pt,
}

impl Language {
    pub(crate) fn code(self) -> &'static str {
        self.choose("it", "en", "de", "es", "fr", "pt")
    }

    pub(crate) fn choose<'a>(
        self,
        italian: &'a str,
        english: &'a str,
        german: &'a str,
        spanish: &'a str,
        french: &'a str,
        portuguese: &'a str,
    ) -> &'a str {
        match self {
            Self::It => italian,
            Self::En => english,
            Self::De => german,
            Self::Es => spanish,
            Self::Fr => french,
            Self::Pt => portuguese,
        }
    }
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Settings {
    paper: Paper,
    orientation: Orientation,
    scale: Option<u16>,
    units: Units,
    title: String,
    subtitle: String,
    grid: bool,
    font: Font,
    language: Language,
    #[serde(skip)]
    feedback_language: Language,
    #[serde(skip)]
    centerlines: bool,
    #[serde(skip)]
    components: Option<super::component_export::Selection>,
    #[serde(skip)]
    hide_components: bool,
    #[serde(skip)]
    builder_readings: super::builder_readings::Selection,
    /// The revision the title block prints instead of the document's own: the
    /// project's archive revision when the document is an annotated copy.
    #[serde(skip)]
    revision: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SheetTemplate {
    template_version: u8,
    kind: String,
    data: Value,
}

fn read_settings(value: &Value, language: Language) -> CoreResult<Settings> {
    let message = language.choose(
        "Impostazioni della tavola non valide.",
        "Invalid drawing sheet settings.",
        "Ungültige Zeichnungsblatteinstellungen.",
        "Ajustes de hoja de dibujo no válidos.",
        "Réglages du plan invalides.",
        "Definições da folha de desenho inválidas.",
    );
    let bad_template = || {
        invalid(
            "/payload/settings",
            language.choose(
                "Template di tavola non valido.",
                "Invalid drawing sheet template.",
                "Ungültige Zeichnungsblattvorlage.",
                "Plantilla de hoja de dibujo no válida.",
                "Modèle de plan invalide.",
                "Modelo de folha de desenho inválido.",
            ),
        )
    };
    let template;
    let settings = if value.get("template_version").is_some() {
        template =
            serde_json::from_value::<SheetTemplate>(value.clone()).map_err(|_| bad_template())?;
        if template.template_version != 1
            || template.kind != "sheet"
            || template
                .data
                .as_object()
                .is_none_or(|data| data.len() != V1_TEMPLATE_FIELDS)
        {
            return Err(bad_template());
        }
        &template.data
    } else {
        value
    };
    serde_json::from_value(settings.clone()).map_err(|_| invalid("/payload/settings", message))
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Style {
    pub scale: Option<u16>,
    pub overlay: bool,
    pub selected_stay: Option<&'static str>,
    pub chainline: Option<super::PlanChainline>,
    pub language: Language,
    pub switchable_labels: bool,
    pub centerlines: bool,
    pub technical: bool,
    pub(crate) legacy_dxf_text: bool,
    pub builder_readings: super::builder_readings::Selection,
    units: Units,
    grid: bool,
    /// The sheet's text face is the mono one.
    pub mono: bool,
    /// The compact printed layout: long table cells may take more lines.
    pub wrap: bool,
}

impl Style {
    pub fn overlay() -> Self {
        Self {
            overlay: true,
            ..Self::default()
        }
    }

    pub fn centerlines(self) -> bool {
        self.interactive() || self.centerlines
    }

    pub fn interactive(self) -> bool {
        self.scale.is_none() && !self.overlay
    }

    pub fn font(self, screen: f64) -> f64 {
        self.scale.map_or(screen, |scale| 3. * f64::from(scale))
    }

    pub fn grid(self) -> bool {
        self.scale.is_none() || self.grid
    }

    pub fn unit(self) -> &'static str {
        match self.units {
            Units::Mm => "mm",
            Units::In => "in",
        }
    }

    pub fn length(self, mm: f64, precision: usize) -> String {
        // The legacy DXF source keeps its original dimension text.
        if self.legacy_dxf_text {
            let text = match self.units {
                Units::Mm => format!("{mm:.precision$} mm"),
                Units::In => format!("{:.3} in", mm / 25.4),
            };
            return if matches!(
                self.language,
                Language::De | Language::Es | Language::Fr | Language::Pt
            ) {
                text.replace('.', ",")
            } else {
                text
            };
        }
        let (value, decimals) = match self.units {
            Units::Mm => (mm, precision),
            Units::In => (mm / 25.4, 2),
        };
        let value = super::standard_dimensions::number(value, decimals, self.language.code());
        format!("{value} {}", self.unit())
    }
}

pub(crate) struct Drawing {
    pub svg: String,
    pub size: [f64; 2],
}

impl Drawing {
    pub fn new(svg: String, width: f64, height: f64) -> Self {
        // Match the precision of the generated SVG viewBox.
        let round = |value| {
            format!("{value:.3}")
                .parse::<f64>()
                .expect("finite viewBox")
        };
        Self {
            svg,
            size: [round(width), round(height)],
        }
    }
}

fn invalid(path: &str, message: impl Into<String>) -> CoreError {
    CoreError::new("validation_error", path, message)
}

pub fn from_payload(payload: &Value, resources: &Resources) -> CoreResult<Value> {
    let p = payload
        .as_object()
        .ok_or_else(|| invalid("/payload", "Expected object"))?;
    if let Some(key) = p.keys().find(|key| {
        ![
            "document",
            "view",
            "settings",
            "ui_language",
            "centerlines",
            "components",
            "show_components",
            "builder_readings",
            "revision",
        ]
        .contains(&key.as_str())
    }) {
        return Err(invalid(
            &format!("/payload/{}", key.replace('~', "~0").replace('/', "~1")),
            "Unknown field",
        ));
    }
    let doc = p
        .get("document")
        .ok_or_else(|| invalid("/payload/document", "Field required"))?;
    let view = p
        .get("view")
        .map_or(Some("side"), Value::as_str)
        .ok_or_else(|| invalid("/payload/view", "Expected string"))?;
    let feedback = super::drawing_language(p.get("ui_language"))
        .map_err(|error| invalid("/payload/ui_language", error.message))?;
    let mut settings = p.get("settings").map_or_else(
        || Ok(Settings::default()),
        |value| read_settings(value, feedback),
    )?;
    settings.feedback_language = feedback;
    settings.builder_readings =
        super::builder_readings::Selection::read(p.get("builder_readings"))?;
    settings.components = super::component_export::Selection::read(p.get("components"))?;
    settings.revision = p
        .get("revision")
        .map(|value| revision_field(value, "/payload/revision"))
        .transpose()?;
    settings.hide_components = !p.get("show_components").map_or(Ok(true), |value| {
        value
            .as_bool()
            .ok_or_else(|| invalid("/payload/show_components", "Expected boolean"))
    })?;
    settings.centerlines = p.get("centerlines").map_or(Ok(true), |value| {
        value
            .as_bool()
            .ok_or_else(|| invalid("/payload/centerlines", "Expected boolean"))
    })?;
    if settings
        .scale
        .is_some_and(|scale| !(1..=200).contains(&scale))
    {
        return Err(invalid(
            "/payload/settings/scale",
            feedback.choose(
                "Scegli una scala intera tra 1:1 e 1:200.",
                "Choose a whole-number scale from 1:1 to 1:200.",
                "Wähle einen ganzzahligen Maßstab von 1:1 bis 1:200.",
                "Elegir una escala entera entre 1:1 y 1:200.",
                "Choisir une échelle entière de 1:1 à 1:200.",
                "Escolher uma escala inteira de 1:1 a 1:200.",
            ),
        ));
    }
    if [&settings.title, &settings.subtitle]
        .into_iter()
        .any(|s| s.chars().count() > 72 || s.chars().any(char::is_control))
    {
        return Err(invalid(
            "/payload/settings",
            feedback.choose("Titolo e sottotitolo devono stare su una riga di massimo 72 caratteri.", "The title and subtitle must each fit on one line of up to 72 characters.", "Titel und Untertitel müssen jeweils in eine Zeile mit höchstens 72 Zeichen passen.", "El título y el subtítulo deben ocupar una línea de hasta 72 caracteres cada uno.", "Le titre et le sous-titre doivent tenir chacun sur une ligne de 72 caractères maximum.", "O título e o subtítulo devem caber cada um numa linha de até 72 caracteres."),
        ));
    }
    super::preview_inner(doc, view, resources, Some(&settings), Style::default())
}

/// The archive's revision id (Studio's canonical JSON), so a printed sheet names
/// the same revision as the archive and history.
pub(crate) fn document_revision(doc: &Value) -> String {
    crate::json::revision(doc)
}

/// A payload's `revision`: an archive revision id (64 lowercase hex digits).
pub(crate) fn revision_field(value: &Value, path: &str) -> CoreResult<String> {
    value
        .as_str()
        .filter(|id| id.len() == 64 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
        .map(str::to_owned)
        .ok_or_else(|| invalid(path, "Expected a revision id (64 lowercase hex digits)"))
}

/// The title block's heading and its letter: one line while the letter stays
/// readable, else two, and only when those are not enough a cut that says "…".
fn title_lines(title: &str, width: f64) -> (Vec<String>, f64) {
    // A bold letter's width against its size, on the generous side.
    let em = |c: char| match c {
        'W' | 'M' | 'm' | 'w' | '@' | '…' => 1.12,
        ' ' | 'i' | 'l' | 'j' | '.' | ',' | ':' | '\'' | '·' => 0.42,
        c if c >= '\u{2e80}' => 1.05,
        c if c.is_uppercase() => 0.86,
        _ => 0.72,
    };
    let length = |text: &str| text.chars().map(em).sum::<f64>();
    let one = 4.5_f64.min(width / length(title).max(1.));
    if one >= 3.2 {
        return (vec![title.to_owned()], one);
    }
    // The start of `text` that fits `room`, ended at a space where there is one.
    let head = |text: &str, room: f64| {
        let mut used = 0.;
        let fits = text.char_indices().find(|(_, c)| {
            used += em(*c);
            used > room
        });
        let Some((end, over)) = fits else { return text.len() };
        // The letter that does not fit is looked at too: it may be the space.
        text[..end + over.len_utf8()].rfind(' ').filter(|at| *at > 0).unwrap_or(end)
    };
    let mut font = 3.5;
    loop {
        let room = width / font;
        let (first, rest) = title.split_at(head(title, room));
        let rest = rest.trim_start();
        if length(rest) <= room {
            return (vec![first.to_owned(), rest.to_owned()], font);
        }
        if font <= 2.5 {
            let cut = rest[..head(rest, room - em('…'))].trim_end();
            return (vec![first.to_owned(), format!("{cut}…")], font);
        }
        font -= 0.5;
    }
}

pub(crate) fn compose(
    doc: &Value,
    spec: &bikecraft_core::models::FrameSpec,
    view: &str,
    settings: &Settings,
    joints: &[Effective],
    render: impl Fn(Style) -> CoreResult<(Drawing, Value)>,
) -> CoreResult<Value> {
    let language = settings.language;
    let view_label = match view {
        "side" => language.choose(
            "Vista laterale",
            "Side view",
            "Seitenansicht",
            "Vista lateral",
            "Vue latérale",
            "Vista lateral",
        ),
        "top" => language.choose(
            "Piano foderi bassi",
            "Chainstay plane",
            "Kettenstrebenebene",
            "Plano de las vainas",
            "Plan des bases",
            "Plano das escoras inferiores",
        ),
        "seat_plan" => language.choose(
            "Piano foderi alti",
            "Seatstay plane",
            "Sitzstrebenebene",
            "Plano de los tirantes",
            "Plan des haubans",
            "Plano das escoras superiores",
        ),
        "cockpit" => language.choose(
            "Pianta cockpit",
            "Cockpit plan",
            "Cockpit-Draufsicht",
            "Planta del cockpit",
            "Poste de pilotage en plan",
            "Vista superior do guiador",
        ),
        _ => return Err(invalid("/payload/view", "Vista della tavola non valida.")),
    };
    let [short, long] = settings.paper.size();
    let [width, height] = match settings.orientation {
        Orientation::Portrait => [short, long],
        Orientation::Landscape => [long, short],
    };
    let bottom = height - MARGIN - FOOTER;
    let [available_w, available_h] = [width - 2. * MARGIN, bottom - MARGIN];
    let table_w = if joints.is_empty() { 0. } else { JOINT_TABLE };
    // The joint table keeps its type size: a list too long for that asks for a
    // larger sheet.
    let table = joint_lines(spec, joints, Style {
        language,
        mono: matches!(settings.font, Font::Mono),
        units: settings.units,
        ..Style::default()
    });
    let pitch = 3_f64.min((available_h - 7.) / table.len().max(1) as f64);
    // The paper a refusal speaks of: it may not be the one on screen yet.
    let paper = match settings.paper {
        Paper::A4 => "A4",
        Paper::A3 => "A3",
        Paper::Letter => "Letter",
    };
    let turned = match settings.orientation {
        Orientation::Portrait => settings.feedback_language.choose("verticale", "portrait", "Hochformat", "vertical", "portrait", "vertical"),
        Orientation::Landscape => settings.feedback_language.choose("orizzontale", "landscape", "Querformat", "horizontal", "paysage", "horizontal"),
    };
    let paper = format!("{paper} {turned}");
    if pitch < JOINT_PITCH {
        let message = match settings.feedback_language {
            Language::It => format!("La tabella delle giunzioni non sta sul foglio {paper}. Scegli un foglio più grande."),
            Language::En => format!("The joint table does not fit the {paper} sheet. Choose a larger sheet."),
            Language::De => format!("Die Verbindungstabelle passt nicht auf das Blatt {paper}. Wähle ein größeres Blatt."),
            Language::Es => format!("La tabla de uniones no cabe en la hoja {paper}. Elegir una hoja mayor."),
            Language::Fr => format!("Le tableau des assemblages ne tient pas sur la feuille {paper}. Choisir une feuille plus grande."),
            Language::Pt => format!("A tabela de uniões não cabe na folha {paper}. Escolha uma folha maior."),
        };
        return Err(CoreError::new("sheet_does_not_fit", "/payload/settings/paper", message));
    }
    let fit_w = available_w - table_w;
    let scales = settings
        .scale
        .as_ref()
        .map_or(SCALES.as_slice(), std::slice::from_ref);
    let mut selected = None;
    let mut last_size = [0.; 2];
    // At each scale the plain layout first, then the one with wrapped table
    // cells: rows stay on one line wherever there is room.
    'fit: for &scale in scales {
        for wrap in [false, true] {
            let style = Style {
                mono: matches!(settings.font, Font::Mono),
                wrap,
                scale: Some(scale),
                overlay: false,
                selected_stay: None,
                chainline: None,
                language,
                switchable_labels: false,
                centerlines: settings.centerlines,
                technical: true,
                legacy_dxf_text: false,
                builder_readings: settings.builder_readings,
                units: settings.units,
                grid: settings.grid,
            };
            let (mut drawing, mut annotations) = render(style)?;
            if let Some(components) = &settings.components {
                drawing.svg = components.drawing(&drawing.svg)?;
                annotations = json!({"visible":[],"omitted":[]});
            } else if settings.hide_components {
                drawing.svg = super::drawing_parts::without_components(&drawing.svg)?;
            }
            let [w, h] = drawing.size.map(|size| size / f64::from(scale));
            if w <= fit_w && h <= available_h {
                selected = Some((drawing, style, annotations, w, h));
                break 'fit;
            }
            last_size = [w, h];
            // Wrapping only narrows, never shortens, and without tables it
            // changes nothing.
            if h > available_h
                || (!drawing.svg.contains("data-cable-schedule")
                    && !drawing.svg.contains("data-hole-table"))
            {
                break;
            }
        }
    }
    let (drawing, style, annotations, drawn_w, drawn_h) = selected.ok_or_else(|| {
        let [required_w, required_h] = last_size;
        let required = format!("{required_w:.1} × {required_h:.1} mm");
        let available = format!("{fit_w:.1} × {available_h:.1} mm");
        // `sheet` names the paper, with its space; `comma` picks the languages
        // that write a decimal comma.
        let say = |sheet: &str, comma: bool| {
            let mark = |n: &String| if comma { n.replace('.', ",") } else { n.clone() };
            let (required, available) = (mark(&required), mark(&available));
            match settings.feedback_language {
                Language::It => format!("Il disegno richiede {required}. Il foglio {sheet}offre {available}. Scegli un foglio più grande o riduci la scala."),
                Language::En => format!("The drawing needs {required}. The {sheet}sheet offers {available}. Choose a larger sheet or reduce the scale."),
                Language::De => format!("Die Zeichnung benötigt {required}. Das Blatt {sheet}bietet {available}. Wähle ein größeres Blatt oder verringere den Maßstab."),
                Language::Es => format!("El dibujo necesita {required}. La hoja {sheet}ofrece {available}. Elegir una hoja mayor o reducir la escala."),
                Language::Fr => format!("Le dessin nécessite {required}. La feuille {sheet}offre {available}. Choisir une feuille plus grande ou réduire l’échelle."),
                Language::Pt => format!("O desenho necessita de {required}. A folha {sheet}disponibiliza {available}. Escolher uma folha maior ou reduzir a escala."),
            }
        };
        let message = say(&format!("{paper} "), !matches!(settings.feedback_language, Language::En));
        // The size archive's `reason` keeps the sentence without the paper,
        // Italian with a point, as it was first written: passed on as data.
        let plain = say("", !matches!(settings.feedback_language, Language::En | Language::It));
        let mut error = CoreError::new("sheet_does_not_fit", "/payload/settings/scale", message);
        error.refusal = Some(Box::new(bikecraft_core::Refusal {
            rule: "sheet_does_not_fit",
            words: Some(Box::new([plain, String::new()])),
            ..Default::default()
        }));
        error
    })?;
    let scale = style.scale.expect("sheet scale");
    let member = bikecraft_core::size_run::active(doc);
    let revision = settings.revision.clone().unwrap_or_else(|| {
        if member.is_some() {
            document_revision(&bikecraft_core::size_run::single(doc))
        } else {
            document_revision(doc)
        }
    });
    let title = if settings.title.trim().is_empty() {
        &spec.name
    } else {
        settings.title.trim()
    };
    let title = member.map_or_else(
        || title.to_owned(),
        |m| format!("{} · {title}", m["label"].as_str().unwrap_or_default()),
    );
    let title: String = title.chars().filter(|c| !c.is_control()).collect();
    let orientation = match settings.orientation {
        Orientation::Portrait => "verticale",
        Orientation::Landscape => "orizzontale",
    };
    let orientation_label = match settings.orientation {
        Orientation::Portrait => language.choose(
            orientation,
            "portrait",
            "Hochformat",
            "vertical",
            "portrait",
            "vertical",
        ),
        Orientation::Landscape => language.choose(
            orientation,
            "landscape",
            "Querformat",
            "horizontal",
            "paysage",
            "horizontal",
        ),
    };
    let paper = settings.paper.label();
    let units = style.unit();
    let units_label = if units == "in" {
        language.choose(
            "pollici",
            "inches",
            "Zoll",
            "pulgadas",
            "pouces",
            "polegadas",
        )
    } else {
        "mm"
    };
    let sheet_label = language.choose(
        "Tavola tecnica",
        "Technical drawing",
        "Technische Zeichnung",
        "Dibujo técnico",
        "Plan technique",
        "Desenho técnico",
    );
    let unit_heading = language.choose(
        "quote in",
        "dimensions in",
        "Maße in",
        "cotas en",
        "cotes en",
        "cotas em",
    );
    let revision_label = language.choose(
        "Revisione",
        "Revision",
        "Revision",
        "Revisión",
        "Révision",
        "Revisão",
    );
    let ruler_label = language.choose(
        "50 mm sul foglio",
        "50 mm on paper",
        "50 mm auf dem Blatt",
        "50 mm en la hoja",
        "50 mm sur la feuille",
        "50 mm na folha",
    );
    let family = settings.font.family();
    let subtitle = settings.subtitle.trim();
    let x = (width - table_w - drawn_w) / 2.;
    let y = MARGIN + (available_h - drawn_h) / 2.;
    let inner = drawing.svg.strip_prefix("<svg ").expect("generated SVG");
    let inner = match settings.font {
        Font::Sans => std::borrow::Cow::Borrowed(inner),
        Font::Mono => std::borrow::Cow::Owned(
            inner
                .replace(
                    "font-family=\"system-ui,sans-serif\"",
                    "font-family=\"DejaVu Sans Mono,monospace\"",
                )
                .replace(
                    "font-family=\"system-ui\"",
                    "font-family=\"DejaVu Sans Mono,monospace\"",
                )
                .replace(
                    "font-family=\"sans-serif\"",
                    "font-family=\"DejaVu Sans Mono,monospace\"",
                ),
        ),
    };
    let omitted: Vec<_> = annotations["annotations"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|row| row["status"] != "resolved")
        .map(|row| &row["id"])
        .collect();
    let metadata = json!({"omitted_annotations":omitted,"revision":revision,"paper":paper,"orientation":orientation,
        "page_mm":[width,height],"scale":scale,"units":units,"view":view,
        "font":settings.font,"language":language,"model_mm":drawing.size,"drawn_mm":[drawn_w,drawn_h],"ruler_mm":50});
    let mut svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{width}mm" height="{height}mm" viewBox="0 0 {width} {height}" role="img" aria-label="{sheet_label}"><title>{}</title><metadata>{}</metadata><rect width="{width}" height="{height}" fill="white"/><svg x="{x:.6}" y="{y:.6}" width="{drawn_w:.6}" height="{drawn_h:.6}" {inner}<rect x="{MARGIN}" y="{MARGIN}" width="{available_w}" height="{}" fill="none" stroke="#365149" stroke-width=".3"/><path d="M{MARGIN} {bottom}h{available_w}" stroke="#365149" stroke-width=".3"/>"##,
        super::esc(&title),
        super::esc(&metadata.to_string()),
        height - 2. * MARGIN,
    );
    if !table.is_empty() {
        let left = width - MARGIN - table_w + 3.;
        write!(svg, r##"<g id="joint-table" font-family="{family}" font-size="1.8" fill="#1c302a">"##).unwrap();
        for (i, (cells, weight)) in table.iter().enumerate() {
            let y = MARGIN + 6. + pitch * i as f64;
            for (dx, cell) in cells {
                write!(svg, r#"<text x="{:.1}" y="{y:.1}"{weight}>{}</text>"#, left + dx, super::esc(cell)).unwrap();
            }
        }
        svg.push_str("</g>");
    }
    let (title_lines, title_font) = title_lines(&title, available_w - 8.);
    let line_font = 3.2_f64.min((available_w - 8.) / subtitle.chars().count().max(1) as f64);
    let heading: String = title_lines
        .iter()
        .zip(if title_lines.len() == 1 { [8., 8.] } else { [4.5, 8.5] })
        .map(|(line, dy)| format!(r#"<text x="14" y="{}" font-weight="600" font-size="{title_font:.2}">{}</text>"#, bottom + dy, super::esc(line)))
        .collect();
    write!(svg, r##"<g font-family="{family}" fill="#1c302a">{heading}<text x="14" y="{}" font-size="{line_font:.2}">{}</text><text x="14" y="{}" font-size="3">{view_label} · {paper} {orientation_label} · 1:{scale} · {unit_heading} {units_label}</text><text x="14" y="{}" font-size="3">{revision_label} {}</text>"##, bottom+14., super::esc(subtitle), bottom+22.,bottom+29.,&revision[..12]).unwrap();
    let r = width - MARGIN - 54.;
    let ry = bottom + 23.;
    write!(svg, r##"<path id="paper-ruler-50mm" d="M{r} {ry}h50 M{r} {}v4 M{} {}v4" fill="none" stroke="#1c302a" stroke-width=".3"/><text x="{r}" y="{}" font-size="3">{ruler_label}</text></g></svg>"##, ry-2.,r+50.,ry-2.,bottom+29.).unwrap();
    Ok(json!({"svg":svg,"sheet":metadata}))
}

/// A line of the joint table: its cells with their offsets, and its weight.
type JointLine = (Vec<(f64, String)>, &'static str);

/// The closest the table's lines come.
const JOINT_PITCH: f64 = 2.1;

/// #236: each joint's effective method, gap, fillet radius and socket depth or
/// overlap (drawing units, no unit suffix), as the joint sheet lists them. A
/// joint's title is wider than a column: it has lines of its own.
fn joint_lines(
    spec: &bikecraft_core::models::FrameSpec,
    joints: &[Effective],
    style: Style,
) -> Vec<JointLine> {
    if joints.is_empty() {
        return Vec::new();
    }
    let language = style.language;
    let header = [
        language.choose(
            "Giunzioni",
            "Joints",
            "Verbindungen",
            "Uniones",
            "Assemblages",
            "Uniões",
        ),
        language.choose(
            "Metodo",
            "Method",
            "Verfahren",
            "Método",
            "Méthode",
            "Método",
        ),
        language.choose("Luce", "Gap", "Spalt", "Holgura", "Jeu", "Folga"),
        "r",
        language.choose(
            "Bicchiere",
            "Socket",
            "Muffe",
            "Casquillo",
            "Emboîtement",
            "Encaixe",
        ),
    ];
    let columns = [0., 22., 52., 60., 66.];
    let titles: Vec<String> = joints
        .iter()
        .map(|j| bikecraft_core::joint_title(language as usize, spec, &j.id))
        .collect();
    let mut lines = vec![(
        columns.into_iter().zip(header.map(str::to_owned)).collect(),
        r#" font-weight="600""#,
    )];
    for (row, title) in joints.iter().zip(&titles) {
        // Two added tubes may read the same: then each title shows its id.
        let tube = row.id.strip_prefix("extra:").and_then(|id| id.rsplit_once(':'));
        let title = bikecraft_core::unique(title.clone(), tube.map_or("", |t| t.0), &titles);
        let fits = |text: &str| super::cable_drawing::width(text, style) * 1.8 <= JOINT_TABLE - 4.;
        let mut text = String::new();
        for c in title.chars() {
            text.push(c);
            if !fits(&text) {
                // Break at the last space, else inside the word.
                let at = text.rfind(' ').unwrap_or(text.len() - c.len_utf8());
                let rest = text.split_off(at);
                lines.push((vec![(0., std::mem::replace(&mut text, rest.trim_start().to_owned()))], ""));
            }
        }
        lines.push((vec![(0., text)], ""));
        let value = |keys: &[&str]| {
            keys.iter()
                .find_map(|k| row.number(k))
                .map_or("—".to_owned(), |v| {
                    style
                        .length(v, 2)
                        .split(' ')
                        .next()
                        .unwrap_or_default()
                        .to_owned()
                })
        };
        let cells = [
            method_label(language, row.method).to_owned(),
            value(&["gap_mm", "adhesive_gap_mm"]),
            value(&["fillet_radius_mm"]),
            value(&["socket_depth_mm", "overlap_mm"]),
        ];
        lines.push((columns.into_iter().skip(1).zip(cells).collect(), ""));
    }
    lines
}

fn method_label(language: Language, method: Option<Method>) -> &'static str {
    match method {
        None => language.choose(
            "Non impostato",
            "Not set",
            "Nicht festgelegt",
            "No definido",
            "Non défini",
            "Não definido",
        ),
        Some(Method::Tig) => "TIG",
        Some(Method::FilletBrazed) => language.choose(
            "Brasatura a cordone",
            "Fillet brazing",
            "Kehlnahtlöten",
            "Filete con soldadura fuerte",
            "Brasage à congé",
            "Brasagem em filete",
        ),
        Some(Method::LuggedBrazed) => language.choose(
            "Brasatura con congiunzioni",
            "Lugged brazing",
            "Muffenlöten",
            "Soldadura fuerte con racores",
            "Brasage à raccords",
            "Brasagem com luvas",
        ),
        Some(Method::Bonded) => language.choose(
            "Congiunzioni incollate",
            "Bonded lugs",
            "Geklebte Muffen",
            "Racores pegados",
            "Raccords collés",
            "Luvas coladas",
        ),
        Some(Method::Sleeved) => language.choose(
            "Manicotto o sovrapposizione",
            "Sleeve or overlap",
            "Hülse oder Überlappung",
            "Manguito o solape",
            "Manchon ou recouvrement",
            "Manga ou sobreposição",
        ),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    /// F-R15-01: the title is cut by letters, never inside one, whatever it is made of.
    #[test]
    fn no_title_and_no_width_stops_the_title_block() {
        // One, two, three and four byte letters, a combining mark, emoji sequences.
        let pieces = [
            "a", "ź", "中", "𝔅", "e\u{301}", "👨\u{200d}👩\u{200d}👧", "🇮🇹", " ", "W", "½",
        ];
        for piece in pieces {
            for other in pieces {
                for count in [1, 2, 7, 23, 60, 150] {
                    let title: String = (0..count)
                        .map(|i| if i % 5 == 4 { other } else { piece })
                        .collect();
                    for width in 0..=280 {
                        let (lines, font) = super::title_lines(&title, f64::from(width));
                        assert!(!lines.is_empty() && lines.len() <= 2, "{title:?} {width}");
                        assert!(font > 0.0, "{title:?} {width}: {font}");
                    }
                }
            }
        }
    }

    #[test]
    fn sheet_revision_matches_the_archive_revision() {
        // Ponytail audit #256: a form edit that writes 74.0 must not change the
        // revision printed on the sheet (the archive writes it 74).
        let edited = json!({"geometry": {"head_angle": 74.0, "name": "A"}, "units": "mm"});
        let saved = json!({"units": "mm", "geometry": {"name": "A", "head_angle": 74}});
        assert_eq!(
            super::document_revision(&edited),
            super::document_revision(&saved)
        );
        assert_eq!(
            super::document_revision(&edited),
            crate::json::revision(&saved)
        );
    }
}
