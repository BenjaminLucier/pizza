//! A store's menu: what you can order, what it costs, and the toppings that go on it.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::Money;

/// A store's menu. Menus differ between stores, so read the one for the store you order from.
///
/// Orders are made of [`Variant`] codes (`14SCREEN` is a large hand-tossed pizza): a
/// [`Product`] like "Hand Tossed Pizza" comes in several variants, one per size.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
#[non_exhaustive]
pub struct Menu {
    /// Products by code, such as `S_PIZZA`.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub products: BTreeMap<String, Product>,
    /// Orderable variants by code, such as `14SCREEN`.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub variants: BTreeMap<String, Variant>,
    /// Toppings, grouped by product type (`Pizza`, `Wings`, ...) and then by code.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub toppings: BTreeMap<String, BTreeMap<String, Topping>>,
    /// Coupons by code.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub coupons: BTreeMap<String, Coupon>,
    /// Ready-made items (specialty pizzas, combos) by code.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub preconfigured_products: BTreeMap<String, Preconfigured>,
}

impl Menu {
    /// The variant with this code, matched without regard to case.
    pub fn variant(&self, code: &str) -> Option<&Variant> {
        self.variants.get(code).or_else(|| {
            self.variants
                .values()
                .find(|v| v.code.eq_ignore_ascii_case(code))
        })
    }

    /// The product a variant belongs to.
    pub fn product_of(&self, variant: &Variant) -> Option<&Product> {
        self.products.get(&variant.product_code)
    }

    /// The toppings that can go on a variant, by code.
    pub fn toppings_for(&self, variant: &Variant) -> Option<&BTreeMap<String, Topping>> {
        let product = self.product_of(variant)?;
        self.toppings.get(&product.product_type)
    }

    /// The topping with this code for a variant, matched by code or by name, without regard to
    /// case.
    pub fn topping_for(&self, variant: &Variant, code_or_name: &str) -> Option<&Topping> {
        let toppings = self.toppings_for(variant)?;
        toppings.get(code_or_name).or_else(|| {
            toppings.values().find(|t| {
                t.code.eq_ignore_ascii_case(code_or_name)
                    || t.name.eq_ignore_ascii_case(code_or_name)
            })
        })
    }

    /// Variants whose name, code or product name contains every word of the query, cheapest
    /// first.
    ///
    /// ```
    /// # let menu = pizza::Menu::default();
    /// for variant in menu.search("large pepperoni") {
    ///     println!("{} {} {}", variant.code, variant.name, variant.price);
    /// }
    /// ```
    pub fn search(&self, query: &str) -> Vec<&Variant> {
        let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
        let mut found: Vec<&Variant> = self
            .variants
            .values()
            .filter(|variant| {
                let product = self.product_of(variant);
                let haystack = format!(
                    "{} {} {} {}",
                    variant.code,
                    variant.name,
                    product.map_or("", |p| p.name.as_str()),
                    product.map_or("", |p| p.product_type.as_str()),
                )
                .to_lowercase();
                words.iter().all(|word| haystack.contains(word.as_str()))
            })
            .collect();
        found.sort_by(|a, b| a.price.cmp(&b.price).then_with(|| a.code.cmp(&b.code)));
        found
    }

    /// Coupons whose name or code contains every word of the query.
    pub fn search_coupons(&self, query: &str) -> Vec<&Coupon> {
        let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
        self.coupons
            .values()
            .filter(|c| {
                let haystack = format!("{} {}", c.code, c.name).to_lowercase();
                words.iter().all(|word| haystack.contains(word.as_str()))
            })
            .collect()
    }
}

/// A product, such as "Hand Tossed Pizza", which comes in one or more [`Variant`]s.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
#[non_exhaustive]
pub struct Product {
    /// The product's code.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub code: String,
    /// The product's name.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub name: String,
    /// What's in it.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub description: String,
    /// Its type, which decides its toppings: `Pizza`, `Wings`, `Bread`, `Drinks`, ...
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub product_type: String,
    /// The codes of its variants.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub variants: Vec<String>,
    /// The toppings it comes with, as Domino's writes them (`X=1,C=1`).
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub default_toppings: String,
}

/// Something you can put in an order, such as `14SCREEN`, a large hand-tossed pizza.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
#[non_exhaustive]
pub struct Variant {
    /// The code an order uses.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub code: String,
    /// The variant's name, with its size.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub name: String,
    /// The menu price, before toppings, coupons and tax.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub price: Money,
    /// The code of the product it belongs to.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub product_code: String,
    /// Its size code.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub size_code: String,
    /// Its flavor code (the crust, for pizzas).
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub flavor_code: String,
}

/// A topping, sauce or side that can go on an item.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
#[non_exhaustive]
pub struct Topping {
    /// The code an order uses, such as `P` for pepperoni.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub code: String,
    /// The topping's name.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub name: String,
}

/// A coupon you can add to an order.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
#[non_exhaustive]
pub struct Coupon {
    /// The code an order uses.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub code: String,
    /// What it gets you.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub name: String,
    /// Its price, or zero when it depends on the order (a percentage off, for example).
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub price: Money,
}

/// A ready-made item, such as a specialty pizza.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
#[non_exhaustive]
pub struct Preconfigured {
    /// The code an order uses.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub code: String,
    /// Its name.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub name: String,
    /// What's on it.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub description: String,
    /// Its size, such as `Large (14")`.
    #[serde(default, deserialize_with = "crate::de::null_default")]
    pub size: String,
}
