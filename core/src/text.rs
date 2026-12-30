//! Cleans text on its way in, so that everything stored can be written to XML.

use crate::error::{Error, Field, Problem, Result};

/// Generous, but keeps a runaway paste or tool call out of the database.
const MAX_LONG_TEXT: usize = 100_000;
pub const MAX_LINE: usize = 1_000;
/// An address and the like has to fit beside other things on the first page.
const MAX_BLOCK: usize = 500;
const MAX_BLOCK_LINES: usize = 10;

/// XML 1.0 has no way to express these characters.
fn allowed(c: char) -> bool {
    !c.is_control() && !matches!(c, '\u{FFFE}' | '\u{FFFF}')
}

/// One line: line breaks, tabs and repeated spaces become a single space.
pub fn line(field: Field, text: &str, max: usize) -> Result<String> {
    let clean: String = text.chars().map(|c| if c.is_whitespace() { ' ' } else { c }).filter(|&c| allowed(c)).collect();
    let clean = clean.split(' ').filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
    if clean.chars().count() > max {
        return Err(Error::Invalid(field, Problem::TooLong(max)));
    }
    Ok(clean)
}

pub fn required_line(field: Field, text: &str, max: usize) -> Result<String> {
    let clean = line(field, text, max)?;
    if clean.is_empty() { Err(Error::Invalid(field, Problem::Empty)) } else { Ok(clean) }
}

pub fn short_text(text: &str) -> Result<String> {
    line(Field::ShortText, text, MAX_LINE)
}

pub fn section_title(text: &str) -> Result<String> {
    required_line(Field::Title, text, MAX_LINE)
}

pub fn note(field: Field, text: &str) -> Result<String> {
    line(field, text, MAX_LINE)
}

pub fn unit(text: &str) -> Result<String> {
    line(Field::Unit, text, 4)
}

pub fn long_text(text: &str) -> Result<String> {
    lines(Field::LongText, text, MAX_LONG_TEXT)
}

/// A few lines, such as an address.
pub fn block(field: Field, text: &str) -> Result<String> {
    let clean = lines(field, text, MAX_BLOCK)?;
    if clean.lines().count() > MAX_BLOCK_LINES {
        return Err(Error::Invalid(field, Problem::TooManyLines(MAX_BLOCK_LINES)));
    }
    Ok(clean)
}

/// Several lines: keeps line breaks, drops other control characters and trailing blanks.
pub fn lines(field: Field, text: &str, max: usize) -> Result<String> {
    let text = text.replace("\r\n", "\n").replace(['\r', '\u{2028}', '\u{2029}'], "\n").replace('\t', " ");
    let clean: String = text.chars().filter(|&c| c == '\n' || allowed(c)).collect();
    let clean = clean.lines().map(str::trim_end).collect::<Vec<_>>().join("\n");
    let clean = clean.trim_matches('\n').to_owned();
    if clean.chars().count() > max {
        return Err(Error::Invalid(field, Problem::TooLong(max)));
    }
    Ok(clean)
}

/// For searching: lower case, `ß` as `ss`.
pub fn fold(text: &str) -> String {
    text.to_lowercase().replace('ß', "ss")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_one_line() {
        assert_eq!(short_text("  Beton\r\n C25/30\t\u{0}herstellen ").unwrap(), "Beton C25/30 herstellen");
        assert!(required_line(Field::Name, " \n ", 10).is_err());
    }

    #[test]
    fn length_counts_characters_not_bytes() {
        assert_eq!(unit("m³").unwrap(), "m³");
        assert!(unit("ÄÖÜß").is_ok());
        assert!(unit("Stück").is_err());
    }

    #[test]
    fn long_text_keeps_paragraphs() {
        assert_eq!(long_text("\r\nErste Zeile  \r\n\r\nZweite\u{7}\r\n").unwrap(), "Erste Zeile\n\nZweite");
    }
}
