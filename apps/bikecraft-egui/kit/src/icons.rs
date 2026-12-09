//! Interface icons: an open set for now (Q88), Lucide (ISC licence,
//! `assets/icons/LICENSE-lucide.txt`), drawn white with `resvg` into textures and
//! tinted when painted, so one texture serves every theme. About 40
//! BikeCraft-specific icons replace the generic ones in U3.

use egui::{Color32, Context, Rect, TextureHandle, TextureOptions};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

macro_rules! icons {
    ($($name:literal),* $(,)?) => {
        /// Every icon name this kit ships.
        pub const NAMES: &[&str] = &[$($name),*];
        fn source(name: &str) -> Option<&'static str> {
            match name {
                $($name => Some(include_str!(concat!("../assets/icons/", $name, ".svg"))),)*
                _ => None,
            }
        }
    };
}

icons!(
    "scan",
    "house",
    "folder-open",
    "save",
    "file-plus",
    "file-input",
    "undo-2",
    "redo-2",
    "settings",
    "search",
    "x",
    "chevron-down",
    "chevron-left",
    "chevron-right",
    "chevrons-left",
    "chevrons-right",
    "panel-left",
    "panel-right",
    "ruler",
    "triangle",
    "circle-dot",
    "cog",
    "user",
    "shield-check",
    "flask-conical",
    "layers",
    "bike",
    "layout-template",
    "eye",
    "eye-off",
    "file-down",
    "box",
    "rotate-3d",
    "sun",
    "moon",
    "languages",
    "history",
    "gauge",
    "list-tree",
    "clock",
    "book-open",
    "sparkles",
    "pencil-ruler",
    "move-horizontal",
    "plus",
    "check",
    "triangle-alert",
    "info",
    "wrench",
    "scissors",
    "table",
    "image",
    "file-json",
    "git-compare-arrows",
    "lock",
    "spline",
    "sliders-horizontal",
    "arrow-left",
    "keyboard",
    "file-up",
    "zoom-in",
    "zoom-out",
    "mouse",
    "log-out",
    "monitor",
    "arrow-right",
);

type Cache = Arc<Mutex<HashMap<(&'static str, u32), TextureHandle>>>;

fn cache(ctx: &Context) -> Cache {
    ctx.data_mut(|d| d.get_temp_mut_or_default::<Cache>(egui::Id::NULL.with("bikecraft-icons")).clone())
}

/// Rasterise `svg` (24 x 24 view box) at `px` x `px` pixels, white on transparent.
pub fn rasterise(svg: &str, px: u32) -> Option<egui::ColorImage> {
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default()).ok()?;
    let mut pm = tiny_skia::Pixmap::new(px, px)?;
    let s = px as f32 / tree.size().width();
    resvg::render(&tree, tiny_skia::Transform::from_scale(s, s), &mut pm.as_mut());
    Some(egui::ColorImage::from_rgba_premultiplied([px as usize, px as usize], pm.data()))
}

/// Paint icon `name` into `rect` (square) tinted `tint`. Unknown names paint nothing.
pub fn paint(ui: &egui::Ui, rect: Rect, name: &str, tint: Color32) {
    let Some(&name) = NAMES.iter().find(|n| **n == name) else { return };
    let ppp = ui.pixels_per_point();
    let px = (rect.width().max(rect.height()) * ppp).round().clamp(8.0, 256.0) as u32;
    let cache = cache(ui.ctx());
    let tex = {
        let mut map = cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(t) = map.get(&(name, px)) {
            t.clone()
        } else {
            let Some(img) = source(name).and_then(|s| rasterise(s, px)) else { return };
            let t = ui.ctx().load_texture(format!("icon-{name}-{px}"), img, TextureOptions::LINEAR);
            map.insert((name, px), t.clone());
            t
        }
    };
    let side = rect.width().min(rect.height());
    let r = Rect::from_center_size(rect.center(), egui::vec2(side, side));
    egui::Image::new((tex.id(), r.size())).tint(tint).paint_at(ui, r);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_rasterises_with_ink() {
        for name in NAMES {
            let img = rasterise(source(name).unwrap(), 24).unwrap_or_else(|| panic!("{name}"));
            let ink = img.pixels().iter().filter(|p| p.a() > 0).count();
            assert!(ink > 10, "{name} has {ink} inked pixels");
        }
    }
}
