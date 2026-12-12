//! Which country's Domino's to talk to.

use std::fmt;
use std::str::FromStr;

use crate::Error;

/// A Domino's market. Each has its own ordering site and menu; prices are in its currency.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Market {
    /// The United States, in US dollars.
    #[default]
    UnitedStates,
    /// Canada, in Canadian dollars.
    Canada,
}

impl Market {
    /// The ordering site's host, which Domino's also expects as `SourceOrganizationURI`.
    pub const fn host(self) -> &'static str {
        match self {
            Self::UnitedStates => "order.dominos.com",
            Self::Canada => "order.dominos.ca",
        }
    }

    /// The value Domino's puts in its `dpz-market` header.
    pub const fn code(self) -> &'static str {
        match self {
            Self::UnitedStates => "UNITED_STATES",
            Self::Canada => "CANADA",
        }
    }

    /// The ISO 4217 currency code of this market's prices.
    pub const fn currency(self) -> &'static str {
        match self {
            Self::UnitedStates => "USD",
            Self::Canada => "CAD",
        }
    }
}

impl fmt::Display for Market {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::UnitedStates => "us",
            Self::Canada => "ca",
        })
    }
}

impl FromStr for Market {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Error> {
        match s.to_ascii_lowercase().as_str() {
            "us" | "usa" | "united-states" => Ok(Self::UnitedStates),
            "ca" | "canada" => Ok(Self::Canada),
            other => Err(Error::Invalid(format!(
                "unknown market {other:?}: use us or ca"
            ))),
        }
    }
}
