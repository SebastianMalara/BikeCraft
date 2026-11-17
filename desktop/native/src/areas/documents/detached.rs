//! One read-only native viewport per editor, following its current drawing.
use super::export::Snapshot;
use crate::area::Cx;
use crate::drawing::Renderer;
use eframe::egui;

fn id() -> egui::ViewportId {
    egui::ViewportId::from_hash_of("bikecraft-detached-drawing")
}

/// Same primitive/local-reference allowlist as Studio's cloneSafeSvg.
pub fn safe_svg(svg: &str) -> Result<String, String> {
    let tree = usvg::roxmltree::Document::parse(svg).map_err(|e| e.to_string())?;
    let allowed = [
        "svg",
        "title",
        "desc",
        "defs",
        "pattern",
        "path",
        "rect",
        "g",
        "circle",
        "polyline",
        "text",
        "line",
        "polygon",
        "ellipse",
        "filter",
        "fecolormatrix",
        "lineargradient",
        "radialgradient",
        "stop",
        "clippath",
        "mask",
        "marker",
        "tspan",
        "use",
    ];
    let mut edits: Vec<(std::ops::Range<usize>, String)> = Vec::new();
    let mut removed_until = 0;
    for node in tree.descendants().filter(|n| n.is_element()) {
        if node.range().start < removed_until {
            continue;
        }
        if node != tree.root_element()
            && (node.tag_name().namespace() != Some("http://www.w3.org/2000/svg")
                || !allowed.contains(&node.tag_name().name().to_ascii_lowercase().as_str())
                || node.has_attribute("data-drag"))
        {
            removed_until = node.range().end;
            edits.push((node.range(), String::new()));
            continue;
        }
        for attr in node.attributes() {
            let name = attr.name().to_ascii_lowercase();
            let value = attr.value();
            let lower = value.to_ascii_lowercase();
            let has_url = lower.match_indices("url").any(|(at, _)| lower[at + 3..].trim_start().starts_with('('));
            let url_ok = || {
                let Some(inner) = lower
                    .strip_prefix("url")
                    .map(str::trim_start)
                    .and_then(|s| s.strip_prefix('('))
                    .and_then(|s| s.strip_suffix(')'))
                else {
                    return false;
                };
                fragment(inner.trim())
            };
            if name.starts_with("on")
                || ["tabindex", "style", "src", "srcset", "base"].contains(&name.as_str())
                || value.contains('\\')
                || (name == "href" && !fragment(value))
                || (has_url && !url_ok())
            {
                edits.push((attr.range(), String::new()));
            }
        }
    }
    edits.sort_by_key(|(range, _)| range.start);
    let mut result = svg.to_string();
    for (range, replacement) in edits.into_iter().rev() {
        result.replace_range(range, &replacement);
    }
    Ok(result)
}

fn fragment(value: &str) -> bool {
    let Some(id) = value.strip_prefix('#') else { return false };
    let mut chars = id.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || "_:.-".contains(c))
}

#[derive(Default)]
pub struct Detached {
    pub open: bool,
    status: Option<&'static str>,
    drawing: std::sync::Arc<std::sync::Mutex<Drawing>>,
    closed: std::sync::Arc<std::sync::atomic::AtomicBool>,
    focus_requested: bool,
    last: Option<(Result<Option<String>, String>, &'static str)>,
}

#[derive(Default)]
struct Drawing {
    renderer: Option<Renderer>,
    image: Option<(String, u32, egui::TextureHandle)>,
    frames: u32,
    captured: bool,
}

impl Detached {
    pub fn show(&mut self, context: &egui::Context) {
        if self.open {
            context.send_viewport_cmd_to(id(), egui::ViewportCommand::Focus);
        }
        self.open = true;
        self.focus_requested = true;
        self.closed.store(false, std::sync::atomic::Ordering::Relaxed);
        self.status = Some("detached.opened");
    }
    fn close(&mut self) {
        self.open = false;
        self.status = Some("detached.closed");
        self.drawing.lock().unwrap().image = None;
        self.last = None;
    }
    pub fn entry(&mut self, ui: &mut egui::Ui, cx: &Cx) {
        if ui.button(cx.t(if self.open { "detached.show" } else { "detached.open" })).clicked() {
            self.show(cx.egui);
        }
        if let Some(key) = self.status {
            ui.label(cx.t(key));
        }
    }
    pub fn window(&mut self, cx: &mut Cx, snapshot: Option<Snapshot>) {
        if self.closed.swap(false, std::sync::atomic::Ordering::Relaxed) {
            self.close();
        }
        if !self.open {
            return;
        }
        let svg = snapshot.map(|s| safe_svg(&s.viewport_svg)).transpose();
        let context = cx.egui.clone();
        let next = (svg.clone(), cx.tr.language());
        if self.last.as_ref() != Some(&next) {
            self.last = Some(next);
            context.request_repaint_of(id());
        }
        let mut builder = egui::ViewportBuilder::default()
            .with_title(cx.t("detached.title"))
            .with_inner_size([1000., 700.])
            .with_min_inner_size([320., 240.])
            .with_active(self.focus_requested);
        self.focus_requested = false;
        // Keep background proof windows partly visible without activating them.
        if super::proof::panel().as_deref() == Some("detached") {
            if let Some(parent) = context.input(|i| i.viewport().outer_rect) {
                builder = builder.with_position(parent.min - egui::vec2(600., 60.));
            }
        }
        let drawing = self.drawing.clone();
        let closed = self.closed.clone();
        let tr = *cx.tr;
        // A deferred viewport repaints independently. An occluded child cannot
        // stall the editor's immediate painting, and native screenshot events
        // follow the same integration path as the main viewport.
        context.show_viewport_deferred(id(), builder, move |ui, _class| {
            if ui.input(|i| i.viewport().close_requested()) {
                closed.store(true, std::sync::atomic::Ordering::Relaxed);
                ui.ctx().request_repaint_of(egui::ViewportId::ROOT);
                return;
            }
            egui::Panel::top("detached-heading").show(ui, |ui| {
                ui.heading(tr.t("detached.title"));
                ui.label(tr.t("detached.help"));
                if ui.button(tr.t("common.close")).clicked() {
                    closed.store(true, std::sync::atomic::Ordering::Relaxed);
                    ui.ctx().request_repaint_of(egui::ViewportId::ROOT);
                }
            });
            drawing.lock().unwrap().ui(ui, &svg);
        });
    }
}

impl Drawing {
    fn ui(&mut self, ui: &mut egui::Ui, svg: &Result<Option<String>, String>) {
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| {
            let rect = ui.available_rect_before_wrap();
            ui.painter().rect_filled(rect, 0., egui::Color32::WHITE);
            let source = match &svg {
                Ok(Some(s)) => s,
                Ok(None) => return,
                Err(message) => {
                    ui.label(message);
                    return;
                }
            };
            let width = (rect.width() * ui.pixels_per_point()).round().clamp(1., 4096.) as u32;
            if self.image.as_ref().is_none_or(|(previous, size, _)| previous != source || *size != width) {
                let renderer = self.renderer.get_or_insert_with(Renderer::new);
                match renderer.render(source, width) {
                    Ok(raster) => {
                        let image = egui::ColorImage::from_rgba_premultiplied(raster.size, &raster.pixels);
                        self.image = Some((
                            source.clone(),
                            width,
                            ui.ctx().load_texture("detached-drawing", image, egui::TextureOptions::LINEAR),
                        ));
                    }
                    Err(message) => {
                        self.image = None;
                        ui.label(message);
                    }
                }
            }
            if let Some((_, _, texture)) = &self.image {
                let size = texture.size_vec2();
                let size = size * (rect.width() / size.x).min(rect.height() / size.y);
                let target = egui::Rect::from_center_size(rect.center(), size);
                ui.painter().image(
                    texture.id(),
                    target,
                    egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
                    egui::Color32::WHITE,
                );
            }
        });
        // Capture the actual child viewport in opt-in screenshot runs as well.
        if super::proof::panel().as_deref() == Some("detached") && !self.captured {
            self.frames += 1;
            if self.frames == 2 {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
            }
            let image = ui.input(|i| {
                i.raw.events.iter().find_map(|e| match e {
                    egui::Event::Screenshot { image, .. } => Some(image.clone()),
                    _ => None,
                })
            });
            if let Some(image) = image {
                if let Some(path) = std::env::var_os("BIKECRAFT_NATIVE_DOCUMENTS_SCREENSHOT")
                    .or_else(|| std::env::var_os("BIKECRAFT_NATIVE_SCREENSHOT"))
                {
                    let path = std::path::PathBuf::from(path).with_extension("detached.png");
                    let rgba: Vec<u8> = image.pixels.iter().flat_map(|p| p.to_array()).collect();
                    if let Err(message) = crate::drawing::save_png(&path, image.size, &rgba) {
                        eprintln!("{message}");
                    }
                    self.captured = true;
                    if std::env::var_os("BIKECRAFT_NATIVE_DOCUMENTS_SCREENSHOT").is_some() {
                        ui.ctx().send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Close);
                    }
                }
            }
            ui.ctx().request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detached_copy_retains_local_drawing_primitives_but_removes_interactive_and_external_content() {
        let source = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100" onload="bad()" style="color:red"><defs><pattern id="grid"><path d="M0 0H2"/></pattern></defs><script>bad()</script><g data-drag="head"><circle r="3"/></g><image href="file:///private/a.png"/><foreignObject><div xmlns="http://www.w3.org/1999/xhtml">bad</div></foreignObject><rect fill="url( #grid )"/><path stroke="URL (https://example.com/a)"/><use href="#grid"/><use href="https://example.com/a"/><text>Width &amp; height</text></svg>"##;
        let copy = safe_svg(source).unwrap();
        assert!(!copy.contains("bad"));
        assert!(!copy.contains("example.com"));
        assert!(!copy.contains("file:///"));
        assert!(!copy.contains("data-drag"));
        assert!(!copy.contains("onload"));
        assert!(!copy.contains("style="));
        assert!(copy.contains("href=\"#grid\""));
        assert!(copy.contains("url( #grid )"));
        assert!(copy.contains("Width &amp; height"));
        assert!(crate::drawing::ViewBox::parse(&copy).is_some());
        assert!(Renderer::new().render(&copy, 200).is_ok());
        assert_eq!(safe_svg(&copy).unwrap(), copy);
    }

    #[test]
    fn viewport_follows_camera_and_language_without_edits_and_can_close_and_reopen() {
        super::super::testing::with_cx(|cx| {
            let document = cx.project.document().clone();
            let mut detached = Detached::default();
            let context = cx.egui.clone();
            detached.show(&context);
            for language in ["en", "de"] {
                cx.project.set_drawing_language(language).unwrap();
                let source = cx.project.preview()["svg"].as_str().unwrap();
                let view = crate::drawing::ViewBox { x: -200., y: -800., width: 1000., height: 700. };
                let snapshot = Snapshot {
                    svg: source.into(),
                    viewport_svg: super::super::export::viewport_svg(source, view),
                    viewport: [1000, 700],
                    document: document.clone(),
                    view: "side".into(),
                    language: language.into(),
                };
                let _ = context.run_ui(egui::RawInput::default(), |_| detached.window(cx, Some(snapshot.clone())));
                assert!(detached
                    .drawing
                    .lock()
                    .unwrap()
                    .image
                    .as_ref()
                    .unwrap()
                    .0
                    .contains("viewBox=\"-200 -800 1000 700\""));
                assert!(!detached.drawing.lock().unwrap().image.as_ref().unwrap().0.contains("data-drag="));
            }
            detached.close();
            assert!(!detached.open);
            assert!(detached.drawing.lock().unwrap().image.is_none());
            detached.show(&context);
            assert!(detached.open);
            assert_eq!(cx.project.document(), &document);
            assert!(!cx.project.is_modified());
        });
    }
}
