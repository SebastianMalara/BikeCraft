//! Panel placement in the workspace beneath the ribbon. The project tree and
//! the default card footprint leave room for the drawing. The floating card
//! can move over that space independently. Narrow workspaces use a top sheet.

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
/// Default width for floating tool/report cards (`params_wide`) so labelled rows stay side-by-side
/// (`304 - 24 = 280 >= STACK_BELOW`) while fitting within the 1280×800 `max_width` budget.
const WIDE_CARD_DEFAULT: f32 = 304.0;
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
/// The side of a rail icon.
pub const RAIL_BUTTON: f32 = 32.0;

/// Where icon `i` goes in a rail `height` high: one column while it fits, then more columns, so
/// that no icon leaves a low window.
pub fn rail_slot(i: usize, height: f32) -> egui::Vec2 {
    if height >= 200.0 {
        return egui::vec2(8.0, if i == 0 { 8.0 } else { 14.0 + i as f32 * 38.0 });
    }
    let margin = ((height - RAIL_BUTTON) / 2.0).clamp(0.0, 8.0);
    let rows = (((height - 2.0 * margin + 2.0) / 34.0) as usize).max(1);
    egui::vec2(8.0 + (i / rows) as f32 * 36.0, margin + (i % rows) as f32 * 34.0)
}
/// Share of the work-area width that must stay free for the drawing.
pub const MIN_FREE_SHARE: f32 = 0.55;
/// The parameter panel grows with its content up to this share of the work-area height.
pub const PARAMS_MAX_HEIGHT_SHARE: f32 = 0.70;
/// Below this work-area height the parameter panel may use the whole height: it
/// sits beside the drawing, so taking more height costs the drawing nothing, while
/// 70 % of a short work area would hide most fields (found at 150 % UI scale).
pub const SHORT_WORK_HEIGHT: f32 = 640.0;
/// Below this window height (a phone on its side) an open panel takes the place of the
/// toolbar and of the tree ([`Request::params_short`]).
pub const SHORT_WINDOW: f32 = 480.0;
/// Up to this width (a zoomed phone) an open sheet takes the place of the tree's rail.
const NARROW_WINDOW: f32 = 320.0;
/// A panel on a short window at least this wide shows its drawing beside its fields ([`Layout::params_columns`]).
const COLUMNS_MIN_WIDTH: f32 = 480.0;
/// The widest such a panel gets, with its drawing and without: the canvas keeps the rest.
const SHORT_WIDTH: [f32; 2] = [596.0, 400.0];
/// Less canvas than this beside it goes to the panel.
const CANVAS_MIN_WIDTH: f32 = 200.0;
/// The docked sheet (narrow windows) takes at most this share of the height.
pub const SHEET_MAX_HEIGHT_SHARE: f32 = 0.45;
/// But never less than this on a small or zoomed phone: its header, two rows of buttons, the
/// strip that opens the drawing and two fields.
const SHEET_ROOM: f32 = 300.0;
/// The same for a check with its drawing open: a whole result shows under it.
const CHECK_SHEET_MAX_HEIGHT_SHARE: f32 = 0.90;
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

/// A user-moved or resized card, relative to the workspace's top left.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CardPrefs {
    pub position: Option<[f32; 2]>,
    pub size: Option<[f32; 2]>,
}

/// What the user chose for one workspace at one size class.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PanelPrefs {
    pub tree_width: f32,
    pub tree_collapsed: bool,
    pub params_width: f32,
    pub params_collapsed: bool,
    /// Legacy parameter dock. Old layouts inferred the tree side from it.
    pub params_edge: Edge,
    pub tree_edge: Option<Edge>,
    pub card: CardPrefs,
    pub wide_card: CardPrefs,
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
            tree_edge: None,
            card: CardPrefs::default(),
            wide_card: CardPrefs::default(),
            tree_inset: 0.0,
            params_inset: 0.0,
            params_drop: 0.0,
            window_width: WINDOW.default,
            window_offset: [0.0, 0.0],
        }
    }
}

impl PanelPrefs {
    pub fn tree_edge(self) -> Edge {
        self.tree_edge.unwrap_or_else(|| self.params_edge.other())
    }

    pub fn card(self, wide: bool) -> CardPrefs {
        if wide {
            self.wide_card
        } else {
            self.card
        }
    }

    pub fn card_mut(&mut self, wide: bool) -> &mut CardPrefs {
        if wide {
            &mut self.wide_card
        } else {
            &mut self.card
        }
    }

    /// Only the panel positions back to their defaults (sizes and states kept).
    pub fn without_moves(self) -> Self {
        let d = Self::default();
        Self {
            tree_inset: d.tree_inset,
            params_inset: d.params_inset,
            params_drop: d.params_drop,
            card: CardPrefs { position: None, ..self.card },
            wide_card: CardPrefs { position: None, ..self.wide_card },
            window_offset: d.window_offset,
            ..self
        }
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
    pub params_wide: bool,
    /// Height the parameter panel wants: header + body + footer.
    pub params_content: f32,
    /// The panel holds a drawing that explains its numbers (owner rule zero): it may use the
    /// free height like a short work area does, instead of stopping at
    /// [`PARAMS_MAX_HEIGHT_SHARE`], so the drawing and all its fields are in view together.
    pub params_drawing: bool,
    /// A floating window or panel with an embedded preview/plot that may use the free
    /// height so primary action buttons stay visible without raising [`Layout::params_min_height`].
    pub params_tall: bool,
    /// A diagram was explicitly expanded in the mobile parameter sheet.
    pub params_expanded_sheet: bool,
    /// The panel is a check: its results come after its drawing and its options.
    pub params_check: bool,
    /// The window is lower than [`SHORT_WINDOW`]: the panel is fixed and takes the full height.
    pub params_short: bool,
    /// The panel has a drawing, pinned or among its fields.
    pub params_beside: bool,
    /// The list was opened from the rail: with no room for both, it takes the panel's place.
    pub rail_list: bool,
    /// How many icons the rail shows.
    pub rail_icons: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub work: Rect,
    pub tree_mode: TreeMode,
    pub tree: Option<Rect>,
    pub params_mode: ParamsMode,
    pub params: Option<Rect>,
    /// The opening position before a remembered move or resize.
    pub default_params: Option<Rect>,
    pub params_min_height: f32,
    /// The panel's drawing stands beside its fields, not above them.
    pub params_columns: bool,
    /// How far the tree may move in from its edge.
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

pub const CARD_RESIZE_TARGET: f32 = 24.0;

fn finite(value: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value
    } else {
        fallback
    }
}

pub fn card_rect(work: Rect, at: egui::Pos2, size: egui::Vec2, min_height: f32) -> Rect {
    let inner = work.shrink(EDGE_GAP);
    let room = inner.size().max(egui::Vec2::ZERO);
    let size =
        egui::vec2(finite(size.x, PARAMS.default), finite(size.y, min_height)).clamp(egui::vec2(PARAMS.min, min_height).min(room), room);
    let at = pos2(finite(at.x, inner.left()), finite(at.y, inner.top()));
    Rect::from_min_size(at.clamp(inner.min, inner.min + room - size), size)
}

pub fn layout(req: &Request) -> Layout {
    let work = req.work;
    let prefs = req.prefs;
    let inner = work.shrink(EDGE_GAP);
    let budget = work.width() * (1.0 - MIN_FREE_SHARE);
    let tree_edge = prefs.tree_edge();
    let params_edge = tree_edge.other();
    // Reserve room for a default card even while it is closed. Opening one
    // must not change the tree width, side or rail.
    let tree_limit = budget - side(Some(PARAMS.min)) - 2.0 * EDGE_GAP;
    // No room for the whole tree beside a panel. A list asked for from the rail then takes the
    // panel's place: the panel stays open, but is not drawn.
    let no_room = tree_limit < TREE.min;
    let list = req.rail_list && req.tree && no_room;
    let params_open = req.params_open && !list;
    let params_short = req.params_short && !list;
    let sheet_alone = params_open && !prefs.params_collapsed && work.width() <= NARROW_WINDOW;
    let tree_shown = req.tree && !params_short && !sheet_alone;
    let forced_rail = tree_shown && no_room;
    let tree_mode = match (tree_shown, if no_room { !list } else { prefs.tree_collapsed }) {
        (false, _) => TreeMode::Hidden,
        (true, true) => TreeMode::Rail,
        (true, false) => TreeMode::Full,
    };
    let tree_width = match tree_mode {
        TreeMode::Hidden => None,
        TreeMode::Rail => Some(rail_slot(req.rail_icons.saturating_sub(1), inner.height()).x + RAIL_BUTTON + 8.0),
        TreeMode::Full => Some(TREE.clamp(prefs.tree_width).min(tree_limit.max(TREE.min))),
    };
    let tree_take = side(tree_width);
    let forced_sheet = params_open && (params_short || budget - tree_take < side(Some(PARAMS.min)) || work.width() <= 460.0);
    // On a short window with room for it, the sheet leaves the canvas free beside it, not below it.
    let short_wide = params_open && params_short && inner.width() >= COLUMNS_MIN_WIDTH;
    let params_mode = match (params_open, forced_sheet, prefs.params_collapsed && !req.params_wide) {
        (false, _, _) => ParamsMode::Closed,
        (true, _, true) => ParamsMode::Collapsed,
        (true, true, _) => ParamsMode::Sheet,
        (true, false, _) => ParamsMode::Floating,
    };
    let slack = (budget - tree_take - side(Some(PARAMS.min))).max(0.0);
    let clean = |v: f32| if v.is_finite() { v.max(0.0) } else { 0.0 };
    let tree_inset = if tree_mode == TreeMode::Full { clean(prefs.tree_inset).min(slack) } else { 0.0 };
    let tree = tree_width.map(|width| {
        let x = match tree_edge {
            Edge::Left => inner.left() + tree_inset,
            Edge::Right => inner.right() - tree_inset - width,
        };
        let mut rect = Rect::from_min_size(pos2(x, inner.top()), egui::vec2(width, inner.height()));
        // A rail lower than one button borrows the gaps around it.
        let short = (RAIL_BUTTON + 2.0).min(work.height()) - rect.height();
        if tree_mode == TreeMode::Rail && short > 0.0 {
            rect = rect.expand2(egui::vec2(0.0, short / 2.0));
        }
        // A low rail lies in rows: the card ends under the last one, the canvas has the rest.
        if tree_mode == TreeMode::Rail && rect.height() < 200.0 {
            let slot = |i| rail_slot(i, rect.height()).y;
            let used = (0..req.rail_icons).map(slot).fold(0.0, f32::max) + RAIL_BUTTON + slot(0);
            rect.set_height(used.min(rect.height()));
        }
        rect
    });

    let mut free = work;
    if tree.is_some() {
        match tree_edge {
            Edge::Left => free.min.x += tree_take + tree_inset,
            Edge::Right => free.max.x -= tree_take + tree_inset,
        }
    }
    // Leave room for the open drawing, its datum and reference controls, and a
    // complete labelled field even at the card's minimum width.
    let params_min_height = HEADER_HEIGHT + FOOTER_HEIGHT + if req.params_drawing { 412.0 } else { 56.0 };
    let collapsed = params_mode == ParamsMode::Collapsed;
    let default_params = params_open.then(|| {
        let max_width = (budget - tree_take - tree_inset - 2.0 * EDGE_GAP).max(PARAMS.min);
        let default_w =
            if req.params_wide && (prefs.params_width - PARAMS.default).abs() < 0.5 { WIDE_CARD_DEFAULT } else { prefs.params_width };
        let width = PARAMS.clamp(default_w).min(max_width);
        let cap = if forced_sheet {
            let share = match (req.params_expanded_sheet, req.params_check) {
                (true, true) => CHECK_SHEET_MAX_HEIGHT_SHARE,
                (true, false) => PARAMS_MAX_HEIGHT_SHARE,
                (false, _) => SHEET_MAX_HEIGHT_SHARE,
            };
            // A wider window needs only one row of buttons.
            (work.height() * share).max(if inner.width() < COLUMNS_MIN_WIDTH { SHEET_ROOM } else { 0.0 })
        } else if work.height() < SHORT_WORK_HEIGHT || req.params_drawing || req.params_wide || req.params_tall {
            inner.height()
        } else {
            PARAMS_MAX_HEIGHT_SHARE * work.height()
        };
        let height = if collapsed {
            HEADER_HEIGHT
        } else if params_short {
            inner.height().max(0.0)
        } else {
            req.params_content.max(params_min_height).min(cap).min(inner.height())
        };
        let (mut left, right) =
            if forced_sheet { (free.left() + EDGE_GAP, free.right() - EDGE_GAP) } else { (inner.left(), inner.right()) };
        if short_wide {
            // A strip of canvas too narrow for the bicycle is worth more as panel.
            let narrow = right - SHORT_WIDTH[usize::from(!req.params_beside)];
            if narrow - left >= CANVAS_MIN_WIDTH {
                left = narrow;
            }
        }
        let width = if forced_sheet { (right - left).max(0.0) } else { width.min(inner.width().max(0.0)) };
        let x = match params_edge {
            Edge::Left => left,
            Edge::Right => right - width,
        };
        let rect = Rect::from_min_size(pos2(x, inner.top()), egui::vec2(width, height));
        if short_wide {
            free.max.x = (rect.left() - EDGE_GAP).max(free.left());
        } else if collapsed || forced_sheet {
            free.min.y = (rect.bottom() + EDGE_GAP).min(free.bottom());
        } else {
            match params_edge {
                Edge::Left => free.min.x += side(Some(width)),
                Edge::Right => free.max.x -= side(Some(width)),
            }
        }
        rect
    });
    let params = default_params.map(|dock| {
        if forced_sheet {
            return dock;
        }
        let card = prefs.card(req.params_wide);
        let size = card.size.map_or(dock.size(), egui::Vec2::from);
        let size = egui::vec2(size.x, if collapsed { HEADER_HEIGHT } else { size.y });
        let legacy_x = match prefs.params_edge {
            Edge::Left => inner.left() + clean(prefs.params_inset),
            Edge::Right => inner.right() - size.x - clean(prefs.params_inset),
        };
        let legacy = pos2(legacy_x, inner.top() + clean(prefs.params_drop));
        let at = card.position.map_or_else(
            || if !req.params_wide && (prefs.params_inset != 0.0 || prefs.params_drop != 0.0) { legacy } else { dock.min },
            |at| work.min + egui::Vec2::from(at),
        );
        card_rect(work, at, size, if collapsed { HEADER_HEIGHT } else { params_min_height.min(dock.height()) })
    });
    // The drawing keeps clear of one column of icons only. The further columns of a low window's
    // rail lie over it: fitting it beside them would push its far readings off the screen.
    let spare = if tree_mode == TreeMode::Rail { (tree_take - side(Some(RAIL_WIDTH))).max(0.0) } else { 0.0 };
    match tree_edge {
        Edge::Left => free.min.x -= spare,
        Edge::Right => free.max.x += spare,
    }
    Layout {
        work,
        tree_mode,
        tree,
        params_mode,
        params,
        default_params,
        params_min_height,
        params_columns: short_wide && req.params_beside,
        slack,
        free,
        narrowed: tree_width.is_some_and(|w| tree_mode == TreeMode::Full && w < TREE.clamp(prefs.tree_width)),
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
            params_wide: false,
            params_content: 420.0,
            params_drawing: false,
            params_tall: false,
            params_expanded_sheet: false,
            params_check: false,
            params_short: false,
            params_beside: false,
            rail_list: false,
            rail_icons: 5,
        }
    }

    fn check(l: &Layout) {
        assert!(l.free_share() >= MIN_FREE_SHARE - 1e-4, "free share {} at {:?}", l.free_share(), l.work);
        for p in l.panels() {
            assert!(l.work.contains_rect(p), "panel {p:?} outside {:?}", l.work);
        }
        let area = l.drawing_area();
        for p in l.tree.into_iter().chain(l.default_params) {
            assert!(!p.intersects(area), "default bounds {p:?} over drawing {area:?}");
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
    fn a_low_rail_card_ends_under_its_rows() {
        for h in [40.0, 66.0, 90.0, 110.0, 160.0, 199.0] {
            let mut r = req(563.0, h);
            r.params_open = false;
            let card = layout(&r).tree.unwrap();
            let slots: Vec<_> = (0..r.rail_icons).map(|i| rail_slot(i, card.height())).collect();
            // The icons stand where they stood in the full height.
            // A rail lower than a button borrows the gaps around it.
            let height = (h - 2.0 * EDGE_GAP).max((RAIL_BUTTON + 2.0).min(h));
            let full: Vec<_> = (0..r.rail_icons).map(|i| rail_slot(i, height)).collect();
            assert_eq!(slots, full, "{h}: the icons moved");
            let bottom = slots.iter().map(|s| s.y).fold(0.0, f32::max) + RAIL_BUTTON;
            assert!(card.height() - bottom <= slots[0].y + 0.5, "{h}: {} empty under the icons", card.height() - bottom);
        }
        let mut tall = req(563.0, 700.0);
        tall.params_open = false;
        assert_eq!(layout(&tall).tree.unwrap().height(), 700.0 - 2.0 * EDGE_GAP);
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
    fn the_card_moves_independently_of_the_tree() {
        let mut r = req(1650.0, 962.0);
        r.prefs.params_edge = Edge::Left;
        r.prefs.tree_inset = 60.0;
        let initial = layout(&r);
        assert!(initial.tree.unwrap().left() > initial.work.center().x);
        r.prefs.card = CardPrefs { position: Some([1100.0, 75.0]), size: Some([450.0, 530.0]) };
        let moved = layout(&r);
        assert_eq!((moved.tree, moved.free), (initial.tree, initial.free));
        assert!(moved.params.unwrap().intersects(moved.tree.unwrap()));
        r.prefs.params_collapsed = true;
        let collapsed = layout(&r);
        assert_eq!(collapsed.params.unwrap().min, moved.params.unwrap().min);
        assert_eq!(collapsed.tree, initial.tree);
        r.params_open = false;
        assert_eq!(layout(&r).tree, initial.tree);
        r.params_open = true;
        r.prefs.params_collapsed = false;
        for (w, h) in [(1650.0, 962.0), (1280.0, 800.0), (853.0, 533.0), (390.0, 844.0)] {
            r.work = work(w, h);
            check(&layout(&r));
        }
        r.params_wide = true;
        let phone = layout(&r);
        assert_eq!(phone.params_mode, ParamsMode::Sheet);
        assert_eq!(phone.params, phone.default_params);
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
        // Floating windows and preview panels use the free height without inflating min_height.
        for (wide, preview) in [(true, false), (false, true)] {
            let mut w = req(1440.0, 724.0);
            w.params_wide = wide;
            w.params_tall = preview;
            w.params_content = 650.0;
            let l = layout(&w);
            assert!((l.params.unwrap().height() - 650.0).abs() < 0.01, "wide={wide} preview={preview}");
            assert!((l.params_min_height - (HEADER_HEIGHT + FOOTER_HEIGHT + 56.0)).abs() < 0.01);
            w.params_content = 260.0;
            assert!((layout(&w).params.unwrap().height() - 260.0).abs() < 0.01, "short window shrinks to content");
            // Saved small card sizes preserve deliberate user resizes.
            w.params_content = 650.0;
            w.prefs.card_mut(wide).size = Some([280.0, 320.0]);
            assert!((layout(&w).params.unwrap().height() - 320.0).abs() < 0.01);
            // Phone forced sheet keeps SHEET_MAX_HEIGHT_SHARE.
            w.work = work(390.0, 668.0);
            let phone = layout(&w);
            assert_eq!(phone.params_mode, ParamsMode::Sheet);
            assert!((phone.params.unwrap().height() - 668.0 * SHEET_MAX_HEIGHT_SHARE).abs() < 0.5);
        }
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
