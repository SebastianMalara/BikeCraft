//! The beginner size guide (#196): the suggestion from height and inseam against
//! the core's standover per starter size, and the approximate inseam on the
//! metal starter cards of Start.

use bikecraft_egui::app::BikeCraftApp;
use bikecraft_egui::i18n::Lang;
use bikecraft_egui::settings::Settings;
use bikecraft_egui::sizing::{self, Fit};
use egui::Vec2;
use egui_kittest::Harness;

type State = Option<BikeCraftApp>;

fn harness(size: Vec2) -> Harness<'static, State> {
    let settings = Settings { lang: Lang::En, ..Settings::default() };
    let mut h = Harness::builder().with_size(size).with_pixels_per_point(1.0).with_max_steps(12).build_ui_state(
        move |ui, app: &mut State| {
            let app = app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), settings.clone(), false));
            app.ui(ui);
        },
        None,
    );
    for _ in 0..4 {
        h.step();
    }
    h
}

fn app<'a>(h: &'a mut Harness<'static, State>) -> &'a mut BikeCraftApp {
    h.state_mut().as_mut().expect("app")
}

fn road_standovers(a: &BikeCraftApp) -> [f64; 3] {
    sizing::family_standovers(a.engine.resources(), "endurance_road").expect("core standovers")
}

/// #196: the guide suggests a size from the inseam and the standover the core
/// solves for each size, estimates a missing inseam from height, and flags
/// riders outside the range. Approximate, and said so.
#[test]
fn size_guide_follows_the_inseam_and_the_core_standover() {
    let mut h = harness(Vec2::new(1280.0, 720.0));
    let a = app(&mut h);
    let s = road_standovers(a);
    assert!(s[0] < s[1] && s[1] < s[2], "{s:?}");
    let pick = |inseam: f64| sizing::guide(s, None, Some(inseam)).unwrap();
    assert_eq!(pick(800.0).suggested, 0);
    assert_eq!(pick(840.0).suggested, 1);
    assert_eq!(pick(880.0).suggested, 2);
    assert_eq!(pick(760.0).fit, Fit::BelowSmallest);
    assert_eq!(pick(960.0).fit, Fit::AboveLargest);
    assert_eq!(pick(840.0).fit, Fit::Within);
    assert!((pick(840.0).clearance_mm[1] - (840.0 - s[1])).abs() < 1e-9);
    // Height alone: the core's ANSUR II estimate, marked as estimated.
    let g = sizing::guide(s, Some(1750.0), None).unwrap();
    assert!(g.estimated);
    assert_eq!(Some(g.inseam_mm), sizing::estimated_inseam(1750.0));
    assert_eq!(g.suggested, 1);
    // A measured inseam wins over height.
    assert_eq!(sizing::guide(s, Some(1750.0), Some(880.0)).unwrap().suggested, 2);
    assert!(sizing::guide(s, None, None).is_none());
}

/// #196: every metal starter card names the approximate inseam its size suits,
/// in the interface language and unit; other starters show none.
#[test]
fn starter_cards_show_approximate_inseam_ranges() {
    let mut h = harness(Vec2::new(1280.0, 720.0));
    let a = app(&mut h);
    let units = a.settings.units;
    let res = a.engine.resources();
    let s = a.starters.clone();
    let metal: Vec<_> = s.iter().filter(|(id, _, _)| id.starts_with("metal_")).collect();
    assert_eq!(metal.len(), 18);
    for (id, _, _) in &metal {
        let line = sizing::card_line(Lang::En, units, res, id).unwrap_or_else(|| panic!("{id}"));
        assert!(line.contains("inseam") && line.contains("approximate"), "{id}: {line}");
    }
    assert!(sizing::card_line(Lang::En, units, res, "road").is_none());
    let it = sizing::card_line(Lang::It, units, res, "metal_endurance_road_m").unwrap();
    assert!(it.contains("cavallo") && it.contains("indicativo"), "{it}");
    let ranges = sizing::inseam_ranges(road_standovers(a));
    assert!(ranges[0].0.is_none() && ranges[2].1.is_none());
    assert_eq!(ranges[0].1, ranges[1].0);
    assert_eq!(ranges[1].1, ranges[2].0);
}
