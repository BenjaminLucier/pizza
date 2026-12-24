//! Paying: cash at the door or a card. Card details are never logged or kept.

use std::fmt;

use jiff::civil::Date;

use crate::error::Error;
use crate::model::{Money, digits};

/// How the order is paid for.
#[derive(Clone, PartialEq, Eq)]
pub(crate) enum Payment {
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

/// A payment card, checked when it's made (the number's checksum and brand, the expiry, the
/// security code's length).
///
/// Its [`Debug`] output shows only the brand and last four digits, so it can't leak into logs or
/// errors, and nothing keeps it beyond the order it pays for.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Card {
    number: String,
    expiration: String,
    security_code: String,
    postal_code: String,
    brand: CardBrand,
    tip: Money,
}

impl Card {
    /// A card from its details. Spaces and dashes in the number are fine; the expiry can be
    /// `MM/YY`, `MMYY` or `MM/YYYY`, and the card is good through the last day of that month.
    /// Nothing is sent anywhere to check it.
    pub(crate) fn new(
        number: &str,
        expiration: &str,
        security_code: &str,
        postal_code: &str,
        today: Date,
    ) -> Result<Self, Error> {
        let number = digits(number);
        if !luhn(&number) {
            return Err(Error::Invalid("that card number isn't valid".into()));
        }
        let brand = CardBrand::of(&number)
            .ok_or_else(|| Error::Invalid("pizza doesn't know that kind of card".into()))?;
        let expiration = expiry(expiration, today)?;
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
    pub(crate) fn with_tip(mut self, tip: Money) -> Self {
        self.tip = tip;
        self
    }

    pub(crate) fn brand(&self) -> CardBrand {
        self.brand
    }

    pub(crate) fn last_four(&self) -> &str {
        &self.number[self.number.len().saturating_sub(4)..]
    }

    /// The tip added to the charge.
    pub(crate) fn tip(&self) -> Money {
        self.tip
    }

    /// The full number, digits only. Only a chain's place-order request may use it.
    pub(crate) fn number(&self) -> &str {
        &self.number
    }

    /// The expiry as `MMYY`.
    pub(crate) fn expiration(&self) -> &str {
        &self.expiration
    }

    pub(crate) fn security_code(&self) -> &str {
        &self.security_code
    }

    pub(crate) fn postal_code(&self) -> &str {
        &self.postal_code
    }
}

impl Payment {
    /// What's charged, or paid in cash, for an order of this total: the tip is added for a card.
    pub(crate) fn total(&self, order_total: Money) -> Money {
        match self {
            Self::Cash => order_total,
            Self::Card(card) => order_total + card.tip,
        }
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

/// A card brand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum CardBrand {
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

    /// Its name in capitals, as receipts (and Domino's) write it.
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Visa => "VISA",
            Self::Mastercard => "MASTERCARD",
            Self::Amex => "AMEX",
            Self::Discover => "DISCOVER",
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

/// `MM/YY`, `MMYY`, `MM/YYYY` or `MMYYYY` as `MMYY`.
fn expiry(text: &str, today: Date) -> Result<String, Error> {
    let bad = || Error::Invalid("can't read that expiry: write it as MM/YY".into());
    let d = digits(text);
    let (month, year) = match d.len() {
        4 => (&d[..2], format!("20{}", &d[2..])),
        6 => (&d[..2], d[2..].to_owned()),
        _ => return Err(bad()),
    };
    let first_day = Date::new(
        year.parse().map_err(|_| bad())?,
        month.parse().map_err(|_| bad())?,
        1,
    )
    .map_err(|_| bad())?;
    if first_day.last_of_month() < today {
        return Err(Error::Invalid("that card has expired".into()));
    }
    Ok(format!("{month}{}", &year[2..]))
}

#[cfg(test)]
mod tests {
    use jiff::civil::{Date, date};

    use super::{Card, CardBrand, Money, Payment, expiry, luhn};

    const TODAY: Date = date(2026, 12, 23);

    #[test]
    fn luhn_accepts_test_numbers_and_rejects_typos() {
        assert!(luhn("4111111111111111"));
        assert!(luhn("378282246310005"));
        assert!(!luhn("4111111111111112"));
        assert!(!luhn("4111"));
    }

    #[test]
    fn expiry_normalizes_to_mmyy() {
        assert_eq!(expiry("12/30", TODAY).unwrap(), "1230");
        assert_eq!(expiry("12/2030", TODAY).unwrap(), "1230");
        assert!(expiry("13/30", TODAY).is_err());
        assert!(expiry("1230x7", TODAY).is_err());
    }

    #[test]
    fn a_card_is_good_through_the_last_day_of_its_month() {
        let last_day = date(2028, 2, 29);
        for good in ["02/28", "0228", "02/2028", "03/28", "01/29"] {
            assert!(expiry(good, last_day).is_ok(), "{good}");
        }
        for expired in ["02/28", "0228", "02/2028", "12/27", "12/1930"] {
            let error = expiry(expired, last_day.tomorrow().unwrap()).unwrap_err();
            assert_eq!(error.to_string(), "that card has expired", "{expired}");
        }
    }

    #[test]
    fn a_card_number_typed_as_the_expiry_stays_out_of_the_error() {
        let number = "4111111111111111";
        let error = Card::new(number, number, "123", "94105", TODAY).unwrap_err();
        assert!(!error.to_string().contains("4111"), "{error}");
        assert!(!format!("{error:?}").contains("4111"), "{error:?}");
    }

    #[test]
    fn cards_know_their_brand_and_hide_their_number() {
        let cases = [
            ("4111111111111111", CardBrand::Visa),
            ("5555555555554444", CardBrand::Mastercard),
            ("2223003122003222", CardBrand::Mastercard),
            ("378282246310005", CardBrand::Amex),
            ("6011111111111117", CardBrand::Discover),
        ];
        for (number, brand) in cases {
            let card = Card::new(number, "01/31", "1234", "94105", TODAY).unwrap();
            assert_eq!(card.brand(), brand, "{number}");
            let debug = format!("{:?}", Payment::Card(card));
            assert!(
                !debug.contains(&number[..8]),
                "Debug leaks the number: {debug}"
            );
            assert!(
                debug.contains(&format!("ending {}", &number[number.len() - 4..])),
                "{debug}"
            );
        }
    }

    #[test]
    fn bad_cards_are_refused_before_anything_is_sent() {
        assert!(
            Card::new("4111111111111112", "01/31", "123", "94105", TODAY).is_err(),
            "checksum"
        );
        assert!(
            Card::new("4111111111111111", "13/31", "123", "94105", TODAY).is_err(),
            "month"
        );
        assert!(
            Card::new("4111111111111111", "01/31", "12", "94105", TODAY).is_err(),
            "cvv"
        );
        assert!(
            Card::new("3530111333300000", "01/31", "123", "94105", TODAY).is_err(),
            "JCB"
        );
    }

    #[test]
    fn a_card_tip_is_added_to_the_charge() {
        let card = Card::new("4111 1111 1111 1111", "12/30", "123", "94105", TODAY).unwrap();
        let card = card.with_tip(Money::from_cents(500));
        assert_eq!(
            Payment::Card(card).total(Money::from_cents(2171)),
            Money::from_cents(2671)
        );
        assert_eq!(
            Payment::Cash.total(Money::from_cents(2171)),
            Money::from_cents(2171)
        );
    }
}
