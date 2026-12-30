// The icon in every size and format, drawn from docs/images/icon.svg. Used by build.rs for the window and the
// Windows program, and by examples/icons.rs for the packages.

use std::error::Error;

use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{Options, Resolvers, Tree};

const SVG: &[u8] = include_bytes!("../docs/images/icon.svg");

/// `share` is the part of the width the drawing fills, in the middle of the picture.
pub fn draw(size: u16, share: f32) -> Result<Pixmap, Box<dyn Error>> {
    let tree = Tree::from_data(SVG, &Options::default(), &Resolvers::default())?;
    let mut picture = Pixmap::new(size.into(), size.into()).ok_or("an icon without pixels")?;
    let side = f32::from(size);
    let (scale, edge) = (side * share / tree.size().width(), side * (1.0 - share) / 2.0);
    resvg::render(&tree, Transform::from_row(scale, 0.0, 0.0, scale, edge, edge), &mut picture.as_mut());
    Ok(picture)
}

/// The icon file of Windows: a table of contents and the pictures as PNG behind it.
#[allow(dead_code, reason = "only needed by one of the two")]
pub fn ico() -> Result<Vec<u8>, Box<dyn Error>> {
    const SIZES: [u16; 7] = [16, 24, 32, 48, 64, 128, 256];
    let pictures =
        SIZES.iter().map(|size| Ok(draw(*size, 1.0)?.encode_png()?)).collect::<Result<Vec<_>, Box<dyn Error>>>()?;
    let mut file = [0_u16, 1, u16::try_from(SIZES.len())?].map(u16::to_le_bytes).concat();
    let mut start = u32::try_from(file.len() + 16 * SIZES.len())?;
    for (size, picture) in SIZES.iter().zip(&pictures) {
        // 256 does not fit into a byte and is written as 0.
        let side = u8::try_from(*size).unwrap_or(0);
        let length = u32::try_from(picture.len())?;
        file.extend([side, side, 0, 0]);
        file.extend([1_u16, 32].map(u16::to_le_bytes).concat());
        file.extend([length, start].map(u32::to_le_bytes).concat());
        start += length;
    }
    file.extend(pictures.concat());
    Ok(file)
}
