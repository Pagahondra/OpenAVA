//! Turns the finished pages into a file.

use krilla::color::rgb;
use krilla::configure::{Archival, ConfigurationBuilder};
use krilla::geom::{PathBuilder, Point, Size, Transform};
use krilla::image::Image;
use krilla::metadata::{DateTime, Metadata};
use krilla::num::NormalizedF32;
use krilla::page::PageSettings;
use krilla::paint::{Fill, Stroke};
use krilla::text::Font;
use krilla::{Document, SerializeSettings};

use super::offer::Content;
use super::sheet::{Fonts, HEIGHT, Ink, Page, WIDTH};
use crate::error::{Error, Result};
use crate::i18n::Lang;

fn color(ink: Ink) -> rgb::Color {
    match ink {
        Ink::Text => rgb::Color::new(24, 28, 30),
        Ink::Muted => rgb::Color::new(92, 100, 104),
    }
}

fn failed(reason: impl ToString) -> Error {
    Error::Pdf(reason.to_string())
}

pub fn write(pages: &[Page], shaper: &mut Fonts, logo: Option<Image>, content: &Content<'_>) -> Result<Vec<u8>> {
    let configuration = ConfigurationBuilder::new()
        .with_archival_validator(Archival::A2_B)
        .finish()
        .map_err(|e| failed(format!("{e:?}")))?;
    let mut document = Document::new_with(SerializeSettings { configuration, ..SerializeSettings::default() });
    let font = |data: &'static [u8]| Font::new(data.to_vec().into(), 0).ok_or_else(|| failed("font"));
    let fonts = [font(ttf_noto_sans::REGULAR)?, font(ttf_noto_sans::BOLD)?];

    for page in pages {
        let settings = PageSettings::from_wh(WIDTH, HEIGHT).ok_or_else(|| failed("page size"))?;
        let mut sheet = document.start_page_with(settings);
        let mut surface = sheet.surface();
        if let (Some(logo), Some([x, y, width, height])) = (&logo, page.logo) {
            let size = Size::from_wh(width, height).ok_or_else(|| failed("logo size"))?;
            surface.push_transform(&Transform::from_translate(x, y));
            surface.draw_image(logo.clone(), size);
            surface.pop();
        }
        surface.set_fill(None);
        for line in &page.lines {
            let mut path = PathBuilder::new();
            path.move_to(line.from, line.y);
            path.line_to(line.to, line.y);
            surface.set_stroke(Some(Stroke {
                paint: color(Ink::Muted).into(),
                width: line.thick,
                ..Stroke::default()
            }));
            if let Some(path) = path.finish() {
                surface.draw_path(&path);
            }
        }
        surface.set_stroke(None);
        for writing in &page.writings {
            let paint = color(writing.style.ink);
            surface.set_fill(Some(Fill { paint: paint.into(), opacity: NormalizedF32::ONE, ..Fill::default() }));
            let font = fonts[usize::from(writing.style.bold)].clone();
            let start = Point::from_xy(writing.x, writing.y);
            let glyphs = shaper.glyphs(&writing.text, writing.style.bold);
            surface.draw_glyphs(start, &glyphs, font, &writing.text, writing.style.size, false);
        }
        surface.finish();
        sheet.finish();
    }
    document.set_metadata(metadata(content));
    document.finish().map_err(failed)
}

fn metadata(content: &Content<'_>) -> Metadata {
    let mut date = content.offer.date.split('-').map(|part| part.parse::<u16>().unwrap_or(1));
    let mut next = || date.next().unwrap_or(1);
    // The date of the offer, not the clock, so that the file does not change by itself.
    let created = DateTime::new(next()).month(next() as u8).day(next() as u8);
    Metadata::new()
        .title(content.title())
        .authors(vec![content.company.name.clone()])
        .creator("OpenAVA".to_owned())
        .language(if content.lang == Lang::De { "de-DE" } else { "en-GB" }.to_owned())
        .creation_date(created)
}

/// Draws the picture alone, which decodes it.
pub fn try_picture(image: Image) -> Result<()> {
    let mut document = Document::new();
    let mut page = document.start_page();
    let mut surface = page.surface();
    surface.draw_image(image, Size::from_wh(10.0, 10.0).ok_or_else(|| failed("logo size"))?);
    surface.finish();
    page.finish();
    document.finish().map(|_| ()).map_err(failed)
}
