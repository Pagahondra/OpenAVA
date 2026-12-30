//! Writes XML.

use std::fmt::Write;

use roxmltree::Node;

use super::read::line;

/// XML with one element per line.
#[derive(Default)]
pub struct Xml {
    pub text: String,
}

impl Xml {
    /// What every file starts with: its phase, such as `84`, its version and who wrote it when.
    pub fn head(&mut self, phase: &str, (version, date): (&str, &str), today: &str) {
        self.text.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
        self.open("GAEB", &[("xmlns", &format!("http://www.gaeb.de/GAEB_DA_XML/DA{phase}/{version}"))]);
        self.open("GAEBInfo", &[]);
        self.leaf("Version", version);
        self.leaf("VersDate", date);
        self.leaf("Date", today);
        self.leaf("ProgSystem", concat!("OpenAVA ", env!("CARGO_PKG_VERSION")));
        self.leaf("ProgName", "OpenAVA");
        self.close("GAEBInfo");
    }

    pub fn open(&mut self, name: &str, attributes: &[(&str, &str)]) {
        let _ = write!(self.text, "<{name}");
        for (key, value) in attributes {
            let _ = write!(self.text, " {key}=\"{}\"", escaped(value));
        }
        self.text.push_str(">\n");
    }

    pub fn close(&mut self, name: &str) {
        let _ = writeln!(self.text, "</{name}>");
    }

    pub fn leaf(&mut self, name: &str, value: &str) {
        let _ = writeln!(self.text, "<{name}>{}</{name}>", escaped(value));
    }

    /// Takes over simple elements that have a content.
    pub fn copy(&mut self, from: Node<'_, '_>, names: &[&str]) {
        for name in names {
            let value = line(from, name);
            if !value.is_empty() {
                self.leaf(name, &value);
            }
        }
    }

    /// Text as paragraphs, one for each line.
    pub fn lines(&mut self, name: &str, text: &str) {
        let lines = text.split('\n').map(|line| format!("<p><span>{}</span></p>", escaped(line)));
        let _ = writeln!(self.text, "<{name}>{}</{name}>", lines.collect::<String>());
    }
}

pub fn escaped(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
