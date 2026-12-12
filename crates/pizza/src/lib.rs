//! Order Domino's pizza from Rust.
//!
//! `pizza` wraps the unofficial API behind Domino's ordering site: find nearby stores, read a
//! store's menu, build an order, price it, place it (cash or card) and track it.
//!
//! ```no_run
//! use pizza::{Client, Customer, Item, Order, Payment, ServiceMethod};
//!
//! # async fn run() -> pizza::Result<()> {
//! let client = Client::new();
//! let home = "222 2nd St, San Francisco, CA 94105".parse()?;
//!
//! // The nearest store that delivers here.
//! let search = client.find_stores(&home, ServiceMethod::Delivery).await?;
//! let store = search
//!     .stores
//!     .iter()
//!     .find(|s| s.accepts(ServiceMethod::Delivery))
//!     .expect("a store delivers here");
//!
//! // A large hand-tossed pepperoni, priced. Nothing is ordered yet.
//! let order = Order::new(&store.id, ServiceMethod::Delivery)
//!     .address(search.address)
//!     .customer(Customer::new("Ada", "Lovelace", "ada@example.com", "415-555-0100"))
//!     .item("14SCREEN,P".parse::<Item>()?);
//! let priced = client.price(&order).await?;
//! println!("total {} {}", priced.amounts.customer, client.market().currency());
//!
//! // This line orders real pizza.
//! let placed = client.place(&priced, &Payment::Cash).await?;
//! println!("order {} arrives in {} minutes", placed.order_id, placed.estimated_wait_minutes);
//! # Ok(())
//! # }
//! ```
//!
//! # Unofficial
//!
//! Domino's doesn't publish this API. It is what its own website uses, and it can change
//! without notice; when it does, calls fail with [`Error::Decode`] or [`Error::Rejected`]
//! rather than guessing. It covers the United States and Canada.
//!
//! # Safety around money
//!
//! [`Client::price`] never orders anything. Only [`Client::place`] does, and it only sends
//! exactly the order Domino's priced. [`Card`] keeps its number out of `Debug` output, and
//! nothing in this crate writes card details anywhere.

mod address;
mod client;
mod de;
mod error;
mod market;
mod menu;
mod money;
mod order;
mod payment;
mod store;
mod tracker;

pub use address::Address;
pub use client::{Client, ClientBuilder};
pub use error::{Error, Result};
pub use market::Market;
pub use menu::{Coupon, Menu, Preconfigured, Product, Topping, Variant};
pub use money::Money;
pub use order::{
    Amount, Amounts, Customer, Item, Order, PlacedOrder, Portion, PricedLine, PricedOrder,
};
pub use payment::{Card, CardBrand, Payment};
pub use store::{ServiceMethod, StoreProfile, StoreSearch, StoreSummary, WaitTime};
pub use tracker::Tracking;

// Compiles the README's examples as doc tests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
