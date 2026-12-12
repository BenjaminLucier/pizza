//! What a pizza chain has to provide for `pizza` to order from it.
//!
//! Every command is written once, against these traits, and works with any chain that
//! implements them. Domino's ([`crate::dominos`]) is the first. Adding another means:
//!
//! 1. A module for it (`src/papa_johns.rs`) with a type that implements [`Stores`], [`Menus`],
//!    [`Orders`] and [`Tracker`] (an empty `impl Tracker for X {}` when it can't track orders),
//!    and [`Chain`] to describe itself.
//! 2. A variant in [`ChainId`], and a line in `main.rs` that builds it.
//!
//! The chain translates between its own API and the neutral types in [`crate::model`]: item
//! codes, topping codes and store IDs are the chain's own, but everything else (addresses,
//! orders, receipts, payments) means the same for every chain.

use std::fmt;

use clap::ValueEnum;
use serde::{Deserialize, Serialize};
use url::Url;

use crate::error::Result;
use crate::model::{
    Address, Country, Menu, Order, Payment, Placed, Receipt, ServiceMethod, StoreSearch, Tracking,
};

/// The chains `pizza` can order from, as `--chain` and the config file name them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, ValueEnum, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum ChainId {
    /// Domino's, in the United States and Canada.
    #[default]
    Dominos,
}

impl fmt::Display for ChainId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let value = self.to_possible_value().expect("no variant is skipped");
        f.write_str(value.get_name())
    }
}

/// Where to send a chain's requests in place of its real servers, for tests (hidden flags
/// `--api-url` and `--tracker-url`).
#[derive(Debug, Clone, Default)]
pub(crate) struct Endpoints {
    pub(crate) api: Option<Url>,
    pub(crate) tracker: Option<Url>,
}

/// What a chain says about itself.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ChainInfo {
    /// The name people know it by, such as `Domino's`.
    pub(crate) name: &'static str,
    /// The countries it can order in.
    pub(crate) countries: &'static [Country],
}

/// A pizza chain: everything `pizza` needs to find a store, read its menu, and order and track a
/// pizza.
pub(crate) trait Chain: Stores + Menus + Orders + Tracker {
    /// Who this is.
    fn info(&self) -> ChainInfo;

    /// The country this client orders in.
    fn country(&self) -> Country;
}

/// Finding stores.
pub(crate) trait Stores {
    /// Stores near an address that serve it by this method, nearest first, with the address as
    /// the chain understood it (orders should use that one).
    async fn find_stores(&self, near: &Address, method: ServiceMethod) -> Result<StoreSearch>;
}

/// Reading a store's menu.
pub(crate) trait Menus {
    /// The menu of one store, by the chain's store ID.
    async fn menu(&self, store_id: &str) -> Result<Menu>;
}

/// Pricing and placing orders.
///
/// Placing takes back the chain's own [`Orders::Quote`], so what is placed is exactly what was
/// priced and shown to the user.
pub(crate) trait Orders {
    /// A priced order, in whatever form the chain needs to place it.
    type Quote: Quote;

    /// Prices an order. **This must never order anything.**
    async fn price(&self, order: &Order) -> Result<Self::Quote>;

    /// Places a priced order, paid this way. This orders real food, and charges a card.
    async fn place(&self, quote: &Self::Quote, payment: &Payment) -> Result<Placed>;
}

/// A priced order, ready to show and to place.
pub(crate) trait Quote {
    /// What it costs, line by line.
    fn receipt(&self) -> &Receipt;
}

/// Following orders after they're placed.
pub(crate) trait Tracker {
    /// The orders placed with this phone number that the chain knows about, newest first.
    ///
    /// Chains without a tracker keep this default, which says so.
    async fn track(&self, phone: &str) -> Result<Vec<Tracking>> {
        let _ = phone;
        Err(crate::error::Error::Unsupported("tracking orders"))
    }
}
