//! Linux desktop entry point. Desktop environments pass the selected project path in argv.

#[cfg(target_os = "linux")]
fn main() -> eframe::Result {
    use bikecraft_egui::io::{Msg, Purpose};

    let size = bikecraft_egui::app::env("size")
        .and_then(|s| s.split_once('x').and_then(|(w, h)| Some([w.parse::<f32>().ok()?, h.parse::<f32>().ok()?])))
        .unwrap_or([1650.0, 962.0]);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(size)
            .with_min_inner_size([960.0, 640.0])
            .with_app_id("bikecraft")
            .with_title("BikeCraft"),
        persist_window: false,
        ..Default::default()
    };
    eframe::run_native(
        "BikeCraft",
        options,
        Box::new(|cc| {
            bikecraft_egui::forms::genera::set_waker(cc.egui_ctx.clone());
            let mut app = bikecraft_egui::EframeApp::new(cc, false);
            if let Some(path) = std::env::args_os().nth(1).map(std::path::PathBuf::from) {
                let label = path.display().to_string();
                let purpose =
                    if path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("bcad")) { Purpose::Bcad } else { Purpose::Project };
                match std::fs::read(&path) {
                    Ok(bytes) => {
                        let _ = app.app.tx.send(Msg::Opened { purpose, label, path: Some(path), bytes });
                    }
                    Err(error) => app.app.toast(format!("{label}: {error}"), true),
                }
            }
            Ok(Box::new(app))
        }),
    )
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("The BikeCraft Linux launcher requires Linux.");
    std::process::exit(1);
}
