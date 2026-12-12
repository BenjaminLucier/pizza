//! Following an order from the oven to the door.

use serde::Serialize;

/// Where an order is.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub(crate) struct Tracking {
    pub(crate) order_id: Option<String>,
    /// The chain's own words for where it is, such as `Bake`.
    pub(crate) status: String,
    /// The same, as one of the stages every pizza goes through, when the chain's status maps to
    /// one.
    pub(crate) stage: Option<Stage>,
    /// What was ordered.
    pub(crate) description: Option<String>,
    /// The driver's first name, once it's out for delivery.
    pub(crate) driver: Option<String>,
    /// The store's estimate, such as `21-31`.
    pub(crate) estimated_wait_minutes: Option<String>,
}

/// The stages every pizza goes through.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Stage {
    Placed,
    Making,
    Baking,
    Checking,
    /// Out for delivery, or ready to pick up.
    Ready,
}

impl Stage {
    /// Which of the five stages this is, from 1.
    pub(crate) const fn step(self) -> usize {
        self as usize + 1
    }
}
