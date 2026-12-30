//! Ordnungszahlen (OZ): the numbers of titles and positions.

use crate::error::{Error, Field, Problem, Result};

/// GAEB: five hierarchy levels and 14 characters in all.
pub const MAX_LEVELS: usize = 5;
pub const MAX_OZ_LENGTH: usize = 14;

/// Titles count 01, 02, …; positions 0010, 0020, … so that one fits in between later.
pub const SECTION_STEP: u64 = 1;
pub const ITEM_STEP: u64 = 10;

/// Checks a typed number and pads digits with zeros, so that text order is number order.
pub fn normalize(input: &str, digits: usize) -> Result<String> {
    let number = input.trim();
    if number.is_empty() {
        return Err(Error::Invalid(Field::Number, Problem::Empty));
    }
    let valid = number.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    let meaningful = number.bytes().any(|b| b != b'0' && b != b'_');
    if !valid || !meaningful {
        return Err(Error::Invalid(Field::Number, Problem::BadNumber));
    }
    if number.len() > digits {
        return Err(Error::Invalid(Field::Number, Problem::TooLong(digits)));
    }
    if number.bytes().all(|b| b.is_ascii_digit()) { Ok(format!("{number:0>digits$}")) } else { Ok(number.to_owned()) }
}

/// The next free multiple of `step` after the largest number in use.
pub fn next<'a>(existing: impl Iterator<Item = &'a str>, step: u64, digits: usize) -> Result<String> {
    let largest = existing.filter_map(|n| n.parse::<u64>().ok()).max().unwrap_or(0);
    let number = format!("{:0>digits$}", (largest / step + 1) * step);
    if number.len() > digits { Err(Error::NumbersExhausted) } else { Ok(number) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pads_and_checks() {
        assert_eq!(normalize(" 1 ", 2).unwrap(), "01");
        assert_eq!(normalize("A1", 4).unwrap(), "A1");
        for bad in ["", "00", "__", "1.2", "Ä1", "1 2", "123"] {
            assert!(normalize(bad, 2).is_err(), "{bad:?} was accepted");
        }
    }

    #[test]
    fn counts_on_from_the_largest() {
        assert_eq!(next([].into_iter(), ITEM_STEP, 4).unwrap(), "0010");
        assert_eq!(next(["0010", "0015", "A9"].into_iter(), ITEM_STEP, 4).unwrap(), "0020");
        assert_eq!(next(["09"].into_iter(), SECTION_STEP, 2).unwrap(), "10");
        assert!(matches!(next(["99"].into_iter(), SECTION_STEP, 2), Err(Error::NumbersExhausted)));
    }
}
