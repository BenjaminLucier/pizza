# pizza-cli

Order Domino's from your terminal.

```console
$ pizza order --item '14SCREEN,P=extra,M@left' --place --pay cash
Ordering from store 7764 (728 Geary St., San Francisco, CA 94109)
   1 × Large (14") Hand Tossed Pizza                24.99
                                   Delivery fee     5.99
                                            Tax     2.67
                                    Total (USD)    33.65
  Ready in about 23-38 minutes.
Order this for 33.65 USD (cash)? Type yes to order: yes

🍕 Ordered. Order 6nQ4x… is on its way.
   About 23-38 minutes.
   Follow it with: pizza track 4155550100
```

It covers the whole trip: find a store, read its menu, build an order with your toppings, price
it, place it with cash or a card, and follow it to your door. It works in the United States and
Canada.

> [!WARNING]
> **`pizza order --place` orders real food** and, with `--pay card`, charges your card. Without
> `--place`, `pizza order` only shows you the price.

## Install

Not on crates.io yet. From a clone of this repository:

```sh
cargo install --path crates/pizza-cli
```

Once it's released, `cargo install pizza-cli` or `cargo binstall pizza-cli` will install the
`pizza` command.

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
store = "7764"        # optional; without it, the nearest open store
market = "us"         # or "ca"
```

`pizza config show` prints what the commands will use. Flags win over the file, and `PIZZA_NAME`,
`PIZZA_EMAIL`, `PIZZA_PHONE`, `PIZZA_MARKET` and `PIZZA_CONFIG` work too.

## Use

### Find a store

```console
$ pizza stores "222 2nd St, San Francisco, CA 94105"
Stores near 222 2ND ST, SAN FRANCISCO, CA 94105-3106 (delivery):
  7764   open       23-38 min   1.0 mi  728 Geary St., San Francisco, CA 94109
  8134   open       29-44 min   3.1 mi  320 Bayshore Blvd., San Francisco, CA 94124
  ...
```

A postal code alone works (`pizza stores 94105`); add `--carryout` for pickup.

### Read the menu

```console
$ pizza menu --store 7764 large pepperoni
  14SCPFEAST     25.99  Large (14") Hand Tossed Ultimate Pepperoni
  14TPFEAST      25.99  Large (14") Thin Ultimate Pepperoni
  ...
$ pizza menu --toppings 14SCREEN       # what goes on it
$ pizza menu --coupons                 # this store's deals
```

Every word must match, and the cheapest comes first. With no words, `pizza menu` lists
everything.

### Order

```sh
pizza order --item 14SCREEN,P                          # price it: nothing is ordered
pizza order --item 14SCREEN,P --place --pay cash       # order it
pizza order --item 14SCREEN,P --place --pay card --tip 5
pizza order --carryout --store 7764 --item B16PBIT     # pick it up
```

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
mushrooms on the left half and light cheese. Quote it, so the shell leaves `*` alone. Repeat
`--item` for more things and `--coupon CODE` for deals. `--notes` passes instructions to the
driver.

Placing an order asks you to type `yes` after showing the total. From a script, where there's no
one to ask, pass `--yes`.

### Track it

```console
$ pizza track 415-555-0100
[🍕🍕🍕··] Bake
  1 Large (14") Hand Tossed Pizza
  Estimated: 23-38 minutes
```

### For scripts

Every command takes `--json`, and prints JSON to stdout with messages kept on stderr:

```sh
pizza menu --store 7764 --json pepperoni | jq -r '.[0].Code'
pizza order --item 14SCREEN --json | jq .total
```

## Paying by card

`--pay card` asks for the card number, expiry, security code and billing postal code at a prompt
that hides what you type. They are checked (the number's checksum and brand, the expiry, the
security code's length) before anything is sent, go straight to Domino's in the order request,
and are never stored, logged or written anywhere. There is deliberately no flag or environment
variable for them: those end up in shell history and process lists. Without a terminal, `--pay
card` refuses.

Domino's accepts Visa, Mastercard, American Express and Discover. The total you confirm includes
the tip.

## Fine print

This is not made by or affiliated with Domino's. It uses the unofficial API behind Domino's own
ordering website, which can change without notice; when it does, commands fail with an error
instead of guessing. Orders you place are real orders under Domino's terms, at your local store's
prices.

The library underneath is [`pizza`](https://crates.io/crates/pizza), if you want to build your own thing.

## License

Licensed under either of [Apache License, Version 2.0](https://github.com/BenjaminLucier/pizza/blob/main/LICENSE-APACHE) or
[MIT license](https://github.com/BenjaminLucier/pizza/blob/main/LICENSE-MIT) at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in
this crate by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without
any additional terms or conditions.
