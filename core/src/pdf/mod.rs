//! The offer as a PDF. [`offer`] decides what is said, [`sheet`] where it goes on the pages,
//! [`write`] turns the pages into a file.

mod offer;
mod sheet;
#[cfg(test)]
mod tests;
mod write;

use crate::error::{Error, Field, Problem, Result};
use crate::i18n::Lang;
use crate::model::BoqId;
use crate::store::Store;

const MAX_LOGO_BYTES: usize = 5 * 1024 * 1024;
const MAX_LOGO_SIDE: u32 = 4_000;

/// The offer for an LV as a PDF/A-2b file. The same data always gives the same file.
pub fn offer_pdf(store: &Store, id: BoqId, lang: Lang) -> Result<Vec<u8>> {
    let tree = store.boq_tree(id)?;
    let project = store.project(tree.boq.project_id)?;
    let company = store.company()?;
    if company.name.is_empty() {
        return Err(Error::CompanyMissing);
    }
    let offer = store.offer(id, lang)?;
    let logo = company.logo.as_deref().map(picture).transpose()?;
    let bidder_texts = store.bidder_texts(id)?;
    let content = offer::Content {
        tree: &tree,
        bidder_texts: &bidder_texts,
        project: &project,
        company: &company,
        offer: &offer,
        lang,
    };
    let (pages, mut fonts) = offer::lay_out(&content, logo.as_ref().map(krilla::image::Image::size))?;
    write::write(&pages, &mut fonts, logo, &content)
}

/// Decodes the picture completely, so that a broken one is not noticed only when an offer is due.
pub(crate) fn check_logo(data: &[u8]) -> Result<()> {
    write::try_picture(picture(data)?).map_err(|_| Error::Invalid(Field::Logo, Problem::NotAPicture))
}

fn picture(data: &[u8]) -> Result<krilla::image::Image> {
    use krilla::image::Image;
    let refused = Error::Invalid(Field::Logo, Problem::NotAPicture);
    if data.len() > MAX_LOGO_BYTES {
        return Err(refused);
    }
    let read = if data.starts_with(b"\x89PNG") { Image::from_png } else { Image::from_jpeg };
    match read(data.to_vec().into(), false) {
        // Small files can hold huge pictures, so the size is looked at before decoding.
        Ok(image) if [image.size().0, image.size().1].iter().all(|side| (1..=MAX_LOGO_SIDE).contains(side)) => {
            Ok(image)
        }
        _ => Err(refused),
    }
}
