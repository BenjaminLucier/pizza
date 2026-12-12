//! Following an order from the oven to the door.

use serde::{Deserialize, Serialize};

/// Where an order is, as the Domino's tracker reports it.
///
/// The tracker is the least documented part of the API, so every field is optional.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
#[non_exhaustive]
pub struct Tracking {
    /// The store making it.
    #[serde(rename = "StoreID", default)]
    pub store_id: Option<String>,
    /// The order's ID at the store.
    #[serde(rename = "OrderID", default)]
    pub order_id: Option<String>,
    /// What was ordered, as the store describes it.
    #[serde(default)]
    pub order_description: Option<String>,
    /// The stage, such as `Prep`, `Bake`, `Quality Check`, `Out the Door` or `Complete`.
    #[serde(default)]
    pub order_status: Option<String>,
    /// Delivery or carryout.
    #[serde(default)]
    pub service_method: Option<String>,
    /// The driver's first name, once it's out for delivery.
    #[serde(default)]
    pub driver_name: Option<String>,
    /// The store's estimate, such as `21-31`.
    #[serde(default)]
    pub estimated_wait_minutes: Option<String>,
    /// When it went in the oven.
    #[serde(default)]
    pub oven_time: Option<String>,
    /// When it left the store.
    #[serde(default)]
    pub route_time: Option<String>,
}

impl Tracking {
    /// The stage as a step from 1 to 5 (taken, prep, bake, quality check, out or done), when
    /// the status is one this crate knows.
    pub fn step(&self) -> Option<u8> {
        let status = self.order_status.as_deref()?.to_ascii_lowercase();
        Some(match status.as_str() {
            "order placed" | "being taken" | "routing station" => 1,
            "prep" | "makeline" => 2,
            "bake" | "oven" => 3,
            "quality check" | "rack" => 4,
            "out the door" | "out for delivery" | "complete" | "ready for pickup" => 5,
            _ => return None,
        })
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(crate) struct TrackerHit {
    pub(crate) actions: TrackerActions,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(crate) struct TrackerActions {
    pub(crate) track: String,
}
