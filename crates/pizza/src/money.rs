//! Prices, kept as whole cents so they add up exactly.

use std::fmt;
use std::ops::Add;

use serde::de::{self, Deserializer, Visitor};
use serde::{Deserialize, Serialize, Serializer};

/// An amount of money in the store's currency, stored as cents.
///
/// Domino's sends prices both as JSON numbers (`19.99`) and as strings (`"6.99"`); both read
/// into the same value, rounded to the nearest cent.
///
/// ```
/// use pizza::Money;
///
/// let total = Money::from_cents(1999) + Money::from_cents(172);
/// assert_eq!(total.to_string(), "21.71");
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Money(i64);

impl Money {
    /// Zero.
    pub const ZERO: Self = Self(0);

    /// An amount from a number of cents.
    pub const fn from_cents(cents: i64) -> Self {
        Self(cents)
    }

    /// The amount in cents.
    pub const fn cents(self) -> i64 {
        self.0
    }

    /// The amount in dollars, as Domino's JSON expects it.
    #[expect(
        clippy::cast_precision_loss,
        reason = "order totals are far below 2^52 cents, so the conversion is exact"
    )]
    pub fn as_f64(self) -> f64 {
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

impl Serialize for Money {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_f64(self.as_f64())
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
    fn displays_two_decimals() {
        assert_eq!(Money::from_cents(5).to_string(), "0.05");
        assert_eq!(Money::from_cents(-250).to_string(), "-2.50");
    }
}
