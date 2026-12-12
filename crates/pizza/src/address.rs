//! Where the pizza goes, or where you're picking it up near.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::Error;

/// A street address, in the shape Domino's uses.
///
/// Parse one from a single line, the way you'd type it:
///
/// ```
/// use pizza::Address;
///
/// let home: Address = "222 2nd St, San Francisco, CA 94105".parse()?;
/// assert_eq!(home.city, "San Francisco");
/// assert_eq!(home.region, "CA");
/// assert_eq!(home.postal_code, "94105");
/// # Ok::<(), pizza::Error>(())
/// ```
///
/// A postal code on its own is enough to find stores for carryout.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
#[non_exhaustive]
pub struct Address {
    /// Street number and name, such as `222 2nd St`. Empty when only a postal code is known.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub street: String,
    /// City.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub city: String,
    /// State or province, such as `CA` or `ON`.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub region: String,
    /// ZIP or postal code.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub postal_code: String,
    /// Apartment, suite or unit, if any.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub unit_number: String,
}

impl Address {
    /// An address from its parts.
    pub fn new(
        street: impl Into<String>,
        city: impl Into<String>,
        region: impl Into<String>,
        postal_code: impl Into<String>,
    ) -> Self {
        Self {
            street: street.into(),
            city: city.into(),
            region: region.into(),
            postal_code: postal_code.into(),
            unit_number: String::new(),
        }
    }

    /// The same address with an apartment, suite or unit number.
    #[must_use]
    pub fn with_unit(mut self, unit: impl Into<String>) -> Self {
        self.unit_number = unit.into();
        self
    }

    /// The first line the store locator takes: the street, with the unit if there is one.
    pub fn line1(&self) -> String {
        if self.unit_number.is_empty() {
            self.street.clone()
        } else {
            format!("{} #{}", self.street, self.unit_number)
        }
    }

    /// The second line the store locator takes: city, region and postal code.
    pub fn line2(&self) -> String {
        let city_region = [self.city.as_str(), self.region.as_str()]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
        [city_region.as_str(), self.postal_code.as_str()]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    }
}

impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let line1 = self.line1();
        if line1.is_empty() {
            f.write_str(&self.line2())
        } else {
            write!(f, "{line1}, {}", self.line2())
        }
    }
}

impl FromStr for Address {
    type Err = Error;

    /// Reads `street, city, region postal`, `street, city, region, postal`, or a postal code.
    fn from_str(s: &str) -> Result<Self, Error> {
        let parts: Vec<&str> = s
            .split(',')
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .collect();
        match parts.as_slice() {
            [postal] if !postal.contains(' ') || postal.len() <= 7 => {
                Ok(Self::new("", "", "", *postal))
            }
            [street, city, region, postal] => Ok(Self::new(*street, *city, *region, *postal)),
            [street, city, region_postal] => {
                let (region, postal) = region_postal
                    .split_once(' ')
                    .map_or((*region_postal, ""), |(r, p)| (r, p.trim()));
                Ok(Self::new(*street, *city, region, postal))
            }
            _ => Err(Error::Invalid(format!(
                "can't read the address {s:?}: write it as \"street, city, region postal\", \
                 like \"222 2nd St, San Francisco, CA 94105\", or give a postal code"
            ))),
        }
    }
}
