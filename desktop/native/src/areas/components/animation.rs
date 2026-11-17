//! Studio's presentation and GIF encoders, run away from the native window thread.
use crate::{
    area::{Cx, Pending},
    core::Engine,
};
use eframe::egui;
use serde_json::{json, Value};
#[derive(Clone)]
pub(super) struct Settings {
    pub frames: u16,
    pub width: u32,
    pub delay: u16,
    pub repeat: bool,
    pub boomerang: bool,
}
impl Settings {
    pub fn steering() -> Self {
        Self { frames: 12, width: 800, delay: 120, repeat: true, boomerang: true }
    }
    pub fn rider() -> Self {
        Self { frames: 36, width: 640, delay: 140, repeat: true, boomerang: false }
    }
    pub fn controls(&mut self, ui: &mut egui::Ui, cx: &Cx, rider: bool) {
        for (key, value, min, max) in
            [("steering.frames", &mut self.frames, 2, 48), ("steering.delay", &mut self.delay, 20, 5000)]
        {
            ui.horizontal(|ui| {
                let label = ui.label(cx.t(key));
                ui.add(egui::DragValue::new(value).range(min..=max).speed(if key == "steering.delay" {
                    10.
                } else {
                    1.
                }))
                .labelled_by(label.id);
            });
        }
        ui.horizontal(|ui| {
            let label = ui.label(cx.t("steering.width"));
            ui.add(egui::DragValue::new(&mut self.width).range(160..=1200)).labelled_by(label.id);
        });
        ui.checkbox(&mut self.repeat, cx.t(if rider { "rider.repeat" } else { "steering.repeat" }));
        if !rider {
            ui.checkbox(&mut self.boomerang, cx.t("steering.boomerang"));
        }
    }
    fn options(&self) -> Value {
        json!({"width_px":self.width,"delay_ms":self.delay,"repeat":self.repeat,"boomerang":self.boomerang})
    }
}
pub(super) struct Encoded {
    pub bytes: Vec<u8>,
    pub width: u16,
    pub height: u16,
    pub count: usize,
}
pub(super) fn encode(rider: bool, mut payload: Value, settings: Settings) -> Result<Encoded, String> {
    payload["frame_count"] = json!(settings.frames);
    let engine = Engine::new()?;
    let scene = engine.presentation(|resources| {
        if rider {
            bikecraft_presentation::rider_animation::from_payload(&payload, resources)
        } else {
            bikecraft_presentation::steering_animation::from_payload(&payload, resources)
        }
    })?;
    let frames: Vec<_> =
        scene["frames"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect();
    let options = serde_json::from_value(settings.options()).map_err(|e| e.to_string())?;
    let gif = bikecraft_sheet_pdf::animation::encode(&frames, options)?;
    Ok(Encoded { bytes: gif.bytes, width: gif.width, height: gif.height, count: gif.frame_count })
}
#[derive(Default)]
pub(super) struct Export {
    work: Pending<Result<Encoded, String>>,
    pub error: Option<String>,
    pub ready: bool,
}
impl Export {
    pub fn busy(&self) -> bool {
        self.work.busy()
    }
    pub fn start(&mut self, cx: &Cx, rider: bool, payload: Value, settings: Settings) {
        self.error = None;
        self.ready = false;
        self.work.start(cx.egui, move || encode(rider, payload, settings));
    }
    pub fn discard(&mut self) {
        self.work = Pending::default();
        self.error = None;
        self.ready = false;
    }
    pub fn poll(&mut self, name: &str) {
        if let Some(result) = self.work.take() {
            match result {
                Ok(gif) => {
                    let _dimensions = (gif.width, gif.height, gif.count);
                    if let Some(path) =
                        rfd::FileDialog::new().add_filter("GIF", &["gif"]).set_file_name(name).save_file()
                    {
                        match std::fs::write(path, gif.bytes) {
                            Ok(()) => self.ready = true,
                            Err(e) => self.error = Some(e.to_string()),
                        }
                    }
                }
                Err(e) => self.error = Some(e),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::areas::components::test_support::complete;
    #[test]
    fn steering_and_rider_gifs_use_real_shared_encoders_and_localized_frames() {
        let h = complete();
        for rider in [false, true] {
            let mut settings = if rider { Settings::rider() } else { Settings::steering() };
            settings.frames = 3;
            settings.width = 160;
            settings.delay = 120;
            let payload = if rider {
                json!({"document":h.project.document(),"language":"de"})
            } else {
                json!({"document":h.project.document(),"analysis":"front","from_deg":-15,"to_deg":15,"language":"fr"})
            };
            let gif = encode(rider, payload, settings).unwrap();
            assert!(gif.bytes.starts_with(b"GIF89a"));
            assert_eq!(gif.width, 160);
            assert!(gif.height > 0 && gif.height <= 1200);
            assert_eq!(gif.count, if rider { 3 } else { 4 });
            assert_eq!(u16::from_le_bytes([gif.bytes[6], gif.bytes[7]]), gif.width);
            assert_eq!(u16::from_le_bytes([gif.bytes[8], gif.bytes[9]]), gif.height);
            if let Ok(path) = std::env::var("BIKECRAFT_COMPONENTS_EVIDENCE_DIR") {
                std::fs::write(
                    std::path::Path::new(&path).join(if rider { "rider.gif" } else { "steering.gif" }),
                    gif.bytes,
                )
                .unwrap();
            }
        }
    }
}
