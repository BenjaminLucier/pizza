//! Where you're ordering: decides the chain's site, the currency and the distance unit.

use clap::ValueEnum;
use serde::{Deserialize, Serialize};

/// A country to order in.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, ValueEnum, Serialize, Deserialize)]
pub(crate) enum Country {
    /// The United States.
    #[default]
    #[value(name = "us", alias = "usa")]
    #[serde(rename = "us")]
    UnitedStates,
    /// Canada.
    #[value(name = "ca", alias = "canada")]
    #[serde(rename = "ca")]
    Canada,
}

impl Country {
    /// The ISO 4217 code of the currency prices are in.
    pub(crate) const fn currency(self) -> &'static str {
        match self {
            Self::UnitedStates => "USD",
            Self::Canada => "CAD",
        }
    }

    /// The unit distances are in.
    pub(crate) const fn distance_unit(self) -> &'static str {
        match self {
            Self::UnitedStates => "mi",
            Self::Canada => "km",
        }
    }
}
