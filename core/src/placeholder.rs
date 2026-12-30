//! Placeholders in catalogue texts: `Estrich, {Dicke} cm`.

use std::collections::HashMap;

const MAX_NAME: usize = 40;

/// Splits a text into plain parts and placeholders, in order.
fn parts(text: &str) -> Vec<(&str, Option<&str>)> {
    let mut parts = Vec::new();
    let mut plain_from = 0;
    let mut search_from = 0;
    while let Some(open) = text[search_from..].find('{').map(|i| i + search_from) {
        let rest = &text[open + 1..];
        let name = rest.find(['{', '}', '\n']).filter(|&end| rest[end..].starts_with('}')).map(|end| &rest[..end]);
        match name {
            Some(name) if !name.trim().is_empty() && name.chars().count() <= MAX_NAME => {
                parts.push((&text[plain_from..open], Some(name)));
                plain_from = open + name.len() + 2;
                search_from = plain_from;
            }
            _ => search_from = open + 1,
        }
    }
    parts.push((&text[plain_from..], None));
    parts
}

/// The names of all placeholders, each once, in order of appearance.
pub fn names(text: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for name in parts(text).into_iter().filter_map(|(_, name)| name) {
        if !names.iter().any(|n| n == name.trim()) {
            names.push(name.trim().to_owned());
        }
    }
    names
}

/// Fills in the given values. Placeholders without a value stay, for the check to report.
pub fn fill(text: &str, values: &HashMap<String, String>) -> String {
    let mut out = String::with_capacity(text.len());
    for (plain, name) in parts(text) {
        out.push_str(plain);
        if let Some(name) = name {
            match values.get(name.trim()).map(|v| v.trim()).filter(|v| !v.is_empty()) {
                Some(value) => out.push_str(value),
                None => {
                    out.push('{');
                    out.push_str(name);
                    out.push('}');
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs.iter().map(|&(k, v)| (k.to_owned(), v.to_owned())).collect()
    }

    #[test]
    fn finds_each_name_once() {
        assert_eq!(names("{Dicke} cm, Güte {Güte}, {Dicke}"), ["Dicke", "Güte"]);
        assert!(names("keine {} { } {offen und {\nzu}").is_empty());
        assert_eq!(names("{ {Dicke}"), ["Dicke"]);
    }

    #[test]
    fn fills_what_it_can() {
        let text = "Wand {Dicke} cm, {Güte}, { roh";
        assert_eq!(fill(text, &values(&[("Dicke", "24")])), "Wand 24 cm, {Güte}, { roh");
        assert_eq!(fill(text, &values(&[("Dicke", " ")])), text);
    }

    #[test]
    fn a_value_is_not_expanded_again() {
        assert_eq!(fill("{A} {B}", &values(&[("A", "{B}"), ("B", "x")])), "{B} x");
    }
}
