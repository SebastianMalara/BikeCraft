//! The parameter panel (§3.4, §3.7 rule 7): its frame (header, docking, footer),
//! the primary-dimensions form, the one-reading form and the renderer of every
//! [`crate::forms`] panel, with the lettered schematic of the real frame.

use bikecraft_ui_kit::panels::{self, ParamsMode};
use bikecraft_ui_kit::theme::{self, Tokens, size};
use bikecraft_ui_kit::widgets;
use egui::{Align2, Color32, CornerRadius, CursorIcon, Id, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use crate::app::{BikeCraftApp, PRIMARY};
use crate::commands;
use crate::engine::Engine;
use crate::forms::diagram::{self, Slot, Spec};
use crate::forms::tubi::section;
use crate::forms::{Behaviour, Kind, PlotSeries, ciclista::assisted};
use crate::workspace::{card, panel_header, window_moves};

/// An action a window uses as its Apply button when its edits are local to the
/// window (for example, recalculating a study).
pub(crate) const WINDOW_APPLY: &str = "window.apply";

/// A choice with more options than this gets a filter box (catalogue models).
const LONG_CHOICE: usize = 24;

/// Panel body heights used to size the parameter panel before drawing it.
const SCHEMATIC_HEIGHT: f32 = 120.0;
const TUBE_DIAGRAM_OPEN: &str = "tube_diagram_open";
/// The Primary dimensions diagram, at most this high.
const DIAGRAM_HEIGHT: f32 = 150.0;
const REAR_DIAGRAM_HEIGHT: f32 = 276.0;
pub(crate) fn is_check_cmd(cmd: &str) -> bool {
    matches!(cmd, "mass" | "tolerances" | "steering" | "lean" | "fork_travel" | "uci" | "inspection" | "drive_compat")
}

pub(crate) fn diagram_open_key(id: &str) -> &'static str {
    match id {
        "guide_fit" | "assisted_fit" => "diagram_open_fit",
        "guide_fixture" | "guide_cut" | "cut_list" | "tube_stock" => "diagram_open_workshop",
        "guide_photo" | "vs_photo" => "diagram_open_photo",
        "rear" => "diagram_open_rear",
        "fork" => "diagram_open_fork",
        "headset" => "diagram_open_headset",
        "stem" => "diagram_open_stem",
        "handlebar" | "handlebar-flat" | "handlebar-flat-upsweep" | "handlebar-drop" => "diagram_open_handlebar",
        "saddle" | "saddle-detached" | "saddle-height" | "saddle-xy" | "saddle-clamp" => "diagram_open_saddle",
        "seatpost"
        | "seatpost-rigid"
        | "seatpost-rigid-calc"
        | "seatpost-rigid-detached"
        | "seatpost-dropper"
        | "seatpost-dropper-calc"
        | "seatpost-dropper-detached" => "diagram_open_seatpost",
        "references" => "diagram_open_references",
        "solve_modes" => "diagram_open_solve_modes",
        "wheels" => "diagram_open_wheels",
        "lock" | "frame_lock" => "diagram_open_frame_lock",
        "features" | "frame_feature" | "frame_placement" | "frame_boss" | "frame_guide" | "frame_port" | "frame_pair" | "frame_lever" => {
            "diagram_open_features"
        }
        "vents" | "frame_vents" => "diagram_open_vents",
        "joints" | "frame_joints" | "frame_joint_override" => "diagram_open_joints",
        "sleeves" | "frame_sleeve_upper" | "frame_sleeve_lower" | "frame_slot" | "frame_gusset_top" | "frame_gusset_head"
        | "frame_gusset_bb" => "diagram_open_sleeves",
        "frame_special" | "special" | "special_tandem" | "special_longtail" | "special_cargo" | "special_wheel_deck" => {
            "diagram_open_special"
        }
        "sections" | "seatstays" | "chainstays" | "tube_sections" | "seatstay_section" | "chainstay_section" | "stay_bend"
        | "stay_bend-seat" => TUBE_DIAGRAM_OPEN,
        "motor" | "motor-outer" | "motor-rack" | "motor-none" => "diagram_open_motor",
        "routing" | "cable_guide" | "cable_guide-placed" | "cable_route" | "cable_overview" | "boss_access" | "cable_steering" => {
            "diagram_open_routing"
        }
        "miters" | "miter_templates" | "export_miter_pack" | "miter_joint" | "miter_joint-wrap" => "diagram_open_miters",
        "profile" | "tube_profile" | "tube_profile-section" | "tube_profile-path" => "diagram_open_profile",
        "beam" | "beam-rear" => "diagram_open_beam",
        _ if id.starts_with("study_") => "diagram_open_studies",
        "chainrings" | "chainrings-cassette" => "diagram_open_chainrings",
        "gear_table" | "guide_gears" => "diagram_open_gears",
        "cranks" => "diagram_open_cranks",
        "chain" => "diagram_open_chain",
        "pedals" => "diagram_open_pedals",
        "derailleurs" | "derailleur_front" | "derailleur_rear" => "diagram_open_derailleurs",
        "drive_compat" => "diagram_open_drive_compat",
        "posture" => "diagram_open_posture",
        "shoes" | "shoes-platform" | "shoes-clipless" => "diagram_open_shoes",
        "slider_fit" | "slider_shell" | "rear_triangle" | "from_catalog" => "diagram_open_slider",
        _ if id.starts_with("check_") || is_check_cmd(id) => "diagram_open_checks",
        _ if id.starts_with("acc_") || crate::forms::componenti::accessory_panel(id) => "diagram_open_accessories",
        _ => "diagram_open_own_fork",
    }
}
/// What the diagram needs besides its picture (a three-line caption, the spacings, and what
/// `content_height` otherwise undercounts), so a panel that is not at its height cap has room
/// for it and its fields.
const CAPTION_SPACE: f32 = 124.0;
/// A body height that folds no drawing.
const UNFOLDED: f32 = 1000.0;
const ROW_STEP: f32 = 34.0;
/// The reference caption and its ground/frame switch on top of Dimensioni principali.
const REFERENCE_HEIGHT: f32 = 18.0 + size::CONTROL_HEIGHT + 8.0;

#[derive(Default)]
pub(crate) struct CardContent {
    pub height: f32,
    pub wide: bool,
    pub modal: bool,
    pub drawing: bool,
    pub tall: bool,
    /// A drawing that can stand beside the fields: the pinned one, or one among them.
    pub beside: bool,
}

pub(crate) fn panel_content(app: &BikeCraftApp) -> CardContent {
    if app.panel().is_some_and(|p| p.cmd == crate::app::DRIVE_CONFIG) {
        return CardContent { modal: true, ..Default::default() };
    }
    if let Some(panel) = app.panel().filter(|p| p.cmd == "size_run") {
        return CardContent { height: panel.measured.unwrap_or(520.0), wide: true, tall: true, beside: true, ..Default::default() };
    }
    if app.panel().is_some_and(|p| p.study.is_some()) {
        return CardContent { height: 560.0, wide: true, drawing: true, tall: true, beside: true, ..Default::default() };
    }
    let measured = app.panel().and_then(|p| p.measured);
    if let Some(form) = app.form() {
        let height = measured.unwrap_or_else(|| panels::HEADER_HEIGHT + 22.0 + form_height(&form) + panels::FOOTER_HEIGHT);
        let drawing = form.diagram.is_some() || form.schematic || form.fields.iter().any(|f| matches!(f.kind, Kind::PanelDiagram(_)));
        let inline = form.fields.iter().any(|f| inline_drawing(&f.kind));
        return CardContent {
            height,
            wide: form.window,
            drawing,
            tall: form.window || inline,
            beside: drawing || inline,
            ..Default::default()
        };
    }
    let primary = app.panel().is_some_and(|p| p.cmd == "primary");
    CardContent { height: measured.unwrap_or_else(|| content_height(app)), drawing: primary, beside: primary, ..Default::default() }
}

/// A drawing or a plot between a form's fields.
fn inline_drawing(kind: &Kind) -> bool {
    matches!(kind, Kind::Svg { .. } | Kind::Diagram { .. } | Kind::Plot { .. })
}

/// On a phone on its side ([`panels::Layout::params_columns`]) the drawing stands left of the
/// fields: take its column off `body`, for [`widgets::beside_fields`].
fn split_columns(app: &BikeCraftApp, ui: &Ui, body: &mut Rect) -> bool {
    const FIELDS: f32 = 284.0;
    let columns = app.probe.layout.is_some_and(|l| l.params_columns)
        || app.panel().is_some_and(|p| p.cmd == "special" && body.width() >= 560.0);
    let column = columns.then(|| {
        let split = (body.right() - FIELDS).min(body.left() + 282.0);
        let left = Rect::from_min_max(body.min, pos2(split - 12.0, body.bottom()));
        body.min.x = split;
        left
    });
    widgets::set_drawing_column(ui, column, app.panel().map_or(0, |p| p.opened));
    column.is_some()
}

/// The open panel holds a drawing that explains its numbers (rule zero): the layout lets it
/// use the free height ([`panels::Request::params_drawing`]).
pub fn panel_has_drawing(app: &BikeCraftApp) -> bool {
    app.panel().is_some_and(|p| {
        if is_check_cmd(p.cmd)
            || matches!(
                p.cmd,
                "assisted_fit"
                    | "cut_list"
                    | "tube_stock"
                    | "vs_photo"
                    | "rear_triangle"
                    | "from_catalog"
                    | "special"
                    | "routing"
                    | "miters"
                    | "miter_templates"
                    | "export_miter_pack"
                    | "chainrings"
                    | "cranks"
                    | "chain"
                    | "gear_table"
                    | "pedals"
                    | "derailleurs"
                    | "posture"
                    | "shoes"
            )
        {
            return app.form().is_some_and(|form| form.diagram.is_some());
        }
        matches!(
            p.cmd,
            "primary"
                | "rear"
                | "fork"
                | "headset"
                | "references"
                | "solve_modes"
                | "wheels"
                | "sections"
                | "seatstays"
                | "chainstays"
                | "power_unit"
                | "add_tube"
                | "beam"
                | "profile"
                | "lock"
                | "features"
                | "vents"
                | "joints"
                | "sleeves"
        ) || crate::forms::componenti::accessory_panel(p.cmd)
            || crate::forms::studi::persists(p.cmd)
            || matches!(p.cmd, "stem" | "handlebar") && crate::forms::componenti::mounted_cockpit(&app.doc().document)
            || matches!(p.cmd, "saddle" | "seatpost") && crate::forms::componenti::mounted_seating(&app.doc().document)
    })
}

pub(crate) fn drawing_expanded(app: &BikeCraftApp) -> bool {
    app.panel().is_some_and(|p| {
        if p.cmd == "size_run" {
            return true;
        }
        // The slider strip and chips stay folded on phones, but leave the
        // controls the same scrollable space as an expanded drawing.
        if crate::forms::studi::persists(p.cmd)
            || matches!(p.cmd, "from_catalog" | "rear_triangle" | "gear_table") && panel_has_drawing(app)
        {
            return true;
        }
        p.cmd != "primary"
            && app.settings.flags.get(diagram_open_key(p.cmd)).copied().unwrap_or_default()
            && (p.cmd == "special" || panel_has_drawing(app))
    })
}

/// Remember the height the panel's content took (header, body content and
/// footer). When it changed, the frame is laid out again before it is shown, so
/// the panel never opens cut short of its last field.
pub(crate) fn remember_height(app: &mut BikeCraftApp, ctx: &egui::Context, wanted: f32, had_focus: Option<usize>) {
    let Some(p) = app.panel_mut() else { return };
    let wanted = wanted.ceil();
    if p.measured.is_none_or(|m| (m - wanted).abs() > 0.5) {
        p.measured = Some(wanted);
        if p.focus.is_none() {
            p.focus = had_focus;
        }
        ctx.request_discard("parameter panel height");
    }
}

/// Scroll bars of the panel bodies: always shown while the content is taller
/// than the body, with a strong fade at the edge that has more to show.
fn body_scroll_style(ui: &mut Ui) {
    // Keep the thin visual bar without letting its interactive track overlap body buttons.
    ui.spacing_mut().scroll = egui::style::ScrollStyle {
        bar_width: 6.0,
        floating_allocated_width: 7.0,
        fade: egui::style::ScrollFadeStyle { strength: 1.0, size: 28.0 },
        ..egui::style::ScrollStyle::thin()
    };
}

/// A drawing is as tall as its width allows. In a body that holds one, a width that changed
/// with the scroll bar could bring the bar and take it away for ever: the width to draw in,
/// with the bar's place kept, shown or not.
pub(crate) fn drawing_width(body: &Ui) -> f32 {
    body.available_width() - body.spacing().scroll.allocated_width()
}

fn holds_drawing(form: &crate::forms::Form) -> bool {
    form.diagram.is_some()
        || form.schematic
        || form.fields.iter().any(|f| matches!(f.kind, Kind::PanelDiagram(_)) || inline_drawing(&f.kind))
}

fn content_height(app: &BikeCraftApp) -> f32 {
    match app.panel() {
        Some(p) if p.cmd == "primary" => {
            panels::HEADER_HEIGHT
                + 12.0
                + DIAGRAM_HEIGHT
                + CAPTION_SPACE
                + 10.0
                + REFERENCE_HEIGHT
                + PRIMARY.len() as f32 * ROW_STEP
                + 34.0
                + 4.0 * 22.0
                + 20.0
                + panels::FOOTER_HEIGHT
        }
        Some(p) if p.cmd == "dimension" => panels::HEADER_HEIGHT + 10.0 + ROW_STEP + 56.0 + panels::FOOTER_HEIGHT,
        // A command without a panel yet (its phase note).
        Some(_) => panels::HEADER_HEIGHT + 190.0 + panels::FOOTER_HEIGHT,
        None => 0.0,
    }
}

/// The same pending Apply rendered in the footer and checked before leaving.
#[inline(never)]
pub(crate) fn footer_has_pending_apply(app: &BikeCraftApp, form: Option<&crate::forms::Form>) -> bool {
    use crate::forms::componenti::{self, deferred};
    let Some(panel) = app.panel() else { return false };
    if app.staged_panel() || crate::workspace::plan_door::stay_pending(app) || deferred::dirty(app) {
        return true;
    }
    if panel.drive.is_some() {
        return app.typed_panel_pending_in(None);
    }
    !form.is_some_and(|form| form.read_only) && !componenti::cockpit_blocked(app) && app.typed_panel_pending_in(form)
}

/// The reason a disabled Apply cannot run, in the plan's priority order: a
/// named prerequisite or lock, a load or failed load, an already-attached
/// state, then the generic «edit a value».
fn disabled_apply_reason(
    app: &BikeCraftApp,
    form: Option<&crate::forms::Form>,
    blocked: bool,
    tube_locked: bool,
    tube_loading: bool,
    special_locked: bool,
) -> Option<String> {
    let lang = app.lang();
    if blocked {
        return crate::forms::componenti::cockpit_block_error(app);
    }
    // Loading and failed loading each say so in their own words.
    if let Some((_, message)) = form.filter(|f| !f.partial).and_then(|f| f.deferred.as_ref()) {
        return Some(message.clone());
    }
    if tube_locked {
        return Some(lang.t("extraTube.locked").to_owned());
    }
    if tube_loading {
        return Some(lang.t("diagram.loading").to_owned());
    }
    if special_locked {
        return Some(lang.t("special.catalog.locked").to_owned());
    }
    if form.is_some_and(|f| f.read_only) {
        return None;
    }
    Some(lang.t("refusal.editToApply").to_owned())
}

pub fn params_panel(app: &mut BikeCraftApp, ui: &mut Ui, rect: Rect, mode: ParamsMode) {
    let t = app.tokens;
    let lang = app.lang();
    let Some((cmd_id, target, opened)) = app.panel().map(|p| (p.cmd, p.target, p.opened)) else { return };
    let cmd = commands::find(cmd_id);
    let title = panel_title(lang, cmd_id, target);
    let icon = match target {
        None if cmd_id != "dimension" => cmd.map_or("sliders-horizontal", |c| c.icon),
        _ => "pencil-ruler",
    };
    if app.panel().is_some_and(|p| p.study.is_some()) {
        kinematics_window(app, ui, title, icon);
        return;
    }
    if cmd_id == "size_run" {
        window(app, ui, title, icon, None);
        return;
    }
    if cmd_id == crate::app::DRIVE_CONFIG {
        crate::forms::trasmissione::drive_door::window(app, ui, title, icon);
        return;
    }
    let mut form = app.form();
    if let Some(form) = form.as_ref().filter(|form| form.window) {
        window(app, ui, title, icon, Some(form));
        return;
    }
    widgets::paint_card(ui, rect, &t);
    ui.painter().rect_filled(rect.shrink(1.0), CornerRadius::same(size::RADIUS_LG - 1), t.panel);
    let collapsed = mode == ParamsMode::Collapsed;
    let special = cmd_id == "special";
    let special_dirty = special && app.typed_panel_pending_in(form.as_ref());
    // Footer, always visible. Balance horizontal padding (left + right = 24 pt) against
    // viewport edge proximity so 24 pt resize handles never overlap body or footer buttons.
    let pads @ (left_pad, right_pad) = card::side_pads(app.probe.layout, rect, mode == ParamsMode::Sheet);
    let done_label = if app.wheel_side_pending() { "panel.applyOtherSide" } else { "done" };
    let apply = footer_has_pending_apply(app, form.as_ref());
    // A saved SHIS selection can be reapplied while catalogue mode wins (D6/D11).
    let shis_reapply = cmd_id == "headset"
        && form.as_ref().is_some_and(|form| {
            form.field("headset_preset").is_some_and(|field| field.value != "custom")
                && app
                    .panel()
                    .is_some_and(|p| diagram::cockpit_headset_mode(app, form, &p.draft, &p.sel) == crate::forms::HeadsetMode::Catalogue)
        });
    let apply_label = if special {
        crate::forms::telaio::special_caption(app)
    } else {
        lang.t(if shis_reapply && !apply { "catalogPreset.apply" } else { "apply" })
    };
    // Nothing to edit (a result table, a list of checks): one Close button.
    let closes = if special {
        !special_dirty && !app.pending_repair
    } else {
        !app.pending_repair && !apply && (matches!(cmd_id, "add_dim" | "add_note") || form.as_ref().is_some_and(|f| f.read_only))
    };
    let special_touch = special && !closes && mode == ParamsMode::Sheet;
    let labels: &[&str] = match cmd_id {
        _ if closes => &[lang.t("common.close")],
        "special" => &[apply_label, lang.t("cancel")],
        "add_tube" if !app.pending_repair && !apply => &[lang.t("done"), lang.t("cancel")],
        _ => &[lang.t(done_label), apply_label, lang.t("cancel")],
    };
    // Compatibility closes from its header: on a phone its results take the empty footer.
    let bare = mode == ParamsMode::Sheet && cmd_id == "drive_compat" && !app.pending_repair;
    let (mut foot, foot_inner, recovery) = if collapsed || bare {
        (Rect::from_min_max(rect.left_bottom(), rect.max), rect, None)
    } else {
        footer_rows_with_height(app, ui, rect, pads, labels, if special_touch { size::BENCH_HEIGHT } else { size::CONTROL_HEIGHT })
    };
    let (summary_short, summary_row) = if special && !closes && !collapsed {
        let room = foot_inner.width() - labels.iter().map(|label| footer_label_width(ui, label, t.text) + FOOTER_GAP).sum::<f32>();
        let summary = crate::forms::telaio::special_summary(app);
        let short = short_screen(ui.ctx()) && summary.is_some_and(|s| footer_label_width(ui, s, t.text) > room);
        let beside = !app.pending_repair && summary.is_some_and(|s| {
            let label = if short || s.is_empty() { crate::forms::telaio::special_see(lang) } else { s };
            footer_label_width(ui, label, t.text) <= room
        });
        let row = (!beside).then(|| {
            let height = if special_touch { size::BENCH_HEIGHT } else { size::CONTROL_HEIGHT };
            let bottom = foot.top();
            foot.min.y -= height + 6.0;
            Rect::from_min_max(pos2(foot_inner.left(), foot.top() + 3.0), pos2(foot_inner.right(), bottom - 3.0))
        });
        (short, row)
    } else {
        (false, None)
    };
    header_beside(ui, &t, rect, foot_inner, icon, title);

    card::controls(app, ui, rect, title, false);
    let cb = Rect::from_min_size(pos2(rect.right() - 66.0, rect.top() + 6.0), vec2(28.0, 28.0));
    if mode != ParamsMode::Sheet
        && widgets::icon_button_at(
            ui,
            cb,
            if collapsed { "chevron-down" } else { "chevron-left" },
            &format!("{} (⌘E)", lang.t(if collapsed { "expand" } else { "collapse" })),
            t.icon,
            t.hover,
        )
        .clicked()
    {
        let mut p = app.prefs();
        p.params_collapsed = !collapsed;
        app.set_prefs(p);
    }
    let xb = Rect::from_min_size(pos2(rect.right() - 36.0, rect.top() + 6.0), vec2(28.0, 28.0));
    let close = widgets::icon_button_at(ui, xb, "x", lang.t("close"), t.icon, t.hover);
    if cmd_id == "drive_compat" && collapsed {
        card::focus_on_open(app, ui, &close);
    }
    card::focus_after_retry(app, ui, &close, form.as_ref());
    if close.clicked() {
        // A change waiting for the library's lock runs first.
        app.dismiss_panel();
        return;
    }
    if collapsed {
        return;
    }

    let mut body = Rect::from_min_max(
        pos2(rect.left() + left_pad, rect.top() + panels::HEADER_HEIGHT + 10.0),
        pos2(rect.right() - right_pad, foot.top() - 6.0),
    );
    let sheet = mode == ParamsMode::Sheet && !split_columns(app, ui, &mut body);
    let special_locked = cmd_id == "special" && crate::forms::telaio::special_locked(app);
    let tube_locked = cmd_id == "add_tube" && app.doc().drawing.scene["constraints"]["frame_locked"] == true;
    let tube_loading = cmd_id == "add_tube" && form.as_ref().is_some_and(|form| !form.read_only && form.fields.is_empty());
    let error = app.panel().and_then(|p| p.error.as_deref());
    // One refusal presentation for every panel: the reason shows above the footer, in view
    // whatever the body scrolls to, and the marked field is described by it.
    // A field's own error already stands beside that field.
    let error = error.filter(|e| !form.iter().any(|form| form.fields.iter().any(|f| f.error.as_deref() == Some(e))));
    let special_status = special.then(|| crate::forms::telaio::special_status(app)).flatten();
    let footer_status = match cmd_id {
        "special" => special_status.as_ref().map(|(message, ink)| (message.as_str(), *ink))
            .or_else(|| (special_dirty && !crate::forms::telaio::special_confirm_ready(app))
                .then(|| (crate::forms::telaio::special_calculating(lang), t.text_dim)))
            .or_else(|| app.pending_repair.then(|| (crate::forms::telaio::special_review(lang), t.text_dim))),
        _ if app.pending_repair && error.is_none() => Some((lang.t("pending_title"), t.text_dim)),
        _ => error.map(|message| (message, t.error)),
    };
    // E2: a disabled action says why, visibly, beside it. An error, the special
    // lock and the extra tube lock already say it on screen.
    let blocked = crate::forms::componenti::cockpit_blocked(app);
    let disabled = if cmd_id == "add_tube" && !apply { tube_loading } else { !closes && !(apply || shis_reapply && !blocked) };
    let reason = (!special && disabled && footer_status.is_none() && !tube_locked && !crate::forms::componenti::deferred::parked(app))
        .then(|| disabled_apply_reason(app, form.as_ref(), blocked, tube_locked, tube_loading, special_locked))
        .flatten();
    if let (Some(reason), Some(form)) = (&reason, &mut form) {
        form.notes.retain(|note| note != reason);
    }
    let unsaid =
        reason.as_deref().filter(|reason| footer_status.is_none() && !beside_footer(app, ui, rect, (foot, foot_inner), labels, reason));
    let (spare, unsaid) = split_reason(ui, lang, unsaid);
    let special_strip = footer_status.or(unsaid.map(|reason| (reason, t.text_dim))).and_then(|(message, ink)| {
        let line = summary_row.map(|row| {
            let text = ui.painter().layout(message.to_owned(), theme::font(size::FONT_SMALL), ink, row.width());
            let height = text.size().y.min(row.height() + body.height() * 0.4);
            let top = (row.center().y - height * 0.5).min(row.bottom() - height);
            body.max.y = body.max.y.min(top - 6.0);
            (Rect::from_min_size(pos2(row.left(), top), vec2(row.width(), height)), text, ink)
        }).unwrap_or_else(|| status_line(ui, &mut body, message, ink));
        if special { Some((message.to_owned(), line)) } else {
            paint_status(ui, &t, message, line);
            None
        }
    });
    let is_primary = cmd_id == "primary";
    let mut child = ui.new_child(
        egui::UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)).sense(Sense::focusable_noninteractive()),
    );
    app.probe.params_focus = Some((child.unique_id(), rect));
    child.ctx().accesskit_node_builder(child.unique_id(), |n| {
        n.set_bounds(crate::a11y::bounds(rect));
        n.set_role(egui::Role::Region);
        n.set_label(title);
    });
    child.set_clip_rect(body.expand2(vec2(4.0, 0.0)));
    body_scroll_style(&mut child);
    let diagram_top = child.cursor().top();
    let compatibility_cta = if cmd_id == "drive_compat" {
        form.as_mut().and_then(|form| {
            let field = form.fields.first_mut()?;
            if field.key != crate::forms::trasmissione::COMPAT_CONFIGURE {
                return None;
            }
            let response = widgets::wide_button(&mut child, &field.label, field.enabled);
            field.kind = Kind::Hidden;
            Some(response)
        })
    } else {
        None
    };
    if let Some(cta) = compatibility_cta.as_ref() {
        if cta.clicked() {
            // Remember the CTA so focus returns here when Configura closes.
            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::NULL.with("drive-compat-cta-opener"), Some(cta.id)));
            app.form_action(crate::forms::trasmissione::COMPAT_CONFIGURE);
            return;
        }
        card::focus_on_open(app, &child, cta);
    } else {
        card::focus_on_open(app, &child, &child.response());
    }
    let crowded = special && sheet || pinned_scrolls(&child, opened);
    let mut drawing =
        form.as_ref().filter(|_| !crowded).and_then(|form| pinned_drawing(app, &mut child, form, opened, body.height(), sheet));
    if !crowded && (sheet || short_of_height(app, rect)) {
        // A picture field of Joints is taller than the usual least room, and so is a
        // material row: its picker, mass and basis are read together.
        let picture = match cmd_id {
            "joints" => 48.0,
            "material" => 150.0,
            _ => 0.0,
        };
        leave_room(&child, opened, body.with_max_y(body.max.y - picture));
    }
    let pinned_height = child.cursor().top() - diagram_top;
    let (fields, taken) = spare_reason(&mut child, &t, body, spare, 98.0);
    body.max.y -= taken;
    // Each opening scrolls on its own: a new command starts at its first field.
    let seat_plan = cmd_id == "seatstays" && crate::forms::tubi::plan::active(app);
    let had_focus = app.panel().and_then(|p| p.focus);
    let group = child.data(|d| d.get_temp::<usize>(Id::NULL.with(("frame-group-start", opened))));
    let width = (is_primary || form.as_ref().is_some_and(holds_drawing)).then(|| drawing_width(&child));
    let mut area = egui::ScrollArea::vertical();
    if let Some(y) = child.data_mut(|d| d.remove_temp::<f32>(Id::NULL.with(("late-scroll", opened)))) {
        area = area.vertical_scroll_offset(y);
    }
    let out = area
        .id_salt(("params-scroll", opened, seat_plan, group.filter(|_| cmd_id == "sleeves")))
        .auto_shrink([false, false])
        .max_height(fields)
        .min_scrolled_height(0.0)
        // A scroll still on its way adds to the next one and can pass the field with the focus.
        .animated(false)
        .show(&mut child, |ui| {
            if let Some(width) = width {
                ui.set_max_width(width);
            }
            if is_primary {
                primary_form(app, ui, sheet, body.height());
            } else if let Some(form) = &form {
                if crowded {
                    drawing = pinned_drawing(app, ui, form, opened, body.height(), sheet);
                }
                form_panel(app, ui, form, sheet, drawing);
                if special {
                    crate::forms::telaio::update_special_preview(app, ui);
                }
                // On a phone stay-plan sheet the pinned schematic leaves a very short
                // scroll viewport; egui's focus scroll aligns against min_rect() rather
                // than the clip rect, so the last control (Aggiungi piega) can stop just
                // short of fully visible. Extra bottom room lets the focus scroll bring
                // it fully into view above the fixed footer. Other panels are unaffected.
                if mode == ParamsMode::Sheet && crate::forms::tubi::plan::active(app) {
                    ui.add_space(56.0);
                }
            } else if let Some(id) = target {
                reading_form(app, ui, id, sheet);
            } else {
                let phase = cmd.map_or("", |c| c.phase());
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(format!("{} {phase}", lang.t("phase")))
                            .font(theme::font_semibold(size::FONT_SMALL))
                            .color(t.accent)
                            .background_color(t.accent_soft),
                    );
                });
                ui.add_space(6.0);
                ui.label(egui::RichText::new(lang.t("stub_body")).size(size::FONT_BODY).color(t.text_dim));
            }
            widgets::reveal_focus(ui);
            if let Some(form) = form.as_ref().filter(|_| sheet && cmd_id == "material") {
                show_reading(ui, form, opened);
            }
        });
    if cmd_id == "material" {
        let waiting = form.as_ref().is_some_and(|f| f.deferred.is_some());
        hold_late_rows(&child, opened, waiting, form.as_ref().is_some_and(|f| f.field("mm.drawing").is_some()), &out);
    }
    if let Some(index) = drawing.and_then(|d| d.clicked) {
        focus_next_frame(app, &child, index);
    }
    // A closed strip or a note stands in for a drawing: the panel keeps the height the drawing
    // would take, or it would settle short of it and the drawing could not open again.
    let extra = ui.data_mut(|d| d.remove_temp::<f32>(Id::NULL.with("panel-extra"))).unwrap_or_default();
    remember_height(
        app,
        ui.ctx(),
        (body.top() - rect.top()) + out.content_size.y + pinned_height + extra + (rect.bottom() - body.bottom()),
        had_focus,
    );
    card::resize_handles(app, ui, rect, false);
    if let Some((message, line)) = special_strip.filter(|_| !crate::forms::telaio::special_confirm_ready(app)) {
        paint_status(ui, &t, &message, line);
    }
    let mut f = footer_row(ui, foot_inner, foot.height() > panels::FOOTER_HEIGHT);
    if closes {
        // Compatibility keeps its inline header Close, including while collapsed.
        if cmd_id != "drive_compat" && widgets::button(&mut f, lang.t("common.close"), widgets::Kind::Quiet, true).clicked() {
            app.dismiss_panel();
        }
        return;
    }
    if crate::forms::componenti::deferred::parked(app) {
        stop_button(app, &mut f);
        return;
    }
    if special {
        let enabled = crate::forms::telaio::special_confirm_ready(app);
        let button = if special_touch { widgets::touch_button } else { widgets::fitted_button };
        let confirm = button(&mut f, apply_label, widgets::Kind::Primary, enabled);
        if !enabled {
            if let Some((message, _)) = crate::forms::telaio::special_status(app) {
                why_disabled(app, &f, &confirm, &message);
            } else {
                f.ctx().accesskit_node_builder(confirm.id, |node| node.set_description(crate::forms::telaio::special_calculating(lang)));
            }
        }
        if confirm.clicked() {
            if app.pending_repair {
                app.answer_pending(Some(true));
            } else {
                app.apply_panel();
            }
            return;
        }
        if button(&mut f, lang.t("cancel"), widgets::Kind::Quiet, true).clicked() {
            app.close_panel();
            return;
        }
        if let Some(summary) = crate::forms::telaio::special_summary(app) {
            let see = crate::forms::telaio::special_see(lang);
            let label = if summary_short || summary.is_empty() { see } else { summary };
            let mut separate = summary_row.map(|rect| footer_row(ui, rect, false));
            let row = separate.as_mut().unwrap_or(&mut f);
            let reveal = button(row, label, widgets::Kind::Secondary, true);
            if !summary.is_empty() {
                row.ctx().accesskit_node_builder(reveal.id, |node| node.set_label(format!("{see} · {summary}")));
            }
            if reveal.clicked() {
                row.data_mut(|d| d.insert_temp(crate::forms::telaio::special_reveal(opened), true));
                row.ctx().request_repaint();
            }
        }
        pending_stay(app, &mut f, recovery);
        return;
    }
    let pending = apply || shis_reapply;
    if cmd_id == "add_tube" && !app.pending_repair && !apply {
        let (cancel, done) = (lang.t("cancel"), lang.t("done"));
        let width = footer_label_width(&f, cancel, t.text) + footer_label_width(&f, done, t.text) + FOOTER_GAP;
        let mut rect = f.max_rect();
        rect.min.x = rect.left().max(rect.right() - width - 1.0);
        let layout = egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true);
        let mut buttons = f.new_child(egui::UiBuilder::new().max_rect(rect).layout(layout));
        let cancel = widgets::button(&mut buttons, cancel, widgets::Kind::Quiet, true);
        let done = widgets::button(&mut buttons, done, widgets::Kind::Primary, !tube_locked && !tube_loading);
        if tube_locked {
            why_disabled(app, &buttons, &done, lang.t("extraTube.locked"));
        }
        if cancel.clicked() || done.clicked() && app.apply_panel() {
            crate::workspace::close_add_tube(app, buttons.ctx());
        }
        return;
    }
    // While the colour picker waits for its module, the wait modal owns the input:
    // the footer buttons stay visible but must not commit or discard behind it (MUST 03).
    let colour_wait = cmd_id == "colours" && crate::forms::diagram::colour_wait_active(app, f.ctx(), opened);
    let done = widgets::button(
        &mut f,
        lang.t(done_label),
        widgets::Kind::Primary,
        !blocked && !tube_locked && !tube_loading && (!special_locked || !pending),
    );
    if !colour_wait && done.clicked() {
        if cmd_id == "add_tube" && !app.pending_repair {
            if app.apply_panel() {
                crate::workspace::close_add_tube(app, f.ctx());
            }
        } else {
            app.finish_panel();
        }
        return;
    }
    let apply_enabled = apply || shis_reapply && !blocked;
    let apply_btn = widgets::button(&mut f, apply_label, widgets::Kind::Secondary, apply_enabled);
    if !apply_enabled {
        // E2: a disabled action says why, beside it and to assistive technology.
        if let Some(reason) = disabled_apply_reason(app, form.as_ref(), blocked, tube_locked, tube_loading, special_locked) {
            why_disabled(app, &f, &apply_btn, &reason);
        }
    }
    if !colour_wait && apply_btn.clicked() {
        apply_form_panel(app, form.as_ref());
    }
    let cancel = widgets::button(&mut f, lang.t("cancel"), widgets::Kind::Quiet, true);
    if !colour_wait && cancel.clicked() {
        app.close_panel();
    }
    pending_stay(app, &mut f, recovery);
}

pub(crate) fn window(app: &mut BikeCraftApp, ui: &mut Ui, title: &str, icon: &str, form: Option<&crate::forms::Form>) {
    let ctx = ui.ctx().clone();
    let ctx = &ctx;
    let id = Id::unique(("form-window", app.doc().id, app.panel().map(|p| p.cmd)));
    let layout = app.probe.layout;
    let card = layout.and_then(|l| l.params);
    let modal = card.is_none();
    let screen = ctx.content_rect();
    let mut prefs = app.prefs();
    let placed = card.unwrap_or_else(|| {
        let wanted = app
            .panel()
            .and_then(|p| p.measured)
            .unwrap_or_else(|| form.map_or(screen.height(), |f| panels::HEADER_HEIGHT + 22.0 + form_height(f) + panels::FOOTER_HEIGHT));
        panels::window_rect(screen, &prefs, wanted)
    });
    let t = app.tokens;
    let lang = app.lang();
    let mut show = |app: &mut BikeCraftApp, ui: &mut Ui, rect: Rect| {
        app.probe.window = Some(rect);
        widgets::paint_card(ui, rect, &t);
        ui.painter().rect_filled(rect.shrink(1.0), CornerRadius::same(size::RADIUS_LG - 1), t.panel);
        let pads @ (left_pad, right_pad) = card::side_pads(layout, rect, modal);
        let apply = footer_has_pending_apply(app, form);
        let study = app.panel().map(|p| p.cmd).filter(|cmd| crate::forms::studi::persists(cmd));
        let named = form.and_then(|form| form.field(WINDOW_APPLY))
            .filter(|field| field.enabled && field.label != lang.t("apply") && (!apply || study.is_some()));
        let edits_only = study.is_some_and(|cmd| cmd != "power_unit");
        let enabled = apply || named.is_some() && !edits_only;
        let apply_label = app
            .panel()
            .and_then(|p| p.sizes.as_ref())
            .map_or_else(|| named.map_or(lang.t("apply"), |field| field.label.as_str()), |sizes| sizes.create_label.as_str())
            .to_owned();
        let (foot, foot_inner, recovery) = if form.is_some_and(|f| f.read_only) && !apply {
            footer_rows(app, ui, rect, pads, &[lang.t("common.close")])
        } else {
            footer_rows(app, ui, rect, pads, &[&apply_label, lang.t("cancel")])
        };
        header_beside(ui, &t, rect, foot_inner, icon, title);
        if crate::forms::officina::pack_progress(app).is_some()
            || (form.is_some_and(|f| f.field("pack").is_some()) && crate::export_job::busy())
        {
            ui.ctx().accesskit_node_builder(ui.unique_id(), |n| {
                n.set_role(egui::Role::Group);
                n.set_label(title);
                n.set_busy();
            });
        }
        if modal {
            let head = Rect::from_min_max(rect.min, pos2(rect.right() - 38.0, rect.top() + panels::HEADER_HEIGHT));
            window_moves(ui, &t, "form", head, rect, &mut prefs);
            if prefs != app.prefs() {
                app.set_prefs(prefs);
            }
        } else {
            ui.ctx().accesskit_node_builder(ui.unique_id(), |n| {
                n.set_role(egui::Role::Group);
                n.set_label(title);
            });
            card::controls(app, ui, rect, title, true);
        }
        // On a phone sheet (no move button), draw × first and focus it on open so Tab steps straight into the sheet.
        let forced_sheet = !modal && app.probe.layout.is_some_and(|l| l.forced_sheet);
        let close = Rect::from_min_size(pos2(rect.right() - 36.0, rect.top() + 6.0), vec2(28.0, 28.0));
        let close_box = |app: &mut BikeCraftApp, ui: &mut Ui| {
            let resp = widgets::icon_button_at(ui, close, "x", lang.t("close"), t.icon, t.hover);
            if forced_sheet {
                crate::workspace::card::focus_on_open(app, ui, &resp);
            }
            crate::workspace::card::focus_after_retry(app, ui, &resp, form);
            if resp.clicked() {
                app.dismiss_panel();
            }
        };
        if forced_sheet {
            close_box(app, ui);
            if app.panel().is_none() {
                return;
            }
        }
        let mut body = Rect::from_min_max(
            pos2(rect.left() + left_pad, rect.top() + panels::HEADER_HEIGHT + 10.0),
            pos2(rect.right() - right_pad, foot.top() - 6.0),
        );
        let columns = split_columns(app, ui, &mut body);
        let error = app.panel().and_then(|p| p.error.as_deref());
        let status_text = error.map(|text| (text, t.error)).or_else(|| app.pending_repair.then(|| (lang.t("pending_title"), t.text_dim)));
        // E2: the same visible reason for a window's disabled Apply.
        let reason = form
            .filter(|f| status_text.is_none() && !f.read_only && !enabled)
            .filter(|_| !crate::forms::componenti::deferred::parked(app))
            .and_then(|form| {
                let blocked = crate::forms::componenti::cockpit_blocked(app);
                disabled_apply_reason(app, Some(form), blocked, false, false, false)
            });
        let labels = [apply_label.as_str(), lang.t("cancel")];
        let unsaid = reason.as_deref().filter(|reason| !beside_footer(app, ui, rect, (foot, foot_inner), &labels, reason));
        let (spare, unsaid) = split_reason(ui, lang, unsaid);
        let status_text = status_text.or(unsaid.map(|reason| (reason, t.text_dim)));
        if let Some((error, ink)) = status_text {
            let galley = ui.painter().layout(error.to_owned(), theme::font(size::FONT_SMALL), ink, body.width());
            let status = Rect::from_min_size(body.min, vec2(body.width(), galley.size().y.min(body.height() * 0.4)));
            ui.painter().with_clip_rect(status).galley(status.min, galley, ink);
            let response = ui.interact(status, refusal_id(), Sense::hover());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, error));
            response.on_hover_text(error);
            body.min.y = status.bottom() + 6.0;
        }
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)));
        child.set_clip_rect(body.expand2(vec2(4.0, 0.0)));
        body_scroll_style(&mut child);
        let opened = app.panel().map_or(0, |p| p.opened);
        let Some(form) = form else {
            if !modal {
                card::resize_handles(app, ui, rect, true);
            }
            diagram::size_run_window(app, &mut child, ui, (foot, foot_inner, recovery), rect.height() - body.height());
            if !forced_sheet {
                close_box(app, ui);
            }
            return;
        };
        let pinned_top = child.cursor().top();
        let parts = app.panel().is_some_and(|p| p.cmd == "from_catalog");
        let active = form.field("view").map_or("catalog", |f| f.value.as_str());
        let next = if parts {
            crate::forms::componenti::parts_tabs::show(&mut child, lang, opened, active, !crate::forms::componenti::deferred::parked(app))
        } else {
            None
        };
        let intro = |app: &BikeCraftApp, ui: &mut Ui| {
            if app.panel().is_some_and(|p| p.cmd == "power_unit") {
                let fallback = if crate::forms::componenti::deferred::status_for(lang) == crate::forms::componenti::deferred::Status::Failed
                {
                    "diagram.failed"
                } else {
                    "diagram.loading"
                };
                ui.label(
                    egui::RichText::new(crate::forms::studi::study_text(lang, "diagram.pu.intro", fallback))
                        .size(size::FONT_SMALL)
                        .color(t.text),
                );
            }
        };
        let draw = |app: &mut BikeCraftApp, child: &mut Ui| {
            let sheet = forced_sheet && !columns;
            let scroll_diagram = pinned_scrolls(child, opened)
                || parts && sheet && (form.diagram == Some("parts_alignment") || form.fields.iter().any(|f| f.key.starts_with("part:")));
            let drawing = if scroll_diagram {
                None
            } else {
                intro(app, child);
                pinned_drawing(app, child, form, opened, body.height(), sheet)
            };
            if !scroll_diagram && (sheet || short_of_height(app, rect)) {
                leave_room(child, opened, body);
            }
            let pinned_height = child.cursor().top() - pinned_top;
            let had_focus = app.panel().and_then(|p| p.focus);
            let (fields, taken) = spare_reason(child, &t, body, spare, 90.0);
            let scroll =
                egui::ScrollArea::vertical().auto_shrink([false, false]).min_scrolled_height(0.0).max_height(fields).animated(false);
            let scroll = if parts { scroll.id_salt(("parts-scroll", active)) } else { scroll.id_salt(("window-scroll", opened)) };
            let width = holds_drawing(form).then(|| drawing_width(child));
            let out = scroll.show(child, |ui| {
                if let Some(width) = width {
                    ui.set_max_width(width);
                }
                let drawing = if scroll_diagram {
                    intro(app, ui);
                    pinned_drawing(app, ui, form, opened, body.height(), sheet)
                } else {
                    drawing
                };
                form_panel(app, ui, form, !columns && rect.width() >= 460.0, drawing);
                widgets::reveal_focus(ui);
                drawing.and_then(|d| d.clicked)
            });
            if let Some(index) = out.inner {
                focus_next_frame(app, child, index);
            }
            (pinned_height + out.content_size.y + taken, had_focus)
        };
        let (content_height, had_focus) = if parts {
            use crate::forms::componenti::parts_tabs;
            child
                .scope_builder(egui::UiBuilder::new().scope_id(parts_tabs::content_id(opened)), |ui| {
                    parts_tabs::content(ui, opened, active);
                    draw(app, ui)
                })
                .inner
        } else {
            draw(app, &mut child)
        };
        if let Some(next) = next {
            app.form_select("view", next.into());
        }
        // A closed strip or a note stands in for a drawing: the panel keeps the height the drawing
        // would take, or it would settle short of it and the drawing could not open again.
        let extra = ui.data_mut(|d| d.remove_temp::<f32>(Id::NULL.with("panel-extra"))).unwrap_or_default();
        remember_height(app, ui.ctx(), (body.top() - rect.top()) + content_height + extra + (rect.bottom() - body.bottom()), had_focus);
        if !modal {
            card::resize_handles(app, ui, rect, true);
        }
        let mut footer = footer_row(ui, foot_inner, foot.height() > panels::FOOTER_HEIGHT);
        // A window that acts through its own buttons closes; it has nothing to apply.
        if crate::forms::componenti::deferred::parked(app) {
            stop_button(app, &mut footer);
        } else if form.read_only && !apply {
            if widgets::button(&mut footer, lang.t("common.close"), widgets::Kind::Quiet, true).clicked() {
                app.dismiss_panel();
            }
        } else {
            let label = named.map_or(lang.t("apply"), |field| field.label.as_str());
            let button = widgets::fitted_button(&mut footer, label, widgets::Kind::Primary, enabled);
            if let Some(help) = named.and_then(|field| field.hint.as_deref()) {
                button.clone().on_hover_text(help);
                footer.ctx().accesskit_node_builder(button.id, |node| node.set_description(help));
            }
            if let Some(reason) = reason.as_deref().filter(|_| !enabled) {
                why_disabled(app, &footer, &button, reason);
            }
            if button.clicked() {
                apply_form_panel(app, Some(form));
            }
            if widgets::button(&mut footer, lang.t("cancel"), widgets::Kind::Quiet, true).clicked() {
                app.close_panel();
            }
        }
        pending_stay(app, &mut footer, recovery);
        if !forced_sheet && app.panel().is_some() {
            close_box(app, ui);
        }
    };
    if app.panel().is_some_and(|p| p.sel.contains_key("preview_zoom")) {
        diagram::show_miter_zoom(app, ui);
    }
    if modal {
        let area = egui::Modal::default_area(id).fade_in(false).fixed_pos(placed.min);
        egui::Modal::new(id).area(area).frame(egui::Frame::NONE).show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(placed.size(), Sense::hover());
            show(app, ui, rect);
        });
    } else {
        show(app, ui, placed);
    }
}

/// The suspension kinematics study (K1) in the shared window frame: the shell
/// places it, routes Esc, × and Cancel through the pending-changes question and
/// sends Apply through [`BikeCraftApp::apply_kinematics`] and Detach through
/// [`BikeCraftApp::detach_kinematics`] (one undo step each).
/// Scrubbing and editing stay in the window's draft.
fn kinematics_window(app: &mut BikeCraftApp, ui: &mut Ui, title: &str, icon: &str) {
    let Some(rect) = app.probe.layout.and_then(|l| l.params) else { return };
    let t = app.tokens;
    let lang = app.lang();
    let tr = move |key: &str| lang.t(key);
    let tyre = tyre_radius(&app.doc().document);
    let Some(mut study) = app.panel_mut().and_then(|p| p.study.take()) else { return };
    let (action, dismiss, cancel) = {
        app.probe.window = Some(rect);
        widgets::paint_card(ui, rect, &t);
        ui.painter().rect_filled(rect.shrink(1.0), CornerRadius::same(size::RADIUS_LG - 1), t.panel);
        let pads @ (left_pad, right_pad) = card::side_pads(app.probe.layout, rect, false);
        let attached = study.window.attached();
        let labels = [lang.t(study.window.apply_label()), lang.t(if attached { "kinematics.detach" } else { "cancel" }), lang.t("cancel")];
        let count = if attached { 3 } else { 2 };
        let (foot, foot_inner, recovery) = footer_rows(app, ui, rect, pads, &labels[..count]);
        header_beside(ui, &t, rect, foot_inner, icon, title);
        card::controls(app, ui, rect, title, true);
        let close = Rect::from_min_size(pos2(rect.right() - 36.0, rect.top() + 6.0), vec2(28.0, 28.0));
        let close = widgets::icon_button_at(ui, close, "x", lang.t("close"), t.icon, t.hover).clicked();
        let mut body = Rect::from_min_max(
            pos2(rect.left() + left_pad, rect.top() + panels::HEADER_HEIGHT + 10.0),
            pos2(rect.right() - right_pad, foot.top() - 6.0),
        );
        split_columns(app, ui, &mut body);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)));
        child.set_clip_rect(body.expand2(vec2(4.0, 0.0)));
        body_scroll_style(&mut child);
        let scroll = egui::ScrollArea::vertical().id_salt("kinematics-scroll").auto_shrink([false, false]);
        widgets::scroll_body(&mut child, scroll, &mut |ui| study.window.body(ui, lang, &tr, tyre));
        card::resize_handles(app, ui, rect, true);
        let reason = study.window.idle_reason().map(|key| lang.t(key));
        // Beside the buttons, or else on the last line of the body.
        if let Some(reason) = reason.filter(|reason| !beside_footer(app, ui, rect, (foot, foot_inner), &labels[..count], reason)) {
            let galley = ui.painter().layout(reason.to_owned(), theme::font(size::FONT_SMALL), t.text_dim, body.width());
            let status = Rect::from_min_size(pos2(body.left(), body.bottom() - galley.size().y), galley.size());
            ui.painter().rect_filled(status, 0.0, t.panel);
            say_reason(ui, status, galley, reason);
        }
        let mut footer = footer_row(ui, foot_inner, foot.height() > panels::FOOTER_HEIGHT);
        let action = study.window.footer(&mut footer, &tr, true);
        let cancel = widgets::button(&mut footer, lang.t("cancel"), widgets::Kind::Quiet, true).clicked();
        pending_stay(app, &mut footer, recovery);
        (action, close, cancel)
    };
    // The panel may have closed or changed meanwhile (a shortcut, a tab switch).
    if let Some(p) = app.panel_mut().filter(|p| p.cmd == crate::app::KINEMATICS && p.study.is_none()) {
        p.study = Some(study);
    }
    if action == crate::kinematics::Footer::Apply {
        if app.pending_repair {
            app.answer_pending(Some(true));
        } else {
            app.apply_kinematics();
        }
    } else if action == crate::kinematics::Footer::Detach {
        app.detach_kinematics();
    } else if cancel {
        app.close_panel();
    } else if dismiss {
        app.dismiss_panel();
    }
}

/// The rear wheel's outer radius in mm (rim bead seat plus tyre height), when
/// the project has one: the study draws the wheel outline with it.
fn tyre_radius(document: &serde_json::Value) -> Option<f64> {
    let geometry = crate::engine::geometry(document);
    let bsd = geometry["rear_bsd"].as_f64()?;
    let height = geometry["rear_tire_height"].as_f64()?;
    (bsd > 0.0 && height >= 0.0).then_some(bsd / 2.0 + height)
}

/// The footer while a change waits for the library's lock, in view however
/// far the form is scrolled: what it waits for, and the only way out that
/// drops the change. Closing (×, Esc) or opening another panel waits for it.
fn stop_button(app: &mut BikeCraftApp, ui: &mut Ui) {
    let lang = app.lang();
    if widgets::button(ui, lang.t("parts.stopWaiting"), widgets::Kind::Quiet, true).clicked() {
        crate::forms::componenti::deferred::stop(app);
    }
    let waiting = crate::forms::componenti::deferred::wait_text(app);
    let waiting = egui::RichText::new(lang.t(waiting)).size(size::FONT_SMALL).color(app.tokens.text_dim);
    ui.add(egui::Label::new(waiting).truncate());
}

const FOOTER_GAP: f32 = 6.0;

/// A panel's header, with its title clear of the footer's buttons when `row` puts them up there.
pub(crate) fn header_beside(ui: &Ui, t: &Tokens, rect: Rect, row: Rect, icon: &str, title: &str) {
    let line = rect.top() + panels::HEADER_HEIGHT;
    let mut head = rect;
    if row.bottom() < line {
        // `panel_header` keeps the width of the buttons it knows clear of the title.
        head.max.x = row.left() + if ui.layer_id().order == egui::Order::Middle { 94.0 } else { 58.0 };
        ui.painter().hline(rect.x_range().shrink(1.0), line, Stroke::new(1.0, t.border));
    }
    panel_header(ui, t, head, icon, title);
}

#[inline(never)]
fn footer_label_width(ui: &Ui, label: &str, ink: egui::Color32) -> f32 {
    (ui.painter().layout_no_wrap(label.to_owned(), theme::font_medium(size::FONT_BUTTON), ink).size().x + 24.0).max(64.0)
}

#[inline(never)]
pub(crate) fn footer_rows(
    app: &BikeCraftApp,
    ui: &Ui,
    rect: Rect,
    pads: (f32, f32),
    labels: &[&str],
) -> (Rect, Rect, Option<Rect>) {
    footer_rows_with_height(app, ui, rect, pads, labels, size::CONTROL_HEIGHT)
}

fn footer_rows_with_height(
    app: &BikeCraftApp,
    ui: &Ui,
    rect: Rect,
    (left, right): (f32, f32),
    labels: &[&str],
    button_height: f32,
) -> (Rect, Rect, Option<Rect>) {
    if button_height == size::CONTROL_HEIGHT && (short_screen(ui.ctx()) || crowded_check(app, ui.ctx())) {
        // Height is what a phone on its side lacks: the buttons go beside the title when they fit.
        let stay = app.pending_repair.then(|| app.lang().t("panel.stay"));
        let used: f32 = labels.iter().copied().chain(stay).map(|l| footer_label_width(ui, l, app.tokens.text) + FOOTER_GAP).sum();
        // Zoomed in there is no height to give back: a long title is cut instead.
        let title = app.panel().filter(|_| rect.height() > 240.0).map_or(0.0, |p| {
            // The dimension panel has no command name: `t` stops debug builds on it.
            let title = app.lang().find(&format!("cmd.{}", p.cmd)).unwrap_or_default().to_owned();
            ui.painter().layout_no_wrap(title, theme::font_semibold(size::FONT_HEADING), app.tokens.text).size().x
        });
        if used + (title + 90.0).max(160.0) <= rect.width() {
            let right = rect.right() - 36.0 - FOOTER_GAP;
            let row = Rect::from_min_max(pos2(right - used, rect.top() + 6.0), pos2(right, rect.top() + panels::HEADER_HEIGHT - 6.0));
            return (Rect::from_min_max(rect.left_bottom(), rect.max), row, None);
        }
    }
    let height = panels::FOOTER_HEIGHT + button_height - size::CONTROL_HEIGHT;
    let mut foot = Rect::from_min_max(pos2(rect.left(), rect.bottom() - height), rect.max);
    let mut row = Rect::from_min_max(foot.min + vec2(left, 10.0), foot.max - vec2(right, 10.0));
    // Buttons that do not fit side by side take more rows ([`footer_row`] wraps them).
    let extra = button_height + FOOTER_GAP;
    let mut used = 0.0;
    for label in labels {
        let width = footer_label_width(ui, label, app.tokens.text);
        if used > 0.0 && used + width > row.width() {
            foot.min.y -= extra;
            row = row.translate(vec2(0.0, -extra));
            used = 0.0;
        }
        if width > row.width() {
            // A single long label wraps inside its button.
            let taller = (widgets::button_size(ui, label, Some(row.width())).y - button_height).max(0.0);
            foot.min.y -= taller;
            row.min.y -= taller;
        }
        used += width + FOOTER_GAP;
    }
    let stay = app.pending_repair && used + footer_label_width(ui, app.lang().t("panel.stay"), app.tokens.text) > row.width();
    let recovery = stay.then(|| {
        foot.min.y -= extra;
        row.translate(vec2(0.0, -extra))
    });
    ui.painter().hline(foot.left() + 1.0..=foot.right() - 1.0, foot.top(), Stroke::new(1.0, app.tokens.border));
    (foot, row, recovery)
}

#[inline(never)]
pub(crate) fn footer_row(ui: &mut Ui, rect: Rect, wrap: bool) -> Ui {
    let layout = egui::Layout::right_to_left(egui::Align::Center).with_main_wrap(wrap);
    let mut row = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(layout));
    row.spacing_mut().item_spacing = vec2(FOOTER_GAP, FOOTER_GAP);
    row
}

#[inline(never)]
pub(crate) fn pending_stay(app: &mut BikeCraftApp, ui: &mut Ui, recovery: Option<Rect>) {
    if !app.pending_repair {
        return;
    }
    let mut separate = recovery.map(|rect| footer_row(ui, rect, false));
    if widgets::button(separate.as_mut().unwrap_or(ui), app.lang().t("panel.stay"), widgets::Kind::Quiet, true).clicked() {
        app.answer_pending(None);
    }
}

#[cfg_attr(target_family = "wasm", inline(never))]
fn apply_form_panel(app: &mut BikeCraftApp, form: Option<&crate::forms::Form>) {
    if app.pending_repair {
        app.answer_pending(Some(true));
    } else if form.is_some_and(|f| f.window && f.field(WINDOW_APPLY).is_some()) {
        app.form_action(WINDOW_APPLY);
    } else {
        app.apply_panel();
    }
}

/// A line of text at the foot of the body, which gives up its height.
pub(crate) fn status_strip(ui: &mut Ui, t: &Tokens, body: &mut Rect, message: &str, ink: Color32) {
    let line = status_line(ui, body, message, ink);
    paint_status(ui, t, message, line);
}

fn status_line(ui: &Ui, body: &mut Rect, message: &str, ink: Color32) -> (Rect, std::sync::Arc<egui::Galley>, Color32) {
    let text = ui.painter().layout(message.to_owned(), theme::font(size::FONT_SMALL), ink, body.width());
    let height = text.size().y.min(body.height() * 0.4);
    let status = Rect::from_min_size(pos2(body.left(), body.bottom() - height), vec2(body.width(), height));
    body.max.y = status.top() - 6.0;
    (status, text, ink)
}

fn paint_status(ui: &mut Ui, t: &Tokens, message: &str, (status, text, ink): (Rect, std::sync::Arc<egui::Galley>, Color32)) {
    ui.painter().rect_filled(status, 0.0, t.panel);
    ui.painter().with_clip_rect(status).galley(status.min, text, ink);
    let response = ui.interact(status, refusal_id(), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, message));
    response.on_hover_text(message);
}

/// A grey button says why: on hover, to assistive technology, and in a short
/// message on a tap, for a screen with no pointer to hover with.
fn why_disabled(app: &mut BikeCraftApp, ui: &Ui, button: &egui::Response, reason: &str) {
    let hit = ui.interact(button.rect, button.id.with("why"), Sense::CLICK);
    if hit.clicked() {
        app.notify(reason, crate::app::ToastKind::Info);
    }
    hit.on_hover_text(reason);
    ui.ctx().accesskit_node_builder(button.id, |node| node.set_description(reason));
}

/// Splits off the plain «edit a value»: it takes a line of the panel only where
/// the fields can spare it, which is known once the drawing is in place. A phone,
/// where nothing hovers, shows it like any other reason; with enlarged text the
/// fields need that room themselves.
fn split_reason<'a>(ui: &Ui, lang: crate::i18n::Lang, reason: Option<&'a str>) -> (Option<&'a str>, Option<&'a str>) {
    let phone = ui.ctx().content_rect().width() < crate::chrome::PHONE_BAR && ui.ctx().zoom_factor() <= 1.0;
    if !phone && reason == Some(lang.t("refusal.editToApply")) { (reason, None) } else { (None, reason) }
}

/// Puts that line above the footer when the fields below the drawing had `least`
/// points without it; otherwise it is left to the button's description. Returns the
/// height the fields may take and the height the line took from the body.
fn spare_reason(ui: &mut Ui, t: &Tokens, body: Rect, reason: Option<&str>, least: f32) -> (f32, f32) {
    let top = ui.cursor().top();
    // Wrapped on a very narrow card it takes two lines, and needs that much more room.
    let fits = |reason: &&str| {
        let font = theme::font(size::FONT_SMALL);
        let wraps = ui.painter().layout((*reason).to_owned(), font, t.text_dim, body.width()).rows.len() > 1;
        body.bottom() - top >= if wraps { least.max(124.0) } else { least }
    };
    let Some(reason) = reason.filter(fits) else { return (f32::INFINITY, 0.0) };
    let mut left = body;
    status_strip(ui, t, &mut left, reason, t.text_dim);
    (left.bottom() - top, body.bottom() - left.bottom())
}

/// The heading of the panel of `cmd`, or of the dimension `target`.
fn panel_title(lang: crate::i18n::Lang, cmd: &'static str, target: Option<&'static str>) -> &'static str {
    match target {
        Some(id) => lang.t(bikecraft_presentation::standard_dimensions::message(id)),
        None if cmd == "dimension" => lang.t("tube.section"),
        None => commands::find(cmd).map_or(cmd, |c| c.label(lang)),
    }
}

/// Paints why a footer action is disabled in the room its buttons leave: beside
/// them, or beside the title when they moved up there. False when it does not fit.
fn beside_footer(app: &BikeCraftApp, ui: &Ui, rect: Rect, (foot, row): (Rect, Rect), labels: &[&str], reason: &str) -> bool {
    let t = app.tokens;
    let room = if foot.height() > 0.0 {
        let used: f32 = labels.iter().map(|l| footer_label_width(ui, l, t.text) + FOOTER_GAP).sum();
        Rect::from_min_max(pos2(row.left(), foot.top() + 2.0), pos2(row.right() - used, foot.bottom() - 2.0))
    } else {
        let title = app.panel().map_or(0.0, |p| {
            let title = panel_title(app.lang(), p.cmd, p.target).to_owned();
            ui.painter().layout_no_wrap(title, theme::font_semibold(size::FONT_HEADING), t.text).size().x
        });
        let left = rect.left() + title + 48.0;
        Rect::from_min_max(pos2(left, rect.top() + 2.0), pos2(row.left() - 4.0, rect.top() + panels::HEADER_HEIGHT - 2.0))
    };
    if room.width() < 80.0 {
        return false;
    }
    let galley = ui.painter().layout(reason.to_owned(), theme::font(size::FONT_SMALL), t.text_dim, room.width());
    if galley.size().y > room.height() || galley.size().x > room.width() + 0.5 {
        return false;
    }
    let at = Rect::from_min_size(pos2(room.left(), room.center().y - galley.size().y / 2.0), galley.size());
    say_reason(ui, at, galley, reason);
    true
}

fn say_reason(ui: &Ui, at: Rect, galley: std::sync::Arc<egui::Galley>, reason: &str) {
    ui.painter().galley(at.min, galley, egui::Color32::PLACEHOLDER);
    let response = ui.interact(at, Id::NULL.with("disabled-reason"), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, reason));
}

/// The one visible refusal reason of the open panel.
fn refusal_id() -> Id {
    Id::NULL.with("refusal-reason")
}

/// Tie the refused field to the reason: a screen reader reads it with the field, once.
pub(crate) fn mark_refused(ui: &Ui, field: Id) {
    if ui.ctx().has_accesskit_node(field) {
        ui.ctx().accesskit_node_builder(field, |n| {
            n.set_invalid(egui::accesskit::Invalid::True);
            n.push_described_by(refusal_id().accesskit_id());
        });
    }
}

fn dimension_field(app: &BikeCraftApp, ui: &mut Ui, id: Id, mut row: widgets::Row<'_>, text: &mut String) -> bool {
    let label = row.label;
    let invalid = crate::forms::parse(app.settings.units, crate::forms::Unit::Plain, text).is_none();
    let refused = row.invalid;
    row.invalid |= invalid;
    let out = widgets::number_row(ui, id, row, text);
    if refused {
        mark_refused(ui, id);
    }
    // A refused field is described by the reason shown; an empty one is not «not a number».
    if invalid && !refused && !text.trim().is_empty() {
        ui.ctx().accesskit_node_builder(id, |n| {
            n.set_description(app.lang().f("field_invalid", &[("field", label), ("text", text.trim())]));
        });
    }
    out.committed && ui.input(|i| i.key_pressed(egui::Key::Enter))
}

fn primary_form(app: &mut BikeCraftApp, ui: &mut Ui, wide: bool, body_h: f32) {
    let t = app.tokens;
    let lang = app.lang();
    let start = ui.cursor().top();
    // Studio's reference select: the ground (default) or the frame axes.
    let mut frame = app.reference_frame;
    let reference = ui.label(egui::RichText::new(lang.t("geometry.reference.entry")).size(size::FONT_SMALL).color(t.text_dim));
    let options = [(false, lang.t("geometry.reference.ground").to_string()), (true, lang.t("geometry.reference.frame").to_string())];
    ui.scope(|ui| {
        widgets::segmented(ui, Id::NULL.with("primary-reference"), &mut frame, &options);
        ui.ctx().accesskit_node_builder(ui.unique_id(), |n| {
            n.set_bounds(crate::a11y::bounds(ui.min_rect()));
            n.set_role(egui::Role::RadioGroup);
            n.push_labelled_by(reference.id.accesskit_id());
        });
    });
    if frame != app.reference_frame {
        app.set_reference(frame);
    }
    ui.add_space(6.0);
    // The diagram (forms::diagram): one tagged line per field, the lit one in the accent and
    // its datum in the caption under it; a letter focuses its field. It takes what the six
    // fields and the caption leave in the body, up to its full size; at the panel's height cap
    // it keeps a readable size and the body scrolls to the last fields.
    let left = body_h - (ui.cursor().top() - start);
    let sp = ui.spacing().item_spacing.y;
    let label_h = if ui.available_width() < widgets::STACK_BELOW {
        ui.fonts_mut(|f| f.row_height(&theme::font(size::FONT_LABEL))) + 2.0
    } else {
        0.0
    };
    let rows = PRIMARY.len() as f32 * (ROW_STEP + sp + label_h);
    let field_id = |key: &str| Id::NULL.with(("primary-field", key));
    let slots: Vec<Slot> = PRIMARY
        .iter()
        .map(|f| Slot {
            letter: f.letter.chars().next().unwrap_or('?'),
            name: f.label(lang),
            key: f.key,
            field: field_id(f.key),
            framed: crate::engine::REFERENCE_FIELDS.contains(&f.key),
            enabled: true,
            focused: false,
            hovered: false,
        })
        .collect();
    let column = widgets::drawing_column(ui).is_some();
    let room = if column { UNFOLDED } else { left - rows - 6.0 };
    let open_key = "diagram_open";
    let spec = Spec {
        id: "primary",
        height: DIAGRAM_HEIGHT,
        aspect: 0.55,
        min_height: None,
        chips: false,
        badges_below: false,
        room,
        frame: app.reference_frame,
        context: None,
        tube_ends: None,
        tube_hosts: [""; 2],
        open: app.settings.flags.get(open_key).copied().unwrap_or_default(),
        state: "",
    };
    // In its own column the drawing moves no field; above them it holds its place while loading.
    let show = if column { diagram::show } else { diagram::show_primary };
    let drawn = ui.cursor().top();
    let mut shown = None;
    widgets::beside_fields(ui, &mut |ui| shown = Some(show(ui, app.engine.svg_options(), lang, &spec, &slots)));
    let Some(shown) = shown else { return };
    if let Some(open) = shown.toggled {
        app.settings.flags.insert(open_key.to_owned(), open);
        // Hidden by the pointer too, the focus goes to the strip's Show, not to nothing.
        if !open {
            ui.memory_mut(|m| m.request_focus(diagram::toggle_id()));
        }
    }
    let took = ui.cursor().top() - drawn;
    // A closed strip: the panel stays as tall as with the drawing, loaded or not.
    let extra = if shown.stand_in { (DIAGRAM_HEIGHT + CAPTION_SPACE - took).max(0.0) } else { 0.0 };
    ui.data_mut(|d| d.insert_temp(Id::NULL.with("panel-extra"), extra));
    // A letter's click asks for its field. The request lasts until that row is in view (a row
    // scrolled out cannot take focus yet), and ends when another field took the focus meanwhile.
    let focused = PRIMARY.iter().position(|f| ui.memory(|m| m.has_focus(field_id(f.key))));
    let opened = app.panel().map(|p| p.opened).unwrap_or_default();
    let before_id = Id::NULL.with("primary-focus");
    let before = ui.data(|d| d.get_temp::<usize>(before_id)).unwrap_or_default().checked_sub(1);
    ui.data_mut(|d| d.insert_temp(before_id, focused.map_or(0, |f| f + 1)));
    let mut focus = app.panel().and_then(|p| p.focus);
    if focus.is_some() && focused.is_some() && focused != focus && focused != before {
        focus = None;
        if let Some(p) = app.panel_mut() {
            p.focus = None;
        }
    }
    let label_w = if wide { 150.0 } else { 120.0f32.min(ui.available_width() * 0.45).max(96.0) };
    let units = app.settings.units;
    let mut commit = false;
    let mut draft = app.panel().map(|p| p.draft.clone()).unwrap_or_default();
    for (i, f) in PRIMARY.iter().enumerate() {
        let id = Id::NULL.with(("primary-field", f.key));
        if focus == Some(i) {
            ui.memory_mut(|m| m.request_focus(id));
        }
        let Some(text) = draft.get_mut(i) else { continue };
        let unit = if f.angle { "°" } else { units.suffix() };
        // The letters point at the diagram (drawn, folded into its strip with chips, or loading).
        let refused = app.panel().is_some_and(|p| p.error_field == Some(i) && p.error.is_some());
        let row = widgets::Row { letter: Some(f.letter), label: f.label(lang), unit, label_width: label_w, invalid: refused };
        let top = ui.cursor().top();
        commit |= dimension_field(app, ui, id, row, text);
        ui.add_space(ROW_STEP - size::ROW_HEIGHT);
        let row_rect = Rect::from_min_max(pos2(ui.max_rect().left(), top), pos2(ui.max_rect().right(), ui.cursor().top()));
        if focus == Some(i) {
            if ui.clip_rect().contains_rect(row_rect) {
                // In view: the request above was made on a row that can take it; one more
                // frame lets the field take the focus.
                if let Some(p) = app.panel_mut() {
                    p.focus = None;
                }
                ui.ctx().request_repaint();
            } else {
                ui.scroll_to_rect(row_rect, None);
                ui.ctx().request_repaint();
            }
        }
        // The caption describes the lit field's row to a screen reader.
        let lit = (shown.lit == Some(i)).then_some(shown.caption);
        if let Some(caption) = lit.filter(|c| ui.ctx().has_accesskit_node(id) && ui.ctx().has_accesskit_node(*c)) {
            ui.ctx().accesskit_node_builder(id, |n| n.push_described_by(caption.accesskit_id()));
        }
    }
    app.typed(draft);
    // After the rows, so the request is read on the next frame, not on the click's own.
    if let Some(i) = shown.clicked {
        focus_next_frame(app, ui, i);
    }
    if commit {
        let key = Id::NULL.with(("panel-submitted", opened));
        if let Some(i) = focused {
            ui.data_mut(|d| d.insert_temp(key, i));
        } else {
            ui.data_mut(|d| d.remove_temp::<usize>(key));
        }
        app.apply_panel();
        ui.data_mut(|d| d.remove_temp::<usize>(key));
    }
    widgets::section(ui, lang.t("results"));
    let drawing = &app.doc().drawing;
    let m = |k: &str| drawing.metrics.iter().find(|(key, _)| *key == k).map(|(_, v)| *v);
    let len = |v: Option<f64>| v.map_or("—".to_string(), |v| format!("{} {}", units.format(v, lang), units.suffix()));
    let tt = drawing.parts.iter().find(|p| p.id == "top_tube").and_then(|p| p.length);
    widgets::value_row(ui, lang.t("top_tube"), &len(tt), 140.0);
    widgets::value_row(ui, lang.t("wheelbase"), &len(m("wheelbase_mm")), 140.0);
    widgets::value_row(ui, lang.t("trail"), &len(m("trail_mm")), 140.0);
    widgets::value_row(ui, lang.t("bb_height"), &len(m("bb_height_mm")), 140.0);
}

/// The one-field panel a reading opens (clicking it on the drawing or in the tree).
fn reading_form(app: &mut BikeCraftApp, ui: &mut Ui, id: &'static str, wide: bool) {
    let t = app.tokens;
    let lang = app.lang();
    let units = app.settings.units;
    let editable = Engine::editable(&app.doc().drawing.scene, &app.doc().document, id);
    let label_w = if wide { 150.0 } else { 120.0f32.min(ui.available_width() * 0.45).max(96.0) };
    let unit = if bikecraft_presentation::standard_dimensions::is_angle(id) { "°" } else { units.suffix() };
    let field = Id::NULL.with(("reading-field", id));
    if app.panel_mut().and_then(|p| p.focus.take()).is_some() {
        ui.memory_mut(|m| m.request_focus(field));
    }
    let mut draft = app.panel().and_then(|p| p.draft.first().cloned()).unwrap_or_default();
    let row = widgets::Row {
        letter: None,
        label: lang.t(bikecraft_presentation::standard_dimensions::message(id)),
        unit,
        label_width: label_w,
        invalid: app.panel().is_some_and(|p| p.error.is_some()),
    };
    let mut commit = false;
    if editable {
        commit = dimension_field(app, ui, field, row, &mut draft);
    } else {
        widgets::value_row(ui, row.label, &format!("{draft} {unit}"), label_w);
    }
    let mut boxes = app.panel().map(|p| p.draft.clone()).unwrap_or_default();
    if let Some(d) = boxes.first_mut() {
        *d = draft;
    }
    app.typed(boxes);
    if commit {
        app.apply_panel();
    }
    ui.add_space(6.0);
    let hint = if editable { lang.t("reading_hint") } else { lang.t("reading_result") };
    ui.label(egui::RichText::new(hint).size(size::FONT_SMALL).color(t.text_dim));
}

/// What a form row asks for once the frame is drawn (the app is borrowed while drawing).
enum FormEvent {
    Select(String, String),
    Instant(String, String),
    Action(String),
    Apply(Option<usize>),
    Preview,
    SpecialFlush,
}

/// A material row's reading is long: when it gets the focus, or its words change,
/// scroll as far as needed to show it, never past its picker.
fn show_reading(ui: &Ui, form: &crate::forms::Form, opened: u64) {
    // Not from under a finger that is still down.
    if ui.input(|i| i.pointer.any_down() || i.pointer.any_released()) {
        return;
    }
    let Some(active) = ui.memory(|m| m.focused()) else { return };
    let rear = |f: &&crate::forms::Field| f.key.starts_with("mm.") && f.letter.is_some();
    let Some(f) = form.fields.iter().filter(rear).find(|f| frame_input_id(ui, opened, f) == active) else { return };
    let (Some(picker), Some(hint)) = (ui.ctx().read_response(active), &f.hint) else { return };
    let state = Id::NULL.with(("read-row", opened));
    let now = (active, hint.clone());
    if ui.data(|d| d.get_temp::<(Id, String)>(state)).as_ref() == Some(&now) {
        return;
    }
    let text = ui.painter().layout(hint.clone(), theme::font(size::FONT_SMALL), Color32::PLACEHOLDER, ui.available_width());
    let top = picker.rect.top() - 4.0;
    let bottom = (picker.rect.bottom() + text.size().y + 12.0).min(top + ui.clip_rect().height() - 8.0);
    // Done only once it is in view: a pass that egui discards loses its scroll.
    if bottom <= ui.clip_rect().bottom() + 0.5 && top >= ui.clip_rect().top() - 0.5 {
        ui.data_mut(|d| d.insert_temp(state, now));
        return;
    }
    ui.scroll_to_rect(Rect::from_min_max(pos2(picker.rect.left(), top), pos2(picker.rect.right(), bottom)), None);
    ui.ctx().request_repaint();
}

/// The material panel's texts arrive after it is on screen. Someone reading below
/// where the rows come in stays on the same line; with the rows already shown in
/// another language, the tube picker in use stays where it is.
fn hold_late_rows<R>(ui: &Ui, opened: u64, waiting: bool, shown: bool, out: &egui::scroll_area::ScrollAreaOutput<R>) {
    let read = |name: &str| ui.data(|d| d.get_temp::<f32>(Id::NULL.with(name)));
    let state = Id::NULL.with(("late-rows", opened));
    let focus = ui.data(|d| d.get_temp::<(Id, f32)>(Id::NULL.with("late-focus")));
    // The picker that is the anchor, how far down the reading must be, and where the anchor was.
    let held = ui.data(|d| d.get_temp::<(Option<Id>, f32, f32)>(state));
    if let Some((picker, top, was)) = held.filter(|_| !waiting) {
        ui.data_mut(|d| d.remove_temp::<(Option<Id>, f32, f32)>(state));
        let offset = out.state.clamped_offset().y;
        // Two positions of one field only: the focus may have moved since.
        let now = match picker {
            Some(picker) => focus.filter(|(now, _)| *now == picker).map(|(_, y)| y),
            None => read("late-masses"),
        };
        if let Some(now) = now.filter(|_| offset + 1.0 >= top) {
            ui.data_mut(|d| d.insert_temp(Id::NULL.with(("late-scroll", opened)), offset + now - was));
            ui.ctx().request_discard("The material texts arrived above");
        }
    }
    if waiting {
        let anchor = if shown {
            focus.map(|(picker, y)| (Some(picker), 0.0, y))
        } else {
            read("late-top").zip(read("late-masses")).map(|(top, was)| (None, top, was))
        };
        ui.data_mut(|d| {
            d.remove_temp::<(Option<Id>, f32, f32)>(state);
            if let Some(anchor) = anchor {
                d.insert_temp(state, anchor);
            }
        });
    }
}

/// Keep the thumbnail above the scrolling fields at every card height. On a phone's
/// material sheet it follows the focus: a material row shows its own view.
fn pinned_schematic(app: &mut BikeCraftApp, ui: &mut Ui, form: &crate::forms::Form, opened: u64, sheet: bool) {
    if !form.schematic || form.fields.iter().any(|f| matches!(f.kind, Kind::PanelDiagram(_))) {
        return;
    }
    let width = ui.available_width();
    let height = SCHEMATIC_HEIGHT.min(width * 0.5).max(96.0);
    if sheet && pinned_tube_view(app, ui, form, opened, height) {
        return;
    }
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    if let Some(i) = form_schematic(ui, &app.tokens, rect, &app.doc().drawing.scene, form, opened) {
        focus_next_frame(app, ui, i);
    }
    ui.add_space(4.0);
}

/// The view of the material drawing that holds the tube of the focused row, or of
/// the last one that had the focus. False while a front tube has it, or none yet.
fn pinned_tube_view(app: &mut BikeCraftApp, ui: &mut Ui, form: &crate::forms::Form, opened: u64, height: f32) -> bool {
    let Some(Kind::Diagram { svg, marks, .. }) = form.field("mm.drawing").map(|f| &f.kind) else { return false };
    let picker = |f: &crate::forms::Field| tube_picker(&f);
    let focused = app.panel().and_then(|p| p.focus).and_then(|i| form.fields.get(i)).filter(|f| picker(f)).or_else(|| {
        let active = ui.memory(|m| m.focused())?;
        form.fields.iter().find(|f| picker(f) && frame_input_id(ui, opened, f) == active)
    });
    let state = Id::NULL.with(("pinned-tube", opened));
    let key = match focused {
        Some(f) => {
            ui.data_mut(|d| d.insert_temp(state, f.key.clone()));
            f.key.clone()
        }
        None => ui.data(|d| d.get_temp::<String>(state)).unwrap_or_default(),
    };
    let Some(row) = form.field(&key).filter(|_| key.starts_with("mm.")) else { return false };
    use crate::forms::member_mass_door::{DRAWING, VIEWS};
    let [width_units, height_units] = DRAWING.map(|v| v as f32);
    let [top, band] = VIEWS[if key.contains("seat") { 1 } else if key.contains("chain") { 2 } else { 0 }].map(|v| v as f32);
    // The whole drawing seen through a window on one view.
    let view = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 {top} {width_units} {band}">{svg}</svg>"#);
    let Some(img) = form_svg(ui, app.engine.svg_options(), "", &view, height, false) else { return true };
    ui.interact(img, state.with("view"), Sense::hover())
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, &row.label));
    for &(letter, [x, y]) in marks {
        let y = (y * height_units - top) / band;
        let Some(index) = form.fields.iter().position(|f| f.letter == Some(letter) && f.enabled) else { continue };
        if !(0.0..=1.0).contains(&y) {
            continue;
        }
        let field = &form.fields[index];
        let center = img.min + vec2(x * img.width(), y * img.height());
        let on = field.key == key;
        if badge(ui, state.with(letter), img, center, (&letter.to_string(), &field.label, true), on, false).clicked() {
            focus_next_frame(app, ui, index);
        }
    }
    ui.add_space(4.0);
    true
}

/// What stays in view while a form's fields scroll: its schematic and its diagram.
fn pinned_drawing(
    app: &mut BikeCraftApp,
    ui: &mut Ui,
    form: &crate::forms::Form,
    opened: u64,
    body_h: f32,
    sheet: bool,
) -> Option<FormDiagram> {
    let mut drawing = None;
    widgets::beside_fields(ui, &mut |ui| {
        pinned_schematic(app, ui, form, opened, sheet);
        drawing = form_diagram(app, ui, form, opened, body_h, sheet);
    });
    drawing
}

fn crowded_id(ui: &Ui, opened: u64) -> Id {
    Id::NULL.with(("crowded", opened, ui.ctx().content_rect().height() as u32))
}

/// Whether what stays above the fields of this panel scrolls with them, see [`leave_room`].
fn pinned_scrolls(ui: &Ui, opened: u64) -> bool {
    let crowded = crowded_id(ui, opened);
    ui.data(|d| d.get_temp::<bool>(crowded)).is_some()
}

/// Whether a card got less height than its panel asked for: the window is low, or the user made it small.
fn short_of_height(app: &BikeCraftApp, card: Rect) -> bool {
    app.panel().and_then(|p| p.measured).is_some_and(|wanted| wanted > card.height() + 1.0)
}

/// On a small sheet or card the drawing and what else stays above the fields scrolls with them, when
/// it leaves them less room than one takes. While one fits, field and drawing stay in view together.
fn leave_room(ui: &Ui, opened: u64, body: Rect) {
    if body.bottom() - ui.cursor().top() < 40.0 {
        let crowded = crowded_id(ui, opened);
        ui.data_mut(|d| d.insert_temp(crowded, true));
        ui.ctx().request_discard("The fields need the room");
    }
}

fn letters_shown(form: &crate::forms::Form) -> bool {
    form.diagram.is_some() || form.schematic || form.fields.iter().any(|f| matches!(f.kind, Kind::Diagram { .. } | Kind::PanelDiagram(_)))
}

/// A tube's picker: a front one, or a material row's.
fn tube_picker(f: &&crate::forms::Field) -> bool {
    f.key.starts_with("mat.") || f.key.starts_with("mm.") && f.letter.is_some()
}

/// Whether the keyboard is on a tube's picker, which stays while texts are waited
/// for or retried: nothing about that moves it from there.
pub(crate) fn picking_tube(ui: &Ui, opened: u64, form: &crate::forms::Form) -> bool {
    let focused = ui.memory(|m| m.focused());
    let mut pickers = form.fields.iter().filter(tube_picker);
    pickers.any(|f| focused == Some(frame_input_id(ui, opened, f)))
}

/// The tube picker used last in this opening, where the keyboard goes back.
pub(crate) fn last_tube_picker(ui: &Ui, opened: u64, form: &crate::forms::Form) -> Option<Id> {
    let key = ui.data(|d| d.get_temp::<String>(Id::NULL.with(("last-picker", opened))))?;
    form.field(&key).map(|f| frame_input_id(ui, opened, f))
}

pub(crate) fn frame_input_id(ui: &Ui, opened: u64, f: &crate::forms::Field) -> Id {
    ui.data(|d| d.get_temp::<Id>(Id::NULL.with(("frame-input", opened, &f.key)))).unwrap_or_else(|| Id::NULL.with(("form-field", &f.key)))
}

fn sleeve_outline_hidden(form: &crate::forms::Form, draft: &[String], key: &str) -> bool {
    key.strip_suffix(".outline").is_some_and(|base| gusset_is_wrap(form, draft, base))
}

fn gusset_is_wrap(form: &crate::forms::Form, draft: &[String], base: &str) -> bool {
    draft_value(form, draft, &format!("{base}.form")) == Some("wrap")
}

/// Keep the measurement group for the focused row in view, even as its fields scroll.
fn active_measurement_group(
    app: &BikeCraftApp,
    ui: &mut Ui,
    fields: &[crate::forms::Field],
    opened: u64,
    sheet: bool,
) -> Option<(&'static str, usize)> {
    let diagram = |i: usize| match fields.get(i)?.kind {
        Kind::PanelDiagram(id) => Some(id),
        _ => None,
    };
    let first = (0..fields.len()).find(|&i| diagram(i).is_some())?;
    let active = ui.memory(|m| m.focused());
    let pending = app.panel().and_then(|p| p.focus);
    let study = app.panel().is_some_and(|p| crate::forms::studi::persists(p.cmd));
    let row = pending.or_else(|| {
        if study {
            diagram::study_focused_row(ui, fields, opened)
        } else {
            fields.iter().position(|f| active == Some(Id::NULL.with(("form-field", &f.key))))
        }
    });
    let state = Id::NULL.with("pinned-diagram");
    let group = row
        .and_then(|i| (0..i).rev().find(|&j| diagram(j).is_some()))
        .or_else(|| {
            ui.data(|d| d.get_temp::<(u64, usize)>(state)).and_then(|(token, i)| (token == opened && diagram(i).is_some()).then_some(i))
        })
        .unwrap_or(first);
    let first_view = diagram(first)?;
    let part = fields.iter().any(|f| f.key.starts_with("part:"));
    let group = if part || first_view.starts_with("acc_") && (!sheet || app.settings.flags.get(diagram_open_key(first_view)) == Some(&true))
    {
        diagram::select_accessory_view(ui, app.lang(), opened, fields, group)
    } else {
        group
    };
    ui.data_mut(|d| d.insert_temp(state, (opened, group)));
    Some((diagram(group)?, group + 1))
}

#[derive(Clone, Copy)]
struct FormDiagram {
    datum: Option<(usize, Id)>,
    focused_datum: Option<(usize, Id)>,
    clicked: Option<usize>,
}

/// Current value of `key` in `draft` (before Apply) or its committed field value.
pub(crate) fn draft_value<'a>(form: &'a crate::forms::Form, draft: &'a [String], key: &str) -> Option<&'a str> {
    let i = form.fields.iter().position(|f| f.key == key)?;
    if draft.len() == form.fields.len() { Some(draft[i].as_str()) } else { Some(form.fields[i].value.as_str()) }
}

/// Waypoint key prefix (`w0`, `nw1`, …) for route waypoint fields (`{wp}.x`, `{wp}.channel`, …).
fn route_waypoint_prefix(key: &str) -> Option<&str> {
    let (prefix, _) = key.split_once('.')?;
    prefix
        .strip_prefix("nw")
        .or_else(|| prefix.strip_prefix('w'))
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        .then_some(prefix)
}

fn route_field_visible(key: &str, guide: bool) -> bool {
    let suffix = key.rsplit('.').next().unwrap_or("");
    !((guide && matches!(suffix, "x" | "y" | "z")) || (!guide && matches!(suffix, "guide" | "channel")))
}

/// Effective diagram letter for a field: on `cable_route`, links `C/D/E` strictly to free
/// waypoints and `F` (`Canale`) strictly to guide waypoints by each waypoint's live draft type;
/// on `tube_profile`, shows `E/F/G` on every repeated bend row while keeping `Form` letters unique.
fn effective_field_letter(form: &crate::forms::Form, draft: &[String], i: usize, f: &crate::forms::Field) -> Option<char> {
    if form.diagram == Some("tube_profile") && profile_bend_prefix(&f.key).is_some() {
        return match f.key.rsplit('.').next() {
            Some("fraction") => Some('E'),
            Some("offset_mm") => Some('F'),
            Some("radius_mm") => Some('G'),
            _ => f.letter,
        };
    }
    if form.diagram == Some("check_steering-mounted") && f.key.contains(':') {
        return match f.key.as_bytes().last() {
            Some(b'd') => Some('C'),
            Some(b's') => Some('D'),
            Some(b'0') => Some('E'),
            Some(b'1') => Some('F'),
            Some(b'2') => Some('G'),
            _ => None,
        };
    }
    if form.diagram == Some("check_inspection") && f.key.starts_with("t:") {
        return form.fields.get(i.wrapping_sub(1)).and_then(|o| o.letter);
    }
    let letter = f.letter?;
    if form.diagram != Some("cable_route") {
        return Some(letter);
    }
    let Some(wp) = route_waypoint_prefix(&f.key) else {
        return Some(letter);
    };
    let is_guide = draft_value(form, draft, &format!("{wp}.type")) == Some("guide");
    if f.key.ends_with(".channel") { is_guide.then_some(letter) } else { (!is_guide).then_some(letter) }
}

/// Bend key prefix (`b0`, `nb0`, …) for profile bend fields (`{b}.fraction`, …).
fn profile_bend_prefix(key: &str) -> Option<&str> {
    let (prefix, _) = key.split_once('.')?;
    prefix
        .strip_prefix("nb")
        .or_else(|| prefix.strip_prefix('b'))
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        .then_some(prefix)
}

/// 1-based bend index for `prefix` in `form.fields` order.
fn profile_bend_index(form: &crate::forms::Form, prefix: &str) -> Option<usize> {
    form.fields
        .iter()
        .filter_map(|f| f.key.strip_suffix(".fraction").filter(|k| profile_bend_prefix(&f.key) == Some(*k)))
        .position(|k| k == prefix)
        .map(|i| i + 1)
}

/// A control from the top of the view to its bottom or beyond: no scroll shows more of it.
fn fills_view(control: Rect, view: Rect) -> bool {
    control.top() <= view.top() && control.bottom() >= view.bottom()
}

/// A phone on its side: an open panel takes the toolbar's height, its drawing goes beside its
/// fields, and the gear table puts its gears before the numbers.
pub(crate) fn short_screen(ctx: &egui::Context) -> bool {
    ctx.content_rect().height() < panels::SHORT_WINDOW
}

/// A check with its drawing open on a small phone: it takes the toolbar's height and puts its
/// buttons in the header, or no whole result shows under the drawing.
#[inline(never)]
pub(crate) fn crowded_check(app: &BikeCraftApp, ctx: &egui::Context) -> bool {
    let window = ctx.content_rect();
    window.width() <= 460.0 && window.height() < 760.0 && app.panel().is_some_and(|p| is_check_cmd(p.cmd)) && drawing_expanded(app)
}

/// Keep the diagram in view while its fields scroll. Reserve space for the first rows;
/// the shared door folds the drawing if even that space is too short.
fn form_diagram(
    app: &mut BikeCraftApp,
    ui: &mut Ui,
    form: &crate::forms::Form,
    opened: u64,
    body_h: f32,
    chips: bool,
) -> Option<FormDiagram> {
    // In its own column the drawing never folds; it scrolls there when it is the taller.
    let column = widgets::drawing_column(ui).map(|c| c.height());
    let body_h = if column.is_some() { UNFOLDED } else { body_h };
    let (mut id, mut start) = match form.diagram {
        Some("frame_feature" | "frame_joints" | "frame_sleeves") => {
            let (start, id) = diagram::frame_group(app, ui, form, opened)?;
            ui.data_mut(|d| d.insert_temp(Id::NULL.with(("frame-group-start", opened)), start));
            (id, start)
        }
        Some(id) => (id, 0),
        None => active_measurement_group(app, ui, &form.fields, opened, chips)?,
    };
    let mut focus_view = None;
    if id.starts_with("study_") {
        if let Some((view, marker)) = diagram::study_tabs(ui, app.lang(), id, &form.fields) {
            id = view;
            start = marker + 1;
            ui.data_mut(|d| d.insert_temp(Id::NULL.with("pinned-diagram"), (opened, marker)));
            focus_view = form.fields[start..].iter().position(|field| field.letter.is_some()).map(|i| start + i);
        }
    }
    let mut draft = app.panel().map(|p| p.draft.clone()).unwrap_or_default();
    if draft.len() != form.fields.len() {
        app.refit_draft();
        draft = app.panel().map(|p| p.draft.clone()).unwrap_or_default();
    }
    let draft = if draft.len() == form.fields.len() { draft } else { form.fields.iter().map(|f| f.value.clone()).collect() };
    let accessory = id.starts_with("acc_");
    let guide = id.starts_with("guide_");
    let frame = id.starts_with("frame_") || id.starts_with("special_");
    let check = id.starts_with("check_") || id == "drive_compat";
    let drivetrain = check
        || matches!(id, "chainrings" | "chainrings-cassette" | "cranks" | "chain" | "pedals" | "derailleur_front" | "derailleur_rear");
    let part_rows = form.fields.get(start).is_some_and(|f| f.key.starts_with("part:"));
    let open_key = if part_rows || id == "parts_alignment" { "diagram_open_parts" } else { diagram_open_key(id) };
    if (drivetrain || guide) && chips && !app.settings.flags.get(open_key).copied().unwrap_or_default() {
        if diagram::toggle(ui, app.lang().t("diagram.show"), false).clicked() {
            app.settings.flags.insert(open_key.into(), true);
            ui.ctx().request_repaint();
        }
        return None;
    }
    if check {
        let s = diagram::show_check(app, ui, form, &draft, opened, body_h, chips);
        return Some(FormDiagram { datum: s.datum, focused_datum: s.focused_datum, clicked: s.clicked });
    }
    let mut state_text = diagram::drawing_state(app, id, form, &draft);
    let grouped = start != 0;
    let study = id.starts_with("study_");
    let driving = id == "solve_modes";
    struct ProfileSlot {
        letter: char,
        key: &'static str,
        label_index: usize,
        field: Id,
        enabled: bool,
        focused: bool,
        hovered: bool,
    }
    // Dynamic labels kept alive while building `Slot<'_>` references for `tube_profile`.
    let mut dynamic_labels: Vec<String> = Vec::new();
    let mut tube_profile_plan: Option<(Vec<Option<usize>>, Vec<ProfileSlot>)> = None;
    if id == "tube_profile" {
        let lang = app.lang();
        let ps = section::profile_state(app, form, &draft);
        let member = ps.as_ref().map_or("top_tube", |s| s.member.as_str());
        let station_key = ps.as_ref().map_or("s0", |s| s.station_key.as_str());
        let nodes = ps.as_ref().is_none_or(|s| s.nodes);
        let reverse = ps.as_ref().is_some_and(|s| s.reverse);
        let w_key = ps.as_ref().map_or("tube.diameter", |s| s.width_key);
        let h_key = ps.as_ref().map_or("tube.height", |s| s.height_key);
        let focused_id = ui.memory(|m| m.focused());
        let field_status = |key: &str| {
            let fid = Id::NULL.with(("form-field", key));
            let focused = focused_id == Some(fid);
            let hovered = ui.ctx().read_response(fid).is_some_and(|r| r.contains_pointer());
            (fid, focused, hovered)
        };
        let all_bends: Vec<String> = form
            .fields
            .iter()
            .filter_map(|f| f.key.strip_suffix(".fraction").filter(|k| profile_bend_prefix(&f.key) == Some(*k)).map(str::to_owned))
            .collect();
        let live_bends: Vec<String> =
            all_bends.iter().filter(|bk| draft_value(form, &draft, &format!("{bk}.remove")) != Some("true")).cloned().collect();
        let bend_pool = if live_bends.is_empty() { &all_bends } else { &live_bends };
        let active_bend_id = Id::NULL.with(("tube-profile-bend", opened, member));
        let mut active_bend = ui.data(|d| d.get_temp::<String>(active_bend_id)).filter(|bk| bend_pool.iter().any(|k| k == bk));
        for bk in bend_pool {
            if ["fraction", "offset_mm", "radius_mm"].iter().any(|suffix| {
                let (_, focused, hovered) = field_status(&format!("{bk}.{suffix}"));
                focused || hovered
            }) {
                active_bend = Some(bk.clone());
                break;
            }
        }
        let active_bend = active_bend.or_else(|| bend_pool.first().cloned());
        if let Some(bk) = &active_bend {
            ui.data_mut(|d| d.insert_temp(active_bend_id, bk.clone()));
        } else {
            ui.data_mut(|d| d.remove_temp::<String>(active_bend_id));
        }
        let bend_num = active_bend.as_deref().and_then(|bk| profile_bend_index(form, bk)).unwrap_or(0);
        let pos_key = format!("{station_key}.pos");
        let fixed_station = !form.fields.iter().any(|f| f.key == pos_key);
        state_text = format!(
            "{member}:{}:{}:{}:{bend_num}",
            if nodes { "nodes" } else { "stock" },
            usize::from(reverse),
            if fixed_station { "fixed" } else { "station" }
        );
        let mut out_indices = Vec::new();
        let mut plan = Vec::new();
        let mut push_field = |letter: char, key: &'static str, form_key: Option<String>, fallback_label: String| {
            if let Some((idx, f)) = form_key.as_deref().and_then(|fk| form.fields.iter().enumerate().find(|(_, f)| f.key == fk)) {
                let (fid, focused, hovered) = field_status(&f.key);
                let label = if key == "width_mm" {
                    crate::forms::clean(lang.t(w_key))
                } else if key == "height_mm" {
                    crate::forms::clean(lang.t(h_key))
                } else {
                    f.label.clone()
                };
                let li = dynamic_labels.len();
                dynamic_labels.push(label);
                out_indices.push(Some(idx));
                plan.push(ProfileSlot { letter, key, label_index: li, field: fid, enabled: f.enabled, focused, hovered });
            } else {
                let li = dynamic_labels.len();
                dynamic_labels.push(fallback_label);
                out_indices.push(None);
                plan.push(ProfileSlot { letter, key, label_index: li, field: Id::NULL, enabled: false, focused: false, hovered: false });
            }
        };
        push_field('W', "width_mm", Some(format!("{station_key}.width_mm")), crate::forms::clean(lang.t(w_key)));
        push_field('H', "height_mm", Some(format!("{station_key}.height_mm")), crate::forms::clean(lang.t(h_key)));
        push_field('t', "wall_mm", Some(format!("{station_key}.wall_mm")), crate::forms::clean(lang.t("tube.wall")));
        push_field(
            'r',
            "corner_radius_mm",
            Some(format!("{station_key}.corner_radius_mm")),
            crate::forms::clean(lang.t("tube.cornerRadius")),
        );
        push_field('A', "roll_deg", Some("roll_deg".into()), crate::forms::clean(lang.t("tube.roll")));
        push_field(
            'B',
            "station_pos",
            (!fixed_station).then_some(pos_key),
            crate::forms::clean(lang.t(if nodes { "tube.authored.position" } else { "tube.stockPosition" })),
        );
        push_field('C', "stock_length_mm", Some("stock_length_mm".into()), crate::forms::clean(lang.t("tube.stockLength")));
        push_field('D', "trim_start_mm", Some("trim_start_mm".into()), crate::forms::clean(lang.t("tube.trim")));
        push_field(
            'E',
            "bend_fraction",
            active_bend.as_ref().map(|bk| format!("{bk}.fraction")),
            crate::forms::clean(lang.t("tube.chordPosition")),
        );
        push_field(
            'F',
            "bend_offset_mm",
            active_bend.as_ref().map(|bk| format!("{bk}.offset_mm")),
            crate::forms::clean(lang.t("tube.offset")),
        );
        push_field(
            'G',
            "bend_radius_mm",
            active_bend.as_ref().map(|bk| format!("{bk}.radius_mm")),
            crate::forms::clean(lang.t("tube.radius")),
        );
        // Split into two full-width views so every in-SVG annotation stays >= 11 pt even at 248 pt width.
        // Lock the view while keyboard focus is on a diagram badge or view tab, and ignore a stationary
        // pointer resting in the form so fast Tab traversal never drops focus out of the drawing.
        let view_id = Id::NULL.with(("tube-profile-view", opened, member));
        let focus_mem_id = Id::NULL.with(("tube-profile-focus", opened, member));
        let mut path_view = ui.data(|d| d.get_temp::<bool>(view_id)).unwrap_or(false);
        let prev_focus = ui.data(|d| d.get_temp::<Option<Id>>(focus_mem_id)).flatten();
        let focused_slot = plan.iter().position(|p| p.focused);
        let hovered_slot = plan.iter().position(|p| p.hovered);
        let current_focus = focused_slot.map(|i| plan[i].field);
        let sec_state = Id::NULL.with(("diagram", "tube_profile-section"));
        let path_state = Id::NULL.with(("diagram", "tube_profile-path"));
        let badge_in_section = ['W', 'H', 't', 'r', 'A'].iter().any(|l| focused_id == Some(sec_state.with(*l)));
        let badge_in_path = ['B', 'C', 'D', 'E', 'F', 'G'].iter().any(|l| focused_id == Some(path_state.with(*l)));
        let tab_focused = [view_id.with("sec-tab"), view_id.with("path-tab")]
            .into_iter()
            .any(|k| ui.data(|d| d.get_temp::<Id>(k)).is_some_and(|tid| focused_id == Some(tid)));
        let pointer_hover = ui.input(|i| i.pointer.delta() != egui::Vec2::ZERO && !i.key_pressed(egui::Key::Tab));
        if badge_in_path {
            path_view = true;
        } else if badge_in_section {
            path_view = false;
        } else if !tab_focused {
            if let Some(idx) = focused_slot.filter(|_| current_focus != prev_focus).or(hovered_slot.filter(|_| pointer_hover)) {
                path_view = idx >= 5;
            }
        }
        ui.data_mut(|d| d.insert_temp(focus_mem_id, current_focus));
        if lang.has("diagram.tube_profile.section") && lang.has("diagram.tube_profile.path_tab") {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                for (is_path, slot_key, label) in [
                    (false, "sec-tab", lang.t("diagram.tube_profile.section")),
                    (true, "path-tab", lang.t("diagram.tube_profile.path_tab")),
                ] {
                    let tab = ui.selectable_label(path_view == is_path, label);
                    ui.data_mut(|d| d.insert_temp(view_id.with(slot_key), tab.id));
                    ui.ctx().accesskit_node_builder(tab.id, |n| n.set_role(egui::Role::Button));
                    if tab.clicked() {
                        tab.request_focus();
                        if path_view != is_path {
                            path_view = is_path;
                            ui.ctx().request_repaint();
                        }
                    }
                }
            });
            ui.add_space(4.0);
        }
        ui.data_mut(|d| d.insert_temp(view_id, path_view));
        id = if path_view { "tube_profile-path" } else { "tube_profile-section" };
        let range = if path_view { 5..plan.len() } else { 0..5 };
        tube_profile_plan = Some((out_indices[range.clone()].to_vec(), plan.drain(range).collect()));
    }
    let (indices, slots): (Vec<Option<usize>>, Vec<Slot>) = if let Some((out_indices, plan)) = tube_profile_plan {
        let out_slots = plan
            .into_iter()
            .map(|p| Slot {
                letter: p.letter,
                name: &dynamic_labels[p.label_index],
                key: p.key,
                field: p.field,
                framed: false,
                enabled: p.enabled,
                focused: p.focused,
                hovered: p.hovered,
            })
            .collect();
        (out_indices, out_slots)
    } else if id == "cable_route" {
        let item = app.panel().and_then(|p| p.sel.get("item")).cloned().unwrap_or_default();
        let active_free_id = Id::NULL.with(("cable-route-free", opened, &item));
        let active_guide_id = Id::NULL.with(("cable-route-guide", opened, &item));
        let mut active_free = ui.data(|d| d.get_temp::<String>(active_free_id));
        let mut active_guide = ui.data(|d| d.get_temp::<String>(active_guide_id));
        let field_active = |ui: &Ui, f: &crate::forms::Field| {
            let fid = if matches!(f.kind, Kind::Choice(_)) {
                ui.data(|d| d.get_temp::<Id>(Id::NULL.with(("diagram-choice", opened, &f.key)))).unwrap_or(Id::NULL)
            } else {
                Id::NULL.with(("form-field", &f.key))
            };
            fid != Id::NULL && (ui.memory(|m| m.has_focus(fid)) || ui.ctx().read_response(fid).is_some_and(|r| r.contains_pointer()))
        };
        for f in &form.fields {
            if let Some(wp) = route_waypoint_prefix(&f.key) {
                if field_active(ui, f) {
                    if draft_value(form, &draft, &format!("{wp}.type")) == Some("guide") {
                        active_guide = Some(wp.to_owned());
                    } else {
                        active_free = Some(wp.to_owned());
                    }
                }
            }
        }
        if let Some(wp) = &active_free {
            ui.data_mut(|d| d.insert_temp(active_free_id, wp.clone()));
        }
        if let Some(wp) = &active_guide {
            ui.data_mut(|d| d.insert_temp(active_guide_id, wp.clone()));
        }
        let mut out_indices = Vec::new();
        let mut out_slots = Vec::new();
        for letter in ['A', 'B', 'C', 'D', 'E', 'F'] {
            let candidates: Vec<(usize, &crate::forms::Field)> =
                form.fields.iter().enumerate().filter(|&(i, f)| effective_field_letter(form, &draft, i, f) == Some(letter)).collect();
            if candidates.is_empty() {
                continue;
            }
            let preferred_wp = if letter == 'F' { active_guide.as_deref() } else { active_free.as_deref() };
            let (idx, f) = candidates
                .iter()
                .copied()
                .find(|(_, f)| field_active(ui, f))
                .or_else(|| preferred_wp.and_then(|wp| candidates.iter().copied().find(|(_, f)| route_waypoint_prefix(&f.key) == Some(wp))))
                .unwrap_or(candidates[0]);
            out_indices.push(Some(idx));
            out_slots.push(Slot {
                letter,
                name: &f.label,
                key: diagram::field_key(id, &f.key),
                field: Id::NULL.with(("form-field", &f.key)),
                framed: false,
                enabled: f.enabled,
                focused: false,
                hovered: false,
            });
        }
        (out_indices, out_slots)
    } else {
        let beam = id.starts_with("beam");
        let mut indices = Vec::new();
        let mut slots: Vec<Slot> = Vec::new();
        let focused_id = ui.memory(|m| m.focused());
        for (i, f) in form.fields[start..].iter().take_while(|f| !matches!(f.kind, Kind::PanelDiagram(_))).enumerate() {
            let Some(letter) = f.letter else { continue };
            if id.starts_with("frame_gusset_") && sleeve_outline_hidden(form, &draft, &f.key) {
                continue;
            }
            if id.starts_with("slider_") && f.key.starts_with("kickstand.") {
                continue;
            }
            let key = if driving {
                match f.value.as_str() {
                    "rear_wheel_gap" if app.doc().drawing.scene["controls"]["rear_wheel_gap_detail"]["limiting_body"] == "bb_shell" => {
                        "rear_wheel_gap_bb"
                    }
                    "bb_drop" if app.doc().drawing.scene["ground_controls"]["pedal_axle_height"].is_number() => "bb_drop_pedal",
                    "bb_height" if app.doc().drawing.scene["ground_controls"]["pedal_axle_height"].is_number() => "bb_height_pedal",
                    mode => mode,
                }
            } else if grouped {
                diagram::field_key(id, f.key.rsplit(':').next().unwrap_or(&f.key))
            } else {
                diagram::field_key(id, &f.key)
            };
            let field = if frame {
                frame_input_id(ui, opened, f)
            } else if matches!(f.kind, Kind::Choice(_)) && f.enabled {
                ui.data(|d| d.get_temp::<Id>(Id::NULL.with(("diagram-choice", opened, &f.key)))).unwrap_or(Id::NULL)
            } else {
                Id::NULL.with(("form-field", &f.key))
            };
            let is_focused = field != Id::NULL && focused_id == Some(field);
            let is_hovered = field != Id::NULL && ui.ctx().read_response(field).is_some_and(|r| r.contains_pointer());
            let enabled = if frame {
                f.enabled
            } else if accessory {
                true
            } else if drivetrain || id == "saddle" || id.starts_with("saddle-") || id.starts_with("seatpost-") {
                f.enabled
            } else {
                !grouped || f.enabled
            };
            if let Some(slot) = slots.iter().position(|s| {
                s.letter == letter
                    && (id == "guide_photo" || (beam || part_rows || id == "boss_access") && (s.key == key || id == "beam-rear"))
            }) {
                let existing = &mut slots[slot];
                if id != "guide_photo" && (is_focused || !part_rows && is_hovered) {
                    existing.key = key;
                    existing.name = &f.label;
                    if part_rows {
                        existing.field = field;
                        indices[slot] = Some(start + i);
                    }
                }
                existing.focused |= is_focused;
                existing.hovered |= is_hovered;
                existing.enabled |= enabled;
            } else {
                indices.push(Some(start + i));
                // Each point starts with its localized heading immediately before X.
                let name = if id == "guide_photo" && i > 0 {
                    &form.fields[start + i - 1].label
                } else if id.starts_with("frame_gusset_") && state_text == "wrap" && f.key.ends_with(".height_mm") {
                    app.lang().t("diagram.frame_wrap.height")
                } else {
                    &f.label
                };
                slots.push(Slot {
                    letter,
                    name,
                    key,
                    field,
                    framed: !grouped && crate::engine::REFERENCE_FIELDS.contains(&f.key.as_str()),
                    enabled,
                    focused: is_focused,
                    hovered: is_hovered,
                });
            }
        }
        if id == "derailleur_front" {
            let mut paired: Vec<_> = indices.into_iter().zip(slots).collect();
            paired.sort_by_key(|(_, s)| s.letter);
            paired.into_iter().unzip()
        } else {
            (indices, slots)
        }
    };
    if id == "wheels" && part_rows {
        state_text = if slots.iter().all(|slot| matches!(slot.key, "tire_bsd_mm" | "tire_height_mm" | "tire_width_mm")) {
            "tyre_only".into()
        } else {
            String::new()
        };
    }
    // The phone needs room for the strip, up to two chip rows, the caption, and an editable row.
    let (aspect, max_height, desktop_floor) = match id {
        _ if guide => (0.59, 160.0, 130.0),
        _ if id.starts_with("frame_") => (0.50, 156.0, 100.0),
        _ if accessory => (0.66, 190.0, 153.0),
        _ if study => (0.66, 210.0, 130.0),
        _ if grouped && !part_rows => (0.55, DIAGRAM_HEIGHT, 134.0),
        "rear" => (1.2, REAR_DIAGRAM_HEIGHT, 216.0),
        "headset" => (0.8, 184.0, 144.0),
        "stem" => (0.65, 184.0, 136.0),
        "handlebar-flat" | "handlebar-flat-upsweep" | "handlebar-drop" => (0.83, 240.0, 180.0),
        "add_tube" => (0.60, 170.0, 114.0),
        "saddle"
        | "saddle-detached"
        | "saddle-height"
        | "saddle-xy"
        | "saddle-clamp"
        | "seatpost-rigid"
        | "seatpost-rigid-calc"
        | "seatpost-rigid-detached"
        | "seatpost-dropper"
        | "seatpost-dropper-calc"
        | "seatpost-dropper-detached" => (0.82, 240.0, 180.0),
        // 14 numbers on a 560 x 250 picture: wide, and the letters need room on it.
        "motor" | "motor-outer" | "motor-rack" | "motor-none" => (0.45, 250.0, 150.0),
        "cable_guide" | "cable_guide-placed" | "cable_route" => (0.83, 240.0, 180.0),
        "miter_joint" => (256.0 / 264.0, 268.0, 240.0),
        "miter_joint-wrap" => (232.0 / 264.0, 244.0, 216.0),
        "cable_overview" => (212.0 / 264.0, 224.0, 196.0),
        "boss_access" | "cable_steering" => (176.0 / 264.0, 188.0, 168.0),
        "tube_profile-section" => (0.70, 196.0, 151.0),
        "tube_profile-path" => (0.75, 210.0, 162.0),
        "posture" => (310.0 / 360.0, 248.0, 184.0),
        "shoes-platform" | "shoes-clipless" => (316.0 / 340.0, 256.0, 188.0),
        "beam" | "beam-rear" => (0.45, 210.0, 134.0),
        "chainrings" | "chainrings-cassette" if chips => (0.58, 104.0, 104.0),
        "chainrings" | "chainrings-cassette" | "cranks" | "chain" | "pedals" => (0.58, 158.0, 112.0),
        "derailleur_front" | "derailleur_rear" if chips => (225.0 / 360.0, 128.0, 120.0),
        "derailleur_front" | "derailleur_rear" => (225.0 / 360.0, 180.0, 134.0),
        "slider_fit" | "slider_shell" => (0.75, 240.0, 156.0),
        "references" => (0.63, 180.0, 124.0),
        "wheels" if state_text == "tyre_only" => (116.0 / 224.0, 116.0, 104.0),
        "wheels" => (200.0 / 224.0, 174.0, 168.0),
        "solve_modes" => (0.68, 153.0, 114.0),
        "special_tandem" | "special_longtail" | "special_cargo" | "special_wheel_deck" => (0.48, 180.0, 134.0),
        _ => (1.05, 260.0, 190.0),
    };
    let height = match (grouped && !study, chips) {
        (true, true) if part_rows => max_height,
        (true, true) => (body_h - 170.0).clamp(48.0, DIAGRAM_HEIGHT),
        (true, false) | (false, true) => max_height,
        (false, false) => (body_h - 138.0).clamp(72.0, max_height),
    };
    let height = column.map_or(height, |c| height.min(c.max(desktop_floor)));
    let at = ui.cursor().top();
    let phone_floor = match id {
        _ if guide => 130.0,
        "stem" => 104.0,
        "wheels" if state_text == "tyre_only" => 104.0,
        "wheels" => 168.0,
        "handlebar-flat" | "handlebar-flat-upsweep" | "handlebar-drop" => 180.0,
        "cable_guide" | "cable_guide-placed" | "cable_route" => 180.0,
        "tube_profile-section" => 151.0,
        "tube_profile-path" => 162.0,
        "saddle"
        | "saddle-detached"
        | "saddle-height"
        | "saddle-xy"
        | "saddle-clamp"
        | "seatpost-rigid"
        | "seatpost-rigid-calc"
        | "seatpost-rigid-detached"
        | "seatpost-dropper"
        | "seatpost-dropper-calc"
        | "seatpost-dropper-detached" => 156.0,
        "posture" => 168.0,
        "shoes-platform" | "shoes-clipless" => 164.0,
        "beam" | "beam-rear" | "chainrings" | "chainrings-cassette" | "cranks" | "chain" | "pedals" => 112.0,
        "derailleur_front" | "derailleur_rear" => 120.0,
        "miter_joint" => 180.0,
        "miter_joint-wrap" => 176.0,
        "cable_overview" => 168.0,
        "boss_access" | "cable_steering" => 152.0,
        _ => 72.0,
    };
    let tube_ends = (id == "add_tube").then(|| {
        let end = |host, fraction, default_host, default_fraction| {
            use crate::forms::{Unit, parse, telaio::tube_draft_value};
            let host = tube_draft_value(app, host).unwrap_or(default_host);
            let fraction = tube_draft_value(app, fraction)
                .and_then(|v| parse(app.settings.units, Unit::Pct, v))
                .unwrap_or(default_fraction)
                .clamp(0.0, 1.0);
            (host, fraction as f32)
        };
        [end("start", "start_fraction", "seat_tube", 0.48), end("end", "end_fraction", "down_tube", 0.72)]
    });
    let tube_hosts = match tube_ends {
        Some(ends) => ends.map(|(host, _)| crate::forms::telaio::host_label_for(app.lang(), &app.tubes(), host)),
        None if id.starts_with("cable_guide") => {
            let host = state_text.split_once(':').map_or("", |(tube, _)| tube);
            [crate::forms::features::host_name(app.lang(), &app.tubes(), host), String::new()]
        }
        None => Default::default(),
    };
    let spec = Spec {
        id,
        height,
        aspect,
        min_height: (accessory || !grouped).then(|| {
            if accessory {
                return 153.0;
            }
            if chips {
                (body_h - 195.0).clamp(
                    phone_floor,
                    if id == "wheels" {
                        max_height
                    } else if driving {
                        141.0
                    } else {
                        190.0
                    },
                )
            } else {
                desktop_floor
            }
        }),
        chips: chips && !study,
        badges_below: part_rows,
        room: if chips && !study { 0.0 } else { body_h - if grouped { 3.0 * ROW_STEP } else { 84.0 } },
        frame: app.reference_frame,
        context: if grouped && id == "wheels" {
            match form.fields[start - 1].value.as_str() {
                "front" => Some(app.lang().t("componenti.front")),
                "rear" => Some(app.lang().t("componenti.rear")),
                _ => None,
            }
        } else if grouped && !accessory {
            form.field("side").map(|f| app.lang().t(if f.value == "left" { "rear.side.left" } else { "rear.side.drive" }))
        } else if id == "wheels" {
            Some(app.lang().t(if form.field("side").is_some_and(|f| f.value == "front") { "componenti.front" } else { "componenti.rear" }))
        } else if id == "chain" && draft_value(form, &draft, "mode") != form.field("mode").map(|field| field.value.as_str()) {
            Some(app.lang().t("diagram.chain.pending"))
        } else if id.starts_with("shoes-") {
            let side = app.panel().and_then(|p| p.sel.get("side")).map(String::as_str).unwrap_or("left");
            Some(app.lang().t(if side == "right" { "drive.rightShoe" } else { "drive.leftShoe" }))
        } else if id == "beam" && form.field("beam.status").is_none() {
            Some(app.lang().t("study.beamExampleTag"))
        } else {
            None
        },
        tube_ends,
        tube_hosts: [&tube_hosts[0], &tube_hosts[1]],
        open: app.settings.flags.get(open_key).copied().unwrap_or_default(),
        state: &state_text,
    };
    let draw = |ui: &mut Ui| {
        if id == "special_tandem" && form.read_only {
            diagram::read_only_tandem(app, ui, height)
        } else {
            diagram::show(ui, app.engine.svg_options(), app.lang(), &spec, &slots)
        }
    };
    let shown = if grouped {
        ui.push_id(start, draw).inner
    } else if driving || id.starts_with("beam") {
        ui.push_id(opened, draw).inner
    } else {
        draw(ui)
    };
    if let Some(open) = shown.toggled.or_else(|| (!grouped && shown.stand_in && shown.clicked.is_some()).then_some(true)) {
        app.settings.flags.insert(open_key.to_owned(), open);
    }
    if shown.stand_in && grouped {
        let missing = (DIAGRAM_HEIGHT + CAPTION_SPACE - (ui.cursor().top() - at)).max(0.0);
        ui.data_mut(|d| d.insert_temp(Id::NULL.with("panel-extra"), missing));
    } else if shown.stand_in && !chips && id != "rear" {
        let missing = (height + 44.0 - (ui.cursor().top() - at)).max(0.0);
        ui.data_mut(|d| d.insert_temp(Id::NULL.with("panel-extra"), missing));
    }
    if id.starts_with("slider_") {
        if let Some(panel) = app.panel_mut() {
            if let Some(i) = shown.clicked {
                panel.slider_badge = Some(Id::NULL.with(("diagram", id)).with(slots[i].letter));
            } else if panel.slider_badge.is_some()
                && panel.focus.is_none()
                && !slots.iter().any(|slot| ui.memory(|m| m.has_focus(slot.field)))
            {
                panel.slider_badge = None;
            }
        }
    }
    Some(FormDiagram {
        datum: shown.lit.and_then(|i| Some((indices[i]?, shown.caption))),
        focused_datum: shown.focused_caption.and_then(|(i, caption)| Some((indices[i]?, caption))),
        clicked: shown.clicked.and_then(|i| indices[i]).or(focus_view),
    })
}

/// The body of a [`crate::forms`] panel: the lettered schematic of the real frame
/// (when the form has one), its rows, notes and error.
fn form_panel(app: &mut BikeCraftApp, ui: &mut Ui, form: &crate::forms::Form, wide: bool, drawing: Option<FormDiagram>) {
    let mut t = app.tokens;
    let accessory = app.panel().is_some_and(|panel| crate::forms::componenti::accessory_panel(panel.cmd));
    let slider = form.diagram.is_some_and(|id| id.starts_with("slider_"));
    if slider {
        t.text_dim = t.text;
    }
    let lang = app.lang();
    let stale_draft = match app.panel() {
        None => true,
        Some(p) if p.draft.len() != form.fields.len() => true,
        Some(p) if p.draft_keys.len() == p.draft.len() => {
            let mut mismatch = false;
            for (i, f) in form.fields.iter().enumerate() {
                if p.draft_keys[i] != f.key {
                    mismatch = true;
                    break;
                }
            }
            mismatch
        }
        _ => false,
    };
    if stale_draft {
        // Fields came, went or reordered (My parts arrived, a newer revision or view appeared).
        app.refit_draft();
    }
    let mut draft = app.panel().map(|p| p.draft.clone()).unwrap_or_default();
    if draft.len() != form.fields.len() {
        return;
    }
    let focus_retry = if let Some((failed, message)) = &form.deferred {
        let id = Id::unique(("deferred-panel", app.panel().map(|p| p.opened)));
        let changed = app.announcements.deferred(id, *failed, message);
        if *failed && !form.partial {
            ui.label(egui::RichText::new(message).size(size::FONT_SMALL).color(t.text_dim));
            ui.add_space(6.0);
        }
        if *failed && form.partial {
            let frame = ui.ctx().cumulative_frame_nr();
            ui.data_mut(|d| d.insert_temp(diagram::part_retry_id(), frame));
        }
        *failed && changed
    } else {
        false
    };
    let bend_drag = app.plan_bend_dragging();
    if bend_drag {
        for (text, field) in draft.iter_mut().zip(&form.fields) {
            *text = field.value.clone();
        }
    }
    let sketch = form.field("sketch").map(|_| section::sketch(app, ui, form, &draft));
    let form = sketch.as_ref().unwrap_or(form);
    let mut resize = None;
    let mut events = Vec::new();
    let mut select_focus = None;
    let mut photo_point = None;
    let mut shoe_ref_change = None;
    let gear_grid = form.field(crate::forms::trasmissione::GRID_FIELD).is_some();
    // In a short window the pinned diagram and both rulers would hide all dimensions.
    let dimensions_first = !wide || ui.ctx().content_rect().height() <= 850.0;
    if gear_grid && !dimensions_first {
        if let Some(action) = crate::forms::trasmissione::draw_grid(app, ui) {
            events.push(FormEvent::Action(action));
        }
    }
    let units = app.settings.units;
    // Rows without a letter keep their controls in line with the lettered ones.
    let lettered = letters_shown(form) && form.fields.iter().any(|f| f.letter.is_some());
    let label_w = label_column(ui, form, lettered, if wide { 150.0 } else { 120.0f32.min(ui.available_width() * 0.45).max(96.0) });
    let focus = app.panel_mut().and_then(|p| p.focus.take());
    // The panel's refusal marks its field while the error shows (E1).
    let panel_error = app.panel().and_then(|p| p.error.clone());
    let panel_error_field = app.panel().and_then(|p| p.error_field);
    let pinned = form.fields.iter().any(|f| matches!(f.kind, Kind::PanelDiagram(_)));
    let study = pinned && app.panel().is_some_and(|p| crate::forms::studi::persists(p.cmd));
    let driving = form.diagram == Some("solve_modes");
    let gears = form.diagram == Some("guide_gears");
    if driving {
        // The labels and hints already have their own spacing. Keep all three
        // selectors in view below the drawing on a short desktop window.
        ui.spacing_mut().item_spacing.y = 0.0;
    }
    let opened = app.panel().map(|p| p.opened).unwrap_or_default();
    let frame = form.diagram.is_some_and(|id| id.starts_with("frame_") || id.starts_with("special_"));
    let sleeve_group = (form.diagram == Some("frame_sleeves")).then(|| {
        let id = Id::NULL.with(("frame-group-start", opened));
        let start = ui.data(|d| d.get_temp::<usize>(id)).unwrap_or(1);
        let end = form
            .fields
            .iter()
            .enumerate()
            .skip(start)
            .find(|(_, f)| matches!(f.kind, Kind::PanelDiagram(_)))
            .map_or(form.fields.len(), |(i, _)| i);
        start..end
    });
    let compact_stay_switch = wide && app.panel().is_some_and(|p| p.cmd == "seatstays");
    let row_spacing = ui.spacing().item_spacing.y;
    if compact_stay_switch {
        // Keep the side and view choices together with Add bend in the phone sheet.
        ui.spacing_mut().item_spacing.y = 0.0;
    }
    let mut skip_to = 0;
    let mut visible_study_row = None;
    // Without a pinned drawing, the first one among the fields takes the column beside them.
    let aside = form.diagram.is_none() && !form.schematic && !pinned && widgets::drawing_column(ui).is_some();
    let aside = aside.then(|| form.fields.iter().position(|f| inline_drawing(&f.kind))).flatten();
    // A panel with no drawing of the module's has nowhere else to offer the refusal's words again.
    {
        use crate::forms::componenti::deferred;
        let due = form.diagram.is_none() && !form.schematic && !pinned && app.panel().is_some_and(|p| p.wording_due());
        if due && deferred::status_for(app.lang()) == deferred::Status::Failed {
            diagram::waiting(ui, app.lang(), deferred::Status::Failed, true);
        }
    }
    // Where the material rows arrive once their texts have loaded, see [`hold_late_rows`].
    let late = form.fields.iter().position(|f| !f.key.starts_with("mat.")).filter(|_| form.field("masses").is_some());
    ui.data_mut(|d| d.remove::<(Id, f32)>(Id::NULL.with("late-focus")));
    for (i, f) in form.fields.iter().enumerate() {
        let used = tube_picker(&f) && ui.memory(|m| m.focused()) == Some(frame_input_id(ui, opened, f));
        if used {
            ui.data_mut(|d| d.insert_temp(Id::NULL.with(("last-picker", opened)), f.key.clone()));
            let at = (frame_input_id(ui, opened, f), ui.cursor().top() - ui.min_rect().top());
            ui.data_mut(|d| d.insert_temp(Id::NULL.with("late-focus"), at));
        }
        for (here, mark) in [(late == Some(i), "late-top"), (f.key == "masses", "late-masses")] {
            if here {
                let y = ui.cursor().top() - ui.min_rect().top();
                ui.data_mut(|d| d.insert_temp(Id::NULL.with(mark), y));
            }
        }
        if compact_stay_switch && matches!(f.kind, Kind::PanelDiagram("seatstay_section")) {
            ui.spacing_mut().item_spacing.y = row_spacing;
        }
        if i < skip_to || f.key == "view" && app.panel().is_some_and(|p| p.cmd == "from_catalog") {
            continue;
        }
        if f.key == assisted::FIRST && app.panel().is_some_and(|p| p.cmd == "rider_profile") {
            assisted::profile(ui, app, form, &mut draft, i);
            skip_to = i + assisted::COUNT;
            continue;
        }
        if sleeve_group.as_ref().is_some_and(|group| !group.contains(&i) || sleeve_outline_hidden(form, &draft, &f.key)) {
            continue;
        }
        let row_letter = effective_field_letter(form, &draft, i, f);
        if form.diagram == Some("cable_route") {
            if let Some(wp) = route_waypoint_prefix(&f.key) {
                let guide = draft_value(form, &draft, &format!("{wp}.type")) == Some("guide");
                if !route_field_visible(&f.key, guide) {
                    continue;
                }
            }
        }
        let wrap_height = sleeve_group.is_some()
            && f.key.strip_suffix(".height_mm").is_some_and(|base| gusset_is_wrap(form, &draft, base))
            && lang.has("diagram.frame_wrap.height");
        let colour_row = (app.panel().is_some_and(|p| p.cmd == "colours") && matches!(f.kind, Kind::Text))
            .then(|| crate::forms::genera::resolve_colour(app, lang, form, &draft, &f.key));
        let text = &mut draft[i];
        if matches!(f.kind, Kind::Hidden | Kind::PanelDiagram(_)) || form.window && f.key == WINDOW_APPLY {
            continue;
        }
        if f.key == crate::forms::trasmissione::GRID_FIELD || gear_grid && !wide && matches!(f.kind, Kind::Heading) {
            continue;
        }
        let label_w = if lettered && row_letter.is_none() { label_w + 24.0 } else { label_w };
        let id = Id::NULL.with(("form-field", &f.key));
        let top = ui.cursor().top();
        if study && visible_study_row.is_none() && row_letter.is_some() && ui.clip_rect().y_range().contains(top + 12.0) {
            visible_study_row = Some(i);
        }
        let letter = row_letter.filter(|_| lettered).map(|l| l.to_string());
        let result_letter = letter.as_deref().filter(|_| {
            (accessory || form.diagram.is_some() || f.key.starts_with("part:")) && (matches!(f.kind, Kind::Info) || !f.enabled && !driving)
        });
        let mut input_id = id;
        let mut input_rect = None;
        let mut row = |ui: &mut Ui| {
            ui.add_enabled_ui(f.enabled || result_letter.is_some(), |ui| match &f.kind {
                Kind::Info if slider && f.key != "slide.controls" => {
                    widgets::dimension_value_row(ui, result_letter.map(|letter| (id, letter)), &f.label, &f.value, label_w);
                }
                _ if result_letter.is_some() => {
                    let value = match &f.kind {
                        Kind::Check if frame => lang.t(if f.value == "true" { "p4.on" } else { "p4.off" }).to_owned(),
                        Kind::Choice(options) => {
                            options.iter().find(|(v, _)| v == &f.value).map(|(_, l)| l.clone()).unwrap_or_else(|| f.value.clone())
                        }
                        _ => {
                            f.unit().map_or_else(|| f.value.clone(), |unit| format!("{} {}", f.value, crate::forms::unit_text(units, unit)))
                        }
                    };
                    widgets::lettered_value_row(ui, id, result_letter.unwrap(), &f.label, &value, label_w);
                }
                Kind::Hidden => (),
                Kind::Heading => {
                    let label = crate::forms::diagram::stay_heading(app, &f.label).unwrap_or_else(|| f.label.clone());
                    widgets::section_icon(ui, f.icon, &label);
                }
                // A read-only row: the label takes all the room its value leaves.
                Kind::Info if f.key == "slide.controls" => {
                    if let Some(position) = crate::forms::componenti::deferred::slide_control(ui, lang, &f.value) {
                        events.push(FormEvent::Action(format!("slide.move.{position}")));
                    }
                }
                Kind::Info if matches!(f.key.as_str(), "study.saved" | "study.error" | crate::forms::studi::NUMBERS) => {
                    let ink = if f.key == "study.error" { t.error } else { t.success };
                    if !f.label.is_empty() {
                        ui.label(egui::RichText::new(&f.label).size(size::FONT_SMALL).color(ink));
                    }
                }
                Kind::Info => {
                    if f.key == "session_pending" {
                        let col = if t.dark {
                            egui::Color32::from_rgb(
                                ((u16::from(t.accent.r()) + u16::from(t.text.r())) / 2) as u8,
                                ((u16::from(t.accent.g()) + u16::from(t.text.g())) / 2) as u8,
                                ((u16::from(t.accent.b()) + u16::from(t.text.b())) / 2) as u8,
                            )
                        } else {
                            t.accent
                        };
                        ui.label(egui::RichText::new(&f.value).size(size::FONT_SMALL).color(col));
                    } else {
                        widgets::value_row(ui, &f.label, &f.value, label_w);
                    }
                }
                Kind::Number { unit, .. } => {
                    let refused = f.error.is_some() || panel_error_field == Some(i) && panel_error.is_some();
                    let unreadable = !text.trim().is_empty() && crate::forms::parse(units, *unit, text).is_none();
                    let invalid = refused || unreadable;
                    let row = widgets::Row {
                        letter: letter.as_deref(),
                        label: if wrap_height { lang.t("diagram.frame_wrap.height") } else { &f.label },
                        unit: crate::forms::unit_text(units, *unit),
                        label_width: label_w,
                        invalid,
                    };
                    let out = widgets::number_row(ui, id, row, text);
                    if gears && out.response.changed() {
                        // A cadence refused while it is typed comes into view with its reason.
                        focus_next_frame(app, ui, i);
                    }
                    if form.diagram == Some("tube_profile") {
                        if let Some(bend_num) = profile_bend_prefix(&f.key).and_then(|bk| profile_bend_index(form, bk)) {
                            let bend_label = lang.f("tube.bend", &[("index", &bend_num.to_string())]);
                            let a11y_label = format!("{bend_label} · {}", f.label);
                            ui.ctx().accesskit_node_builder(out.response.id, |n| {
                                n.clear_labelled_by();
                                n.set_label(a11y_label);
                            });
                        }
                    } else if slider {
                        out.response.clone().accessible_name(&f.label);
                    }
                    if unreadable && !refused {
                        ui.ctx().accesskit_node_builder(out.response.id, |n| {
                            n.set_description(lang.f("field_invalid", &[("field", &f.label), ("text", text.trim())]));
                        });
                    }
                    let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if app.panel().is_some_and(|p| p.cmd == "special") && (out.committed || out.focused && enter) {
                        events.push(FormEvent::SpecialFlush);
                    } else if out.committed && enter {
                        if app.panel().is_some_and(|p| crate::forms::tubi::plan::family(p.cmd).is_some()) {
                            events.push(FormEvent::Preview);
                        } else {
                            // Capture the submitting input at Enter (out.focused was read before TextEdit lost focus).
                            events.push(FormEvent::Apply(out.focused.then_some(i)));
                        }
                    }
                    ui.add_space(ROW_STEP - size::ROW_HEIGHT);
                }
                Kind::Switch(options) => {
                    let mut selected = text.as_str();
                    let mut draw = |ui: &mut Ui| {
                        let label_id = (!f.label.is_empty()).then(|| ui.label(&f.label).id);
                        ui.scope(|ui| {
                            ui.ctx().accesskit_node_builder(ui.unique_id(), |n| {
                                n.set_role(egui::Role::RadioGroup);
                                if let Some(lid) = label_id {
                                    n.push_labelled_by(lid.accesskit_id());
                                } else if f.key == "view" {
                                    n.set_label(lang.t("cables.routing.title"));
                                }
                            });
                            let mut changed = widgets::segmented(ui, id, &mut selected, options);
                            changed |= switch_keys(ui, id, &mut selected, options);
                            changed
                        })
                        .inner
                    };
                    let changed = if compact_stay_switch { ui.horizontal_wrapped(draw).inner } else { draw(ui) };
                    if changed {
                        let event = if f.behaviour == Behaviour::Instant { FormEvent::Instant } else { FormEvent::Select };
                        events.push(event(f.key.clone(), selected.to_owned()));
                    }
                    if !compact_stay_switch {
                        ui.add_space(4.0);
                    }
                }
                Kind::Chips(options) => {
                    ui.horizontal_wrapped(|ui| {
                        if form.diagram.is_some_and(|id| id.starts_with("slider_")) {
                            ui.spacing_mut().interact_size.y = 32.;
                        }
                        ui.ctx().accesskit_node_builder(ui.unique_id(), |n| {
                            n.set_role(egui::Role::Group);
                            n.set_label(f.label.as_str());
                        });
                        for (value, label) in options {
                            let active = if f.behaviour == Behaviour::Selector { &f.value } else { &*text };
                            let chip = if f.behaviour == Behaviour::Instant {
                                ui.button(label.as_str())
                            } else {
                                ui.selectable_label(active == value, label)
                            };
                            ui.ctx().accesskit_node_builder(chip.id, |n| n.set_role(egui::Role::Button));
                            if chip.clicked() && active != value {
                                if f.behaviour == Behaviour::Selector {
                                    events.push(FormEvent::Select(f.key.clone(), value.clone()));
                                } else if f.behaviour == Behaviour::Instant {
                                    events.push(FormEvent::Instant(f.key.clone(), value.clone()));
                                } else {
                                    *text = value.clone();
                                }
                            }
                        }
                    });
                }
                Kind::Choice(options) => {
                    let mut chosen = text.clone();
                    // Beside its label on a phone, the drive mode would break inside a word.
                    let stacked_model = form.diagram == Some("chain")
                        || wide && matches!(f.key.as_str(), "top_tube" | "down_tube")
                        || wide && options.len() > LONG_CHOICE && form.diagram.is_some_and(|id| id.starts_with("derailleur_"));
                    let mut show_combo = |ui: &mut Ui, label: Id| {
                        // The chosen text wraps in the box; the list is as wide as its longest option.
                        let full = options.iter().find(|(v, _)| *v == chosen).map_or(chosen.clone(), |(_, l)| l.clone());
                        let combo = egui::ComboBox::from_id_salt(id).selected_text(full).width(ui.available_width() - 2.0).wrap();
                        let long = options.len() > LONG_CHOICE || f.key == "slide.pair";
                        let hint = long.then(|| lang.t("driveConfig.filter"));
                        let panel = app.panel().map(|p| p.cmd).unwrap_or("");
                        let result = widgets::drop_down(ui, combo, hint, &mut |ui, filter| {
                            for (v, l) in options.iter().filter(|(v, l)| {
                                v.is_empty()
                                    || l.to_lowercase().contains(filter)
                                    || crate::forms::tubi::catalog_code_search(panel, &f.key, v, filter)
                            }) {
                                let option = if let Some(reason) = f.unavailable.get(v) {
                                    ui.add_enabled(false, egui::Label::new(format!("{l} — {reason}")).wrap())
                                        .accessible_name(format!("{l} — {reason}"))
                                } else {
                                    ui.selectable_value(&mut chosen, v.clone(), l)
                                };
                                crate::a11y::option(&option, chosen == *v);
                            }
                        });
                        input_id = result.response.id;
                        input_rect = Some(result.response.rect);
                        if (form.diagram.is_some() || study)
                            && (f.letter.is_some() || (form.diagram == Some("cable_route") && route_waypoint_prefix(&f.key).is_some()))
                        {
                            ui.data_mut(|d| d.insert_temp(Id::NULL.with(("diagram-choice", opened, &f.key)), input_id));
                        }
                        crate::a11y::choice(result, label);
                    };
                    if stacked_model {
                        let label =
                            ui.add(egui::Label::new(egui::RichText::new(&f.label).font(theme::font(size::FONT_LABEL)).color(t.text)));
                        ui.add_space(2.0);
                        show_combo(ui, label.id);
                        ui.add_space(ROW_STEP - size::ROW_HEIGHT);
                    } else {
                        // A tube's code is one word: where the box would break it, the box goes under the label.
                        let code = matches!(f.key.as_str(), "top_tube" | "down_tube")
                            .then(|| options.iter().find(|(v, _)| *v == *text).and_then(|(_, l)| l.split_whitespace().next()))
                            .flatten();
                        let code_w = code.map_or(0.0, |code| {
                            ui.painter().layout_no_wrap(code.to_owned(), egui::TextStyle::Button.resolve(ui.style()), t.text).size().x
                        });
                        form_row(ui, id, label_w, CONTROL_MIN.max(code_w + 48.0), letter.as_deref(), &f.label, show_combo);
                    }
                    if chosen != *text {
                        match f.behaviour {
                            Behaviour::Selector => {
                                select_focus = Some(i);
                                events.push(FormEvent::Select(f.key.clone(), chosen));
                            }
                            Behaviour::Instant => events.push(FormEvent::Instant(f.key.clone(), chosen)),
                            Behaviour::Draft => {
                                if f.key == "fore_aft_reference" && app.panel().is_some_and(|p| p.cmd == "shoes") {
                                    shoe_ref_change = Some((text.clone(), chosen.clone()));
                                }
                                *text = chosen;
                            }
                        }
                    }
                }
                Kind::Check => {
                    let mut on = text == "true";
                    let before = on;
                    // A lone checkbox needs little room: the label takes the rest of the row.
                    form_row(ui, id, f32::INFINITY, CHECK_WIDTH, letter.as_deref(), &f.label, |ui, label| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let cb = if frame {
                                ui.add_sized(vec2(24.0, 24.0), egui::Checkbox::without_text(&mut on))
                            } else {
                                ui.checkbox(&mut on, "")
                            }
                            .labelled_by(label)
                            .accessible_name(&f.label);
                            input_id = cb.id;
                            if frame {
                                input_rect = Some(cb.rect);
                            }
                            if form.diagram == Some("tube_profile") && f.key.ends_with(".remove") {
                                if let Some(bend_num) = profile_bend_prefix(&f.key).and_then(|bk| profile_bend_index(form, bk)) {
                                    let bend_label = lang.f("tube.bend", &[("index", &bend_num.to_string())]);
                                    let a11y_label = lang.f("tube.removeRow", &[("label", &bend_label)]);
                                    ui.ctx().accesskit_node_builder(cb.id, |n| {
                                        n.clear_labelled_by();
                                        n.set_label(a11y_label);
                                    });
                                }
                            }
                        });
                    });
                    if on != before {
                        let v = on.to_string();
                        match f.behaviour {
                            Behaviour::Draft => *text = v,
                            Behaviour::Selector => events.push(FormEvent::Select(f.key.clone(), v)),
                            Behaviour::Instant => events.push(FormEvent::Instant(f.key.clone(), v)),
                        }
                    }
                }
                Kind::Text => {
                    let mut left = false;
                    if let Some(resolved) = &colour_row {
                        form_row(ui, id, label_w, CONTROL_MIN, letter.as_deref(), &f.label, |ui, label| {
                            let width = (ui.available_width() - 28.0).max(24.0);
                            left = ui.add(egui::TextEdit::singleline(text).id(id).desired_width(width)).labelled_by(label).lost_focus();
                            let rect = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover()).0;
                            let well_id = diagram::colour_well_id(&f.key);
                            let name = if lang.has("diagram.color_sc2.choosePart") {
                                lang.f("diagram.color_sc2.choosePart", &[("part", &f.label)])
                            } else {
                                format!("{} {}", lang.t("catalogPreset.choose"), f.label)
                            };
                            let response = widgets::icon_button_id(ui, well_id, rect, "circle-dot", &name, t.icon, t.hover);
                            response.widget_info(|| {
                                let mut info = egui::WidgetInfo::labeled(egui::Role::Button, true, name.clone());
                                info.current_text_value = Some(resolved.hex.clone());
                                info
                            });
                            ui.painter().rect(
                                rect.shrink(2.0),
                                CornerRadius::same(2),
                                resolved.color,
                                Stroke::new(1.0, t.control_border),
                                StrokeKind::Inside,
                            );
                            if resolved.invalid {
                                ui.painter().line_segment([rect.left_top(), rect.right_bottom()], Stroke::new(1.5, t.error));
                            }
                            let active =
                                ui.data(|d| d.get_temp::<String>(diagram::colour_active_id(opened))).as_deref() == Some(f.key.as_str());
                            if active {
                                ui.data_mut(|d| d.insert_temp(well_id.with("rect"), rect));
                            }
                            if response.clicked() {
                                response.request_focus();
                                ui.data_mut(|d| {
                                    d.insert_temp(diagram::colour_active_id(opened), f.key.clone());
                                    d.insert_temp(well_id.with("focus"), true);
                                    d.insert_temp(well_id.with("rect"), rect);
                                    d.insert_temp(well_id.with("armed"), false);
                                });
                            }
                        });
                    } else {
                        // Other colour fields keep their original read-only preview.
                        let swatch = hex_colour(text).or_else(|| f.hint.as_deref().and_then(|h| h.split_whitespace().find_map(hex_colour)));
                        form_row(ui, id, label_w, CONTROL_MIN, letter.as_deref(), &f.label, |ui, label| {
                            let width = ui.available_width() - if swatch.is_some() { 24.0 } else { 0.0 };
                            left = ui.add(egui::TextEdit::singleline(text).id(id).desired_width(width)).labelled_by(label).lost_focus();
                            if let Some(colour) = swatch {
                                let (rect, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                                ui.painter().rect(rect, CornerRadius::same(3), colour, Stroke::new(1.0, t.border), StrokeKind::Inside);
                            }
                        });
                    }
                    // An instant text acts once the typing is done: Tab, Enter or a click away.
                    if left && f.behaviour == Behaviour::Instant && text.trim() != f.value.trim() {
                        events.push(FormEvent::Instant(f.key.clone(), text.clone()));
                    }
                }
                Kind::Table { columns, rows } => {
                    // An instant table picks a row: its value is the picked row.
                    let pick = (f.behaviour == Behaviour::Instant).then(|| f.value.parse().ok());
                    let cmd_id = app.panel().map(|p| p.cmd).unwrap_or("");
                    // Belt lengths stack too, when their last column would leave the panel.
                    let check = (is_check_cmd(cmd_id) || cmd_id == "chain").then_some((cmd_id, f.key.as_str(), form));
                    if let Some(row) = form_table(ui, columns, rows, pick, check) {
                        events.push(FormEvent::Instant(f.key.clone(), row.to_string()));
                    }
                }
                Kind::Plot { x, y, series } if f.key == "steering_plot" => {
                    if !diagram::show_steering_plot(app, ui) {
                        form_plot(ui, lang, &f.label, x, y, series, false);
                    }
                }
                Kind::Plot { x, y, series } => {
                    let cnc = app.panel().is_some_and(|panel| panel.cmd == "cnc");
                    form_plot(ui, lang, &f.label, x, y, series, cnc);
                }
                Kind::Svg { svg, height } if f.key == crate::forms::confronta::PHOTO_PICKER_FIELD => {
                    photo_point = crate::forms::compare_door::draw_photo_picker(app, ui, &f.label, svg, *height);
                }
                Kind::Svg { svg, height } => {
                    if f.key == "tube_sheet" {
                        form_notes(ui, &t, &form.notes);
                    }
                    let placed =
                        form_svg(ui, app.engine.svg_options(), &f.label, svg, *height, f.key == crate::forms::genera::APPEARANCE_PREVIEW);
                    if f.key == "template" && crate::forms::componenti::deferred::module_here() {
                        if let Some(rect) = placed {
                            if ui.interact(rect, id.with("z"), Sense::click()).clicked() {
                                events.push(FormEvent::Action("zoom_preview".into()));
                            }
                        }
                    }
                }
                Kind::PanelDiagram(_) => (),
                Kind::Diagram { svg, height, marks } => {
                    if let Some(img) = form_svg(ui, app.engine.svg_options(), &f.label, svg, *height, false) {
                        let linked = |letter| form.fields.iter().position(|f| f.letter == Some(letter) && f.enabled);
                        // Only the material drawing's rows are pickers with their own widget id.
                        let target = |index: usize| match f.key.as_str() {
                            "mm.drawing" => frame_input_id(ui, opened, &form.fields[index]),
                            _ => Id::NULL.with(("form-field", &form.fields[index].key)),
                        };
                        let profile = f.key == "body_guide";
                        let marked = || marks.iter().filter_map(|&(letter, _)| Some((letter, linked(letter)?)));
                        let mut active = if profile {
                            ui.memory(|m| marked().find(|&(letter, index)| m.has_focus(target(index)) || m.has_focus(id.with(letter))))
                                .or_else(|| {
                                    marked().find(|&(_, index)| {
                                        ui.ctx().read_response(target(index)).is_some_and(|r| r.enabled() && r.hovered())
                                    })
                                })
                        } else {
                            None
                        };
                        let mut hover = None;
                        for &(letter, [x, y]) in marks {
                            let Some(index) = linked(letter) else { continue };
                            let center = img.min + vec2(x * img.width(), y * img.height());
                            let draggable = f.key == "sketch" && matches!(letter, 'W' | 'H');
                            let handle_name = if draggable && lang.has("diagram.tube_profile.drag_handle") {
                                lang.f("diagram.tube_profile.drag_handle", &[("field", &form.fields[index].label)])
                            } else {
                                form.fields[index].label.clone()
                            };
                            let response = badge(
                                ui,
                                id.with(letter),
                                img,
                                center,
                                (&letter.to_string(), &handle_name, true),
                                if profile { active == Some((letter, index)) } else { ui.memory(|m| m.has_focus(target(index))) },
                                draggable,
                            );
                            if draggable && (response.dragged() || response.drag_stopped()) {
                                resize = section::resize(app, ui, &response, letter, index);
                            }
                            if response.clicked() {
                                focus_next_frame(app, ui, index);
                            }
                            if profile && response.hovered() {
                                hover = Some((letter, index));
                            }
                        }
                        if profile {
                            active = active.or(hover);
                            let mut caption_height: f32 = 0.0;
                            let mut caption = None;
                            for (_, index) in marked() {
                                let Some(hint) = &form.fields[index].hint else { continue };
                                let galley =
                                    ui.painter().layout(hint.clone(), theme::font(size::FONT_SMALL), t.text_dim, ui.available_width());
                                caption_height = caption_height.max(galley.size().y);
                                if active.is_some_and(|(_, active)| active == index) {
                                    caption = Some(galley);
                                }
                            }
                            let (space, _) = ui.allocate_exact_size(vec2(ui.available_width(), caption_height), Sense::hover());
                            if let Some(caption) = caption {
                                let rect = Rect::from_min_size(space.min, caption.size());
                                if ui.clip_rect().contains_rect(rect) {
                                    ui.interact(rect, id.with("method"), Sense::hover())
                                        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, caption.text()));
                                    ui.painter().galley(rect.min, caption, t.text_dim);
                                }
                            }
                        }
                    }
                }
                Kind::Button => {
                    ui.add_space(4.0);
                    let enabled = f.enabled && (f.key != "edit_profile" || !app.panel_pending());
                    // The studies' button comes with its line above and a finger-sized height.
                    let numbers = f.key == crate::forms::studi::NUMBERS;
                    let button = if form.bench || numbers { widgets::bench_button } else { widgets::wide_button };
                    let lock_reason = (form.diagram == Some("add_tube") && f.key == "unlock")
                        .then(|| lang.t("extraTube.locked"))
                        .or(numbers.then_some(f.value.as_str()))
                        .map(|text| ui.label(egui::RichText::new(text).color(t.text)));
                    let button = button(ui, &f.label, enabled);
                    input_id = button.id;
                    if let Some(reason) = lock_reason {
                        ui.ctx().accesskit_node_builder(button.id, |n| n.push_described_by(reason.id.accesskit_id()));
                    }
                    // Not from a tube picker in use: it would scroll the list from under it.
                    if focus_retry && f.key == "parts.retry" && !picking_tube(ui, opened, form) {
                        button.request_focus();
                    }
                    if f.key == "zoom_preview" && app.panel().is_some_and(|p| p.sel.contains_key("z_ret")) {
                        button.request_focus();
                    }
                    if f.key == "pack_cancel" {
                        ui.ctx()
                            .accesskit_node_builder(button.id, |n| n.set_label(format!("{} — {}", f.label, lang.t("miter.pack.download"))));
                    }
                    if button.clicked() {
                        events.push(FormEvent::Action(f.key.clone()));
                    }
                    ui.add_space(4.0);
                }
            });
        };
        if aside == Some(i) {
            widgets::beside_fields(ui, &mut row);
        } else {
            row(ui);
        }
        // The badges of the material drawing light up with their rows, too; the front
        // pickers are known so that the phone's drawing can leave a rear row for them.
        if (frame || f.key.starts_with("mm.") || f.key.starts_with("mat.")) && matches!(f.kind, Kind::Check | Kind::Choice(_)) {
            ui.data_mut(|d| d.insert_temp(Id::NULL.with(("frame-input", opened, &f.key)), input_id));
            // A tap opens a list without taking the focus: the drawing follows it too.
            if (f.key.starts_with("mm.") || f.key.starts_with("mat.")) && ui.ctx().read_response(input_id).is_some_and(|r| r.clicked()) {
                ui.data_mut(|d| d.insert_temp(Id::NULL.with(("pinned-tube", opened)), f.key.clone()));
                ui.ctx().request_repaint();
            }
        }
        if f.key == "handlebar_kind" && *text != f.value && lang.has("diagram.handlebar.pending") {
            ui.label(egui::RichText::new(lang.t("diagram.handlebar.pending")).size(size::FONT_SMALL).color(t.text));
        }
        if f.key == "post_kind" && *text != f.value && lang.has("diagram.seatpost.pending") {
            ui.label(egui::RichText::new(lang.t("diagram.seatpost.pending")).size(size::FONT_SMALL).color(t.text));
        }
        if form.diagram == Some("tube_profile")
            && f.key == "reference"
            && *text != f.value
            && lang.has("diagram.tube_profile.pending_reference")
        {
            ui.label(egui::RichText::new(lang.t("diagram.tube_profile.pending_reference")).size(size::FONT_SMALL).color(t.text));
        }
        for (index, caption) in drawing.into_iter().flat_map(|d| d.datum.into_iter().chain(d.focused_datum)) {
            let matches = if form
                .diagram
                .is_some_and(|id| id.starts_with("beam") || matches!(id, "guide_photo" | "check_steering-mounted" | "check_inspection"))
            {
                row_letter.is_some() && row_letter == effective_field_letter(form, &[], index, &form.fields[index])
            } else {
                index == i
            };
            if matches && ui.ctx().has_accesskit_node(input_id) && ui.ctx().has_accesskit_node(caption) {
                ui.ctx().accesskit_node_builder(input_id, |n| n.push_described_by(caption.accesskit_id()));
            }
        }
        let colour_error =
            colour_row.as_ref().filter(|resolved| resolved.invalid && f.error.is_none()).map(|_| lang.t("appearance_hex_help"));
        if panel_error_field == Some(i) && panel_error.is_some() && f.error.is_none() {
            mark_refused(ui, input_id);
        }
        if let Some(reason) = f.error.as_deref().or(colour_error) {
            let error = ui.label(egui::RichText::new(reason).size(size::FONT_SMALL).color(t.error));
            if f.key == "slider_position_mm" {
                if let Kind::Number { min: Some(b), max: Some(c), .. } = f.kind {
                    let (key, stop) = if crate::forms::parse(units, crate::forms::Unit::Mm, text).is_some_and(|n| n > c) {
                        ("slide.rearward", c)
                    } else {
                        ("slide.forward", b)
                    };
                    if widgets::wide_button(ui, lang.t(key), true).clicked() {
                        *text = units.show(stop).to_string();
                        events.push(FormEvent::Apply(None));
                    }
                }
            }
            if ui.ctx().has_accesskit_node(input_id) && ui.ctx().has_accesskit_node(error.id) {
                ui.ctx().accesskit_node_builder(input_id, |n| {
                    n.set_invalid(egui::accesskit::Invalid::True);
                    n.push_described_by(error.id.accesskit_id());
                });
            }
        }
        let live_hint = if let Some(resolved) = &colour_row {
            resolved.hint.clone()
        } else if app.panel().is_some_and(|p| p.cmd == "derailleurs") && f.letter.is_some() {
            let front = form.diagram == Some("derailleur_front");
            let family = draft_value(form, &draft, "family").unwrap_or("none");
            let cage_on = draft_value(form, &draft, "show_cage") != Some("false");
            let single_ring = !app.doc().drawing.scene["drivetrain"]["parameters"]["chainrings"].as_array().is_some_and(|a| a.len() >= 2);
            crate::forms::trasmissione::derailleur_row_hint(app.lang(), front, family, cage_on, single_ring, &f.key)
        } else {
            f.hint.clone()
        };
        if let Some(h) = &live_hint {
            let hint = ui.label(egui::RichText::new(h).size(size::FONT_SMALL).color(t.text_dim));
            if ui.ctx().has_accesskit_node(input_id) && ui.ctx().has_accesskit_node(hint.id) {
                ui.ctx().accesskit_node_builder(input_id, |n| n.push_described_by(hint.id.accesskit_id()));
            }
            ui.add_space(4.0);
        }
        // A row the form points to (the first problem, a preview) comes into view.
        if focus == Some(i) {
            let row = Rect::from_x_y_ranges(ui.max_rect().x_range(), top..=ui.cursor().top());
            // An expanded phone diagram can leave less room than the selector and its hint.
            // Scroll the control itself into view so it remains tappable.
            let control = input_rect.or_else(|| ui.ctx().read_response(input_id).map(|r| r.rect));
            let target = control.unwrap_or(row);
            // A material row on a phone is read with what is written under it.
            if wide && app.panel().is_some_and(|p| p.cmd == "material") {
                let top = target.top() - 4.0;
                let bottom = row.bottom().min(top + ui.clip_rect().height() - 8.0);
                ui.scroll_to_rect(Rect::from_x_y_ranges(target.x_range(), top..=bottom), None);
            } else {
                ui.scroll_to_rect(target, Some(egui::Align::Center));
            }
            if pinned && row.height() <= ui.clip_rect().height() && !ui.clip_rect().y_range().contains(row.center().y) {
                focus_next_frame(app, ui, i);
            }
            if (!driving || f.enabled) && ui.clip_rect().is_positive() {
                let clip = ui.clip_rect();
                let visible =
                    input_rect.map_or_else(|| clip.intersects(row), |rect| rect.top() >= clip.top() && rect.bottom() <= clip.bottom());
                if visible {
                    // Asking again for a field that has the focus would drop its hold on the arrow
                    // keys for one frame: the next ← would leave the field.
                    // The focused row can add a caption above the body: look once more. Then
                    // the focus is taken back from another control (a closing question
                    // returns it to what opened it), but not from nowhere, where Escape left it.
                    let recheck = recheck_id(opened);
                    let again = ui.data_mut(|d| d.remove_temp::<usize>(recheck)) == Some(i);
                    let elsewhere = ui.memory(|m| m.focused().is_some_and(|id| id != input_id));
                    if (!again && !ui.memory(|m| m.has_focus(input_id))) || (again && elsewhere) {
                        ui.memory_mut(|m| m.request_focus(input_id));
                        if !again {
                            ui.data_mut(|d| d.insert_temp(recheck, i));
                            focus_next_frame(app, ui, i);
                        }
                    }
                    ui.ctx().request_repaint();
                } else {
                    focus_next_frame(app, ui, i);
                }
            }
        }
    }
    if let Some(first) = visible_study_row {
        let key = Id::NULL.with(("study-visible-row", opened));
        if ui.data(|d| d.get_temp::<usize>(key)) != Some(first) {
            ui.data_mut(|d| d.insert_temp(key, first));
            ui.ctx().request_repaint();
        }
    }
    // Bring a newly focused form control into view, without following a canvas bend handle.
    // `scroll_to_me(None)` only scrolls the control's nearest edge into the viewport, so a
    // control below a short scroll viewport (the 390x844 stay sheet with the schematic
    // open) would show just its top border. When the control sits inside the scroll
    // content and extends below the visible clip, center it instead so it is fully
    // visible. Controls above the clip (the pinned schematic) keep the original `None`.
    // The panel itself takes the focus when it opens: it fills the view, nothing to scroll to.
    let clip = ui.clip_rect();
    if let Some(r) = ui
        .memory(|m| m.focused())
        .and_then(|id| ui.ctx().read_response(id))
        // A list open over the panel is another layer: its rows scroll the list, never what is behind it.
        .filter(|r| r.gained_focus() && r.layer_id == ui.layer_id())
        .filter(|r| !fills_view(r.rect, clip))
    {
        let below_viewport = r.layer_id == ui.layer_id() && r.rect.top() >= clip.top() && r.rect.bottom() > clip.bottom();
        r.scroll_to_me(if below_viewport { Some(egui::Align::Center) } else { None });
    }
    let plan_clearances = app.panel().and_then(|p| crate::forms::tubi::plan::family(p.cmd)).filter(|_| form.notes.iter().any(String::is_empty));
    if let Some(family) = plan_clearances {
        ui.add_space(6.0);
        crate::workspace::plan_door::panel_clearances(app, ui, family);
        if !events.is_empty() {
            ui.ctx().request_repaint();
        }
    }
    if bend_drag {
        return; // The preview fields never become unapplied form edits.
    }
    if let Some((index, value)) = resize {
        draft[index] = value;
    }
    if sketch.is_some() {
        section::sync_fields(app, form, &mut draft);
    }
    if app.panel().is_some_and(|p| p.cmd == "colours") {
        diagram::colour_popup(app, ui, form, &mut draft, opened);
    }
    if let Some(p) = app.panel_mut() {
        p.sel.remove("z_ret");
        // A new chain mode turns boxes off, so it answers any refusal there. In the slider
        // and miter-pack panels any edit does, unless the refusal is of one box: that one,
        // as every other, is left to `typed`.
        let mode = form.fields.iter().position(|f| f.key == "mode");
        let new_mode = p.cmd == "chain" && mode.is_some_and(|i| p.draft.get(i) != draft.get(i));
        let pack = form.field("pack").is_some();
        let one_box = p.failed.as_ref().is_some_and(|f| f.boxed);
        if p.draft != draft && (new_mode || (slider || pack) && !one_box) {
            p.error = None;
        }
        if pack && p.draft != draft {
            p.sel.remove("pack_status");
        }
    }
    app.typed(draft);
    if let Some((old_ref, new_ref)) = shoe_ref_change {
        crate::forms::ciclista::on_shoe_reference_change(app, form, &old_ref, &new_ref);
    }
    if let Some(pixel) = photo_point {
        crate::forms::compare_door::pick_photo_point(app, pixel);
    }
    if form.field("tube_sheet").is_none() {
        for note in form.notes.iter().filter(|note| plan_clearances.is_none() || !note.is_empty()) {
            form_notes(ui, &t, std::slice::from_ref(note));
        }
    }
    if gear_grid && dimensions_first {
        if let Some(action) = crate::forms::trasmissione::draw_grid(app, ui) {
            events.push(FormEvent::Action(action));
        }
    }
    for e in events {
        match e {
            FormEvent::Select(k, v) => {
                app.choose_form_selector(&k, v);
                if let Some(idx) = select_focus.filter(|_| app.panel().is_some_and(|p| is_check_cmd(p.cmd))) {
                    focus_next_frame(app, ui, idx);
                }
            }
            FormEvent::Instant(k, v) if k == crate::forms::esporta::COCKPIT_SHORTCUTS => app.run_command(&v, ui.ctx()),
            FormEvent::Instant(k, v) => app.form_instant(&k, &v),
            FormEvent::Action(k) => app.choose_form_action(&k),
            FormEvent::Preview => {
                crate::workspace::plan_door::preview_stay_numeric(app);
            }
            FormEvent::SpecialFlush => {
                if let Some(panel) = app.panel_mut().filter(|p| p.cmd == "special") {
                    panel.special_flush = true;
                }
            }
            FormEvent::Apply(_) if app.panel().is_some_and(|p| p.cmd == "special") => {}
            FormEvent::Apply(from) if !app.pending_repair && app.panel().is_some_and(|p| p.cmd == "add_tube") => {
                let key = Id::NULL.with(("panel-submitted", opened));
                if let Some(i) = from {
                    ui.data_mut(|d| d.insert_temp(key, i));
                } else {
                    ui.data_mut(|d| d.remove_temp::<usize>(key));
                }
                if app.apply_panel() {
                    crate::workspace::close_add_tube(app, ui.ctx());
                }
                ui.data_mut(|d| d.remove_temp::<usize>(key));
            }
            // Behind the colour wait modal no form event may commit (post-check MUST 03).
            FormEvent::Apply(_) if crate::forms::diagram::colour_wait_active(app, ui.ctx(), opened) => {}
            FormEvent::Apply(from) => {
                let key = Id::NULL.with(("panel-submitted", opened));
                if let Some(i) = from {
                    ui.data_mut(|d| d.insert_temp(key, i));
                } else {
                    ui.data_mut(|d| d.remove_temp::<usize>(key));
                }
                apply_form_panel(app, Some(form));
                ui.data_mut(|d| d.remove_temp::<usize>(key));
            }
        }
    }
}

fn form_notes(ui: &mut Ui, t: &Tokens, notes: &[String]) {
    for note in notes {
        ui.add_space(6.0);
        ui.label(egui::RichText::new(note).size(size::FONT_SMALL).color(t.text_dim));
    }
}

fn bind_nbsp<'a>(bind_nums: bool, text: &'a str, out: &'a mut String) -> &'a str {
    if !bind_nums || !text.contains(' ') {
        return text;
    }
    out.clear();
    let mut prev = "";
    for tok in text.split(' ') {
        if !out.is_empty() {
            let p = prev.as_bytes();
            let bind = (p.len() <= 3 && prev != "·" && !p.iter().any(u8::is_ascii_alphanumeric))
                || (tok.len() <= 2 && tok != "·" && p.last().is_some_and(u8::is_ascii_digit));
            out.push(if bind { '\u{00a0}' } else { ' ' });
        }
        out.push_str(tok);
        prev = tok;
    }
    out
}

/// A read-only results table in the panel's width (§3.7): the first column left,
/// the others right-aligned. Columns keep their natural width when the table fits;
/// otherwise they give up room down to their longest word and the text wraps. Only
/// when even that is too wide does the table scroll sideways (or, for SC2-3 check
/// tables, reflow into full-body-size labelled stacked rows so no column clips).
/// With `pick`, the rows are buttons and the picked one is highlighted;
/// returns the row clicked.
fn form_table(
    ui: &mut Ui,
    columns: &[String],
    rows: &[Vec<String>],
    pick: Option<Option<usize>>,
    check: Option<(&str, &str, &crate::forms::Form)>,
) -> Option<usize> {
    const GAP: f32 = 12.0;
    const LETTER: f32 = 24.0;
    let t = theme::tokens(ui.ctx());
    let count = rows.iter().map(Vec::len).chain([columns.len()]).max().unwrap_or(0);
    if count == 0 {
        return None;
    }
    let is_check = check.is_some();
    let (head, body) = (theme::font(size::FONT_SMALL), theme::font(size::FONT_BODY));
    let width = |text: &str, font: &egui::FontId| ui.painter().layout_no_wrap(text.to_owned(), font.clone(), t.text).size().x;
    let (mut natural, mut least) = (vec![0.0f32; count], vec![0.0f32; count]);
    let mut tmp = String::new();
    let lines = std::iter::once((columns, &head)).chain(rows.iter().map(|r| (r.as_slice(), &body)));
    for (line, font) in lines {
        for (i, text) in line.iter().enumerate() {
            let s = bind_nbsp(is_check, text, &mut tmp);
            natural[i] = natural[i].max(width(s, font));
            let word = s.split(' ').map(|w| width(w, font)).fold(0.0, f32::max);
            least[i] = least[i].max(word);
        }
    }
    let kind: u8 = match check {
        Some(("inspection", "readings", _)) => 1,
        Some(("uci", "rules", _)) => 2,
        _ => 0,
    };
    let compat = check.filter(|(cmd, _, _)| *cmd == "drive_compat").map(|(_, _, form)| crate::forms::trasmissione::compat_marks(form));
    if kind != 0 || compat.is_some() {
        natural[0] += LETTER + GAP;
        least[0] += LETTER + GAP;
    }
    let room = ui.available_width() - GAP * (count - 1) as f32;
    let sum = |w: &[f32]| w.iter().sum::<f32>();
    let fits = sum(&least) <= room;
    let widths: Vec<f32> = if sum(&natural) <= room {
        natural.clone()
    } else if fits {
        // Shrink each column in proportion to the room it can give up.
        let spare = sum(&natural) - sum(&least);
        let cut = (sum(&natural) - room) / spare.max(1.0);
        natural.iter().zip(&least).map(|(n, l)| n - (n - l) * cut).collect()
    } else {
        least.clone()
    };
    let row_letter = |n: usize| -> Option<char> {
        match (kind, n) {
            (1, 0..=7) | (2, 0..=10) => Some((b'A' + n as u8) as char),
            (2, 11..=15) => Some((b'P' + (n - 11) as u8) as char),
            (2, 16..=19) => Some((b'L' + (n - 16) as u8) as char),
            _ => None,
        }
    };
    let drive_compat_narrow = check.map(|(cmd, _, _)| cmd == "drive_compat").unwrap_or(false) && ui.available_width() < 520.0;
    let stacked_cold = (!fits && pick.is_none() && is_check) || drive_compat_narrow;
    if stacked_cold {
        if let Some((cmd, key, form)) = check {
            // Compatibility keeps the startup renderer so deferred loading cannot move row focus.
            if cmd != "drive_compat" && diagram::stacked_table(ui, cmd, key, form, columns, rows) {
                return None;
            }
        }
    }
    let draw = |ui: &mut Ui| -> Option<usize> {
        ui.ctx().accesskit_node_builder(ui.unique_id(), |node| {
            node.set_role(egui::Role::Table);
            node.set_column_count(columns.len());
            node.set_row_count(if stacked_cold { rows.len() } else { rows.len() + 1 });
        });
        // One Row node per line; a pickable line also says whether it is the pick.
        let table_row = |ui: &Ui, index, selected: Option<bool>| {
            ui.ctx().accesskit_node_builder(ui.unique_id(), |node| {
                node.set_role(egui::Role::Row);
                node.set_row_index(index);
                if let Some(selected) = selected {
                    node.set_selected(selected);
                }
            });
        };
        let cell =
            |ui: &mut Ui, i: usize, a11y: &str, rich: egui::RichText, role, mark: Option<&crate::forms::trasmissione::CompatMark<'_>>| {
                let w = if stacked_cold {
                    // Constrain to the visible clip width so long localized strings
                    // wrap inside the panel instead of overflowing its right edge.
                    ui.available_width().min(ui.clip_rect().width()).max(1.0)
                } else {
                    widths[i]
                };
                let align = if i == 0 || stacked_cold { egui::Align::Min } else { egui::Align::Max };
                ui.allocate_ui_with_layout(vec2(w, 0.0), egui::Layout::top_down(align), |ui| {
                    ui.set_width(w);
                    if let Some(mark) = mark {
                        ui.horizontal_top(|ui| {
                            let (rect, _) = ui.allocate_exact_size(vec2(LETTER, 24.0), Sense::hover());
                            let id = crate::forms::trasmissione::compat_row_id(mark.row);
                            let letter = mark.letter.to_string();
                            let response = badge_with(ui, id, rect, rect.center(), (&letter, a11y, true), false, false, true);
                            if response.clicked() {
                                response.request_focus();
                            }
                            // A diagram chip tap stores the target row id; scroll it into view
                            // and move keyboard focus to the row button once it is visible.
                            // Persist across frames: DialogFocus::begin can reclaim focus when
                            // the modal layer changes, so re-request until focus sticks.
                            let scroll_to = ui.data(|d| d.get_temp::<Option<Id>>(egui::Id::NULL.with("drive-compat-scroll-to"))).flatten();
                            if scroll_to == Some(id) {
                                ui.scroll_to_rect(response.rect, Some(egui::Align::Center));
                                response.request_focus();
                                ui.data_mut(|d| d.remove_temp::<Option<Id>>(egui::Id::NULL.with("drive-compat-scroll-to")));
                                ui.data_mut(|d| d.insert_temp(egui::Id::NULL.with("drive-compat-focus-persist"), Some((id, 4u8))));
                            }
                            // Re-request focus on the persisted row while it is being rendered.
                            let persist =
                                ui.data(|d| d.get_temp::<Option<(Id, u8)>>(egui::Id::NULL.with("drive-compat-focus-persist"))).flatten();
                            if let Some((persist_id, frames)) = persist {
                                if persist_id == id {
                                    response.request_focus();
                                    if frames > 1 {
                                        ui.data_mut(|d| {
                                            d.insert_temp(egui::Id::NULL.with("drive-compat-focus-persist"), Some((id, frames - 1)))
                                        });
                                    } else {
                                        ui.data_mut(|d| {
                                            d.remove_temp::<Option<(Id, u8)>>(egui::Id::NULL.with("drive-compat-focus-persist"))
                                        });
                                    }
                                }
                            }
                            let caption = ui.data(|d| d.get_temp::<Id>(crate::forms::trasmissione::compat_caption_id(mark.row)));
                            if let Some(caption) = caption.filter(|caption| ui.ctx().has_accesskit_node(*caption)) {
                                ui.ctx().accesskit_node_builder(response.id, |node| {
                                    node.push_described_by(caption.accesskit_id());
                                });
                            }
                            let label_w = (w - LETTER - GAP).max(1.0);
                            ui.allocate_ui_with_layout(vec2(label_w, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                                ui.set_width(label_w);
                                let label = ui.add(egui::Label::new(rich).wrap());
                                ui.ctx().accesskit_node_builder(label.id, |node| {
                                    node.set_role(role);
                                    node.set_label(a11y);
                                    node.set_column_index(i);
                                });
                            });
                        });
                    } else {
                        let label = ui.add(egui::Label::new(rich).wrap());
                        ui.ctx().accesskit_node_builder(label.id, |node| {
                            node.set_role(role);
                            node.set_label(a11y);
                            node.set_column_index(i);
                        });
                        if !fits && !stacked_cold && !a11y.is_empty() {
                            label.on_hover_text(a11y);
                        }
                    }
                });
            };
        ui.spacing_mut().item_spacing = vec2(GAP, 4.0);
        let mut nb = String::new();
        if !stacked_cold {
            ui.horizontal_top(|ui| {
                table_row(ui, 0, None);
                for (i, c) in columns.iter().enumerate() {
                    cell(ui, i, c, egui::RichText::new(c).size(size::FONT_SMALL).color(t.text_dim), egui::Role::ColumnHeader, None);
                }
            });
        }
        let mut clicked = None;
        let mut buf = String::new();
        let row_layout =
            if stacked_cold { egui::Layout::top_down(egui::Align::Min) } else { egui::Layout::left_to_right(egui::Align::Min) };
        for (n, row) in rows.iter().enumerate() {
            let stripe = ui.painter().add(egui::Shape::Noop);
            let ch = row_letter(n);
            let line = ui.with_layout(row_layout, |ui| {
                table_row(ui, if stacked_cold { n } else { n + 1 }, pick.map(|p| p == Some(n)));
                for (i, text) in row.iter().enumerate() {
                    let s = bind_nbsp(is_check, text, &mut nb);
                    if stacked_cold && i > 0 && s.is_empty() {
                        continue;
                    }
                    buf.clear();
                    let start = if stacked_cold {
                        buf.push_str(columns.get(i).map_or("", String::as_str));
                        buf.push_str(":\u{00a0}");
                        if i == 0 { buf.len() } else { 0 }
                    } else {
                        0
                    };
                    if let (0, Some(l)) = (i, ch) {
                        buf.push(l);
                        buf.push_str(" · ");
                    }
                    let (vis, a11y) = if buf.is_empty() {
                        (s, s)
                    } else {
                        buf.push_str(s);
                        (&buf[start..], buf.as_str())
                    };
                    let mark = if i == 0 { compat.as_ref().and_then(|marks| marks.iter().find(|mark| mark.row == n)) } else { None };
                    cell(ui, i, a11y, egui::RichText::new(vis).size(size::FONT_BODY), egui::Role::Cell, mark);
                }
            });
            let r = line.response.rect.expand2(vec2(4.0, 2.0));
            let fill = if pick == Some(Some(n)) {
                t.accent_soft
            } else if n % 2 == 0 {
                ui.visuals().faint_bg_color
            } else {
                Color32::TRANSPARENT
            };
            ui.painter().set(stripe, egui::Shape::rect_filled(r, CornerRadius::same(2), fill));
            if pick.is_some() {
                let hit = ui.interact(r, ui.scope_id().with(("row", n)), Sense::click());
                // The line itself is the Row above: its click area is a toggle button.
                hit.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, pick == Some(Some(n)), row.join(" · ")));
                if hit.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if hit.has_focus() {
                    ui.painter().rect_stroke(r, CornerRadius::same(2), Stroke::new(2.0, t.accent), StrokeKind::Inside);
                }
                if hit.clicked() {
                    clicked = Some(n);
                }
            }
        }
        clicked
    };
    let clicked = if fits || stacked_cold {
        ui.vertical(|ui| draw(ui)).inner
    } else {
        use egui::scroll_area::ScrollBarVisibility;
        // egui keeps the bar at the edge of the view: over the fields, while the table is still below.
        let below = ui.cursor().top() >= ui.clip_rect().bottom();
        egui::ScrollArea::horizontal()
            .id_salt(ui.next_auto_id())
            .auto_shrink([false, true])
            .scroll_bar_visibility(if below { ScrollBarVisibility::AlwaysHidden } else { ScrollBarVisibility::AlwaysVisible })
            .show(ui, |ui| draw(ui))
            .inner
    };
    ui.add_space(6.0);
    clicked
}

const PLOT_HEIGHT: f32 = 150.0;

/// A read-only SVG preview in the active theme, across the panel width (Kind::Svg);
/// returns where the drawing landed.
pub(crate) fn form_svg(ui: &mut Ui, options: &usvg::Options<'_>, title: &str, svg: &str, height: f32, appearance: bool) -> Option<Rect> {
    let t = theme::tokens(ui.ctx());
    if !title.is_empty() {
        ui.label(egui::RichText::new(title).size(size::FONT_SMALL).color(t.text_dim));
    }
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), height.max(diagram::PICTURE_MIN)), Sense::hover());
    let p = ui.painter();
    p.rect(rect, CornerRadius::same(size::RADIUS_MD), t.drawing.bg, Stroke::new(1.0, t.border), StrokeKind::Inside);
    let inner = rect.shrink(4.0);
    let ppp = ui.ctx().pixels_per_point();
    let (w, h) = ((inner.width() * ppp).round() as u32, (inner.height() * ppp).round() as u32);
    let placed = match crate::preview::themed_texture(ui.ctx(), options, svg, [w, h], appearance) {
        Ok(tex) => {
            let size = tex.resolution_vec2() / ppp;
            let img = Rect::from_center_size(inner.center(), size);
            p.image(tex.id(), img, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), theme::TEXTURE_TINT);
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, title));
            Some(img)
        }
        Err(e) => {
            let g = p.layout(e.clone(), theme::font(size::FONT_SMALL), t.error, inner.width());
            p.galley(inner.center() - g.size() / 2.0, g, t.error);
            resp.on_hover_text(e);
            None
        }
    };
    // In its own column a low window needs this room for the text under the drawing.
    if widgets::drawing_column(ui).is_none() {
        ui.add_space(diagram::PICTURE_GAP);
    }
    placed
}

fn switch_keys(ui: &Ui, id: Id, selected: &mut &str, options: &[(&'static str, String)]) -> bool {
    let Some(cur) = options.iter().position(|(_, l)| ui.memory(|m| m.has_focus(id.with(l)))) else { return false };
    let n = options.len();
    let mut next = None;
    for (k, ni) in
        [(egui::Key::ArrowLeft, (cur + n - 1) % n), (egui::Key::ArrowRight, (cur + 1) % n), (egui::Key::Home, 0), (egui::Key::End, n - 1)]
    {
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, k)) {
            next = Some(ni);
            break;
        }
    }
    if let Some((val, lbl)) = next.and_then(|ni| options.get(ni)) {
        ui.memory_mut(|m| m.request_focus(id.with(lbl)));
        if *val != *selected {
            *selected = val;
            return true;
        }
    }
    false
}

/// The row whose focus [`form_panel`] looks at once more on the next frame.
fn recheck_id(opened: u64) -> Id {
    Id::NULL.with(("focus-recheck", opened))
}

pub(crate) fn forget_recheck(ctx: &egui::Context, opened: u64) {
    ctx.data_mut(|d| d.remove_temp::<usize>(recheck_id(opened)));
}

/// A badge click is also an outside click on its field. Let egui finish
/// processing it before the field takes focus.
fn focus_next_frame(app: &mut BikeCraftApp, ui: &Ui, index: usize) {
    if let Some(panel) = app.panel_mut() {
        panel.focus = Some(index);
        ui.ctx().request_repaint();
    }
}

/// A keyboard-accessible 24 pt target shared by the frame schematics and SVGs.
pub(crate) fn badge(
    ui: &Ui,
    id: Id,
    bounds: Rect,
    center: egui::Pos2,
    labels: (&str, &str, bool),
    focused: bool,
    draggable: bool,
) -> egui::Response {
    badge_with(ui, id, bounds, center, labels, focused, draggable, true)
}

/// [`badge`], which with `tab` off is not a Tab stop.
#[allow(clippy::too_many_arguments)]
pub(crate) fn badge_with(
    ui: &Ui,
    id: Id,
    bounds: Rect,
    center: egui::Pos2,
    (label, field, enabled): (&str, &str, bool),
    focused: bool,
    draggable: bool,
    tab: bool,
) -> egui::Response {
    badge_with_size(ui, id, bounds, center, (label, field, enabled), focused, draggable, tab, 24.)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn badge_with_size(
    ui: &Ui,
    id: Id,
    bounds: Rect,
    center: egui::Pos2,
    (label, field, enabled): (&str, &str, bool),
    focused: bool,
    draggable: bool,
    tab: bool,
    hit_size: f32,
) -> egui::Response {
    let t = theme::tokens(ui.ctx());
    let margin = vec2(hit_size / 2., hit_size / 2.).min(bounds.size() * 0.5);
    let c = center.clamp(bounds.min + margin, bounds.max - margin);
    let r = Rect::from_center_size(c, vec2(hit_size, hit_size));
    let sense = if !enabled {
        Sense::hover()
    } else if draggable {
        Sense::click_and_drag()
    } else {
        Sense::click()
    };
    let sense = if tab { sense } else { sense - Sense::FOCUSABLE };
    let resp = ui.interact(r, id, sense).on_hover_cursor(if !enabled {
        CursorIcon::Default
    } else if !draggable {
        CursorIcon::PointingHand
    } else if label == "W" {
        CursorIcon::ResizeHorizontal
    } else {
        CursorIcon::ResizeVertical
    });
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, format!("{label} — {field}")));
    let on = focused || resp.hovered();
    let p = ui.painter();
    let (fill, ink) = if enabled { t.badge_colors(on) } else { (t.field, t.text_dim) };
    p.circle_filled(c, 9.0, fill);
    if !enabled {
        p.circle_stroke(c, 9.0, Stroke::new(if on { 1.5 } else { 1.0 }, if on { t.text_dim } else { t.control_border }));
    }
    p.text(c, Align2::CENTER_CENTER, label, theme::font_semibold(size::FONT_SMALL), ink);
    if resp.has_focus() {
        p.circle_stroke(c, 11.0, Stroke::new(2.0, t.accent));
    } else if on {
        p.circle_stroke(c, 10.5, Stroke::new(1.5, t.accent));
    }
    resp
}

/// A read-only line chart in the panel's width: a framed plot, one line per
/// series, shared ink and legend entries for grouped lines, and the nearest
/// point's values on hover.
fn form_plot(ui: &mut Ui, lang: crate::i18n::Lang, title: &str, x: &str, y: &str, series: &[PlotSeries], reserve_y_labels: bool) {
    let t = theme::tokens(ui.ctx());
    let colours = [t.accent, t.warning, t.success, t.error, t.text_dim];
    let finite = |p: &&[f64; 2]| p[0].is_finite() && p[1].is_finite();
    let (mut x0, mut x1, mut y0, mut y1) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
    for p in series.iter().flat_map(|line| &line.points).filter(finite) {
        (x0, x1, y0, y1) = (x0.min(p[0]), x1.max(p[0]), y0.min(p[1]), y1.max(p[1]));
    }
    let small = theme::font(size::FONT_SMALL);
    if !title.is_empty() {
        ui.label(egui::RichText::new(title).size(size::FONT_SMALL).color(t.text_dim));
    }
    if !x0.is_finite() {
        ui.label(egui::RichText::new("—").size(size::FONT_SMALL).color(t.text_dim));
        return;
    }
    if x1 - x0 < 1e-9 {
        x1 = x0 + 1.0;
    }
    if y1 - y0 < 1e-9 {
        (y0, y1) = (y0 - 0.5, y1 + 0.5);
    }
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), PLOT_HEIGHT), Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, format!("{title}: {y} / {x}")));
    let plot = Rect::from_min_max(rect.min + vec2(2.0, 2.0), rect.max - vec2(2.0, 18.0));
    let painter = ui.painter_at(rect);
    painter.rect_stroke(plot, CornerRadius::same(size::RADIUS_SM), Stroke::new(1.0, t.border), StrokeKind::Inside);
    let band = if reserve_y_labels { ui.fonts_mut(|f| f.row_height(&small)) + 6.0 } else { 0.0 };
    let at = |p: &[f64; 2]| {
        pos2(
            plot.left() + ((p[0] - x0) / (x1 - x0)) as f32 * plot.width(),
            plot.bottom() - band - ((p[1] - y0) / (y1 - y0)) as f32 * (plot.height() - 2.0 * band),
        )
    };
    let mut legend = Vec::<usize>::new();
    let inks: Vec<_> = series
        .iter()
        .enumerate()
        .map(|(i, line)| {
            let group = line.group.and_then(|group| legend.iter().position(|&j| series[j].group == Some(group)));
            let entry = group.unwrap_or_else(|| {
                legend.push(i);
                legend.len() - 1
            });
            colours[entry % colours.len()]
        })
        .collect();
    let mut nearest: Option<(f32, usize, [f64; 2])> = None;
    let hover = resp.hover_pos();
    for (i, line) in series.iter().enumerate() {
        let colour = inks[i];
        let points = &line.points;
        let line: Vec<_> = points.iter().filter(finite).map(at).collect();
        match line.len() {
            0 => {}
            1 => {
                painter.circle_filled(line[0], 2.5, colour);
            }
            _ => {
                painter.add(egui::Shape::line(line, Stroke::new(1.5, colour)));
            }
        }
        if let Some(h) = hover {
            for p in points.iter().filter(finite) {
                let d = at(p).distance(h);
                if d < 14.0 && nearest.is_none_or(|(best, ..)| d < best) {
                    nearest = Some((d, i, *p));
                }
            }
        }
    }
    painter.text(pos2(plot.left(), plot.bottom() + 3.0), Align2::LEFT_TOP, lang.number(x0, 2), small.clone(), t.text_dim);
    painter.text(pos2(plot.center().x, plot.bottom() + 3.0), Align2::CENTER_TOP, x, small.clone(), t.text_dim);
    painter.text(pos2(plot.right(), plot.bottom() + 3.0), Align2::RIGHT_TOP, lang.number(x1, 2), small.clone(), t.text_dim);
    painter.text(plot.left_top() + vec2(4.0, 3.0), Align2::LEFT_TOP, format!("{} {y}", lang.number(y1, 2)), small.clone(), t.text_dim);
    painter.text(plot.left_bottom() + vec2(4.0, -3.0), Align2::LEFT_BOTTOM, lang.number(y0, 2), small, t.text_dim);
    if let Some((_, i, p)) = nearest {
        painter.circle_stroke(at(&p), 4.0, Stroke::new(1.5, inks[i]));
        let name = &series[i].name;
        let lead = if name.is_empty() { String::new() } else { format!("{name} · ") };
        resp.on_hover_text(format!("{lead}{x} {} · {y} {}", lang.number(p[0], 2), lang.number(p[1], 2)));
    }
    if legend.iter().any(|&i| !series[i].name.is_empty()) {
        ui.horizontal_wrapped(|ui| {
            for i in legend {
                let (swatch, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
                ui.painter().rect_filled(swatch.shrink(2.0), CornerRadius::same(2), inks[i]);
                ui.label(egui::RichText::new(&series[i].name).size(size::FONT_SMALL).color(t.text));
            }
        });
    }
    ui.add_space(6.0);
}

/// The height a form panel's body asks for (the panel scrolls past what fits).
fn form_height(form: &crate::forms::Form) -> f32 {
    let pinned = form.fields.iter().any(|f| matches!(f.kind, Kind::PanelDiagram(_)));
    let mut h = if pinned || form.diagram == Some("solve_modes") {
        DIAGRAM_HEIGHT + CAPTION_SPACE
    } else if form.schematic {
        SCHEMATIC_HEIGHT + 4.0
    } else {
        0.0
    };
    for f in &form.fields {
        if matches!(f.kind, Kind::Hidden) || form.window && f.key == WINDOW_APPLY {
            continue;
        }
        if f.key == crate::forms::trasmissione::GRID_FIELD {
            h += crate::forms::trasmissione::GRID_HEIGHT;
            continue;
        }
        h += match f.kind {
            Kind::PanelDiagram(_) => 0.0,
            Kind::Heading => 30.0,
            Kind::Info => 22.0,
            Kind::Button if form.bench => size::BENCH_HEIGHT + 8.0,
            Kind::Button => size::CONTROL_HEIGHT + 8.0,
            Kind::Table { ref rows, .. } => 22.0 * (rows.len() + 1) as f32 + 10.0,
            Kind::Plot { .. } => PLOT_HEIGHT + 2.0 * 22.0 + 6.0,
            Kind::Svg { height, .. } | Kind::Diagram { height, .. } => height + 22.0 + 10.0,
            _ => ROW_STEP,
        };
        if f.hint.is_some() {
            h += 36.0;
        }
    }
    h += if form.diagram.is_some() { REAR_DIAGRAM_HEIGHT + CAPTION_SPACE } else { 0.0 };
    h + (form.notes.len() + usize::from(form.deferred.as_ref().is_some_and(|(failed, _)| *failed))) as f32 * 44.0
}

/// `#RRGGBB` (trailing punctuation ignored) as a colour.
fn hex_colour(text: &str) -> Option<Color32> {
    let hex = text.trim().trim_end_matches(['.', ',', ')', ';']).strip_prefix('#')?;
    (hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit())).then(|| Color32::from_hex(&format!("#{hex}")).ok()).flatten()
}

/// The least room a box (number, choice, text) keeps beside its label.
const CONTROL_MIN: f32 = 96.0;
/// The room a lone checkbox takes at the end of its row.
const CHECK_WIDTH: f32 = 28.0;
/// Leave this much room for a control before wrapping its label.
const CONTROL_ROOM: f32 = 130.0;

/// The label column of a form: wide enough for the longest label of the rows
/// with a box beside them (number, choice, text), from `base` up to what leaves
/// the boxes [`CONTROL_ROOM`]. Labels that still do not fit wrap.
fn label_column(ui: &Ui, form: &crate::forms::Form, lettered: bool, base: f32) -> f32 {
    if ui.available_width() < widgets::STACK_BELOW {
        return base;
    }
    let font = theme::font(size::FONT_LABEL);
    let longest = form
        .fields
        .iter()
        .filter(|f| matches!(f.kind, Kind::Number { .. } | Kind::Choice(_) | Kind::Text))
        .map(|f| {
            let w = ui.painter().layout_no_wrap(f.label.clone(), font.clone(), theme::TEXTURE_TINT).size().x;
            // An unlettered row of a lettered form has the letter's room as well.
            if lettered && f.letter.is_none() { w - 24.0 } else { w }
        })
        .fold(0.0, f32::max);
    let badge = if lettered { 24.0 } else { 0.0 };
    let most = (ui.available_width() - badge - 6.0 - CONTROL_ROOM).max(base);
    (longest + 2.0).clamp(base, most)
}

/// A label–control row of the form panels: optional letter, the label wrapped in
/// its column, the control on the label's first line (keeping at least
/// `control_min`). A control taller than a row (a wrapped choice) grows the row.
fn form_row(ui: &mut Ui, id: Id, label_w: f32, control_min: f32, letter: Option<&str>, label: &str, add: impl FnOnce(&mut Ui, Id)) {
    let frame = widgets::row_label(ui, id, letter, false, label, label_w, control_min);
    let control = frame.control.shrink2(vec2(0.0, 1.0));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(control).layout(egui::Layout::left_to_right(egui::Align::Min)));
    child.spacing_mut().interact_size.y = control.height();
    add(&mut child, frame.label.id);
    let bottom = child.min_rect().bottom() + 1.0;
    frame.finish(ui, bottom);
    ui.add_space(ROW_STEP - size::ROW_HEIGHT);
}

/// The free place for a letter nearest to its `home`: one step right, one left,
/// then two, so on a small drawing it stays by its own tube.
fn free_beside(placed: &[egui::Pos2], home: egui::Pos2) -> egui::Pos2 {
    let (mut c, mut step) = (home, 24.0);
    while placed.iter().any(|q| q.distance(c) < 24.0) {
        c.x = home.x + step;
        step = if step > 0.0 { -step } else { 24.0 - step };
    }
    c
}

/// The panel's schematic of the real frame: ground points of the solved frame,
/// the form's members in the accent and its letters; returns the clicked field.
fn form_schematic(ui: &Ui, t: &Tokens, rect: Rect, scene: &serde_json::Value, form: &crate::forms::Form, opened: u64) -> Option<usize> {
    let p = ui.painter();
    p.rect(rect, CornerRadius::same(size::RADIUS_MD), t.drawing.bg, Stroke::new(1.0, t.border), StrokeKind::Inside);
    let gp = &scene["ground_points"];
    let pt = |k: &str| -> Option<[f32; 2]> { Some([gp[k][0].as_f64()? as f32, gp[k][2].as_f64()? as f32]) };
    let (Some(rear), Some(bb)) = (pt("rear_axle"), pt("bb")) else { return None };
    let front = pt("front_axle");
    let height =
        scene["ground_controls"]["bb_height"].as_f64().or_else(|| scene["metrics"]["bb_height_mm"].as_f64()).unwrap_or(270.0) as f32;
    let radius = (rear[1] + height).clamp(150.0, 450.0);
    // Bounds of the wheels and the frame, fitted with a margin; y up in the model.
    let mut lo = [rear[0] - radius, -height];
    let mut hi = [front.map_or(bb[0], |f| f[0]) + radius, rear[1] + radius];
    for k in ["head_top", "seat_top", "head_bottom"] {
        if let Some(q) = pt(k) {
            lo = [lo[0].min(q[0]), lo[1].min(q[1])];
            hi = [hi[0].max(q[0]), hi[1].max(q[1])];
        }
    }
    let inner = rect.shrink(10.0);
    let s = (inner.width() / (hi[0] - lo[0])).min(inner.height() / (hi[1] - lo[1]));
    let o = inner.center() - vec2((lo[0] + hi[0]) * 0.5 * s, -(lo[1] + hi[1]) * 0.5 * s);
    let at = |q: [f32; 2]| pos2(o.x + q[0] * s, o.y - q[1] * s);
    let ground = Stroke::new(1.0, t.drawing.dimension);
    p.line_segment([at([lo[0], -height]), at([hi[0], -height])], ground);
    for c in [Some(rear), front].into_iter().flatten() {
        p.circle_stroke(at(c), radius * s, Stroke::new(1.2, t.drawing.wheel));
    }
    let topo = &scene["effective_geometry"]["topology"];
    let mut members = vec![
        ("rear_axle", "bb"),
        ("bb", "seat_top"),
        ("head_top", "head_bottom"),
        ("rear_axle", "seat_stay_joint"),
        ("head_bottom", "fork_crown"),
        ("fork_crown", "front_axle"),
    ];
    if topo["omit_top_tube"] != true {
        members.push(("seat_top", "head_top"));
    }
    if topo["omit_down_tube"] != true {
        members.push(("bb", "head_bottom"));
    }
    for (a, b) in &members {
        if let (Some(qa), Some(qb)) = (pt(a), pt(b)) {
            p.line_segment([at(qa), at(qb)], Stroke::new(2.0, t.drawing.frame));
        }
    }
    for (a, b) in &form.highlight {
        if let (Some(qa), Some(qb)) = (pt(a), pt(b)) {
            p.line_segment([at(qa), at(qb)], Stroke::new(3.2, t.accent));
        }
    }
    let mut placed: Vec<egui::Pos2> = Vec::new();
    let mut clicked = None;
    for (i, f) in form.fields.iter().enumerate() {
        let (Some(letter), Some(anchor)) = (f.letter, f.anchor) else { continue };
        let c = match anchor {
            crate::forms::Anchor::Point(k) => pt(k).map(at),
            crate::forms::Anchor::Between(a, b) => pt(a).zip(pt(b)).map(|(qa, qb)| at([(qa[0] + qb[0]) * 0.5, (qa[1] + qb[1]) * 0.5])),
        };
        let Some(mut c) = c else { continue };
        c.y -= 12.0;
        c = free_beside(&placed, c).clamp(rect.min + vec2(12.0, 12.0), rect.max - vec2(12.0, 12.0));
        placed.push(c);
        let input = if f.key.starts_with("mat.") { frame_input_id(ui, opened, f) } else { Id::NULL.with(("form-field", &f.key)) };
        let focused = ui.memory(|m| m.has_focus(input));
        if badge(ui, Id::NULL.with(("form-letter", i)), rect, c, (&letter.to_string(), &f.label, true), focused, false).clicked() {
            clicked = Some(i);
        }
    }
    clicked
}

#[cfg(test)]
mod tests {
    #[test]
    fn cable_route_fields_follow_draft_type() {
        for axis in ["w0.x", "w0.y", "nw0.z"] {
            assert!(super::route_field_visible(axis, false));
            assert!(!super::route_field_visible(axis, true));
        }
        for field in ["w0.guide", "nw0.channel"] {
            assert!(!super::route_field_visible(field, false));
            assert!(super::route_field_visible(field, true));
        }
        assert!(super::route_field_visible("w0.type", false));
        assert!(super::route_field_visible("w0.type", true));
    }
    use super::*;

    #[test]
    fn piece_h_knee_plot_shares_a_legend_and_ink_across_disjoint_arcs() {
        for split in [false, true] {
            let mut series = vec![
                PlotSeries { name: "Right knee".into(), group: Some("right"), points: vec![[0.0, 2.0], [1.0, 3.0]] },
                PlotSeries { name: "Left knee".into(), group: Some("left"), points: vec![[0.0, 0.0], [4.0, 2.0]] },
            ];
            if split {
                series.insert(1, PlotSeries { name: "Right knee".into(), group: Some("right"), points: vec![[3.0, 3.0], [4.0, 2.0]] });
            }
            let ctx = egui::Context::default();
            let mut output = ctx.run_ui(Default::default(), |ui| form_plot(ui, crate::i18n::Lang::En, "", "x", "y", &series, false));
            output.textures_delta.clear();
            let legend: Vec<_> = output.shapes.iter().filter_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text().ends_with(" knee") => Some(t.galley.text()),
                _ => None,
            }).collect();
            assert_eq!(legend, ["Right knee", "Left knee"]);
            let lines: Vec<_> = output.shapes.iter().filter_map(|s| match &s.shape {
                egui::Shape::Path(path) if path.points.len() == 2 => Some(path),
                _ => None,
            }).collect();
            assert_eq!(lines.len(), if split { 3 } else { 2 });
            if split {
                assert_eq!(lines[0].stroke, lines[1].stroke);
                assert_ne!(lines[0].stroke, lines[2].stroke);
                assert!(lines[0].points[1].x < lines[1].points[0].x);
            }
        }
    }

    #[test]
    fn piece_h_cnc_contour_clears_the_y_axis_text() {
        let ctx = egui::Context::default();
        let series = [PlotSeries { name: "Contour".into(), group: None, points: vec![[0.0, 0.0], [0.1, 10.0], [10.0, 0.0]] }];
        let input = |events| egui::RawInput {
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(360.0, 240.0))),
            events,
            ..Default::default()
        };
        let draw = |ui: &mut Ui| form_plot(ui, crate::i18n::Lang::En, "", "Angle", "mm", &series, true);
        let mut output = ctx.run_ui(input(vec![]), draw);
        output.textures_delta.clear();
        let line = output.shapes.iter().find_map(|s| match &s.shape {
            egui::Shape::Path(p) if p.points.len() == 3 => Some(p),
            _ => None,
        }).expect("CNC contour");
        let low = line.points.iter().map(|p| p.y).fold(f32::NEG_INFINITY, f32::max);
        let high = line.points.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
        let labels = || {
            output.shapes.iter().filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => Some((t.galley.text(), t.galley.rect.translate(t.pos.to_vec2()))),
                _ => None,
            })
        };
        let y1 = labels().find(|(text, _)| *text == "10 mm").unwrap().1;
        let mut zeros = labels().filter_map(|(text, rect)| (text == "0").then_some(rect)).collect::<Vec<_>>();
        zeros.sort_by(|a, b| a.top().total_cmp(&b.top()));
        let [y0, x0] = zeros.as_slice() else { panic!("both axes show zero") };
        assert!(y1.bottom() < high && y0.top() > low, "{y1:?}, {y0:?} cover {high}..{low}");
        let x1 = labels().find(|(text, _)| *text == "10").unwrap().1;
        assert!((x0.left() - line.points[0].x).abs() <= 0.5);
        assert!((x1.right() - line.points[2].x).abs() <= 0.5);
        let hover_at = line.points[1];
        let mut output = ctx.run_ui(input(vec![egui::Event::PointerMoved(hover_at)]), draw);
        output.textures_delta.clear();
        assert!(output.shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Circle(c) if c.center == hover_at && c.radius == 4.0)));
    }

    /// The focus scroll leaves out only what fills the view. A control with anything to bring
    /// into view, taller than the view or not, is never left out.
    #[test]
    fn the_focus_scroll_leaves_out_no_control_with_something_out_of_view() {
        let view = Rect::from_min_max(pos2(0.0, 100.0), pos2(200.0, 200.0));
        let edges = [-50.0, 60.0, 99.0, 100.0, 101.0, 150.0, 199.0, 200.0, 201.0, 260.0, 400.0];
        for top in edges {
            for bottom in edges.into_iter().filter(|b| *b > top) {
                let control = Rect::from_min_max(pos2(0.0, top), pos2(200.0, bottom));
                // What the view shows of it, against the most any scroll could show.
                let shown = (bottom.min(view.bottom()) - top.max(view.top())).max(0.0);
                let most = (bottom - top).min(view.height());
                assert_eq!(fills_view(control, view), shown == view.height(), "{top}..{bottom}");
                assert!(shown == most || !fills_view(control, view), "{top}..{bottom} is left out of view");
            }
        }
    }

    /// The seat tube's letter used to walk right, past the down tube's, to the front wheel.
    #[test]
    fn a_crowded_letter_stays_by_its_own_tube() {
        let (top, down) = (pos2(160.0, 20.0), pos2(210.0, 46.0));
        assert_eq!(free_beside(&[top, down], pos2(187.0, 46.0)), pos2(163.0, 46.0), "left of its tube, not past the next letter");
        assert_eq!(free_beside(&[top], top), pos2(184.0, 20.0), "one step to the right when that is free");
        assert_eq!(free_beside(&[], down), down);
    }

    /// On the web the gear table first shows a short loading note, and the click that opens it
    /// gives the panel the focus. Whenever the table arrives, it opens at its first field.
    #[test]
    fn a_panel_that_was_loading_opens_at_its_first_field() {
        use crate::forms::componenti::deferred;
        use egui_kittest::kittest::Queryable as _;

        // `arrives`: the frame the table replaces the note; 0 is a table that is there at once.
        let first_field = |size: egui::Vec2, arrives: usize| {
            let mut h = egui_kittest::Harness::builder().with_size(size).with_step_dt(1.0 / 60.0).build_ui_state(
                |ui, app: &mut Option<BikeCraftApp>| {
                    app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), crate::settings::Settings::default(), false)).ui(ui)
                },
                None,
            );
            h.step();
            let click = |pressed| egui::Event::PointerButton {
                pos: pos2(3.0, 3.0),
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            };
            h.event(click(true));
            let app = h.state_mut().as_mut().unwrap();
            let project = include_str!("../../../../examples/gravel-drivetrain.json");
            assert!(app.load(serde_json::from_str(project).unwrap(), None, "opened", true));
            deferred::MODULE.set(if arrives > 0 { deferred::Status::Loading } else { deferred::Status::Ready });
            app.open_command("gear_table");
            for frame in 0..40 {
                if frame == 1 {
                    h.event(click(false));
                }
                if frame == arrives {
                    deferred::MODULE.set(deferred::Status::Ready);
                }
                h.step();
            }
            let app = h.state().as_ref().unwrap();
            let label = app.form().unwrap().fields[0].label.clone();
            let panel = app.probe.layout.as_ref().unwrap().params.unwrap();
            let input = h
                .query_all_by(|n| n.role() == egui::accesskit::Role::TextInput && n.label().is_some_and(|l| l.contains(&label)))
                .next()
                .unwrap();
            input.rect().top() - panel.top()
        };
        for size in [egui::vec2(1650.0, 962.0), egui::vec2(390.0, 844.0), egui::vec2(844.0, 390.0)] {
            for arrives in 1..=5 {
                assert_eq!(first_field(size, arrives), first_field(size, 0), "{size}, table at frame {arrives}");
            }
        }
    }

    #[test]
    fn named_recovery_buttons_fit_the_card_in_each_language() {
        use crate::{i18n::Lang, settings::Settings};

        for lang in Lang::ALL {
            let ctx = egui::Context::default();
            let mut app = BikeCraftApp::new(&ctx, Settings { lang, ..Settings::default() }, false);
            app.pending_repair = true;
            let cancel = lang.t("cancel");
            let sizes = lang.f("run.create", &[("n", "4")]);
            let groups: &[&[&str]] = &[
                &[cancel, &sizes],
                &[lang.t("panel.applyOtherSide"), lang.t("apply"), cancel],
                &[lang.t("done"), lang.t("catalogPreset.apply"), cancel],
                &[lang.t("kinematics.apply"), lang.t("kinematics.detach"), cancel],
                &[lang.t("save"), lang.t("kinematics.detach"), cancel],
                &[lang.t("shop.apply"), cancel],
                &[lang.t("power.study.save"), cancel],
                &[lang.t("componenti.add"), cancel],
            ];
            let mut output = ctx.run_ui(Default::default(), |ui| {
                for (i, labels) in groups.iter().enumerate() {
                    ui.push_id(i, |ui| {
                        let card = Rect::from_min_size(pos2(60.0, 152.0), vec2(310.0, 300.0));
                        let (foot, row, recovery) = footer_rows(&app, ui, card, (12.0, 12.0), labels);
                        let mut footer = footer_row(ui, row, true);
                        let mut buttons: Vec<_> =
                            labels.iter().map(|label| widgets::button(&mut footer, label, widgets::Kind::Quiet, true).rect).collect();
                        let mut separate = recovery.map(|row| footer_row(ui, row, false));
                        buttons.push(
                            widgets::button(separate.as_mut().unwrap_or(&mut footer), lang.t("panel.stay"), widgets::Kind::Quiet, true)
                                .rect,
                        );
                        for (j, button) in buttons.iter().enumerate() {
                            assert!(foot.contains_rect(*button), "{lang:?} {labels:?} {button:?} outside {foot:?}");
                            assert!(!buttons[..j].iter().any(|other| other.intersects(*button)), "{lang:?} {labels:?} overlap");
                        }
                    });
                }
            });
            output.textures_delta.clear();
        }
    }

    /// E2: every disabled footer action shows one reason, beside it, and never
    /// over a button. A tool with nothing to apply has Close alone.
    #[test]
    fn a_disabled_action_says_why_on_screen() {
        use crate::forms::componenti::deferred::{self, Status};
        use egui_kittest::kittest::NodeT as _;
        type H = egui_kittest::Harness<'static, Option<BikeCraftApp>>;
        fn open(lang: crate::i18n::Lang, size: egui::Vec2, cmd: &'static str, status: Status, locked: bool) -> H {
            deferred::MODULE.set(Status::Ready);
            deferred::TEXTS.set(Status::Ready);
            let settings = crate::settings::Settings { lang, ..Default::default() };
            let mut h: H = egui_kittest::Harness::builder().with_size(size).with_step_dt(1.0 / 60.0).build_ui_state(
                move |ui, app: &mut Option<BikeCraftApp>| {
                    app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), settings.clone(), false)).ui(ui)
                },
                None,
            );
            h.step();
            let app = h.state_mut().as_mut().unwrap();
            let project = include_str!("../../../../examples/gravel-drivetrain.json");
            assert!(app.load(serde_json::from_str(project).unwrap(), None, "opened", true));
            if locked {
                app.open_command("lock");
                app.form_instant("frame_locked", "true");
                app.apply_panel();
                app.close_panel();
                assert_eq!(crate::engine::frame(&app.doc().document)["constraints"]["frame_locked"], true);
            }
            deferred::MODULE.set(status);
            deferred::TEXTS.set(status);
            app.open_command(cmd);
            h.run_steps(20);
            h
        }
        // How many copies of the reason show, and whether one of them lies on a button.
        fn said(h: &H, reason: &str) -> Vec<egui::Rect> {
            h.query_all_by(|n| n.role() == egui::accesskit::Role::Label && n.value().or_else(|| n.label()).as_deref() == Some(reason))
                .filter(|n| n.accesskit_node().bounding_box().is_some())
                .map(|n| n.rect())
                .collect()
        }
        let cases: [(&str, &str, Status, bool, &str); 9] = [
            ("edit", "stem", Status::Ready, false, "refusal.editToApply"),
            // A panel whose drawing and letters leave the fields little room.
            ("edit under letters", "wheels", Status::Ready, false, "refusal.editToApply"),
            ("window", "profile", Status::Ready, false, "refusal.editToApply"),
            ("loading", "wheels", Status::Loading, false, "diagram.loading"),
            ("failed", "wheels", Status::Failed, false, "diagram.failed"),
            ("special lock", "special", Status::Ready, true, "special.catalog.locked"),
            ("tube lock", "add_tube", Status::Ready, true, "extraTube.locked"),
            ("attached", crate::app::KINEMATICS, Status::Ready, false, "kinematics.already_attached"),
            ("local tool", "gear_table", Status::Ready, false, ""),
        ];
        let mut wrong = Vec::new();
        for lang in crate::i18n::Lang::ALL {
            for size in [egui::vec2(1650.0, 962.0), egui::vec2(390.0, 844.0), egui::vec2(360.0, 740.0), egui::vec2(844.0, 390.0)] {
                for (name, cmd, status, locked, key) in cases {
                    let mut h = open(lang, size, cmd, status, locked);
                    if name == "attached" {
                        assert!(h.state_mut().as_mut().unwrap().apply_kinematics(), "attach");
                        h.state_mut().as_mut().unwrap().open_command(cmd);
                        h.run_steps(20);
                    }
                    let at = format!("{lang:?} {size:?} {name}");
                    let probe = &h.state().as_ref().unwrap().probe;
                    let panel = probe.window.or_else(|| probe.layout.and_then(|l| l.params));
                    let Some(panel) = panel else {
                        wrong.push(format!("{at}: no panel"));
                        continue;
                    };
                    if key.is_empty() {
                        if h.query_all_by_label(lang.t("apply")).next().is_some() {
                            wrong.push(format!("{at}: an Apply with nothing to apply"));
                        }
                        continue;
                    }
                    let reason = lang.t(key);
                    let copies = said(&h, reason);
                    if copies.len() != 1 || !panel.expand(1.0).contains_rect(copies[0]) {
                        wrong.push(format!("{at}: {reason:?} {copies:?} in {panel:?}"));
                        continue;
                    }
                    let over = h
                        .query_all_by(|n| n.role() == egui::accesskit::Role::Button)
                        // The body's controls scrolled under the footer still report their place.
                        .filter(|n| {
                            let name = n.accesskit_node().label();
                            let footer = ["apply", "cancel", "done", "kinematics.apply", "kinematics.detach"];
                            footer.iter().any(|k| name.as_deref() == Some(lang.t(k)))
                        })
                        .filter(|n| n.accesskit_node().bounding_box().is_some() && n.rect().shrink(1.0).intersects(copies[0]))
                        .map(|n| n.accesskit_node().label())
                        .next();
                    if let Some(button) = over {
                        wrong.push(format!("{at}: the reason {:?} lies on {button:?}", copies[0]));
                    }
                }
            }
        }
        deferred::MODULE.set(Status::Ready);
        deferred::TEXTS.set(Status::Ready);
        assert!(wrong.is_empty(), "{}\n{}", wrong.len(), wrong.join("\n"));
    }

    #[test]
    fn letters_need_a_drawing_to_point_at() {
        use crate::forms::{Field, Form};
        let mut form = Form { schematic: true, ..Form::default() };
        assert!(letters_shown(&form), "the thumbnail is pinned above the fields");
        form.schematic = false;
        assert!(!letters_shown(&form), "no thumbnail, no diagram");
        form.push(Field::new("d", "Diagram", Kind::Diagram { svg: String::new(), height: 100.0, marks: Vec::new() }, ""));
        assert!(letters_shown(&form), "a diagram of the form's own");
    }
    use egui_kittest::kittest::Queryable;

    /// A harness that installs the app's fonts on its first frame, then draws the plot.
    fn plot(title: &str, series: Vec<(String, Vec<[f64; 2]>)>) -> egui_kittest::Harness<'static> {
        let series: Vec<_> = series.into_iter().map(|(name, points)| PlotSeries { name, group: None, points }).collect();
        let (title, mut ready) = (title.to_owned(), false);
        let mut h = egui_kittest::Harness::new_ui(move |ui| {
            if !ready {
                theme::install_fonts(ui.ctx(), Some(crate::engine::drawing_font()));
                ready = true;
                return;
            }
            form_plot(ui, crate::i18n::Lang::En, &title, "x", "y", &series, false);
        });
        h.run();
        h
    }

    #[test]
    fn diagram_buttons_focus_their_fields_and_tab_follows_row_order() {
        use crate::forms::{Field, Form, Unit};
        let mut state = None;
        let mut form = Form::default();
        form.push(Field::new("heading", "Dimensions", Kind::Heading, "").icon("box"));
        form.push(Field::new(
            "diagram",
            "Tube",
            Kind::Diagram {
                svg: r#"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="100"><path d="M0 50H200" stroke="black"/></svg>"#
                    .into(),
                height: 110.0,
                marks: vec![('A', [0.0, 0.5]), ('B', [1.0, 0.5])],
            },
            "",
        ));
        for l in ['A', 'B'] {
            let number = Kind::Number { unit: Unit::Mm, min: None, max: None };
            form.push(Field::new(l.to_string(), format!("Length {l}"), number, "100").letter(l));
        }
        let mut h = egui_kittest::Harness::new_ui(move |ui| {
            let Some(app) = &mut state else {
                let mut a = BikeCraftApp::new(ui.ctx(), Default::default(), false);
                a.new_from_starter("road");
                a.open_command("chainstays");
                a.panel_mut().unwrap().draft = form.fields.iter().map(|f| f.value.clone()).collect();
                state = Some(a);
                return;
            };
            ui.set_width(panels::PARAMS.min - 24.0);
            form_panel(app, ui, &form, false, None);
        });
        h.run();
        assert!(h.query_by_role_and_label(egui::Role::Heading, "Dimensions").is_some());
        for l in ["B", "A"] {
            let name = format!("{l} — Length {l}");
            let target = h.get_by_role_and_label(egui::Role::Button, &name);
            let r = target.rect();
            assert!(r.width() >= 24.0 && r.height() >= 24.0);
            target.click();
            h.run();
            assert!(h.ctx.memory(|m| m.has_focus(Id::NULL.with(("form-field", l)))));
        }
        h.key_press(egui::Key::Tab);
        h.run();
        assert!(h.ctx.memory(|m| m.has_focus(Id::NULL.with(("form-field", "B")))));
    }

    #[test]
    fn plots_draw_series_and_survive_empty_or_flat_data() {
        let series =
            vec![("Rear".to_owned(), vec![[1.0, 2.0], [2.0, 3.5], [3.0, f64::NAN], [4.0, 5.0]]), ("Front".to_owned(), vec![[1.0, 1.0]])];
        let h = plot("Cable travel", series);
        assert!(h.query_by_label("Cable travel: y / x").is_some());
        assert!(h.query_by_label("Rear").is_some() && h.query_by_label("Front").is_some(), "legend");
        let h = plot("Flat", vec![(String::new(), vec![[0.0, 1.0], [0.0, 1.0]])]);
        assert!(h.query_by_label("Flat: y / x").is_some());
        let h = plot("Empty", Vec::new());
        assert!(h.query_by_label("—").is_some());
    }
}
