//! Where the words of each hole go on a wrap that is printed and cut: on the
//! tube, inside the wrap, and off the cut line, the holes and each other.

use crate::hole_wrap::WrapHole;
type Point = [f64; 2];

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
}

/// The wrap the words have to stay on: its size, the lines they must not
/// touch, the guide lines they had better not, and the cut end of the tube.
pub(crate) struct Sheet<'a> {
    pub(crate) width: f64,
    pub(crate) depth: f64,
    pub(crate) lines: Vec<Vec<Point>>,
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
    fn place(&self, from: Point, [w, h]: Point, taken: &[Rect], best: f64) -> Option<(f64, Point)> {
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
    /// between words where there is not. `taken` are boxes already written.
    pub(crate) fn captions<'h>(&self, holes: &'h [WrapHole], size: impl Fn(&WrapHole) -> f64, mut taken: Vec<[f64; 4]>) -> Vec<Caption<'h>> {
        let mut out = Vec::new();
        for hole in holes {
            let size = size(hole);
            let letters = hole.caption[1].chars().count();
            let word = hole.caption.iter().flat_map(|c| c.split_whitespace()).map(|w| w.chars().count()).max().unwrap_or(1);
            let mut best: Option<(f64, Caption<'h>)> = None;
            for room in [letters, letters.div_ceil(2), letters.div_ceil(3), word] {
                let lines = [0, 1].map(|i| crate::miter_exports::within(&hole.caption[i], room.max(word)));
                let rows = lines[0].len().max(lines[1].len());
                let longest = lines.iter().flatten().map(|l| l.chars().count()).max().unwrap_or(0);
                let width = 0.65 * size * longest as f64;
                let height = size * (0.95 + 1.25 * (rows - 1) as f64);
                // Each further line has to bring the words 10 mm nearer.
                let extra = 10. * (rows - 1) as f64;
                let limit = best.as_ref().map_or(f64::INFINITY, |b| b.0 - extra);
                if let Some((cost, at)) = self.place(hole.center, [width, height], &taken, limit) {
                    best = Some((cost + extra, Caption { hole, lines, size, at, width }));
                }
            }
            // No free place at all: the words stay by their hole rather than go
            // missing. The fixtures of the tests never come to this.
            let caption = best.map(|b| b.1).unwrap_or_else(|| {
                let lines = [0, 1].map(|i| crate::miter_exports::within(&hole.caption[i], word));
                Caption { hole, lines, size, at: [0.5, hole.center[1]], width: 0.65 * size * word as f64 }
            });
            let height = size * (0.95 + 1.25 * (caption.lines[0].len().max(caption.lines[1].len()) - 1) as f64);
            taken.push([caption.at[0], caption.at[1], caption.at[0] + caption.width, caption.at[1] + height]);
            out.push(caption);
        }
        out
    }
}
