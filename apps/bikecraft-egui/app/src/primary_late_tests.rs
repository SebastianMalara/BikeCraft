//! Primary dimensions while its drawing is still loading, or failed to: the drawing's
//! place has its final height from the first frame, so no field moves when it arrives.

use crate::app::BikeCraftApp;
use crate::forms::componenti::deferred::{Status, TEXTS};
use crate::i18n::Lang;
use crate::settings::Settings;
use egui::{Id, Rect, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

type State = Option<BikeCraftApp>;

const FIELDS: [&str; 6] = ["reach", "stack", "head_angle", "seat_angle", "chainstay", "bb_drop"];

fn app<'a>(h: &'a mut Harness<'static, State>) -> &'a mut BikeCraftApp {
    h.state_mut().as_mut().unwrap()
}

fn fields(h: &mut Harness<'static, State>, at: &str) -> Vec<Rect> {
    // The panel settles its own height over a few frames.
    h.run_steps(8);
    FIELDS
        .iter()
        .map(|key| h.ctx.read_response(Id::NULL.with(("primary-field", *key))).unwrap_or_else(|| panic!("{at}: no {key}")).rect)
        .collect()
}

#[test]
fn no_field_of_primary_moves_when_its_drawing_arrives_or_fails() {
    let mut moved = Vec::new();
    // The five window sizes, and the same at 150 % (which leaves two thirds of the points).
    let sizes = [(1440.0, 900.0), (1024.0, 768.0), (390.0, 844.0), (360.0, 740.0), (844.0, 390.0)];
    for ((w, h_), scale) in sizes.iter().flat_map(|s| [(*s, 1.0), (*s, 1.5)]) {
        for lang in Lang::ALL {
            for (frame, open) in [(false, false), (true, false), (true, true)] {
                let at = format!("{w}x{h_} at {scale}, {}, frame {frame}, open {open}", lang.code());
                TEXTS.set(Status::Loading);
                let mut h = Harness::builder().with_size(vec2(w / scale, h_ / scale)).with_max_steps(12).build_ui_state(
                    move |ui, app: &mut State| {
                        app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), Settings { lang, ..Settings::default() }, false)).ui(ui)
                    },
                    None,
                );
                h.step();
                app(&mut h).new_from_starter("gravel");
                h.run_steps(4);
                app(&mut h).set_reference(frame);
                app(&mut h).settings.flags.insert("diagram_open".into(), open);
                app(&mut h).open_command("primary");
                let loading = fields(&mut h, &at);
                TEXTS.set(Status::Failed);
                let failed = fields(&mut h, &at);
                let retry = h
                    .query_all_by(|n| n.label().as_deref() == Some(lang.t("diagram.retry")) && n.data().role() == egui::accesskit::Role::Button)
                    .map(|n| n.rect())
                    .next()
                    .unwrap_or_else(|| panic!("{at}: no Retry"));
                if retry.bottom() > failed[0].top() {
                    moved.push(format!("{at}: Retry {retry:?} reaches the first field {:?}", failed[0]));
                }
                TEXTS.set(Status::Ready);
                let ready = fields(&mut h, &at);
                // The room held is no more than the drawing takes: a desktop still draws it.
                if (w, h_, scale, frame, open) == (1440.0, 900.0, 1.0, false, false) {
                    let strip = h.query_all_by(|n| n.label().as_deref() == Some(lang.t("diagram.show"))).count();
                    assert_eq!(strip, 0, "{at}: the drawing folded away");
                }
                if loading != ready || failed != ready {
                    let y = |r: &[Rect]| r[0].top();
                    moved.push(format!("{at}: first field at {} loading, {} failed, {} drawn", y(&loading), y(&failed), y(&ready)));
                }
            }
        }
    }
    TEXTS.set(Status::Ready);
    assert!(moved.is_empty(), "{} cases:\n{}", moved.len(), moved.join("\n"));
}
