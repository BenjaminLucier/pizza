//! The client against a mock Domino's that replays real responses (`tests/fixtures`).

use pizza::{Address, Card, Client, Customer, Error, Item, Money, Order, Payment, ServiceMethod};
use serde_json::{Value, json};
use wiremock::matchers::{body_partial_json, method, path, query_param};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

fn fixture(name: &str) -> Value {
    let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

async fn mock() -> (MockServer, Client) {
    let server = MockServer::start().await;
    let client = Client::builder()
        .base_url(server.uri().parse().unwrap())
        .tracker_url(format!("{}/tracker/", server.uri()).parse().unwrap())
        .build();
    (server, client)
}

fn order() -> Order {
    Order::new("7764", ServiceMethod::Carryout)
        .address(
            "222 2nd St, San Francisco, CA 94105"
                .parse::<Address>()
                .unwrap(),
        )
        .customer(Customer::new(
            "Ada",
            "Lovelace",
            "ada@example.com",
            "(415) 555-0100",
        ))
        .item("14SCREEN,P=extra@left".parse::<Item>().unwrap())
}

#[tokio::test]
async fn finds_stores_and_normalizes_the_address() {
    let (server, client) = mock().await;
    Mock::given(method("GET"))
        .and(path("/power/store-locator"))
        .and(query_param("s", "222 2nd St"))
        .and(query_param("c", "San Francisco, CA 94105"))
        .and(query_param("type", "Delivery"))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("store-locator.json")))
        .mount(&server)
        .await;

    let address: Address = "222 2nd St, San Francisco, CA 94105".parse().unwrap();
    let search = client
        .find_stores(&address, ServiceMethod::Delivery)
        .await
        .unwrap();

    assert_eq!(search.address.postal_code, "94105-3106");
    assert_eq!(search.stores.len(), 15);
    let nearest = &search.stores[0];
    assert_eq!(nearest.id, "7764");
    assert!(nearest.accepts(ServiceMethod::Carryout));
    assert_eq!(nearest.wait(ServiceMethod::Carryout).unwrap().min, 9);
    assert_eq!(
        nearest.address_line(),
        "728 Geary St., San Francisco, CA 94109"
    );
}

#[tokio::test]
async fn reads_a_store_profile() {
    let (server, client) = mock().await;
    Mock::given(path("/power/store/7764/profile"))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("store-profile.json")))
        .mount(&server)
        .await;

    let store = client.store("7764").await.unwrap();
    assert!(store.accepts_payment("Cash"));
    assert_eq!(store.cash_limit, Some(Money::from_cents(7500)));
}

#[tokio::test]
async fn refuses_store_ids_that_would_change_the_url() {
    let (_server, client) = mock().await;
    let error = client.menu("../../evil").await.unwrap_err();
    assert!(matches!(error, Error::Invalid(_)), "{error}");
}

#[tokio::test]
async fn searches_the_menu_and_finds_toppings() {
    let (server, client) = mock().await;
    Mock::given(path("/power/store/7764/menu"))
        .and(query_param("structured", "true"))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("menu.json")))
        .mount(&server)
        .await;

    let menu = client.menu("7764").await.unwrap();
    let large = menu.variant("14screen").unwrap();
    assert_eq!(large.code, "14SCREEN");
    assert!(large.price > Money::ZERO);

    let found = menu.search("large hand tossed");
    assert!(found.iter().any(|v| v.code == "14SCREEN"));
    assert!(
        found.windows(2).all(|w| w[0].price <= w[1].price),
        "cheapest first"
    );

    let pepperoni = menu.topping_for(large, "pepperoni").unwrap();
    assert_eq!(pepperoni.code, "P");
    let coupons = menu.search_coupons("");
    assert_ne!(coupons.len(), 0, "the fixture menu has coupons");
}

#[tokio::test]
async fn prices_an_order_with_the_payload_domino_s_expects() {
    let (server, client) = mock().await;
    Mock::given(method("POST"))
        .and(path("/power/price-order"))
        .and(body_partial_json(json!({ "Order": {
            "StoreID": "7764",
            "ServiceMethod": "Carryout",
            "Phone": "4155550100",
            "SourceOrganizationURI": "order.dominos.com",
            "Products": [{ "Code": "14SCREEN", "Qty": 1, "Options": { "P": { "1/2": "1.5" } } }],
        }})))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("price-order.json")))
        .expect(1)
        .mount(&server)
        .await;

    let priced = client.price(&order()).await.unwrap();
    assert_eq!(priced.amounts.customer, Money::from_cents(2171));
    assert_eq!(priced.amounts.tax, Money::from_cents(172));
    assert_eq!(priced.lines[0].name, "Large (14\") Hand Tossed Pizza");
    assert_eq!(priced.estimated_wait_minutes, "10-20");
}

#[tokio::test]
async fn a_refusal_names_domino_s_codes() {
    let (server, client) = mock().await;
    let refusal = json!({
        "Status": -1,
        "StatusItems": [{ "Code": "Failure" }],
        "Order": { "Status": -1, "StatusItems": [{ "Code": "StoreClosed" }], "Products": [] }
    });
    Mock::given(path("/power/price-order"))
        .respond_with(ResponseTemplate::new(200).set_body_json(refusal))
        .mount(&server)
        .await;

    match client.price(&order()).await.unwrap_err() {
        Error::Rejected { codes } => assert_eq!(codes, ["StoreClosed"]),
        other => panic!("expected a refusal, got {other}"),
    }
}

#[tokio::test]
async fn checks_the_order_before_sending_anything() {
    let (server, client) = mock().await;
    let empty = Order::new("7764", ServiceMethod::Delivery);
    assert!(matches!(client.price(&empty).await, Err(Error::Invalid(_))));
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn places_exactly_the_priced_order_with_a_card_and_tip() {
    let (server, client) = mock().await;
    Mock::given(path("/power/price-order"))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("price-order.json")))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/power/place-order"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "Status": 0,
            "Order": { "Status": 0, "OrderID": "ExampleOrderId00001", "EstimatedWaitMinutes": "10-20" }
        })))
        .expect(1)
        .mount(&server)
        .await;

    let mut priced = client.price(&order()).await.unwrap();
    // The fixture was priced without a customer; fill in what placing needs.
    for (key, value) in [
        ("FirstName", "Ada"),
        ("LastName", "Lovelace"),
        ("Phone", "4155550100"),
    ] {
        priced.raw[key] = value.into();
    }
    let card = Card::new("4111 1111 1111 1111", "12/30", "123", "94105")
        .unwrap()
        .tip(Money::from_cents(500));
    let placed = client.place(&priced, &Payment::Card(card)).await.unwrap();
    assert_eq!(placed.order_id, "ExampleOrderId00001");
    assert_eq!(placed.total, Money::from_cents(2671));

    let requests = server.received_requests().await.unwrap();
    let sent: Value = place_body(&requests);
    let payment = &sent["Order"]["Payments"][0];
    assert_eq!(payment["Type"], "CreditCard");
    assert_eq!(payment["CardType"], "VISA");
    assert_eq!(payment["Expiration"], "1230");
    assert_eq!(payment["Amount"], 26.71);
    assert_eq!(payment["TipAmount"], 5.0);
    // The priced order goes back untouched apart from the payment.
    assert_eq!(
        sent["Order"]["Amounts"],
        fixture("price-order.json")["Order"]["Amounts"]
    );
}

#[tokio::test]
async fn will_not_place_without_a_name_and_phone() {
    let (server, client) = mock().await;
    Mock::given(path("/power/price-order"))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("price-order.json")))
        .mount(&server)
        .await;

    let priced = client.price(&order()).await.unwrap();
    let error = client.place(&priced, &Payment::Cash).await.unwrap_err();
    assert!(error.to_string().contains("first name"), "{error}");
    let placed = server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .any(|r| r.url.path() == "/power/place-order");
    assert!(!placed, "nothing should reach place-order");
}

#[tokio::test]
async fn tracks_orders_by_phone() {
    let (server, client) = mock().await;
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

    let orders = client.track("415-555-0100").await.unwrap();
    assert_eq!(orders[0].order_status.as_deref(), Some("Bake"));
    assert_eq!(orders[0].step(), Some(3));
}

#[tokio::test]
async fn no_tracked_orders_is_not_found() {
    let (server, client) = mock().await;
    Mock::given(path("/tracker/v2/orders"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([])))
        .mount(&server)
        .await;
    assert!(matches!(
        client.track("4155550100").await,
        Err(Error::NotFound)
    ));
}

fn place_body(requests: &[Request]) -> Value {
    let request = requests
        .iter()
        .find(|r| r.url.path() == "/power/place-order")
        .unwrap();
    serde_json::from_slice(&request.body).unwrap()
}
