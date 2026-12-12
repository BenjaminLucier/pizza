//! Reading addresses, items and cards the way people type them.

use pizza::{Address, Amount, Card, CardBrand, Item, Market, Portion, ServiceMethod};

#[test]
fn addresses_read_with_or_without_a_comma_before_the_postal_code() {
    let a: Address = "222 2nd St, San Francisco, CA 94105".parse().unwrap();
    let b: Address = "222 2nd St, San Francisco, CA, 94105".parse().unwrap();
    assert_eq!(a, b);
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
fn nonsense_addresses_are_refused() {
    assert!(
        "just a street name with no city"
            .parse::<Address>()
            .is_err()
    );
    assert!("a, b, c, d, e".parse::<Address>().is_err());
}

#[test]
fn units_go_on_the_first_line() {
    let address = Address::new("222 2nd St", "San Francisco", "CA", "94105").with_unit("4B");
    assert_eq!(address.line1(), "222 2nd St #4B");
}

#[test]
fn items_read_quantity_toppings_amounts_and_halves() {
    let item: Item = "14SCREEN*2, P=extra, M@left, X=none".parse().unwrap();
    assert_eq!(item.code, "14SCREEN");
    assert_eq!(item.quantity, 2);
    assert_eq!(item.toppings["P"], (Amount::Extra, Portion::Whole));
    assert_eq!(item.toppings["M"], (Amount::Normal, Portion::Left));
    assert_eq!(item.toppings["X"], (Amount::None, Portion::Whole));
}

#[test]
fn items_print_back_the_way_they_are_typed() {
    let item: Item = "14SCREEN*2,M@left,P=extra".parse().unwrap();
    assert_eq!(item.to_string().parse::<Item>().unwrap(), item);
}

#[test]
fn bad_items_say_what_is_wrong() {
    assert!("".parse::<Item>().is_err());
    assert!("14SCREEN*0".parse::<Item>().is_err());
    assert!(
        "14SCREEN,P=lots"
            .parse::<Item>()
            .unwrap_err()
            .to_string()
            .contains("lots")
    );
    assert!("14SCREEN,P@middle".parse::<Item>().is_err());
}

#[test]
fn cards_know_their_brand_and_hide_their_number() {
    let cases = [
        ("4111111111111111", CardBrand::Visa),
        ("5555555555554444", CardBrand::Mastercard),
        ("2223003122003222", CardBrand::Mastercard),
        ("378282246310005", CardBrand::Amex),
        ("6011111111111117", CardBrand::Discover),
    ];
    for (number, brand) in cases {
        let card = Card::new(number, "01/31", "1234", "94105").unwrap();
        assert_eq!(card.brand(), brand, "{number}");
        let debug = format!("{card:?}");
        assert!(
            !debug.contains(&number[..8]),
            "Debug leaks the number: {debug}"
        );
    }
}

#[test]
fn bad_cards_are_refused_before_anything_is_sent() {
    assert!(
        Card::new("4111111111111112", "01/31", "123", "94105").is_err(),
        "checksum"
    );
    assert!(
        Card::new("4111111111111111", "13/31", "123", "94105").is_err(),
        "month"
    );
    assert!(
        Card::new("4111111111111111", "01/31", "12", "94105").is_err(),
        "cvv"
    );
    assert!(
        Card::new("3530111333300000", "01/31", "123", "94105").is_err(),
        "JCB"
    );
}

#[test]
fn markets_and_methods_read_from_words() {
    assert_eq!("CA".parse::<Market>().unwrap(), Market::Canada);
    assert_eq!(
        "pickup".parse::<ServiceMethod>().unwrap(),
        ServiceMethod::Carryout
    );
    assert!("mars".parse::<Market>().is_err());
}
