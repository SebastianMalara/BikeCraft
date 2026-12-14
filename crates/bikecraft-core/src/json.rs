//! JSON text exactly as the web Studio writes it.
//!
//! Studio saves a project with `JSON.stringify(document, null, 2) + "\n"` and the
//! Online archive names a revision by the SHA-256 of `canonicalJson(document)`
//! (`the original Online archive adapter`: keys sorted, no spaces). Both go through JavaScript
//! numbers, so `70.0` is written `70`, `1e-7` stays `1e-7` and `1e21` becomes
//! `1e+21`; object keys that look like array indices come first, in numeric order,
//! as `JSON.parse` stores them. Writing the same text here keeps files saved by the
//! egui app byte-identical to Studio's and revision ids equal to Online's.

use serde_json::{Map, Number, Value};
use sha2::{Digest, Sha256};

/// `JSON.stringify(value, null, 2) + "\n"`: the bytes of a saved project file.
pub fn pretty(value: &Value) -> String {
    let mut out = String::new();
    write_pretty(value, 0, &mut out);
    out.push('\n');
    out
}

/// `canonicalJson(value)` of the Online adapter: object keys sorted by UTF-16 code
/// units (JavaScript's default sort), no whitespace.
pub fn canonical(value: &Value) -> String {
    let mut out = String::new();
    write_canonical(value, &mut out);
    out
}

/// The revision id of a document: lowercase hex SHA-256 of [`canonical`].
pub fn revision(value: &Value) -> String {
    hex(&Sha256::digest(canonical(value).as_bytes()))
}

/// Lowercase hex SHA-256 of `bytes`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        })
}

/// Two values are the same document for JavaScript (numbers compared as doubles,
/// key order ignored).
pub fn same(a: &Value, b: &Value) -> bool {
    canonical(a) == canonical(b)
}

fn write_pretty(value: &Value, depth: usize, out: &mut String) {
    match value {
        Value::Array(items) if !items.is_empty() => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                newline(depth + 1, out);
                write_pretty(item, depth + 1, out);
            }
            newline(depth, out);
            out.push(']');
        }
        Value::Object(map) if !map.is_empty() => {
            out.push('{');
            for (i, key) in js_key_order(map).into_iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                newline(depth + 1, out);
                string(key, out);
                out.push_str(": ");
                write_pretty(&map[key], depth + 1, out);
            }
            newline(depth, out);
            out.push('}');
        }
        other => scalar(other, out),
    }
}

fn newline(depth: usize, out: &mut String) {
    out.push('\n');
    for _ in 0..depth {
        out.push_str("  ");
    }
}

fn write_canonical(value: &Value, out: &mut String) {
    match value {
        Value::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_canonical(item, out);
            }
            out.push(']');
        }
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
            out.push('{');
            for (i, key) in keys.into_iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                string(key, out);
                out.push(':');
                write_canonical(&map[key], out);
            }
            out.push('}');
        }
        other => scalar(other, out),
    }
}

/// The order `JSON.parse` gives an object's keys: array-index keys ascending, then
/// the others in insertion order.
fn js_key_order(map: &Map<String, Value>) -> Vec<&String> {
    let mut indices: Vec<(u32, &String)> = map
        .keys()
        .filter_map(|k| array_index(k).map(|i| (i, k)))
        .collect();
    if indices.is_empty() {
        return map.keys().collect();
    }
    indices.sort_by_key(|(i, _)| *i);
    let mut keys: Vec<&String> = indices.into_iter().map(|(_, k)| k).collect();
    keys.extend(map.keys().filter(|k| array_index(k).is_none()));
    keys
}

/// `"0"`, `"17"`… up to 2³² − 2, without leading zeros.
fn array_index(key: &str) -> Option<u32> {
    if key.is_empty()
        || (key.len() > 1 && key.starts_with('0'))
        || !key.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    key.parse::<u32>().ok().filter(|i| *i != u32::MAX)
}

fn scalar(value: &Value, out: &mut String) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) => out.push_str(&number(n)),
        Value::String(s) => string(s, out),
        Value::Array(_) => out.push_str("[]"),
        Value::Object(_) => out.push_str("{}"),
    }
}

/// A JSON number as JavaScript prints it after `JSON.parse`.
pub fn number(n: &Number) -> String {
    const SAFE: u64 = 1 << 53;
    if let Some(u) = n.as_u64() {
        if u <= SAFE {
            return u.to_string();
        }
    } else if let Some(i) = n.as_i64() {
        if i.unsigned_abs() <= SAFE {
            return i.to_string();
        }
    }
    js_number(n.as_f64().unwrap_or(f64::NAN))
}

/// `Number.prototype.toString()` for a double (ECMA-262 Number::toString, radix 10);
/// `null` for NaN and infinities as `JSON.stringify` writes them.
pub fn js_number(x: f64) -> String {
    if !x.is_finite() {
        return "null".into();
    }
    if x == 0.0 {
        return "0".into();
    }
    // Rust's `{:e}` gives the shortest digits that round-trip, as JavaScript does.
    let sci = format!("{:e}", x.abs());
    let (mantissa, exp) = sci.split_once('e').unwrap_or((&sci, "0"));
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let k = digits.len() as i32;
    let n = exp.parse::<i32>().unwrap_or(0) + 1;
    let mut s = String::from(if x < 0.0 { "-" } else { "" });
    if k <= n && n <= 21 {
        s.push_str(&digits);
        s.extend(std::iter::repeat_n('0', (n - k) as usize));
    } else if 0 < n && n <= 21 {
        s.push_str(&digits[..n as usize]);
        s.push('.');
        s.push_str(&digits[n as usize..]);
    } else if -6 < n && n <= 0 {
        s.push_str("0.");
        s.extend(std::iter::repeat_n('0', (-n) as usize));
        s.push_str(&digits);
    } else {
        s.push_str(&digits[..1]);
        if k > 1 {
            s.push('.');
            s.push_str(&digits[1..]);
        }
        s.push('e');
        s.push(if n >= 1 { '+' } else { '-' });
        s.push_str(&(n - 1).abs().to_string());
    }
    s
}

/// A string literal as `JSON.stringify` quotes it.
fn string(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn numbers_print_as_in_javascript() {
        for (x, js) in [
            (70.0, "70"),
            (-0.0, "0"),
            (0.1 + 0.2, "0.30000000000000004"),
            (72.5, "72.5"),
            (1e21, "1e+21"),
            (1.5e21, "1.5e+21"),
            (123456789012345680000.0, "123456789012345680000"),
            (1e-7, "1e-7"),
            (1.25e-7, "1.25e-7"),
            (0.000001, "0.000001"),
            (-0.0000123, "-0.0000123"),
            (5e-324, "5e-324"),
            (f64::MAX, "1.7976931348623157e+308"),
            (f64::NAN, "null"),
        ] {
            assert_eq!(js_number(x), js, "{x:e}");
        }
        assert_eq!(
            number(&serde_json::from_str::<Number>("12345678901234567890").unwrap()),
            "12345678901234567000"
        );
        assert_eq!(
            number(&serde_json::from_str::<Number>("-17").unwrap()),
            "-17"
        );
    }

    #[test]
    fn pretty_matches_json_stringify() {
        let v: Value = serde_json::from_str(
            r#"{"b":[1,2.0,{"x":[]}],"10":{},"a":"q\"\\\n\u0001é","2":null,"01":true}"#,
        )
        .unwrap();
        let expected = "{\n  \"2\": null,\n  \"10\": {},\n  \"b\": [\n    1,\n    2,\n    {\n      \"x\": []\n    }\n  ],\n  \"a\": \"q\\\"\\\\\\n\\u0001é\",\n  \"01\": true\n}\n";
        assert_eq!(pretty(&v), expected);
        assert_eq!(canonical(&v), "{\"01\":true,\"10\":{},\"2\":null,\"a\":\"q\\\"\\\\\\n\\u0001é\",\"b\":[1,2,{\"x\":[]}]}");
    }

    #[test]
    fn revisions_ignore_key_order_and_number_spelling() {
        let a = json!({"geometry": {"reach": 380.0, "stack": 560}, "name": "x"});
        let b: Value =
            serde_json::from_str(r#"{"name":"x","geometry":{"stack":560.0,"reach":380}}"#).unwrap();
        assert!(same(&a, &b));
        assert_eq!(revision(&a), revision(&b));
        assert_eq!(revision(&a).len(), 64);
        // UTF-16 order: U+1F600 sorts after U+FF5E by code point, before it in UTF-16.
        assert_eq!(
            canonical(&json!({"\u{1F600}": 1, "\u{FF5E}": 2})),
            "{\"\u{1F600}\":1,\"\u{FF5E}\":2}"
        );
    }
}
