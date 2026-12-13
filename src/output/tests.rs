//! What people see: the tables and lines, with and without their styles.

use super::*;
use crate::model::{Address, CouponOutcome, ReceiptLine, Store, WaitTime};

/// The text as it reads in a pipe, a log or under `NO_COLOR`.
fn plain(text: &str) -> String {
    anstream::adapter::strip_str(text).to_string()
}

fn search() -> StoreSearch {
    let store = |id: &str, open, wait, distance, address: &str| Store {
        id: id.into(),
        address: address.into(),
        phone: String::new(),
        open,
        distance,
        wait,
    };
    StoreSearch {
        address: Address::default(),
        stores: vec![
            store(
                "7764",
                true,
                Some(WaitTime { min: 18, max: 33 }),
                Some(1.04),
                "728 Geary St., San Francisco, CA 94109",
            ),
            store("8134", false, None, None, "320 Bayshore Blvd."),
        ],
    }
}

#[test]
fn stores_line_up_in_columns_under_a_header() {
    let text = plain(&stores_table(&search(), Country::UnitedStates));
    let lines: Vec<_> = text.lines().collect();
    assert_eq!(lines.len(), 3, "{text}");
    assert!(lines[0].starts_with("Store  Status"), "{text}");
    assert!(lines[1].starts_with("7764   open    18-33 min    1.0 mi  728 Geary St."));
    assert!(lines[2].starts_with("8134   closed"), "{text}");
    // Every row's address starts in the same column.
    let column = lines[1].find("728").unwrap();
    assert_eq!(lines[2].find("320"), Some(column));
}

#[test]
fn a_stores_status_is_a_word_in_its_role() {
    let text = stores_table(&search(), Country::Canada);
    assert!(text.contains(&paint(GOOD, "open")));
    assert!(text.contains(&paint(WARN, "closed")));
    assert!(plain(&text).contains("1.0 km"));
}

#[test]
fn prices_are_right_aligned() {
    let item = |code: &str, cents, name: &str| MenuItem {
        code: code.into(),
        name: name.into(),
        price: Money::from_cents(cents),
        ..MenuItem::default()
    };
    let items = [
        item("14SCREEN", 1599, "Large (14\") Hand Tossed Pizza"),
        item("B8PCPT", 599, "Parmesan Bread Twists"),
    ];
    let text = plain(&menu_table(&items.iter().collect::<Vec<_>>()));
    let lines: Vec<_> = text.lines().collect();
    assert_eq!(lines[0].trim_end(), "Code      Price  Name");
    assert_eq!(lines[1], "14SCREEN  15.99  Large (14\") Hand Tossed Pizza");
    assert_eq!(lines[2], "B8PCPT     5.99  Parmesan Bread Twists");
}

#[test]
fn coupons_without_a_fixed_price_leave_it_blank() {
    let coupons = [
        Coupon {
            code: "9193".into(),
            name: "Mix and match".into(),
            price: Some(Money::from_cents(699)),
            ..Coupon::default()
        },
        Coupon {
            code: "8682".into(),
            name: "20% off".into(),
            price: None,
            ..Coupon::default()
        },
    ];
    let text = plain(&coupons_table(&coupons.iter().collect::<Vec<_>>()));
    assert!(text.contains("9193   6.99  Mix and match"), "{text}");
    assert!(text.contains("8682         20% off"), "{text}");
}

#[test]
fn toppings_list_code_and_name() {
    let toppings = [Topping {
        code: "P".into(),
        name: "Pepperoni".into(),
    }];
    let text = plain(&toppings_table(&toppings));
    assert_eq!(text.lines().nth(1), Some("P     Pepperoni"));
}

#[test]
fn a_receipt_shows_charges_that_arent_zero_and_the_total() {
    let receipt = Receipt {
        lines: vec![
            ReceiptLine {
                name: "Large (14\") Hand Tossed Pizza".into(),
                quantity: 2,
                amount: Money::from_cents(4998),
                description: Some("Pepperoni, No Cheese, Robust Inspired Tomato Sauce".into()),
                ..ReceiptLine::default()
            },
            ReceiptLine {
                name: "16-Piece Parmesan Bread Bites".into(),
                quantity: 1,
                amount: Money::from_cents(699),
                ..ReceiptLine::default()
            },
        ],
        discount: Money::from_cents(500),
        tax: Money::from_cents(491),
        total: Money::from_cents(5688),
        currency: "USD",
        estimated_wait_minutes: Some("9-19".into()),
        coupons: vec![
            CouponOutcome {
                code: "9193".into(),
                applied: true,
            },
            CouponOutcome {
                code: "3057".into(),
                applied: false,
            },
        ],
        notes: vec!["ServiceMethodNotAllowed".into()],
        ..Receipt::default()
    };
    let raw = receipt_text(&receipt);
    let text = plain(&raw);
    let lines: Vec<_> = text.lines().collect();
    assert_eq!(
        lines[0],
        "2 ×  Large (14\") Hand Tossed Pizza                 49.98"
    );
    assert_eq!(
        lines[1],
        "     Pepperoni, No Cheese, Robust Inspired Tomato"
    );
    assert_eq!(lines[2], "     Sauce");
    assert_eq!(
        lines[3],
        "1 ×  16-Piece Parmesan Bread Bites                  6.99"
    );
    assert_eq!(
        lines[4],
        "                                         Discount  -5.00"
    );
    assert_eq!(
        lines[5],
        "                                              Tax   4.91"
    );
    assert_eq!(
        lines[6],
        "                                      Total (USD)  56.88"
    );
    assert_eq!(lines[7], "Ready in about 9-19 minutes.");
    assert_eq!(lines[8], "✓ Coupon 9193 applied.");
    assert_eq!(
        lines[9],
        "! Coupon 3057 doesn't apply: the order doesn't have what it needs."
    );
    assert_eq!(lines[10], "! Note from the store: ServiceMethodNotAllowed");
    assert!(!text.contains("Delivery fee"));
    assert!(raw.contains(&paint(HEADING, "56.88")));
}

#[test]
fn a_placed_order_says_so_without_colour() {
    let placed = Placed {
        order_id: "ABC123".into(),
        total: Money::from_cents(2171),
        currency: "USD",
        estimated_wait_minutes: Some("20-30".into()),
    };
    assert_eq!(
        plain(&placed_text(&placed)),
        "\n✓ Ordered. Order ABC123 is on its way.\n  Total 21.71 USD.\n  About 20-30 minutes."
    );
}

#[test]
fn tracking_shows_the_stage_and_the_details_it_has() {
    let orders = [
        Tracking {
            status: "Bake".into(),
            stage: Some(Stage::Baking),
            description: Some("1 Large (14\") Hand Tossed Pizza".into()),
            estimated_wait_minutes: Some("23-38".into()),
            ..Tracking::default()
        },
        Tracking::default(),
    ];
    let raw = tracking_text(&orders);
    assert_eq!(
        plain(&raw),
        "[🍕🍕🍕··] Bake\n  1 Large (14\") Hand Tossed Pizza\n  Estimated: 23-38 minutes\nunknown"
    );
    assert!(raw.contains(&paint(ACCENT, "Bake")));

    let ready = Tracking {
        status: "Out the door".into(),
        stage: Some(Stage::Ready),
        driver: Some("Sam".into()),
        ..Tracking::default()
    };
    let raw = tracking_text(&[ready]);
    assert!(raw.contains(&paint(GOOD, "Out the door")));
    assert!(plain(&raw).ends_with("  Driver: Sam"));
}
