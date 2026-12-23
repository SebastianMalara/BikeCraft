//! Standalone K1 study in the kit's window geometry. P2 registers the same
//! controller and handles document activation and persistence in the shell.
#[path = "../src/kinematics/mod.rs"]
mod kinematics;

use std::sync::OnceLock;

use bikecraft_core::kinematics::{Attachment, Body, InstantCentre, Layout, Point, Study};
use bikecraft_egui::{engine::Engine, forms, i18n, settings};
use bikecraft_host::history::History;
use bikecraft_ui_kit::{panels, theme};
use egui::{pos2, vec2, Align, Align2, Event, Key, Layout as UiLayout, Modifiers, PointerButton, Pos2, Rect, Vec2};
use egui_kittest::{
    kittest::{NodeT, Queryable},
    Harness,
};
use kinematics::{Footer, Preset, StudyWindow};
use serde_json::{json, Value};

const TEXT: &str = include_str!("../assets/i18n/shell-kinematics.json");

fn tr(key: &str) -> &'static str {
    if key == "save" {
        return i18n::Lang::En.t(key);
    }
    static LABELS: OnceLock<Value> = OnceLock::new();
    LABELS.get_or_init(|| serde_json::from_str(TEXT).unwrap())[key]["en"]
        .as_str()
        .unwrap_or_else(|| panic!("Missing English text for {key}"))
}

struct State {
    study: StudyWindow,
    engine: Engine,
    history: History,
    window: Rect,
}

fn harness(size: Vec2, dark: bool, attached: Option<Study>, render: bool) -> Harness<'static, State> {
    let engine = Engine::new().unwrap();
    let mut document = Engine::sample_document();
    if let Some(study) = &attached {
        document = engine.operation("project.kinematics.apply", json!({"document": document, "study": study})).unwrap();
    }
    let tokens = theme::Tokens::new(dark, theme::Accent::Blue);
    let builder = Harness::builder().with_size(size).with_max_steps(16).with_context_setup(move |ctx| {
        theme::install_fonts(ctx, Some(bikecraft_egui::engine::FONT));
        theme::apply(ctx, &tokens);
    });
    let builder = if render { builder.wgpu() } else { builder };
    let mut h = builder.build_ui_state(
        move |ui, state| {
            let ctx = ui.ctx();
            theme::apply(ctx, &tokens);
            ui.painter().rect_filled(ui.max_rect(), egui::CornerRadius::ZERO, tokens.viewport_top);
            let screen = ctx.content_rect();
            let rect = panels::window_rect(screen, &panels::PanelPrefs::default(), 760.0);
            let id = egui::Id::unique("test-study-window");
            let area = egui::Modal::default_area(id).fade_in(false).anchor(Align2::CENTER_CENTER, Vec2::ZERO);
            state.window = egui::Modal::new(id)
                .area(area)
                .frame(egui::Frame::window(&ctx.global_style()))
                .show(ctx, |ui| {
                    ui.set_width(rect.width() - 24.0);
                    ui.heading(tr(kinematics::TITLE));
                    ui.separator();
                    let body_height = rect.height() - 92.0;
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .max_height(body_height)
                        .show(ui, |ui| state.study.body(ui, i18n::Lang::En, &tr, Some(365.0)));
                    ui.separator();
                    ui.with_layout(UiLayout::right_to_left(Align::Center), |ui| {
                        let action = state.study.footer(ui, &tr, true);
                        if action != Footer::None {
                            let detach = action == Footer::Detach;
                            let study = if detach {
                                Value::Null
                            } else if let Some(study) = state.study.pending_study() {
                                json!(study)
                            } else {
                                return;
                            };
                            let payload = json!({"document": state.history.document(), "study": study});
                            match state.engine.operation("project.kinematics.apply", payload) {
                                Ok(document) => {
                                    state.history.commit(document, "kinematics", "");
                                    if detach {
                                        state.study.detached();
                                    } else {
                                        state.study.applied();
                                    }
                                }
                                Err(error) => state.study.apply_failed(error),
                            }
                        }
                    });
                })
                .response
                .rect;
        },
        State { study: StudyWindow::new(attached), engine, history: History::new(document, "opened", "", true), window: Rect::NOTHING },
    );
    settle(&mut h);
    h
}

fn settle(h: &mut Harness<'static, State>) {
    h.run_steps(4);
}

fn drag(h: &mut Harness<'static, State>, from: Pos2, to: Pos2) {
    h.event(Event::PointerMoved(from));
    h.step();
    h.event(Event::PointerButton { pos: from, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.step();
    for step in 1..=4 {
        h.event(Event::PointerMoved(from.lerp(to, step as f32 / 4.0)));
        h.step();
    }
    h.event(Event::PointerButton { pos: to, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.event(Event::PointerGone);
    settle(h);
}

fn markers(h: &Harness<'static, State>, radius: f32) -> Vec<Pos2> {
    h.output()
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::Circle(circle) if (circle.radius - radius).abs() < 0.001 => Some(circle.center),
            _ => None,
        })
        .collect()
}

fn step_slider(h: &mut Harness<'static, State>, label: &str, key: Key) {
    h.get_by_role_and_label(egui::Role::Slider, tr(label)).focus();
    h.step();
    h.key_press(key);
    settle(h);
}

#[test]
fn slider_and_both_plot_drags_select_the_same_pose_without_revising() {
    let study = Preset::Horst.study();
    let solved = study.solve(101).unwrap();
    assert!(solved.sampled_wheel_travel_increasing);
    let mut h = harness(vec2(1440.0, 900.0), false, Some(study), false);
    let revision = h.state().history.revision().to_owned();

    let check_pose = |h: &Harness<'static, State>, expected: usize| {
        let (index, pose) = h.state().study.selection();
        assert_eq!(index, expected);
        assert_eq!(pose.axle, solved.poses[index].axle);
        assert_eq!(pose.leverage_ratio, solved.poses[index].leverage_ratio);
        assert_eq!(markers(h, 4.7).len(), 1);
        assert_eq!(markers(h, 4.3).len(), 2);
    };
    check_pose(&h, 0);
    let top = (markers(&h, 4.7)[0], markers(&h, 4.3));
    step_slider(&mut h, "kinematics.wheel_travel", Key::ArrowRight);
    check_pose(&h, 1);
    step_slider(&mut h, "kinematics.wheel_travel", Key::End);
    check_pose(&h, 100);
    let bottom = (markers(&h, 4.7)[0], markers(&h, 4.3));
    assert_ne!(top.0, bottom.0);
    assert_ne!(top.1[0], bottom.1[0]);
    assert_ne!(top.1[1], bottom.1[1]);

    let check_alignment = |h: &Harness<'static, State>, reference: &(Pos2, Vec<Pos2>)| {
        let offset = markers(h, 4.7)[0] - reference.0;
        for (marker, reference) in markers(h, 4.3).into_iter().zip(&reference.1) {
            assert!(marker.distance(*reference + offset) < 0.5);
        }
        offset
    };
    drag(&mut h, bottom.1[0], top.1[0]);
    check_pose(&h, 0);
    let offset = check_alignment(&h, &top);
    drag(&mut h, top.1[1] + offset, bottom.1[1] + offset);
    check_pose(&h, 100);
    check_alignment(&h, &bottom);
    assert_eq!(h.state().history.revision(), revision);
    assert_eq!(h.state().history.steps().len(), 1);
}

fn point(x: f64, z: f64) -> Point {
    Point { x, z }
}

#[test]
fn parallel_links_and_reversing_travel_keep_missing_leverage_missing() {
    let attach = |body, x, z| Attachment { body, top_out: point(x, z) };
    // A parallelogram translates the coupler. An initial rear/high position
    // followed by a -64° sweep turns the wheel rate through zero. The shock
    // spans the driver radius from its fixed pivot, so its length is constant.
    let study = Study {
        layout: Layout::FourBar { a: point(0.0, 0.0), b: point(-125.0, 180.0), c: point(-33.0, 180.0), d: point(92.0, 0.0) },
        axle: attach(Body::Coupler, -440.0, 210.0),
        shock_eyes: [attach(Body::Frame, 0.0, 0.0), attach(Body::Driver, -110.0, 85.0)],
        end_angle_deg: -64.0,
        ..Preset::Direct.study()
    };
    let sweep = study.solve(101).unwrap();
    assert!(!sweep.sampled_wheel_travel_increasing);
    assert!(sweep.poses.iter().all(|p| p.leverage_ratio.is_none()));
    assert!(sweep.poses.iter().all(|p| matches!(p.instant_centre, InstantCentre::AtInfinity { .. })));
    let mut h = harness(vec2(1440.0, 900.0), true, Some(study), false);
    assert!(h.query_by_label(tr("kinematics.ambiguous")).is_some());
    assert!(h.query_by_label(tr("kinematics.ic_infinity")).is_some());
    let first = markers(&h, 4.7);
    step_slider(&mut h, "kinematics.sweep_position", Key::End);
    assert_eq!(h.state().study.selection().0, 100);
    assert_ne!(markers(&h, 4.7), first);
    assert_eq!(markers(&h, 4.3).len(), 1, "Null leverage must have no point marker");
    assert!(h.query_by_label(tr("kinematics.diagnostic.stationary_shock")).is_some());
    let schematic = tr("kinematics.schematic");
    let last = markers(&h, 4.3)[0] - h.get_by_label(schematic).rect().min;
    step_slider(&mut h, "kinematics.sweep_position", Key::Home);
    let first = markers(&h, 4.3)[0];
    let last = h.get_by_label(schematic).rect().min + last;
    drag(&mut h, first, last);
    assert_eq!(h.state().study.selection().0, 100);
    assert_eq!(h.state().history.steps().len(), 1);
}

#[test]
fn idle_and_draft_edits_are_separate_from_one_explicit_apply() {
    let mut h = harness(vec2(1440.0, 900.0), false, None, false);
    let angle = tr("kinematics.end_angle");
    let revision = h.state().history.revision().to_owned();
    h.get_by_label(angle).focus();
    settle(&mut h);
    assert_eq!(h.state().history.revision(), revision);
    assert!(!h.state().study.has_edits());
    assert_eq!(h.state().study.pending_study().unwrap().end_angle_deg, -19.0);
    h.key_press(Key::ArrowUp);
    settle(&mut h);
    assert_ne!(h.state().study.pending_study().unwrap().end_angle_deg, -19.0);
    assert!(h.state().study.has_edits());
    assert_eq!(h.state().history.revision(), revision);

    h.get_by_label(angle).set_value_accesskit(0.0);
    settle(&mut h);
    assert!(h.query_by_label(tr("kinematics.invalid")).is_some());
    assert!(h.state().study.has_edits());
    assert!(h.state().study.pending_study().is_none());
    assert_eq!(h.state().history.revision(), revision);

    h.get_by_label(angle).set_value_accesskit(-22.0);
    settle(&mut h);
    h.get_by_label(tr("kinematics.apply")).click();
    settle(&mut h);
    assert!(h.state().study.pending_study().is_none());
    assert_eq!(h.state().history.steps().len(), 2);
    assert_ne!(h.state().history.revision(), revision);
    assert_eq!(h.state().history.document()["suspension_kinematics"]["version"], 1);
    assert!(h.get_by_label(tr("save")).accesskit_node().is_disabled());
    h.get_by_label(tr("save")).click();
    settle(&mut h);
    assert_eq!(h.state().history.steps().len(), 2);
    assert!(h.state_mut().history.undo());
    assert_eq!(h.state().history.revision(), revision);
}

#[test]
fn presets_and_translations_are_complete() {
    for preset in Preset::ALL {
        let sweep = preset.study().solve(101).unwrap_or_else(|error| panic!("{preset:?}: {}", error.message));
        assert!(sweep.sampled_wheel_travel_increasing, "{preset:?}");
        if preset == Preset::HighPivot {
            assert!(sweep.poses.iter().all(|pose| pose.drive.as_ref().is_some_and(|route| route.growth_mm.is_some())));
        }
    }
    let catalog: Value = serde_json::from_str(TEXT).unwrap();
    for (key, entry) in catalog.as_object().unwrap() {
        for lang in ["en", "it", "de", "es", "fr", "pt"] {
            assert!(entry[lang].as_str().is_some_and(|text| !text.trim().is_empty()), "{key}/{lang}");
        }
    }
}

/// #209: the high-pivot preset drives a 230 × 57.5 shock at a plausible
/// leverage, progressive through the sweep and within its stroke.
#[test]
fn the_high_pivot_preset_has_a_plausible_shock_layout() {
    let study = Preset::HighPivot.study();
    assert_eq!(study.stroke_limit_mm, Some(57.5));
    let sweep = study.solve(101).unwrap();
    let ratio = |pose: &bikecraft_core::kinematics::Pose| pose.leverage_ratio.unwrap();
    let (first, last) = (sweep.poses.first().unwrap(), sweep.poses.last().unwrap());
    assert!((2.6..=3.3).contains(&ratio(first)), "top-out {}", ratio(first));
    assert!(ratio(last) < ratio(first), "progressive: {} then {}", ratio(first), ratio(last));
    assert!((140.0..=175.0).contains(&last.axle_shift_mm.z), "travel {}", last.axle_shift_mm.z);
    assert!(last.compression_mm <= 57.5, "stroke {}", last.compression_mm);
    assert!(sweep.poses.iter().all(|pose| !pose.diagnostics.contains(&bikecraft_core::kinematics::Diagnostic::Overstroke)));
}

/// #210: with the drive route on, every metric keeps its label on one line,
/// at the shell's wide window and at the compact one.
#[test]
fn drive_metrics_keep_one_line_labels() {
    for size in [vec2(1440.0, 900.0), vec2(740.0, 840.0)] {
        let h = harness(size, false, Some(Preset::HighPivot.study()), false);
        let line = h.get_by_label(tr("kinematics.shift")).rect().height();
        for key in [
            "kinematics.bb_to_axle",
            "kinematics.route_length",
            "kinematics.route_growth",
            "kinematics.progression",
            "kinematics.compression",
        ] {
            // "Drive growth" also titles a plot: the readout is the lowest match.
            let rect = h
                .query_all_by_label(tr(key))
                .filter_map(|n| n.accesskit_node().bounding_box())
                .map(|b| Rect::from_min_max(pos2(b.x0 as f32, b.y0 as f32), pos2(b.x1 as f32, b.y1 as f32)))
                .max_by(|a, b| a.top().total_cmp(&b.top()))
                .unwrap_or_else(|| panic!("{key} at {size:?}"));
            assert!(rect.height() <= line + 0.5, "{key} wraps at {size:?}: {rect:?}");
            assert!(h.state().window.contains_rect(rect) || rect.top() > h.state().window.bottom(), "{key} at {size:?}");
        }
    }
}

#[test]
fn compact_and_wide_study_in_both_themes() {
    let shots = std::env::var_os("BIKECRAFT_K1_SHOTS").map(std::path::PathBuf::from);
    if let Some(path) = &shots {
        std::fs::create_dir_all(path).unwrap();
    }
    for (name, dark) in [("light", false), ("dark", true)] {
        for (layout, size) in [("wide", vec2(1440.0, 900.0)), ("compact", vec2(740.0, 840.0))] {
            let mut h = harness(size, dark, Some(Preset::Horst.study()), shots.is_some());
            step_slider(&mut h, "kinematics.wheel_travel", Key::End);
            let w = h.state().window;
            assert!(Rect::from_min_size(pos2(0.0, 0.0), size).contains_rect(w), "{w:?}");
            let drawing = h.get_by_label(tr("kinematics.schematic")).rect();
            let dimensions = h.get_by_label(tr("kinematics.dimensions")).rect();
            let slider = h.get_by_role_and_label(egui::Role::Slider, tr("kinematics.wheel_travel")).rect();
            assert!(slider.max.y <= drawing.min.y);
            if layout == "wide" {
                assert!(drawing.max.x < dimensions.min.x);
                assert!((drawing.top() - dimensions.top()).abs() < 4.0);
            } else {
                assert!(dimensions.top() > drawing.bottom() + 230.0);
                assert!((drawing.left() - dimensions.left()).abs() < 4.0);
            }
            assert!(w.contains_rect(h.get_by_label(tr("save")).rect()));
            if let Some(path) = &shots {
                h.render().expect("render study").save(path.join(format!("{layout}-{name}.png"))).unwrap();
            }
        }
        let mut h = harness(vec2(1440.0, 900.0), dark, Some(Preset::HighPivot.study()), shots.is_some());
        step_slider(&mut h, "kinematics.wheel_travel", Key::End);
        assert_eq!(markers(&h, 4.3).len(), 3);
        if let Some(path) = &shots {
            h.render().expect("render drive route").save(path.join(format!("drive-{name}.png"))).unwrap();
        }
    }
}

/// #218: after Apply the window shows the saved study, so the shell keeps the
/// window and its travel sample instead of reopening it.
#[test]
fn an_applied_window_shows_the_saved_study_and_keeps_its_sample() {
    let mut h = harness(vec2(1440.0, 900.0), false, None, false);
    step_slider(&mut h, "kinematics.wheel_travel", Key::End);
    let sample = h.state().study.sample();
    assert!(sample > 0);
    assert!(h.state().study.shows_saved(&Value::Null), "an unattached, unedited draft matches no saved study");
    h.get_by_label(tr("save")).click();
    settle(&mut h);
    let saved = h.state().history.document()["suspension_kinematics"].clone();
    assert!(h.state().study.shows_saved(&saved));
    assert!(!h.state().study.shows_saved(&Value::Null));
    assert_eq!(h.state().study.sample(), sample);
}

/// #217: Undo after Detach finds the window showing the same study, detached:
/// it is attached again and keeps its travel sample.
#[test]
fn a_detached_window_follows_the_restored_study() {
    let mut h = harness(vec2(1440.0, 900.0), false, None, false);
    step_slider(&mut h, "kinematics.wheel_travel", Key::End);
    let sample = h.state().study.sample();
    h.get_by_label(tr("save")).click();
    settle(&mut h);
    let saved = h.state().history.document()["suspension_kinematics"].clone();
    h.get_by_label(tr("kinematics.detach")).click();
    settle(&mut h);
    assert!(h.state().study.shows_saved(&Value::Null));
    assert!(!h.state().study.shows_saved(&saved), "a detached window does not show the saved study");
    assert!(h.state_mut().study.follow_saved(&saved));
    assert!(h.state().study.shows_saved(&saved), "attached again");
    assert_eq!(h.state().study.sample(), sample);
}
