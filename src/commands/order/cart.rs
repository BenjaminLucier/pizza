//! The cart behind `pizza order` without `--item`: the items, coupons and notes being put
//! together, held in memory while the command runs and never saved.
//!
//! Everything here is plain data, so it's tested without a terminal; `build` asks the questions.

use std::collections::BTreeMap;

use clap::ValueEnum;

use crate::model::{Amount, Country, Coupon, Item, Menu, MenuItem, Order, Portion, ServiceMethod};

/// What's in the cart.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Cart {
    pub(crate) items: Vec<Item>,
    /// Coupon codes, in the order they were added.
    pub(crate) coupons: Vec<String>,
    /// Notes for the driver.
    pub(crate) notes: String,
}

impl Cart {
    /// The order with the cart's contents, for everything else taken from `base`.
    pub(crate) fn order(&self, base: &Order) -> Order {
        Order {
            items: self.items.clone(),
            coupons: self.coupons.clone(),
            instructions: self.notes.clone(),
            ..base.clone()
        }
    }

    /// The `pizza order` command that orders the same thing, to run again or put in a script.
    /// `address` and `country` are the ones given for this order in place of the config file's.
    pub(crate) fn command(
        &self,
        order: &Order,
        address: Option<&str>,
        country: Option<Country>,
    ) -> String {
        let mut words = vec!["pizza order".to_owned()];
        if let Some(country) = country.and_then(|c| c.to_possible_value()) {
            words.push(format!("--country {}", country.get_name()));
        }
        words.push(format!("--store {}", quote(&order.store_id)));
        match (order.service_method, address) {
            (ServiceMethod::Carryout, _) => words.push("--carryout".into()),
            (ServiceMethod::Delivery, Some(address)) => {
                words.push(format!("--address {}", quote(address)));
            }
            (ServiceMethod::Delivery, None) => {}
        }
        for item in &self.items {
            words.push(format!("--item {}", quote(&item.to_string())));
        }
        for coupon in &self.coupons {
            words.push(format!("--coupon {}", quote(coupon)));
        }
        if !self.notes.trim().is_empty() {
            words.push(format!("--notes {}", quote(self.notes.trim())));
        }
        if let Some(at) = order.at {
            words.push(format!(
                "--at {}",
                quote(&at.strftime("%Y-%m-%d %H:%M").to_string())
            ));
        }
        words.join(" ")
    }
}

/// A word for the shell: as it is when that's safe, else in single quotes.
fn quote(text: &str) -> String {
    let plain = !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_.:/@%+=".contains(c));
    if plain {
        text.to_owned()
    } else {
        format!("'{}'", text.replace('\'', r"'\''"))
    }
}

/// The topping changes for an item whose topping list is ticked as `ticked`: a ticked topping it
/// doesn't come with is added, an unticked one it comes with is taken off, and the rest are left
/// to the store. `kept` holds amounts and halves already chosen, which ticked toppings keep.
pub(crate) fn toppings(
    item: &MenuItem,
    ticked: &[String],
    kept: &BTreeMap<String, (Amount, Portion)>,
) -> BTreeMap<String, (Amount, Portion)> {
    let comes_with = |code: &str| item.default_toppings.iter().any(|d| d == code);
    let mut changes = BTreeMap::new();
    for code in ticked {
        match kept.get(code) {
            Some(&(amount, portion)) if amount != Amount::None => {
                changes.insert(code.clone(), (amount, portion));
            }
            _ if !comes_with(code) => {
                changes.insert(code.clone(), (Amount::Normal, Portion::Whole));
            }
            _ => {}
        }
    }
    for code in &item.default_toppings {
        if !ticked.contains(code) {
            changes.insert(code.clone(), (Amount::None, Portion::Whole));
        }
    }
    // A topping it comes with, at the normal amount on the whole of it, is no change at all.
    changes.retain(|code, &mut choice| {
        !(comes_with(code) && choice == (Amount::Normal, Portion::Whole))
    });
    changes
}

/// The toppings to show ticked for an item in the cart: the ones it comes with that aren't taken
/// off, and the ones added.
pub(crate) fn ticked(
    item: &MenuItem,
    changes: &BTreeMap<String, (Amount, Portion)>,
) -> Vec<String> {
    let mut ticked: Vec<String> = item
        .default_toppings
        .iter()
        .filter(|code| changes.get(*code).is_none_or(|(a, _)| *a != Amount::None))
        .cloned()
        .collect();
    for (code, (amount, _)) in changes {
        if *amount != Amount::None && !ticked.contains(code) {
            ticked.push(code.clone());
        }
    }
    ticked
}

/// The coupons that could go on an order served this way: those already in the cart, whether or
/// not the menu lists them, then the store's coupons for it.
pub(crate) fn coupons_for(menu: &Menu, method: ServiceMethod, chosen: &[String]) -> Vec<Coupon> {
    let is_chosen = |c: &Coupon| chosen.iter().any(|code| code.eq_ignore_ascii_case(&c.code));
    let listed = |code: &str| {
        menu.coupons
            .iter()
            .any(|c| c.code.eq_ignore_ascii_case(code))
    };
    let unlisted = chosen
        .iter()
        .filter(|code| !listed(code))
        .map(|code| Coupon {
            code: code.clone(),
            name: "not on this store's menu".into(),
            ..Coupon::default()
        });
    let mut coupons: Vec<Coupon> = menu
        .coupons
        .iter()
        .filter(|c| c.allows(method) || is_chosen(c))
        .cloned()
        .chain(unlisted)
        .collect();
    coupons.sort_by_key(|c| (!is_chosen(c), c.price.is_none(), c.price, c.code.clone()));
    coupons
}

/// Why these coupons can't all go on one order, if they can't.
pub(crate) fn conflict(coupons: &[&Coupon]) -> Option<String> {
    for (i, a) in coupons.iter().enumerate() {
        for b in &coupons[i + 1..] {
            if !a.combines_with(b) {
                return Some(if a.exclusive || b.exclusive {
                    let only = if a.exclusive { a } else { b };
                    format!("coupon {} can't be combined with any other", only.code)
                } else {
                    format!("coupons {} and {} can't be combined", a.code, b.code)
                });
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::{Cart, conflict, coupons_for, quote, ticked, toppings};
    use crate::model::{
        Address, Amount, Country, Coupon, Customer, Item, Menu, MenuItem, Money, Order, Portion,
        ServiceMethod,
    };

    fn large() -> MenuItem {
        MenuItem {
            code: "14SCREEN".into(),
            name: "Large (14\") Hand Tossed Pizza".into(),
            default_toppings: vec!["X".into(), "C".into()],
            ..MenuItem::default()
        }
    }

    fn codes(list: &[&str]) -> Vec<String> {
        list.iter().map(|&c| c.to_owned()).collect()
    }

    #[test]
    fn leaving_the_toppings_an_item_comes_with_ticked_sends_nothing_about_them() {
        let changes = toppings(&large(), &codes(&["X", "C", "P"]), &BTreeMap::new());
        assert_eq!(
            changes,
            BTreeMap::from([("P".into(), (Amount::Normal, Portion::Whole))])
        );
    }

    #[test]
    fn unticking_a_topping_it_comes_with_takes_it_off() {
        let changes = toppings(&large(), &codes(&["X", "P"]), &BTreeMap::new());
        assert_eq!(changes["C"], (Amount::None, Portion::Whole));
        assert!(!changes.contains_key("X"));
    }

    #[test]
    fn amounts_and_halves_already_chosen_are_kept() {
        let kept = BTreeMap::from([
            ("P".into(), (Amount::Extra, Portion::Left)),
            ("C".into(), (Amount::Light, Portion::Whole)),
        ]);
        let changes = toppings(&large(), &codes(&["X", "C", "P"]), &kept);
        assert_eq!(changes["P"], (Amount::Extra, Portion::Left));
        assert_eq!(changes["C"], (Amount::Light, Portion::Whole));
    }

    #[test]
    fn the_ticked_list_reads_back_what_was_chosen() {
        let item = large();
        for ticks in [&["X", "C"][..], &["X", "P"], &["C", "P", "M"], &[]] {
            let changes = toppings(&item, &codes(ticks), &BTreeMap::new());
            let mut back = ticked(&item, &changes);
            back.sort();
            let mut want = codes(ticks);
            want.sort();
            assert_eq!(back, want, "{ticks:?}");
        }
    }

    fn coupon(code: &str, cents: Option<i64>) -> Coupon {
        Coupon {
            code: code.into(),
            price: cents.map(Money::from_cents),
            ..Coupon::default()
        }
    }

    #[test]
    fn coupons_are_those_for_the_service_method_with_the_chosen_ones_first() {
        let menu = Menu {
            coupons: vec![
                coupon("9193", Some(699)),
                Coupon {
                    service_methods: vec![ServiceMethod::Carryout],
                    ..coupon("5195", Some(799))
                },
                coupon("1126", None),
                coupon("3057", Some(1999)),
            ],
            ..Menu::default()
        };
        let coupons = coupons_for(&menu, ServiceMethod::Delivery, &codes(&["3057"]));
        let list: Vec<&str> = coupons.iter().map(|c| c.code.as_str()).collect();
        assert_eq!(list, ["3057", "9193", "1126"]);
    }

    #[test]
    fn a_chosen_coupon_the_list_would_leave_out_stays_on_it() {
        let menu = Menu {
            coupons: vec![
                coupon("9193", Some(699)),
                Coupon {
                    service_methods: vec![ServiceMethod::Carryout],
                    ..coupon("5195", Some(799))
                },
            ],
            ..Menu::default()
        };
        let chosen = codes(&["MAILED1", "5195"]);
        let coupons = coupons_for(&menu, ServiceMethod::Delivery, &chosen);
        let list: Vec<&str> = coupons.iter().map(|c| c.code.as_str()).collect();
        assert_eq!(list, ["5195", "MAILED1", "9193"]);
    }

    #[test]
    fn coupons_that_cant_go_together_say_why() {
        let a = coupon("9193", None);
        let b = Coupon {
            not_combinable_with: vec!["9193".into()],
            ..coupon("5198", None)
        };
        let only = Coupon {
            exclusive: true,
            ..coupon("1126", None)
        };
        assert_eq!(conflict(&[&a]), None);
        assert_eq!(
            conflict(&[&a, &b]).unwrap(),
            "coupons 9193 and 5198 can't be combined"
        );
        assert_eq!(
            conflict(&[&a, &only]).unwrap(),
            "coupon 1126 can't be combined with any other"
        );
    }

    #[test]
    fn the_cart_prints_the_command_that_orders_the_same_thing() {
        let base = Order {
            store_id: "7764".into(),
            service_method: ServiceMethod::Carryout,
            address: Address::default(),
            customer: Customer::default(),
            items: Vec::new(),
            coupons: Vec::new(),
            instructions: String::new(),
            at: None,
        };
        let cart = Cart {
            items: vec!["14SCREEN*2,C=none,P=extra@left".parse::<Item>().unwrap()],
            coupons: vec!["9193".into()],
            notes: "Ring twice, it's loud".into(),
        };
        assert_eq!(
            cart.command(&cart.order(&base), None, None),
            "pizza order --store 7764 --carryout --item '14SCREEN*2,C=none,P=extra@left' \
             --coupon 9193 --notes 'Ring twice, it'\\''s loud'"
        );
        assert_eq!(quote("14SCREEN"), "14SCREEN");
        assert_eq!(quote(""), "''");
    }

    #[test]
    fn the_command_keeps_the_address_and_country_given_for_this_order() {
        let base = Order {
            store_id: "10391".into(),
            service_method: ServiceMethod::Delivery,
            address: Address::default(),
            customer: Customer::default(),
            items: Vec::new(),
            coupons: Vec::new(),
            instructions: String::new(),
            at: None,
        };
        let cart = Cart {
            items: vec!["14SCREEN".parse::<Item>().unwrap()],
            ..Cart::default()
        };
        let address = "290 Bremner Blvd, Toronto, ON M5V 3L9";
        assert_eq!(
            cart.command(&cart.order(&base), Some(address), Some(Country::Canada)),
            "pizza order --country ca --store 10391 \
             --address '290 Bremner Blvd, Toronto, ON M5V 3L9' --item 14SCREEN"
        );
    }
}
