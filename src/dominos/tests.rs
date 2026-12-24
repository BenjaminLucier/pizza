//! Domino's against a mock server that replays real responses (`tests/fixtures/dominos`).

use serde_json::{Value, json};
use wiremock::matchers::{body_partial_json, header, method, path, query_param};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

use super::Dominos;
use crate::chain::{Endpoints, Menus, Orders, Quote, Stores, Tracker};
use crate::error::Error;
use crate::model::{Address, Card, Country, Customer, Money, Order, Payment, ServiceMethod, Stage};

fn fixture(name: &str) -> Value {
    let path = format!(
        "{}/tests/fixtures/dominos/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

async fn mock() -> (MockServer, Dominos) {
    mock_in(Country::UnitedStates).await
}

async fn mock_in(country: Country) -> (MockServer, Dominos) {
    let server = MockServer::start().await;
    let endpoints = Endpoints {
        api: Some(server.uri().parse().unwrap()),
        tracker: Some(format!("{}/tracker/", server.uri()).parse().unwrap()),
    };
    let dominos = Dominos::new(country, &endpoints).unwrap();
    (server, dominos)
}

fn order(customer: Customer) -> Order {
    Order {
        store_id: "7764".into(),
        service_method: ServiceMethod::Carryout,
        address: "222 2nd St, San Francisco, CA 94105"
            .parse::<Address>()
            .unwrap(),
        customer,
        items: vec!["14SCREEN,P=extra@left".parse().unwrap()],
        coupons: Vec::new(),
        instructions: String::new(),
        at: None,
    }
}

fn ada() -> Customer {
    Customer::new("Ada Lovelace", "ada@example.com", "(415) 555-0100")
}

async fn mount_price(server: &MockServer) {
    Mock::given(path("/power/price-order"))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("price-order.json")))
        .mount(server)
        .await;
}

fn sent_to(requests: &[Request], route: &str) -> Option<Value> {
    let request = requests.iter().find(|r| r.url.path() == route)?;
    Some(serde_json::from_slice(&request.body).unwrap())
}

#[tokio::test]
async fn finds_stores_and_normalizes_the_address() {
    let (server, dominos) = mock().await;
    Mock::given(method("GET"))
        .and(path("/power/store-locator"))
        .and(query_param("s", "222 2nd St"))
        .and(query_param("c", "San Francisco, CA 94105"))
        .and(query_param("type", "Delivery"))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("store-locator.json")))
        .mount(&server)
        .await;

    let address: Address = "222 2nd St, San Francisco, CA 94105".parse().unwrap();
    let search = dominos
        .find_stores(&address, ServiceMethod::Delivery)
        .await
        .unwrap();

    assert_eq!(search.address.postal_code, "94105-3106");
    assert_eq!(search.stores.len(), 15);
    let nearest = &search.stores[0];
    assert_eq!(nearest.id, "7764");
    assert!(nearest.open);
    assert!(nearest.wait.is_some());
    assert_eq!(nearest.address, "728 Geary St., San Francisco, CA 94109");
}

#[tokio::test]
async fn refuses_store_ids_that_would_change_the_url() {
    let (server, dominos) = mock().await;
    assert!(matches!(
        dominos.menu("../../evil").await,
        Err(Error::Invalid(_))
    ));
    let mut sneaky = order(ada());
    sneaky.store_id = "7764/../x".into();
    assert!(matches!(
        dominos.price(&sneaky).await,
        Err(Error::Invalid(_))
    ));
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn reads_the_menu_into_items_toppings_and_coupons() {
    let (server, dominos) = mock().await;
    Mock::given(path("/power/store/7764/menu"))
        .and(query_param("structured", "true"))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("menu.json")))
        .mount(&server)
        .await;

    let menu = dominos.menu("7764").await.unwrap();
    let large = menu.item("14screen").unwrap();
    assert_eq!(large.code, "14SCREEN");
    assert!(large.price > Money::ZERO);
    assert!(
        menu.search("large hand tossed")
            .iter()
            .any(|i| i.code == "14SCREEN")
    );
    let toppings = menu.toppings_for(large);
    assert!(
        toppings
            .iter()
            .any(|t| t.code == "P" && t.name == "Pepperoni")
    );
    assert_ne!(menu.coupons.len(), 0, "the fixture menu has coupons");
}

#[tokio::test]
async fn prices_an_order_with_the_payload_domino_s_expects() {
    let (server, dominos) = mock().await;
    Mock::given(method("POST"))
        .and(path("/power/price-order"))
        .and(body_partial_json(json!({ "Order": {
            "StoreID": "7764",
            "ServiceMethod": "Carryout",
            "Phone": "4155550100",
            "FirstName": "Ada",
            "SourceOrganizationURI": "order.dominos.com",
            "Products": [{ "Code": "14SCREEN", "Qty": 1, "Options": { "P": { "1/2": "1.5" } } }],
        }})))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("price-order.json")))
        .expect(1)
        .mount(&server)
        .await;

    let quote = dominos.price(&order(ada())).await.unwrap();
    let receipt = quote.receipt();
    assert_eq!(receipt.total, Money::from_cents(2171));
    assert_eq!(receipt.tax, Money::from_cents(172));
    assert_eq!(receipt.currency, "USD");
    assert_eq!(receipt.lines[0].name, "Large (14\") Hand Tossed Pizza");
    assert_eq!(receipt.estimated_wait_minutes.as_deref(), Some("10-20"));
}

#[tokio::test]
async fn an_answer_without_a_total_is_an_error_not_a_free_order() {
    let mut no_total = fixture("price-order.json");
    no_total["Order"]["Amounts"]
        .as_object_mut()
        .unwrap()
        .remove("Customer");
    let mut null_total = fixture("price-order.json");
    null_total["Order"]["Amounts"]["Customer"] = Value::Null;
    let mut no_amounts = fixture("price-order.json");
    no_amounts["Order"]["Amounts"] = Value::Null;
    for body in [no_total, null_total, no_amounts, json!({ "Status": 0 })] {
        let (server, dominos) = mock().await;
        Mock::given(path("/power/price-order"))
            .respond_with(ResponseTemplate::new(200).set_body_json(body))
            .mount(&server)
            .await;
        let priced = dominos.price(&order(ada())).await;
        assert!(matches!(priced, Err(Error::Decode { .. })), "{priced:?}");
    }
}

#[tokio::test]
async fn a_refusal_names_domino_s_codes_without_its_bookkeeping() {
    let (server, dominos) = mock().await;
    let refusal = json!({
        "Status": -1,
        "StatusItems": [{ "Code": "Failure" }],
        "Order": {
            "Status": -1,
            "StatusItems": [
                { "Code": "AutoAddedOrderId" },
                { "Code": "PriceInformationRemoved" },
                { "Code": "ServiceMethodNotAllowed" },
            ],
            "Products": [],
        }
    });
    Mock::given(path("/power/price-order"))
        .respond_with(ResponseTemplate::new(200).set_body_json(refusal))
        .mount(&server)
        .await;

    match dominos.price(&order(ada())).await {
        Err(Error::Rejected { chain, codes }) => {
            assert_eq!(chain, "Domino's");
            assert_eq!(codes, ["ServiceMethodNotAllowed"]);
        }
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[tokio::test]
async fn every_request_names_the_market_so_canadian_stores_can_be_reached() {
    let (server, dominos) = mock_in(Country::Canada).await;
    Mock::given(path("/power/price-order"))
        .and(header("dpz-market", "CANADA"))
        .and(body_partial_json(
            json!({ "Order": { "SourceOrganizationURI": "order.dominos.ca" } }),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("price-order.json")))
        .expect(1)
        .mount(&server)
        .await;

    dominos.price(&order(ada())).await.unwrap();
}

#[tokio::test]
async fn the_delivery_fee_is_not_counted_again_as_a_surcharge() {
    let (server, dominos) = mock().await;
    let mut body = fixture("price-order.json");
    body["Order"]["Amounts"]["DeliveryFee"] = json!(5.99);
    body["Order"]["Amounts"]["Surcharge"] = json!(6.99);
    Mock::given(path("/power/price-order"))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(&server)
        .await;

    let quote = dominos.price(&order(ada())).await.unwrap();
    assert_eq!(quote.receipt().delivery_fee, Money::from_cents(599));
    assert_eq!(quote.receipt().surcharge, Money::from_cents(100));
}

#[tokio::test]
async fn a_closed_store_is_its_own_error() {
    let (server, dominos) = mock().await;
    let refusal = json!({
        "Status": -1,
        "Order": {
            "Status": -1,
            "StatusItems": [{ "Code": "ServiceMethodNotAllowed" }, { "Code": "StoreClosed" }],
        }
    });
    Mock::given(path("/power/price-order"))
        .respond_with(ResponseTemplate::new(200).set_body_json(refusal))
        .mount(&server)
        .await;

    let error = dominos.price(&order(ada())).await.unwrap_err();
    assert!(matches!(error, Error::StoreClosed { .. }), "{error:?}");
    assert!(error.to_string().contains("--at"), "{error}");
}

#[tokio::test]
async fn a_store_whose_till_is_offline_says_so_rather_than_closed() {
    let (server, dominos) = mock().await;
    let refusal = json!({
        "Status": -1,
        "Order": {
            "Status": -1,
            "StatusItems": [{ "Code": "StoreConnectionError" }, { "Code": "StoreClosed" }],
        }
    });
    Mock::given(path("/power/price-order"))
        .respond_with(ResponseTemplate::new(200).set_body_json(refusal))
        .mount(&server)
        .await;

    let error = dominos.price(&order(ada())).await.unwrap_err();
    assert!(matches!(error, Error::StoreUnreachable { .. }), "{error:?}");
}

/// Domino's prices a carryout order for a closed store, then would refuse to place it.
fn priced_while_closed() -> Value {
    let mut body = fixture("price-order.json");
    body["Order"]["StatusItems"] =
        json!([{ "Code": "AutoAddedOrderId" }, { "Code": "StoreClosed" }]);
    body
}

#[tokio::test]
async fn priced_while_closed_is_refused_unless_it_is_for_later() {
    let (server, dominos) = mock().await;
    Mock::given(path("/power/price-order"))
        .respond_with(ResponseTemplate::new(200).set_body_json(priced_while_closed()))
        .mount(&server)
        .await;

    let now = dominos.price(&order(ada())).await;
    assert!(matches!(now, Err(Error::StoreClosed { .. })), "{now:?}");

    let mut later = order(ada());
    later.at = Some(jiff::civil::date(2026, 12, 24).at(18, 30, 0, 0));
    let quote = dominos.price(&later).await.unwrap();
    assert_eq!(quote.receipt().total, Money::from_cents(2171));
    assert!(quote.receipt().notes.contains(&"StoreClosed".to_owned()));

    let requests = server.received_requests().await.unwrap();
    let sent = sent_to(&requests, "/power/price-order").unwrap();
    assert!(
        sent["Order"].get("FutureOrderTime").is_none(),
        "the first was for now"
    );
    let sent: Value = requests.last().unwrap().body_json().unwrap();
    assert_eq!(sent["Order"]["FutureOrderTime"], "2026-12-24 18:30:00");
}

#[tokio::test]
async fn checks_the_order_before_sending_anything() {
    let (server, dominos) = mock().await;
    let mut empty = order(ada());
    empty.items.clear();
    assert!(matches!(
        dominos.price(&empty).await,
        Err(Error::Invalid(_))
    ));
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn places_exactly_the_priced_order_with_a_card_and_tip() {
    let (server, dominos) = mock().await;
    mount_price(&server).await;
    Mock::given(method("POST"))
        .and(path("/power/place-order"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "Status": 0,
            "Order": { "Status": 0, "OrderID": "ExampleOrderId00001", "EstimatedWaitMinutes": "10-20" }
        })))
        .expect(1)
        .mount(&server)
        .await;

    let mut quote = dominos.price(&order(ada())).await.unwrap();
    // The fixture was priced without a customer; fill in what placing needs.
    for (key, value) in [
        ("FirstName", "Ada"),
        ("LastName", "Lovelace"),
        ("Phone", "4155550100"),
    ] {
        quote.order[key] = value.into();
    }
    let card = Card::new(
        "4111 1111 1111 1111",
        "12/30",
        "123",
        "94105",
        jiff::civil::date(2026, 12, 23),
    )
    .unwrap();
    let payment = Payment::Card(card.with_tip(Money::from_cents(500)));
    let placed = dominos.place(&quote, &payment).await.unwrap();
    assert_eq!(placed.order_id, "ExampleOrderId00001");
    assert_eq!(placed.total, Money::from_cents(2671));

    let sent = sent_to(
        &server.received_requests().await.unwrap(),
        "/power/place-order",
    )
    .unwrap();
    let paid = &sent["Order"]["Payments"][0];
    assert_eq!(paid["Type"], "CreditCard");
    assert_eq!(paid["CardType"], "VISA");
    assert_eq!(paid["Expiration"], "1230");
    assert_eq!(paid["Amount"], 26.71);
    assert_eq!(paid["TipAmount"], 5.0);
    // The priced order goes back untouched apart from the payment.
    assert_eq!(
        sent["Order"]["Amounts"],
        fixture("price-order.json")["Order"]["Amounts"]
    );
}

#[tokio::test]
async fn an_answer_without_an_order_id_is_not_a_placed_order() {
    let (server, dominos) = mock().await;
    let mut priced = fixture("price-order.json");
    for (key, value) in [
        ("FirstName", "Ada"),
        ("LastName", "Lovelace"),
        ("Phone", "4155550100"),
    ] {
        priced["Order"][key] = value.into();
    }
    Mock::given(path("/power/price-order"))
        .respond_with(ResponseTemplate::new(200).set_body_json(priced))
        .mount(&server)
        .await;
    Mock::given(path("/power/place-order"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({})))
        .mount(&server)
        .await;

    let quote = dominos.price(&order(ada())).await.unwrap();
    let error = dominos.place(&quote, &Payment::Cash).await.unwrap_err();
    assert!(matches!(error, Error::Decode { .. }), "{error:?}");
    assert!(error.may_have_ordered());
}

#[tokio::test]
async fn will_not_place_without_a_name_and_phone() {
    let (server, dominos) = mock().await;
    mount_price(&server).await;
    // The recorded price response has no customer in it.
    let quote = dominos.price(&order(ada())).await.unwrap();
    let error = dominos.place(&quote, &Payment::Cash).await.unwrap_err();
    assert!(error.to_string().contains("first name"), "{error}");
    let requests = server.received_requests().await.unwrap();
    assert!(sent_to(&requests, "/power/place-order").is_none());
}

#[test]
fn each_country_uses_its_own_tracker() {
    let tracker = |country| {
        let dominos = Dominos::new(country, &Endpoints::default()).unwrap();
        dominos.tracker.host_str().unwrap().to_owned()
    };
    assert_eq!(tracker(Country::UnitedStates), "tracker.dominos.com");
    assert_eq!(tracker(Country::Canada), "api.dominos.ca");
}

#[tokio::test]
async fn tracks_orders_by_phone() {
    let (server, dominos) = mock().await;
    Mock::given(path("/tracker/v2/orders"))
        .and(query_param("phonenumber", "4155550100"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([
            { "Actions": { "Track": "orders/7764/2026-12-11/42" } }
        ])))
        .mount(&server)
        .await;
    Mock::given(path("/tracker/orders/7764/2026-12-11/42"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "StoreID": "7764",
            "OrderStatus": "Bake",
            "OrderDescription": "1 Large (14\") Hand Tossed Pizza",
            "DriverName": null
        })))
        .mount(&server)
        .await;

    let orders = dominos.track("415-555-0100").await.unwrap();
    assert_eq!(orders[0].status, "Bake");
    assert_eq!(orders[0].stage, Some(Stage::Baking));
    assert_eq!(orders[0].driver, None);
}

#[tokio::test]
async fn the_tracker_cannot_send_requests_elsewhere() {
    let (server, dominos) = mock().await;
    Mock::given(path("/tracker/v2/orders"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([
            { "Actions": { "Track": "https://example.com/steal" } }
        ])))
        .mount(&server)
        .await;
    assert!(matches!(
        dominos.track("4155550100").await,
        Err(Error::Invalid(_))
    ));
}

#[tokio::test]
async fn errors_leave_out_what_was_looked_up() {
    let (server, dominos) = mock().await;
    Mock::given(path("/tracker/v2/orders"))
        .respond_with(ResponseTemplate::new(500))
        .mount(&server)
        .await;
    let refused = dominos.track("4155550100").await.unwrap_err();
    assert!(matches!(refused, Error::Status { .. }), "{refused:?}");

    let nobody = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let endpoints = Endpoints {
        api: None,
        tracker: Some(format!("http://{nobody}/").parse().unwrap()),
    };
    let unreachable = Dominos::new(Country::UnitedStates, &endpoints).unwrap();
    let lost = unreachable.track("4155550100").await.unwrap_err();
    assert!(matches!(lost, Error::Http { .. }), "{lost:?}");

    for error in [refused, lost] {
        let text = format!("{:#}", anyhow::Error::from(error));
        assert!(!text.contains("4155550100"), "{text}");
        assert!(
            text.matches("error sending request").count() <= 1,
            "said twice: {text}"
        );
    }
}

#[tokio::test]
async fn no_tracked_orders_is_not_found() {
    let (server, dominos) = mock().await;
    Mock::given(path("/tracker/v2/orders"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([])))
        .mount(&server)
        .await;
    assert!(matches!(
        dominos.track("4155550100").await,
        Err(Error::NotFound(_))
    ));
}

#[tokio::test]
async fn reads_the_toppings_an_item_comes_with_and_what_coupons_allow() {
    let (server, dominos) = mock().await;
    Mock::given(path("/power/store/7764/menu"))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("menu.json")))
        .mount(&server)
        .await;

    let menu = dominos.menu("7764").await.unwrap();
    // Sauce, cheese and garlic seasoning (`X=1,C=1,GOB=1`).
    assert_eq!(
        menu.item("14SCREEN").unwrap().default_toppings,
        ["X", "C", "GOB"]
    );

    let coupon = |code: &str| menu.coupons.iter().find(|c| c.code == code).unwrap();
    let whole_order = coupon("1126");
    assert!(whole_order.exclusive);
    assert!(whole_order.allows(ServiceMethod::Delivery));
    let pickup = coupon("5195");
    assert!(!pickup.exclusive);
    assert!(pickup.allows(ServiceMethod::Carryout));
    assert!(!pickup.allows(ServiceMethod::Delivery));
    assert!(pickup.not_combinable_with.iter().any(|c| c == "2013"));
}

#[tokio::test]
async fn a_priced_order_says_what_the_store_will_make_and_which_coupons_applied() {
    for (fixture_name, applied) in [
        ("price-order-coupon-applied.json", true),
        ("price-order-coupon-unfulfilled.json", false),
    ] {
        let (server, dominos) = mock().await;
        Mock::given(path("/power/price-order"))
            .respond_with(ResponseTemplate::new(200).set_body_json(fixture(fixture_name)))
            .mount(&server)
            .await;

        let quote = dominos.price(&order(ada())).await.unwrap();
        let receipt = quote.receipt();
        // An unfulfilled coupon adds a placeholder line with no code; it isn't an item.
        assert_eq!(receipt.lines.len(), 1, "{fixture_name}");
        assert_eq!(
            receipt.lines[0].description.as_deref(),
            Some("Pepperoni, No Cheese, Robust Inspired Tomato Sauce, Garlic Crust Seasoning")
        );
        assert_eq!(receipt.coupons.len(), 1);
        assert_eq!(receipt.coupons[0].applied, applied, "{fixture_name}");
        // The outcome isn't repeated as a note from the store.
        assert!(
            receipt
                .notes
                .iter()
                .all(|n| !n.contains("Fulfilled") && !n.contains("Unfulfilled")),
            "{:?}",
            receipt.notes
        );
    }
}
