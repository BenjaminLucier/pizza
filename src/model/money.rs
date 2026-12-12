//! Prices, kept as whole cents so they add up exactly.

use std::fmt;
use std::ops::Add;
use std::str::FromStr;

use serde::de::{self, Deserializer, Visitor};
use serde::{Deserialize, Serialize, Serializer};

use crate::error::Error;

/// An amount of money in the order's currency, stored as cents.
///
/// It reads from JSON numbers (`19.99`) and strings (`"6.99"`, and `""` as zero), rounded to the
/// cent, since chains send both. It writes as a string (`"21.71"`), so `--json` output is exact.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct Money(i64);

impl Money {
    pub(crate) const ZERO: Self = Self(0);

    pub(crate) const fn from_cents(cents: i64) -> Self {
        Self(cents)
    }

    pub(crate) const fn cents(self) -> i64 {
        self.0
    }

    pub(crate) const fn abs(self) -> Self {
        Self(self.0.abs())
    }

    /// The amount in whole units, for APIs that take a JSON number.
    #[expect(
        clippy::cast_precision_loss,
        reason = "order totals are far below 2^52 cents, so the conversion is exact"
    )]
    pub(crate) fn as_f64(self) -> f64 {
        self.0 as f64 / 100.0
    }

    fn from_f64(value: f64) -> Option<Self> {
        if !value.is_finite() || value.abs() > 1e12 {
            return None;
        }
        #[expect(
            clippy::cast_possible_truncation,
            reason = "the value is finite and bounded above, so it fits in i64"
        )]
        Some(Self((value * 100.0).round() as i64))
    }
}

impl Add for Money {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self(self.0 + other.0)
    }
}

impl fmt::Display for Money {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.0 < 0 { "-" } else { "" };
        let cents = self.0.unsigned_abs();
        write!(f, "{sign}{}.{:02}", cents / 100, cents % 100)
    }
}

impl FromStr for Money {
    type Err = Error;

    /// Reads `5`, `4.5` or `4.50`.
    fn from_str(s: &str) -> Result<Self, Error> {
        let bad = || Error::Invalid(format!("{s:?} isn't an amount: write it like 5 or 4.50"));
        let (whole, fraction) = s.trim().split_once('.').unwrap_or((s.trim(), ""));
        if whole.is_empty() && fraction.is_empty() || fraction.len() > 2 {
            return Err(bad());
        }
        let whole: i64 = if whole.is_empty() {
            0
        } else {
            whole.parse().map_err(|_| bad())?
        };
        let cents: i64 = match fraction.len() {
            0 => 0,
            1 => fraction.parse::<i64>().map_err(|_| bad())? * 10,
            _ => fraction.parse().map_err(|_| bad())?,
        };
        if whole < 0 || !fraction.chars().all(|c| c.is_ascii_digit()) {
            return Err(bad());
        }
        whole
            .checked_mul(100)
            .and_then(|w| w.checked_add(cents))
            .map(Self)
            .ok_or_else(bad)
    }
}

impl Serialize for Money {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Money {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct MoneyVisitor;

        impl Visitor<'_> for MoneyVisitor {
            type Value = Money;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a price as a number or a string")
            }

            fn visit_f64<E: de::Error>(self, value: f64) -> Result<Money, E> {
                Money::from_f64(value).ok_or_else(|| E::custom("price out of range"))
            }

            fn visit_i64<E: de::Error>(self, value: i64) -> Result<Money, E> {
                value
                    .checked_mul(100)
                    .map(Money)
                    .ok_or_else(|| E::custom("price out of range"))
            }

            fn visit_u64<E: de::Error>(self, value: u64) -> Result<Money, E> {
                i64::try_from(value)
                    .map_err(|_| E::custom("price out of range"))
                    .and_then(|v| self.visit_i64(v))
            }

            fn visit_str<E: de::Error>(self, value: &str) -> Result<Money, E> {
                let trimmed = value.trim();
                if trimmed.is_empty() {
                    return Ok(Money::ZERO);
                }
                let parsed: f64 = trimmed
                    .parse()
                    .map_err(|_| E::custom(format!("not a price: {value:?}")))?;
                self.visit_f64(parsed)
            }
        }

        deserializer.deserialize_any(MoneyVisitor)
    }
}

#[cfg(test)]
mod tests {
    use super::Money;

    #[test]
    fn reads_numbers_and_strings_to_the_cent() {
        let values: Vec<Money> = serde_json::from_str(r#"[19.99, "6.99", 4, "", 0.1]"#).unwrap();
        let cents: Vec<i64> = values.into_iter().map(Money::cents).collect();
        assert_eq!(cents, [1999, 699, 400, 0, 10]);
    }

    #[test]
    fn displays_and_serializes_two_decimals() {
        assert_eq!(Money::from_cents(5).to_string(), "0.05");
        assert_eq!(Money::from_cents(-250).to_string(), "-2.50");
        assert_eq!(
            serde_json::to_string(&Money::from_cents(2171)).unwrap(),
            r#""21.71""#
        );
    }

    #[test]
    fn parses_typed_amounts_exactly() {
        for (text, cents) in [
            ("5", 500),
            ("4.5", 450),
            ("4.50", 450),
            (".25", 25),
            ("0", 0),
        ] {
            assert_eq!(text.parse::<Money>().unwrap().cents(), cents, "{text}");
        }
        for bad in ["", ".", "-1", "1.234", "abc", "1.x"] {
            assert!(bad.parse::<Money>().is_err(), "{bad}");
        }
    }
}
