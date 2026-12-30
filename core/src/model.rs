//! What a project consists of.

use crate::din276::CostGroup;
use crate::number::{Money, Quantity, UnitPrice};

macro_rules! ids {
    ($($name:ident),*) => {$(
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(pub i64);

        impl rusqlite::types::ToSql for $name {
            fn to_sql(&self, target: rusqlite::types::Assign<'_>) -> rusqlite::Result<()> {
                self.0.to_sql(target)
            }
        }

        impl rusqlite::types::FromSql for $name {
            fn column_result(value: rusqlite::types::ValueRef<'_>) -> rusqlite::types::FromSqlResult<Self> {
                i64::column_result(value).map(Self)
            }
        }
    )*};
}
ids!(ProjectId, BoqId, SectionId, ItemId, CatalogEntryId, CatalogPriceId);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    pub id: ProjectId,
    pub guid: String,
    pub name: String,
    pub description: String,
}

/// Leistungsverzeichnis (LV)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Boq {
    pub id: BoqId,
    pub guid: String,
    pub project_id: ProjectId,
    /// Short name, at most 20 characters, unique in the project.
    pub name: String,
    pub title: String,
    pub layout: OzLayout,
    /// VAT in hundredths of a percent: 1900 = 19 %.
    pub vat_basis_points: u32,
}

/// How many digits the numbers of titles and positions have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OzLayout {
    pub level_digits: usize,
    pub item_digits: usize,
}

impl Default for OzLayout {
    fn default() -> Self {
        Self { level_digits: 2, item_digits: 4 }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewBoq {
    pub name: String,
    pub title: String,
    pub layout: OzLayout,
    pub vat_basis_points: u32,
}

impl NewBoq {
    /// An LV with the usual layout and 19 % VAT.
    pub fn new(name: impl Into<String>, title: impl Into<String>) -> Self {
        Self { name: name.into(), title: title.into(), layout: OzLayout::default(), vat_basis_points: 1_900 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SectionKind {
    /// Los, on the top level only.
    Lot,
    /// Titel, on any level.
    Title,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub id: SectionId,
    pub guid: String,
    pub parent_id: Option<SectionId>,
    pub kind: SectionKind,
    pub number: String,
    pub title: String,
}

/// Position
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub id: ItemId,
    pub guid: String,
    pub section_id: SectionId,
    pub number: String,
    pub short_text: String,
    pub long_text: String,
    pub quantity: Quantity,
    pub unit: String,
    /// `None` until the position is priced. Zero is a price.
    pub unit_price: Option<UnitPrice>,
    pub cost_group: Option<CostGroup>,
    /// The catalogue entry the position was made from.
    pub catalog_entry_id: Option<CatalogEntryId>,
    /// The catalogue price at that moment.
    pub catalog_price: Option<UnitPrice>,
}

impl Item {
    /// GP. Stored items are checked to have a total that fits, see `Store`.
    pub fn total(&self) -> Option<Money> {
        self.unit_price.and_then(|price| Money::total(self.quantity, price).ok())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NewItem {
    /// `None` takes the next free number.
    pub number: Option<String>,
    pub short_text: String,
    pub long_text: String,
    pub quantity: Quantity,
    pub unit: String,
    pub unit_price: Option<UnitPrice>,
    pub cost_group: Option<CostGroup>,
}

/// Changes to a position. `None` leaves a field as it is, so that two editors
/// of different fields do not undo each other.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ItemPatch {
    pub number: Option<String>,
    pub short_text: Option<String>,
    pub long_text: Option<String>,
    pub quantity: Option<Quantity>,
    pub unit: Option<String>,
    /// `Some(None)` removes the price.
    pub unit_price: Option<Option<UnitPrice>>,
    pub cost_group: Option<Option<CostGroup>>,
}

/// A whole LV with sums, ready to show, check or export.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoqTree {
    pub boq: Boq,
    pub sections: Vec<SectionNode>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionNode {
    pub section: Section,
    /// The full number, such as `01.02`.
    pub oz: String,
    pub children: Vec<SectionNode>,
    pub items: Vec<ItemNode>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemNode {
    pub item: Item,
    /// The full number, such as `01.02.0010`.
    pub oz: String,
}

/// Sums of the rounded GPs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Sums {
    pub net: Money,
    /// Positions without a price. As long as there are any, the sum is incomplete.
    pub unpriced: usize,
}

impl SectionNode {
    pub fn sums(&self) -> Sums {
        let items = self.items.iter().map(|node| match node.item.total() {
            Some(net) => Sums { net, unpriced: 0 },
            None => Sums { net: Money::ZERO, unpriced: 1 },
        });
        add_up(items.chain(self.children.iter().map(Self::sums)))
    }

    /// Calls `visit` for every position below, in order.
    pub fn for_each_item<'a>(&'a self, visit: &mut impl FnMut(&'a ItemNode)) {
        self.items.iter().for_each(&mut *visit);
        self.children.iter().for_each(|child| child.for_each_item(visit));
    }
}

impl BoqTree {
    pub fn sums(&self) -> Sums {
        add_up(self.sections.iter().map(SectionNode::sums))
    }

    pub fn vat(&self) -> Money {
        self.sums().net.percentage(self.boq.vat_basis_points)
    }

    pub fn gross(&self) -> Money {
        self.sums().net.plus(self.vat())
    }

    /// All positions in the order of the LV.
    pub fn items(&self) -> Vec<&ItemNode> {
        let mut items = Vec::new();
        self.sections.iter().for_each(|section| section.for_each_item(&mut |item| items.push(item)));
        items
    }
}

fn add_up(sums: impl Iterator<Item = Sums>) -> Sums {
    sums.fold(Sums::default(), |a, b| Sums { net: a.net.plus(b.net), unpriced: a.unpriced + b.unpriced })
}

/// A reusable text in the Leistungskatalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogEntry {
    pub id: CatalogEntryId,
    pub short_text: String,
    pub long_text: String,
    pub unit: String,
    /// Gewerk
    pub trade: String,
    pub cost_group: Option<CostGroup>,
    /// The price that applies today.
    pub price: Option<UnitPrice>,
}

/// What a catalogue entry says, for creating and replacing one.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CatalogText {
    pub short_text: String,
    pub long_text: String,
    pub unit: String,
    pub trade: String,
    pub cost_group: Option<CostGroup>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PriceSource {
    Calculation,
    Supplier,
    Offer,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogPrice {
    pub id: CatalogPriceId,
    pub price: UnitPrice,
    /// `YYYY-MM-DD`. A price with a later date waits until then.
    pub valid_from: String,
    pub source: PriceSource,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewCatalogPrice {
    pub price: UnitPrice,
    /// `None` is today.
    pub valid_from: Option<String>,
    pub source: PriceSource,
    pub note: String,
}

/// The own company, as it appears on an offer.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Company {
    pub name: String,
    /// Street and town, one below the other.
    pub address: String,
    /// Telephone, e-mail and the like, one below the other.
    pub contact: String,
    /// At the foot of every page: tax numbers, bank account, register.
    pub footer: String,
    /// PNG or JPEG.
    pub logo: Option<Vec<u8>>,
}

/// What turns an LV into an offer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub number: String,
    /// `YYYY-MM-DD`
    pub date: String,
    pub valid_until: Option<String>,
    /// Name and address as on the envelope.
    pub client: String,
    pub intro: String,
    pub closing: String,
    /// Prints the Langtexte, not just the Kurztexte.
    pub long_texts: bool,
}
