//! Dates are stored as `YYYY-MM-DD`. People in Germany write `31.12.2026`.

use crate::i18n::Lang;

/// How a person writes a stored date.
pub fn format_date(iso: &str, lang: Lang) -> String {
    match (lang, iso.split('-').collect::<Vec<_>>().as_slice()) {
        (Lang::De, [year, month, day]) => format!("{day}.{month}.{year}"),
        _ => iso.to_owned(),
    }
}

/// Turns a typed date into the stored form. Anything else is passed on as it is;
/// whether the day exists is checked when it is stored.
pub fn parse_date(text: &str, lang: Lang) -> String {
    let text = text.trim();
    match (lang, text.split('.').collect::<Vec<_>>().as_slice()) {
        (Lang::De, [day, month, year]) => format!("{year}-{month:0>2}-{day:0>2}"),
        _ => text.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn german_dates() {
        assert_eq!(format_date("2026-12-31", Lang::De), "31.12.2026");
        assert_eq!(parse_date(" 1.2.2026 ", Lang::De), "2026-02-01");
        assert_eq!(parse_date("2026-02-01", Lang::De), "2026-02-01");
        assert_eq!(parse_date("morgen", Lang::De), "morgen");
        assert_eq!(parse_date("1.2.2026", Lang::En), "1.2.2026");
    }
}
