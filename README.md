# pizza

[![CI](https://github.com/BenjaminLucier/pizza/actions/workflows/ci.yml/badge.svg)](https://github.com/BenjaminLucier/pizza/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/pizza.svg)](https://crates.io/crates/pizza)
[![GitHub release](https://img.shields.io/github/v/release/BenjaminLucier/pizza)](https://github.com/BenjaminLucier/pizza/releases/latest)
[![MSRV](https://img.shields.io/crates/msrv/pizza)](https://blog.rust-lang.org/releases/)
[![License](https://img.shields.io/crates/l/pizza.svg)](#license)

Order pizza from your terminal.

`pizza` covers the whole trip: find a store, read its menu, build an order with your toppings,
price it, place it with cash or a card, and follow it to your door. It's one interface for
ordering pizza from the command line, whichever chain makes it. Domino's (in the United States
and Canada) is the first chain, and adding others is [what it's built for](#more-chains).

![Finding the nearest Domino's stores, looking up large pepperoni pizzas on one store's menu, then building an order in the cart: a large hand-tossed pizza found by typing part of its name, pepperoni ticked from the toppings, priced, and left without ordering](https://raw.githubusercontent.com/BenjaminLucier/pizza/main/docs/images/demo.gif)

> [!WARNING]
> **`pizza order --place` orders real food** and, with `--pay card`, charges your card. Without
> `--place`, `pizza order` only shows you the price.

## Install

**macOS and Linux**, with [Homebrew](https://brew.sh):

```sh
brew install BenjaminLucier/tap/pizza
```

**Windows**, in PowerShell:

```powershell
irm https://github.com/BenjaminLucier/pizza/releases/latest/download/install.ps1 | iex
```

This installs to `%LOCALAPPDATA%\Programs\pizza` and adds that folder to your PATH. Set
`PIZZA_VERSION` first for a particular version.

**With Rust**, from [crates.io](https://crates.io/crates/pizza). Rust 1.88 or later is needed to
build it:

```sh
cargo install --locked pizza
```

or, with [cargo-binstall](https://github.com/cargo-bins/cargo-binstall), to download a prebuilt
binary instead of compiling:

```sh
cargo binstall pizza
```

**By hand:** every [release](https://github.com/BenjaminLucier/pizza/releases) has archives for
macOS, Linux and Windows on x86_64 and ARM64, with SHA-256 checksums and
[build attestations](https://docs.github.com/en/actions/security-for-github-actions/using-artifact-attestations)
(`gh attestation verify <file> --repo BenjaminLucier/pizza`).

From a checkout of this repository: `cargo install --locked --path .`.

## Set up once

Your name, phone and address go on every order. Put them in the config file so you don't have to
type them:

```sh
pizza config init     # writes a commented config file and prints its path
```

```toml
name = "Ada Lovelace"
email = "ada@example.com"
phone = "415-555-0100"
address = "222 2nd St, San Francisco, CA 94105"
chain = "dominos"
country = "us"        # or "ca"
store = "7764"        # optional: a store of that chain; without it, the nearest open one
```

`pizza config show` prints what the file sets. Flags win over the file, and so do `PIZZA_NAME`,
`PIZZA_EMAIL`, `PIZZA_PHONE`, `PIZZA_CHAIN` and `PIZZA_COUNTRY`; `PIZZA_CONFIG` names another file.

## Use

### Find a store

<picture>
  <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/BenjaminLucier/pizza/main/docs/images/light/stores.png">
  <img alt="The five nearest Domino's stores to 222 2nd St, San Francisco: each one's ID, whether it's open, the wait, the distance and the address" src="https://raw.githubusercontent.com/BenjaminLucier/pizza/main/docs/images/dark/stores.png">
</picture>

With no address, it uses the one in your config file. Give one to look elsewhere
(`pizza stores "222 2nd St, San Francisco, CA 94105"`); a postal code alone works
(`pizza stores 94105`). Add `--carryout` for pickup.

### Read the menu

<picture>
  <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/BenjaminLucier/pizza/main/docs/images/light/menu.png">
  <img alt="Large pepperoni pizzas on store 7764's menu: each one's code, price and name, cheapest first" src="https://raw.githubusercontent.com/BenjaminLucier/pizza/main/docs/images/dark/menu.png">
</picture>

```console
$ pizza menu --toppings 14SCREEN       # what goes on it
$ pizza menu --coupons                 # this store's deals
```

Every word must match, and the cheapest comes first. With no words, `pizza menu` lists
everything.

### Order

At a terminal, `pizza order` with no `--item` opens a cart to build the order in:

```sh
pizza order
pizza order --carryout --store 7764
```

<picture>
  <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/BenjaminLucier/pizza/main/docs/images/light/cart.png">
  <img alt="The cart: a large hand-tossed pizza chosen by typing part of its name, pepperoni added from the toppings list, priced at 21.71 dollars with tax with the store's description of what it will make, and a list of what to do next with Check out chosen" src="https://raw.githubusercontent.com/BenjaminLucier/pizza/main/docs/images/dark/cart.png">
</picture>

- **Items** come from the store's menu. Type any words of a name or code, in any order, to filter
  the list (`large hand`), with room for typos (`lrg hnd`); ↑↓ and Enter choose.
- **Toppings** are a checklist with what the item comes with, such as sauce and cheese, already
  ticked. Untick one to leave it off; tick others to add them. Then, if you like, pick toppings to
  have light, extra or double, or on half the pizza.
- **Coupons** list the store's deals for delivery or carryout, whichever the order is. Ones that
  can't go together are refused when you choose them, and after pricing the receipt says whether
  each one applied.
- **Notes** go to the driver.

The cart is priced again after every change, with the store's own description of each item, so
you see what will be made. Add, change and remove items until it's right, then **Check out**: it
prints the same order as one `pizza order` command, to run again or put in a script, and asks how
to pay, or lets you stop without ordering. The cart lives only while the command runs. Esc goes
back a step; Ctrl+C stops.

Give `--item` instead, as below, to order in one line, and from scripts:

```sh
pizza order --item 14SCREEN,P                          # price it: nothing is ordered
pizza order --item 14SCREEN,P --place --pay cash       # order it
pizza order --item 14SCREEN,P --place --pay card --tip 5
pizza order --carryout --store 7764 --item B16PBIT     # pick it up
pizza order --item 14SCREEN,P --at 18:30               # for later today
pizza order --item 14SCREEN,P --at '2026-12-24 18:30'  # or another day
```

<picture>
  <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/BenjaminLucier/pizza/main/docs/images/light/order.png">
  <img alt="A large hand-tossed pizza with extra pepperoni priced at 21.71 dollars with tax, ready in 10 to 20 minutes, and a note that nothing was ordered" src="https://raw.githubusercontent.com/BenjaminLucier/pizza/main/docs/images/dark/order.png">
</picture>

Each `--item` is a menu code, an optional quantity, and toppings:

```text
CODE[*QTY][,TOPPING[=AMOUNT][@PORTION]]...
```

| Part | Values | Example |
|---|---|---|
| `CODE` | from `pizza menu` | `14SCREEN` |
| `*QTY` | 1 or more | `14SCREEN*2` |
| `TOPPING` | a code from `pizza menu --toppings CODE` | `P` (pepperoni) |
| `=AMOUNT` | `none`, `light`, `normal` (the default), `extra`, `double` | `P=extra` |
| `@PORTION` | `whole` (the default), `left`, `right` | `M@left` |

So `'14SCREEN*2,P=extra,M@left,C=light'` is two large hand-tossed pizzas with extra pepperoni,
mushrooms on the left half and light cheese. Quote it, so the shell leaves `*` alone. Codes are
the chain's own; the syntax is the same for every chain. Repeat `--item` for more things, add
`--coupon CODE` for deals, and `--notes` for the driver.

`--at` orders for later, in the store's local time, and works while the store is closed. Without
it, a closed store is refused, and the nearest store that's open now is picked.

Placing an order asks you to type `yes` after showing the total; anything else, or Esc, stops
it. From a script, where there's no one to ask, pass `--yes`.

### Track it

```console
$ pizza track 415-555-0100
[🍕🍕🍕··] Bake
  1 Large (14") Hand Tossed Pizza
  Estimated: 23-38 minutes
```

### For scripts

Every command prints its result, and only its result, to stdout: a table, or JSON with `--json`.
Headings, hints, spinners, prompts and errors go to stderr, so `pizza menu --store 7764 > menu.txt`
holds just the table. Colours show only at a terminal, and `NO_COLOR` turns them off. Piping into
something that stops reading early, like `head`, ends quietly. Amounts in JSON are strings, so they
stay exact:

```sh
pizza menu --store 7764 --json pepperoni | jq -r '.[0].code'
pizza order --item 14SCREEN --json | jq -r .total
```

`pizza order --json --place` prints two JSON documents, one after the other: the receipt, then the
placed order. `jq -s` reads them as one array, with the order's ID at `.[1].order_id`. If placing it
fails, only the receipt is there, and the exit code isn't 0.

## Paying by card

`--pay card` asks for the card number, expiry, security code and billing postal code at prompts on
the terminal; the number and security code don't show as you type them. They are checked (the
number's checksum and brand, the expiry, the security code's length) before anything is sent, go
straight to the chain in the order request, and are never stored, logged or written anywhere. There
is deliberately no flag or environment variable for them: those end up in shell history and process
lists. Without a terminal, `--pay card` refuses. The total you confirm includes the tip.

## More chains

`pizza` is written so other chains can slot in. Every command is written once against a few
small traits in [`src/chain.rs`](src/chain.rs):

| Trait | What a chain provides |
|---|---|
| `Stores` | stores near an address, with whether they're open and how long they'll take |
| `Menus` | a store's menu: items, prices, toppings, coupons |
| `Orders` | pricing an order, and placing exactly the order it priced |
| `Tracker` | where orders are, by phone number (optional) |
| `Chain` | its name and the countries it serves |

A chain translates its own API into shared types (addresses, menus, orders, receipts, payments),
so the commands, the item syntax, the safety checks and the output work for it unchanged.
[CONTRIBUTING.md](CONTRIBUTING.md#adding-a-chain) walks through adding one.

## Fine print

This is not made by or affiliated with any pizza chain. It uses the unofficial APIs behind their
ordering websites, which can change without notice; when one does, commands fail with an error
instead of guessing. Orders you place are real orders under the chain's terms, at your local
store's prices.

The Domino's API was mapped out by
[node-dominos-pizza-api](https://github.com/RIAEvangelist/node-dominos-pizza-api) and
[pizzapi](https://github.com/ggrammar/pizzapi), both MIT licensed. No code was copied from them.

## Contributing

Ideas, bug reports, new chains and pull requests are welcome: see
[CONTRIBUTING.md](CONTRIBUTING.md). The tests run against recorded responses, so working on this
never orders pizza.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in
this project by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without
any additional terms or conditions.
