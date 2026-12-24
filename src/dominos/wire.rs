//! Domino's JSON: the shapes its API sends and takes, and how they map to the neutral model.

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer};
use serde_json::{Value, json};

use crate::error::{Error, Result};
use crate::model::{
    Address, Amount, Country, Coupon, CouponOutcome, Item, Menu, MenuItem, Money, Order, Payment,
    Portion, ReceiptLine, ServiceMethod, Stage, Store, Topping, Tracking, WaitTime,
};

/// Domino's sends `null` for fields it has no value for; read those as the default.
fn null_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Ok(Option::deserialize(deserializer)?.unwrap_or_default())
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub(super) struct WireAddress {
    #[serde(deserialize_with = "null_default")]
    street: String,
    #[serde(deserialize_with = "null_default")]
    unit_number: String,
    #[serde(deserialize_with = "null_default")]
    city: String,
    #[serde(deserialize_with = "null_default")]
    region: String,
    #[serde(deserialize_with = "null_default")]
    postal_code: String,
}

impl From<WireAddress> for Address {
    fn from(a: WireAddress) -> Self {
        let mut address = Address::new(a.street, a.city, a.region, a.postal_code);
        address.unit = a.unit_number;
        address
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(super) struct StoreLocator {
    #[serde(default)]
    pub(super) address: WireAddress,
    #[serde(default, deserialize_with = "null_default")]
    pub(super) stores: Vec<WireStore>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub(super) struct WireStore {
    #[serde(rename = "StoreID")]
    id: String,
    #[serde(deserialize_with = "null_default")]
    address_description: String,
    #[serde(deserialize_with = "null_default")]
    phone: String,
    #[serde(deserialize_with = "null_default")]
    is_open: bool,
    #[serde(deserialize_with = "null_default")]
    is_online_now: bool,
    #[serde(deserialize_with = "null_default")]
    min_distance: Option<f64>,
    /// Which service methods are open right now, by Domino's name (`Delivery`, `Carryout`).
    #[serde(deserialize_with = "null_default")]
    service_is_open: BTreeMap<String, bool>,
    #[serde(deserialize_with = "null_default")]
    service_method_estimated_wait_minutes: BTreeMap<String, WireWait>,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct WireWait {
    min: u32,
    max: u32,
}

impl WireStore {
    pub(super) fn into_store(self, method: ServiceMethod) -> Store {
        let method = method_name(method);
        let open_for_method = self
            .service_is_open
            .get(method)
            .copied()
            .unwrap_or(self.is_open);
        let address = self
            .address_description
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
        Store {
            id: self.id,
            address,
            phone: self.phone,
            open: self.is_online_now && open_for_method,
            distance: self.min_distance,
            wait: self
                .service_method_estimated_wait_minutes
                .get(method)
                .map(|w| WaitTime {
                    min: w.min,
                    max: w.max,
                }),
        }
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub(super) struct WireMenu {
    #[serde(deserialize_with = "null_default")]
    products: BTreeMap<String, WireProduct>,
    #[serde(deserialize_with = "null_default")]
    variants: BTreeMap<String, WireVariant>,
    /// Toppings by product type (`Pizza`, `Wings`, ...), then by code.
    #[serde(deserialize_with = "null_default")]
    toppings: BTreeMap<String, BTreeMap<String, WireTopping>>,
    #[serde(deserialize_with = "null_default")]
    coupons: BTreeMap<String, WireCoupon>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
struct WireProduct {
    #[serde(deserialize_with = "null_default")]
    name: String,
    #[serde(deserialize_with = "null_default")]
    product_type: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
struct WireVariant {
    #[serde(deserialize_with = "null_default")]
    code: String,
    #[serde(deserialize_with = "null_default")]
    name: String,
    #[serde(deserialize_with = "null_default")]
    price: Money,
    #[serde(deserialize_with = "null_default")]
    product_code: String,
    #[serde(deserialize_with = "null_default")]
    tags: WireVariantTags,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
struct WireVariantTags {
    /// Such as `X=1,C=1,GOB=1`: sauce, cheese and garlic seasoning, each at the normal amount.
    #[serde(deserialize_with = "null_default")]
    default_toppings: String,
}

/// The codes of the toppings an item comes with, from Domino's `X=1,C=1` (amount 0 means none).
fn default_toppings(text: &str) -> Vec<String> {
    text.split(',')
        .filter_map(|part| {
            let (code, amount) = part.split_once('=').unwrap_or((part, "1"));
            let code = code.trim();
            let none = amount.trim().parse::<f64>().is_ok_and(|a| a == 0.0);
            (!code.is_empty() && !none).then(|| code.to_owned())
        })
        .collect()
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
struct WireTopping {
    #[serde(deserialize_with = "null_default")]
    code: String,
    #[serde(deserialize_with = "null_default")]
    name: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
struct WireCoupon {
    #[serde(deserialize_with = "null_default")]
    code: String,
    #[serde(deserialize_with = "null_default")]
    name: String,
    #[serde(deserialize_with = "null_default")]
    price: Money,
    #[serde(deserialize_with = "null_default")]
    tags: WireCouponTags,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
struct WireCouponTags {
    /// Such as `["Carryout", "Delivery"]`.
    #[serde(deserialize_with = "one_or_many")]
    valid_service_methods: Vec<String>,
    /// `Exclusive` for a coupon that goes with no other.
    #[serde(deserialize_with = "null_default")]
    combine: String,
    #[serde(deserialize_with = "one_or_many")]
    not_combinable_with: Vec<String>,
}

/// A list Domino's sometimes sends as one string (`"a,b"`), sometimes as a list, sometimes not at
/// all.
fn one_or_many<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<Vec<String>, D::Error> {
    let value = Option::<Value>::deserialize(d)?.unwrap_or(Value::Null);
    let parts: Vec<String> = match value {
        Value::String(text) => text.split(',').map(str::to_owned).collect(),
        Value::Array(items) => items
            .into_iter()
            .filter_map(|item| match item {
                Value::String(text) => Some(text),
                Value::Number(n) => Some(n.to_string()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    };
    Ok(parts
        .into_iter()
        .map(|part| part.trim().to_owned())
        .filter(|part| !part.is_empty())
        .collect())
}

impl From<WireMenu> for Menu {
    fn from(menu: WireMenu) -> Self {
        let items = menu
            .variants
            .into_values()
            .map(|variant| {
                let product = menu.products.get(&variant.product_code);
                let category = product.map(|p| p.product_type.clone()).unwrap_or_default();
                let topping_group =
                    Some(category.clone()).filter(|c| menu.toppings.contains_key(c));
                MenuItem {
                    code: variant.code,
                    name: variant.name.trim().to_owned(),
                    category: product
                        .map(|p| format!("{} {}", p.product_type, p.name))
                        .unwrap_or_default(),
                    price: variant.price,
                    topping_group,
                    default_toppings: default_toppings(&variant.tags.default_toppings),
                }
            })
            .collect();
        let toppings = menu
            .toppings
            .into_iter()
            .map(|(group, toppings)| {
                let toppings = toppings.into_values().map(|t| Topping {
                    code: t.code,
                    name: t.name,
                });
                (group, toppings.collect())
            })
            .collect();
        let coupons = menu
            .coupons
            .into_values()
            .map(|c| Coupon {
                code: c.code,
                name: c.name,
                price: Some(c.price).filter(|p| *p != Money::ZERO),
                service_methods: c
                    .tags
                    .valid_service_methods
                    .iter()
                    .filter_map(|m| match m.as_str() {
                        "Delivery" => Some(ServiceMethod::Delivery),
                        "Carryout" => Some(ServiceMethod::Carryout),
                        _ => None,
                    })
                    .collect(),
                exclusive: c.tags.combine.eq_ignore_ascii_case("exclusive"),
                not_combinable_with: c.tags.not_combinable_with,
            })
            .collect();
        Menu {
            items,
            toppings,
            coupons,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(super) struct WireAmounts {
    #[serde(default, deserialize_with = "null_default")]
    pub(super) discount: Money,
    #[serde(default, deserialize_with = "null_default")]
    pub(super) surcharge: Money,
    #[serde(default, deserialize_with = "null_default")]
    pub(super) delivery_fee: Money,
    #[serde(default, deserialize_with = "null_default")]
    pub(super) tax: Money,
    /// What the customer pays, before any tip. Required: without it the order isn't priced.
    pub(super) customer: Money,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub(super) struct WireLine {
    #[serde(deserialize_with = "null_default")]
    code: String,
    #[serde(deserialize_with = "null_default")]
    name: String,
    #[serde(rename = "Qty", deserialize_with = "null_default")]
    quantity: u32,
    #[serde(deserialize_with = "null_default")]
    amount: Money,
    /// Lower case, unlike the fields around it.
    #[serde(rename = "descriptions", deserialize_with = "null_default")]
    descriptions: Vec<WireDescription>,
}

/// What Domino's will make on part of an item: `1/1` the whole, `1/2` the left half, `2/2` the
/// right.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct WireDescription {
    #[serde(deserialize_with = "null_default")]
    portion_code: String,
    #[serde(deserialize_with = "null_default")]
    value: String,
}

impl WireLine {
    /// A line for an item, not the placeholder Domino's adds for a coupon's missing items.
    pub(super) fn is_item(&self) -> bool {
        !self.code.is_empty()
    }
}

impl From<WireLine> for ReceiptLine {
    fn from(line: WireLine) -> Self {
        let parts: Vec<String> = line
            .descriptions
            .iter()
            .filter(|d| !d.value.trim().is_empty())
            .map(|d| match d.portion_code.as_str() {
                "1/2" => format!("Left half: {}", d.value.trim()),
                "2/2" => format!("Right half: {}", d.value.trim()),
                _ => d.value.trim().to_owned(),
            })
            .collect();
        ReceiptLine {
            code: line.code,
            name: line.name,
            quantity: line.quantity,
            amount: line.amount,
            description: Some(parts.join("; ")).filter(|d| !d.is_empty()),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(super) struct WirePlaced {
    #[serde(rename = "OrderID")]
    pub(super) order_id: String,
    /// Read leniently: an order that went through isn't a failure over its wait.
    #[serde(default)]
    pub(super) estimated_wait_minutes: Value,
}

/// Whether each coupon in a priced order applied. Domino's marks each `Fulfilled` or
/// `Unfulfilled` (it lacks the items the coupon needs).
pub(super) fn coupon_outcomes(order: &Value) -> Vec<CouponOutcome> {
    order
        .get("Coupons")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|coupon| {
            let code = coupon.get("Code").and_then(Value::as_str)?.to_owned();
            let unfulfilled = codes_of(coupon).iter().any(|c| c == UNFULFILLED);
            let failed = coupon.get("Status").and_then(Value::as_i64) == Some(-1);
            Some(CouponOutcome {
                code,
                applied: !unfulfilled && !failed,
            })
        })
        .collect()
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(super) struct TrackerHit {
    pub(super) actions: TrackerActions,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(super) struct TrackerActions {
    pub(super) track: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub(super) struct WireTracking {
    #[serde(rename = "OrderID")]
    order_id: Option<String>,
    order_description: Option<String>,
    order_status: Option<String>,
    driver_name: Option<String>,
    estimated_wait_minutes: Option<String>,
}

impl From<WireTracking> for Tracking {
    fn from(t: WireTracking) -> Self {
        let status = t.order_status.unwrap_or_default();
        let stage = match status.to_ascii_lowercase().as_str() {
            "order placed" | "being taken" | "routing station" => Some(Stage::Placed),
            "prep" | "makeline" => Some(Stage::Making),
            "bake" | "oven" => Some(Stage::Baking),
            "quality check" | "rack" => Some(Stage::Checking),
            "out the door" | "out for delivery" | "complete" | "ready for pickup" => {
                Some(Stage::Ready)
            }
            _ => None,
        };
        Tracking {
            order_id: t.order_id,
            status,
            stage,
            description: t.order_description,
            driver: t.driver_name,
            estimated_wait_minutes: t.estimated_wait_minutes,
        }
    }
}

pub(super) const fn method_name(method: ServiceMethod) -> &'static str {
    match method {
        ServiceMethod::Delivery => "Delivery",
        ServiceMethod::Carryout => "Carryout",
    }
}

const fn amount(amount: Amount) -> &'static str {
    match amount {
        Amount::None => "0",
        Amount::Light => "0.5",
        Amount::Normal => "1",
        Amount::Extra => "1.5",
        Amount::Double => "2",
    }
}

const fn portion(portion: Portion) -> &'static str {
    match portion {
        Portion::Whole => "1/1",
        Portion::Left => "1/2",
        Portion::Right => "2/2",
    }
}

fn item(item: &Item, id: usize) -> Value {
    let options: serde_json::Map<String, Value> = item
        .toppings
        .iter()
        .map(|(code, (a, p))| (code.clone(), json!({ portion(*p): amount(*a) })))
        .collect();
    json!({ "Code": item.code, "Qty": item.quantity, "ID": id, "isNew": true, "Options": options })
}

/// The order as Domino's validate and price endpoints take it.
pub(super) fn order(order: &Order, host: &str) -> Value {
    let a = &order.address;
    let mut address = json!({
        "Street": a.street,
        "City": a.city,
        "Region": a.region,
        "PostalCode": a.postal_code,
        "Type": "House",
    });
    if !a.unit.is_empty() {
        address["UnitNumber"] = a.unit.clone().into();
    }
    if !order.instructions.is_empty() {
        address["DeliveryInstructions"] = order.instructions.clone().into();
    }
    let products: Vec<Value> = order
        .items
        .iter()
        .enumerate()
        .map(|(i, it)| item(it, i + 1))
        .collect();
    let coupons: Vec<Value> = order
        .coupons
        .iter()
        .enumerate()
        .map(|(i, code)| json!({ "Code": code, "Qty": 1, "ID": i + 1 }))
        .collect();
    let customer = &order.customer;
    let mut wire = json!({
        "Order": {
            "Address": address,
            "Coupons": coupons,
            "CustomerID": "",
            "Email": customer.email,
            "Extension": "",
            "FirstName": customer.first_name,
            "LastName": customer.last_name,
            "LanguageCode": "en",
            "OrderChannel": "OLO",
            "OrderID": "",
            "OrderMethod": "Web",
            "OrderTaker": concat!("pizza/", env!("CARGO_PKG_VERSION")),
            "Payments": [],
            "Phone": customer.phone,
            "PhonePrefix": "",
            "Products": products,
            "ServiceMethod": method_name(order.service_method),
            "SourceOrganizationURI": host,
            "StoreID": order.store_id,
            "Tags": {},
            "Version": "1.0",
            "NoCombine": true,
            "Partners": {},
            "metaData": { "calculateNutrition": true, "contactless": true },
        }
    });
    if let Some(at) = order.at {
        // The store's local time; Domino's rejects a time the store isn't open for.
        wire["Order"]["FutureOrderTime"] = at.strftime("%Y-%m-%d %H:%M:%S").to_string().into();
    }
    wire
}

/// A payment as Domino's place-order endpoint takes it.
pub(super) fn payment(payment: &Payment, total: Money) -> Value {
    match payment {
        Payment::Cash => json!({ "Type": "Cash", "Amount": total.as_f64() }),
        Payment::Card(card) => json!({
            "Type": "CreditCard",
            "Amount": total.as_f64(),
            "TipAmount": card.tip().as_f64(),
            "Number": card.number(),
            "CardType": card.brand().as_str(),
            "Expiration": card.expiration(),
            "SecurityCode": card.security_code(),
            "PostalCode": card.postal_code(),
        }),
    }
}

/// Codes Domino's attaches to nearly every answer that say nothing about the order: its own
/// bookkeeping, and the generic outcome that `Status` already gives.
const BOOKKEEPING: &[&str] = &[
    "Failure",
    "Warning",
    "AutoAddedOrderId",
    "PriceInformationRemoved",
];

/// How Domino's marks a coupon that applied, and one that didn't. These are said with the
/// coupon's outcome, not as notes.
const FULFILLED: &str = "Fulfilled";
const UNFULFILLED: &str = "Unfulfilled";

/// What Domino's says when the store isn't taking orders right now.
pub(super) const STORE_CLOSED: &str = "StoreClosed";

/// What Domino's says when it can't reach the store's own system.
const STORE_UNREACHABLE: &str = "StoreConnectionError";

/// Domino's answers refusals with HTTP 200, `Status: -1` and a list of codes.
pub(super) fn check_status(body: &Value) -> Result<()> {
    let failed = |v: &Value| v.get("Status").and_then(Value::as_i64) == Some(-1);
    let order = body.get("Order").unwrap_or(&Value::Null);
    if !failed(body) && !failed(order) {
        return Ok(());
    }
    let mut codes = codes_in(body);
    codes.extend(codes_in(order));
    codes.retain(|c| !BOOKKEEPING.contains(&c.as_str()));
    codes.dedup();
    if codes.iter().any(|c| c == STORE_UNREACHABLE) {
        return Err(Error::StoreUnreachable { chain: super::NAME });
    }
    if codes.iter().any(|c| c == STORE_CLOSED) {
        return Err(Error::StoreClosed { chain: super::NAME });
    }
    if codes.is_empty() {
        codes.push("Failure".into());
    }
    Err(Error::Rejected {
        chain: super::NAME,
        codes,
    })
}

/// The codes Domino's attached to an accepted order, such as a coupon that didn't apply.
pub(super) fn notes(body: &Value) -> Vec<String> {
    let mut found = codes_in(body);
    if let Some(order) = body.get("Order") {
        found.extend(codes_in(order));
    }
    found.retain(|c| !BOOKKEEPING.contains(&c.as_str()) && c != FULFILLED && c != UNFULFILLED);
    found.dedup();
    found
}

/// The codes in one value's `StatusItems`.
fn codes_of(v: &Value) -> Vec<String> {
    v.get("StatusItems")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|item| item.get("Code").and_then(Value::as_str).map(str::to_owned))
        .collect()
}

fn codes_in(value: &Value) -> Vec<String> {
    let codes = codes_of;
    let mut found = codes(value);
    // Products and coupons carry their own codes, such as an unknown item or an expired coupon.
    for list in ["Products", "Coupons"] {
        for entry in value
            .get(list)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            if entry.get("Status").and_then(Value::as_i64) == Some(-1) {
                let code = entry.get("Code").and_then(Value::as_str).unwrap_or("?");
                found.push(format!("{list}:{code}"));
            }
            found.extend(codes(entry));
        }
    }
    found
}

/// Domino's sites by country.
pub(super) const fn host(country: Country) -> &'static str {
    match country {
        Country::UnitedStates => "order.dominos.com",
        Country::Canada => "order.dominos.ca",
    }
}

/// Domino's order trackers by country. Each country's tracker only knows its own orders: the US
/// one answers a Canadian phone number with an empty list.
pub(super) const fn tracker(country: Country) -> &'static str {
    match country {
        Country::UnitedStates => "https://tracker.dominos.com/tracker-presentation-service/",
        Country::Canada => "https://api.dominos.ca/tracker-presentation-service/",
    }
}

/// The value of the tracker's `dpz-market` header.
pub(super) const fn market(country: Country) -> &'static str {
    match country {
        Country::UnitedStates => "UNITED_STATES",
        Country::Canada => "CANADA",
    }
}
