//! #240: the cutting stock plan. Each member's cut goes onto a stock piece in
//! hand, else onto a new purchasable piece of its catalogue length, else it is
//! bought to order. A non-consuming estimate: nothing is reserved. Conventions
//! and worked cases: `tests/fixtures/workshop_wave3/stock-240.json`.
use serde::Serialize;
use serde_json::{json, Value};

use crate::{CoreError, CoreResult};

const EPS: f64 = 1e-6;

/// One member to cut. `lead_mm` is the stock before the cut at the member's
/// start and end (declared trim plus the cut's shallowest point). A `fixed`
/// part (butted, tapered or bent stock) keeps its declared trims and
/// orientation, alone on its piece; plain-gauge parts pack end to end.
pub(crate) struct Part {
    pub member: String,
    pub spec: String,
    pub cut_mm: f64,
    pub lead_mm: [f64; 2],
    pub reversed: bool,
    pub fixed: bool,
    /// The catalogue stock length, to buy and to match a fixed layout.
    pub stock_mm: Option<f64>,
}

#[derive(Serialize)]
struct Cut<'a> {
    member: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    from_mm: Option<f64>,
    to_mm: f64,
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
}

fn invalid() -> CoreError {
    CoreError::new(
        "validation_error",
        "/payload/stock",
        "Invalid stock pieces or saw kerf",
    )
}

/// Put `part` on the first piece that fits: a fixed part alone at its
/// declared trims on a piece of its stock length, a plain one after the last cut.
fn place<'a>(pieces: &mut [Row<'a>], part: &'a Part, kerf: f64) -> bool {
    pieces.iter_mut().any(|piece| {
        let length = piece.length_mm.unwrap_or(0.);
        let from = if part.fixed {
            if !piece.cuts.is_empty() || part.stock_mm.is_some_and(|l| (l - length).abs() > 0.5) {
                return false;
            }
            part.lead_mm[usize::from(part.reversed)]
        } else {
            piece.cuts.last().map_or(0., |c| c.to_mm + kerf)
        };
        let fits = piece.spec == part.spec && from + part.cut_mm <= length + EPS;
        if fits {
            piece.cuts.push(Cut {
                member: &part.member,
                from_mm: Some(from),
                to_mm: from + part.cut_mm,
                reversed: part.reversed,
            });
        }
        fits
    })
}

/// The plan and its CSV (`project` in the first column). `stock` is
/// `frame.workshop`'s optional `{"kerf_mm", "pieces": [{"spec", "length_mm",
/// "quantity", "id", "location"}]}`: the saw kerf and the pieces in hand.
/// `unplanned` are the members without stock, with their cut lengths.
pub(crate) fn plan(
    project: &str,
    parts: &[Part],
    unplanned: &[(String, f64)],
    stock: &Value,
) -> CoreResult<(Value, String)> {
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
            || !line("spec")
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
            reversed: false,
        }],
        offcut_mm: None,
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
            format!("{} {from}{}{turn}", c.member, n(Some(c.to_mm)))
        });
        crate::workshop::write_csv_row(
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
                        lead_mm: [
                            p["trim_start_mm"].as_f64().unwrap(),
                            p["trim_end_mm"].as_f64().unwrap(),
                        ],
                        reversed: p["reversed"] == true,
                        fixed: fixture["catalog_butts_mm"].get(spec).is_some(),
                        stock_mm: None,
                    }
                })
                .collect();
            let request = json!({"kerf_mm": case["kerf_mm"], "pieces": case["stock"]});
            let (plan, csv) = plan("case", &parts, &[], &request).unwrap();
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
            lead_mm: [0.; 2],
            reversed: false,
            fixed: false,
            stock_mm: Some(1000.),
        };
        let parts = vec![
            part("a", 600.),
            part("b", 500.),
            part("c", 390.),
            part("d", 1200.),
        ];
        let request = json!({"kerf_mm": 2});
        let (out, _) = plan("p", &parts, &[("head_tube".into(), 143.5)], &request).unwrap();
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
            assert!(plan("p", &[], &[], &bad).is_err(), "{bad}");
        }
    }
}
