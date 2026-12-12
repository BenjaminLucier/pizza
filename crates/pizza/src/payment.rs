//! Paying: cash at the door or a card. Card details are never logged or kept.

use std::fmt;

use serde_json::{Value, json};

use crate::order::digits;
use crate::{Error, Money};

/// How the order is paid for.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Payment {
    /// Cash to the driver, or at the counter for carryout.
    Cash,
    /// A credit or debit card, charged when the order is placed.
    Card(Card),
}

impl fmt::Debug for Payment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cash => f.write_str("Cash"),
            Self::Card(card) => f.debug_tuple("Card").field(card).finish(),
        }
    }
}

/// A payment card.
///
/// Its [`Debug`] output shows only the brand and last four digits, so it can't leak into logs,
/// and nothing in this crate stores it.
///
/// ```
/// use pizza::Card;
///
/// let card = Card::new("4111 1111 1111 1111", "12/30", "123", "94105")?;
/// assert_eq!(format!("{card:?}"), "Card(VISA ending 1111)");
/// # Ok::<(), pizza::Error>(())
/// ```
#[derive(Clone, PartialEq, Eq)]
pub struct Card {
    number: String,
    expiration: String,
    security_code: String,
    postal_code: String,
    brand: CardBrand,
    tip: Money,
}

impl Card {
    /// A card from its details. Spaces and dashes in the number are fine; the expiry can be
    /// `MM/YY`, `MMYY` or `MM/YYYY`.
    ///
    /// # Errors
    ///
    /// [`Error::Invalid`] when the number fails its checksum or isn't a brand Domino's takes, or
    /// the expiry or security code is malformed. Nothing is sent anywhere to check it.
    pub fn new(
        number: &str,
        expiration: &str,
        security_code: &str,
        postal_code: &str,
    ) -> crate::Result<Self> {
        let number = digits(number);
        if !luhn(&number) {
            return Err(Error::Invalid("that card number isn't valid".into()));
        }
        let brand = CardBrand::of(&number)
            .ok_or_else(|| Error::Invalid("Domino's doesn't take that kind of card".into()))?;
        let expiration = expiry(expiration)?;
        let security_code = digits(security_code);
        if !(3..=4).contains(&security_code.len()) {
            return Err(Error::Invalid(
                "the security code should be 3 or 4 digits".into(),
            ));
        }
        Ok(Self {
            number,
            expiration,
            security_code,
            postal_code: postal_code.trim().to_owned(),
            brand,
            tip: Money::ZERO,
        })
    }

    /// The same card, adding a tip to the charge.
    #[must_use]
    pub fn tip(mut self, tip: Money) -> Self {
        self.tip = tip;
        self
    }

    /// The card's brand.
    pub fn brand(&self) -> CardBrand {
        self.brand
    }

    /// The last four digits of the number.
    pub fn last_four(&self) -> &str {
        &self.number[self.number.len().saturating_sub(4)..]
    }

    /// The tip added to the charge.
    pub fn tip_amount(&self) -> Money {
        self.tip
    }
}

impl fmt::Debug for Card {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Card({} ending {})",
            self.brand.as_str(),
            self.last_four()
        )
    }
}

/// A card brand Domino's takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CardBrand {
    /// Visa.
    Visa,
    /// Mastercard.
    Mastercard,
    /// American Express.
    Amex,
    /// Discover.
    Discover,
}

impl CardBrand {
    fn of(number: &str) -> Option<Self> {
        let prefix = |n: usize| number.get(..n).and_then(|p| p.parse::<u32>().ok());
        match (number.len(), prefix(1), prefix(2), prefix(4), prefix(6)) {
            (13 | 16 | 19, Some(4), ..) => Some(Self::Visa),
            (16, _, Some(51..=55), ..) | (16, .., Some(222_100..=272_099)) => {
                Some(Self::Mastercard)
            }
            (15, _, Some(34 | 37), ..) => Some(Self::Amex),
            (16, _, Some(65), ..) | (16, _, _, Some(6011), _) => Some(Self::Discover),
            _ => None,
        }
    }

    /// The name Domino's uses for it.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Visa => "VISA",
            Self::Mastercard => "MASTERCARD",
            Self::Amex => "AMEX",
            Self::Discover => "DISCOVER",
        }
    }
}

impl Payment {
    pub(crate) fn to_json(&self, total: Money) -> Value {
        match self {
            Self::Cash => json!({ "Type": "Cash", "Amount": total.as_f64() }),
            Self::Card(card) => json!({
                "Type": "CreditCard",
                "Amount": total.as_f64(),
                "TipAmount": card.tip.as_f64(),
                "Number": card.number,
                "CardType": card.brand.as_str(),
                "Expiration": card.expiration,
                "SecurityCode": card.security_code,
                "PostalCode": card.postal_code,
            }),
        }
    }
}

fn luhn(number: &str) -> bool {
    if !(12..=19).contains(&number.len()) {
        return false;
    }
    let sum: u32 = number
        .bytes()
        .rev()
        .enumerate()
        .map(|(i, b)| {
            let d = u32::from(b - b'0');
            if i % 2 == 1 {
                let doubled = d * 2;
                if doubled > 9 { doubled - 9 } else { doubled }
            } else {
                d
            }
        })
        .sum();
    sum.is_multiple_of(10)
}

/// `MM/YY`, `MMYY`, `MM/YYYY` or `MMYYYY` as Domino's `MMYY`.
fn expiry(text: &str) -> crate::Result<String> {
    let bad = || Error::Invalid(format!("can't read the expiry {text:?}: write it as MM/YY"));
    let d = digits(text);
    let (month, year) = match d.len() {
        4 => (&d[..2], &d[2..]),
        6 => (&d[..2], &d[4..]),
        _ => return Err(bad()),
    };
    match month.parse::<u8>() {
        Ok(1..=12) => Ok(format!("{month}{year}")),
        _ => Err(bad()),
    }
}

#[cfg(test)]
mod tests {
    use super::{expiry, luhn};

    #[test]
    fn luhn_accepts_test_numbers_and_rejects_typos() {
        assert!(luhn("4111111111111111"));
        assert!(luhn("378282246310005"));
        assert!(!luhn("4111111111111112"));
        assert!(!luhn("4111"));
    }

    #[test]
    fn expiry_normalizes_to_mmyy() {
        assert_eq!(expiry("12/30").unwrap(), "1230");
        assert_eq!(expiry("12/2030").unwrap(), "1230");
        assert!(expiry("13/30").is_err());
        assert!(expiry("1230x7").is_err());
    }
}
