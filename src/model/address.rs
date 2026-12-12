//! Where the pizza goes, or where you're picking it up near.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::error::Error;

/// A street address. Parse one from a single line, the way you'd type it:
/// `222 2nd St, San Francisco, CA 94105`. A postal code alone is enough to find stores.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Address {
    /// Street number and name, such as `222 2nd St`. Empty when only a postal code is known.
    pub(crate) street: String,
    /// Apartment, suite or unit, if any.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) unit: String,
    pub(crate) city: String,
    /// State or province, such as `CA` or `ON`.
    pub(crate) region: String,
    /// ZIP or postal code.
    pub(crate) postal_code: String,
}

impl Address {
    pub(crate) fn new(
        street: impl Into<String>,
        city: impl Into<String>,
        region: impl Into<String>,
        postal_code: impl Into<String>,
    ) -> Self {
        Self {
            street: street.into(),
            unit: String::new(),
            city: city.into(),
            region: region.into(),
            postal_code: postal_code.into(),
        }
    }

    /// The street, with the unit if there is one.
    pub(crate) fn line1(&self) -> String {
        if self.unit.is_empty() {
            self.street.clone()
        } else {
            format!("{} #{}", self.street, self.unit)
        }
    }

    /// City, region and postal code.
    pub(crate) fn line2(&self) -> String {
        let city_region = join([self.city.as_str(), self.region.as_str()], ", ");
        join([city_region.as_str(), self.postal_code.as_str()], " ")
    }
}

fn join<'a>(parts: impl IntoIterator<Item = &'a str>, separator: &str) -> String {
    parts
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(separator)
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

#[cfg(test)]
mod tests {
    use super::Address;

    #[test]
    fn reads_with_or_without_a_comma_before_the_postal_code() {
        let a: Address = "222 2nd St, San Francisco, CA 94105".parse().unwrap();
        let b: Address = "222 2nd St, San Francisco, CA, 94105".parse().unwrap();
        assert_eq!(a, b);
        assert_eq!(a.city, "San Francisco");
        assert_eq!(a.region, "CA");
        assert_eq!(a.line2(), "San Francisco, CA 94105");
        assert_eq!(a.to_string(), "222 2nd St, San Francisco, CA 94105");
    }

    #[test]
    fn a_postal_code_alone_is_an_address() {
        let us: Address = "94105".parse().unwrap();
        assert_eq!(us.postal_code, "94105");
        let canada: Address = "M5V 3L9".parse().unwrap();
        assert_eq!(canada.postal_code, "M5V 3L9");
        assert_eq!(canada.line1(), "");
    }

    #[test]
    fn nonsense_is_refused() {
        assert!(
            "just a street name with no city"
                .parse::<Address>()
                .is_err()
        );
        assert!("a, b, c, d, e".parse::<Address>().is_err());
    }

    #[test]
    fn units_go_on_the_first_line() {
        let mut address = Address::new("222 2nd St", "San Francisco", "CA", "94105");
        address.unit = "4B".into();
        assert_eq!(address.line1(), "222 2nd St #4B");
    }
}
