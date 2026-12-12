# pizza

Order Domino's pizza from Rust.

```rust,no_run
use pizza::{Client, Customer, Item, Order, Payment, ServiceMethod};

#[tokio::main]
async fn main() -> pizza::Result<()> {
    let client = Client::new();
    let home = "222 2nd St, San Francisco, CA 94105".parse()?;

    let search = client.find_stores(&home, ServiceMethod::Delivery).await?;
    let store = search.stores.iter().find(|s| s.accepts(ServiceMethod::Delivery)).unwrap();

    let order = Order::new(&store.id, ServiceMethod::Delivery)
        .address(search.address)
        .customer(Customer::new("Ada", "Lovelace", "ada@example.com", "415-555-0100"))
        .item("14SCREEN,P=extra,M@left".parse::<Item>()?);

    let priced = client.price(&order).await?;          // orders nothing
    println!("{} {}", priced.amounts.customer, client.market().currency());

    let placed = client.place(&priced, &Payment::Cash).await?;   // orders pizza
    println!("order {} is on its way", placed.order_id);
    Ok(())
}
```

`pizza` is a typed client for the unofficial API behind Domino's ordering website, in the United
States and Canada:

| | |
|---|---|
| [`Client::find_stores`] | stores near an address, nearest first, with open status and wait times |
| [`Client::store`] | a store's profile: hours, payment types, minimums |
| [`Client::menu`] | the menu, with word search, toppings per item and coupons |
| [`Client::validate`], [`Client::price`] | check and price an [`Order`]; nothing is ordered |
| [`Client::place`] | place a priced order, paid with cash or a [`Card`] |
| [`Client::track`] | where your orders are, by phone number |

Its command-line sibling is [`pizza-cli`](https://crates.io/crates/pizza-cli).

## Install

Not on crates.io yet. Use it from Git:

```toml
[dependencies]
pizza = { git = "https://github.com/BenjaminLucier/pizza" }
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

It uses `reqwest` with rustls, so it needs no system OpenSSL. Rust 1.88 or later.

## Building orders

An [`Item`] is a menu code with a quantity and toppings. Build one in code or parse the compact
form the CLI uses:

```rust
use pizza::{Amount, Item, Portion};

let typed: Item = "14SCREEN*2,P=extra,M@left".parse().unwrap();
let built = Item::new("14SCREEN")
    .quantity(2)
    .topping("P", Amount::Extra, Portion::Whole)
    .topping("M", Amount::Normal, Portion::Left);
assert_eq!(typed, built);
```

[`Menu::search`] finds codes by words ("large hand tossed"), and [`Menu::topping_for`] turns
"pepperoni" into `P` for a given item. An order with no toppings gets the item's defaults.

[`Address`] parses `"street, city, region postal"` and a postal code alone. Domino's returns a
cleaned-up version of the address in [`StoreSearch::address`]; send that one with the order.

## Money

Amounts are [`Money`], whole cents in an `i64`, so totals add up exactly. [`PricedOrder::amounts`]
breaks the total down into menu price, discount, delivery fee, surcharge and tax.

## Errors

Everything returns [`pizza::Result`](Result). Domino's answers refusals with HTTP 200 and a list of
codes, which become [`Error::Rejected`] (`StoreClosed`, `PosOrderIncomplete`, an unknown product).
[`Error::Invalid`] means the order was refused before any request was sent, and [`Error::Decode`]
usually means Domino's changed its API.

## Safety around money

- [`Client::price`] never orders. Only [`Client::place`] does, and it sends back exactly the order
  Domino's priced, with the payment added. It refuses to send an order without the customer's
  name and phone.
- A [`Card`] checks its number (Luhn and brand), expiry and security code before anything is sent.
  Its `Debug` prints only the brand and last four digits, and nothing in this crate stores, logs
  or serializes card details anywhere but the place-order request.
- If `place` fails after the request was sent, the order may still have gone through: check
  [`Client::track`] before trying again.

## Testing your code

[`ClientBuilder::base_url`] and [`ClientBuilder::tracker_url`] point the client at a mock server.
This crate's own tests replay real Domino's responses with
[wiremock](https://docs.rs/wiremock); copy the fixtures in `tests/fixtures` if they help.

## Unofficial

Not made by or affiliated with Domino's. The API is what Domino's website uses, undocumented and
subject to change. Orders placed through it are real orders under Domino's terms.

The API's shape comes from the work of
[node-dominos-pizza-api](https://github.com/RIAEvangelist/node-dominos-pizza-api) and
[pizzapi](https://github.com/ggrammar/pizzapi), both MIT licensed. No code was copied from them.

## License

Licensed under either of [Apache License, Version 2.0](https://github.com/BenjaminLucier/pizza/blob/main/LICENSE-APACHE)
or [MIT license](https://github.com/BenjaminLucier/pizza/blob/main/LICENSE-MIT) at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in
this crate by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without
any additional terms or conditions.

[`Address`]: https://docs.rs/pizza/latest/pizza/struct.Address.html
[`Card`]: https://docs.rs/pizza/latest/pizza/struct.Card.html
[`Client::find_stores`]: https://docs.rs/pizza/latest/pizza/struct.Client.html#method.find_stores
[`Client::store`]: https://docs.rs/pizza/latest/pizza/struct.Client.html#method.store
[`Client::menu`]: https://docs.rs/pizza/latest/pizza/struct.Client.html#method.menu
[`Client::validate`]: https://docs.rs/pizza/latest/pizza/struct.Client.html#method.validate
[`Client::price`]: https://docs.rs/pizza/latest/pizza/struct.Client.html#method.price
[`Client::place`]: https://docs.rs/pizza/latest/pizza/struct.Client.html#method.place
[`Client::track`]: https://docs.rs/pizza/latest/pizza/struct.Client.html#method.track
[`ClientBuilder::base_url`]: https://docs.rs/pizza/latest/pizza/struct.ClientBuilder.html#method.base_url
[`ClientBuilder::tracker_url`]: https://docs.rs/pizza/latest/pizza/struct.ClientBuilder.html#method.tracker_url
[`Error::Decode`]: https://docs.rs/pizza/latest/pizza/enum.Error.html#variant.Decode
[`Error::Invalid`]: https://docs.rs/pizza/latest/pizza/enum.Error.html#variant.Invalid
[`Error::Rejected`]: https://docs.rs/pizza/latest/pizza/enum.Error.html#variant.Rejected
[`Item`]: https://docs.rs/pizza/latest/pizza/struct.Item.html
[`Menu::search`]: https://docs.rs/pizza/latest/pizza/struct.Menu.html#method.search
[`Menu::topping_for`]: https://docs.rs/pizza/latest/pizza/struct.Menu.html#method.topping_for
[`Money`]: https://docs.rs/pizza/latest/pizza/struct.Money.html
[`Order`]: https://docs.rs/pizza/latest/pizza/struct.Order.html
[`PricedOrder::amounts`]: https://docs.rs/pizza/latest/pizza/struct.PricedOrder.html#structfield.amounts
[`StoreSearch::address`]: https://docs.rs/pizza/latest/pizza/struct.StoreSearch.html#structfield.address
[Result]: https://docs.rs/pizza/latest/pizza/type.Result.html
