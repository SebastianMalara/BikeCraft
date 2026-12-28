//! Where the words of each hole go on a wrap that is printed and cut: on the
//! tube, inside the wrap, and off the cut line, the holes and each other.
//!
//! No caption, number or braze mark sits in material that is cut away, nor
//! across its edge, and a number is nearer its own hole than any other. Where
//! that cannot be had the wrap is refused. The number is the hole's own on its
//! tube (`hole_wrap::place`), never the layout's.

use crate::hole_wrap::WrapHole;
type Point = [f64; 2];

/// What a printed wrap's writers share: the sheet's margins and which tiles
/// print a caption.
pub mod tile {
    pub const MARGIN: f64 = 12.;
    pub const TOP: f64 = 80.;
    pub const FOOTER: f64 = 64.;
    pub const OVERLAP: f64 = 15.;
    /// The pitch of the list of numbered holes.
    pub const LIST_STEP: f64 = 4.;
    /// The longest list a tile of the smallest paper carries with room for the
    /// tube under it. A PDF puts a longer one on pages of its own.
    pub const LIST_LINES: usize = 20;

    /// Whether the tile at `origin` prints a caption whose box is `frame`, all
    /// its lines together. A box that some tile holds whole prints on the
    /// tiles that do; one that none holds prints on every tile it touches, and
    /// the sheets join it.
    pub fn prints([x0, y0, x1, y1]: [f64; 4], origin: [f64; 2], viewport: [f64; 2]) -> bool {
        [[x0, x1], [y0, y1]].iter().enumerate().all(|(axis, &[low, high])| {
            let (start, end) = (origin[axis], origin[axis] + viewport[axis]);
            // The last tile starting at or before the box.
            let step = viewport[axis] - OVERLAP;
            let held = high <= (low / step).floor() * step + viewport[axis];
            (low >= start && high <= end) || (!held && low < end && high > start)
        })
    }
}

/// A number further than this from its hole reads as another one's: the
/// placing cost in millimetres that a number may reach.
const BESIDE: f64 = 25.;

/// The words of a wrap: what goes by each hole, and what the header block
/// lists under the numbers that stand in for words with no room (Unicode, plain).
#[derive(Default)]
pub(crate) struct Words<'a> {
    pub(crate) captions: Vec<Caption<'a>>,
    pub(crate) list: Vec<[String; 2]>,
}

/// One hole's words. `at` is their top left corner; `lines` are the Unicode
/// ones (SVG) and the plain ones (PDF, DXF).
pub(crate) struct Caption<'a> {
    pub(crate) hole: &'a WrapHole,
    pub(crate) lines: [Vec<String>; 2],
    pub(crate) size: f64,
    at: Point,
    pub(crate) width: f64,
}

impl Caption<'_> {
    pub(crate) fn left(&self) -> f64 {
        self.at[0]
    }

    pub(crate) fn middle(&self) -> f64 {
        self.at[0] + self.width / 2.
    }

    pub(crate) fn baseline(&self, line: usize) -> f64 {
        self.at[1] + self.size * (0.75 + 1.25 * line as f64)
    }

    /// The box all its lines take.
    pub(crate) fn frame(&self) -> [f64; 4] {
        let [width, height] = extent(&self.lines, self.size);
        [self.at[0], self.at[1], self.at[0] + width, self.at[1] + height]
    }
}

/// The wrap the words have to stay on: its size, the lines they must not
/// touch, the guide lines they had better not, and the cut end of the tube.
pub(crate) struct Sheet<'a> {
    pub(crate) width: f64,
    pub(crate) depth: f64,
    pub(crate) lines: Vec<Vec<Point>>,
    /// The closed outlines of the material that is cut away.
    pub(crate) cutouts: Vec<Vec<Point>>,
    pub(crate) guides: Vec<[Point; 2]>,
    pub(crate) cut: &'a [Point],
    /// A flat pattern is inside its closed outline; a wrap is below its cut.
    pub(crate) closed: bool,
}

type Rect = [f64; 4];

fn overlap(a: Rect, b: Rect) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

/// Whether the stroke from `a` to `b` enters the box (Liang-Barsky).
fn crosses([a, b]: [Point; 2], r: Rect) -> bool {
    let (mut from, mut to) = (0., 1.);
    for axis in 0..2 {
        let step = b[axis] - a[axis];
        if step == 0. {
            if a[axis] <= r[axis] || a[axis] >= r[axis + 2] {
                return false;
            }
            continue;
        }
        let (one, two) = ((r[axis] - a[axis]) / step, (r[axis + 2] - a[axis]) / step);
        from = f64::max(from, one.min(two));
        to = f64::min(to, one.max(two));
    }
    from < to
}

/// Whether `[x, y]` is inside the closed outline.
fn inside([x, y]: Point, outline: &[Point]) -> bool {
    outline.windows(2).filter(|s| (s[0][1] > y) != (s[1][1] > y)).filter(|s| x < s[0][0] + (y - s[0][1]) / (s[1][1] - s[0][1]) * (s[1][0] - s[0][0])).count() % 2 == 1
}

/// The distance from a box to the nearest point of a hole's edge.
fn distance([x0, y0, x1, y1]: Rect, hole: &WrapHole) -> f64 {
    let to = |&[x, y]: &Point| (x0 - x).max(x - x1).max(0.).hypot((y0 - y).max(y - y1).max(0.));
    hole.outlines.iter().flatten().map(to).fold(to(&hole.center) - hole.radius, f64::min)
}

impl Sheet<'_> {
    fn on_the_tube(&self, [x0, y0, x1, y1]: Rect) -> bool {
        let [x, y] = [(x0 + x1) / 2., (y0 + y1) / 2.];
        let at = self
            .cut
            .windows(2)
            .filter(|s| (s[0][0] - x) * (s[1][0] - x) <= 0. && s[0][0] != s[1][0])
            .map(|s| s[0][1] + (s[1][1] - s[0][1]) * (x - s[0][0]) / (s[1][0] - s[0][0]));
        if self.closed {
            at.filter(|&cut| cut < y).count() % 2 == 1
        } else {
            at.fold(f64::NEG_INFINITY, f64::max) < y
        }
    }

    /// The nearest free place for a `w` by `h` box by the hole at `from`, with
    /// its cost in millimetres; only places cheaper than `best` are looked for.
    /// `fits` has the last word on a box.
    fn place(&self, from: Point, [w, h]: Point, taken: &[Rect], best: f64, fits: impl Fn(Rect) -> bool) -> Option<(f64, Point)> {
        const CLEAR: f64 = 0.5;
        let (right, bottom) = (self.width - CLEAR - w, self.depth - CLEAR - h);
        if right < CLEAR || bottom < CLEAR {
            return None;
        }
        let gap = |from: f64, low: f64, size: f64| (low - from).max(from - low - size).max(0.);
        let steps = |high: f64| (0..).map(|i| CLEAR + f64::from(i)).take_while(move |v| *v < high).chain([high]);
        let mut rows: Vec<f64> = steps(bottom).collect();
        rows.sort_by(|a, b| gap(from[1], *a, h).total_cmp(&gap(from[1], *b, h)));
        let mut found: Option<(f64, Point)> = None;
        for y in rows {
            let limit = found.map_or(best, |f| f.0);
            if gap(from[1], y, h) >= limit {
                break;
            }
            for x in steps(right) {
                // Words off to one side of their hole read as a neighbour's.
                let near = gap(from[0], x, w).hypot(gap(from[1], y, h)) + 0.5 * (x + w / 2. - from[0]).abs();
                if near >= found.map_or(best, |f| f.0) {
                    continue;
                }
                let room = [x - CLEAR, y - CLEAR, x + w + CLEAR, y + h + CLEAR];
                if taken.iter().any(|&t| overlap(room, t))
                    || !self.on_the_tube(room)
                    // No edge crosses the box, so it is all in a hole or all out of it.
                    || self.cutouts.iter().any(|o| inside([x + w / 2., y + h / 2.], o))
                    || !fits([x, y, x + w, y + h])
                    || self.lines.iter().any(|l| l.windows(2).any(|s| crosses([s[0], s[1]], room)))
                {
                    continue;
                }
                let guides = self.guides.iter().filter(|&&g| crosses(g, room)).count();
                let cost = near + 2. * guides as f64;
                if cost < found.map_or(best, |f| f.0) {
                    found = Some((cost, [x, y]));
                }
            }
        }
        found
    }

    /// Every hole's words, whole on one line where there is room and broken
    /// between words where there is not. Words with no room at all are listed
    /// in the header block and their number goes by the hole; `None` when not
    /// even that fits. Nothing is ever written off the wrap, over a cut line or
    /// over other words. `taken` are boxes already written.
    pub(crate) fn captions<'h>(&self, holes: &'h [WrapHole], size: impl Fn(&WrapHole) -> f64, mut taken: Vec<[f64; 4]>) -> Option<Words<'h>> {
        let mut out = Words::default();
        let mut listed = Vec::new();
        for hole in holes {
            let size = size(hole);
            let letters = hole.caption[1].chars().count();
            let word = hole.caption.iter().flat_map(|c| c.split_whitespace()).map(|w| w.chars().count()).max().unwrap_or(1);
            let mut best: Option<(f64, Caption<'h>)> = None;
            for room in [letters, letters.div_ceil(2), letters.div_ceil(3), word] {
                let lines = [0, 1].map(|i| crate::miter_exports::within(&hole.caption[i], room.max(word)));
                let [width, height] = extent(&lines, size);
                // Each further line has to bring the words 10 mm nearer.
                let extra = 10. * (lines[0].len().max(lines[1].len()) - 1) as f64;
                let limit = best.as_ref().map_or(f64::INFINITY, |b| b.0 - extra);
                if let Some((cost, at)) = self.place(hole.center, [width, height], &taken, limit, |_| true) {
                    best = Some((cost + extra, Caption { hole, lines, size, at, width }));
                }
            }
            let caption = match best {
                Some((_, caption)) => caption,
                None => {
                    let number = hole.number.to_string();
                    let lines = [vec![number.clone()], vec![number.clone()]];
                    let [width, height] = extent(&lines, size);
                    // Nearer its own hole than any other, by half a millimetre.
                    let own = |at: Rect| {
                        let mine = distance(at, hole) + 0.5;
                        holes.iter().filter(|other| !std::ptr::eq(*other, hole)).all(|other| distance(at, other) > mine)
                    };
                    let (_, at) = self.place(hole.center, [width, height], &taken, BESIDE, own)?;
                    listed.push((hole.number, hole.caption.each_ref().map(|words| format!("{number} = {words}"))));
                    Caption { hole, lines, size, at, width }
                }
            };
            let [width, height] = extent(&caption.lines, size);
            taken.push([caption.at[0], caption.at[1], caption.at[0] + width, caption.at[1] + height]);
            out.captions.push(caption);
        }
        listed.sort_by_key(|entry| entry.0);
        out.list = listed.into_iter().map(|entry| entry.1).collect();
        Some(out)
    }
}

/// The box a caption's lines take: a letter is about 0.65 of its height wide.
fn extent(lines: &[Vec<String>; 2], size: f64) -> Point {
    let rows = lines[0].len().max(lines[1].len());
    let longest = lines.iter().flatten().map(|l| l.chars().count()).max().unwrap_or(0);
    [0.65 * size * longest as f64, size * (0.95 + 1.25 * (rows - 1) as f64)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_caption_prints_whole_where_a_tile_can_hold_it() {
        let on = |x0: f64, x1: f64| [0, 1, 2].map(|k| tile::prints([x0, 0., x1, 4.], [f64::from(k) * 85., 0.], [100., 100.]));
        assert_eq!(on(10., 40.), [true, false, false]);
        // Across the first tile's edge, whole on the second.
        assert_eq!(on(90., 120.), [false, true, false]);
        // In the overlap, whole on both.
        assert_eq!(on(86., 99.), [true, true, false]);
        // Too long for any: every tile it touches, and the sheets join it.
        assert_eq!(on(50., 180.), [true, true, true]);
    }

    /// Words with no room get a number, and a wrap with no room for that either
    /// is refused rather than written over.
    #[test]
    fn words_become_a_number_and_then_a_refusal() {
        let hole = |id: &str, x: f64| -> WrapHole {
            serde_json::from_value(serde_json::json!({"id":id,"number":if id == "one" {1} else {2},"braze":null,"drive_first":false,"head_at_top":false,
                "center":[x, 20.],"outlines":[],"radius":2.,"angle_deg":0.,
                "caption":["a-very-long-name-of-thirty-two-l 90°", "a-very-long-name-of-thirty-two-l 90"]}))
            .unwrap()
        };
        let cut = [[0., 0.], [60., 0.]];
        let sheet = |width: f64, depth: f64| Sheet { width, depth, lines: Vec::new(), cutouts: Vec::new(), guides: Vec::new(), cut: &cut, closed: false };
        let holes = [hole("one", 12.), hole("two", 34.)];
        let words = sheet(40., 60.).captions(&holes, |_| 3.2, Vec::new()).expect("room for numbers");
        assert_eq!(words.list.len(), 2);
        assert!(words.list[1][1].starts_with("2 = a-very-long-name"), "{:?}", words.list);
        assert_eq!(words.captions.iter().map(|c| c.lines[1].join("")).collect::<Vec<_>>(), ["1", "2"]);
        let [a, b] = [&words.captions[0], &words.captions[1]];
        assert!((a.left() - b.left()).abs() >= a.width || (a.baseline(0) - b.baseline(0)).abs() >= 3., "two on one spot");
        assert!(sheet(2., 60.).captions(&holes, |_| 3.2, Vec::new()).is_none());
        // Two holes on one spot: no number can be nearer one than the other.
        assert!(sheet(40., 60.).captions(&[hole("one", 20.), hole("two", 20.)], |_| 3.2, Vec::new()).is_none());
    }
}
