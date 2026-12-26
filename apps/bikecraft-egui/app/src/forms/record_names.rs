//! What the app calls a record and its derived parts. The caller says which kind
//! it holds; a generated id is read only by that kind's own grammar, and an id
//! the person typed is shown as typed.

use bikecraft_core::{generated_number, FamilyTubes, Named};
use serde_json::Value;

use crate::i18n::Lang;

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Of {
    Mount,
    /// A guide, port or stop, or the stop a mount's shifter pair brings.
    Guide,
    Route,
}

fn records<'a>(document: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
    let list = if key == "guides" { &document["cables"]["guides"] } else { &document[key] };
    list.as_array().into_iter().flatten()
}

/// A record's name in full.
pub(crate) fn record(lang: Lang, document: &Value, of: Of, id: &str) -> String {
    match of {
        Of::Mount => bikecraft_core::record_name(lang.index(), Named::Mount(id)),
        Of::Route => bikecraft_core::record_name(lang.index(), Named::Route(id)),
        Of::Guide => bikecraft_core::linked_name(lang.index(), &document["cables"]["guides"], id),
    }
}

/// An id inside a text that already names its kind: the number alone for one
/// the app made (`percorso-2` in "Route {id} added"), else [`record`]'s name.
pub(crate) fn id_in_text(lang: Lang, document: &Value, of: Of, id: &str) -> String {
    let prefix = match of {
        Of::Mount => "attacco-",
        Of::Guide => "guida-",
        Of::Route => "percorso-",
    };
    generated_number(id, prefix).map_or_else(|| record(lang, document, of, id), str::to_owned)
}

/// An item of a list whose kind `title` names: `percorso-2` reads "Cable
/// route 2", a name the person typed follows the title.
pub(crate) fn titled(lang: Lang, document: &Value, title: &str, of: Of, id: &str) -> String {
    let shown = id_in_text(lang, document, of, id);
    let sep = if id.ends_with(&format!("-{shown}")) { " " } else { " · " };
    [lang.t(title), sep, &shown].concat()
}

/// What `suffix` names on a mount: `_boss_2`, `_right_linked_1_stop`.
pub(crate) fn mount_part(lang: Lang, mount: &str, suffix: &str) -> Option<String> {
    bikecraft_core::part_name(lang.index(), Named::Mount(mount), suffix)
}

/// A hole or a CAD part by its id: the record of the document that owns it, or
/// the seat slot's own parts, else the id as written.
pub(crate) fn part(lang: Lang, document: &Value, id: &str) -> String {
    if let Some(guide) = records(document, "guides").find(|g| g["id"] == id) {
        return bikecraft_core::guide_named(lang.index(), guide);
    }
    if records(document, "accessories").any(|m| m["id"] == id) {
        return bikecraft_core::record_name(lang.index(), Named::Mount(id));
    }
    let seat = bikecraft_core::record_name(lang.index(), Named::SeatSlot(id));
    if seat != id {
        return seat;
    }
    // The longest record id that the part's id extends by a part's grammar.
    let owned = |record: &Value, mount: bool| {
        let own = record["id"].as_str()?;
        let suffix = id.strip_prefix(own)?;
        let named = if mount {
            Named::Mount(own)
        } else {
            let text = |key: &str| record[key].as_str().unwrap_or_default();
            Named::Guide { id: own, fitting: text("fitting"), tube: text("tube") }
        };
        Some((own.len(), bikecraft_core::part_name(lang.index(), named, suffix)?))
    };
    let mounts = records(document, "accessories").filter_map(|m| owned(m, true));
    let guides = records(document, "guides").filter_map(|g| owned(g, false));
    mounts.chain(guides).max_by_key(|(len, _)| *len).map_or_else(|| id.to_owned(), |(_, name)| name)
}

/// A gusset by the joint it is on and the tubes it was resolved against; an id
/// the person wrote (the app's is the joint's key) follows as a name of its own.
pub(crate) fn gusset(lang: Lang, tubes: &FamilyTubes, item: &Value) -> String {
    let text = |key: &str| item[key].as_str().unwrap_or_default();
    let (id, joint) = (text("id"), text("joint"));
    let mut name = lang.t(&format!("gusset.add.{joint}")).to_owned();
    // The BB joint is on the seat tube: say what the pattern fits.
    if joint == "down_bb" && !text("host").is_empty() {
        let member = crate::forms::features::host_name(lang, tubes, text("member"));
        let host = crate::forms::features::host_name(lang, tubes, text("host"));
        name = format!("{name} · {member}–{host}");
    }
    if id != joint {
        name = format!("{name} · {id}");
    }
    name
}
