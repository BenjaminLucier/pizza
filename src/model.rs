//! The types every chain shares: what an address, a menu, an order, a receipt and a payment are.
//!
//! Chains translate their own APIs into these, so commands and output never depend on one chain.

mod address;
mod country;
mod menu;
mod money;
mod order;
mod payment;
mod store;
mod tracking;

pub(crate) use address::Address;
pub(crate) use country::Country;
pub(crate) use menu::{Coupon, Menu, MenuItem, Topping};
pub(crate) use money::Money;
pub(crate) use order::{
    Amount, CouponOutcome, Customer, Item, Order, Placed, Portion, Receipt, ReceiptLine, digits,
};
pub(crate) use payment::{Card, Payment};
pub(crate) use store::{ServiceMethod, Store, StoreSearch, WaitTime};
pub(crate) use tracking::{Stage, Tracking};
