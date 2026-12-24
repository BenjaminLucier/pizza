//! An order: what's in it, who it's for, how it gets to them, and what it costs.

use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

use serde::Serialize;

use crate::error::Error;
use crate::model::{Address, Money, ServiceMethod};

/// Who the order is for. Chains need a name and phone number to place an order, and send the
/// receipt to the email address.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub(crate) struct Customer {
    pub(crate) first_name: String,
    pub(crate) last_name: String,
    pub(crate) email: String,
    /// Digits only.
    pub(crate) phone: String,
}

impl Customer {
    /// A customer from a full name ("Ada Lovelace"), email and phone. Non-digits are dropped
    /// from the phone number.
    pub(crate) fn new(name: &str, email: &str, phone: &str) -> Self {
        let name = name.trim();
        let (first, last) = name.split_once(' ').unwrap_or((name, ""));
        Self {
            first_name: first.to_owned(),
            last_name: last.trim().to_owned(),
            email: email.trim().to_owned(),
            phone: digits(phone),
        }
    }

    /// What's missing before an order can be placed.
    pub(crate) fn missing(&self) -> Vec<&'static str> {
        [
            (&self.first_name, "first name"),
            (&self.last_name, "last name"),
            (&self.email, "email"),
            (&self.phone, "phone"),
        ]
        .into_iter()
        .filter(|(value, _)| value.trim().is_empty())
        .map(|(_, name)| name)
        .collect()
    }
}

/// How much of a topping.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Amount {
    /// None at all: takes off a topping the item comes with, such as the sauce.
    None,
    Light,
    #[default]
    Normal,
    Extra,
    Double,
}

impl FromStr for Amount {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Error> {
        match s.to_ascii_lowercase().as_str() {
            "none" | "no" | "0" => Ok(Self::None),
            "light" | "0.5" => Ok(Self::Light),
            "normal" | "1" => Ok(Self::Normal),
            "extra" | "1.5" => Ok(Self::Extra),
            "double" | "2" => Ok(Self::Double),
            other => Err(Error::Invalid(format!(
                "unknown amount {other:?}: use none, light, normal, extra or double"
            ))),
        }
    }
}

/// Which part of a pizza a topping covers.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Portion {
    #[default]
    Whole,
    Left,
    Right,
}

impl FromStr for Portion {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Error> {
        match s.to_ascii_lowercase().as_str() {
            "whole" | "all" => Ok(Self::Whole),
            "left" => Ok(Self::Left),
            "right" => Ok(Self::Right),
            other => Err(Error::Invalid(format!(
                "unknown portion {other:?}: use whole, left or right"
            ))),
        }
    }
}

/// One line of an order: a menu item's code, how many, and any topping changes.
///
/// An item comes with its default toppings (sauce and cheese, for a pizza); these add to them or
/// change them. It is written `CODE[*QTY][,TOPPING[=AMOUNT][@PORTION]]...`, such as
/// `14SCREEN*2,P=extra,M@left`. Codes are the chain's own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Item {
    pub(crate) code: String,
    pub(crate) quantity: u32,
    /// Topping changes, by topping code.
    pub(crate) toppings: BTreeMap<String, (Amount, Portion)>,
}

impl fmt::Display for Item {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.code)?;
        if self.quantity != 1 {
            write!(f, "*{}", self.quantity)?;
        }
        for (code, (amount, portion)) in &self.toppings {
            write!(f, ",{code}")?;
            if *amount != Amount::Normal {
                write!(f, "={}", format!("{amount:?}").to_lowercase())?;
            }
            if *portion != Portion::Whole {
                write!(f, "@{}", format!("{portion:?}").to_lowercase())?;
            }
        }
        Ok(())
    }
}

impl FromStr for Item {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Error> {
        let mut parts = s.split(',').map(str::trim);
        let head = parts.next().unwrap_or_default();
        let (code, quantity) = match head.split_once('*') {
            Some((code, qty)) => {
                let quantity: u32 = qty
                    .parse()
                    .map_err(|_| Error::Invalid(format!("bad quantity in {s:?}")))?;
                (code, quantity)
            }
            None => (head, 1),
        };
        if code.is_empty() {
            return Err(Error::Invalid(format!("no item code in {s:?}")));
        }
        if quantity == 0 {
            return Err(Error::Invalid(format!("quantity can't be zero in {s:?}")));
        }
        let mut toppings = BTreeMap::new();
        for part in parts.filter(|p| !p.is_empty()) {
            let (rest, portion) = match part.split_once('@') {
                Some((rest, portion)) => (rest, portion.parse()?),
                None => (part, Portion::Whole),
            };
            let (topping, amount) = match rest.split_once('=') {
                Some((topping, amount)) => (topping, amount.parse()?),
                None => (rest, Amount::Normal),
            };
            if topping.is_empty() {
                return Err(Error::Invalid(format!("a topping in {s:?} has no code")));
            }
            let choice = (amount, portion);
            if toppings
                .insert(topping.to_owned(), choice)
                .is_some_and(|earlier| earlier != choice)
            {
                return Err(Error::Invalid(format!(
                    "{s:?} has topping {topping} twice: give it once, with one amount and portion"
                )));
            }
        }
        Ok(Self {
            code: code.to_owned(),
            quantity,
            toppings,
        })
    }
}

/// An order being put together.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub(crate) struct Order {
    /// The chain's ID of the store it's ordered from.
    pub(crate) store_id: String,
    pub(crate) service_method: ServiceMethod,
    /// Where it's delivered. Carryout orders may leave it empty.
    pub(crate) address: Address,
    pub(crate) customer: Customer,
    pub(crate) items: Vec<Item>,
    /// Coupon codes.
    pub(crate) coupons: Vec<String>,
    /// Notes for the driver.
    pub(crate) instructions: String,
    /// When it's wanted, in the store's local time. `None` means as soon as possible.
    pub(crate) at: Option<jiff::civil::DateTime>,
}

impl Order {
    /// Checks what can be checked before asking the chain.
    pub(crate) fn check(&self) -> Result<(), Error> {
        if self.store_id.trim().is_empty() {
            return Err(Error::Invalid("the order has no store".into()));
        }
        if self.items.is_empty() {
            return Err(Error::Invalid("the order has no items".into()));
        }
        if self.service_method == ServiceMethod::Delivery && self.address.street.trim().is_empty() {
            return Err(Error::Invalid("delivery needs a street address".into()));
        }
        Ok(())
    }
}

/// What a priced order costs.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub(crate) struct Receipt {
    pub(crate) lines: Vec<ReceiptLine>,
    /// Discounts from coupons, as a positive amount.
    pub(crate) discount: Money,
    pub(crate) delivery_fee: Money,
    pub(crate) surcharge: Money,
    pub(crate) tax: Money,
    /// What the customer pays, before any tip.
    pub(crate) total: Money,
    /// The ISO 4217 currency code.
    pub(crate) currency: &'static str,
    /// How long the store expects it to take, such as `20-30`.
    pub(crate) estimated_wait_minutes: Option<String>,
    /// Whether each coupon applied.
    pub(crate) coupons: Vec<CouponOutcome>,
    /// Anything else the chain said about the order.
    pub(crate) notes: Vec<String>,
}

/// Whether a coupon applied to the order. One that didn't usually needs items the order lacks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct CouponOutcome {
    pub(crate) code: String,
    pub(crate) applied: bool,
}

/// One line of a receipt.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub(crate) struct ReceiptLine {
    pub(crate) code: String,
    pub(crate) name: String,
    pub(crate) quantity: u32,
    pub(crate) amount: Money,
    /// What the chain will make, in its own words, such as "Pepperoni, Robust Inspired Tomato
    /// Sauce, Cheese": the toppings it comes with included.
    pub(crate) description: Option<String>,
}

/// What the chain said when the order was placed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Placed {
    /// The order's ID at the store.
    pub(crate) order_id: String,
    /// What was charged, or is to be paid in cash, tip included.
    pub(crate) total: Money,
    pub(crate) currency: &'static str,
    pub(crate) estimated_wait_minutes: Option<String>,
}

/// The digits of a phone or card number.
pub(crate) fn digits(text: &str) -> String {
    text.chars().filter(char::is_ascii_digit).collect()
}

#[cfg(test)]
mod tests {
    use super::{Amount, Customer, Item, Portion};

    #[test]
    fn items_read_quantity_toppings_amounts_and_halves() {
        let item: Item = "14SCREEN*2, P=extra, M@left, X=none".parse().unwrap();
        assert_eq!(item.code, "14SCREEN");
        assert_eq!(item.quantity, 2);
        assert_eq!(item.toppings["P"], (Amount::Extra, Portion::Whole));
        assert_eq!(item.toppings["M"], (Amount::Normal, Portion::Left));
        assert_eq!(item.toppings["X"], (Amount::None, Portion::Whole));
    }

    #[test]
    fn items_print_back_the_way_they_are_typed() {
        let item: Item = "14SCREEN*2,M@left,P=extra".parse().unwrap();
        assert_eq!(item.to_string(), "14SCREEN*2,M@left,P=extra");
        assert_eq!(item.to_string().parse::<Item>().unwrap(), item);
    }

    #[test]
    fn bad_items_say_what_is_wrong() {
        assert!("".parse::<Item>().is_err());
        assert!("*2".parse::<Item>().is_err());
        assert!("14SCREEN*0".parse::<Item>().is_err());
        assert!("14SCREEN*two".parse::<Item>().is_err());
        assert!("14SCREEN,=extra".parse::<Item>().is_err());
        assert!(
            "14SCREEN,P=lots"
                .parse::<Item>()
                .unwrap_err()
                .to_string()
                .contains("lots")
        );
        assert!("14SCREEN,P@middle".parse::<Item>().is_err());
    }

    #[test]
    fn a_topping_given_twice_in_different_ways_is_refused() {
        for text in ["14SCREEN,P@left,P@right", "14SCREEN,P=extra,P=light"] {
            let error = text.parse::<Item>().unwrap_err();
            assert!(error.to_string().contains("topping P twice"), "{error}");
        }
        let same: Item = "14SCREEN,P,P".parse().unwrap();
        assert_eq!(same.to_string(), "14SCREEN,P");
    }

    #[test]
    fn customers_split_their_name_and_keep_phone_digits() {
        let ada = Customer::new(" Ada  King Lovelace ", "ada@example.com", "(415) 555-0100");
        assert_eq!(
            (ada.first_name.as_str(), ada.last_name.as_str()),
            ("Ada", "King Lovelace")
        );
        assert_eq!(ada.phone, "4155550100");
        assert_eq!(ada.missing(), Vec::<&str>::new());
        assert_eq!(
            Customer::new("Ada", "", "").missing(),
            ["last name", "email", "phone"]
        );
    }
}
