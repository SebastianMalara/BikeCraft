//! #240: the cutting stock plan of a workshop cut list. Each member's cut goes
//! onto a stock piece in hand, else onto a new purchasable piece of its
//! catalogue length, else it is bought to order. A non-consuming estimate:
//! nothing is reserved. Conventions and worked cases:
//! `tests/fixtures/workshop_wave3/stock-240.json`.
//!
//! The core's `frame.workshop` calls [`plan`] (feature `stock-plan`, on in the
//! core CLI). The egui app sends [`run`] to the lazy export worker, so the web
//! startup module does not carry the planner or the typed-pieces parser.
use serde::Serialize;
use serde_json::{json, Value};

const EPS: f64 = 1e-6;

/// The error of a refused request (the app shows its own message).
pub const INVALID: &str = "Invalid stock pieces or saw kerf";

/// One member to cut. `lead_mm` is the stock before the cut at the member's
/// start and end (declared trim plus the cut's shallowest point). A `fixed`
/// part (butted, tapered or bent stock) keeps its declared trims and
/// orientation, alone on its piece; plain-gauge parts pack end to end.
pub struct Part {
    pub member: String,
    pub spec: String,
    /// Saw blank, including the workshop's rounded filing allowance.
    pub cut_mm: f64,
    /// Distance from each saw cut to the finished tip, in stock orientation.
    pub filing_mm: [f64; 2],
    pub lead_mm: [f64; 2],
    pub reversed: bool,
    pub fixed: bool,
    /// The catalogue stock length, to buy and to match a fixed layout.
    pub stock_mm: Option<f64>,
    /// Incomplete stock identity (e.g. `CUSTOM` without a section key): keep
    /// the member on its own piece instead of packing it with another.
    pub separate: bool,
}

#[derive(Serialize)]
struct Cut<'a> {
    member: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    from_mm: Option<f64>,
    to_mm: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    finished_mm: Option<[f64; 2]>,
    reversed: bool,
}

/// A row of the plan: a stock piece (`hand` or `buy`) with its cuts, or a
/// member to order to length (`special_order`) or without stock (`no_stock`).
#[derive(Serialize)]
struct Row<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<String>,
    spec: &'a str,
    source: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    location: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    length_mm: Option<f64>,
    cuts: Vec<Cut<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    offcut_mm: Option<f64>,
    #[serde(skip)]
    separate: bool,
}

/// The parts of the workshop report's `cutlist.members`: the members cut from
/// declared stock, and the others (no stock length) with their cut lengths.
pub fn parts(members: &Value) -> (Vec<Part>, Vec<(String, f64)>) {
    let mut parts = Vec::new();
    let mut unplanned = Vec::new();
    for m in members.as_array().into_iter().flatten() {
        let id = m["id"].as_str().unwrap_or_default().to_owned();
        let lengths = &m["lengths"];
        let tip_span = lengths["cut_mm"]
            .as_f64()
            .or_else(|| m["developed_length_mm"].as_f64())
            .unwrap_or(0.);
        let cut_mm = lengths["rough_cut_mm"]
            .as_f64()
            .unwrap_or(tip_span)
            .max(tip_span);
        let s = &m["stock"];
        let (Some(code), Some(stock_mm)) = (s["code"].as_str(), s["length_mm"].as_f64()) else {
            unplanned.push((id, cut_mm));
            continue;
        };
        // The cut starts at the shallowest point of each end's miter, where
        // the two cuts pair into lengths.
        let shallow = |i: usize| {
            let c = &m["cuts"][i];
            match (
                c["outer_depth_mm"][0].as_f64(),
                c["inner_depth_mm"][0].as_f64(),
            ) {
                (Some(a), Some(b)) if lengths.is_object() => a.min(b),
                _ => 0.,
            }
        };
        let trim = |k: &str| s[k].as_f64().unwrap_or(0.);
        // Preserve the finished trim datum. A square end needs no filing.
        // Leave the rounding surplus at the far end of the stock.
        let extra = cut_mm - tip_span;
        let near = usize::from(s["reversed"] == true);
        let allowance = lengths["filing_allowance_mm"].as_f64().unwrap_or(extra);
        let before = if m["cuts"][near]["kind"] == "square" {
            0.
        } else if m["cuts"][1 - near]["kind"] == "square" {
            allowance
        } else {
            allowance / 2.
        };
        parts.push(Part {
            member: id,
            spec: match code {
                "CUSTOM" => format!("CUSTOM {}", s["source"].as_str().unwrap_or_default()),
                _ => code.to_owned(),
            },
            cut_mm,
            filing_mm: [before, extra - before],
            lead_mm: [
                trim("trim_start_mm") + shallow(0),
                trim("trim_end_mm") + shallow(1),
            ],
            reversed: s["reversed"] == true,
            fixed: s["fixed_layout"] == true,
            stock_mm: Some(stock_mm),
            separate: code == "CUSTOM",
        });
    }
    (parts, unplanned)
}

/// Put `part` on the first piece that fits: a fixed part alone at its
/// declared trims on a piece of its stock length, a plain one after the last cut.
fn place<'a>(pieces: &mut [Row<'a>], part: &'a Part, kerf: f64) -> bool {
    pieces.iter_mut().any(|piece| {
        if piece.separate || (part.separate && !piece.cuts.is_empty()) {
            return false;
        }
        let length = piece.length_mm.unwrap_or(0.);
        let from = if part.fixed {
            if !piece.cuts.is_empty() || part.stock_mm.is_some_and(|l| (l - length).abs() > 0.5) {
                return false;
            }
            let start = part.lead_mm[usize::from(part.reversed)] - part.filing_mm[0];
            if start < -EPS {
                return false;
            }
            start.max(0.)
        } else {
            piece.cuts.last().map_or(0., |c| c.to_mm + kerf)
        };
        let fits = piece.spec == part.spec && from + part.cut_mm + kerf <= length + EPS;
        if fits {
            piece.cuts.push(Cut {
                member: &part.member,
                from_mm: Some(from),
                to_mm: from + part.cut_mm,
                finished_mm: (part.filing_mm != [0.; 2]).then_some([
                    from + part.filing_mm[0],
                    from + part.cut_mm - part.filing_mm[1],
                ]),
                reversed: part.reversed,
            });
            if part.separate || part.fixed {
                piece.separate = true;
            }
        }
        fits
    })
}

/// The plan and its CSV (`project` in the first column) for the report's
/// `cutlist.members`. `stock` is `frame.workshop`'s optional `{"kerf_mm",
/// "pieces": [{"spec", "length_mm", "quantity", "id", "location"}]}`.
pub fn plan(project: &str, members: &Value, stock: &Value) -> Result<(Value, String), String> {
    let (parts, unplanned) = parts(members);
    plan_parts(project, &parts, &unplanned, stock)
}

/// Whether `spec` fits one stock line: up to 80 bytes, or the full key of a
/// pinned part (`user:<id>@sha256:<64 hex>`), whose reference keeps that
/// limit. Plans match pinned stock on the full key, so it cannot be shortened.
pub fn spec_fits(spec: &str) -> bool {
    let reference = match spec.rsplit_once("@sha256:") {
        Some((reference, hex)) if hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit()) => {
            reference
        }
        _ => spec,
    };
    !spec.trim().is_empty() && reference.len() <= 80
}

/// [`plan`] with each tube in the CSV's `cuts` cell written as `name` calls
/// it: the app's files are read by people. The plan keeps the ids.
pub fn plan_named(
    project: &str,
    members: &Value,
    stock: &Value,
    name: &dyn Fn(&str) -> String,
) -> Result<(Value, String), String> {
    let (parts, unplanned) = parts(members);
    named_parts(project, &parts, &unplanned, stock, name)
}

/// [`plan`] of given parts; `unplanned` are the members without stock.
pub fn plan_parts(
    project: &str,
    parts: &[Part],
    unplanned: &[(String, f64)],
    stock: &Value,
) -> Result<(Value, String), String> {
    named_parts(project, parts, unplanned, stock, &str::to_owned)
}

fn named_parts(
    project: &str,
    parts: &[Part],
    unplanned: &[(String, f64)],
    stock: &Value,
    name: &dyn Fn(&str) -> String,
) -> Result<(Value, String), String> {
    let invalid = || INVALID.to_owned();
    let only = |v: &Value, keys: &[&str]| {
        v.as_object()
            .is_some_and(|o| o.keys().all(|k| keys.contains(&k.as_str())))
    };
    let kerf = match &stock["kerf_mm"] {
        Value::Null => 2.5,
        v => v.as_f64().unwrap_or(-1.),
    };
    if !(0. ..=10.).contains(&kerf)
        || !stock.is_null() && !only(stock, &["kerf_mm", "pieces"])
        || !stock["pieces"].is_null() && !stock["pieces"].is_array()
    {
        return Err(invalid());
    }
    let mut pieces = Vec::new();
    for (i, p) in stock["pieces"].as_array().into_iter().flatten().enumerate() {
        let line = |k: &str| {
            p[k].as_str()
                .is_some_and(|s| !s.trim().is_empty() && s.len() <= 80)
        };
        let count = match &p["quantity"] {
            Value::Null => 1,
            v => v.as_u64().unwrap_or(0),
        };
        let length = p["length_mm"].as_f64().unwrap_or(0.);
        if !only(p, &["spec", "length_mm", "quantity", "id", "location"])
            || !p["spec"].as_str().is_some_and(spec_fits)
            || ["id", "location"]
                .iter()
                .any(|k| !p[*k].is_null() && !line(k))
            || !(1. ..=10000.).contains(&length)
            || !(1..=100).contains(&count)
            || pieces.len() + count as usize > 500
        {
            return Err(invalid());
        }
        let id = p["id"]
            .as_str()
            .map_or(format!("H{}", i + 1), str::to_owned);
        for k in 1..=count {
            pieces.push(Row {
                id: Some(if count > 1 {
                    format!("{id}.{k}")
                } else {
                    id.clone()
                }),
                spec: p["spec"].as_str().unwrap(),
                source: "hand",
                location: p["location"].as_str(),
                length_mm: Some(length),
                cuts: Vec::new(),
                offcut_mm: None,
                separate: false,
            });
        }
    }
    // The tube specifications to stock, in cut-list order.
    let mut specs: Vec<&str> = Vec::new();
    for part in parts {
        if !specs.contains(&part.spec.as_str()) {
            specs.push(&part.spec);
        }
    }
    let to_order = |spec, source, member, cut| Row {
        id: None,
        spec,
        source,
        location: None,
        length_mm: None,
        cuts: vec![Cut {
            member,
            from_mm: None,
            to_mm: cut,
            finished_mm: None,
            reversed: false,
        }],
        offcut_mm: None,
        separate: false,
    };
    // First fit, longest cut first; equal cuts keep the cut-list order.
    let mut left: Vec<&Part> = parts.iter().collect();
    let mut buy = Vec::new();
    while let Some(i) = (0..left.len()).reduce(|a, b| {
        if left[b].cut_mm > left[a].cut_mm {
            b
        } else {
            a
        }
    }) {
        let part = left.remove(i);
        if place(&mut pieces, part, kerf) {
            continue;
        }
        let bought = pieces.iter().filter(|p| p.source == "buy").count();
        let mut new = [Row {
            id: Some(format!("B{}", bought + 1)),
            spec: &part.spec,
            source: "buy",
            location: None,
            length_mm: part.stock_mm,
            cuts: Vec::new(),
            offcut_mm: None,
            separate: false,
        }];
        if place(&mut new, part, kerf) {
            pieces.extend(new);
        } else {
            buy.push(to_order(
                &part.spec,
                "special_order",
                &part.member,
                part.cut_mm,
            ));
        }
    }
    for piece in &mut pieces {
        let length = piece.length_mm.unwrap_or(0.);
        piece.offcut_mm = Some(
            piece
                .cuts
                .last()
                .map_or(length, |c| (length - c.to_mm - kerf).max(0.)),
        );
    }
    let none: Vec<Row> = unplanned
        .iter()
        .map(|(m, cut)| to_order("", "no_stock", m, *cut))
        .collect();
    let mut csv =
        "project,piece,spec,source,location,stock_mm,cuts,kerf_mm,offcut_mm\r\n".to_owned();
    let n = |v: Option<f64>| v.map(|v| format!("{v:.2}")).unwrap_or_default();
    for row in pieces.iter().chain(&buy).chain(&none) {
        let cuts = row.cuts.iter().map(|c| {
            let turn = if c.reversed { " reversed" } else { "" };
            let from = c.from_mm.map_or(String::new(), |f| n(Some(f)) + "-");
            format!("{} {from}{}{turn}", name(c.member), n(Some(c.to_mm)))
        });
        write_csv_row(
            &mut csv,
            [
                project.into(),
                row.id.clone().unwrap_or_default(),
                row.spec.into(),
                row.source.into(),
                row.location.unwrap_or_default().into(),
                n(row.length_mm),
                cuts.collect::<Vec<_>>().join("; "),
                n(Some(kerf)),
                n(row.offcut_mm),
            ],
        );
    }
    let plan = json!({"kerf_mm":kerf, "specs":specs, "pieces":pieces, "buy":buy, "unplanned":none});
    Ok((plan, csv))
}

fn typed_rows(text: &str, unit_mm: f64) -> impl Iterator<Item = Option<(f64, u32, Option<&str>)>> {
    text.split(';')
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(move |item| {
            let (left, at) = item.split_once('@').map_or((item, None), |(l, a)| {
                (l, Some(a.trim()).filter(|a| !a.is_empty()))
            });
            let (length, count) = left.split_once(['x', '×']).unwrap_or((left, "1"));
            let length = length.trim().replace(',', ".").parse::<f64>().ok()? * unit_mm;
            let count: u32 = count.trim().parse().ok()?;
            if !(1. ..=10000.).contains(&length)
                || !(1..=100).contains(&count)
                || at.is_some_and(|a| a.len() > 80)
            {
                return None;
            }
            Some((length, count, at))
        })
}

/// Validate the input for one specification before submitting the cut plan.
pub fn typed_quantity(spec: &str, text: &str, unit_mm: f64) -> Option<u32> {
    typed_rows(text, unit_mm).try_fold(0, |total, row| {
        let (_, qty, _) = row?;
        let total = total + qty;
        (total <= 500 && spec_fits(spec)).then_some(total)
    })
}

/// The pieces of one specification as typed in the app, `length[ xQUANTITY][
/// @ location]` separated by semicolons (`750 x2 @ rack A; 600`); lengths in
/// the user's unit, `unit_mm` millimetres each. `None` when one is invalid.
pub fn typed_pieces(spec: &str, text: &str, unit_mm: f64) -> Option<Vec<Value>> {
    typed_rows(text, unit_mm)
        .map(|row| {
            let (length, count, at) = row?;
            let mut piece = json!({"spec": spec, "length_mm": length, "quantity": count});
            if let Some(at) = at {
                piece["location"] = json!(at);
            }
            Some(piece)
        })
        .collect()
}

/// Fill the same fields the builder can edit by hand. Inventory rows are
/// [spec, millimetres, quantity, location]. Leave unrelated rack stock out.
fn inventory_hand(rows: &Value, parts: &[Part], unit_mm: f64) -> Value {
    let mut hand: Vec<[String; 2]> = Vec::new();
    for row in rows.as_array().into_iter().flatten() {
        let spec = row[0].as_str().unwrap_or_default();
        if !parts.iter().any(|p| p.spec == spec) {
            continue;
        }
        let length = row[1]
            .as_str()
            .and_then(|s| s.parse::<f64>().ok())
            .unwrap_or_default();
        let mut text = (length / unit_mm).to_string();
        if row[2] != "1" {
            text += " x";
            text += row[2].as_str().unwrap_or_default();
        }
        if let Some(at) = row[3].as_str().filter(|s| !s.is_empty()) {
            text += " @ ";
            text += at;
        }
        if let Some(pair) = hand.iter_mut().find(|p| p[0] == spec) {
            pair[1] += "; ";
            pair[1] += &text;
        } else {
            hand.push([spec.to_owned(), text]);
        }
    }
    json!(hand)
}

/// Explain purchases against unused pieces of the same specification. A
/// fixed layout also needs its catalogue blank to keep the specified trims.
fn shortages(parts: &[Part], plan: &Value) -> Value {
    let mut short = json!({});
    let kerf = plan["kerf_mm"].as_f64().unwrap();
    let pieces = plan["pieces"].as_array().unwrap();
    for part in parts {
        let need = part.cut_mm + kerf;
        let need = if part.fixed {
            need.max(part.stock_mm.unwrap_or_default())
        } else {
            need
        };
        let longest = pieces
            .iter()
            .filter(|p| {
                p["source"] == "hand"
                    && p["spec"] == part.spec
                    && p["cuts"].as_array().is_some_and(Vec::is_empty)
            })
            .filter_map(|p| p["length_mm"].as_f64())
            .reduce(f64::max);
        if let Some(length) = longest.filter(|l| *l + EPS < need) {
            short[&part.member] = json!(need - length);
        }
    }
    short
}

/// The export worker's job. Explicit hand edits override the saved inventory.
pub fn run(request: &Value) -> Result<Vec<u8>, String> {
    let unit_mm = request["unit_mm"].as_f64().unwrap_or(1.);
    let (parts, unplanned) = parts(&request["members"]);
    let hand = if request["hand"].is_null() {
        inventory_hand(&request["inventory"], &parts, unit_mm)
    } else {
        request["hand"].clone()
    };
    let mut pieces = Vec::new();
    for pair in hand.as_array().into_iter().flatten() {
        let (spec, text) = (
            pair[0].as_str().unwrap_or_default(),
            pair[1].as_str().unwrap_or_default(),
        );
        pieces.extend(typed_pieces(spec, text, unit_mm).ok_or_else(|| INVALID.to_owned())?);
    }
    let stock = json!({"kerf_mm": request["kerf_mm"], "pieces": pieces});
    let project = request["project"].as_str().unwrap_or_default();
    let name = |id: &str| request["names"][id].as_str().unwrap_or(id).to_owned();
    let (plan, csv) = named_parts(project, &parts, &unplanned, &stock, &name)?;
    let short = shortages(&parts, &plan);
    serde_json::to_vec(&json!({"plan": plan, "csv": csv, "hand": hand, "short_mm": short}))
        .map_err(|e| e.to_string())
}

fn csv_cell(value: &str) -> String {
    let leading = value.trim_start();
    let prefix = if leading.starts_with(['=', '+', '-', '@']) && value.parse::<f64>().is_err()
        || value.starts_with(['\r', '\n', '\t'])
    {
        "'"
    } else {
        ""
    };
    format!("\"{}{}\"", prefix, value.replace('"', "\"\""))
}

/// One CSV row as the workshop report writes them (every cell quoted).
fn write_csv_row(out: &mut String, row: impl IntoIterator<Item = String>) {
    out.push_str(
        &row.into_iter()
            .map(|v| csv_cell(&v))
            .collect::<Vec<_>>()
            .join(","),
    );
    out.push_str("\r\n");
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every case of `stock-240.json`, with its parts and pieces as given.
    #[test]
    fn the_wave3_stock_cases_allocate_as_computed_by_hand() {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/workshop_wave3/stock-240.json"
        ))
        .unwrap();
        for case in fixture["cases"].as_array().unwrap() {
            let id = &case["id"];
            let parts: Vec<Part> = case["parts"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| {
                    let spec = p["spec"].as_str().unwrap();
                    Part {
                        member: p["member"].as_str().unwrap().into(),
                        spec: spec.into(),
                        cut_mm: p["cut_mm"].as_f64().unwrap(),
                        filing_mm: [0.; 2],
                        lead_mm: [
                            p["trim_start_mm"].as_f64().unwrap(),
                            p["trim_end_mm"].as_f64().unwrap(),
                        ],
                        reversed: p["reversed"] == true,
                        fixed: fixture["catalog_butts_mm"].get(spec).is_some(),
                        stock_mm: None,
                        separate: false,
                    }
                })
                .collect();
            let request = json!({"kerf_mm": case["kerf_mm"], "pieces": case["stock"]});
            let (plan, csv) = plan_parts("case", &parts, &[], &request).unwrap();
            let expected = &case["expected"];
            let pieces = plan["pieces"].as_array().unwrap();
            assert_eq!(
                pieces.len(),
                expected["pieces"].as_array().unwrap().len(),
                "{id}"
            );
            for (piece, want) in pieces.iter().zip(expected["pieces"].as_array().unwrap()) {
                assert_eq!(piece["id"], want["id"], "{id}");
                let cuts: Vec<Value> = piece["cuts"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|c| json!([c["member"], c["from_mm"], c["to_mm"]]))
                    .collect();
                assert_eq!(json!(cuts), want["cuts"], "{id}");
                assert_eq!(piece["offcut_mm"], want["offcut_mm"], "{id}");
                let reversed: Vec<&Value> = piece["cuts"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|c| c["reversed"] == true)
                    .map(|c| &c["member"])
                    .collect();
                let none = json!([]);
                assert_eq!(
                    json!(reversed),
                    *want.get("reversed").unwrap_or(&none),
                    "{id}"
                );
            }
            let buy: Vec<Value> = plan["buy"]
                .as_array()
                .unwrap()
                .iter()
                .map(|b| json!({"member": b["cuts"][0]["member"], "spec": b["spec"]}))
                .collect();
            assert_eq!(json!(buy), expected["buy"], "{id}");
            // One CSV row per piece, then one per member bought to order.
            assert_eq!(csv.lines().count(), 1 + pieces.len() + buy.len(), "{id}");
            // No piece takes the same stretch twice.
            for piece in pieces {
                let cuts = piece["cuts"].as_array().unwrap();
                for w in cuts.windows(2) {
                    assert!(w[1]["from_mm"].as_f64() >= w[0]["to_mm"].as_f64(), "{id}");
                }
            }
        }
    }

    #[test]
    fn purchasable_stock_opens_new_pieces_and_too_long_parts_are_bought_to_order() {
        let part = |member: &str, cut: f64| Part {
            member: member.into(),
            spec: "PLAIN".into(),
            cut_mm: cut,
            filing_mm: [0.; 2],
            lead_mm: [0.; 2],
            reversed: false,
            fixed: false,
            stock_mm: Some(1000.),
            separate: false,
        };
        let parts = vec![
            part("a", 600.),
            part("b", 500.),
            part("c", 390.),
            part("d", 1200.),
        ];
        let request = json!({"kerf_mm": 2});
        let (out, _) = plan_parts("p", &parts, &[("head_tube".into(), 143.5)], &request).unwrap();
        let ids: Vec<&Value> = out["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| &p["id"])
            .collect();
        assert_eq!(ids, [&json!("B1"), &json!("B2")]);
        // a (600) + c (390) + kerf fit the first piece; b opens the second.
        assert_eq!(out["pieces"][0]["cuts"][1]["member"], "c");
        assert_eq!(out["pieces"][0]["offcut_mm"], json!(6.));
        assert_eq!(out["buy"][0]["cuts"][0]["member"], "d");
        assert_eq!(
            out["unplanned"][0]["cuts"][0],
            json!({"member": "head_tube", "to_mm": 143.5, "reversed": false})
        );
        for bad in [
            json!({"kerf_mm": -1}),
            json!({"pieces": [{"spec": "X", "length_mm": 0}]}),
            json!({"pieces": [{"spec": "X", "length_mm": 10, "colour": "red"}]}),
            json!({"pieces": [{"spec": "", "length_mm": 10}]}),
            json!({"kerf": 2}),
        ] {
            assert!(plan_parts("p", &[], &[], &bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn saw_cuts_reserve_filing_and_kerf_without_moving_fixed_tips() {
        let mut member = json!({"id":"down_tube","lengths":{"cut_mm":622.19,"rough_cut_mm":633.,"filing_allowance_mm":10.},
            "stock":{"code":"ZONA12750","length_mm":750.,"fixed_layout":true,"trim_start_mm":16.24,"trim_end_mm":111.57}});
        let stock = json!({"kerf_mm":2.5,"pieces":[{"spec":"ZONA12750","length_mm":750.}]});
        for (reversed, tip) in [(false, 16.24), (true, 111.57)] {
            member["stock"]["reversed"] = json!(reversed);
            let (plan, _) = plan("p", &json!([member]), &stock).unwrap();
            let piece = &plan["pieces"][0];
            let cut = &piece["cuts"][0];
            let start = cut["from_mm"].as_f64().unwrap();
            assert!((start - tip + 5.).abs() < EPS);
            assert_eq!(cut["to_mm"], start + 633.);
            assert_eq!(cut["finished_mm"][0], tip);
            assert!(
                (piece["offcut_mm"].as_f64().unwrap() - (750. - start - 633. - 2.5)).abs() < EPS
            );
        }
        member["stock"]["fixed_layout"] = json!(false);
        let result = run(
            &json!({"project":"p","members":[member],"kerf_mm":2.5,"hand":[["ZONA12750","635"]]}),
        )
        .unwrap();
        let result: Value = serde_json::from_slice(&result).unwrap();
        assert_eq!(result["short_mm"]["down_tube"], 0.5);
    }

    /// A pinned tube's stock code is its full key, longer than 80 bytes: a bar
    /// of it in hand is accepted and cut, and a longer free text is not.
    #[test]
    fn a_pinned_tube_key_in_hand_is_cut_from_the_bar() {
        let key = format!("user:acme-tt-286-08-05-08-x7p4@sha256:{}", "ab".repeat(32));
        assert!(key.len() > 80 && spec_fits(&key));
        assert!(
            !spec_fits(&"x".repeat(81))
                && !spec_fits(&format!("{}@sha256:{}", "u".repeat(81), "ab".repeat(32)))
        );
        let request = json!({
            "members": [{"id":"top_tube", "lengths":{"cut_mm":560},
                         "stock":{"code":key,"length_mm":700}}],
            "hand": [[key, "700 @ Rack A"]],
            "kerf_mm": 2.5
        });
        let out: Value = serde_json::from_slice(&run(&request).unwrap()).unwrap();
        let piece = &out["plan"]["pieces"][0];
        assert_eq!(
            (piece["source"].as_str(), piece["spec"].as_str()),
            (Some("hand"), Some(key.as_str())),
            "{out}"
        );
        assert_eq!(piece["cuts"][0]["member"], "top_tube");
    }

    #[test]
    fn stock_in_hand_must_cover_the_last_saw_kerf() {
        let plan = |length| {
            let request = json!({
                "members": [{"id":"down_tube", "lengths":{"cut_mm":597.5},
                             "stock":{"code":"X","length_mm":750}}],
                "hand": [["X", format!("{length} @ Rack B")], ["Y", "900"]],
                "kerf_mm": 2.5
            });
            serde_json::from_slice::<Value>(&run(&request).unwrap()).unwrap()
        };
        let short = plan(599);
        assert_eq!(short["plan"]["pieces"][0]["cuts"], json!([]));
        assert_eq!(short["plan"]["pieces"][2]["source"], "buy");
        assert_eq!(short["short_mm"]["down_tube"], 1.);
        let exact = plan(600);
        assert_eq!(exact["plan"]["pieces"][0]["cuts"][0]["member"], "down_tube");
        assert_eq!(exact["plan"]["pieces"][0]["offcut_mm"], 0.);
    }

    /// The app's typed pieces: quantity, location, decimal comma and the
    /// user's unit; a bad item refuses the whole specification.
    #[test]
    fn typed_pieces_read_quantity_location_and_unit() {
        let pieces = typed_pieces("ZONA", "750 x2 @ rack A; 760,5;", 1.).unwrap();
        assert_eq!(
            typed_quantity("ZONA", "750 x2 @ rack A; 760,5;", 1.),
            Some(3)
        );
        assert_eq!(
            json!(pieces),
            json!([{"spec": "ZONA", "length_mm": 750., "quantity": 2, "location": "rack A"},
                   {"spec": "ZONA", "length_mm": 760.5, "quantity": 1}])
        );
        assert_eq!(
            typed_pieces("Z", "30", 25.4).unwrap()[0]["length_mm"],
            json!(762.)
        );
        for bad in ["750 x0", "750 x101", "0", "abc", "20000"] {
            assert!(typed_pieces("Z", bad, 1.).is_none(), "{bad}");
            assert!(typed_quantity("Z", bad, 1.).is_none(), "{bad}");
        }
        assert_eq!(typed_quantity("Z", &"750 x100;".repeat(5), 1.), Some(500));
        assert!(typed_quantity("Z", &"750 x100;".repeat(6), 1.).is_none());
        let members = json!([{"id": "top_tube", "developed_length_mm": 500.,
            "stock": {"code": "Z", "length_mm": 600.}, "cuts": []}]);
        let request = json!({"project": "p", "members": members, "kerf_mm": 3,
            "hand": [["Z", "600 @ wall"]], "unit_mm": 1.});
        let out: Value = serde_json::from_slice(&run(&request).unwrap()).unwrap();
        assert_eq!(out["plan"]["pieces"][0]["offcut_mm"], json!(97.));
        assert!(out["csv"]
            .as_str()
            .unwrap()
            .contains(r#""H1","Z","hand","wall""#));
        let bad = json!({"members": members, "hand": [["Z", "600 x0"]]});
        assert_eq!(run(&bad).unwrap_err(), INVALID);
    }

    #[test]
    fn custom_tubes_with_the_same_source_stay_on_separate_pieces() {
        let members = json!([
            {
                "id": "top_tube",
                "lengths": {"cut_mm": 500.},
                "stock": {"code": "CUSTOM", "source": "Columbus", "length_mm": 1000., "fixed_layout": false},
                "cuts": []
            },
            {
                "id": "down_tube",
                "lengths": {"cut_mm": 400.},
                "stock": {"code": "CUSTOM", "source": "Columbus", "length_mm": 1000., "fixed_layout": false},
                "cuts": []
            }
        ]);
        let (out, _) = plan("p", &members, &json!({"kerf_mm": 2.5})).unwrap();
        let pieces = out["pieces"].as_array().unwrap();
        assert_eq!(pieces.len(), 2, "{out}");
        assert_eq!(pieces[0]["spec"], json!("CUSTOM Columbus"));
        assert_eq!(pieces[1]["spec"], json!("CUSTOM Columbus"));
        assert_eq!(pieces[0]["cuts"][0]["member"], json!("top_tube"));
        assert_eq!(pieces[1]["cuts"][0]["member"], json!("down_tube"));
        // One piece in hand is not shared between two custom members either.
        let (out, _) = plan(
            "p",
            &members,
            &json!({"kerf_mm": 2.5, "pieces": [{"spec": "CUSTOM Columbus", "length_mm": 1000.}]}),
        )
        .unwrap();
        let pieces = out["pieces"].as_array().unwrap();
        assert_eq!(pieces.len(), 2, "{out}");
        assert_eq!(pieces[0]["source"], json!("hand"));
        assert_eq!(pieces[1]["source"], json!("buy"));
    }

    #[test]
    fn near_end_cut_reserves_the_trailing_saw_kerf() {
        let plain = |member: &str, cut_mm: f64| Part {
            member: member.into(),
            spec: "PLAIN".into(),
            cut_mm,
            filing_mm: [0.; 2],
            lead_mm: [0.; 2],
            reversed: false,
            fixed: false,
            stock_mm: Some(1000.),
            separate: false,
        };
        let fixed = |member: &str, cut_mm: f64| Part {
            member: member.into(),
            spec: "BUTTED".into(),
            cut_mm,
            filing_mm: [0.; 2],
            lead_mm: [10., 0.],
            reversed: false,
            fixed: true,
            stock_mm: Some(1000.),
            separate: false,
        };
        let hand = json!({
            "kerf_mm": 2.5,
            "pieces": [
                {"spec": "PLAIN", "length_mm": 1000.},
                {"spec": "BUTTED", "length_mm": 1000.}
            ]
        });
        // 999 + 2.5 > 1000 and 10 + 989 + 2.5 > 1000: neither fits.
        let (out, _) = plan_parts(
            "p",
            &[plain("p_over", 999.), fixed("f_over", 989.)],
            &[],
            &hand,
        )
        .unwrap();
        assert_eq!(out["buy"].as_array().unwrap().len(), 2, "{out}");
        // 997.5 + 2.5 == 1000 and 10 + 987.5 + 2.5 == 1000: both fit with zero offcut.
        let (out, _) = plan_parts(
            "p",
            &[plain("p_exact", 997.5), fixed("f_exact", 987.5)],
            &[],
            &hand,
        )
        .unwrap();
        assert_eq!(out["buy"], json!([]), "{out}");
        assert_eq!(out["pieces"][0]["offcut_mm"], json!(0.));
        assert_eq!(out["pieces"][1]["offcut_mm"], json!(0.));
    }
}
