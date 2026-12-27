//! Workshop stock belongs to the browser or installation, never to the project.
//! The four cells follow the CSV order. Stored lengths are always millimetres.
use super::*;

const KEY: &str = "bikecraft.stock.v1";
const HEADER: [&str; 4] = ["spec", "length_mm", "quantity", "location"];
type Row = [String; 4];

const FIELDS: [&str; 4] = ["inventory.spec", "inventory.mm", "inventory.qty", "inventory.at"];

fn validate_row([spec, length, qty, location]: &Row) -> Result<u32, usize> {
    if spec.trim().is_empty()
        || spec.contains(['\n', '\r'])
        || bikecraft_core::parts::split_pin(spec).map_or(spec.as_str(), |(reference, _)| reference).len() > 80
    {
        return Err(0);
    }
    if !length.parse::<f64>().is_ok_and(|v| (1.0..=10000.0).contains(&v)) {
        return Err(1);
    }
    let qty = qty.parse::<u32>().ok().filter(|v| (1..=100).contains(v)).ok_or(2usize)?;
    if location.len() > 80 || location.contains([';', '\n', '\r']) {
        return Err(3);
    }
    Ok(qty)
}

fn valid(rows: &[Row]) -> bool {
    let mut total = 0;
    rows.iter().all(|row| {
        validate_row(row).is_ok_and(|qty| {
            total += qty;
            total <= 500
        })
    })
}

pub(super) fn read(app: &BikeCraftApp) -> Result<Vec<Row>, String> {
    let error = || app.lang().t("inventory.storage").to_owned();
    let Some(text) = app.store.get(KEY).map_err(|_| error())? else { return Ok(Vec::new()) };
    let rows: Vec<Row> = serde_json::from_str(&text).map_err(|_| error())?;
    valid(&rows).then_some(rows).ok_or_else(error)
}

pub(super) fn export(app: &BikeCraftApp) -> Result<Export, String> {
    let mut csv = HEADER.join(",") + "\r\n";
    for mut row in read(app)? {
        // Preserve literal apostrophes alongside the CSV writer's formula guard.
        for cell in &mut row {
            if cell.starts_with('\'') {
                cell.insert(0, '\'');
            }
        }
        bikecraft_core::write_csv_row(&mut csv, row);
    }
    Ok(Export::ready("bikecraft-stock.csv", csv))
}

fn import(bytes: &[u8]) -> Option<Vec<Row>> {
    if bytes.len() > 256 * 1024 {
        return None;
    }
    let text = std::str::from_utf8(bytes).ok()?.trim_start_matches('\u{feff}');
    let mut records = bikecraft_host::csv_import::Records::new(text, ',');
    let header = records.next()?.ok()?;
    if header != HEADER && header != HEADER[..3] {
        return None;
    }
    let mut rows = Vec::new();
    for record in records {
        let mut cells = record.ok()?;
        if cells.len() != header.len() || rows.len() == 500 {
            return None;
        }
        if cells.len() == 3 {
            cells.push(String::new());
        }
        let mut row: Row = cells.try_into().ok()?;
        for cell in &mut row {
            *cell = cell.trim().to_owned();
            if cell.strip_prefix('\'').is_some_and(|s| s.starts_with(['\'', '=', '+', '-', '@'])) {
                cell.remove(0);
            }
        }
        row[1] = row[1].parse::<f64>().ok()?.to_string();
        row[2] = row[2].parse::<u32>().ok()?.to_string();
        rows.push(row);
    }
    Some(rows)
}

pub(super) fn view(ctx: &Ctx, form: &mut Form, report: &Value) {
    let rows = match read(ctx.app) {
        Ok(rows) => rows,
        Err(e) => {
            form.notes.push(e);
            return;
        }
    };
    #[cfg(target_family = "wasm")]
    if crate::selfhost::stock_failed() {
        form.notes.push(ctx.t("inventory.unsaved"));
    }
    let selected = ctx.sel("inventory.row", "");
    let edit = selected.parse::<usize>().ok().and_then(|i| rows.get(i));
    let mut options = vec![(String::new(), ctx.t("inventory.new"))];
    let mut values = [String::new(), String::new(), "1".into(), String::new()];
    // Offer the frame's stock codes as starting points, also allowing free entry.
    for member in array(&report["cutlist"]["members"]) {
        let stock = &member["stock"];
        let (Some(code), Some(mm)) = (stock["code"].as_str(), stock["length_mm"].as_f64()) else { continue };
        let id = member["id"].as_str().unwrap_or_default();
        let spec = if code == "CUSTOM" { format!("CUSTOM {}", stock["source"].as_str().unwrap_or_default()) } else { code.to_owned() };
        options.push((id.into(), format!("{} · {} · {} mm", member_label(ctx.lang, id), spec, mm)));
        if selected == id {
            values[0] = spec;
            values[1] = mm.to_string();
        }
    }
    for (i, [spec, mm, qty, at]) in rows.iter().enumerate() {
        options.push((i.to_string(), format!("#{} · {spec} · {mm} mm ×{qty} · {at}", i + 1)));
    }
    form.push(selector("inventory.row", &ctx.t("shop.piece"), options, &selected));
    let [spec, mm, qty, at] = edit.unwrap_or(&values);
    form.push(Field::new("inventory.spec", ctx.t("shop.spec"), Kind::Text, spec));
    let length = mm.parse().map(|n| ctx.units.show(n).to_string()).unwrap_or_default();
    form.push(Field::new(
        "inventory.mm",
        ctx.t("inventory.length"),
        Kind::Number { unit: Unit::Mm, min: Some(1.), max: Some(10000.) },
        length,
    ));
    form.push(Field::new("inventory.qty", ctx.t("inventory.qty"), Kind::Number { unit: Unit::Plain, min: Some(1.), max: Some(100.) }, qty));
    form.push(Field::new("inventory.at", ctx.t("inventory.at"), Kind::Text, at));
    form.push(button("inventory.save", ctx.t(if edit.is_some() { "save" } else { "componenti.add" })));
    form.push(button(WINDOW_APPLY, ctx.t("apply")));
    if edit.is_some() {
        form.push(button("inventory.remove", ctx.t("componenti.remove")));
    }
    form.push(button("inventory.use", ctx.t("inventory.use")));
    form.push(button("inventory.import", ctx.t("inventory.import")));
    form.push(button("inventory.export", ctx.t("inventory.export")).hint(ctx.t("inventory.help")));
    let columns =
        vec!["#".into(), ctx.t("shop.spec"), format!("{} (mm)", ctx.t("inventory.length")), ctx.t("inventory.qty"), ctx.t("inventory.at")];
    let rows = rows
        .into_iter()
        .enumerate()
        .map(|(i, row)| {
            let mut cells = vec![(i + 1).to_string()];
            cells.extend(row);
            cells
        })
        .collect();
    form.push(Field::new("inventory.rows", ctx.t("cmd.tube_stock"), Kind::Table { columns, rows }, ""));
}

/// Side-effect-free counterpart of [`action`] for [`WINDOW_APPLY`].
pub(super) fn check_apply(
    app: &BikeCraftApp,
    form: &Form,
    draft: &[String],
    sel: &BTreeMap<String, String>,
) -> Result<(), String> {
    let lang = app.lang();
    let invalid = || lang.t("inventory.invalid").to_owned();
    let mut rows = read(app).map_err(|_| lang.t("inventory.storage").to_owned())?;
    let index = sel.get("inventory.row").and_then(|s| s.parse::<usize>().ok());
    let text = |key| form.fields.iter().zip(draft).find(|(f, _)| f.key == key).map(|(_, v)| v.trim()).unwrap_or_default();
    let mut row = FIELDS.map(|key| text(key).to_owned());
    row[1] = parse(app.settings.units, Unit::Mm, &row[1]).map_or_else(String::new, |mm| mm.to_string());
    let qty = validate_row(&row).map_err(|cell| {
        let key = FIELDS[cell];
        form.field(key).map_or_else(invalid, |field| {
            let units = app.settings.units;
            let (min, max) = match cell {
                1 => {
                    let dim = |v, upper| crate::forms::limit_text(lang, units, crate::forms::Unit::Mm, v, upper);
                    (dim(1., false), dim(10_000., true))
                }
                2 => ("1".into(), "100".into()),
                _ => return format!("{}\n{}", field.label, invalid()),
            };
            lang.f("geometry.range.closed", &[("field", &field.label), ("min", &min), ("max", &max)])
        })
    })?;
    row[2] = qty.to_string();
    if let Some(i) = index {
        *rows.get_mut(i).ok_or_else(invalid)? = row;
    } else {
        rows.push(row);
    }
    if !valid(&rows) {
        return Err(invalid());
    }
    Ok(())
}

pub(super) fn action(app: &mut BikeCraftApp, key: &str) -> Outcome {
    let lang = app.lang();
    let invalid = || lang.t("inventory.invalid").to_owned();
    if key == "inventory.use" {
        if app.panel_pending() {
            action(app, "inventory.save")?;
        }
        // Replace a manual estimate without resetting the builder's saw.
        let kerf = ["stock_try", "stock"].into_iter().find_map(|k| {
            let v: Value = serde_json::from_str(&sel_of(app, k)?).ok()?;
            v["kerf_mm"].as_f64().filter(|v| (0.0..=10.).contains(v))
        });
        forget(app, &["stock_try", "stock", "status"]);
        if let Some(kerf) = kerf {
            store(app, "stock", json!({"kerf_mm": kerf}).to_string());
        }
        app.form_select("view", "stock".into());
        return Ok(None);
    }
    let mut rows = read(app)?;
    let index = sel_of(app, "inventory.row").and_then(|s| s.parse::<usize>().ok());
    match key {
        "inventory.import" => {
            let Some((_, bytes)) = app.take_panel_file() else {
                app.pick_panel_file("inventory.import");
                return Ok(None);
            };
            rows.extend(import(&bytes).ok_or_else(invalid)?);
        }
        "inventory.remove" => {
            rows.remove(index.filter(|i| *i < rows.len()).ok_or_else(invalid)?);
        }
        "inventory.save" | WINDOW_APPLY => {
            let form = app.form().ok_or_else(invalid)?;
            let draft = &app.panel().ok_or_else(invalid)?.draft;
            let text = |key| form.fields.iter().zip(draft).find(|(f, _)| f.key == key).map(|(_, v)| v.trim()).unwrap_or_default();
            let mut row = FIELDS.map(|key| text(key).to_owned());
            row[1] = parse(app.settings.units, Unit::Mm, &row[1]).map_or_else(String::new, |mm| mm.to_string());
            let qty = validate_row(&row).map_err(|cell| {
                let key = FIELDS[cell];
                let message = form.field(key).map_or_else(invalid, |field| {
                    let units = app.settings.units;
                    let (min, max) = match cell {
                        1 => {
                            let dim = |v, upper| crate::forms::limit_text(lang, units, crate::forms::Unit::Mm, v, upper);
                            (dim(1., false), dim(10_000., true))
                        }
                        2 => ("1".into(), "100".into()),
                        _ => return format!("{}\n{}", field.label, invalid()),
                    };
                    lang.f("geometry.range.closed", &[("field", &field.label), ("min", &min), ("max", &max)])
                });
                app.invalid_panel_field(key, message)
            })?;
            row[2] = qty.to_string();
            if let Some(i) = index {
                *rows.get_mut(i).ok_or_else(invalid)? = row;
            } else {
                rows.push(row);
            }
        }
        _ => return Ok(None),
    }
    if !valid(&rows) {
        return Err(if matches!(key, "inventory.save" | WINDOW_APPLY) { app.invalid_panel_field(FIELDS[2], invalid()) } else { invalid() });
    }
    app.store.set(KEY, &json!(rows).to_string()).map_err(|_| lang.t("inventory.storage").to_owned())?;
    forget(app, &["inventory.row", "status"]);
    app.reset_draft();
    Ok(None)
}

pub(super) fn comparison(ctx: &Ctx, form: &mut Form, result: &Value) {
    let plan = &result["plan"];
    let mut rows = Vec::new();
    for piece in [&plan["pieces"], &plan["buy"], &plan["unplanned"]].into_iter().flat_map(array) {
        for cut in array(&piece["cuts"]) {
            let member = cut["member"].as_str().unwrap_or_default();
            let status = if piece["source"] == "hand" {
                let mut from = ctx.lang.f("inventory.from", &[("length", &length(ctx.lang, &piece["length_mm"]))]);
                if let Some(at) = piece["location"].as_str() {
                    from += &format!(" ({at})");
                }
                from
            } else if let Some(mm) = result["short_mm"][member].as_f64() {
                ctx.lang.f("inventory.short", &[("length", &decimal(ctx.lang, (mm * 100. - 1e-6).ceil() / 100.))])
            } else {
                ctx.t("inventory.buy")
            };
            rows.push(vec![
                member_label(ctx.lang, member),
                bikecraft_core::parts::label(piece["spec"].as_str().unwrap_or_default()).into(),
                status,
            ]);
        }
    }
    let columns = ["shop.tube", "shop.spec", "shop.sourceCol"].map(|k| ctx.t(k)).to_vec();
    form.push(Field::new("inventory.comparison", ctx.t("shop.plan"), Kind::Table { columns, rows }, ""));
}
