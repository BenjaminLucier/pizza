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

/// The region and postal code of `CA 94105`.
fn split_region(text: &str) -> (&str, &str) {
    text.split_once(' ')
        .map_or((text, ""), |(region, postal)| (region, postal.trim()))
}

/// Whether this is a region and a postal code (`CA 94105`), not a postal code alone (`M5V 3L9`).
fn starts_with_region(text: &str) -> bool {
    let (region, postal) = split_region(text);
    region.len() == 2 && region.chars().all(|c| c.is_ascii_alphabetic()) && !postal.is_empty()
}

/// The `4B` of `Apt 4B`, `Suite 4B` or `#4B`; anything else as it is.
fn unit_number(text: &str) -> &str {
    let number = text.split_once(' ').and_then(|(kind, number)| {
        ["apt", "apt.", "apartment", "ste", "ste.", "suite", "unit"]
            .contains(&kind.to_ascii_lowercase().as_str())
            .then_some(number.trim())
    });
    number.unwrap_or(text).trim_start_matches('#').trim()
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

    /// Reads `street, city, region postal`, the same with a unit after the street,
    /// `street, city, region, postal`, or a postal code.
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
            [street, unit, city, region_postal] if starts_with_region(region_postal) => {
                let (region, postal) = split_region(region_postal);
                let mut address = Self::new(*street, *city, region, postal);
                unit_number(unit).clone_into(&mut address.unit);
                Ok(address)
            }
            [street, city, region, postal] => Ok(Self::new(*street, *city, *region, *postal)),
            [street, city, region_postal] => {
                let (region, postal) = split_region(region_postal);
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
    fn a_unit_between_the_street_and_the_city_is_not_the_city() {
        for text in [
            "222 2nd St, Apt 4B, San Francisco, CA 94105",
            "222 2nd St, #4B, San Francisco, CA 94105",
            "222 2nd St, 4B, San Francisco, CA 94105",
        ] {
            let a: Address = text.parse().unwrap();
            assert_eq!(a.street, "222 2nd St", "{text}");
            assert_eq!(a.unit, "4B", "{text}");
            assert_eq!(a.city, "San Francisco", "{text}");
            assert_eq!(a.line2(), "San Francisco, CA 94105", "{text}");
        }
        let canada: Address = "290 Bremner Blvd, Suite 12, Toronto, ON M5V 3L9"
            .parse()
            .unwrap();
        assert_eq!((canada.unit.as_str(), canada.region.as_str()), ("12", "ON"));
        assert_eq!(canada.postal_code, "M5V 3L9");
        let no_unit: Address = "290 Bremner Blvd, Toronto, ON, M5V 3L9".parse().unwrap();
        assert_eq!((no_unit.unit.as_str(), no_unit.region.as_str()), ("", "ON"));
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
