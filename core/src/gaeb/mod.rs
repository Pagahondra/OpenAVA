//! GAEB DA XML, the format in which tenders and offers are exchanged.
//!
//! Element names and limits are those of the official schemas 3.2 and 3.3. What a file contains
//! but OpenAVA cannot represent becomes a [`Notice`]; what would lead to a wrong offer is refused.

mod decode;
mod own;
mod read;
mod text;
mod write;
mod xml;

use crate::error::{Error, Result};
use crate::i18n::{Lang, Text};
use crate::model::{Alternatives, BidderText, BoqId, ItemKind, SectionKind, SurchargeOn, TenderInfo};
use crate::number::Quantity;
use crate::store::Store;

/// 13 digits, 2 of them decimals; in cents.
const MAX_AMOUNT: u64 = 9_999_999_999_999;

/// Even LVs with pictures stay far below.
pub const MAX_FILE: usize = 64 * 1024 * 1024;

/// A tender as it was read, not stored yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tender {
    pub project: String,
    pub project_description: String,
    pub name: String,
    pub title: String,
    pub info: TenderInfo,
    /// The rate that most positions name, if any does.
    pub vat_basis_points: Option<u32>,
    pub notices: Vec<Notice>,
    pub(crate) entries: Vec<TenderEntry>,
    pub(crate) file: Vec<u8>,
}

/// In the order of the file, on every level.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TenderEntry {
    Note { title: String, text: String },
    Section(TenderSection),
    Item(Box<TenderItem>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TenderSection {
    pub kind: SectionKind,
    /// Empty if the file has positions without a title around them.
    pub number: String,
    pub title: String,
    pub entries: Vec<TenderEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TenderItem {
    pub number: String,
    pub short_text: String,
    pub long_text: String,
    pub quantity: Quantity,
    /// The bidder fills in the quantity.
    pub quantity_open: bool,
    pub unit: String,
    pub kind: ItemKind,
    pub alternatives: Option<Alternatives>,
    pub bidder_texts: Vec<BidderText>,
    /// The ID in the file, which a surcharge refers to.
    pub id: String,
    pub surcharge: Option<TenderSurcharge>,
    pub marked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TenderSurcharge {
    pub on: SurchargeOn,
    /// IDs of positions, maybe with a part of their quantity.
    pub listed: Vec<(String, Option<Quantity>)>,
}

/// Something in the file that a person should know about, because OpenAVA shows it differently or not at all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub code: NoticeCode,
    /// The title or position concerned; empty for the LV as a whole.
    pub oz: String,
    /// What exactly, where the code alone does not say it.
    pub detail: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NoticeCode {
    Version,
    Encoding,
    Picture,
    Surcharge,
    PriceBreakdown,
    SubDescription,
    AreaVoid,
    AreaAlternative,
    OtherVat,
    UnitCut,
    ShortTextCut,
    HireTime,
    LotGroups,
    Ignored,
}

impl NoticeCode {
    pub const ALL: [Self; 14] = [
        Self::Version,
        Self::Encoding,
        Self::Picture,
        Self::Surcharge,
        Self::PriceBreakdown,
        Self::SubDescription,
        Self::AreaVoid,
        Self::AreaAlternative,
        Self::OtherVat,
        Self::UnitCut,
        Self::ShortTextCut,
        Self::HireTime,
        Self::LotGroups,
        Self::Ignored,
    ];

    /// Stable name for assistants and the database.
    pub const fn id(self) -> &'static str {
        match self {
            Self::Version => "tender_version",
            Self::Encoding => "tender_encoding",
            Self::Picture => "tender_picture",
            Self::Surcharge => "tender_surcharge",
            Self::PriceBreakdown => "tender_price_breakdown",
            Self::SubDescription => "tender_sub_description",
            Self::AreaVoid => "tender_area_void",
            Self::AreaAlternative => "tender_area_alternative",
            Self::OtherVat => "tender_other_vat",
            Self::UnitCut => "tender_unit_cut",
            Self::ShortTextCut => "tender_short_text_cut",
            Self::HireTime => "tender_hire_time",
            Self::LotGroups => "tender_lot_groups",
            Self::Ignored => "tender_ignored",
        }
    }

    /// Whether the offer may be incomplete because of it.
    pub const fn is_warning(self) -> bool {
        matches!(
            self,
            Self::Encoding
                | Self::Surcharge
                | Self::PriceBreakdown
                | Self::SubDescription
                | Self::OtherVat
                | Self::HireTime
                | Self::LotGroups
                | Self::Ignored
        )
    }

    pub(crate) const fn text(self) -> Text {
        match self {
            Self::Version => Text::new(
                "Diese GAEB-Version ist nicht erprobt, bitte genau prüfen",
                "this GAEB version is untested, please check carefully",
            ),
            Self::Encoding => Text::new(
                "Die Datei nennt eine falsche Zeichenkodierung, bitte die Umlaute prüfen",
                "the file names the wrong character encoding, please check the umlauts",
            ),
            Self::Picture => Text::new(
                "Ein Bild oder Anhang im Text wird nicht angezeigt",
                "a picture or attachment in the text is not shown",
            ),
            Self::Surcharge => Text::new(
                "Zuschlagsposition: Ihr Bezug ist nicht vollständig lesbar, bitte den Betrag prüfen",
                "Zuschlagsposition: what it applies to is not fully readable, please check the amount",
            ),
            Self::PriceBreakdown => Text::new(
                "Eine Aufgliederung der Einheitspreise ist verlangt, Positionen",
                "a breakdown of the unit prices is asked for, positions",
            ),
            Self::SubDescription => Text::new(
                "Zu Unterbeschreibungen sind eigene Angaben verlangt",
                "separate figures are asked for sub-descriptions",
            ),
            Self::AreaVoid => Text::new(
                "Der Bereich entfällt, seine Positionen sind nicht übernommen",
                "the area is void, its positions are left out",
            ),
            Self::AreaAlternative => {
                Text::new("Alternativer Bereich, nicht in der Summe", "alternative area, not in the sum")
            }
            Self::OtherVat => Text::new(
                "Für die Position gilt ein anderer Umsatzsteuersatz",
                "a different VAT rate applies to the position",
            ),
            Self::UnitCut => Text::new("Die Einheit ist gekürzt, sie lautet", "the unit is shortened, in full"),
            Self::ShortTextCut => Text::new("Der Kurztext ist gekürzt", "the short text is shortened"),
            Self::HireTime => Text::new(
                "Zur Position gehört eine Vorhaltezeit, bitte im Preis beachten",
                "the position has a time of use, mind it in the price",
            ),
            Self::LotGroups => Text::new(
                "Lose sind zu Gruppen zusammengefasst, die OpenAVA nicht anzeigt",
                "lots are grouped, which OpenAVA does not show",
            ),
            Self::Ignored => Text::new("Diese Angabe der Datei ist nicht übernommen", "not taken over from the file"),
        }
    }
}

impl Notice {
    pub fn message(&self, lang: Lang) -> String {
        let text = self.code.text().get(lang);
        if self.detail.is_empty() { text.to_owned() } else { format!("{text}: {}", self.detail) }
    }
}

/// Why a file cannot be imported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GaebError {
    TooLarge,
    /// GAEB 90 or GAEB 2000, the predecessors of GAEB DA XML.
    OldFormat,
    NotGaeb,
    /// The XML is damaged; says where.
    Broken(String),
    /// Another phase than a tender, such as an offer.
    NotATender(String),
    NoBoq,
    Currency(String),
    Quantity {
        oz: String,
        text: String,
    },
    /// A Zuschlagsposition of a kind that does not exist.
    Surcharge {
        oz: String,
        text: String,
    },
    BadNumber(String),
    NumberTwice(String),
    /// Only a client's tender can be answered.
    NotFromTender,
    /// A client's LV is not sent out as a tender of one's own.
    FromTender,
    /// The address of the own company does not consist of what GAEB asks for.
    Address,
    /// The LV and the client's file do not contain the same.
    Mismatch,
}

impl GaebError {
    pub(crate) fn message(&self, lang: Lang) -> String {
        let (text, detail) = match self {
            Self::TooLarge => (Text::new("Die Datei ist zu groß", "the file is too large"), ""),
            Self::OldFormat => (
                Text::new(
                    "Die Datei ist im älteren Format GAEB 90 oder GAEB 2000. Bitte GAEB DA XML (.x83) anfordern",
                    "the file is in the older format GAEB 90 or GAEB 2000. Please ask for GAEB DA XML (.x83)",
                ),
                "",
            ),
            Self::NotGaeb => (Text::new("Das ist keine GAEB-Datei", "this is not a GAEB file"), ""),
            Self::Broken(e) => (Text::new("Die Datei ist beschädigt", "the file is damaged"), e.as_str()),
            Self::NotATender(phase) => (
                Text::new(
                    "Nur Ausschreibungen (X81 bis X83) lassen sich einlesen. Diese Datei hat die Austauschphase",
                    "only tenders (X81 to X83) can be imported. The phase of this file is",
                ),
                phase.as_str(),
            ),
            Self::NoBoq => (Text::new("Die Datei enthält kein LV", "the file contains no LV"), ""),
            Self::Currency(currency) => (
                Text::new("OpenAVA rechnet nur in Euro. Die Währung ist", "OpenAVA calculates in euros only. It says"),
                currency.as_str(),
            ),
            Self::Quantity { oz, text } => {
                return match lang {
                    Lang::De => format!("Position {oz}: Mit der Menge „{text}“ kann OpenAVA nicht rechnen"),
                    Lang::En => format!("item {oz}: OpenAVA cannot calculate with the quantity {text:?}"),
                };
            }
            Self::Surcharge { oz, text } => {
                return match lang {
                    Lang::De => format!("Position {oz}: Die Art des Zuschlags „{text}“ ist unbekannt"),
                    Lang::En => format!("item {oz}: unknown kind of surcharge {text:?}"),
                };
            }
            Self::BadNumber(oz) => {
                (Text::new("Ungültige oder fehlende Ordnungszahl", "invalid or missing OZ"), oz.as_str())
            }
            Self::NotFromTender => (
                Text::new(
                    "Nur ein LV aus einer Ausschreibung lässt sich als X84 zurückgeben",
                    "only an LV that came as a tender can be returned as X84",
                ),
                "",
            ),
            Self::FromTender => (
                Text::new(
                    "Nur ein eigenes LV lässt sich als Ausschreibung (X83) speichern",
                    "only an LV of your own can be saved as a tender (X83)",
                ),
                "",
            ),
            Self::Address => (
                Text::new(
                    "Die GAEB-Datei braucht die Anschrift der eigenen Firma mit Straße und darunter Postleitzahl und \
                     Ort, je Zeile höchstens 40 Zeichen. Bitte unter „Firma“ ergänzen",
                    "the GAEB file needs the address of your company with the street and below it postcode and town, \
                     at most 40 characters per line. Please complete it under \"Company\"",
                ),
                "",
            ),
            Self::Mismatch => (
                Text::new(
                    "Das LV passt nicht zur eingelesenen Datei. Bitte die Ausschreibung neu einlesen",
                    "the LV does not match the imported file. Please import the tender again",
                ),
                "",
            ),
            Self::NumberTwice(oz) => {
                (Text::new("Diese Ordnungszahl kommt doppelt vor", "this OZ occurs twice"), oz.as_str())
            }
        };
        let text = text.get(lang);
        if detail.is_empty() { text.to_owned() } else { format!("{text}: {detail}") }
    }
}

/// Reads a tender, phases 81 to 83.
pub fn read(file: &[u8]) -> Result<Tender> {
    read::tender(file)
}

/// The priced offer for a client's tender as X84, in the version of the client's file.
pub fn offer_x84(store: &Store, id: BoqId) -> Result<Vec<u8>> {
    let tree = store.boq_tree(id)?;
    let file = store.tender_file(id)?.ok_or(GaebError::NotFromTender)?;
    let company = store.company()?;
    if company.name.is_empty() {
        return Err(Error::CompanyMissing);
    }
    let bidder_texts = store.bidder_texts(id)?;
    let content = write::Content {
        tree: &tree,
        bidder_texts: &bidder_texts,
        company: &company,
        date: &store.offer(id, Lang::De)?.date,
        today: &store.today()?,
    };
    write::offer(&file, &content)
}

/// An LV of one's own as a tender in X83. As the format demands, it contains no prices.
pub fn tender_x83(store: &Store, id: BoqId) -> Result<Vec<u8>> {
    let tree = store.boq_tree(id)?;
    if tree.boq.tender.is_some() {
        return Err(GaebError::FromTender.into());
    }
    own::tender(&own::Content {
        project: &store.project(tree.boq.project_id)?,
        tree: &tree,
        company: &store.company()?,
        today: &store.today()?,
    })
}

impl Tender {
    /// The number of positions.
    pub fn positions(&self) -> usize {
        count(&self.entries)
    }
}

fn count(entries: &[TenderEntry]) -> usize {
    entries
        .iter()
        .map(|entry| match entry {
            TenderEntry::Note { .. } => 0,
            TenderEntry::Section(section) => count(&section.entries),
            TenderEntry::Item(_) => 1,
        })
        .sum()
}
