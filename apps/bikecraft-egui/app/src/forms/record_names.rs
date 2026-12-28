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

/// A record's name in full.
pub(crate) fn record(lang: Lang, document: &Value, of: Of, id: &str) -> String {
    match of {
        Of::Mount => bikecraft_core::record_name(lang.index(), Named::Mount(id)),
        Of::Route => bikecraft_core::record_name(lang.index(), Named::Route(id)),
        Of::Guide => bikecraft_core::linked_name(lang.index(), &document["cables"]["guides"], id),
    }
}

/// A guide, port or stop by a name no other one of the document has.
pub(crate) fn guide(lang: Lang, tubes: &FamilyTubes, document: &Value, id: &str) -> String {
    bikecraft_core::guide_names(lang.index(), tubes, &document["cables"]["guides"], false)
        .into_iter()
        .find(|(of, _)| of == id)
        .map_or_else(|| record(lang, document, Of::Guide, id), |(_, name)| name)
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
    // The record itself, or the longest record id that the part's id extends by
    // a part's grammar. A guide comes before a mount of the same id.
    let mut best = (0, bikecraft_core::record_name(lang.index(), Named::SeatSlot(id)));
    for (list, mount) in [(&document["cables"]["guides"], false), (&document["accessories"], true)] {
        for record in list.as_array().into_iter().flatten() {
            let text = |key: &str| record[key].as_str().unwrap_or_default();
            let own = text("id");
            let Some(suffix) = id.strip_prefix(own).filter(|_| own.len() > best.0) else { continue };
            let named = if mount { Named::Mount(own) } else { Named::Guide { id: own, kind: text("kind"), fitting: text("fitting"), tube: text("tube") } };
            if let Some(mut name) = bikecraft_core::part_name(lang.index(), named, suffix) {
                // A guide, and what is built on it, is told apart from the others, as the pickers do it.
                if !mount {
                    let plain = bikecraft_core::part_name(lang.index(), named, "").unwrap_or_default();
                    let told = guide(lang, &super::telaio::tubes_of(document), document, own);
                    name = name.replacen(&plain, &told, 1);
                }
                best = (own.len(), name);
            }
        }
    }
    best.1
}

/// What vents a tube, as the pickers name it: a typed id stands beside the word
/// for what it is.
pub(crate) fn vent(lang: Lang, tubes: &FamilyTubes, document: &Value, id: &str) -> String {
    if document["cables"]["guides"].as_array().into_iter().flatten().any(|g| g["id"] == id) {
        return crate::forms::tubi::item_name(lang, tubes, document, "cables.kind.port", id);
    }
    let name = part(lang, document, id);
    if name == id { lang.f("cables.item", &[("kind", lang.t("features.type.mount")), ("id", id)]) } else { name }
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
