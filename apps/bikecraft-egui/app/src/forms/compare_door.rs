//! Guard the comparison UI until the shared deferred web module is ready.
use super::{
    componenti::deferred::{self, Status},
    lazy_compare, Ctx, Draft, Field, Form, Kind, Outcome, Panel, TreeGroup,
};
use crate::app::BikeCraftApp;

pub const PANELS: &[Panel] = &[
    Panel { cmd: "vs_revision", frame_lock: false, build: revision, apply: no_apply, instant, action },
    Panel { cmd: "vs_photo", frame_lock: false, build: photo, apply: no_apply, instant, action },
    Panel { cmd: "deltas", frame_lock: false, build: deltas, apply: no_apply, instant, action },
];

fn no_apply(_: &Draft) -> Outcome {
    Ok(None)
}

fn waiting(c: &Ctx, status: Status) -> Form {
    let mut form = Form::default();
    if status == Status::Failed {
        form.notes.push(c.t("compare.loadFailed"));
        form.push(Field::new("parts.retry", c.t("parts.retry"), Kind::Button, ""));
    } else {
        form.notes.push(c.t("compare.loading"));
    }
    form
}

macro_rules! panel {
    ($name:ident) => {
        #[inline(never)]
        fn $name(c: &Ctx) -> Form {
            let status = deferred::module_status();
            if status == Status::Ready {
                lazy_compare::$name(c)
            } else {
                waiting(c, status)
            }
        }
    };
}
panel!(revision);
panel!(photo);
panel!(deltas);

#[inline(never)]
fn instant(app: &mut BikeCraftApp, key: &str, value: &str) -> Outcome {
    if deferred::module_here() {
        lazy_compare::instant(app, key, value)
    } else {
        Ok(None)
    }
}

#[inline(never)]
fn action(app: &mut BikeCraftApp, key: &str) -> Outcome {
    if key == "parts.retry" {
        deferred::retry_module();
        return Ok(None);
    }
    if deferred::module_here() {
        lazy_compare::action(app, key)
    } else {
        Ok(None)
    }
}

#[inline(never)]
pub fn tree(app: &BikeCraftApp) -> Vec<TreeGroup> {
    if deferred::module_here() {
        lazy_compare::tree(app)
    } else {
        Vec::new()
    }
}

#[inline(never)]
pub fn close_tab(id: u64) {
    if deferred::module_here() {
        lazy_compare::close_tab(id);
    }
}

#[inline(never)]
pub fn draw_photo_picker(app: &BikeCraftApp, ui: &mut egui::Ui, label: &str, svg: &str, height: f32) -> Option<[f64; 2]> {
    if deferred::module_here() {
        lazy_compare::draw_photo_picker(app, ui, label, svg, height)
    } else {
        None
    }
}

#[inline(never)]
pub fn pick_photo_point(app: &mut BikeCraftApp, pixel: [f64; 2]) {
    if deferred::module_here() {
        lazy_compare::pick_photo_point(app, pixel);
    }
}
