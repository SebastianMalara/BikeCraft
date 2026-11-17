//! Area-local presentation and file helpers for read-only manufacturing studies.
use crate::{
    area::{Cx, Pending},
    core::Engine,
    drawing::Renderer,
    i18n::I18n,
};
use eframe::egui;
use serde_json::Value;

#[derive(Default)]
pub struct Query {
    pub report: Option<Value>,
    pub error: String,
    pending: Pending<Result<Value, String>>,
}
impl Query {
    pub fn busy(&self) -> bool {
        self.pending.busy()
    }
    pub fn clear(&mut self) {
        *self = Self::default();
    }
    pub fn start(&mut self, cx: &Cx, operation: &'static str, payload: Value) {
        self.report = None;
        self.error.clear();
        self.pending.start(cx.egui, move || Engine::new()?.run(operation, payload));
    }
    pub fn poll(&mut self) -> bool {
        if let Some(result) = self.pending.take() {
            match result {
                Ok(report) => self.report = Some(report),
                Err(error) => self.error = error,
            }
            true
        } else {
            false
        }
    }
}

#[derive(Default)]
pub struct Svg {
    renderer: Option<Renderer>,
    texture: Option<(String, egui::TextureHandle)>,
}
impl Svg {
    pub fn show(&mut self, ui: &mut egui::Ui, svg: &str) -> Result<(), String> {
        if self.texture.as_ref().is_none_or(|(source, _)| source != svg) {
            let raster = self.renderer.get_or_insert_with(Renderer::new).render(svg, 1400)?;
            let image = egui::ColorImage::from_rgba_premultiplied(raster.size, &raster.pixels);
            self.texture =
                Some((svg.into(), ui.ctx().load_texture("frame-study-svg", image, egui::TextureOptions::LINEAR)));
        }
        if let Some((_, texture)) = &self.texture {
            let size = texture.size_vec2();
            let scale = (ui.available_width().min(680.0) / size.x).min(300.0 / size.y);
            ui.image((texture.id(), size * scale));
        }
        Ok(())
    }
}
pub fn number(tr: &I18n, value: &Value) -> String {
    value
        .as_f64()
        .filter(|n| n.is_finite())
        .map_or("—".into(), |n| super::model::format_number(tr.language(), n, 0, 2, false))
}
pub fn length(tr: &I18n, value: &Value) -> String {
    if value.is_null() {
        "—".into()
    } else {
        format!("{} mm", number(tr, value))
    }
}
pub fn save(name: &str, bytes: &[u8]) -> Result<bool, String> {
    let extension = name.rsplit('.').next().unwrap_or_default();
    let Some(path) = rfd::FileDialog::new().set_file_name(name).add_filter(extension, &[extension]).save_file() else {
        return Ok(false);
    };
    std::fs::write(path, bytes).map_err(|e| e.to_string())?;
    Ok(true)
}

// The core returns RFC 4648 STANDARD data; keep this small decoder local rather
// than adding a shared Cargo dependency for one already-encoded file field.
pub fn decode_file(text: &str) -> Result<Vec<u8>, &'static str> {
    const INVALID: &str = "miter.export.unavailable";
    if !text.len().is_multiple_of(4) {
        return Err(INVALID);
    }
    let digit = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => (c - b'A') as u32,
            b'a'..=b'z' => (c - b'a' + 26) as u32,
            b'0'..=b'9' => (c - b'0' + 52) as u32,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        })
    };
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    for (index, chunk) in text.as_bytes().chunks_exact(4).enumerate() {
        let (a, b) = (digit(chunk[0]).ok_or(INVALID)?, digit(chunk[1]).ok_or(INVALID)?);
        let pad = chunk[2..].contains(&b'=');
        if pad && index + 1 != text.len() / 4 {
            return Err(INVALID);
        }
        let c = if chunk[2] == b'=' {
            if chunk[3] != b'=' || b & 15 != 0 {
                return Err(INVALID);
            }
            0
        } else {
            digit(chunk[2]).ok_or(INVALID)?
        };
        let d = if chunk[3] == b'=' {
            if chunk[2] != b'=' && c & 3 != 0 {
                return Err(INVALID);
            }
            0
        } else {
            digit(chunk[3]).ok_or(INVALID)?
        };
        let n = (a << 18) | (b << 12) | (c << 6) | d;
        out.push((n >> 16) as u8);
        if chunk[2] != b'=' {
            out.push((n >> 8) as u8);
        }
        if chunk[3] != b'=' {
            out.push(n as u8);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn core_file_decoder_handles_padding_and_rejects_invalid_encodings() {
        for (encoded, plain) in [("", ""), ("Zg==", "f"), ("Zm8=", "fo"), ("Zm9v", "foo"), ("Zm9vYmFy", "foobar")] {
            assert_eq!(decode_file(encoded).unwrap(), plain.as_bytes());
        }
        for invalid in ["abc", "=m9v", "Zg=3", "Zm8=AAAA", "Zh==", "Zm9=", "Zm$="] {
            assert!(decode_file(invalid).is_err(), "{invalid}");
        }
    }
}
