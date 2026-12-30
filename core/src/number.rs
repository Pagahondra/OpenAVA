//! Quantities, unit prices and amounts as scaled integers.
//!
//! Two notations: `parse`/`Display` use a plain decimal point (assistants, files),
//! `parse_de`/`to_de` use the German one (`1.234,50`). They are never guessed from
//! each other, because `1.234` means different things in both.

use std::fmt;

use rusqlite::types::{Assign, FromSql, FromSqlResult, ToSql, ValueRef};

use crate::error::{Error, Field, Problem, Result};
use crate::i18n::Lang;

macro_rules! scaled {
    ($(#[$doc:meta])* $name:ident, decimals $decimals:literal, at_least $min:literal, german $de:literal) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
        pub struct $name(i64);

        impl $name {
            pub const ZERO: Self = Self(0);

            /// The value in the smallest unit.
            pub const fn raw(self) -> i64 {
                self.0
            }

            /// German notation with thousands separators.
            pub fn to_de(self) -> String {
                format_scaled(self.0, $decimals, $de, ',', Some('.'))
            }

            /// The notation a person expects in this language.
            pub fn format(self, lang: Lang) -> String {
                match lang {
                    Lang::De => self.to_de(),
                    Lang::En => self.to_string(),
                }
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&format_scaled(self.0, $decimals, $min, '.', None))
            }
        }

        impl ToSql for $name {
            fn to_sql(&self, target: Assign<'_>) -> rusqlite::Result<()> {
                self.0.to_sql(target)
            }
        }

        impl FromSql for $name {
            fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
                i64::column_result(value).map(Self)
            }
        }
    };
}

scaled!(
    /// Menge, in thousandths.
    Quantity, decimals 3, at_least 0, german 3
);
scaled!(
    /// Einheitspreis (EP), in thousandths of a euro.
    UnitPrice, decimals 3, at_least 2, german 2
);
scaled!(
    /// An amount in cents: Gesamtpreis (GP), sums, VAT.
    Money, decimals 2, at_least 2, german 2
);

scaled!(
    /// The percentage of a Zuschlagsposition, in millionths of a percent.
    Percent, decimals 6, at_least 0, german 2
);

/// GAEB: 11 digits, 3 of them decimals.
const MAX_QUANTITY: i64 = 99_999_999_999;
/// GAEB: 13 digits, 3 of them decimals.
const MAX_UNIT_PRICE: i64 = 9_999_999_999_999;
/// GAEB: 13 digits, 2 of them decimals.
const MAX_TOTAL: i64 = 9_999_999_999_999;
/// GAEB: 9 digits, 6 of them decimals.
const MAX_PERCENT: i64 = 999_999_999;

impl Quantity {
    pub fn from_milli(milli: i64) -> Result<Self> {
        if (0..=MAX_QUANTITY).contains(&milli) {
            Ok(Self(milli))
        } else {
            Err(Error::Invalid(Field::Quantity, Problem::OutOfRange))
        }
    }

    pub fn parse(text: &str) -> Result<Self> {
        Self::from_milli(parse_scaled(text, 3, '.', None).map_err(|p| Error::Invalid(Field::Quantity, p))?)
    }

    pub fn parse_de(text: &str) -> Result<Self> {
        Self::from_milli(parse_scaled(text, 3, ',', Some('.')).map_err(|p| Error::Invalid(Field::Quantity, p))?)
    }

    /// Reads what [`Self::format`] writes.
    pub fn parse_in(text: &str, lang: Lang) -> Result<Self> {
        match lang {
            Lang::De => Self::parse_de(text),
            Lang::En => Self::parse(text),
        }
    }
}

impl UnitPrice {
    /// Negative prices are allowed, for credits.
    pub fn from_milli(milli: i64) -> Result<Self> {
        if (-MAX_UNIT_PRICE..=MAX_UNIT_PRICE).contains(&milli) {
            Ok(Self(milli))
        } else {
            Err(Error::Invalid(Field::UnitPrice, Problem::OutOfRange))
        }
    }

    pub fn parse(text: &str) -> Result<Self> {
        Self::from_milli(parse_scaled(text, 3, '.', None).map_err(|p| Error::Invalid(Field::UnitPrice, p))?)
    }

    pub fn parse_de(text: &str) -> Result<Self> {
        Self::from_milli(parse_scaled(text, 3, ',', Some('.')).map_err(|p| Error::Invalid(Field::UnitPrice, p))?)
    }

    /// Reads what [`Self::format`] writes.
    pub fn parse_in(text: &str, lang: Lang) -> Result<Self> {
        match lang {
            Lang::De => Self::parse_de(text),
            Lang::En => Self::parse(text),
        }
    }
}

impl Percent {
    /// Negative ones are allowed, for a deduction.
    pub fn from_millionths(millionths: i64) -> Result<Self> {
        if (-MAX_PERCENT..=MAX_PERCENT).contains(&millionths) {
            Ok(Self(millionths))
        } else {
            Err(Error::Invalid(Field::Surcharge, Problem::OutOfRange))
        }
    }

    /// Reads what [`Self::format`] writes, with or without the sign.
    pub fn parse_in(text: &str, lang: Lang) -> Result<Self> {
        let text = text.trim().trim_end_matches('%');
        let point = if lang == Lang::De { ',' } else { '.' };
        Self::from_millionths(parse_scaled(text, 6, point, None).map_err(|p| Error::Invalid(Field::Surcharge, p))?)
    }
}

impl Money {
    pub const fn from_cents(cents: i64) -> Self {
        Self(cents)
    }

    /// GP = quantity × EP, rounded half away from zero to whole cents.
    pub fn total(quantity: Quantity, price: UnitPrice) -> Result<Self> {
        let cents = divide_rounded(i128::from(quantity.0) * i128::from(price.0), 10_000);
        match i64::try_from(cents) {
            Ok(cents) if cents.abs() <= MAX_TOTAL => Ok(Self(cents)),
            _ => Err(Error::TotalTooLarge),
        }
    }

    /// The share of `basis_points` hundredths of a percent, rounded like a GP.
    pub fn percentage(self, basis_points: u32) -> Self {
        let cents = divide_rounded(i128::from(self.0) * i128::from(basis_points), 10_000);
        Self(i64::try_from(cents).unwrap_or(i64::MAX))
    }

    /// What a surcharge on this amount comes to, rounded like a GP.
    pub fn surcharge(self, percent: Percent) -> Self {
        let cents = divide_rounded(i128::from(self.0) * i128::from(percent.0), 100_000_000);
        Self(i64::try_from(cents).unwrap_or(if cents < 0 { i64::MIN } else { i64::MAX }))
    }

    pub const fn plus(self, other: Self) -> Self {
        Self(self.0.saturating_add(other.0))
    }
}

/// Hundredths of a percent as typed by a person: `19` or `7,5`, with or without the sign.
pub fn parse_percent(text: &str, lang: Lang) -> Result<u32> {
    let text = text.trim().trim_end_matches('%');
    let point = if lang == Lang::De { ',' } else { '.' };
    let basis_points = parse_scaled(text, 2, point, None).map_err(|p| Error::Invalid(Field::Vat, p))?;
    u32::try_from(basis_points).map_err(|_| Error::Invalid(Field::Vat, Problem::OutOfRange))
}

pub fn format_percent(basis_points: u32, lang: Lang) -> String {
    let point = if lang == Lang::De { ',' } else { '.' };
    format_scaled(basis_points.into(), 2, 0, point, None)
}

/// Divides and rounds half away from zero, as invoices do.
fn divide_rounded(value: i128, divisor: i128) -> i128 {
    let half = divisor / 2;
    if value < 0 { (value - half) / divisor } else { (value + half) / divisor }
}

fn parse_scaled(text: &str, decimals: u32, point: char, group: Option<char>) -> Result<i64, Problem> {
    let text = text.trim();
    let (negative, digits) = match text.strip_prefix(['-', '\u{2212}']) {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let (whole, fraction) = digits.split_once(point).unwrap_or((digits, ""));
    if whole.is_empty() && fraction.is_empty() {
        return Err(Problem::NotANumber);
    }

    let whole = match group {
        Some(group) if whole.contains(group) => {
            let mut parts = whole.split(group);
            let first_ok = parts.next().is_some_and(|p| (1..=3).contains(&p.len()));
            if !first_ok || !parts.all(|p| p.len() == 3) {
                return Err(Problem::NotANumber);
            }
            whole.replace(group, "")
        }
        _ => whole.to_owned(),
    };
    if !whole.bytes().chain(fraction.bytes()).all(|b| b.is_ascii_digit()) {
        return Err(Problem::NotANumber);
    }

    let fraction = fraction.trim_end_matches('0');
    let width = decimals as usize;
    if fraction.len() > width {
        return Err(Problem::TooManyDecimals(decimals));
    }
    let value: i64 = format!("0{whole}{fraction:0<width$}").parse().map_err(|_| Problem::OutOfRange)?;
    Ok(if negative { -value } else { value })
}

fn format_scaled(value: i64, decimals: usize, min_decimals: usize, point: char, group: Option<char>) -> String {
    let digits = format!("{:0>1$}", value.unsigned_abs(), decimals + 1);
    let (whole, fraction) = digits.split_at(digits.len() - decimals);

    let mut out = String::new();
    if value < 0 {
        out.push('-');
    }
    for (i, digit) in whole.chars().enumerate() {
        if let Some(group) = group
            && i > 0
            && (whole.len() - i).is_multiple_of(3)
        {
            out.push(group);
        }
        out.push(digit);
    }
    let significant = fraction.trim_end_matches('0').len().max(min_decimals);
    if significant > 0 {
        out.push(point);
        out.push_str(&fraction[..significant]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn price(text: &str) -> i64 {
        UnitPrice::parse_de(text).unwrap().raw()
    }

    #[test]
    fn percent() {
        assert_eq!(parse_percent("19", Lang::De).unwrap(), 1_900);
        assert_eq!(parse_percent(" 7,5 %", Lang::De).unwrap(), 750);
        assert_eq!(parse_percent("7.5", Lang::En).unwrap(), 750);
        for bad in ["", "-1", "7.5", "7,555", "x"] {
            assert!(parse_percent(bad, Lang::De).is_err(), "{bad:?} was accepted");
        }
        assert_eq!(format_percent(1_900, Lang::De), "19");
        assert_eq!(format_percent(750, Lang::De), "7,5");
    }

    /// What the interface shows in a field, it must also accept there.
    #[test]
    fn every_language_reads_what_it_writes() {
        for lang in [Lang::De, Lang::En] {
            for milli in [0, 5, 1_000, 1_234_500, 99_999_999_999] {
                let (quantity, price) = (Quantity(milli), UnitPrice(milli));
                assert_eq!(Quantity::parse_in(&quantity.format(lang), lang).unwrap(), quantity);
                assert_eq!(UnitPrice::parse_in(&price.format(lang), lang).unwrap(), price);
            }
        }
    }

    #[test]
    fn german_notation() {
        assert_eq!(price("1.234,50"), 1_234_500);
        assert_eq!(price("1234,5"), 1_234_500);
        assert_eq!(price("1.234"), 1_234_000);
        assert_eq!(price(",5"), 500);
        assert_eq!(price(" -12,005 "), -12_005);
        assert_eq!(price("12,5000"), 12_500, "zeros beyond the last decimal are harmless");
        assert_eq!(price("0"), 0);
    }

    #[test]
    fn plain_notation_reads_the_point_as_decimal() {
        assert_eq!(UnitPrice::parse("1.234").unwrap().raw(), 1_234);
        assert_eq!(UnitPrice::parse("1234.5").unwrap().raw(), 1_234_500);
        assert!(UnitPrice::parse("1,5").is_err());
    }

    #[test]
    fn refuses_what_is_not_clearly_a_number() {
        for text in ["", " ", "-", ",", "1.5", "1.23,4", "12.34.567", "1,2,3", "1e5", "NaN", "٣", "1 000", "--1", "+-1"]
        {
            assert!(UnitPrice::parse_de(text).is_err(), "{text:?} was accepted");
        }
        assert!(matches!(Quantity::parse("1.0005"), Err(Error::Invalid(_, Problem::TooManyDecimals(3)))));
        assert!(Quantity::parse("-1").is_err());
        assert!(Quantity::parse("99999999.999").is_ok());
        assert!(Quantity::parse("100000000").is_err());
        assert!(UnitPrice::parse(&"9".repeat(200)).is_err());
    }

    #[test]
    fn formats_both_ways() {
        let quantity = Quantity::parse("1234567.5").unwrap();
        assert_eq!(quantity.to_string(), "1234567.5");
        assert_eq!(quantity.to_de(), "1.234.567,500");
        assert_eq!(UnitPrice::parse("0.005").unwrap().to_de(), "0,005");
        assert_eq!(UnitPrice::parse("3.5").unwrap().to_de(), "3,50");
        assert_eq!(Money::from_cents(-123_456).to_de(), "-1.234,56");
        assert_eq!(Money::from_cents(5).to_string(), "0.05");
        assert_eq!(Quantity::ZERO.to_string(), "0");
    }

    #[test]
    fn what_is_shown_can_be_read_again() {
        for milli in [0, 1, 10, 999, 1_000, 12_345, 999_999, 1_000_000, 123_456_789] {
            let value = UnitPrice::from_milli(milli).unwrap();
            assert_eq!(UnitPrice::parse(&value.to_string()).unwrap(), value);
            assert_eq!(UnitPrice::parse_de(&value.to_de()).unwrap(), value);
        }
    }

    #[test]
    fn totals_round_half_away_from_zero() {
        let gp =
            |q: &str, p: &str| Money::total(Quantity::parse(q).unwrap(), UnitPrice::parse(p).unwrap()).unwrap().raw();
        assert_eq!(gp("3", "33.33"), 9_999);
        assert_eq!(gp("0.5", "0.01"), 1, "0.005 rounds up");
        assert_eq!(gp("0.5", "-0.01"), -1);
        assert_eq!(gp("0.499", "0.01"), 0);
        assert_eq!(gp("2.675", "1"), 268, "binary floating point would give 2.67");
    }

    #[test]
    fn oversized_totals_are_an_error() {
        let q = Quantity::parse("99999999").unwrap();
        assert!(matches!(Money::total(q, UnitPrice::parse("9999999999").unwrap()), Err(Error::TotalTooLarge)));
    }

    #[test]
    fn surcharges() {
        let on = |cents, percent: &str| {
            Money::from_cents(cents).surcharge(Percent::parse_in(percent, Lang::De).unwrap()).raw()
        };
        assert_eq!(on(10_000_000, "2"), 200_000, "the example of the GAEB documentation: 2 % of 100.000,00");
        assert_eq!(on(10_050, " 2,5 %"), 251, "2,5125 rounds down");
        assert_eq!(on(100, "0,5"), 1, "0,005 rounds up");
        assert_eq!(on(100, "-0,5"), -1);
        assert_eq!(on(i64::MAX, "999,999999"), i64::MAX);
        assert_eq!(Percent::parse_in("3.333333", Lang::En).unwrap().to_de(), "3,333333");
        assert_eq!(Percent::parse_in("3", Lang::De).unwrap().to_de(), "3,00");
        for bad in ["", "%", "1000", "1,1234567", "1.5", "viel"] {
            assert!(Percent::parse_in(bad, Lang::De).is_err(), "{bad:?} was accepted");
        }
    }

    #[test]
    fn vat() {
        assert_eq!(Money::from_cents(10_050).percentage(1_900).raw(), 1_910);
        assert_eq!(Money::from_cents(10_050).percentage(0).raw(), 0);
    }
}
