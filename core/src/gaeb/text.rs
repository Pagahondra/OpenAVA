//! Formatted text of GAEB as plain text: paragraphs, lists and tables keep their lines.

use roxmltree::Node;

use crate::model::BidderText;

#[derive(Debug, Default)]
pub struct Plain {
    pub text: String,
    /// Pictures and attachments, which plain text cannot show.
    pub pictures: usize,
    /// The gaps that the bidder has to fill in.
    pub gaps: Vec<BidderText>,
    /// Behind the sign of a list, where a paragraph does not need a new line.
    after_sign: bool,
}

impl Plain {
    pub fn add(&mut self, node: Node<'_, '_>) {
        for child in node.children() {
            if let Some(text) = child.text().filter(|_| child.is_text()) {
                // Outside of spans, blanks only indent the file.
                if node.has_tag_name_in("span") || !text.trim().is_empty() {
                    self.push(&text.replace(['\r', '\n', '\t'], " "));
                }
            } else if child.is_element() {
                self.element(child);
            }
        }
    }

    fn element(&mut self, node: Node<'_, '_>) {
        match node.tag_name().name() {
            "br" => self.text.push('\n'),
            "p" | "div" => {
                self.start_line();
                self.add(node);
                self.after_sign = false;
                self.text.push('\n');
            }
            "ul" => self.list(node, None),
            "ol" => self.list(node, Some(node.attribute("start").and_then(|n| n.trim().parse().ok()).unwrap_or(1))),
            "tr" => self.row(node),
            "TextComplement" => self.complement(node),
            "Image" | "image" | "attachment" => {
                self.pictures += 1;
                self.push("[Bild]");
            }
            "Style" | "page" => {}
            _ => self.add(node),
        }
    }

    fn list(&mut self, node: Node<'_, '_>, first: Option<u32>) {
        for (i, entry) in node.children().filter(Node::is_element).enumerate() {
            self.start_line();
            match first {
                Some(first) => self.push(&format!("{}. ", first.saturating_add(i as u32))),
                None => self.push("- "),
            }
            self.after_sign = true;
            self.add(entry);
            self.after_sign = false;
            self.start_line();
        }
    }

    fn row(&mut self, node: Node<'_, '_>) {
        let mut cells = Vec::new();
        for cell in node.children().filter(Node::is_element) {
            let mut plain = Self::default();
            plain.add(cell);
            cells.push(plain.line());
            self.pictures += plain.pictures;
            self.gaps.append(&mut plain.gaps);
        }
        self.start_line();
        self.push(&cells.join(" | "));
        self.start_line();
    }

    /// A gap in the text: filled in by the client, or left for the bidder.
    fn complement(&mut self, node: Node<'_, '_>) {
        let mut part = |name: &str| {
            let mut plain = Self::default();
            if let Some(part) = node.children().find(|n| n.has_tag_name_in(name)) {
                plain.add(part);
            }
            self.pictures += plain.pictures;
            plain.line()
        };
        let (caption, body, tail) = (part("ComplCaption"), part("ComplBody"), part("ComplTail"));
        let body = if node.attribute("Kind") == Some("Bidder") {
            let mark = node.attribute("MarkLbl").and_then(|n| n.trim().parse().ok());
            // The same gap may stand in the short and the long text.
            let mark = mark.unwrap_or_else(|| self.gaps.last().map_or(0, |gap| gap.mark).saturating_add(1));
            // Dots only show where to write; words are a hint.
            let hint = if body.chars().any(char::is_alphanumeric) { format!(": {body}") } else { String::new() };
            let label = [caption.as_str(), tail.as_str()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>();
            self.gaps.push(BidderText { mark, caption: label.join(" … "), value: String::new() });
            format!("[Bieterangabe {mark}{hint}]")
        } else {
            body
        };
        for word in [caption, body, tail].iter().filter(|word| !word.is_empty()) {
            if !self.after_sign && !self.text.is_empty() && !self.text.ends_with([' ', '\n']) {
                self.text.push(' ');
            }
            self.push(word);
        }
    }

    fn push(&mut self, text: &str) {
        self.text.push_str(text);
        self.after_sign = false;
    }

    fn start_line(&mut self) {
        if !self.text.is_empty() && !self.text.ends_with('\n') && !self.after_sign {
            self.text.push('\n');
        }
    }

    /// Everything on one line.
    pub fn line(&self) -> String {
        self.text.split_whitespace().collect::<Vec<_>>().join(" ")
    }
}

/// GAEB files differ in the namespace, so only the name counts.
pub trait LocalName {
    fn has_tag_name_in(&self, name: &str) -> bool;
}

impl LocalName for Node<'_, '_> {
    fn has_tag_name_in(&self, name: &str) -> bool {
        self.is_element() && self.tag_name().name() == name
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(xml: &str) -> Plain {
        let mut plain = Plain::default();
        plain.add(roxmltree::Document::parse(xml).unwrap().root_element());
        plain
    }

    #[test]
    fn paragraphs_lists_and_tables_keep_their_lines() {
        let xml = "<Text>
            <p><span>Wand </span><span style='font-weight:bold'>C25/30</span></p>
            <p/>
            <p><span>Dicke</span><br/><span>25 cm</span></p>
            <ul><li><p><span>geschalt</span></p></li><li><span>bewehrt</span></li></ul>
            <ol start='3'><li><span>drei</span></li><li><span>vier</span></li></ol>
            <table><tr><th><p><span>Achse</span></p></th><td><p><span>A 1</span></p></td></tr></table>
            <span>Ende</span>
        </Text>";
        let expected = "Wand C25/30\n\nDicke\n25 cm\n- geschalt\n- bewehrt\n3. drei\n4. vier\nAchse | A 1\nEnde";
        assert_eq!(plain(xml).text, expected);
    }

    #[test]
    fn gaps_are_marked() {
        let xml = "<DetailTxt><Text><p><span>Dämmung</span></p></Text>
            <TextComplement MarkLbl='7' Kind='Owner'><ComplCaption><span>Dicke</span></ComplCaption>
                <ComplBody><span>16</span></ComplBody><ComplTail><span>cm</span></ComplTail></TextComplement>
            <Text><p><span>nach Wahl</span></p></Text>
            <TextComplement MarkLbl='8' Kind='Bidder'><ComplCaption><span>Fabrikat</span></ComplCaption>
                <ComplBody><span>.......</span></ComplBody></TextComplement></DetailTxt>";
        let plain = plain(xml);
        assert_eq!(plain.text, "Dämmung\nDicke 16 cm\nnach Wahl\nFabrikat [Bieterangabe 8]");
        assert_eq!(plain.gaps, [BidderText { mark: 8, caption: "Fabrikat".into(), value: String::new() }]);
    }
}
