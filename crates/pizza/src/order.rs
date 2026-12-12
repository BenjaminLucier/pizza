//! Building an order: what's in it, who it's for, and how it gets to them.

use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{Address, Error, Market, Money, ServiceMethod};

/// Who the order is for. Domino's needs a name and phone number to place an order, and sends
/// the receipt to the email address.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Customer {
    /// First name.
    pub first_name: String,
    /// Last name.
    pub last_name: String,
    /// Email address, for the receipt.
    pub email: String,
    /// Phone number, digits only. Domino's also tracks orders by it.
    pub phone: String,
}

impl Customer {
    /// A customer from their details. Non-digits are dropped from the phone number.
    pub fn new(
        first_name: impl Into<String>,
        last_name: impl Into<String>,
        email: impl Into<String>,
        phone: &str,
    ) -> Self {
        Self {
            first_name: first_name.into(),
            last_name: last_name.into(),
            email: email.into(),
            phone: digits(phone),
        }
    }

    /// What's missing before an order can be placed, if anything.
    pub fn missing(&self) -> Vec<&'static str> {
        let mut missing = Vec::new();
        for (value, name) in [
            (&self.first_name, "first name"),
            (&self.last_name, "last name"),
            (&self.email, "email"),
            (&self.phone, "phone"),
        ] {
            if value.trim().is_empty() {
                missing.push(name);
            }
        }
        missing
    }
}

/// How much of a topping.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[non_exhaustive]
pub enum Amount {
    /// None at all: takes off a topping the item comes with, such as the sauce.
    None,
    /// Light.
    Light,
    /// The normal amount.
    #[default]
    Normal,
    /// Extra.
    Extra,
    /// Double.
    Double,
}

impl Amount {
    /// The amount the way Domino's writes it.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "0",
            Self::Light => "0.5",
            Self::Normal => "1",
            Self::Extra => "1.5",
            Self::Double => "2",
        }
    }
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
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[non_exhaustive]
pub enum Portion {
    /// All of it.
    #[default]
    Whole,
    /// The left half.
    Left,
    /// The right half.
    Right,
}

impl Portion {
    /// The portion the way Domino's writes it.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Whole => "1/1",
            Self::Left => "1/2",
            Self::Right => "2/2",
        }
    }
}

impl FromStr for Portion {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Error> {
        match s.to_ascii_lowercase().as_str() {
            "whole" | "all" | "1/1" => Ok(Self::Whole),
            "left" | "1/2" => Ok(Self::Left),
            "right" | "2/2" => Ok(Self::Right),
            other => Err(Error::Invalid(format!(
                "unknown portion {other:?}: use whole, left or right"
            ))),
        }
    }
}

/// One line of an order: a menu variant, how many, and any topping changes.
///
/// An item comes with its default toppings (sauce and cheese, for a pizza); options add to them
/// or change them. Write one as text the way the CLI does:
///
/// ```
/// use pizza::{Amount, Item, Portion};
///
/// // Two large hand-tossed pizzas, extra pepperoni, mushrooms on the left half.
/// let item: Item = "14SCREEN*2,P=extra,M@left".parse()?;
/// assert_eq!(item.quantity, 2);
///
/// let same = Item::new("14SCREEN")
///     .quantity(2)
///     .topping("P", Amount::Extra, Portion::Whole)
///     .topping("M", Amount::Normal, Portion::Left);
/// assert_eq!(item, same);
/// # Ok::<(), pizza::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Item {
    /// The variant code, such as `14SCREEN`.
    pub code: String,
    /// How many.
    pub quantity: u32,
    /// Topping changes, by topping code.
    pub toppings: BTreeMap<String, (Amount, Portion)>,
}

impl Item {
    /// One of a variant, with its default toppings.
    pub fn new(code: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            quantity: 1,
            toppings: BTreeMap::new(),
        }
    }

    /// The same item, this many times.
    #[must_use]
    pub fn quantity(mut self, quantity: u32) -> Self {
        self.quantity = quantity;
        self
    }

    /// The same item with a topping added or changed.
    #[must_use]
    pub fn topping(mut self, code: impl Into<String>, amount: Amount, portion: Portion) -> Self {
        self.toppings.insert(code.into(), (amount, portion));
        self
    }

    fn to_json(&self, id: usize) -> Value {
        let options: serde_json::Map<String, Value> = self
            .toppings
            .iter()
            .map(|(code, (amount, portion))| {
                (code.clone(), json!({ portion.as_str(): amount.as_str() }))
            })
            .collect();
        json!({
            "Code": self.code,
            "Qty": self.quantity,
            "ID": id,
            "isNew": true,
            "Options": options,
        })
    }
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

    /// Reads `CODE[*QTY][,TOPPING[=AMOUNT][@PORTION]]...`, such as `14SCREEN*2,P=extra,M@left`.
    fn from_str(s: &str) -> Result<Self, Error> {
        let mut parts = s.split(',').map(str::trim);
        let head = parts.next().unwrap_or_default();
        let (code, quantity) = match head.split_once('*') {
            Some((code, qty)) if !code.is_empty() && qty.chars().all(|c| c.is_ascii_digit()) => {
                let quantity = qty
                    .parse()
                    .map_err(|_| Error::Invalid(format!("bad quantity in {s:?}")))?;
                (code, quantity)
            }
            _ => (head, 1),
        };
        if code.is_empty() {
            return Err(Error::Invalid(format!("no item code in {s:?}")));
        }
        if quantity == 0 {
            return Err(Error::Invalid(format!("quantity can't be zero in {s:?}")));
        }
        let mut item = Item::new(code).quantity(quantity);
        for part in parts.filter(|p| !p.is_empty()) {
            let (rest, portion) = match part.split_once('@') {
                Some((rest, portion)) => (rest, portion.parse()?),
                None => (part, Portion::Whole),
            };
            let (topping, amount) = match rest.split_once('=') {
                Some((topping, amount)) => (topping, amount.parse()?),
                None => (rest, Amount::Normal),
            };
            item = item.topping(topping, amount, portion);
        }
        Ok(item)
    }
}

/// An order being put together. Price it with [`Client::price`](crate::Client::price) before
/// placing it.
///
/// ```
/// use pizza::{Address, Customer, Item, Order, ServiceMethod};
///
/// let order = Order::new("7764", ServiceMethod::Carryout)
///     .address("222 2nd St, San Francisco, CA 94105".parse::<Address>()?)
///     .customer(Customer::new("Ada", "Lovelace", "ada@example.com", "415-555-0100"))
///     .item("14SCREEN,P".parse::<Item>()?)
///     .coupon("9193");
/// assert_eq!(order.items.len(), 1);
/// # Ok::<(), pizza::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Order {
    /// The store it's ordered from.
    pub store_id: String,
    /// Delivery or carryout.
    pub service_method: ServiceMethod,
    /// Where it's delivered (needed for delivery; used to tag carryout orders).
    pub address: Address,
    /// Who it's for.
    pub customer: Customer,
    /// What's in it.
    pub items: Vec<Item>,
    /// Coupon codes.
    pub coupons: Vec<String>,
    /// Notes for the driver.
    pub delivery_instructions: String,
}

impl Order {
    /// An empty order from a store.
    pub fn new(store_id: impl Into<String>, service_method: ServiceMethod) -> Self {
        Self {
            store_id: store_id.into(),
            service_method,
            address: Address::default(),
            customer: Customer::default(),
            items: Vec::new(),
            coupons: Vec::new(),
            delivery_instructions: String::new(),
        }
    }

    /// The same order, delivered to (or tagged with) this address.
    #[must_use]
    pub fn address(mut self, address: Address) -> Self {
        self.address = address;
        self
    }

    /// The same order, for this customer.
    #[must_use]
    pub fn customer(mut self, customer: Customer) -> Self {
        self.customer = customer;
        self
    }

    /// The same order with one more item.
    #[must_use]
    pub fn item(mut self, item: Item) -> Self {
        self.items.push(item);
        self
    }

    /// The same order with a coupon.
    #[must_use]
    pub fn coupon(mut self, code: impl Into<String>) -> Self {
        self.coupons.push(code.into());
        self
    }

    /// The same order with notes for the driver.
    #[must_use]
    pub fn delivery_instructions(mut self, notes: impl Into<String>) -> Self {
        self.delivery_instructions = notes.into();
        self
    }

    /// Checks what can be checked before asking Domino's.
    ///
    /// # Errors
    ///
    /// [`Error::Invalid`] when the order has no store, no items, or (for delivery) no street
    /// address.
    pub fn check(&self) -> crate::Result<()> {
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

    /// The order as the JSON Domino's validate and price endpoints take.
    pub fn to_json(&self, market: Market) -> Value {
        let mut address = serde_json::to_value(&self.address).unwrap_or(Value::Null);
        if let Value::Object(fields) = &mut address {
            fields.insert("Type".into(), "House".into());
            if !self.delivery_instructions.is_empty() {
                fields.insert(
                    "DeliveryInstructions".into(),
                    self.delivery_instructions.clone().into(),
                );
            }
        }
        let products: Vec<Value> = self
            .items
            .iter()
            .enumerate()
            .map(|(i, item)| item.to_json(i + 1))
            .collect();
        let coupons: Vec<Value> = self
            .coupons
            .iter()
            .enumerate()
            .map(|(i, code)| json!({ "Code": code, "Qty": 1, "ID": i + 1 }))
            .collect();
        json!({
            "Order": {
                "Address": address,
                "Coupons": coupons,
                "CustomerID": "",
                "Email": self.customer.email,
                "Extension": "",
                "FirstName": self.customer.first_name,
                "LastName": self.customer.last_name,
                "LanguageCode": "en",
                "OrderChannel": "OLO",
                "OrderID": "",
                "OrderMethod": "Web",
                "OrderTaker": concat!("pizza-rs/", env!("CARGO_PKG_VERSION")),
                "Payments": [],
                "Phone": self.customer.phone,
                "PhonePrefix": "",
                "Products": products,
                "ServiceMethod": self.service_method.as_str(),
                "SourceOrganizationURI": market.host(),
                "StoreID": self.store_id,
                "Tags": {},
                "Version": "1.0",
                "NoCombine": true,
                "Partners": {},
                "metaData": { "calculateNutrition": true, "contactless": true },
            }
        })
    }
}

/// An order Domino's has priced. Placing it sends exactly what was priced.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct PricedOrder {
    /// The totals.
    pub amounts: Amounts,
    /// Each line as Domino's priced it.
    pub lines: Vec<PricedLine>,
    /// How long the store expects it to take, such as `20-30`.
    pub estimated_wait_minutes: String,
    /// Codes Domino's attached as warnings (for example a coupon that didn't apply).
    pub warnings: Vec<String>,
    /// Whether this order is for delivery or carryout.
    pub service_method: ServiceMethod,
    /// The full priced order as Domino's returned it, which is what gets placed.
    pub raw: Value,
}

/// The totals of a priced order.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
#[non_exhaustive]
pub struct Amounts {
    /// The menu price of everything, before discounts.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub menu: Money,
    /// Discounts from coupons.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub discount: Money,
    /// Surcharges.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub surcharge: Money,
    /// The delivery fee.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub delivery_fee: Money,
    /// Tax.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub tax: Money,
    /// What the customer pays, before any tip.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub customer: Money,
}

/// One line of a priced order.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
#[non_exhaustive]
pub struct PricedLine {
    /// The variant code.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub code: String,
    /// The variant's name.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub name: String,
    /// How many.
    #[serde(default, rename = "Qty", deserialize_with = "crate::de::null_default")]
    pub quantity: u32,
    /// What the line costs.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub amount: Money,
}

/// What Domino's said when the order was placed.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct PlacedOrder {
    /// The order's ID at the store.
    pub order_id: String,
    /// How long the store expects it to take.
    pub estimated_wait_minutes: String,
    /// What was charged, or is to be paid in cash.
    pub total: Money,
    /// The full response, for anything this crate doesn't read.
    pub raw: Value,
}

pub(crate) fn digits(text: &str) -> String {
    text.chars().filter(char::is_ascii_digit).collect()
}
