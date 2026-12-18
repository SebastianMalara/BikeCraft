//! Links never silently create a member. For a new solvable size, selecting
//! a destination changes the Create button. An unsolved draft can be paused
//! while the designer fixes the named base or an existing member.
use super::*;

pub(super) struct Link {
    command: &'static str,
    part: String,
}

impl Link {
    pub fn new(command: &'static str, part: &str) -> Self {
        Self { command, part: part.into() }
    }
    pub fn label(&self, l: Lang) -> String {
        let title = crate::commands::find(self.command).unwrap().label(l);
        if self.part.is_empty() || self.command == "assisted_fit" {
            return title.to_owned();
        }
        format!("{title} · {}", crate::workspace::part_label(l, &self.part))
    }
    pub fn open(&self, app: &mut BikeCraftApp, ctx: &egui::Context, measurements: &Value) {
        app.run_command(self.command, ctx);
        if let Some(panel) = app.panel_mut().filter(|p| p.cmd == self.command) {
            if self.command == "cut_list" {
                panel.sel.insert("view".into(), "cutlist".into());
            }
            if matches!(self.command, "profile" | "cut_list") {
                panel.sel.insert("member".into(), self.part.clone());
            }
            if self.command == "assisted_fit" && !self.part.is_empty() {
                panel.sel.insert("target_bike".into(), self.part.clone());
            }
            app.reset_draft();
            if self.command == "assisted_fit" {
                if let Some(form) = app.form() {
                    for (i, f) in form.fields.iter().enumerate() {
                        if let Some(n) = f.key.strip_prefix("measurement:").and_then(|k| measurements[k].as_f64()) {
                            let text = app.settings.units.format(n, app.lang());
                            app.panel_mut().unwrap().draft[i] = text;
                        }
                    }
                }
            }
        }
    }
}

fn tube(member: &str) -> Link {
    let cmd = match member {
        "top_tube" | "down_tube" | "seat_tube" => "profile",
        "head_tube" | "bb_shell" => "tube_catalog",
        id if id.starts_with("extra_tube_") => "add_tube",
        _ => "rear_triangle",
    };
    Link::new(cmd, member)
}

fn links(code: &str, w: &Value) -> Vec<Link> {
    let detail = &w["detail"];
    let member = detail["member"].as_str().unwrap_or_default();
    let commands: &[&str] = match code {
        "tube_intersection" if !member.is_empty() => {
            return [member, detail["other"].as_str().unwrap_or_default()].iter().filter(|s| !s.is_empty()).map(|s| tube(s)).collect()
        }
        "tube_intersection" | "rear_clearance" => &["rear_triangle", "wheels"],
        "stock_short" | "butt_short" | "cut_incomplete" | "sockets_overlap" => {
            return vec![tube(member), Link::new("joints", ""), Link::new("cut_list", member)]
        }
        "toe_unchecked" if detail["missing"] == "shoes" => &["shoes", "steering"],
        "toe_unchecked" => &["cranks", "shoes", "steering"],
        "toe_overlap" | "toe_indeterminate" => &["steering", "shoes", "wheels"],
        "front_clearance" | "front_clearance_unchecked" => &["fork", "wheels", "steering"],
        "angle_limit" => &["primary", "solve_modes"],
        "check_station" => &["topology", "profile"],
        "rear_clearance_unchecked" | "rear_tire_overlap" => &["rear", "wheels"],
        "fender_tire_overlap" | "mudguards" => &["fenders", "wheels"],
        "post_insertion" | "post_range" | "post_obstruction" | "post_bore" | "post_depth_unchecked" | "post_bore_unchecked" => {
            &["seatpost", "saddle"]
        }
        "standover_shortfall" | "invalid_band" | "band_gap" | "height_out_of_range" | "rider_unchecked" => &["rider_profile", "primary"],
        "load_and_use" => &["material", "mass"],
        "fit_target" | "rider_fit" => &["assisted_fit"],
        "headset" => &["headset", "fork"],
        "torch_access" | "thin_wall" | "back_purge" | "heat_treatment" => &["joints"],
        "workshop_unchecked" => &["cut_list"],
        _ => &["connections", "tube_catalog"],
    };
    commands.iter().map(|cmd| Link::new(cmd, "")).collect()
}

fn description(l: Lang, code: &str, w: &Value) -> String {
    let detail = &w["detail"];
    let key = format!("joints.note.{code}");
    if l.has(&key) {
        let joint = w["path"].as_str().unwrap_or_default().rsplit('/').next().unwrap_or_default();
        return l.f(&key, &[("joint", l.t(&format!("shop.jointLabels.{joint}"))), ("value", &mm(l, &detail["value"]))]);
    }
    match code {
        "butt_short" | "sockets_overlap" => crate::forms::officina::cut_diagnostic(l, detail),
        "angle_limit" => format!(
            "{} · {} {:+.1}°",
            l.t("run.angle_limit"),
            l.t(if detail["field"] == "head_angle" { "run.ha" } else { "run.sa" }),
            detail["change_deg"].as_f64().unwrap_or_default()
        ),
        "toe_unchecked" if detail["missing"] == "shoes" => l.t("run.addShoes").into(),
        "toe_unchecked" => l.t("run.shoes").into(),
        "toe_overlap" => l.t("run.hit").into(),
        "toe_indeterminate" => l.t("run.unknown").into(),
        "height_out_of_range" => l.t("run.range").into(),
        "standover_shortfall" => l.t("run.short").into(),
        _ => {
            let key = format!("run.{code}");
            let mut s = if l.has(&key) { l.t(&key).to_owned() } else { code.replace('_', " ") };
            for field in ["gap_mm", "rear_wheel_gap_mm", "shortfall_mm"] {
                if detail[field].is_number() {
                    s.push_str(&format!(" · {} mm", mm(l, &detail[field])));
                }
            }
            s
        }
    }
}

pub(super) fn diagnostics(ui: &mut Ui, l: Lang, row: &Value, link: &mut Option<Link>) {
    for w in row["warnings"].as_array().into_iter().flatten().chain(row["review"].as_array().into_iter().flatten()) {
        let code = w["code"].as_str().or_else(|| w.as_str()).unwrap_or_default();
        ui.horizontal_wrapped(|ui| {
            ui.label(description(l, code, w)).on_hover_text(w["path"].as_str().unwrap_or_default());
            for dest in links(code, w) {
                if ui.link(dest.label(l)).clicked() {
                    *link = Some(dest);
                }
            }
        });
    }
}

pub(super) fn fit(ui: &mut Ui, l: Lang, row: &Value, cell: &mut Value, link: &mut Option<Link>) {
    let post = &row["post"];
    if post["insertion_mm"].is_number() {
        ui.horizontal_wrapped(|ui| {
            ui.label(format!(
                "{} {} · {}–{}",
                l.t("seat.insertion_mm"),
                mm(l, &post["insertion_mm"]),
                mm(l, &post["min_insertion_mm"]),
                mm(l, &post["max_insertion_mm"])
            ));
            ui.label(format!(
                "{} {}–{}",
                l.t("seat.exposed_length_mm"),
                mm(l, &post["min_extension_mm"]),
                mm(l, &post["max_extension_mm"])
            ));
            ui.label(format!(
                "{} {}–{} mm",
                l.t("fit.target.saddle_height"),
                mm(l, &post["saddle_range_mm"][0]),
                mm(l, &post["saddle_range_mm"][1])
            ));
            ui.label(format!("{} {} mm", l.t("run.setback"), mm(l, &post["saddle_setback_mm"])));
            ui.label(format!("{} {} mm", l.t("run.effective"), mm(l, &row["solved"]["effective_reach"])));
        });
    }
    ui.collapsing(l.t("run.contacts"), |ui| {
        for target in row["fit"].as_array().into_iter().flatten() {
            let name = target["id"].as_str().unwrap();
            ui.horizontal_wrapped(|ui| {
                if ui.link(l.t(&format!("fit.target.{name}"))).clicked() {
                    *link = Some(Link::new("assisted_fit", name));
                }
                for (i, k) in target["inputs"].as_array().unwrap().iter().enumerate() {
                    let k = k.as_str().unwrap();
                    let at = &target["current_mm"][i];
                    let label = format!("{} · {}", l.t(&format!("fit.input.{k}")), mm(l, at));
                    input(ui, l, &label, &mut cell["fit"][k], at.as_f64().unwrap_or_default());
                }
            });
            let s = &target["suggestion"];
            if s.is_object() && target["status"] == "proposal" {
                let message = if name.starts_with("saddle") {
                    format!("{} {}", l.t("seat.exposed_length_mm"), mm(l, &s["exposed_length_mm"]))
                } else {
                    format!(
                        "{} {} mm · {} {}°",
                        l.t("library.field.stem_length_mm"),
                        mm(l, &s["stem_length_mm"]),
                        l.t("library.field.stem_angle_deg"),
                        mm(l, &s["stem_angle_deg"])
                    )
                };
                ui.label(format!("{} · {message}", l.t("run.proposed")));
                if s["frame_change"] == true {
                    ui.label(l.t("run.frameChange"));
                }
            } else if target["status"] != "unchecked" {
                ui.label(l.t("run.fit_target"));
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn diagnostic_links_target_real_commands_and_the_named_tube() {
        let w = json!({"detail":{"member":"down_tube","other":"top_tube"}});
        let ctx = egui::Context::default();
        let mut app = BikeCraftApp::new(&ctx, Default::default(), false);
        app.new_from_starter("metal_endurance_road_m");
        let before = app.doc().document.clone();
        let links_for_pair = links("tube_intersection", &w);
        assert_eq!(links_for_pair.len(), 2);
        links_for_pair[0].open(&mut app, &ctx, &Value::Null);
        let panel = app.panel().unwrap();
        assert_eq!(panel.cmd, "profile");
        assert_eq!(panel.sel["member"], "down_tube");
        app.close_panel();
        Link::new("assisted_fit", "saddle_height").open(&mut app, &ctx, &json!({"saddle_height":724.}));
        assert_eq!(app.panel().unwrap().sel["target_bike"], "saddle_height");
        assert!(app.panel_pending());
        assert_eq!(before, app.doc().document);
        for code in [
            "post_range",
            "toe_unchecked",
            "headset",
            "mudguards",
            "rear_tire_overlap",
            "butt_short",
            "load_and_use",
            "invalid_band",
            "rear_clearance",
            "sampled_envelopes",
        ] {
            for link in links(code, &w) {
                assert_ne!(link.label(Lang::En), "?");
            }
        }
    }
}
