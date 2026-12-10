//! Interface icons: Lucide (ISC licence,
//! `assets/icons/LICENSE-lucide.txt`), drawn white with `resvg` into textures and
//! tinted when painted, so one texture serves every theme. The original
//! BikeCraft drawings are licensed in `assets/icons/LICENSE-bikecraft.txt`.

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
    "bc-add-member",
    "bc-bottle",
    "bc-bottom-bracket",
    "bc-brake-caliper",
    "bc-cable-route",
    "bc-cassette",
    "bc-catalog",
    "bc-chain",
    "bc-chainring",
    "bc-chainstay",
    "bc-cleat",
    "bc-compatibility-check",
    "bc-crank",
    "bc-dimension",
    "bc-down-tube",
    "bc-drawing-sheet",
    "bc-dropout",
    "bc-fork-travel",
    "bc-fork",
    "bc-frame-lock",
    "bc-frame",
    "bc-handlebar",
    "bc-head-tube",
    "bc-headset",
    "bc-long-john",
    "bc-miter",
    "bc-pannier",
    "bc-pedal",
    "bc-pump",
    "bc-rack",
    "bc-reach",
    "bc-rear-derailleur",
    "bc-rear-frame",
    "bc-reference-axes",
    "bc-rider-fit",
    "bc-saddle",
    "bc-seat-tube",
    "bc-seatpost",
    "bc-seatstay",
    "bc-section-view",
    "bc-stack",
    "bc-stem",
    "bc-step-through",
    "bc-tandem",
    "bc-top-tube",
    "bc-trail",
    "bc-tube-profile",
    "bc-tube-sleeve",
    "bc-tyre",
    "bc-view-3d",
    "bc-wheel",
    "bc-wheelbase",
    "bc-cnc-toolpath",
    "bc-compare-photo",
    "bc-compare-revision",
    "bc-cut-list",
    "bc-drawing-deltas",
    "bc-drawing-note",
    "bc-drawing-parts",
    "bc-drawing-settings",
    "bc-export-bodies",
    "bc-export-bom",
    "bc-export-components",
    "bc-export-csv",
    "bc-export-dxf",
    "bc-export-mesh",
    "bc-export-pdf",
    "bc-export-raster",
    "bc-export-report",
    "bc-export-step",
    "bc-export-svg",
    "bc-frame-bag",
    "bc-frame-colours",
    "bc-frame-decal",
    "bc-generate-model",
    "bc-measure-space",
    "bc-multi-sheet",
    "bc-open-cad",
    "bc-open-model",
    "bc-reset-dims",
    "bc-separate-window",
    "bc-standard-dims",
    "bc-title-block",
    "bc-view-chainstay",
    "bc-view-cockpit",
    "bc-view-seatstay",
    "bc-view-side",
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

    #[test]
    fn bikecraft_glyphs_have_distinct_silhouettes_at_toolbar_size() {
        for size in [16, 20] {
            let masks: Vec<_> = NAMES
                .iter()
                .filter(|name| name.starts_with("bc-"))
                .map(|&name| {
                    let img = rasterise(source(name).unwrap(), size).unwrap();
                    (name, img.pixels().iter().map(|p| p.a() >= 128).collect::<Vec<_>>())
                })
                .collect();
            for (i, (name, mask)) in masks.iter().enumerate() {
                let ink = mask.iter().filter(|&&b| b).count();
                assert!(ink >= 12, "{name} has only {ink} solid pixels at {size} pt");
                for (other, second) in masks[..i].iter() {
                    let same = mask.iter().zip(second).filter(|(a, b)| **a && **b).count();
                    let union = mask.iter().zip(second).filter(|(a, b)| **a || **b).count();
                    assert!(same * 100 < union * 87, "{name} and {other} overlap at {size} pt");
                }
            }
        }
    }
}
