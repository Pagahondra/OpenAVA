//! Finds writing that lies on top of other writing. It looks at what is really painted, so it
//! needs no list of labels and also sees texts that no screen reader would announce.

use eframe::egui::{Rect, Shape, epaint::ClippedShape};

struct Text {
    /// Place in the painting order; what comes later lies on top.
    order: usize,
    /// Lines of one text do not count as overlapping each other.
    block: usize,
    text: String,
    visible: Rect,
}

#[derive(Default)]
struct Painted {
    texts: Vec<Text>,
    /// Opaque areas. What lies below them cannot be seen.
    covers: Vec<(usize, Rect)>,
    count: usize,
}

impl Painted {
    fn add(&mut self, shape: &Shape, clip: Rect) {
        self.count += 1;
        match shape {
            Shape::Vec(shapes) => shapes.iter().for_each(|shape| self.add(shape, clip)),
            Shape::Rect(rect) if rect.fill.is_opaque() => self.covers.push((self.count, rect.rect.intersect(clip))),
            Shape::Text(text) if text.opacity_factor > 0.0 => {
                for row in &text.galley.rows {
                    let line = row.text();
                    // Neighbouring lines and cells may touch.
                    let visible = row.rect().translate(text.pos.to_vec2()).shrink(1.5).intersect(clip);
                    if !line.trim().is_empty() && visible.is_positive() {
                        self.texts.push(Text { order: self.count, block: self.count, text: line, visible });
                    }
                }
            }
            _ => {}
        }
    }
}

/// Pairs of texts that can be seen on top of each other.
pub fn overlaps(shapes: &[ClippedShape]) -> Vec<String> {
    let mut painted = Painted::default();
    shapes.iter().for_each(|shape| painted.add(&shape.shape, shape.clip_rect));

    let mut found = Vec::new();
    for (i, upper) in painted.texts.iter().enumerate() {
        for lower in &painted.texts[..i] {
            let common = upper.visible.intersect(lower.visible);
            let hidden = |(order, area): &(usize, Rect)| {
                (lower.order..upper.order).contains(order) && area.expand(0.5).contains_rect(common)
            };
            if upper.block != lower.block && common.is_positive() && !painted.covers.iter().any(hidden) {
                found.push(format!("{:?} lies on {:?} at {common}", upper.text, lower.text));
            }
        }
    }
    found
}
