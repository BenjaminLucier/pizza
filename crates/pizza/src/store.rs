//! Stores: finding the nearest ones and reading a store's details.

use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::{Address, Error, Money};

/// How the order reaches you.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[non_exhaustive]
pub enum ServiceMethod {
    /// A driver brings it to the order's address.
    #[default]
    Delivery,
    /// You pick it up at the store.
    Carryout,
}

impl ServiceMethod {
    /// The name Domino's uses for it.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Delivery => "Delivery",
            Self::Carryout => "Carryout",
        }
    }
}

impl fmt::Display for ServiceMethod {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for ServiceMethod {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Error> {
        match s.to_ascii_lowercase().as_str() {
            "delivery" => Ok(Self::Delivery),
            "carryout" | "pickup" | "carry-out" => Ok(Self::Carryout),
            other => Err(Error::Invalid(format!(
                "unknown service method {other:?}: use delivery or carryout"
            ))),
        }
    }
}

/// How long a store expects an order to take, in minutes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
#[non_exhaustive]
pub struct WaitTime {
    /// The low end of the estimate.
    pub min: u32,
    /// The high end of the estimate.
    pub max: u32,
}

impl fmt::Display for WaitTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}-{} min", self.min, self.max)
    }
}

/// The result of looking for stores near an address.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
#[non_exhaustive]
pub struct StoreSearch {
    /// The address as Domino's understood it. Use it for the order: it is normalized the way the
    /// store expects.
    pub address: Address,
    /// Nearby stores, nearest first.
    pub stores: Vec<StoreSummary>,
}

/// A store as the store locator lists it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
#[non_exhaustive]
pub struct StoreSummary {
    /// The store's ID, which an order needs.
    #[serde(rename = "StoreID")]
    pub id: String,
    /// The store's own address, one line per row.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub address_description: String,
    /// The store's phone number.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub phone: String,
    /// Whether the store is open right now.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub is_open: bool,
    /// Whether the store takes online orders right now.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub is_online_now: bool,
    /// Whether this store delivers to the address searched for.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub is_delivery_store: bool,
    /// Distance to the address, in miles (or kilometres in Canada).
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub min_distance: f64,
    /// Opening hours, one line per row.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub hours_description: String,
    /// Which service methods are open right now, by Domino's name (`Delivery`, `Carryout`, ...).
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub service_is_open: BTreeMap<String, bool>,
    /// Wait estimates per service method.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub service_method_estimated_wait_minutes: BTreeMap<String, WaitTime>,
}

impl StoreSummary {
    /// Whether the store takes online orders for this service method right now.
    pub fn accepts(&self, method: ServiceMethod) -> bool {
        self.is_online_now
            && self
                .service_is_open
                .get(method.as_str())
                .copied()
                .unwrap_or(self.is_open)
    }

    /// The wait estimate for this service method, if the store gave one.
    pub fn wait(&self, method: ServiceMethod) -> Option<WaitTime> {
        self.service_method_estimated_wait_minutes
            .get(method.as_str())
            .copied()
    }

    /// The store's address on one line.
    pub fn address_line(&self) -> String {
        one_line(&self.address_description)
    }
}

/// A store's full profile.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
#[non_exhaustive]
pub struct StoreProfile {
    /// The store's ID.
    #[serde(rename = "StoreID")]
    pub id: String,
    /// The store's address, one line per row.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub address_description: String,
    /// The store's phone number.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub phone: String,
    /// Whether the store is open right now.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub is_open: bool,
    /// Whether the store takes online orders right now.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub is_online_now: bool,
    /// Opening hours, one line per row.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub hours_description: String,
    /// Payment types the store takes, such as `Cash`, `CreditCard`, `GiftCard`.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub acceptable_payment_types: Vec<String>,
    /// Card brands the store takes.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub acceptable_credit_cards: Vec<String>,
    /// The smallest order the store delivers.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub minimum_delivery_order_amount: Option<Money>,
    /// The largest order the store takes cash for.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub cash_limit: Option<Money>,
    /// Wait estimates per service method.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub service_method_estimated_wait_minutes: BTreeMap<String, WaitTime>,
}

impl StoreProfile {
    /// Whether the store takes this payment type (`Cash`, `CreditCard`, ...).
    pub fn accepts_payment(&self, kind: &str) -> bool {
        self.acceptable_payment_types.iter().any(|t| t == kind)
    }

    /// The store's address on one line.
    pub fn address_line(&self) -> String {
        one_line(&self.address_description)
    }
}

fn one_line(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}
