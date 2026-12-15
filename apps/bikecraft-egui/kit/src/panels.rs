//! Floating panels: sizes, edge docking and the protected drawing area
//! (UI plan `docs/planning/ui-solidcraft-style.md` §3.7).
//!
//! Pure layout: given the work area (under the ribbon, above the bottom bar),
//! the user's panel preferences and what is open, [`layout`] returns where the
//! project tree and the parameter panel go and the free rectangle left for the
//! drawing. The rules, in order:
//!
//! 1. Panels sit along the edges, [`EDGE_GAP`] from them, never over the centre:
//!    the tree on one side, the parameter panel on the other (right by default).
//! 2. At least [`MIN_FREE_SHARE`] of the work-area width stays free. When the
//!    user's widths leave less, the panels first narrow to their minimum widths,
//!    then the tree collapses to a [`RAIL_WIDTH`] icon rail, then the parameter
//!    panel docks as a sheet under the ribbon. Never two panels side by side.
//! 3. The parameter panel fits its content up to [`PARAMS_MAX_HEIGHT_SHARE`] of
//!    the work-area height (its body scrolls, the footer stays visible); a panel
//!    with a drawing ([`Request::params_drawing`]) may use the whole free height.
//! 4. Width, collapsed state, docking edge and a user-moved position are
//!    remembered per workspace and per window size class ([`SizeClass`],
//!    [`LayoutMemory`]).
//! 5. Panels move by their header: a moved panel keeps an inset from its edge
//!    (and the parameter panel a drop from the top); within [`SNAP`] of the edge
//!    it snaps back flush. The inset only uses the room rule 2 leaves, so after a
//!    window resize the panel is clamped back on screen, never outside it.
//!    Windows ([`window_rect`]) move and resize the same way, kept on screen.
//!
//! The drawing is then fitted inside [`Layout::free`] with a [`DRAWING_MARGIN`],
//! so no panel can cover the frame or the dimension being edited.

use egui::{pos2, Rect};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Default, minimum and maximum width of a panel, in points at 100 % UI scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    pub default: f32,
    pub min: f32,
    pub max: f32,
}

impl Limits {
    pub fn clamp(self, w: f32) -> f32 {
        if w.is_finite() {
            w.clamp(self.min, self.max)
        } else {
            self.default
        }
    }
}

pub const TREE: Limits = Limits { default: 240.0, min: 200.0, max: 320.0 };
pub const PARAMS: Limits = Limits { default: 280.0, min: 248.0, max: 360.0 };
/// Windows (wizard, studies, compare, archive, Settings).
pub const WINDOW: Limits = Limits { default: 720.0, min: 560.0, max: 960.0 };
/// Windows never take more than this share of the screen.
pub const WINDOW_MAX_SHARE: f32 = 0.85;
/// A panel dropped this close to its edge snaps flush to it (rule 6).
pub const SNAP: f32 = 24.0;
/// Distance of every panel from the work-area edges.
pub const EDGE_GAP: f32 = 8.0;
/// The tree collapsed to icons.
pub const RAIL_WIDTH: f32 = 48.0;
/// Share of the work-area width that must stay free for the drawing.
pub const MIN_FREE_SHARE: f32 = 0.55;
/// The parameter panel grows with its content up to this share of the work-area height.
pub const PARAMS_MAX_HEIGHT_SHARE: f32 = 0.70;
/// Below this work-area height the parameter panel may use the whole height: it
/// sits beside the drawing, so taking more height costs the drawing nothing, while
/// 70 % of a short work area would hide most fields (found at 150 % UI scale).
pub const SHORT_WORK_HEIGHT: f32 = 640.0;
/// The docked sheet (narrow windows) takes at most this share of the height.
pub const SHEET_MAX_HEIGHT_SHARE: f32 = 0.45;
/// Margin between the free area's edge and the frame's bounding box.
pub const DRAWING_MARGIN: f32 = 24.0;
/// Panel header (title, collapse, close) and footer (Cancel · Apply · Done).
pub const HEADER_HEIGHT: f32 = 40.0;
pub const FOOTER_HEIGHT: f32 = 48.0;

/// Window size classes for remembered layouts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SizeClass {
    /// Below 1280 points (tablets, small laptops).
    Compact,
    /// 1280 to 1799 points.
    Regular,
    /// 1800 points and wider.
    Wide,
}

impl SizeClass {
    pub fn of(window_width: f32) -> Self {
        if window_width < 1280.0 {
            SizeClass::Compact
        } else if window_width < 1800.0 {
            SizeClass::Regular
        } else {
            SizeClass::Wide
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            SizeClass::Compact => "compact",
            SizeClass::Regular => "regular",
            SizeClass::Wide => "wide",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Edge {
    Left,
    #[default]
    Right,
}

impl Edge {
    pub fn other(self) -> Edge {
        match self {
            Edge::Left => Edge::Right,
            Edge::Right => Edge::Left,
        }
    }
}

/// What the user chose for one workspace at one size class.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PanelPrefs {
    pub tree_width: f32,
    pub tree_collapsed: bool,
    pub params_width: f32,
    pub params_collapsed: bool,
    /// Edge of the parameter panel; the tree takes the other one.
    pub params_edge: Edge,
    /// Distance the user moved the tree in from its edge (0 = flush).
    pub tree_inset: f32,
    /// Distance the user moved the parameter panel in from its edge.
    pub params_inset: f32,
    /// Distance the user moved the parameter panel down from the top.
    pub params_drop: f32,
    /// Width of the windows.
    pub window_width: f32,
    /// Offset of the windows from the screen centre.
    pub window_offset: [f32; 2],
}

impl Default for PanelPrefs {
    fn default() -> Self {
        Self {
            tree_width: TREE.default,
            tree_collapsed: false,
            params_width: PARAMS.default,
            params_collapsed: false,
            params_edge: Edge::Right,
            tree_inset: 0.0,
            params_inset: 0.0,
            params_drop: 0.0,
            window_width: WINDOW.default,
            window_offset: [0.0, 0.0],
        }
    }
}

impl PanelPrefs {
    /// Only the panel positions back to their defaults (sizes and states kept).
    pub fn without_moves(self) -> Self {
        let d = Self::default();
        Self { tree_inset: d.tree_inset, params_inset: d.params_inset, params_drop: d.params_drop, window_offset: d.window_offset, ..self }
    }
}

/// An inset within [`SNAP`] of the edge snaps flush; never negative.
pub fn snap(inset: f32) -> f32 {
    if !inset.is_finite() || inset <= SNAP {
        0.0
    } else {
        inset
    }
}

/// Remembered [`PanelPrefs`] per workspace and size class ("progetto/regular").
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LayoutMemory(pub BTreeMap<String, PanelPrefs>);

impl LayoutMemory {
    fn key(workspace: &str, class: SizeClass) -> String {
        format!("{workspace}/{}", class.key())
    }
    pub fn get(&self, workspace: &str, class: SizeClass) -> PanelPrefs {
        self.0.get(&Self::key(workspace, class)).copied().unwrap_or_default()
    }
    pub fn set(&mut self, workspace: &str, class: SizeClass, prefs: PanelPrefs) {
        let key = Self::key(workspace, class);
        if prefs == PanelPrefs::default() {
            self.0.remove(&key);
        } else {
            self.0.insert(key, prefs);
        }
    }
    /// Settings → Layout → Reset layout.
    pub fn reset(&mut self) {
        self.0.clear();
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeMode {
    Hidden,
    Rail,
    Full,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParamsMode {
    Closed,
    /// Only its header shows, in its corner.
    Collapsed,
    Floating,
    /// Docked under the ribbon across the work area (narrow windows).
    Sheet,
}

#[derive(Clone, Copy, Debug)]
pub struct Request {
    pub work: Rect,
    pub prefs: PanelPrefs,
    /// The workspace has a tree.
    pub tree: bool,
    pub params_open: bool,
    /// Height the parameter panel wants: header + body + footer.
    pub params_content: f32,
    /// The panel holds a drawing that explains its numbers (owner rule zero): it may use the
    /// free height like a short work area does, instead of stopping at
    /// [`PARAMS_MAX_HEIGHT_SHARE`], so the drawing and all its fields are in view together.
    pub params_drawing: bool,
    /// A diagram was explicitly expanded in the mobile parameter sheet.
    pub params_expanded_sheet: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub work: Rect,
    pub tree_mode: TreeMode,
    pub tree: Option<Rect>,
    pub params_mode: ParamsMode,
    pub params: Option<Rect>,
    pub params_edge: Edge,
    /// The insets actually used (the remembered ones, clamped to the room left).
    pub tree_inset: f32,
    pub params_inset: f32,
    /// How far panels may move in from their edges together without breaking rule 2.
    pub slack: f32,
    /// Where the drawing may go (it is fitted inside with [`DRAWING_MARGIN`]).
    pub free: Rect,
    /// Rule 2 changed what the user chose (narrowed, rail, sheet).
    pub narrowed: bool,
    pub forced_rail: bool,
    pub forced_sheet: bool,
}

impl Layout {
    /// The free width as a share of the work-area width.
    pub fn free_share(&self) -> f32 {
        if self.work.width() <= 0.0 {
            return 0.0;
        }
        self.free.width() / self.work.width()
    }

    /// Every panel rectangle shown.
    pub fn panels(&self) -> Vec<Rect> {
        self.tree.into_iter().chain(self.params).collect()
    }

    /// The rectangle where the drawing is fitted.
    pub fn drawing_area(&self) -> Rect {
        self.free.shrink(DRAWING_MARGIN)
    }
}

/// Width a side takes from the work area (gap, panel, gap), 0 when nothing is there.
fn side(width: Option<f32>) -> f32 {
    width.map_or(0.0, |w| EDGE_GAP + w + EDGE_GAP)
}

pub fn layout(req: &Request) -> Layout {
    let work = req.work;
    let w = work.width().max(0.0);
    let mut tree_w = TREE.clamp(req.prefs.tree_width);
    let mut params_w = PARAMS.clamp(req.prefs.params_width);
    let mut tree_mode = match (req.tree, req.prefs.tree_collapsed) {
        (false, _) => TreeMode::Hidden,
        (true, true) => TreeMode::Rail,
        (true, false) => TreeMode::Full,
    };
    let mut params_mode = match (req.params_open, req.prefs.params_collapsed) {
        (false, _) => ParamsMode::Closed,
        (true, true) => ParamsMode::Collapsed,
        (true, false) => ParamsMode::Floating,
    };
    let tree_width = |mode: TreeMode, tw: f32| match mode {
        TreeMode::Hidden => None,
        TreeMode::Rail => Some(RAIL_WIDTH),
        TreeMode::Full => Some(tw),
    };
    // A collapsed or sheet-docked parameter panel takes no width beside the drawing.
    let params_width = |mode: ParamsMode, pw: f32| (mode == ParamsMode::Floating).then_some(pw);
    let free_w = |tm, tw, pm, pw| w - side(tree_width(tm, tw)) - side(params_width(pm, pw));

    let (mut narrowed, mut forced_rail, mut forced_sheet) = (false, false, false);
    let need = MIN_FREE_SHARE * w;
    if free_w(tree_mode, tree_w, params_mode, params_w) < need {
        // Step 1: minimum widths.
        narrowed = tree_w > TREE.min || params_w > PARAMS.min;
        tree_w = TREE.min;
        params_w = PARAMS.min;
    }
    if free_w(tree_mode, tree_w, params_mode, params_w) < need && tree_mode == TreeMode::Full {
        // Step 2: the tree becomes an icon rail.
        tree_mode = TreeMode::Rail;
        forced_rail = true;
    }
    if free_w(tree_mode, tree_w, params_mode, params_w) < need && params_mode == ParamsMode::Floating {
        // Step 3: the parameter panel docks as a sheet under the ribbon.
        params_mode = ParamsMode::Sheet;
        forced_sheet = true;
    }

    // Moved panels: the insets share the room rule 2 leaves (a collapsed header
    // moves too; the icon rail and the sheet stay docked). Clamped every frame, so a
    // smaller window brings a moved panel back on screen.
    let slack = (free_w(tree_mode, tree_w, params_mode, params_w) - need).max(0.0);
    let clean = |v: f32| if v.is_finite() { v.max(0.0) } else { 0.0 };
    let mut tree_inset = if tree_mode != TreeMode::Full { 0.0 } else { clean(req.prefs.tree_inset) };
    let mut params_inset =
        if matches!(params_mode, ParamsMode::Floating | ParamsMode::Collapsed) { clean(req.prefs.params_inset) } else { 0.0 };
    // A collapsed header takes no width beside the drawing: its inset costs no room.
    let params_costs = params_mode == ParamsMode::Floating;
    let used = tree_inset + if params_costs { params_inset } else { 0.0 };
    if used > slack {
        let k = slack / used;
        tree_inset *= k;
        if params_costs {
            params_inset *= k;
        }
    }
    let params_edge = req.prefs.params_edge;
    let tree_edge = params_edge.other();
    let inner = work.shrink(EDGE_GAP);
    let tree = tree_width(tree_mode, tree_w).map(|tw| match tree_edge {
        Edge::Left => {
            Rect::from_min_max(pos2(inner.left() + tree_inset, inner.top()), pos2(inner.left() + tree_inset + tw, inner.bottom()))
        }
        Edge::Right => {
            Rect::from_min_max(pos2(inner.right() - tree_inset - tw, inner.top()), pos2(inner.right() - tree_inset, inner.bottom()))
        }
    });
    let tree_side = side(tree_width(tree_mode, tree_w)) + if tree.is_some() { tree_inset } else { 0.0 };
    // A collapsed header may still move along the top, up to the tree.
    params_inset = params_inset.min((work.width() - tree_side - 2.0 * EDGE_GAP - params_w).max(0.0));

    let min_params = HEADER_HEIGHT + FOOTER_HEIGHT + 56.0;
    let params = match params_mode {
        ParamsMode::Closed => None,
        ParamsMode::Collapsed => Some(params_w),
        ParamsMode::Floating => Some(params_w),
        ParamsMode::Sheet => None,
    }
    .map(|pw| {
        let h = if params_mode == ParamsMode::Collapsed {
            HEADER_HEIGHT
        } else {
            let cap = if work.height() < SHORT_WORK_HEIGHT || req.params_drawing {
                inner.height()
            } else {
                PARAMS_MAX_HEIGHT_SHARE * work.height()
            };
            req.params_content.max(min_params).min(cap).min(inner.height())
        };
        // A collapsed header stays at the top: lower, it would push the drawing down.
        let drop = if params_mode == ParamsMode::Floating { clean(req.prefs.params_drop).min((inner.height() - h).max(0.0)) } else { 0.0 };
        let top = inner.top() + drop;
        match params_edge {
            Edge::Right => Rect::from_min_size(pos2(inner.right() - params_inset - pw, top), egui::vec2(pw, h)),
            Edge::Left => Rect::from_min_size(pos2(inner.left() + params_inset, top), egui::vec2(pw, h)),
        }
    })
    .or_else(|| {
        (params_mode == ParamsMode::Sheet).then(|| {
            // Across the work area beside the tree rail, under the ribbon.
            let (l, r) = match tree_edge {
                Edge::Left => (work.left() + tree_side, inner.right()),
                Edge::Right => (inner.left(), work.right() - tree_side),
            };
            let share = if req.params_expanded_sheet { PARAMS_MAX_HEIGHT_SHARE } else { SHEET_MAX_HEIGHT_SHARE };
            let h = req.params_content.max(min_params).min(share * work.height());
            Rect::from_min_size(pos2(l, inner.top()), egui::vec2((r - l).max(0.0), h))
        })
    });

    // The free area: between the sides, below a collapsed header or the sheet.
    let params_take = side(params_width(params_mode, params_w)) + if params_costs { params_inset } else { 0.0 };
    let left_take = match (tree_edge, tree.is_some()) {
        (Edge::Left, true) => tree_side,
        _ => 0.0,
    } + if params_edge == Edge::Left { params_take } else { 0.0 };
    let right_take = match (tree_edge, tree.is_some()) {
        (Edge::Right, true) => tree_side,
        _ => 0.0,
    } + if params_edge == Edge::Right { params_take } else { 0.0 };
    let mut free = Rect::from_min_max(pos2(work.left() + left_take, work.top()), pos2(work.right() - right_take, work.bottom()));
    if matches!(params_mode, ParamsMode::Collapsed | ParamsMode::Sheet) {
        if let Some(p) = params {
            // Truly uncovered: it starts below the panel (the drawing margin comes on top).
            free.min.y = free.min.y.max(p.bottom() + EDGE_GAP).min(free.max.y);
        }
    }
    if free.width() < 0.0 {
        free.max.x = free.min.x;
    }
    Layout {
        work,
        tree_mode,
        tree,
        params_mode,
        params,
        params_edge,
        tree_inset,
        params_inset,
        slack,
        free,
        narrowed,
        forced_rail,
        forced_sheet,
    }
}

/// Where a window goes: its remembered width (within [`WINDOW`] and at most
/// [`WINDOW_MAX_SHARE`] of the screen) and offset from the centre, clamped so
/// the whole window stays on `screen` [`EDGE_GAP`] from its edges.
pub fn window_rect(screen: Rect, prefs: &PanelPrefs, height: f32) -> Rect {
    let width = WINDOW.clamp(prefs.window_width).min(WINDOW_MAX_SHARE * screen.width()).max(0.0);
    let height = height.min(WINDOW_MAX_SHARE * screen.height()).max(0.0);
    let room = screen.shrink(EDGE_GAP);
    let max_dx = ((room.width() - width) / 2.0).max(0.0);
    let max_dy = ((room.height() - height) / 2.0).max(0.0);
    let [dx, dy] = prefs.window_offset.map(|v| if v.is_finite() { v } else { 0.0 });
    Rect::from_center_size(screen.center() + egui::vec2(dx.clamp(-max_dx, max_dx), dy.clamp(-max_dy, max_dy)), egui::vec2(width, height))
}

/// Fit a drawing of aspect `w / h` into `area`, centred: the protected drawing area.
pub fn fit_drawing(area: Rect, w: f32, h: f32) -> Rect {
    if w <= 0.0 || h <= 0.0 || area.width() <= 0.0 || area.height() <= 0.0 {
        return Rect::from_center_size(area.center(), egui::Vec2::ZERO);
    }
    let s = (area.width() / w).min(area.height() / h);
    Rect::from_center_size(area.center(), egui::vec2(w * s, h * s))
}

/// Which edge a panel dropped at `x` docks to (rule 6: it snaps to the nearer edge).
pub fn dock_edge(work: Rect, x: f32) -> Edge {
    if x < work.center().x {
        Edge::Left
    } else {
        Edge::Right
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn work(w: f32, h: f32) -> Rect {
        Rect::from_min_size(pos2(0.0, 144.0), egui::vec2(w, h))
    }

    fn req(w: f32, h: f32) -> Request {
        Request {
            work: work(w, h),
            prefs: PanelPrefs::default(),
            tree: true,
            params_open: true,
            params_content: 420.0,
            params_drawing: false,
            params_expanded_sheet: false,
        }
    }

    fn check(l: &Layout) {
        assert!(l.free_share() >= MIN_FREE_SHARE - 1e-4, "free share {} at {:?}", l.free_share(), l.work);
        let area = l.drawing_area();
        for p in l.panels() {
            assert!(l.work.contains_rect(p), "panel {p:?} outside {:?}", l.work);
            assert!(!p.intersects(area), "panel {p:?} over drawing {area:?}");
        }
        if let (Some(a), Some(b)) = (l.tree, l.params) {
            assert!(!a.intersects(b), "panels overlap");
        }
    }

    #[test]
    fn wide_window_keeps_user_widths() {
        let l = layout(&req(1920.0, 820.0));
        assert_eq!(l.tree_mode, TreeMode::Full);
        assert_eq!(l.params_mode, ParamsMode::Floating);
        assert!(!l.narrowed && !l.forced_rail && !l.forced_sheet);
        assert_eq!(l.tree.unwrap().width(), 240.0);
        assert_eq!(l.params.unwrap().width(), 280.0);
        check(&l);
    }

    #[test]
    fn tablet_collapses_tree_to_rail() {
        let l = layout(&req(1024.0, 560.0));
        assert_eq!(l.tree_mode, TreeMode::Rail);
        assert_eq!(l.params_mode, ParamsMode::Floating);
        check(&l);
    }

    #[test]
    fn very_narrow_docks_params_as_sheet() {
        let l = layout(&req(560.0, 600.0));
        assert_eq!(l.params_mode, ParamsMode::Sheet);
        assert!(l.forced_rail && l.forced_sheet);
        check(&l);
    }

    #[test]
    fn rules_hold_for_every_width_and_prefs() {
        for w in (480..=3000).step_by(16) {
            for (tw, pw, edge, tc, pc, inset) in [
                (240.0, 280.0, Edge::Right, false, false, 0.0),
                (320.0, 360.0, Edge::Left, false, false, 0.0),
                (999.0, 999.0, Edge::Right, false, true, 0.0),
                (200.0, 248.0, Edge::Left, true, false, 0.0),
                (240.0, 280.0, Edge::Right, false, false, 400.0),
                (320.0, 248.0, Edge::Left, false, true, 5000.0),
                (200.0, 360.0, Edge::Right, true, false, f32::NAN),
            ] {
                let mut r = req(w as f32, 700.0);
                r.prefs = PanelPrefs {
                    tree_width: tw,
                    params_width: pw,
                    params_edge: edge,
                    tree_collapsed: tc,
                    params_collapsed: pc,
                    tree_inset: inset,
                    params_inset: inset,
                    params_drop: inset,
                    ..Default::default()
                };
                check(&layout(&r));
                r.params_open = false;
                check(&layout(&r));
            }
        }
    }

    #[test]
    fn moved_panels_keep_their_place_and_come_back_on_screen() {
        let mut r = req(1920.0, 820.0);
        r.prefs.tree_inset = 60.0;
        r.prefs.params_inset = 100.0;
        r.prefs.params_drop = 50.0;
        let l = layout(&r);
        let inner = l.work.shrink(EDGE_GAP);
        assert_eq!(l.tree.unwrap().left(), inner.left() + 60.0);
        assert_eq!(l.params.unwrap().right(), inner.right() - 100.0);
        assert_eq!(l.params.unwrap().top(), inner.top() + 50.0);
        assert_eq!(l.free.left(), l.tree.unwrap().right() + EDGE_GAP);
        assert_eq!(l.free.right(), l.params.unwrap().left() - EDGE_GAP);
        check(&l);
        // A smaller window: the same remembered insets are clamped to the room left.
        r.work = work(1280.0, 500.0);
        let l = layout(&r);
        assert!(l.tree_inset + l.params_inset <= l.slack + 1e-3);
        assert!(l.params.unwrap().bottom() <= l.work.bottom() - EDGE_GAP + 1e-3);
        check(&l);
        // A tablet: the rail stays docked, the panel uses what room is left.
        r.work = work(1024.0, 500.0);
        let l = layout(&r);
        assert_eq!(l.tree_inset, 0.0);
        assert!(l.params_inset <= l.slack + 1e-3);
        check(&l);
        // No room at all (sheet): everything flush.
        r.work = work(560.0, 500.0);
        let l = layout(&r);
        assert_eq!((l.tree_inset, l.params_inset), (0.0, 0.0));
        check(&l);
    }

    #[test]
    fn snapping_and_windows() {
        assert_eq!(snap(23.0), 0.0);
        assert_eq!(snap(-5.0), 0.0);
        assert_eq!(snap(f32::NAN), 0.0);
        assert_eq!(snap(30.0), 30.0);
        let screen = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(1440.0, 900.0));
        let d = PanelPrefs::default();
        let r = window_rect(screen, &d, 500.0);
        assert_eq!(r.center(), screen.center());
        assert_eq!(r.width(), 720.0);
        // Width within its limits, offset clamped on screen.
        let p = PanelPrefs { window_width: 2000.0, window_offset: [5000.0, -5000.0], ..d };
        let r = window_rect(screen, &p, 500.0);
        assert_eq!(r.width(), WINDOW.max);
        assert!(screen.shrink(EDGE_GAP - 0.01).contains_rect(r), "{r:?}");
        assert_eq!(r.right(), screen.right() - EDGE_GAP);
        assert_eq!(r.top(), screen.top() + EDGE_GAP);
        // A small screen: at most 85 % of it, still on screen.
        let small = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(600.0, 400.0));
        let r = window_rect(small, &p, 900.0);
        assert!(r.width() <= 0.85 * 600.0 + 0.01 && r.height() <= 0.85 * 400.0 + 0.01);
        assert!(small.contains_rect(r));
        assert_eq!(PanelPrefs { params_width: 300.0, ..p }.without_moves().window_offset, [0.0, 0.0]);
        assert_eq!(PanelPrefs { params_width: 300.0, ..p }.without_moves().params_width, 300.0);
    }

    #[test]
    fn params_height_is_capped_and_footer_fits() {
        let mut r = req(1920.0, 800.0);
        r.params_content = 5000.0;
        let l = layout(&r);
        assert!((l.params.unwrap().height() - 0.7 * 800.0).abs() < 0.01);
        // Short work areas: the whole height.
        let mut short = req(1920.0, 400.0);
        short.params_content = 5000.0;
        assert!((layout(&short).params.unwrap().height() - (400.0 - 2.0 * EDGE_GAP)).abs() < 0.01);
        r.params_content = 10.0;
        assert!(layout(&r).params.unwrap().height() >= HEADER_HEIGHT + FOOTER_HEIGHT);
        // A panel with a drawing is not stopped at the share: it has the free height.
        let mut tall = req(1920.0, 800.0);
        tall.params_content = 5000.0;
        tall.params_drawing = true;
        assert!((layout(&tall).params.unwrap().height() - (800.0 - 2.0 * EDGE_GAP)).abs() < 0.01);
        tall.params_content = 500.0;
        assert!((layout(&tall).params.unwrap().height() - 500.0).abs() < 0.01, "it still only takes what it needs");
    }

    #[test]
    fn memory_is_per_workspace_and_size_class() {
        let mut m = LayoutMemory::default();
        let p = PanelPrefs { params_width: 320.0, ..Default::default() };
        m.set("progetto", SizeClass::Wide, p);
        assert_eq!(m.get("progetto", SizeClass::Wide), p);
        assert_eq!(m.get("progetto", SizeClass::Compact), PanelPrefs::default());
        assert_eq!(m.get("disegno", SizeClass::Wide), PanelPrefs::default());
        // Setting the defaults back forgets the entry.
        m.set("progetto", SizeClass::Wide, PanelPrefs::default());
        assert!(m.0.is_empty());
        m.set("progetto", SizeClass::Wide, p);
        m.reset();
        assert!(m.0.is_empty());
    }

    #[test]
    fn size_classes() {
        assert_eq!(SizeClass::of(1024.0), SizeClass::Compact);
        assert_eq!(SizeClass::of(1366.0), SizeClass::Regular);
        assert_eq!(SizeClass::of(1920.0), SizeClass::Wide);
        assert_eq!(dock_edge(work(1000.0, 500.0), 100.0), Edge::Left);
    }

    #[test]
    fn fit_keeps_aspect() {
        let r = fit_drawing(Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(400.0, 100.0)), 200.0, 100.0);
        assert_eq!(r.size(), egui::vec2(200.0, 100.0));
    }
}
