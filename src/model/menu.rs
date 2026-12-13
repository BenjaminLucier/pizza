//! A store's menu: what you can order, what it costs, and the toppings that go on it.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::model::{Money, ServiceMethod};

/// A store's menu. Menus differ between stores, so read the one for the store you order from.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub(crate) struct Menu {
    /// Everything you can order.
    pub(crate) items: Vec<MenuItem>,
    /// Toppings by group. An item's `topping_group` names the group that goes on it.
    pub(crate) toppings: BTreeMap<String, Vec<Topping>>,
    pub(crate) coupons: Vec<Coupon>,
}

/// Something you can put in an order, such as Domino's `14SCREEN`, a large hand-tossed pizza.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub(crate) struct MenuItem {
    /// The code an order uses.
    pub(crate) code: String,
    /// Its name, with its size.
    pub(crate) name: String,
    /// What kind of thing it is, such as `Pizza` or `Wings`.
    pub(crate) category: String,
    /// The menu price, before toppings, coupons and tax.
    pub(crate) price: Money,
    /// Which group of toppings goes on it, if any.
    pub(crate) topping_group: Option<String>,
    /// The codes of the toppings it comes with, such as sauce and cheese on a pizza. An order
    /// keeps them unless it takes one off.
    pub(crate) default_toppings: Vec<String>,
}

/// A topping, sauce or side that can go on an item.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub(crate) struct Topping {
    /// The code an order uses, such as Domino's `P` for pepperoni.
    pub(crate) code: String,
    pub(crate) name: String,
}

/// A coupon you can add to an order.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub(crate) struct Coupon {
    pub(crate) code: String,
    /// What it gets you.
    pub(crate) name: String,
    /// Its price, if it has a fixed one.
    pub(crate) price: Option<Money>,
    /// How the order must be served for it to apply. Empty when the chain doesn't say.
    pub(crate) service_methods: Vec<ServiceMethod>,
    /// It can't be combined with any other coupon.
    pub(crate) exclusive: bool,
    /// Codes of the coupons it can't be combined with.
    pub(crate) not_combinable_with: Vec<String>,
}

impl Coupon {
    /// Whether it can apply to an order served this way.
    pub(crate) fn allows(&self, method: ServiceMethod) -> bool {
        self.service_methods.is_empty() || self.service_methods.contains(&method)
    }

    /// Whether an order can have both coupons.
    pub(crate) fn combines_with(&self, other: &Coupon) -> bool {
        let refuses = |a: &Coupon, b: &Coupon| {
            a.not_combinable_with
                .iter()
                .any(|code| code.eq_ignore_ascii_case(&b.code))
        };
        !self.exclusive && !other.exclusive && !refuses(self, other) && !refuses(other, self)
    }
}

impl Menu {
    /// The item with this code, matched without regard to case.
    pub(crate) fn item(&self, code: &str) -> Option<&MenuItem> {
        self.items
            .iter()
            .find(|item| item.code.eq_ignore_ascii_case(code))
    }

    /// The toppings that can go on an item.
    pub(crate) fn toppings_for(&self, item: &MenuItem) -> &[Topping] {
        item.topping_group
            .as_ref()
            .and_then(|g| self.toppings.get(g))
            .map_or(&[], Vec::as_slice)
    }

    /// Items whose code, name or category contains every word of the query, cheapest first.
    pub(crate) fn search(&self, query: &str) -> Vec<&MenuItem> {
        let words = words(query);
        let mut found: Vec<&MenuItem> = self
            .items
            .iter()
            .filter(|item| matches(&words, &[&item.code, &item.name, &item.category]))
            .collect();
        found.sort_by(|a, b| a.price.cmp(&b.price).then_with(|| a.code.cmp(&b.code)));
        found
    }

    /// Coupons whose code or name contains every word of the query.
    pub(crate) fn search_coupons(&self, query: &str) -> Vec<&Coupon> {
        let words = words(query);
        self.coupons
            .iter()
            .filter(|c| matches(&words, &[&c.code, &c.name]))
            .collect()
    }
}

fn words(query: &str) -> Vec<String> {
    query.split_whitespace().map(str::to_lowercase).collect()
}

fn matches(words: &[String], fields: &[&str]) -> bool {
    let haystack = fields.join(" ").to_lowercase();
    words.iter().all(|word| haystack.contains(word.as_str()))
}

#[cfg(test)]
mod tests {
    use super::{Coupon, Menu, MenuItem, Money, ServiceMethod, Topping};

    fn menu() -> Menu {
        let item = |code: &str, name: &str, cents| MenuItem {
            code: code.into(),
            name: name.into(),
            category: "Pizza".into(),
            price: Money::from_cents(cents),
            topping_group: Some("Pizza".into()),
            default_toppings: vec!["X".into(), "C".into()],
        };
        Menu {
            items: vec![
                item("14SCREEN", "Large (14\") Hand Tossed Pizza", 1999),
                item("10SCREEN", "Small (10\") Hand Tossed Pizza", 1199),
                item("14THIN", "Large (14\") Thin Pizza", 1999),
            ],
            toppings: [(
                "Pizza".into(),
                vec![Topping {
                    code: "P".into(),
                    name: "Pepperoni".into(),
                }],
            )]
            .into(),
            coupons: Vec::new(),
        }
    }

    #[test]
    fn search_needs_every_word_and_puts_the_cheapest_first() {
        let menu = menu();
        let codes: Vec<&str> = menu
            .search("hand tossed")
            .iter()
            .map(|item| item.code.as_str())
            .collect();
        assert_eq!(codes, ["10SCREEN", "14SCREEN"]);
        assert_eq!(menu.search("large thin").len(), 1);
        assert_eq!(menu.search("").len(), 3);
    }

    #[test]
    fn items_and_their_toppings_are_found_without_regard_to_case() {
        let menu = menu();
        let item = menu.item("14screen").unwrap();
        assert_eq!(menu.toppings_for(item)[0].name, "Pepperoni");
        assert!(menu.item("nope").is_none());
    }

    #[test]
    fn coupons_say_how_they_are_served_and_what_they_combine_with() {
        let coupon = |code: &str| Coupon {
            code: code.into(),
            ..Coupon::default()
        };
        let carryout_only = Coupon {
            service_methods: vec![ServiceMethod::Carryout],
            not_combinable_with: vec!["2013".into()],
            ..coupon("5195")
        };
        assert!(carryout_only.allows(ServiceMethod::Carryout));
        assert!(!carryout_only.allows(ServiceMethod::Delivery));
        assert!(
            coupon("9193").allows(ServiceMethod::Delivery),
            "unknown means any"
        );

        assert!(!carryout_only.combines_with(&coupon("2013")));
        assert!(
            !coupon("2013").combines_with(&carryout_only),
            "either side can refuse"
        );
        assert!(carryout_only.combines_with(&coupon("9193")));
        let exclusive = Coupon {
            exclusive: true,
            ..coupon("1126")
        };
        assert!(!exclusive.combines_with(&coupon("9193")));
        assert!(!coupon("9193").combines_with(&exclusive));
    }
}
