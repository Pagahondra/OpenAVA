//! What a project consists of.

use crate::din276::CostGroup;
use crate::i18n::{Lang, Text};
use crate::number::{Money, Percent, Quantity, UnitPrice};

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
ids!(ProjectId, BoqId, SectionId, ItemId, NoteId, CatalogEntryId, CatalogPriceId);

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
    /// Set if the LV came from a client. It is locked then, see [`crate::Error::Locked`].
    pub tender: Option<TenderInfo>,
}

/// What a client's file says about the tender.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TenderInfo {
    /// Vergabenummer
    pub award_number: String,
    /// Name and address as on the envelope.
    pub client: String,
    /// Eröffnungstermin, `YYYY-MM-DD`: the offer has to be there by then.
    pub opening: Option<String>,
    /// `HH:MM`
    pub opening_time: Option<String>,
    /// How many decimals an EP may have.
    pub price_decimals: u32,
}

/// A gap in the text of a position that the bidder fills in, such as the make.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BidderText {
    /// The number of the gap in the text.
    pub mark: u32,
    pub caption: String,
    /// Empty until it is filled in.
    pub value: String,
}

/// A text between titles and positions, such as Vorbemerkungen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub id: NoteId,
    pub title: String,
    pub text: String,
    /// Its place among everything on the same level.
    pub rank: i64,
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
    /// The place in a client's LV; 0 where the numbers give the order.
    pub rank: i64,
    /// Only holds the positions of an LV without titles and has no number to show.
    pub implied: bool,
}

/// Whether a position belongs to the sum of the offer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ItemKind {
    #[default]
    Normal,
    /// Bedarfsposition: priced, but not in the sum.
    Optional,
    /// Bedarfsposition that is in the sum nevertheless.
    OptionalCounted,
    /// Alternativposition: could replace another one, not in the sum.
    Alternative,
}

impl ItemKind {
    pub const ALL: [Self; 4] = [Self::Normal, Self::Optional, Self::OptionalCounted, Self::Alternative];

    pub const fn counts(self) -> bool {
        matches!(self, Self::Normal | Self::OptionalCounted)
    }

    pub fn name(self, lang: Lang) -> &'static str {
        match self {
            Self::Normal => Text::new("Normalposition", "Normal position"),
            Self::Optional => Text::new("Bedarfsposition ohne Gesamtbetrag", "Bedarfsposition, not in the sum"),
            Self::OptionalCounted => Text::new("Bedarfsposition mit Gesamtbetrag", "Bedarfsposition, in the sum"),
            Self::Alternative => Text::new("Alternativposition", "Alternativposition"),
        }
        .get(lang)
    }
}

/// The GAEB Zuordnungszahl, which ties alternatives to the position they could replace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Alternatives {
    pub group: u16,
    /// 0 for the position itself, its alternatives count from 1.
    pub serial: u8,
}

/// Which positions a Zuschlagsposition applies to. Only what counts towards the sum is part of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurchargeOn {
    /// Those the client has marked since the Zuschlagsposition before.
    Marked,
    /// All before it in the same title.
    Preceding,
    /// Those the client has listed, maybe with a part of their quantity.
    Listed,
}

impl SurchargeOn {
    pub fn name(self, lang: Lang) -> &'static str {
        match self {
            Self::Marked => Text::new(
                "Zuschlag auf die gekennzeichneten Positionen davor",
                "surcharge on the marked positions before it",
            ),
            Self::Preceding => {
                Text::new("Zuschlag auf alle Positionen davor im Titel", "surcharge on all before it in the title")
            }
            Self::Listed => Text::new("Zuschlag auf die aufgeführten Positionen", "surcharge on the listed positions"),
        }
        .get(lang)
    }
}

/// What makes a position a Zuschlagsposition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Surcharge {
    pub on: SurchargeOn,
    /// `None` until the bidder has filled it in.
    pub percent: Option<Percent>,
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
    pub kind: ItemKind,
    pub alternatives: Option<Alternatives>,
    /// The catalogue entry the position was made from.
    pub catalog_entry_id: Option<CatalogEntryId>,
    /// The catalogue price at that moment.
    pub catalog_price: Option<UnitPrice>,
    /// The place in a client's LV; 0 where the numbers give the order.
    pub rank: i64,
    /// The client leaves the quantity to the bidder.
    pub quantity_open: bool,
    /// A Zuschlagsposition has a percentage in place of quantity and unit price.
    pub surcharge: Option<Surcharge>,
    /// The client has marked it for a surcharge, see [`SurchargeOn::Marked`].
    pub marked: bool,
}

impl Item {
    /// Whether it adds to the sum of its own title. In a title that is an alternative as a whole, the
    /// positions do so, although nothing of it is part of the LV's sum.
    pub(crate) fn counts_in_title(&self) -> bool {
        let instead = self.alternatives.is_some_and(|a| a.serial > 0);
        self.kind.counts() || self.kind == ItemKind::Alternative && !instead
    }

    /// Quantity × EP. [`ItemNode::total`] also knows the GP of a Zuschlagsposition. Stored items are checked to have a total that fits, see `Store`.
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
    /// An alternative belongs to the last normal position before it in the same title.
    pub kind: Option<ItemKind>,
    /// For a Zuschlagsposition. `Some(None)` removes the percentage.
    pub percent: Option<Option<Percent>>,
}

/// A whole LV with sums, ready to show, check or export.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoqTree {
    pub boq: Boq,
    /// Texts that belong to the LV as a whole.
    pub notes: Vec<Note>,
    pub sections: Vec<SectionNode>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionNode {
    pub section: Section,
    /// The full number, such as `01.02`.
    pub oz: String,
    pub children: Vec<SectionNode>,
    pub items: Vec<ItemNode>,
    pub notes: Vec<Note>,
}

/// Something on one level of the LV.
#[derive(Debug, Clone, Copy)]
pub enum Entry<'a> {
    Note(&'a Note),
    Item(&'a ItemNode),
    Section(&'a SectionNode),
}

impl Entry<'_> {
    const fn rank(&self) -> i64 {
        match self {
            Self::Note(note) => note.rank,
            Self::Item(node) => node.item.rank,
            Self::Section(node) => node.section.rank,
        }
    }
}

/// Everything on one level in the order to show it.
fn in_order<'a>(notes: &'a [Note], items: &'a [ItemNode], sections: &'a [SectionNode]) -> Vec<Entry<'a>> {
    let sections = sections.iter().map(Entry::Section);
    let mut entries: Vec<_> =
        notes.iter().map(Entry::Note).chain(items.iter().map(Entry::Item)).chain(sections).collect();
    entries.sort_by_key(Entry::rank);
    entries
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemNode {
    pub item: Item,
    /// The full number, such as `01.02.0010`.
    pub oz: String,
    /// The amount that a Zuschlagsposition is a percentage of; zero for all others.
    pub base: Money,
}

impl ItemNode {
    /// GP, `None` as long as the price or percentage is missing.
    pub fn total(&self) -> Option<Money> {
        match self.item.surcharge {
            Some(surcharge) => surcharge.percent.map(|percent| self.base.surcharge(percent)),
            None => self.item.total(),
        }
    }
}

/// Sums of the rounded GPs of the positions that count.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Sums {
    pub net: Money,
    /// Positions without a price. As long as there are any, the sum is incomplete.
    pub unpriced: usize,
}

impl SectionNode {
    /// What stands below, in the order of the LV.
    pub fn entries(&self) -> Vec<Entry<'_>> {
        in_order(&self.notes, &self.items, &self.children)
    }

    pub fn sums(&self) -> Sums {
        let items = self.items.iter().map(|node| match node.total() {
            Some(net) => Sums { net: if node.item.kind.counts() { net } else { Money::ZERO }, unpriced: 0 },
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
    /// The top level in the order of the LV.
    pub fn entries(&self) -> Vec<Entry<'_>> {
        in_order(&self.notes, &[], &self.sections)
    }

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

impl BoqTree {
    /// The position that this one could replace.
    pub fn base_of(&self, alternative: &Item) -> Option<&ItemNode> {
        let group = alternative.alternatives.filter(|a| a.serial > 0)?.group;
        let base = Some(Alternatives { group, serial: 0 });
        self.items().into_iter().find(|node| node.item.alternatives == base)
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
