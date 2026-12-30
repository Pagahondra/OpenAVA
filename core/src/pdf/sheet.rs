//! Places writing on pages: measuring, breaking lines and starting new pages.
//! Lengths are in points (1/72 inch), counted from the top left corner.

use std::collections::HashMap;
use std::rc::Rc;

use krilla::text::{GlyphId, KrillaGlyph};
use rustybuzz::{Direction, Face, UnicodeBuffer};

use crate::error::{Error, Result};

pub const WIDTH: f32 = 595.28;
pub const HEIGHT: f32 = 841.89;
pub const LEFT: f32 = 62.0;
pub const RIGHT: f32 = WIDTH - 48.0;

pub const fn mm(mm: f32) -> f32 {
    mm * 72.0 / 25.4
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ink {
    Text,
    Muted,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    pub size: f32,
    pub bold: bool,
    pub ink: Ink,
}

impl Style {
    pub const fn plain(size: f32) -> Self {
        Self { size, bold: false, ink: Ink::Text }
    }

    pub const fn bold(size: f32) -> Self {
        Self { size, bold: true, ink: Ink::Text }
    }

    pub const fn muted(size: f32) -> Self {
        Self { size, bold: false, ink: Ink::Muted }
    }

    /// From one line to the next.
    pub fn leading(self) -> f32 {
        self.size * 1.36
    }
}

/// One line of writing. `y` is the line the letters stand on.
#[derive(Debug, Clone, PartialEq)]
pub struct Writing {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub text: String,
    pub style: Style,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Line {
    pub from: f32,
    pub to: f32,
    pub y: f32,
    pub thick: f32,
}

/// Left, top, width and height of the logo.
pub type Place = [f32; 4];

#[derive(Debug, Default)]
pub struct Page {
    pub writings: Vec<Writing>,
    pub lines: Vec<Line>,
    pub logo: Option<Place>,
}

/// A word at a size of 1. The text ranges of the glyphs count from the start of the word.
#[derive(Debug)]
struct Word {
    width: f32,
    glyphs: Vec<KrillaGlyph>,
}

/// Shapes and measures writing. Every word is shaped once and then remembered, so what was
/// measured is also what gets drawn.
pub struct Fonts {
    faces: [Face<'static>; 2],
    words: [HashMap<String, Rc<Word>>; 2],
}

impl Fonts {
    pub fn new() -> Result<Self> {
        let face = |data| Face::from_slice(data, 0).ok_or_else(|| Error::Pdf("font".to_owned()));
        Ok(Self {
            faces: [face(ttf_noto_sans::REGULAR)?, face(ttf_noto_sans::BOLD)?],
            words: [HashMap::new(), HashMap::new()],
        })
    }

    pub fn width(&mut self, text: &str, style: Style) -> f32 {
        let space = self.word(" ", style.bold).width;
        let words = text.split(' ').map(|word| self.word(word, style.bold).width).sum::<f32>();
        (words + space * text.matches(' ').count() as f32) * style.size
    }

    /// The glyphs of a line, to be drawn one after the other.
    pub fn glyphs(&mut self, text: &str, bold: bool) -> Vec<KrillaGlyph> {
        let mut glyphs = Vec::with_capacity(text.len());
        let mut start = 0;
        for word in text.split_inclusive(' ') {
            let letters = word.trim_end_matches(' ');
            for part in [letters, &word[letters.len()..]] {
                for glyph in &self.word(part, bold).glyphs {
                    let mut glyph = glyph.clone();
                    glyph.text_range = glyph.text_range.start + start..glyph.text_range.end + start;
                    glyphs.push(glyph);
                }
                start += part.len();
            }
        }
        glyphs
    }

    fn word(&mut self, word: &str, bold: bool) -> Rc<Word> {
        let face = &self.faces[usize::from(bold)];
        let words = &mut self.words[usize::from(bold)];
        if let Some(word) = words.get(word) {
            return word.clone();
        }
        let mut buffer = UnicodeBuffer::new();
        buffer.push_str(word);
        buffer.guess_segment_properties();
        buffer.set_direction(Direction::LeftToRight);
        let shaped = rustybuzz::shape(face, &[], buffer);
        let scale = |units: i32| units as f32 / face.units_per_em() as f32;
        let starts: Vec<usize> = shaped.glyph_infos().iter().map(|info| info.cluster as usize).collect();
        let mut glyphs = Vec::with_capacity(starts.len());
        for (n, (info, position)) in shaped.glyph_infos().iter().zip(shaped.glyph_positions()).enumerate() {
            // The letters up to the next glyph that begins further on.
            let end = starts[n..].iter().copied().find(|&start| start > starts[n]).unwrap_or(word.len());
            glyphs.push(KrillaGlyph::new(
                GlyphId::new(info.glyph_id),
                scale(position.x_advance),
                scale(position.x_offset),
                scale(position.y_offset),
                scale(position.y_advance),
                starts[n]..end,
                None,
            ));
        }
        let width = scale(shaped.glyph_positions().iter().map(|position| position.x_advance).sum());
        let shaped = Rc::new(Word { width, glyphs });
        words.insert(word.to_owned(), shaped.clone());
        shaped
    }

    /// Replaces what the font cannot write, because PDF/A allows no gaps.
    pub fn writable(&self, text: &str) -> String {
        let known = |c| self.faces.iter().all(|face| face.glyph_index(c).is_some());
        text.chars()
            .filter_map(|c| match c {
                '\n' => Some('\n'),
                // Diameter signs, usual in texts for construction work.
                '⌀' | '∅' => Some('Ø'),
                _ if c.is_whitespace() => Some(if known(c) && c == '\u{A0}' { c } else { ' ' }),
                _ if is_invisible(c) => None,
                _ if known(c) => Some(c),
                _ => Some('?'),
            })
            .collect()
    }

    /// Breaks text into lines no wider than `width`.
    pub fn wrap(&mut self, text: &str, style: Style, width: f32) -> Vec<String> {
        let text = self.writable(text);
        let space = self.word(" ", style.bold).width * style.size;
        let mut lines = Vec::new();
        for paragraph in text.split('\n') {
            let mut line = String::new();
            let mut used = 0.0;
            for word in paragraph.split(' ') {
                let own = self.word(word, style.bold).width * style.size;
                if !line.is_empty() && used + space + own <= width {
                    line.push(' ');
                    line.push_str(word);
                    used += space + own;
                    continue;
                }
                if !line.is_empty() {
                    lines.push(std::mem::take(&mut line));
                }
                if own <= width {
                    line.push_str(word);
                } else {
                    line = self.cut(word, style, width, &mut lines);
                }
                used = self.width(&line, style);
            }
            lines.push(line);
        }
        lines
    }

    /// Cuts a word that is wider than a line; returns what is left for the last line.
    fn cut(&mut self, word: &str, style: Style, width: f32, lines: &mut Vec<String>) -> String {
        if self.width(word, style) <= width {
            return word.to_owned();
        }
        let mut part = String::new();
        let mut used = 0.0;
        for c in word.chars() {
            let step = self.word(c.encode_utf8(&mut [0; 4]), style.bold).width * style.size;
            if used + step > width && !part.is_empty() {
                lines.push(std::mem::take(&mut part));
                used = 0.0;
            }
            part.push(c);
            used += step;
        }
        part
    }

    /// One line, shortened with an ellipsis if necessary.
    pub fn fit(&mut self, text: &str, style: Style, width: f32) -> String {
        let text = self.writable(text).replace('\n', " ");
        if self.width(&text, style) <= width {
            return text;
        }
        let mut lines = Vec::new();
        let room = width - self.width("…", style);
        let rest = self.cut(&text.replace(' ', "\u{A0}"), style, room, &mut lines);
        let first = lines.into_iter().next().unwrap_or(rest).replace('\u{A0}', " ");
        format!("{}…", first.trim_end())
    }
}

/// Joiners, direction marks and the like: they show nothing, or turn writing around.
fn is_invisible(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{AD}' | '\u{61C}' | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{206F}' | '\u{FE00}'..='\u{FE0F}' | '\u{FEFF}' | '\u{E0000}'..='\u{E0FFF}')
}

/// The pages while they fill up from top to bottom.
pub struct Sheets {
    pub fonts: Fonts,
    pub pages: Vec<Page>,
    /// The top edge of what comes next.
    pub y: f32,
    /// Where the footer begins.
    pub bottom: f32,
}

impl Sheets {
    pub fn new(bottom: f32) -> Result<Self> {
        Ok(Self { fonts: Fonts::new()?, pages: vec![Page::default()], y: 0.0, bottom })
    }

    pub fn page(&mut self) -> &mut Page {
        if self.pages.is_empty() {
            self.pages.push(Page::default());
        }
        let last = self.pages.len() - 1;
        &mut self.pages[last]
    }

    pub fn has_room(&self, height: f32) -> bool {
        self.y + height <= self.bottom
    }

    /// Writes a line whose top edge is at `top`.
    pub fn write(&mut self, x: f32, top: f32, text: &str, style: Style) {
        if text.is_empty() {
            return;
        }
        let width = self.fonts.width(text, style);
        // Letters fill the line from about 1.07 above to 0.29 below the line they stand on.
        let y = top + style.size * 1.07;
        self.page().writings.push(Writing { x, y, width, text: text.to_owned(), style });
    }

    /// Writes a line that ends at `right`.
    pub fn write_right(&mut self, right: f32, top: f32, text: &str, style: Style) {
        let width = self.fonts.width(text, style);
        self.write(right - width, top, text, style);
    }

    pub fn line(&mut self, from: f32, to: f32, y: f32, thick: f32) {
        self.page().lines.push(Line { from, to, y, thick });
    }
}
