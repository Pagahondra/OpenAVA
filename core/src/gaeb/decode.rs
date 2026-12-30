//! From bytes to text. Files from older programs are not always in UTF-8, nor always in what they claim.

use std::borrow::Cow;

use encoding_rs::{Encoding, UTF_8, UTF_16BE, UTF_16LE, WINDOWS_1252};

/// The text, and whether its encoding had to be guessed.
pub fn decode(bytes: &[u8]) -> (Cow<'_, str>, bool) {
    if let Some((encoding, length)) = Encoding::for_bom(bytes) {
        return in_encoding(encoding, &bytes[length..]);
    }
    let encoding = match bytes {
        [b'<', 0, ..] => UTF_16LE,
        [0, b'<', ..] => UTF_16BE,
        // The declaration was readable byte by byte, so UTF-16 cannot be true.
        _ => declared(bytes).filter(|&e| e != UTF_16LE && e != UTF_16BE).unwrap_or(UTF_8),
    };
    in_encoding(encoding, bytes)
}

fn in_encoding<'a>(encoding: &'static Encoding, bytes: &'a [u8]) -> (Cow<'a, str>, bool) {
    let (text, damaged) = encoding.decode_without_bom_handling(bytes);
    if damaged && encoding == UTF_8 {
        // What is not UTF-8 in spite of saying so is nearly always from Windows.
        return (WINDOWS_1252.decode_without_bom_handling(bytes).0, true);
    }
    (text, damaged)
}

/// What `<?xml … encoding="…"?>` says.
fn declared(bytes: &[u8]) -> Option<&'static Encoding> {
    let start = &bytes[..bytes.len().min(200)];
    let declaration = &start[..start.iter().position(|&b| b == b'>')?];
    let declaration = std::str::from_utf8(declaration).ok()?;
    let value = declaration.split_once("encoding")?.1.trim_start().strip_prefix('=')?.trim_start();
    let quote = value.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    Encoding::for_label(value[1..].split(quote).next()?.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn umlauts_survive_every_encoding() {
        let with = |label: &str| format!("<?xml version=\"1.0\" encoding=\"{label}\"?><a>Größe</a>");
        let latin = |text: &str| text.chars().map(|c| c as u8).collect::<Vec<_>>();
        let utf16 = |text: &str| text.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<_>>();

        let text = with("UTF-8");
        assert_eq!(decode(text.as_bytes()), (text.as_str().into(), false));
        let text = with("ISO-8859-1");
        assert_eq!(decode(&latin(&text)), (text.as_str().into(), false));
        let text = with("UTF-16");
        assert_eq!(decode(&utf16(&text)), (text.as_str().into(), false));
        assert_eq!(decode(&[&[0xFF, 0xFE], utf16(&text).as_slice()].concat()), (text.as_str().into(), false));
        assert_eq!(decode(text.as_bytes()), (text.as_str().into(), false), "says UTF-16, but is not");
        let text = with("UTF-8");
        assert_eq!(decode(&latin(&text)), (text.as_str().into(), true), "says UTF-8, but is not");
    }

    #[test]
    fn strange_declarations_do_no_harm() {
        for text in ["", "<", "<?xml encoding", "<?xml encoding=>", "<?xml encoding=\"", "<?xml encoding=ä>", "ä>"] {
            assert_eq!(decode(text.as_bytes()).0, text);
        }
    }
}
