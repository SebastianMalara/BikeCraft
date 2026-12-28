//! Why a file was withheld, as the key of its words. The window and the size
//! archive both say it from here; the writers' own sentence stays what files
//! such as `manifest.json` record.

use crate::job::{GIF_TOO_LARGE, IMAGE_TOO_LARGE};

/// The sentences of the core and of the writers that are said as they are:
/// their words are `diagram.reason.<sentence>`.
pub const SENTENCES: &[&str] = &[
    "Tube stock is too short for this cut",
    "Invalid cut length/trim",
    "Invalid facing or reaming allowance",
    "Invalid fixture tilt, extension or support spacing",
    "Invalid stock pieces or saw kerf",
    "No data",
    "Size run exceeds the export limit. Select fewer sizes.",
    "The member changed. Export the selection again.",
    "I font del disegno non sono ancora caricati.",
    "I font del disegno non sono validi.",
    "Le tavole superano il limite complessivo del PDF.",
    "La tavola supera il limite di dimensione.",
    "Le dimensioni fisiche della tavola non corrispondono.",
    "Non è stato possibile completare il PDF.",
    "Vista o revisione DXF non valida.",
    "Coordinate DXF non valide.",
    "La vista DXF deve mantenere le dimensioni del modello.",
];

/// The keys of every sentence [`say`] can ask for, apart from the tubes' names.
pub fn keys() -> impl Iterator<Item = String> {
    SENTENCES.iter().map(|s| format!("diagram.reason.{s}")).chain(
        [
            "diagram.reason.overlap",
            "diagram.reason.attachmentEnd",
            "diagram.reason.glyph",
            "diagram.reason.page",
            "diagram.export.gifTooLarge",
            "diagram.export.imageTooLarge",
            "tube.stockError",
        ]
        .map(String::from),
    )
}

/// `message` in the words `word` gives for a key; `None` for a sentence that
/// has none, or whose words are not there. `member` names a tube.
pub fn say(message: &str, word: &dyn Fn(&str) -> Option<String>, member: &dyn Fn(&str) -> String) -> Option<String> {
    // The browser may put words of its own before the reason.
    let message = message.strip_prefix("Error: ").unwrap_or(message);
    // A writer of several sheets says which one.
    let paged = message.strip_prefix("Pagina ").and_then(|rest| rest.split_once(". "));
    if let Some((page, why)) = paged.filter(|(page, _)| !page.is_empty() && page.bytes().all(|b| b.is_ascii_digit())) {
        let why = say(why, word, member)?;
        return Some(word("diagram.reason.page")?.replace("{page}", page).replace("{why}", &why));
    }
    if message.ends_with(GIF_TOO_LARGE) {
        return word("diagram.export.gifTooLarge");
    }
    if message.ends_with(IMAGE_TOO_LARGE) {
        return word("diagram.export.imageTooLarge");
    }
    if message == "Tube stock is too short for the curved cut" {
        return word("tube.stockError");
    }
    if SENTENCES.contains(&message) {
        return word(&format!("diagram.reason.{message}"));
    }
    if let Some(id) = message.strip_suffix(": overlapping end cuts") {
        return Some(word("diagram.reason.overlap")?.replace("{member}", &member(id)));
    }
    if let Some(id) = message.strip_prefix("Attachment overlaps the fitted end of ") {
        return Some(word("diagram.reason.attachmentEnd")?.replace("{member}", &member(id)));
    }
    let (_, rest) = message.split_once(" non contiene il carattere ")?;
    let code = rest.split_once('.').map_or(rest, |(code, _)| code);
    Some(word("diagram.reason.glyph")?.replace("{code}", code))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_page_and_a_letter_are_said_in_the_given_words() {
        let word = |key: &str| Some(match key {
            "diagram.reason.page" => "Seite {page}. {why}".to_owned(),
            "diagram.reason.glyph" => "Fehlt {code}".to_owned(),
            "diagram.reason.overlap" => "Schnitte {member}".to_owned(),
            _ => return None,
        });
        let member = |id: &str| id.to_uppercase();
        let said = |m: &str| super::say(m, &word, &member);
        let glyph = "Il font PDF non contiene il carattere U+4E2D. Modifica il testo o esporta la tavola SVG.";
        assert_eq!(said(glyph).as_deref(), Some("Fehlt U+4E2D"));
        assert_eq!(said(&format!("Pagina 3. {glyph}")).as_deref(), Some("Seite 3. Fehlt U+4E2D"));
        assert_eq!(said("down_tube: overlapping end cuts").as_deref(), Some("Schnitte DOWN_TUBE"));
        assert_eq!(said("Pagina 3. Something else"), None);
        assert_eq!(said("Invalid frame specification"), None);
    }
}
