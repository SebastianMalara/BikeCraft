//! Physical sheet and CAD outputs share the sampled curves in millimetres.
use std::fmt::Write;

use base64::{engine::general_purpose::STANDARD, Engine};
use pdf_writer::{Content, Finish, Name, Pdf, Rect, Ref, Str, TextStr};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::{hole_wrap::WrapHole, wrap_captions::{Sheet, Words}, CoreError, CoreResult};

#[derive(Clone, Copy, Default, Serialize, Deserialize)]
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
    pub(crate) fn parse(value: Option<&Value>) -> CoreResult<Self> {
        match value {
            None => Ok(Self::It),
            Some(v) if v == "it" => Ok(Self::It),
            Some(v) if v == "en" => Ok(Self::En),
            Some(v) if v == "de" => Ok(Self::De),
            Some(v) if v == "es" => Ok(Self::Es),
            Some(v) if v == "fr" => Ok(Self::Fr),
            Some(v) if v == "pt" => Ok(Self::Pt),
            _ => Err(CoreError::validation(
                "Template language must be it, en, de, es, fr or pt",
            )),
        }
    }
    pub(crate) fn choose<'a>(
        self,
        it: &'a str,
        en: &'a str,
        de: &'a str,
        es: &'a str,
        fr: &'a str,
        pt: &'a str,
    ) -> &'a str {
        match self {
            Self::It => it,
            Self::En => en,
            Self::De => de,
            Self::Es => es,
            Self::Fr => fr,
            Self::Pt => pt,
        }
    }
    /// The front and back of the frame plane, short.
    pub(crate) fn plane_words(self) -> [&'static str; 2] {
        [self.choose("ANT", "FRONT", "VORN", "DEL", "AVANT", "FRENTE"), self.choose("POST", "BACK", "HINTEN", "TRAS", "ARRIÈRE", "TRÁS")]
    }
    fn number(self, value: f64, digits: usize) -> String {
        let text = crate::hole_wrap::no_negative_zero(format!("{value:.digits$}"));
        if !matches!(self, Self::En) {
            text.replace('.', ",")
        } else {
            text
        }
    }

    /// The title of a tube the person added with their own id.
    pub(crate) fn extra_tube(self) -> &'static str {
        self.choose(
            "Tubo aggiuntivo",
            "Extra tube",
            "Zusatzrohr",
            "Tubo adicional",
            "Tube supplémentaire",
            "Tubo adicional",
        )
    }

    pub(crate) fn label<'a>(self, joint: &str, original: &'a str) -> &'a str {
        if joint == "stoker_bb" {
            return self.choose(
                "Piantone posteriore → movimento",
                "Stoker seat tube → bottom bracket",
                "Stoker-Sitzrohr → Tretlagergehäuse",
                "Tubo de sillín trasero → caja del pedalier",
                "Tube de selle arrière → boîtier de pédalier",
                "Tubo do selim traseiro → caixa do movimento pedaleiro",
            );
        }
        if matches!(self, Self::It) {
            return original;
        }
        match joint {
            "top_head" => self.choose(
                original,
                "Top tube → head tube",
                "Oberrohr → Steuerrohr",
                "Tubo superior → tubo de dirección",
                "Tube supérieur → douille de direction",
                "Tubo superior → tubo da direção",
            ),
            "top_seat" => self.choose(
                original,
                "Top tube → seat tube",
                "Oberrohr → Sitzrohr",
                "Tubo superior → tubo del sillín",
                "Tube supérieur → tube de selle",
                "Tubo superior → tubo do selim",
            ),
            "down_head" => self.choose(
                original,
                "Down tube → head tube",
                "Unterrohr → Steuerrohr",
                "Tubo diagonal → tubo de dirección",
                "Tube diagonal → douille de direction",
                "Tubo diagonal → tubo da direção",
            ),
            "seat_bb" => self.choose(
                original,
                "Seat tube → bottom bracket",
                "Sitzrohr → Tretlagergehäuse",
                "Tubo del sillín → caja del pedalier",
                "Tube de selle → boîtier de pédalier",
                "Tubo do selim → caixa do movimento pedaleiro",
            ),
            "down_bb" => self.choose(
                original,
                "Down tube → bottom bracket only",
                "Unterrohr → Tretlagergehäuse",
                "Tubo diagonal → caja del pedalier",
                "Tube diagonal → boîtier de pédalier",
                "Tubo diagonal → caixa do movimento pedaleiro",
            ),
            "down_bb_seat" => self.choose(
                original,
                "Down tube → bottom bracket and seat tube",
                "Unterrohr → Tretlagergehäuse und Sitzrohr",
                "Tubo diagonal → caja del pedalier y tubo del sillín",
                "Tube diagonal → boîtier et tube de selle",
                "Tubo diagonal → caixa do movimento pedaleiro e tubo do selim",
            ),
            "seat_left_seat" => self.choose(
                original,
                "Left seatstay → seat tube",
                "Linke Sitzstrebe → Sitzrohr",
                "Tirante izquierdo → tubo del sillín",
                "Hauban gauche → tube de selle",
                "Escora superior esquerda → tubo do selim",
            ),
            "seat_drive_seat" => self.choose(
                original,
                "Right seatstay → seat tube",
                "Rechte Sitzstrebe → Sitzrohr",
                "Tirante derecho → tubo del sillín",
                "Hauban droit → tube de selle",
                "Escora superior direita → tubo do selim",
            ),
            "chain_left_bb" => self.choose(
                original,
                "Left chainstay → bottom bracket",
                "Linke Kettenstrebe → Tretlagergehäuse",
                "Vaina izquierda → caja del pedalier",
                "Base gauche → boîtier de pédalier",
                "Escora inferior esquerda → caixa do movimento pedaleiro",
            ),
            "chain_drive_bb" => self.choose(
                original,
                "Right chainstay → bottom bracket",
                "Rechte Kettenstrebe → Tretlagergehäuse",
                "Vaina derecha → caja del pedalier",
                "Base droite → boîtier de pédalier",
                "Escora inferior direita → caixa do movimento pedaleiro",
            ),
            "seat_left_dropout" => self.choose(
                original,
                "Left seatstay → dropout",
                "Linke Sitzstrebe → Ausfallende",
                "Tirante izquierdo → puntera",
                "Hauban gauche → patte",
                "Escora superior esquerda → punteira",
            ),
            "seat_drive_dropout" => self.choose(
                original,
                "Right seatstay → dropout",
                "Rechte Sitzstrebe → Ausfallende",
                "Tirante derecho → puntera",
                "Hauban droit → patte",
                "Escora superior direita → punteira",
            ),
            "chain_left_dropout" => self.choose(
                original,
                "Left chainstay → dropout",
                "Linke Kettenstrebe → Ausfallende",
                "Vaina izquierda → puntera",
                "Base gauche → patte",
                "Escora inferior esquerda → punteira",
            ),
            "chain_drive_dropout" => self.choose(
                original,
                "Right chainstay → dropout",
                "Rechte Kettenstrebe → Ausfallende",
                "Vaina derecha → puntera",
                "Base droite → patte",
                "Escora inferior direita → punteira",
            ),
            "chain_bridge_drive" => self.choose(
                original,
                "Chainstay bridge → right stay",
                "Kettenstrebenbrücke → rechte Strebe",
                "Puente de vainas → vaina derecha",
                "Pontet de bases → base droite",
                "Ponte inferior → escora direita",
            ),
            "chain_bridge_left" => self.choose(
                original,
                "Chainstay bridge → left stay",
                "Kettenstrebenbrücke → linke Strebe",
                "Puente de vainas → vaina izquierda",
                "Pontet de bases → base gauche",
                "Ponte inferior → escora esquerda",
            ),
            "seat_bridge_drive" => self.choose(
                original,
                "Seatstay bridge → right stay",
                "Sitzstrebenbrücke → rechte Strebe",
                "Puente de tirantes → tirante derecho",
                "Pontet de haubans → hauban droit",
                "Ponte superior → escora direita",
            ),
            "seat_bridge_left" => self.choose(
                original,
                "Seatstay bridge → left stay",
                "Sitzstrebenbrücke → linke Strebe",
                "Puente de tirantes → tirante izquierdo",
                "Pontet de haubans → hauban gauche",
                "Ponte superior → escora esquerda",
            ),
            _ => original,
        }
    }
}

type Point = [f64; 2];
use crate::wrap_captions::tile::{prints, FOOTER, LIST_LINES, LIST_STEP, MARGIN, OVERLAP, TOP};
/// Letters on a line of the list of numbered holes above a printed outline,
/// and the lines' pitch.
const LIST_ROOM: usize = 90;

#[derive(Clone, Copy, Serialize, Deserialize)]
pub(crate) enum Export {
    Pdf(Paper, Option<PrintInk>),
    Dxf,
    /// Keep a preview's development for a later PDF or DXF job.
    #[serde(skip)]
    Prepared,
}

#[derive(Clone, Default)]
pub(crate) struct Options {
    pub(crate) member: Option<String>,
    pub(crate) project: String,
    pub(crate) format: Option<Export>,
    pub(crate) language: Language,
    /// #230: the project's drill rows (`bb_shell::drill_rows`); the holes on
    /// the template's member and nearer half are drawn on it.
    pub(crate) holes: Vec<Value>,
    /// #294: the template's 1:1 geometry in millimetres, for the combined PDF
    /// the export worker draws (`template_geometry`).
    pub(crate) geometry: bool,
}

/// RGB bytes for contour and text, guide lines, and registration marks.
type PrintInk = [[u8; 3]; 3];

impl Export {
    pub(crate) fn parse(
        format: Option<&Value>,
        paper: Option<&Value>,
        ink: Option<&Value>,
    ) -> CoreResult<Option<Self>> {
        if ink.is_some() && !format.is_some_and(|value| value == "pdf") {
            return Err(CoreError::validation(
                "The template palette applies only to PDF",
            ));
        }
        match (
            format.filter(|v| !v.is_null()),
            paper.filter(|v| !v.is_null()),
        ) {
            (None, None) => Ok(None),
            (Some(v), None) if v == "dxf" => Ok(Some(Self::Dxf)),
            (Some(v), paper) if v == "pdf" => {
                let paper = match paper {
                    None => Paper::A4,
                    Some(v) if v == "a4" => Paper::A4,
                    Some(v) if v == "a3" => Paper::A3,
                    Some(v) if v == "letter" => Paper::Letter,
                    _ => return Err(CoreError::validation("PDF paper must be a4, a3 or letter")),
                };
                let ink = ink
                    .map(|value| {
                        serde_json::from_value(value.clone()).map_err(|_| {
                            CoreError::validation("Expected three RGB triplets for the PDF palette")
                        })
                    })
                    .transpose()?;
                Ok(Some(Self::Pdf(paper, ink)))
            }
            _ => Err(CoreError::validation(
                "Template format must be pdf or dxf; paper applies only to PDF",
            )),
        }
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub(crate) enum Paper {
    A4,
    A3,
    Letter,
}

impl Paper {
    fn size(self) -> Point {
        match self {
            Self::A4 => [210., 297.],
            Self::A3 => [297., 420.],
            Self::Letter => [215.9, 279.4],
        }
    }

    fn id(self) -> &'static str {
        match self {
            Self::A4 => "a4",
            Self::A3 => "a3",
            Self::Letter => "letter",
        }
    }
}

/// #295: the frame plane on a seat-tube wrap. Front is the forward generator,
/// back is its opposite; a skewed cope is not symmetric about them.
#[derive(Clone, Copy, Serialize, Deserialize)]
pub(crate) struct FramePlane {
    pub(crate) front: f64,
    pub(crate) back: f64,
    pub(crate) asymmetric: bool,
}

#[derive(Default, Serialize)]
struct Notes {
    labels: Vec<(f64, f64, f64, String)>,
    strokes: Vec<(Vec<Point>, bool)>,
    quarters: [String; 5],
    body: String,
    tape: String,
    legend: String,
    print: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Template<'a> {
    member: Option<String>,
    #[serde(default)]
    project: String,
    #[serde(default)]
    view: crate::bench::EndView,
    #[serde(default)]
    section: Point,
    #[serde(default)]
    wall: Option<f64>,
    #[serde(default)]
    joint: String,
    label: &'a str,
    language: Language,
    touches_edge: bool,
    width: f64,
    clock: [[Point; 2]; 5],
    cone_diameters: Option<Point>,
    #[serde(default)]
    slope: f64,
    depth: f64,
    outer: Vec<Point>,
    inner: Vec<Point>,
    /// #233: the lug socket or sleeve overlap line and its depth past the cut.
    mark: Vec<Point>,
    mark_depth: f64,
    /// #295: the frame-plane generators on a seat-tube wrap.
    frame_plane: Option<FramePlane>,
    /// #230: feature holes in the wrap's coordinates.
    holes: Vec<WrapHole>,
    /// A drill-only wrap: a datum line in place of the cut.
    drill: bool,
    /// #244: a flat 1:1 pattern without clock lines.
    flat: bool,
    sides: [&'a str; 2],
    header: String,
    bend: Option<f64>,
}

/// A socket mark: the developed line and its depth past the square cut.
pub(crate) type Mark = Option<(Vec<Point>, f64)>;

impl<'a> Template<'a> {
    pub(crate) fn new(
        label: &'a str,
        touches_edge: bool,
        clock: [f64; 5],
        [outer, inner]: [Vec<Point>; 2],
        mark: Mark,
    ) -> Self {
        let (mark, mark_depth) = mark.unwrap_or_default();
        let depth = outer
            .iter()
            .chain(&inner)
            .chain(&mark)
            .map(|p| p[1])
            .fold(0., f64::max);
        Self {
            project: String::new(),
            section: [0.; 2],
            wall: None,
            view: Default::default(),
            joint: String::new(),
            label,
            member: None,
            language: Language::It,
            touches_edge,
            width: clock[4],
            clock: clock.map(|x| [[x, 0.], [x, depth + 5.]]),
            slope: 0.,
            cone_diameters: None,
            depth,
            outer,
            inner,
            mark,
            mark_depth,
            frame_plane: None,
            holes: Vec::new(),
            drill: false,
            flat: false,
            sides: [""; 2],
            header: String::new(),
            bend: None,
        }
    }

    /// A 1:1 drill-only wrap: the datum line at y = 0 and the quarter lines.
    pub(crate) fn drill(label: &'a str, language: Language, wrap: f64, from_top: bool) -> Self {
        let clock = std::array::from_fn(|i| wrap * i as f64 / 4.);
        let mut template = Self::new(
            label,
            false,
            clock,
            [vec![[0., 0.], [wrap, 0.]], Vec::new()],
            None,
        );
        template.language = language;
        template.drill = true;
        template.header = if from_top {
            language.choose(
                "Dal lato sella",
                "From the saddle end",
                "Ab Sattelende",
                "Desde el sillín",
                "Depuis la selle",
                "A partir do selim",
            )
        } else {
            language.choose(
                "Dall’inizio del tubo",
                "From the tube start",
                "Ab Rohranfang",
                "Desde el inicio del tubo",
                "Depuis le début du tube",
                "A partir do início do tubo",
            )
        }
        .to_owned();
        template
    }

    /// A flat 1:1 pattern (#244): the closed outline, moved to start at the
    /// origin, as the outer line.
    pub(crate) fn flat(label: &'a str, language: Language, outline: &[Point]) -> Self {
        let low = [0, 1].map(|i| outline.iter().map(|p| p[i]).fold(f64::INFINITY, f64::min));
        let mut outer: Vec<Point> = outline
            .iter()
            .map(|p| [p[0] - low[0], p[1] - low[1]])
            .collect();
        outer.extend(outer.first().copied());
        let width = outer.iter().map(|p| p[0]).fold(0., f64::max);
        let mut template = Self::new(
            label,
            false,
            [0., 0., 0., 0., width],
            [outer, Vec::new()],
            None,
        );
        template.clock = [[[0.; 2]; 2]; 5];
        template.language = language;
        template.flat = true;
        template
    }

    /// Draw `holes` on a cylindrical wrap, extending it to the farthest one.
    pub(crate) fn with_holes(mut self, holes: Vec<WrapHole>) -> Self {
        if self.cone_diameters.is_some() {
            return self;
        }
        let far = holes
            .iter()
            .flat_map(|h| h.outlines.iter().flatten())
            .map(|p| p[1] + 6.)
            .fold(self.depth, f64::max);
        self.depth = far;
        for line in &mut self.clock {
            line[1][1] = far + 5.;
        }
        self.holes = holes;
        self
    }

    fn braze(&self) -> Option<&WrapHole> {
        self.holes.iter().find(|h| h.braze.is_some())
    }

    fn compensation(&self) -> String {
        let paper = self
            .language
            .choose("Carta", "Paper", "Papier", "Papel", "Papier", "Papel");
        format!("{paper} +{} mm", self.language.number(0., 2))
    }

    fn instructions(&self) -> [&'static str; 2] {
        [
            self.language.choose(
                "Solo posizione di brasatura. Non forare il tubo.",
                "Brazing position only. Do not drill the tube.",
                "Nur Lötposition. Rohr nicht bohren.",
                "Solo posición de soldadura. No taladrar el tubo.",
                "Position de brasage uniquement. Ne pas percer le tube.",
                "Apenas posição de brasagem. Não furar o tubo.",
            ),
            self.language.choose(
                "Stampa al 100%. Verifica entrambe le scale e la chiusura della dima.",
                "Print at 100%. Check both scales and confirm the seam meets.",
                "Bei 100 % drucken. Beide Skalen und Naht prüfen.",
                "Imprimir al 100 %. Verificar ambas escalas y el cierre.",
                "Imprimer à 100 %. Vérifier les deux échelles et la fermeture.",
                "Imprimir a 100 %. Verificar as duas escalas e o fecho.",
            ),
        ]
    }

    /// The hole outlines clipped to the wrap, and each centre cross.
    fn hole_paths(&self, braze: bool) -> Vec<Vec<Point>> {
        let mut paths = Vec::new();
        for hole in self.holes.iter().filter(|h| h.braze.is_some() == braze) {
            for outline in &hole.outlines {
                // Split where the outline leaves the wrap's width.
                let mut run: Vec<Point> = Vec::new();
                for &p in outline {
                    if (-1e-9..=self.width + 1e-9).contains(&p[0]) {
                        run.push(p);
                    } else if run.len() > 1 {
                        paths.push(std::mem::take(&mut run));
                    } else {
                        run.clear();
                    }
                }
                if run.len() > 1 {
                    paths.push(run);
                }
            }
            let [x, y] = hole.center;
            if braze {
                // A diamond and two indexing ticks, never a drill cross.
                paths.push(vec![
                    [x - 1.5, y],
                    [x, y - 1.5],
                    [x + 1.5, y],
                    [x, y + 1.5],
                    [x - 1.5, y],
                ]);
                let outline = &hole.outlines[0];
                for [u, v] in [outline[0], outline[(outline.len() - 1) / 2]] {
                    paths.push(vec![[u, v], [x + 1.6 * (u - x), y + 1.6 * (v - y)]]);
                }
                continue;
            }
            let arm = hole.radius + 2.;
            paths.push(vec![[x - arm, y], [x + arm, y]]);
            paths.push(vec![[x, y - arm], [x, y + arm]]);
        }
        paths
    }

    fn legend(&self) -> &'static str {
        if self.drill && self.braze().is_some() {
            self.language.choose(
                "Dima 1:1 / rombo = brasatura / croce = foro",
                "Wrap 1:1 / diamond = braze / cross = hole",
                "Schablone 1:1 / Raute = Lot / Kreuz = Bohrung",
                "Plantilla 1:1 / rombo = soldadura / cruz = agujero",
                "Gabarit 1:1 / losange = brasage / croix = trou",
                "Molde 1:1 / losango = brasagem / cruz = furo",
            )
        } else if self.frame_plane.is_some_and(|plane| plane.asymmetric) {
            self.language.choose(
                "Esterno continuo - interno tratteggiato - cope asimmetrica - Front sul piano del telaio - stampa al 100%",
                "Solid outer - dashed inner - asymmetric cope - Front on the frame plane - print at 100%",
                "Außen durchgezogen - innen gestrichelt - asymmetrische Ausklinkung - Front in der Rahmenebene - bei 100 % drucken",
                "Exterior continuo - interior discontinuo - entallado asimétrico - Front en el plano del cuadro - imprimir al 100 %",
                "Extérieur plein - intérieur pointillé - grugeage asymétrique - Front dans le plan du cadre - imprimer à 100 %",
                "Exterior contínuo - interior tracejado - cope assimétrico - Front no plano do quadro - imprimir a 100 %",
            )
        } else if self.frame_plane.is_some() {
            self.language.choose(
                // ASCII only: the PDF header stays a literal string, not a hex escape.
                "Esterno continuo - interno tratteggiato - piano del telaio: anteriore / posteriore - stampa al 100%",
                "Solid outer - dashed inner - frame plane: Front / Back - print at 100%",
                "Außen durchgezogen - innen gestrichelt - Rahmenebene: vorn / hinten - bei 100 % drucken",
                "Exterior continuo - interior discontinuo - plano del cuadro: delantero / trasero - imprimir al 100 %",
                "Extérieur plein - intérieur pointillé - plan du cadre : avant / arrière - imprimer à 100 %",
                "Exterior contínuo - interior tracejado - plano do quadro: frente / trás - imprimir a 100 %",
            )
        } else if self.flat {
            self.language.choose(
                "Sagoma piana 1:1 · stampa al 100%",
                "Flat pattern 1:1 · print at 100%",
                "Flachzuschnitt 1:1 · bei 100 % drucken",
                "Patrón plano 1:1 · imprimir al 100 %",
                "Gabarit à plat 1:1 · imprimer à 100 %",
                "Molde plano 1:1 · imprimir a 100 %",
            )
        } else if self.drill {
            self.language.choose(
                "Riferimento all’estremità · fori con croce al centro · stampa al 100%",
                "Datum line at the tube end · holes with centre crosses · print at 100%",
                "Bezugslinie am Rohrende · Bohrungen mit Mittelkreuz · bei 100 % drucken",
                "Referencia en el extremo · agujeros con cruz central · imprimir al 100 %",
                "Référence à l’extrémité du tube · trous avec croix de centre · imprimer à 100 %",
                "Referência na extremidade · furos com cruz central · imprimir a 100 %",
            )
        } else {
            self.language.choose(
                "Esterno continuo · interno tratteggiato · stampa al 100%",
                "Solid outer · dashed inner · print at 100%",
                "Außen durchgezogen · innen gestrichelt · bei 100 % drucken",
                "Exterior continuo · interior discontinuo · imprimir al 100 %",
                "Ext. plein · int. pointillé · imprimer à 100 %",
                "Ext. contínuo · int. tracejado · imprimir a 100 %",
            )
        }
    }

    pub(crate) fn conical(
        label: &'a str,
        touches_edge: bool,
        radius: f64,
        slope: f64,
        length: f64,
        [mut outer, mut inner]: [Vec<Point>; 2],
        mark: Mark,
    ) -> Self {
        let (mut mark, mark_depth) = mark.unwrap_or_default();
        let slant = slope.hypot(1.);
        let sector = std::f64::consts::TAU * slope.abs() / slant;
        let wrap = std::f64::consts::TAU * radius;
        let project = |[s, z]: Point| {
            let angle = sector * (s / wrap - 0.5);
            let radial = (radius + slope * z) * slant / slope.abs();
            // Equivalent to subtracting the slant radius at z=0 from the
            // polar vertical coordinate, without subtracting large numbers
            // for a nearly cylindrical tube.
            [
                radial * angle.sin(),
                slant * z - slope.signum() * 2. * radial * (angle / 2.).sin().powi(2),
            ]
        };
        let depth = outer
            .iter()
            .chain(&inner)
            .chain(&mark)
            .map(|p| p[1])
            .fold(0., f64::max);
        let mut clock = std::array::from_fn(|i| {
            let s = wrap * i as f64 / 4.;
            [
                project([s, 0.]),
                project([s, (depth + 5. / slant).min(length)]),
            ]
        });
        for p in outer.iter_mut().chain(&mut inner).chain(&mut mark) {
            *p = project(*p);
        }
        let mut lo = [f64::INFINITY; 2];
        let mut hi = [f64::NEG_INFINITY; 2];
        for p in outer
            .iter()
            .chain(&inner)
            .chain(&mark)
            .chain(clock.iter().flatten())
        {
            for axis in 0..2 {
                lo[axis] = lo[axis].min(p[axis]);
                hi[axis] = hi[axis].max(p[axis]);
            }
        }
        for p in outer
            .iter_mut()
            .chain(&mut inner)
            .chain(&mut mark)
            .chain(clock.iter_mut().flatten())
        {
            for axis in 0..2 {
                p[axis] -= lo[axis];
            }
        }
        Self {
            project: String::new(),
            section: [0.; 2],
            wall: None,
            view: Default::default(),
            joint: String::new(),
            label,
            member: None,
            language: Language::It,
            touches_edge,
            width: hi[0] - lo[0],
            depth: hi[1] - lo[1],
            slope,
            cone_diameters: Some([2. * radius, 2. * (radius + slope * length)]),
            clock,
            outer,
            inner,
            mark,
            mark_depth,
            frame_plane: None,
            holes: Vec::new(),
            drill: false,
            flat: false,
            sides: [""; 2],
            header: String::new(),
            bend: None,
        }
    }

    /// #295: mark the frame-plane generators and whether the cope is
    /// asymmetric about them, for a seat-tube bottom-bracket wrap.
    pub(crate) fn with_frame_plane(mut self, front: f64, back: f64, asymmetric: bool) -> Self {
        self.frame_plane = Some(FramePlane {
            front,
            back,
            asymmetric,
        });
        self
    }

    /// The socket mark's caption, e.g. "Socket depth mark · 20 mm".
    fn mark_caption(&self) -> String {
        format!(
            "{} {} mm",
            self.language.choose(
                "Segno profondità innesto ·",
                "Socket depth mark ·",
                "Markierung Einstecktiefe ·",
                "Marca de profundidad de encaje ·",
                "Repère de profondeur d’emboîtement ·",
                "Marca de profundidade de encaixe ·",
            ),
            self.language.number(self.mark_depth, 1)
        )
    }

    pub(crate) fn identified(
        mut self,
        options: &Options,
        joint: &str,
        view: crate::bench::EndView,
    ) -> Self {
        self.member.clone_from(&options.member);
        self.project.clone_from(&options.project);
        self.joint = joint.to_owned();
        self.view = view;
        self
    }

    pub(crate) fn section(mut self, dimensions: Point, wall: Option<f64>) -> Self {
        self.wall = wall;
        self.section = dimensions;
        self
    }
    pub(crate) fn localized(mut self, language: Language, joint: &str) -> Self {
        self.label = language.label(joint, self.label);
        self.language = language;
        self
    }

    pub(crate) fn with_guides(
        mut self,
        side: [f64; 3],
        shape: &str,
        bend: Option<f64>,
        proxy: bool,
    ) -> Self {
        let l = self.language;
        let (mut sides, positive) = if side[1].abs() >= side[0].abs() {
            (
                [
                    crate::hole_wrap::short_sides(l)[0],
                    crate::hole_wrap::short_sides(l)[1],
                ],
                side[1],
            )
        } else {
            (
                l.plane_words(),
                side[0],
            )
        };
        if positive < 0. {
            sides.reverse();
        }
        self.sides = sides;
        // The shape follows "Incontro", "Raccord" (masculine) or "Unión",
        // "União" (feminine).
        let kind = match shape {
            "oval" => l.choose("ovale", "oval", "oval", "oval", "ovale", "oval"),
            "tapered" => l.choose(
                "conico", "tapered", "konisch", "cónica", "conique", "cónica",
            ),
            _ => l.choose("tondo", "round", "rund", "redonda", "rond", "redonda"),
        };
        if !self.drill {
            self.header = format!(
                "{} {kind}",
                l.choose("Incontro", "Host", "Anschluss", "Unión", "Raccord", "União")
            );
        }
        if proxy {
            self.header += l.choose(
                " · Stima, verificare",
                " · Proxy, verify stock",
                " · Annahme prüfen",
                " · Estimación, verificar",
                " · Estimation à vérifier",
                " · Estimativa, conferir",
            );
        }
        if let Some(at) = bend {
            let text = l
                .choose(
                    "Inizio curva a {} mm da questo lato",
                    "Bend starts {} mm from this end",
                    "Biegung ab {} mm vom Ende",
                    "Curva a {} mm del extremo",
                    "Courbe à {} mm de cette extrémité",
                    "Curva a {} mm desta extremidade",
                )
                .replace("{}", &l.number(at, 1));
            self.header += &format!(" · {text}");
            self.depth = self.depth.max(at);
            self.bend = bend;
            for line in &mut self.clock {
                line[1][1] = self.depth + 5.;
            }
        }
        self
    }

    fn direction(&self) -> &'static str {
        self.language.choose(
            "Stampa fuori. Allinea i segni ALTO lungo il tubo, non la linguetta.",
            "Printed side out. Align TOP along one seam, not the tab edge.",
            "Druck außen. OBEN auf einer Linie ausrichten, nicht am Laschenrand.",
            "Impresión fuera. Alinea ARRIBA en una sola línea, no en la pestaña.",
            "Face imprimée dehors. Aligner les traits HAUT sur un axe, pas le rabat.",
            "Impressão fora. Alinhe as marcas CIMA numa só linha, não na aba.",
        )
    }

    /// The word on the datum line.
    pub(crate) fn quarter_top(&self) -> &'static str {
        self.language.choose("ALTO", "TOP", "OBEN", "ARRIBA", "HAUT", "CIMA")
    }

    fn quarters(&self) -> [&'static str; 5] {
        let l = self.language;
        let top = self.quarter_top();
        [
            top,
            l.choose(
                "SINISTRA",
                "LEFT",
                "LINKS",
                "IZQUIERDA",
                "GAUCHE",
                "ESQUERDA",
            ),
            l.choose("BASSO", "BOTTOM", "UNTEN", "ABAJO", "BAS", "BAIXO"),
            l.choose("DESTRA", "RIGHT", "RECHTS", "DERECHA", "DROITE", "DIREITA"),
            top,
        ]
    }

    /// The same text and end-on strokes go to SVG, single PDF and the pack.
    /// The header is in page millimetres, y down, independent of tile origin.
    fn notes(&self) -> Notes {
        let l = self.language;
        let mut notes = Notes::default();
        let mut label = |x, y, size, s: String| notes.labels.push((x, y, size, s));
        let end = crate::bench::order(&self.joint).1;
        let title = self.label.replace('→', "/");
        let mut wall_y = 21.;
        let (tube, target) = title.split_once(" / ").unwrap_or((&title, ""));
        let side = if self.joint.contains("_left_") {
            l.choose("SINISTRO", "LEFT", "LINKS", "IZQ.", "GAUCHE", "ESQ.")
        } else if self.joint.contains("_drive_") {
            l.choose("DESTRO", "RIGHT", "RECHTS", "DER.", "DROITE", "DIR.")
        } else {
            ""
        };
        label(12., 14., 14., tube.to_uppercase());
        if let Some(id) = self
            .joint
            .strip_prefix("extra:")
            .and_then(|s| s.split(':').next())
            // Only a name the user typed: the app's own ids are named in the title.
            .filter(|_| title.starts_with(&format!("{} / ", l.extra_tube())))
        {
            label(112., 14., 9., id.into());
        }
        if !side.is_empty() {
            label(155., 14., 20., side.into());
            notes.strokes.push((
                vec![[152., 7.], [196., 7.], [196., 17.], [152., 17.], [152., 7.]],
                false,
            ));
        }
        if end > 0 {
            let word = l.choose(
                "Estremità",
                "End",
                "Ende",
                "Extremo",
                "Extrémité",
                "Extremidade",
            );
            let line = if target.is_empty() {
                format!("{word} {end}")
            } else {
                format!("{word} {end} · {target}")
            };
            // A long line reaches the wall thickness beside it (x 112).
            wall_y = if line.chars().count() > 46 { 25.5 } else { 21. };
            label(12., 21., 11., line);
        }
        notes.print = l.choose(
            "Stampa al 100% / Dimensioni effettive. Disattiva Adatta alla pagina. Misura entrambi gli assi.",
            "Print at 100% / Actual size. Turn off Fit to page. Measure both axes before cutting.",
            "Bei 100 % drucken. Nicht an die Seite anpassen. Beide Achsen vor dem Schnitt messen.",
            "Imprime al 100 % / Tamaño real. Desactiva Ajustar a la página. Mide ambos ejes.",
            "Imprimez à 100 % / Taille réelle. Désactivez Ajuster à la page. Mesurez les deux axes.",
            "Imprima a 100 % / Tamanho real. Desative Ajustar à página. Meça os dois eixos."
        ).into();
        if self.flat {
            notes.legend = self.legend().into();
            return notes;
        }
        if let Some(wall) = self.wall {
            let name = l.choose("Parete", "Wall", "Wand", "Pared", "Paroi", "Parede");
            label(112., wall_y, 9., format!("{name} {} mm", l.number(wall, 2)));
        }
        let [top, left, ..] = self.quarters();
        let quarter = if self.sides[0].is_empty() {
            left
        } else {
            self.sides[0]
        };
        notes.strokes.extend(self.view.lines(168., 34.));
        label(164., 22., 9., top.into());
        label(
            if self.view.left_on_right {
                179.5
            } else {
                139.5
            },
            35.,
            9.,
            quarter.into(),
        );
        label(
            137.,
            49.,
            9.,
            l.choose(
                "Vista dentro questa estremità",
                "Seen looking into this end",
                "Blick in dieses Ende",
                "Vista desde este extremo",
                "Vue depuis cette extrémité",
                "Vista desta extremidade",
            )
            .into(),
        );
        let length = self.cone_diameters.map_or(self.width, |d| {
            std::f64::consts::PI * (d[0] + 2. * crate::bench::PAPER_MM)
        });
        let extent = l.choose(
            "Sviluppo",
            "Wrap length",
            "Abwicklung",
            "Desarrollo",
            "Développé",
            "Desenvolvimento",
        );
        let paper = l.choose("carta", "paper", "Papier", "papel", "papier", "papel");
        let n = |v| l.number(v, 1);
        let od = if self.section[0] > 0. && self.section[0] != self.section[1] {
            format!("{} × {} mm", n(self.section[0]), n(self.section[1]))
        } else {
            format!(
                "Ø {} mm",
                n(length / std::f64::consts::PI - 2. * crate::bench::PAPER_MM)
            )
        };
        label(12., 30., 14., format!("{extent} {} mm", n(length)));
        label(
            86.,
            30.,
            9.,
            format!("{od} + {paper} {} mm", l.number(crate::bench::PAPER_MM, 2)),
        );
        label(12., 37., 9., self.direction().into());
        label(
            12.,
            43.,
            9.,
            l.choose(
                "Fessura o sovrapposizione oltre 1 mm? Non usare. Ristampa al 100%.",
                "Gap or overlap over 1 mm? Do not use. Reprint at 100%.",
                "Spalt oder Überlappung über 1 mm? Mit 100 % neu drucken.",
                "¿Hueco o solape mayor de 1 mm? Reimprime al 100 %.",
                "Écart ou recouvrement supérieur à 1 mm ? Réimprimer à 100 %.",
                "Folga ou sobreposição acima de 1 mm? Reimprima a 100 %.",
            )
            .into(),
        );
        if self.frame_plane.is_some() {
            label(
                12.,
                49.,
                9.,
                l.choose(
                    "ALTO = ANTERIORE · BASSO = POSTERIORE · piano del telaio",
                    "TOP = FRONT · BOTTOM = BACK · frame plane",
                    "OBEN = VORN · UNTEN = HINTEN",
                    "ARRIBA = DELANTERO · ABAJO = TRASERO",
                    "HAUT = AVANT · BAS = ARRIÈRE",
                    "CIMA = FRENTE · BAIXO = TRÁS",
                )
                .into(),
            );
        }
        if self.view.asymmetric || self.frame_plane.is_some_and(|p| p.asymmetric) {
            label(
                12.,
                55.,
                9.,
                l.choose(
                    "Taglio asimmetrico · allinea ad ALTO. Fase indicativa.",
                    "Asymmetric cope · align to TOP. Phase is a guide only.",
                    "Asymmetrischer Schnitt · an OBEN ausrichten.",
                    "Corte asimétrico · alinea en ARRIBA.",
                    "Coupe asymétrique · aligner sur HAUT.",
                    "Corte assimétrico · alinhar em CIMA.",
                )
                .into(),
            );
        }
        if self.touches_edge {
            label(
                12.,
                61.,
                9.,
                l.choose(
                    "Il profilo raggiunge un bordo del tubo bersaglio.",
                    "The profile reaches an edge of the target tube.",
                    "Das Profil erreicht eine Kante des Anschlussrohrs.",
                    "El perfil alcanza un borde del tubo de unión.",
                    "Le profil atteint un bord du tube à assembler.",
                    "O perfil atinge um bordo do tubo a unir.",
                )
                .into(),
            );
        }
        if !self.drill {
            label(
                148.,
                61.,
                9.,
                l.choose("SCARTO", "WASTE", "ABFALL", "DESCARTE", "CHUTE", "SOBRA")
                    .into(),
            );
            for x in [136., 139., 142.] {
                notes.strokes.push((vec![[x, 62.], [x + 4., 58.]], false));
            }
        }
        notes.body = l
            .choose(
                "CORPO DEL TUBO",
                "TUBE BODY",
                "ROHR",
                "CUERPO DEL TUBO",
                "CORPS DU TUBE",
                "CORPO DO TUBO",
            )
            .into();
        notes.tape = l
            .choose(
                "Nastro qui",
                "Tape here",
                "Hier kleben",
                "Pega aquí",
                "Coller ici",
                "Cole aqui",
            )
            .into();
        notes.quarters = self.quarters().map(str::to_owned);
        notes.quarters[0].push_str(" 0°");
        if !self.sides[0].is_empty() {
            notes.quarters[1] = self.sides[0].into();
            notes.quarters[3] = self.sides[1].into();
        }
        label(12., 70., 9., self.header.clone());
        if let Some(h) = self.braze() {
            let line = format!("{} / {}", h.braze.as_deref().unwrap(), h.direction(self.language));
            // A long project name takes a smaller letter, so the line stays on the sheet.
            let size = 9. * (90. / line.chars().count() as f64).min(1.);
            label(12., 49., size, line);
            label(106., 55., 10., self.instructions()[0].into());
            label(171., 61., 9., "100 x 100 mm".into());
        }
        notes.legend=if self.drill {self.legend()} else {l.choose(
            "Lima fino alla linea più vicina al corpo del tubo, punto per punto. Continua = parete esterna, tratteggiata = interna.",
            "File to whichever line is closer to the tube body at each point. Solid = outside wall, dashed = inside wall.",
            "An jedem Punkt zur Linie näher am Rohr feilen. Außen durchgezogen / innen gestrichelt.",
            "Lima hasta la línea más cercana al cuerpo en cada punto. Exterior continuo, interior discontinuo.",
            "Limer au trait le plus proche du corps à chaque point. Extérieur plein, intérieur pointillé.",
            "Lime até à linha mais próxima do corpo em cada ponto. Exterior contínuo, interior tracejado."
        )}.into();
        notes
    }

    /// Clip 45° lines to the polygon between the rim and the waste edge.
    /// Split each stripe at every crossing (a compound cut can cross it twice).
    fn hatching(&self) -> Vec<[Point; 2]> {
        if self.flat || self.drill || self.outer.len() < 2 {
            return Vec::new();
        }
        let mut rim = self.outer.clone();
        let start = rim[0];
        let last = *rim.last().unwrap();
        rim.extend([[last[0], 0.], [start[0], 0.], start]);
        let mut lines = Vec::new();
        let mut crossings = Vec::new();
        for stripe in 1..=((self.width + self.depth) / 4.).min(2000.) as usize {
            crossings.clear();
            let c = 4. * stripe as f64;
            for edge in rim.windows(2) {
                let [x, y] = edge[0];
                let [u, v] = edge[1];
                if (x + y < c) != (u + v < c) {
                    let t = (c - x - y) / (u + v - x - y);
                    crossings.push(x + t * (u - x));
                }
            }
            crossings.sort_by(f64::total_cmp);
            for pair in crossings.chunks_exact(2) {
                lines.push([[pair[0], c - pair[0]], [pair[1], c - pair[1]]]);
            }
        }
        lines
    }

    fn print_width(&self) -> f64 {
        self.width + if self.flat { 0. } else { 10. }
    }

    /// The tab is past the right TOP generator, only on the stock side.
    fn tab(&self) -> Vec<[Point; 2]> {
        if self.flat {
            return Vec::new();
        }
        let right = if self.clock[0][0][0] > self.clock[4][0][0] {
            0
        } else {
            4
        };
        let [[x, y], [u, v]] = self.clock[right];
        let at = |d: f64| [u - (u - x) * d / (v - y).max(1e-6), v - d];
        let edge = |d: f64| [at(d)[0] + 10., v - d];
        let mut lines = vec![[at(4.), edge(4.)], [edge(4.), edge(0.)], [edge(0.), at(0.)]];
        for i in [0., 2., 4., 6., 8.] {
            let d = (10_f64 - i).min(4.);
            lines.push([[u + i, v], [at(d)[0] + i + d, v - d]]);
        }
        lines
    }

    /// Only paper gets the extra perimeter and the handedness seen through
    /// the printed face. The CNC samples and DXF stay in machine coordinates.
    fn paper(&self) -> Self {
        use crate::bench::PAPER_MM;
        let mut p = self.clone();
        if self.flat || self.width <= 0. {
            return p;
        }
        let factor = crate::bench::paper_wrap_mm(self.width) / self.width;
        let convert = |point: &mut Point| {
            if let Some([od, _]) = self.cone_diameters {
                // Add t to the radius of every parallel, keeping the angle of
                // the sector fixed. The middle generator is its symmetry axis.
                let k = self.slope.abs() / self.slope.hypot(1.);
                let [cx, cy] = self.clock[2][0];
                let theta = ((point[0] - cx) * k)
                    .atan2(od / 2. + (point[1] - cy) * k * self.slope.signum());
                point[0] += PAPER_MM * theta.sin() / k;
                point[1] -= self.slope.signum() * 2. * PAPER_MM * (theta / 2.).sin().powi(2) / k;
            } else {
                point[0] *= factor;
            }
        };
        let mut low = [f64::INFINITY; 2];
        let mut high = [f64::NEG_INFINITY; 2];
        for point in p
            .outer
            .iter_mut()
            .chain(&mut p.inner)
            .chain(&mut p.mark)
            .chain(p.clock.iter_mut().flatten())
        {
            convert(point);
            for i in 0..2 {
                low[i] = low[i].min(point[i]);
                high[i] = high[i].max(point[i]);
            }
        }
        p.width = high[0] - low[0];
        if self.cone_diameters.is_some() {
            p.depth = high[1] - low[1];
        }
        let place = |point: &mut Point| {
            point[0] = if self.view.left_on_right {
                high[0] - point[0]
            } else {
                point[0] - low[0]
            };
            point[1] -= low[1];
        };
        for point in p
            .outer
            .iter_mut()
            .chain(&mut p.inner)
            .chain(&mut p.mark)
            .chain(p.clock.iter_mut().flatten())
        {
            place(point);
        }
        for hole in &mut p.holes {
            for point in hole
                .outlines
                .iter_mut()
                .flatten()
                .chain(std::iter::once(&mut hole.center))
            {
                convert(point);
                place(point);
            }
        }
        if let Some(plane) = &mut p.frame_plane {
            plane.front = p.clock[0][0][0];
            plane.back = p.clock[2][0][0];
        }
        p
    }

    /// #294: the 1:1 geometry the export worker tiles onto paper.
    pub(crate) fn geometry(&self) -> Value {
        self.paper().paper_geometry()
    }
    /// The template's SVG. Captions that do not fit refuse a print or a file
    /// (a format, or the geometry a pack prints). A request for numbers keeps
    /// them and is told, as `template_unavailable`, why there is no template.
    pub(crate) fn svg_unless_refused(&self, output: &Options) -> CoreResult<(Option<String>, Option<Value>)> {
        match self.check_captions() {
            Ok(()) => Ok((Some(self.svg()), None)),
            Err(e) if output.format.is_none() && !output.geometry => {
                let why = json!({"code": e.code, "subcode": e.subcode(), "message": e.message});
                Ok((None, Some(why)))
            }
            Err(e) => Err(e),
        }
    }

    /// Refuses a wrap on which some hole can be given neither its words nor a
    /// number, on screen as on paper.
    fn check_captions(&self) -> CoreResult<()> {
        if self.try_captions().is_some() && self.paper().try_captions().is_some() {
            return Ok(());
        }
        let mut error = CoreError::validation(self.language.choose(
            "Sul tubo non c’è posto nemmeno per il numero di ogni foro. Distanzia i fori o togline qualcuno.",
            "There is no room on the tube even for a number by every hole. Space the holes apart or remove some.",
            "Auf dem Rohr ist nicht einmal Platz für eine Nummer an jeder Bohrung. Bohrungen weiter auseinander setzen oder einige entfernen.",
            "En el tubo no hay sitio ni para un número junto a cada taladro. Separar los taladros o quitar alguno.",
            "Le tube n’a pas la place, même pour un numéro par perçage. Espacez les perçages ou retirez-en.",
            "No tubo não há espaço nem para um número junto de cada furo. Afaste os furos ou retire alguns.",
        ));
        error.refusal = Some(Box::new(crate::Refusal { rule: "caption_room", ..Default::default() }));
        Err(error)
    }

    /// The listed holes' lines, `i` for Unicode (0) or plain (1) letters.
    fn listed(words: &Words<'_>, i: usize, room: usize) -> Vec<String> {
        words.list.iter().flat_map(|line| within(&line[i], room)).collect()
    }

    /// Every hole's words, placed once for all the writers of this wrap.
    fn captions(&self) -> Words<'_> {
        self.try_captions().unwrap_or_default()
    }

    fn try_captions(&self) -> Option<Words<'_>> {
        let mut lines = vec![self.outer.clone(), self.inner.clone(), self.mark.clone()];
        lines.extend(self.hole_paths(false));
        lines.extend(self.hole_paths(true));
        let mut guides: Vec<[Point; 2]> = self.clock.to_vec();
        if let Some(plane) = self.frame_plane {
            guides.extend([plane.front, plane.back].map(|x| [[x, 0.], [x, self.depth]]));
        }
        if let Some(at) = self.bend {
            guides.push([[0., at], [self.width, at]]);
        }
        // The socket's own words keep their place.
        let taken = self.mark.first().map(|&[_, y]| {
            let width = 0.65 * 3.2 * self.mark_caption().chars().count() as f64;
            [2., y - 1. - 3.2, 2. + width, y]
        });
        let cutouts = self.holes.iter().filter(|h| h.braze.is_none()).flat_map(|h| h.outlines.clone()).collect();
        let sheet = Sheet { width: self.width, depth: self.depth, lines, cutouts, guides, cut: &self.outer, closed: self.flat };
        let braze = self.braze().is_some();
        sheet.captions(&self.holes, |_| if braze { 4. } else { 3.2 }, taken.into_iter().collect())
    }

    fn paper_geometry(&self) -> Value {
        // The side legend reads across the paper. Clock points and their
        // labels stay indexed by the same generators as the machine path.
        let mut sides = self.sides;
        if self.clock[1][0][0] > self.clock[3][0][0] {
            sides.reverse();
        }
        let hole_paths: Vec<Value> = self
            .hole_paths(false)
            .into_iter()
            .chain(self.hole_paths(true))
            .map(|path| json!(path))
            .collect();
        let mut hole_labels = Vec::<Value>::new();
        let words = self.captions();
        let hole_list = Self::listed(&words, 1, LIST_ROOM);
        for caption in words.captions {
            for (i, text) in caption.lines[1].iter().enumerate() {
                let y = caption.baseline(i);
                hole_labels.push(if caption.hole.braze.is_some() {
                    json!({"text":text, "x":caption.middle(), "y":y, "centered":true, "frame":caption.frame()})
                } else {
                    json!({"text":text, "x":caption.left(), "y":y, "center":caption.hole.center, "frame":caption.frame()})
                });
            }
        }
        json!({
            "width": self.width, "hatching":self.hatching(), "tab":self.tab(),
            "sides":sides,"header":self.header,"bend":self.bend,"direction":self.direction(),
            "depth": self.depth,
            "clock": self.clock,
            "outer": self.outer,
            "inner": self.inner,
            "mark": self.mark,
            "mark_caption": self.mark_caption(),
            "mark_at": self.mark.first().copied(),
            "hole_paths": hole_paths,
            // Printed lines, several for a hole whose words are broken.
            "hole_labels": hole_labels,
            // The words of the holes that carry only a number.
            "hole_list": hole_list,
            "flat": self.flat,
            "notes":self.notes(), "drill":self.drill,
            "touches_edge": self.touches_edge,
            // #295: the seat tube's FRONT/BACK generators.
            "frame_plane": self.frame_plane.map(|plane| json!({
                "front": plane.front, "back": plane.back, "asymmetric": plane.asymmetric,
            })),
        })
    }

    pub(crate) fn export(
        &self,
        format: Export,
        joint: &str,
        stock: &str,
        [width, height]: Point,
    ) -> Value {
        // The mark is the project's name: spelt plain, and no longer than a file name may be.
        let prefix: String = crate::hole_wrap::plain(self.member.as_deref().unwrap_or_default())
            .chars()
            .take(120)
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let name = |file: String| {
            if prefix.is_empty() {
                file
            } else {
                format!("{prefix}_{file}")
            }
        };
        let mut file = match format {
            Export::Prepared => return json!([self, null, joint, stock, [width, height]]),
            Export::Pdf(paper, _) => {
                let template = self.paper();
                let tiles = template.tiles(paper);
                json!({
                    "format":"pdf", "paper":paper.id(), "pages":tiles.pages(),
                    "tile_columns":tiles.columns, "tile_rows":tiles.rows,
                    "overlap_mm":if tiles.count() > 1 {OVERLAP} else {0.},
                    "filename":name(format!("sgolatura-{joint}-{}.pdf",paper.id())),
                    "media_type":"application/pdf"
                })
            }
            Export::Dxf => json!({
                "format":"dxf", "units":"mm", "filename":name(format!("sgolatura-{joint}.dxf")),
                "media_type":"application/dxf"
            }),
        };
        if cfg!(all(
            target_family = "wasm",
            feature = "defer-template-files"
        )) {
            file["job"] = json!([self, format, joint, stock, [width, height]]);
        } else {
            file["content_base64"] =
                Value::String(STANDARD.encode(self.encode(format, joint, stock, [width, height])));
        }
        file
    }

    fn encode(&self, format: Export, joint: &str, stock: &str, _dimensions: Point) -> Vec<u8> {
        match format {
            Export::Prepared => unreachable!("Only file formats are encoded"),
            Export::Dxf => self.dxf(joint, stock).into_bytes(),
            Export::Pdf(paper, ink) => {
                let section = if self.flat {
                    format!(
                        "{} × {} mm",
                        self.language.number(self.width, 1),
                        self.language.number(self.depth, 1)
                    )
                } else if self.cone_diameters.is_some() {
                    self.language
                        .choose(
                            "Settore conico",
                            "Conical sector",
                            "Konus",
                            "Sector cónico",
                            "Secteur conique",
                            "Setor cónico",
                        )
                        .into()
                } else {
                    String::new()
                };
                self.paper().pdf(paper, stock, &section, ink)
            }
        }
    }

    pub(crate) fn svg(&self) -> String {
        self.paper().paper_svg()
    }
    /// Two project lines and a separate revision, alongside the gauge.
    fn folio(&self) -> Vec<String> {
        let mut lines = Vec::new();
        for line in self.project.lines() {
            // The final field of a member stamp is its revision. Wrap that
            // field as a unit so the identifier can be read on one line.
            let revision = self
                .member
                .as_deref()
                .filter(|mark| *mark == line)
                .and_then(|mark| mark.rsplit_once(" / "));
            let mut rest = revision.map_or(line, |(prefix, _)| prefix);
            const WIDTH: usize = 38;
            while let Some((at, _)) = rest.char_indices().nth(WIDTH) {
                lines.push(rest[..at].to_string());
                rest = &rest[at..];
            }
            if let Some((_, revision)) = revision {
                if rest.chars().count() + 3 + revision.chars().count() <= WIDTH {
                    lines.push(format!("{rest} / {revision}"));
                } else {
                    lines.push(rest.to_string());
                    lines.push(revision.to_string());
                }
            } else {
                lines.push(rest.to_string());
            }
        }
        lines
    }
    fn paper_svg(&self) -> String {
        let language = self.language;
        let width = self.width;
        let depth = self.depth;
        let notes = self.notes();
        let esc = |v: &str| {
            v.replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;")
                .replace('"', "&quot;")
        };
        let label = esc(self.label);
        let ruler_label = language.choose(
            "Controllo stampa · 100 mm",
            "Print check · 100 mm",
            "Druckkontrolle · 100 mm",
            "Control de impresión · 100 mm",
            "Contrôle d’impression · 100 mm",
            "Controlo de impressão · 100 mm",
        );
        let paper_width = (width + 32.).max(210.);
        let words = self.captions();
        let list = Self::listed(&words, 0, LIST_ROOM);
        // The list opens the space it takes above the outline.
        let head = LIST_STEP * list.len() as f64;
        let paper_height = (depth + TOP + FOOTER + 6.).max(200.) + head;
        let mut svg = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="{paper_width:.6}mm" height="{paper_height:.6}mm" viewBox="0 0 {paper_width:.6} {paper_height:.6}" role="img" aria-label="{label}"><rect width="100%" height="100%" fill="white"/><g font-family="sans-serif" font-size="3.2" fill="#172d26">"##
        );
        for (x, y, size, value) in &notes.labels {
            let weight = if *size >= 14. { "bold" } else { "normal" };
            let _ = write!(
                svg,
                r#"<text x="{x}" y="{y}" font-weight="{weight}" font-size="{:.3}">{}</text>"#,
                size * 25.4 / 72.,
                esc(value)
            );
        }
        for (line, dash) in &notes.strokes {
            let _ = write!(
                svg,
                r##"<path fill="none" stroke="#172d26" stroke-width=".45" stroke-dasharray="{}" d="M"##,
                if *dash { "1 1" } else { "none" }
            );
            for [x, y] in line {
                let _ = write!(svg, "{x:.3} {y:.3} ");
            }
            svg.push_str(r#""/>"#);
        }

        for (i, line) in list.iter().enumerate() {
            let y = TOP - 6. + LIST_STEP * i as f64;
            let _ = write!(svg, r#"<text x="14" y="{y}">{}</text>"#, esc(line));
        }
        // Where the outline's paper starts, under the list.
        let top = TOP + head;

        if !self.flat {
            for (i, (line, word)) in self.clock.iter().zip(&notes.quarters).enumerate() {
                let step = if i % 2 == 1 && self.width < 82. {
                    3.5
                } else {
                    0.
                };
                for ([x, _], y) in [
                    (line[0], top - 2. - step),
                    (line[1], top + depth + 10. + step),
                ] {
                    // The vertical gauge is at x = 9 alongside the lower labels.
                    let (x, anchor) = if y > top && x < 1. {
                        (12., "start")
                    } else {
                        (12. + x, "middle")
                    };
                    let _ = write!(
                        svg,
                        r#"<text x="{x:.6}" y="{y}" text-anchor="{anchor}">{word}</text>"#
                    );
                }
            }
        }
        let _ = write!(
            svg,
            r#"</g><g transform="translate(2 {})" fill="none" stroke-width="0.27">"#,
            top - 30.
        );
        for ([[x, y], [u, v]], color) in self
            .hatching()
            .into_iter()
            .map(|p| (p, "#d9d9d9"))
            .chain(self.tab().into_iter().map(|p| (p, "#969696")))
        {
            let _ = write!(
                svg,
                r#"<path stroke="{color}" d="M{} {} L{} {}"/>"#,
                10. + x,
                30. + y,
                10. + u,
                30. + v
            );
        }
        for (path, dash) in [
            (&self.outer, ""),
            (&self.inner, r#" stroke-dasharray="1.5 1""#),
        ] {
            let _ = write!(svg, r##"<polyline stroke="#172d26"{dash} points=""##);
            for [x, y] in path {
                let _ = write!(svg, "{:.6},{:.6} ", 10. + x, 30. + y);
            }
            svg.push_str(r#""/>"#);
        }
        if let Some([_, y]) = self.mark.first() {
            let _ = write!(
                svg,
                r##"<polyline stroke="#963a00" stroke-dasharray="4 1 1 1" points=""##
            );
            for [x, y] in &self.mark {
                let _ = write!(svg, "{:.6},{:.6} ", 10. + x, 30. + y);
            }
            let caption = self.mark_caption();
            let _ = write!(
                svg,
                r##""/><text x="{:.6}" y="{:.6}" fill="#963a00" stroke="none" font-family="sans-serif" font-size="3.2">{caption}</text>"##,
                12.,
                29. + y
            );
        }
        if !self.holes.is_empty() {
            let captions = words.captions;
            for is_braze in [false, true] {
                if !self.holes.iter().any(|h| h.braze.is_some() == is_braze) {
                    continue;
                }
                svg.push_str(if is_braze {
                    r##"<g id="braze" stroke="#111" stroke-width="0.45">"##
                } else {
                    r##"<g id="holes" stroke="#1d4f91">"##
                });
                for path in self.hole_paths(is_braze) {
                    svg.push_str(r#"<polyline points=""#);
                    for [x, y] in path {
                        let _ = write!(svg, "{:.6},{:.6} ", 10. + x, 30. + y);
                    }
                    svg.push_str(r#""/>"#);
                }
                for caption in captions.iter().filter(|c| c.hole.braze.is_some() == is_braze) {
                    let (x, style) = if is_braze {
                        (caption.middle(), r#"text-anchor="middle" fill="black""#)
                    } else {
                        (caption.left(), r##"fill="#1d4f91""##)
                    };
                    for (i, line) in caption.lines[0].iter().enumerate() {
                        let _ = write!(
                            svg,
                            r#"<text data-feature="{}" x="{:.6}" y="{:.6}" {style} stroke="none" font-family="sans-serif" font-size="{}">{}</text>"#,
                            esc(&caption.hole.id),
                            10. + x,
                            30. + caption.baseline(i),
                            caption.size,
                            esc(line)
                        );
                    }
                }
                svg.push_str("</g>");
            }
        }
        let bottom = depth + 35.;
        let ruler = paper_height - 18.;
        if let Some(at) = self.bend {
            let _ = write!(
                svg,
                r##"<path id="bend-datum" d="M10,{:.6} h{width:.6}" stroke="#963a00" stroke-dasharray="3 1"/>"##,
                30. + at
            );
        }
        for (i, [[x, y], [end_x, end_y]]) in self.clock.into_iter().enumerate() {
            let stroke = if i == 0 || i == 4 {
                r##"stroke="#172d26" stroke-width="0.5""##
            } else {
                r##"stroke="#56645d" stroke-dasharray="4 1.5""##
            };
            if self.cone_diameters.is_some() {
                let _ = write!(
                    svg,
                    r##"<path d="M{:.6},{:.6} L{:.6},{:.6}" {stroke}/>"##,
                    10. + x,
                    30. + y,
                    10. + end_x,
                    30. + end_y,
                );
            } else {
                let x = 10. + x;
                let _ = write!(svg, r##"<path d="M{x:.6},30 V{bottom:.6}" {stroke}/>"##);
            }
        }
        if let Some(plane) = self.frame_plane {
            let _ = write!(
                svg,
                r##"<g id="frame-plane" data-frame-plane="true" data-asymmetric="{}">"##,
                plane.asymmetric
            );
            for (id, x) in [("front", plane.front), ("back", plane.back)] {
                let _ = write!(
                    svg,
                    r##"<path id="frame-plane-{id}" data-frame-plane="{id}" d="M{:.6},30 V{bottom:.6}" stroke="#1d4f91" stroke-width="0.4"/>"##,
                    10. + x
                );
            }
            svg.push_str("</g>");
        }
        let y = top + depth + 16.;
        let print = &notes.print;
        let _ = write!(
            svg,
            r##"</g><g fill="#172d26" font-size="3.2" font-family="sans-serif"><path id="scale-100mm" d="M9,{ruler} h100 m0,-2 v4" fill="none" stroke="#172d26" stroke-width=".35"/><path id="vertical-100mm" d="M9,{ruler} v-100 h2 h-4" fill="none" stroke="#172d26" stroke-width=".35"/><text x="12" y="{}">{ruler_label}</text><text x="12" y="{}">{print}</text><text x="12" y="{}">{}</text>"##,
            ruler + 7.,
            ruler - 6.,
            ruler - 12.,
            notes.legend
        );
        for (i, line) in self.folio().iter().enumerate() {
            let _ = write!(
                svg,
                r#"<text x="115" y="{}">{}</text>"#,
                ruler - 2. + 4. * i as f64,
                esc(line)
            );
        }
        if !self.flat {
            let _ = write!(
                svg,
                r##"<path d="M14 {y}v8 l-1.6 -2 m1.6 2 l1.6 -2" stroke="#172d26" stroke-width=".55" fill="none"/><text x="19" y="{}">{}</text>"##,
                y + 6.,
                notes.body
            );
            let _ = write!(
                svg,
                r#"<text x="{}" y="{}">{}</text>"#,
                width + 7.,
                y + 6.,
                notes.tape
            );
        }
        svg.push_str("</g></svg>");
        svg
    }

    fn dxf(&self, joint: &str, stock: &str) -> String {
        let stock: String = crate::hole_wrap::plain(stock)
            .chars()
            .filter(|c| c.is_ascii_graphic())
            .take(40)
            .collect();
        let datum = if self.flat {
            "flat pattern"
        } else if self.cone_diameters.is_some() {
            "conical sector"
        } else if self.frame_plane.is_some() {
            "upper seam at X=0; frame plane FRONT/BACK"
        } else {
            "upper seam at X=0"
        };
        let mut out = format!("999\nBikeCraft {joint} / {stock} / mm / {datum}\n");
        if let Some(member) = &self.member {
            let _ = writeln!(out, "999\n{}", crate::hole_wrap::plain(member));
        }
        out.push_str("0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1015\n9\n$INSUNITS\n70\n4\n9\n$MEASUREMENT\n70\n1\n0\nENDSEC\n");
        let socket = !self.mark.is_empty();
        let frame = self.frame_plane.is_some();
        let holes = self.holes.iter().any(|h| h.braze.is_none());
        let braze = self.braze().is_some();
        let _ = write!(out, "0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nLAYER\n5\n1\n330\n0\n100\nAcDbSymbolTable\n70\n{}\n", 5 + usize::from(socket) + usize::from(holes) + usize::from(braze) + usize::from(frame));
        let layers = [
            ("0", 7),
            ("OUTER", 7),
            ("INNER", 5),
            ("CLOCK", 8),
            ("SCALE", 3),
            ("SOCKET", 1),
            ("HOLES", 5),
            ("FRAME", 1),
            ("BRAZE", 7),
        ];
        let used = layers[..5]
            .iter()
            .chain(socket.then_some(&layers[5]))
            .chain(holes.then_some(&layers[6]))
            .chain(frame.then_some(&layers[7]))
            .chain(braze.then_some(&layers[8]));
        for (layer, color) in used {
            let _ = write!(out, "0\nLAYER\n100\nAcDbSymbolTableRecord\n100\nAcDbLayerTableRecord\n2\n{layer}\n70\n0\n62\n{color}\n6\nCONTINUOUS\n");
        }
        out.push_str("0\nENDTAB\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n");
        dxf_path(&mut out, "OUTER", &self.outer);
        dxf_path(&mut out, "INNER", &self.inner);
        if socket {
            dxf_path(&mut out, "SOCKET", &self.mark);
        }
        for (flag, layer) in [(false, "HOLES"), (true, "BRAZE")] {
            for path in self.hole_paths(flag) {
                dxf_path(&mut out, layer, &path);
            }
        }
        // The lines above the outline, from the lowest up: the braze notes,
        // then the list of numbered holes.
        let words = self.captions();
        let mut header = Vec::new();
        if let Some(h) = self.braze() {
            let [first, second] = h.sides(self.language);
            let [warning, print] = self.instructions();
            let meta = format!(
                "{} / {} / {} mm / {}",
                h.braze.as_deref().unwrap(),
                h.direction(self.language),
                self.language.number(self.width, 3),
                self.compensation()
            );
            let [top, _, bottom, ..] = self.quarters();
            let sides = format!("{top} / {first} / {bottom} / {second} / {top}");
            // No line leaves the wrap: a CAD letter is about 0.65 of its height
            // wide. The lines stack upwards, so a broken one goes last part first.
            let room = ((self.width / (4. * 0.65)) as usize).max(1);
            header.extend([sides.as_str(), &meta, warning, print].into_iter().flat_map(|line| {
                // DXF text is plain letters, like the names on the sheet.
                within(&crate::hole_wrap::plain(line), room).into_iter().rev()
            }));
            let x = self.width + 10.;
            dxf_path(&mut out, "SCALE", &[[x, 0.], [x, 100.]]);
            for y in [0., 100.] {
                dxf_path(&mut out, "SCALE", &[[x - 2., y], [x + 2., y]]);
            }
        }
        // The braze notes are the larger letters; a drill wrap's list takes the captions' size.
        let (layer, size) = if braze { ("BRAZE", 4.) } else { ("HOLES", 2.5) };
        let room = ((self.width / (size * 0.65)) as usize).max(1);
        let listed = words.list.iter().rev().flat_map(|line| within(&crate::hole_wrap::plain(&line[1]), room).into_iter().rev());
        header.extend(listed);
        for (i, line) in header.iter().enumerate() {
            let _ = write!(out,"0\nTEXT\n100\nAcDbEntity\n8\n{layer}\n100\nAcDbText\n10\n0\n20\n{}\n30\n0\n40\n{size}\n1\n{line}\n100\nAcDbText\n",10+i*6);
        }
        for caption in words.captions {
            let layer = if caption.hole.braze.is_some() {
                "BRAZE"
            } else {
                "HOLES"
            };
            let size = if braze { 4. } else { 2.5 };
            for (i, text) in caption.lines[1].iter().enumerate() {
                let text = crate::hole_wrap::plain(text);
                // A braze mark's words are centred; DXF text starts on the left.
                let x = if caption.hole.braze.is_some() {
                    caption.middle() - 0.325 * size * text.len() as f64
                } else {
                    caption.left()
                };
                let _ = write!(
                    out,
                    "0\nTEXT\n100\nAcDbEntity\n8\n{layer}\n100\nAcDbText\n10\n{x:.6}\n20\n{:.6}\n30\n0\n40\n{size}\n1\n{text}\n100\nAcDbText\n",
                    -caption.baseline(i)
                );
            }
        }
        if let Some(at) = self.bend {
            dxf_path(&mut out, "CLOCK", &[[0., at], [self.width, at]]);
        }
        for line in self.clock.iter().filter(|_| !self.flat) {
            dxf_path(&mut out, "CLOCK", line);
        }
        if let Some(plane) = self.frame_plane {
            let [front, back] = self.language.plane_words();
            for (x, label) in [(plane.front, front), (plane.back, back)] {
                let label = crate::hole_wrap::plain(label);
                dxf_path(&mut out, "FRAME", &[[x, 0.], [x, self.depth]]);
                let _ = write!(
                    out,
                    "0\nTEXT\n100\nAcDbEntity\n8\nFRAME\n100\nAcDbText\n10\n{:.6}\n20\n{:.6}\n30\n0\n40\n2.5\n1\n{label}\n100\nAcDbText\n",
                    x + 1.,
                    -(self.depth + 2.)
                );
            }
        }
        let scale_y = self.depth + 14.;
        dxf_path(&mut out, "SCALE", &[[0., scale_y], [100., scale_y]]);
        for x in [0., 100.] {
            dxf_path(&mut out, "SCALE", &[[x, scale_y - 2.], [x, scale_y + 2.]]);
        }
        out.push_str("0\nENDSEC\n0\nEOF\n");
        out
    }

    fn pdf(&self, paper: Paper, stock: &str, section: &str, ink: Option<PrintInk>) -> Vec<u8> {
        let tiles = self.tiles(paper);
        let mut pdf = Pdf::new();
        pdf.set_version(1, 7);
        let catalog = Ref::new(1);
        let tree = Ref::new(2);
        let font = Ref::new(3);
        let info = Ref::new(4);
        pdf.catalog(catalog)
            .pages(tree)
            .viewer_preferences()
            .pair(Name(b"PrintScaling"), Name(b"None"));
        pdf.document_info(info).title(TextStr(self.label));
        let mut font_definition = pdf.type1_font(font);
        font_definition.base_font(Name(b"Helvetica"));
        font_definition.encoding_predefined(Name(b"WinAnsiEncoding"));
        font_definition.finish();
        let bold = Ref::new(5);
        pdf.type1_font(bold)
            .base_font(Name(b"Helvetica-Bold"))
            .encoding_predefined(Name(b"WinAnsiEncoding"));
        let page_refs = (0..tiles.pages()).map(|i| Ref::new(6 + i as i32 * 2));
        pdf.pages(tree)
            .kids(page_refs.clone())
            .count(tiles.pages() as i32);
        let [width, height] = paper.size();
        for (index, page_ref) in page_refs.enumerate() {
            let stream_ref = Ref::new(7 + index as i32 * 2);
            let mut page = pdf.page(page_ref);
            page.parent(tree)
                .media_box(Rect::new(0., 0., pt(width), pt(height)))
                .contents(stream_ref);
            page.resources()
                .fonts()
                .pair(Name(b"F1"), font)
                .pair(Name(b"F2"), bold);
            page.finish();
            let content = if index < tiles.count() {
                self.pdf_page(&tiles, index, stock, section, ink)
            } else {
                self.list_page(&tiles, index - tiles.count(), ink)
            };
            pdf.stream(stream_ref, &content);
        }
        pdf.finish()
    }

    /// The 1:1 tiles of this paper wrap, and the pages a long list takes after
    /// them. Every page count and every page comes from here.
    fn tiles(&self, paper: Paper) -> Tiles {
        let lines = Self::listed(&self.captions(), 1, LIST_ROOM).len();
        let head = if lines > LIST_LINES { 0. } else { LIST_STEP * lines as f64 };
        let mut tiles = Tiles::new(paper, self.print_width(), self.depth + 5., head);
        if lines > LIST_LINES {
            tiles.listed = lines;
        }
        tiles
    }

    /// One page of a list too long to share a tile with the tube.
    fn list_page(&self, tiles: &Tiles, page: usize, ink: Option<PrintInk>) -> pdf_writer::Buf {
        let mut content = Content::new();
        if let Some([[r, g, b], ..]) = ink {
            content.set_fill_rgb(f32::from(r) / 255., f32::from(g) / 255., f32::from(b) / 255.);
        }
        let height = tiles.paper.size()[1];
        self.pdf_text(&mut content, MARGIN, height - 20., 12., self.label);
        for (i, line) in self.folio().iter().enumerate() {
            self.pdf_text(&mut content, MARGIN, 20. - 4. * i as f64, 9., line);
        }
        let room = tiles.list_room();
        for (i, line) in Self::listed(&self.captions(), 1, LIST_ROOM).iter().skip(page * room).take(room).enumerate() {
            self.pdf_text(&mut content, MARGIN, height - 30. - LIST_STEP * i as f64, 9., line);
        }
        content.finish()
    }

    fn pdf_page(
        &self,
        tiles: &Tiles,
        index: usize,
        stock: &str,
        section: &str,
        ink: Option<PrintInk>,
    ) -> pdf_writer::Buf {
        let mut content = Content::new();
        let ink =
            ink.map(|palette| palette.map(|rgb| rgb.map(|channel| f32::from(channel) / 255.)));
        if let Some([[r, g, b], ..]) = ink {
            content.set_fill_rgb(r, g, b);
        }
        let [width, height] = tiles.paper.size();
        let col = index % tiles.columns;
        let row = index / tiles.columns;
        let [x0, y0] = tiles.origin(col, row);
        let [view_w, view_h] = tiles.viewport;
        let words = self.captions();
        let list = if tiles.listed > 0 { Vec::new() } else { Self::listed(&words, 1, LIST_ROOM) };
        let top = height - TOP - LIST_STEP * list.len() as f64;
        let notes = self.notes();
        for (x, y, size, value) in &notes.labels {
            self.pdf_text(&mut content, *x, height - y, *size as f32, value);
        }
        content.set_line_width(pt(0.45));
        for (line, ghost) in &notes.strokes {
            if *ghost {
                content.set_dash_pattern([pt(1.), pt(1.)], 0.);
            }
            pdf_path(&mut content, line.iter().map(|[x, y]| [*x, height - y]));
            content.set_dash_pattern([], 0.);
        }
        if self.flat {
            let extent = self.language.choose(
                "Ingombro",
                "Extent",
                "Abmessungen",
                "Dimensiones",
                "Dimensions",
                "Dimensões",
            );
            self.pdf_text(&mut content, MARGIN, height - 31., 10., extent);
            self.pdf_text(&mut content, MARGIN + 36., height - 31., 14., section);
        }
        let stock = if stock == "DECLARED" {
            self.language.choose(
                "Tubo da progetto",
                "Project tube",
                "Rohr laut Entwurf",
                "Tubo del proyecto",
                "Tube du projet",
                "Tubo do projeto",
            )
        } else {
            stock
        };
        for (i, line) in self.folio().iter().enumerate() {
            self.pdf_text(&mut content, 115., 20. - 4. * i as f64, 9., line);
        }
        self.pdf_text(
            &mut content,
            MARGIN,
            height - 65.5,
            9.,
            &format!(
                "{}  {stock} {}",
                tiles.paper.id().to_uppercase(),
                if self.flat { "" } else { section }
            ),
        );
        if tiles.count() > 1 {
            self.pdf_text(
                &mut content,
                MARGIN,
                41.,
                9.,
                &format!(
                    "{} {}/{}   R{} C{}   {} X {} mm / Z {} mm",
                    self.language
                        .choose("Foglio", "Sheet", "Blatt", "Hoja", "Feuille", "Folha"),
                    index + 1,
                    tiles.count(),
                    row + 1,
                    col + 1,
                    self.language
                        .choose("Origine", "Origin", "Ursprung", "Origen", "Origine", "Origem"),
                    self.language.number(x0, 1),
                    self.language.number(y0, 1),
                ),
            );
        }

        for (i, line) in list.iter().enumerate() {
            self.pdf_text(&mut content, MARGIN, height - TOP + 6. - LIST_STEP * i as f64, 9., line);
        }

        let project = |[x, y]: Point| [MARGIN + x - x0, top - y + y0];
        content
            .save_state()
            // Leave room for both halves of a 0.6 mm seam stroke.
            .rect(
                pt(MARGIN - 0.3),
                pt(top - view_h),
                pt(view_w + 0.6),
                pt(view_h),
            )
            .clip_nonzero()
            .end_path();
        content.set_line_width(pt(0.25)).set_stroke_gray(0.85);
        for line in self.hatching() {
            pdf_path(&mut content, line.map(project));
        }
        content.set_stroke_gray(0.55);
        for line in self.tab() {
            pdf_path(&mut content, line.map(project));
        }
        if let Some([_, [r, g, b], _]) = ink {
            content.set_stroke_rgb(r, g, b);
        } else {
            content.set_stroke_gray(0.35);
        }
        content
            .set_line_width(pt(0.18))
            .set_dash_pattern([pt(4.), pt(1.5)], 0.);
        for (i, line) in self.clock.iter().enumerate() {
            if i == 0 || i == 4 {
                content
                    .set_stroke_gray(0.05)
                    .set_line_width(pt(0.6))
                    .set_dash_pattern([], 0.);
            } else {
                content
                    .set_stroke_gray(0.35)
                    .set_line_width(pt(0.27))
                    .set_dash_pattern([pt(4.), pt(1.5)], 0.);
            }
            pdf_path(&mut content, line.map(project));
        }
        if let Some(at) = self.bend {
            content
                .set_line_width(pt(0.3))
                .set_dash_pattern([pt(3.), pt(1.)], 0.);
            pdf_path(&mut content, [[0., at], [self.width, at]].map(project));
        }
        if let Some(plane) = self.frame_plane {
            content
                .set_line_width(pt(0.4))
                .set_dash_pattern([], 0.)
                .set_stroke_rgb(0.11, 0.31, 0.57);
            for x in [plane.front, plane.back] {
                pdf_path(&mut content, [[x, 0.], [x, self.depth]].map(project));
            }
        }
        let outline = |content: &mut Content| {
            if let Some([[r, g, b], ..]) = ink {
                content.set_stroke_rgb(r, g, b);
            } else {
                content.set_stroke_gray(0.05);
            }
        };
        outline(&mut content);
        content.set_line_width(pt(0.27)).set_dash_pattern([], 0.);
        pdf_path(&mut content, self.outer.iter().copied().map(project));
        content.set_dash_pattern([pt(1.5), pt(1.)], 0.);
        pdf_path(&mut content, self.inner.iter().copied().map(project));
        if !self.mark.is_empty() {
            content.set_dash_pattern([pt(4.), pt(1.), pt(1.), pt(1.)], 0.);
            pdf_path(&mut content, self.mark.iter().copied().map(project));
        }
        if !self.holes.is_empty() {
            content.set_line_width(pt(0.27)).set_dash_pattern([], 0.);
            for braze in [false, true] {
                content.set_line_width(pt(if braze { 0.45 } else { 0.27 }));
                for path in self.hole_paths(braze) {
                    pdf_path(&mut content, path.into_iter().map(project));
                }
            }
        }
        content.restore_state();
        for caption in words.captions {
            let braze = caption.hole.braze.is_some();
            if !prints(caption.frame(), [x0, y0], tiles.viewport) {
                continue;
            }
            for (i, line) in caption.lines[1].iter().enumerate() {
                if braze {
                    let [x, y] = project([caption.middle(), caption.baseline(i)]);
                    {
                        let half = line.len() as f64;
                        // Where the layout checked it: no clamp moves it after.
                        self.pdf_text(&mut content, x - half, y, 11., line);
                    }
                    continue;
                }
                let [x, y] = project([caption.left(), caption.baseline(i)]);
                self.pdf_text(&mut content, x, y, 9., line);
            }
        }
        if let Some(&[_, y]) = self.mark.first() {
            let at = project([x0, y])[1];
            let width = 0.65 * 3.2 * self.mark_caption().chars().count() as f64;
            if prints([2., y - 4.2, 2. + width, y], [0., y0], tiles.viewport) {
                self.pdf_text(&mut content, MARGIN + 2., at + 1., 9., &self.mark_caption());
            }
        }
        if !self.flat {
            for (i, (line, word)) in self.clock.iter().zip(&notes.quarters).enumerate() {
                let step = if i % 2 == 1 && self.width < 82. {
                    3.5
                } else {
                    0.
                };
                for (point, y) in [
                    (line[0], top + 2. + step),
                    (
                        line[1],
                        project([0., self.depth + 5.])[1].max(top - view_h) - 4. - step,
                    ),
                ] {
                    let x = project(point)[0];
                    if (MARGIN - 0.01..=MARGIN + view_w + 0.01).contains(&x) {
                        let place = (x - 1.05 * word.len() as f64).clamp(
                            if y < top { 11. } else { 7. },
                            width - 7. - 2.4 * word.len() as f64,
                        );
                        self.pdf_text(&mut content, place, y, 9., word);
                    }
                }
            }
            let y = project([0., self.depth + 5.])[1].max(top - view_h) - 10.;
            content.set_line_width(pt(0.6));
            pdf_path(
                &mut content,
                [
                    [16., y],
                    [16., y - 8.],
                    [14., y - 6.],
                    [16., y - 8.],
                    [18., y - 6.],
                ],
            );
            self.pdf_text(&mut content, 20., y - 6., 10., &notes.body);
            if col + 1 == tiles.columns && row + 1 == tiles.rows {
                self.pdf_text(
                    &mut content,
                    project([self.width, 0.])[0].clamp(64., width - 32.),
                    y - 6.,
                    9.,
                    &notes.tape,
                );
            }
        }
        self.pdf_text(&mut content, MARGIN, 32., 9., &notes.legend);
        self.pdf_text(&mut content, MARGIN, 26., 9., &notes.print);
        self.pdf_text(
            &mut content,
            115.,
            8.,
            9.,
            &format!(
                "{} {}/{}",
                self.language
                    .choose("Pagina", "Page", "Seite", "Página", "Page", "Página"),
                index + 1,
                tiles.count()
            ),
        );
        if tiles.count() > 1 {
            let [r, g, b] = ink.map_or([0.19, 0.36, 0.55], |palette| palette[2]);
            content.set_line_width(pt(0.27)).set_stroke_rgb(r, g, b);
            for mark in tiles.marks(col, row).into_iter().map(project) {
                let [x, y] = mark;
                pdf_path(&mut content, [[x - 2., y], [x + 2., y]]);
                pdf_path(&mut content, [[x, y - 2.], [x, y + 2.]]);
            }
            self.pdf_text(
                &mut content,
                MARGIN,
                37.,
                9.,
                self.language.choose(
                    "Allinea le croci. Area utile sovrapposta: 15 mm.",
                    "Align crosses. Content overlap: 15 mm.",
                    "Passkreuze ausrichten. Druckbereich überlappt um 15 mm.",
                    "Alinea las cruces. Solape del área útil: 15 mm.",
                    "Alignez les croix. Zone utile superposée : 15 mm.",
                    "Alinhe as cruzes. Sobreposição da área útil: 15 mm.",
                ),
            );
        }
        outline(&mut content);
        content.set_line_width(pt(0.25));
        pdf_path(&mut content, [[9., 19.], [109., 19.]]);
        pdf_path(&mut content, [[9., 19.], [9., 119.]]);
        pdf_path(&mut content, [[7., 119.], [11., 119.]]);
        for x in [9., 109.] {
            pdf_path(&mut content, [[x, 17.], [x, 21.]]);
        }
        self.pdf_text(
            &mut content,
            MARGIN,
            12.,
            9.,
            self.language.choose(
                "Controllo stampa: 100 mm",
                "Print check: 100 mm",
                "Druckkontrolle: 100 mm",
                "Control de impresión: 100 mm",
                "Contrôle d’impression : 100 mm",
                "Controlo de impressão: 100 mm",
            ),
        );
        content.finish()
    }

    fn pdf_text(&self, content: &mut Content, x: f64, y: f64, size: f32, text: &str) {
        let bytes = winansi(text);
        content
            .begin_text()
            .set_font(
                if size >= 14. {
                    Name(b"F2")
                } else {
                    Name(b"F1")
                },
                size,
            )
            .next_line(pt(x), pt(y))
            .show(Str(&bytes))
            .end_text();
    }
}

/// The bytes of a PDF's built-in face (WinAnsi): its own letters as they are,
/// any other spelt in plain ones.
fn winansi(text: &str) -> Vec<u8> {
    // The letters WinAnsi places at 0x80–0x9F, "\u{1}" where it has none.
    const HIGH: &str = "€\u{1}‚ƒ„…†‡ˆ‰Š‹Œ\u{1}Ž\u{1}\u{1}‘’“”•–—˜™š›œ\u{1}žŸ";
    let mut bytes = Vec::with_capacity(text.len());
    for c in text.chars() {
        match u8::try_from(c) {
            Ok(byte) if !(0x80..0xa0).contains(&byte) => bytes.push(byte),
            _ => match HIGH.chars().position(|high| high == c).filter(|_| c != '\u{1}') {
                Some(at) => bytes.push(0x80 + at as u8),
                None => bytes.extend(crate::hole_wrap::plain(&c.to_string()).bytes()),
            },
        }
    }
    bytes
}

/// Attach the current paper and palette to the preview's development.
/// The worker encodes this same geometry, even if the user changes format.
pub fn prepared_template_file(
    preview: &Value,
    settings: &Value,
) -> CoreResult<(Value, usize, f64)> {
    let mut job = preview["template_export"].clone();
    if job.as_array().is_none_or(|a| a.len() != 5) {
        return Err(CoreError::validation("Missing template preview"));
    }
    let format = Export::parse(
        settings.get("template_format"),
        settings.get("paper"),
        settings.get("template_palette"),
    )?
    .ok_or_else(|| CoreError::validation("Missing template format"))?;
    let pages = if let Export::Pdf(paper, _) = format {
        let template = Template::deserialize(&job[0]).map_err(|e| CoreError::validation(e.to_string()))?;
        template.paper().tiles(paper).pages()
    } else {
        1
    };
    job[1] = json!(format);
    Ok((job, pages, OVERLAP))
}

/// Render one developed wrap without solving the project again in the worker.
#[cfg(any(test, feature = "shop-sheet-data"))]
pub fn encode_template_file(job: &Value) -> Result<Vec<u8>, String> {
    let (template, format, joint, stock, section): (Template<'_>, Export, &str, &str, Point) =
        Deserialize::deserialize(job).map_err(|e| e.to_string())?;
    if let Export::Pdf(paper, _) = format {
        let printable = template.paper();
        let tiles = printable.tiles(paper);
        if tiles.columns.saturating_mul(tiles.rows) > 120 {
            return Err("Too many template pages".into());
        }
    }
    Ok(template.encode(format, joint, stock, section))
}

/// `text` in lines of at most `room` letters, broken between words; only a
/// longer word is cut.
pub(crate) fn within(text: &str, room: usize) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in text.split_whitespace() {
        let line = lines.last_mut().expect("never empty");
        if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > room {
            lines.push(String::new());
        } else if !line.is_empty() {
            line.push(' ');
        }
        for letter in word.chars() {
            if lines.last().expect("never empty").chars().count() == room {
                lines.push(String::new());
            }
            lines.last_mut().expect("never empty").push(letter);
        }
    }
    lines
}

fn dxf_path(out: &mut String, layer: &str, points: &[Point]) {
    let _ = write!(
        out,
        "0\nLWPOLYLINE\n100\nAcDbEntity\n8\n{layer}\n100\nAcDbPolyline\n90\n{}\n70\n0\n",
        points.len()
    );
    for [x, y] in points {
        let _ = write!(out, "10\n{x:.6}\n20\n{:.6}\n", -y);
    }
}

fn pt(mm: f64) -> f32 {
    (mm * 72. / 25.4) as f32
}

fn pdf_path(content: &mut Content, points: impl IntoIterator<Item = Point>) {
    let mut points = points.into_iter();
    if let Some([x, y]) = points.next() {
        content.move_to(pt(x), pt(y));
        for [x, y] in points {
            content.line_to(pt(x), pt(y));
        }
        content.stroke();
    }
}

struct Tiles {
    paper: Paper,
    viewport: Point,
    columns: usize,
    rows: usize,
    /// The lines of a list that takes pages of its own, else none.
    listed: usize,
}

impl Tiles {
    /// `head` is the height of the list of numbered holes under the page header.
    fn new(paper: Paper, width: f64, height: f64, head: f64) -> Self {
        let [w, h] = paper.size();
        let viewport = [w - 2. * MARGIN, h - TOP - FOOTER - head];
        let count = |span: f64, space: f64| {
            (((span - space).max(0.) / (space - OVERLAP)).ceil() as usize).saturating_add(1)
        };
        Self {
            listed: 0,
            paper,
            viewport,
            columns: count(width, viewport[0]),
            rows: count(height, viewport[1]),
        }
    }

    fn count(&self) -> usize {
        self.columns * self.rows
    }

    /// The list lines one page of its own takes.
    fn list_room(&self) -> usize {
        ((self.paper.size()[1] - 50.) / LIST_STEP) as usize
    }

    /// The tiles, then the list's own pages.
    fn pages(&self) -> usize {
        self.count() + self.listed.div_ceil(self.list_room())
    }

    fn origin(&self, column: usize, row: usize) -> Point {
        [
            column as f64 * (self.viewport[0] - OVERLAP),
            row as f64 * (self.viewport[1] - OVERLAP),
        ]
    }

    fn marks(&self, column: usize, row: usize) -> Vec<Point> {
        let [x, y] = self.origin(column, row);
        let [w, h] = self.viewport;
        let mut marks = Vec::new();
        for edge in [
            column.checked_sub(1).map(|_| x),
            (column + 1 < self.columns).then_some(x + w - OVERLAP),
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
            row.checked_sub(1).map(|_| y),
            (row + 1 < self.rows).then_some(y + h - OVERLAP),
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_host_shape_agrees_with_the_word_for_the_joint() {
        for (language, headers) in [
            (
                Language::It,
                ["Incontro tondo", "Incontro ovale", "Incontro conico"],
            ),
            (Language::En, ["Host round", "Host oval", "Host tapered"]),
            (
                Language::De,
                ["Anschluss rund", "Anschluss oval", "Anschluss konisch"],
            ),
            (
                Language::Es,
                ["Unión redonda", "Unión oval", "Unión cónica"],
            ),
            (
                Language::Fr,
                ["Raccord rond", "Raccord ovale", "Raccord conique"],
            ),
            (
                Language::Pt,
                ["União redonda", "União oval", "União cónica"],
            ),
        ] {
            for (shape, header) in ["round", "oval", "tapered"].into_iter().zip(headers) {
                let template = Template::new(
                    "Top tube",
                    false,
                    [0., 15., 30., 45., 60.],
                    [vec![[0., 0.], [60., 0.]], Vec::new()],
                    None,
                )
                .localized(language, "top_head")
                .with_guides([0., -1., 0.], shape, None, false);
                assert_eq!(template.header, header);
            }
        }
    }

    #[test]
    fn portuguese_joints_name_the_head_tube_as_the_app_does() {
        for joint in ["top_head", "down_head"] {
            let label = Language::Pt.label(joint, "");
            assert!(label.ends_with("→ tubo da direção"), "{label}");
        }
    }

    /// F-R15-03: the PDF keeps what its face has and spells out the rest, the
    /// file name spells out every letter, and no name stops any writer.
    #[test]
    fn a_name_of_any_letters_is_written_without_question_marks() {
        let name = "Łódź Ångström Ærø – ČŽŠ ß ñ \"½\" 中 𝔅 e\u{301} 👨\u{200d}👩";
        let bytes = winansi(name);
        assert!(!bytes.contains(&b'?'), "{bytes:?}");
        // Š, Ž and the dash are the face's own; Ł and Č are spelled out.
        for byte in [0x8a, 0x8e, 0x96, b'L', b'C', 0xf3, 0xc6] {
            assert!(bytes.contains(&byte), "{byte:#x} {bytes:?}");
        }
        for long in [name.to_string(), name.repeat(8), "ź".repeat(300), "中".repeat(90)] {
            let template = Template::drill("Drill", Language::It, 80., false).identified(
                &Options {
                    member: Some(long.clone()),
                    project: format!("{long}\n2026-12-13"),
                    ..Options::default()
                },
                "drill:bb_shell",
                Default::default(),
            );
            template.svg();
            template.pdf(Paper::A4, "", "", None);
            assert!(!template.dxf("j", &long).contains('?'), "{long}");
            let file = template.export(Export::Dxf, "j", "", [0., 0.]);
            let file = file["filename"].as_str().unwrap();
            assert!(file.is_ascii(), "{file}");
            if long.starts_with('Ł') {
                assert!(file.starts_with("Lodz_Angstrom_AEro"), "{file}");
            }
        }
    }

    #[test]
    fn bench_symbols_use_winansi_in_both_languages() {
        for language in [Language::It, Language::En] {
            let template = Template::drill("Ø × ° estremità", language, 80., false);
            let pdf = template.pdf(Paper::A4, "", "", None);
            assert!(String::from_utf8_lossy(&pdf).contains("/WinAnsiEncoding"));
            let mut text = Content::new();
            template.pdf_text(&mut text, 10., 10., 10., template.label);
            let bytes = text.finish();
            let text = String::from_utf8_lossy(&bytes).to_uppercase();
            assert!(text.contains("D820D720B02065737472656D6974E0"), "{text}");
        }
    }

    #[test]
    fn loose_size_wraps_keep_the_s_and_xl_revisions_together() {
        let long = "Endurance Workshop Frame / YYYYYYYYYYYYYYY (2)";
        for (project, expected) in [
            ("Ridge / S (-1)", vec!["Ridge / S (-1) / r0123456789ab"]),
            (
                "Endurance Workshop Frame / S (-1)",
                vec!["Endurance Workshop Frame / S (-1)", "r0123456789ab"],
            ),
            (
                "Endurance Workshop Frame / XL (2)",
                vec!["Endurance Workshop Frame / XL (2)", "r0123456789ab"],
            ),
            (long, vec![&long[..38], "YYYY (2) / r0123456789ab"]),
        ] {
            let stamp = format!("{project} / r0123456789ab");
            let template = Template::drill("Drill", Language::En, 80., false).identified(
                &Options {
                    member: Some(stamp.clone()),
                    project: format!("{stamp}\n2026-12-13"),
                    ..Options::default()
                },
                "drill:bb_shell",
                Default::default(),
            );
            let mut expected = expected;
            expected.push("2026-12-13");
            assert_eq!(template.folio(), expected);
            assert!(template.svg().contains("r0123456789ab</text>"));
        }
    }

    #[test]
    fn long_bend_notes_do_not_share_a_line_with_seam_instructions() {
        let template = Template::new(
            "Right chainstay",
            false,
            [0., 15., 30., 45., 60.],
            [vec![[0., 0.], [60., 0.]], Vec::new()],
            None,
        )
        .localized(Language::En, "chain_drive_dropout")
        .with_guides([0., -1., 0.], "round", Some(314.4), true);
        let notes = template.notes();
        let row = |word: &str| {
            notes
                .labels
                .iter()
                .find(|(_, _, _, s)| s.contains(word))
                .unwrap()
                .1
        };
        assert!(row("Bend starts") - row("Printed side out") > 4.);
        assert!(template.svg().contains(r#"text-anchor="start">TOP 0°"#));
    }

    #[test]
    fn single_template_worker_matches_direct_files_and_bounds_tiling() {
        let template = Template::drill("Drill", Language::En, 500., false);
        for format in [Export::Pdf(Paper::Letter, None), Export::Dxf] {
            let job = json!([template, format, "drill:bb_shell", "", [50., 50.]]);
            let direct = template.export(format, "drill:bb_shell", "", [50., 50.]);
            let encoded = encode_template_file(&job).unwrap();
            assert_eq!(STANDARD.encode(encoded), direct["content_base64"]);
        }
        let huge = Template::drill("Drill", Language::En, 1e30, false);
        let job = json!([huge, Export::Pdf(Paper::A4, None), "drill", "", [50., 50.]]);
        assert!(encode_template_file(&job).is_err());
    }

    #[test]
    fn paper_width_is_compensated_once_and_dxf_keeps_the_nominal_seam() {
        let w = std::f64::consts::PI * 28.6;
        let raw = Template::drill("Drill", Language::En, w, false);
        let print = raw.paper();
        assert!((print.width - 90.4778684).abs() < 0.00001);
        assert_eq!(print.clock[4][0][0], print.width);
        assert_eq!(raw.clock[4][0][0], w);
        assert_eq!(raw.geometry()["width"], print.width);
        assert!(raw.dxf("test", "").contains(&format!("{w:.6}")));
    }

    #[test]
    fn tiles_cover_both_axes_and_share_registration_coordinates() {
        let tiles = Tiles::new(Paper::A4, 500., 398., 0.);
        assert_eq!([tiles.columns, tiles.rows], [3, 3]);
        assert_eq!(tiles.origin(1, 1), [171., 138.]);
        assert_eq!(tiles.marks(0, 0)[..2], tiles.marks(1, 0)[..2]);
        assert_eq!(tiles.marks(0, 0)[2..], tiles.marks(0, 1)[2..4]);
        let last = tiles.origin(2, 2);
        assert!(last[0] + tiles.viewport[0] >= 500.);
        assert!(last[1] + tiles.viewport[1] >= 398.);
    }

    /// Round 20, S9: a braze mark's number by the seam prints where the layout
    /// checked it, not where a clamp would move it.
    #[test]
    fn a_braze_number_by_the_seam_prints_where_it_was_checked() {
        let mark: WrapHole = serde_json::from_value(json!({"id":"m","number":7,"braze":"mark","drive_first":false,
            "head_at_top":false,"center":[0.6, 100.],"outlines":[[[0.2, 100.], [0.6, 99.6], [1.0, 100.], [0.6, 100.4], [0.2, 100.]]],
            "radius":0.4,"angle_deg":0.,"caption":["7","7"]}))
        .unwrap();
        let template = Template::drill("Drill", Language::En, 100., false).with_holes(vec![mark]).paper();
        let geometry = template.geometry();
        let label = geometry["hole_labels"].as_array().unwrap().iter().find(|l| l["text"] == "7").unwrap();
        let x = label["x"].as_f64().unwrap();
        assert!(x < 2., "the number is not by the seam: {x}");
        let format = Export::parse(Some(&json!("pdf")), Some(&json!("a4")), None).unwrap().unwrap();
        let export = template.export(format, "drill-test", "", [31.8; 2]);
        use base64::Engine;
        let file = base64::engine::general_purpose::STANDARD.decode(export["content_base64"].as_str().unwrap()).unwrap();
        let file = String::from_utf8_lossy(&file);
        let lines: Vec<&str> = file.lines().collect();
        let at = lines.windows(2).find(|w| w[1] == "(7) Tj").map(|w| w[0].split(' ').next().unwrap().parse::<f32>().unwrap()).unwrap();
        // A one-figure caption starts a millimetre left of its middle.
        assert!((at - pt(MARGIN + x - 1.)).abs() < 0.05, "{at} {}", pt(MARGIN + x - 1.));
    }
}
