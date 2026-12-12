# pizza

Order Domino's pizza from the command line, or from Rust.

```console
$ pizza order --item '14SCREEN*2,P=extra,M@left' --item B16PBIT
   2 × Large (14") Hand Tossed Pizza               49.98
   1 × 16-Piece Parmesan Bread Bites                6.99
                                            Tax     4.91
                                    Total (USD)    61.88
  Ready in about 12-22 minutes.

Nothing was ordered. Add --place --pay cash|card to order it.
```

Domino's has no public API, but its website runs on one. This repository wraps it twice:

| Crate | What it is |
|---|---|
| [`pizza-cli`](crates/pizza-cli) | The `pizza` command: find stores, search menus, price and place orders, track them. |
| [`pizza`](crates/pizza) | The Rust library underneath, for building your own pizza-ordering thing. |

It covers the United States and Canada, cash and card, delivery and carryout, toppings by the half,
coupons, and the order tracker.

## Quick start

```sh
cargo install --path crates/pizza-cli    # not on crates.io yet
pizza config init                        # your name, phone and address, once
pizza stores                             # what's near you
pizza menu pepperoni                     # what's on it
pizza order --item 14SCREEN,P            # the price; nothing is ordered
pizza order --item 14SCREEN,P --place --pay cash
pizza track
```

The [CLI's README](crates/pizza-cli/README.md) has the full tour, including the item syntax
(`14SCREEN*2,P=extra,M@left`), card payments and `--json` for scripts. The
[library's README](crates/pizza/README.md) shows the Rust API.

## Careful: it orders real pizza

Only `pizza order --place` (or `Client::place` in the library) orders anything, and the CLI makes
you type `yes` after showing the total. Card details are read at a hidden prompt, checked before
they're sent, and never stored or logged; there is no flag for them, so they never land in shell
history. See [SECURITY.md](SECURITY.md).

## Unofficial

Not made by or affiliated with Domino's. The API this uses is undocumented and can change without
notice; when it does, things fail with an error rather than guessing. Orders are real orders under
Domino's terms, at your local store's prices.

Credit to [node-dominos-pizza-api](https://github.com/RIAEvangelist/node-dominos-pizza-api) and
[pizzapi](https://github.com/ggrammar/pizzapi) (both MIT), whose work mapped out this API.

## Contributing

Ideas, bug reports and pull requests are welcome: see [CONTRIBUTING.md](CONTRIBUTING.md). The
tests run against recorded Domino's responses, so working on this never orders pizza.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in
this project by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without
any additional terms or conditions.
