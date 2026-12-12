//! Stores and how an order reaches you.

use std::fmt;

use clap::ValueEnum;
use serde::{Deserialize, Serialize};

use crate::model::Address;

/// How the order reaches you.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, ValueEnum, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ServiceMethod {
    /// A driver brings it to the order's address.
    #[default]
    Delivery,
    /// You pick it up at the store.
    #[value(alias = "pickup")]
    Carryout,
}

impl fmt::Display for ServiceMethod {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Delivery => "delivery",
            Self::Carryout => "carryout",
        })
    }
}

/// How long a store expects an order to take, in minutes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct WaitTime {
    pub(crate) min: u32,
    pub(crate) max: u32,
}

impl fmt::Display for WaitTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}-{} min", self.min, self.max)
    }
}

/// The result of looking for stores near an address.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub(crate) struct StoreSearch {
    /// The address as the chain understood it. Orders should use this one: it is normalized the
    /// way the chain expects.
    pub(crate) address: Address,
    /// Nearby stores, nearest first.
    pub(crate) stores: Vec<Store>,
}

/// A store, as a search for one service method found it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub(crate) struct Store {
    /// The chain's ID for it, which an order needs.
    pub(crate) id: String,
    /// Its address on one line.
    pub(crate) address: String,
    pub(crate) phone: String,
    /// Whether it takes online orders for the method searched for right now.
    pub(crate) open: bool,
    /// How far away it is, in the country's unit.
    pub(crate) distance: Option<f64>,
    /// Its wait estimate for the method searched for.
    pub(crate) wait: Option<WaitTime>,
}
