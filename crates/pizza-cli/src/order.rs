//! `pizza order`: price an order, and with `--place`, order it.

use std::io::{self, BufRead, IsTerminal, Write};

use anyhow::{Context, Result, bail};
use clap::{Args, ValueEnum};
use pizza::{Card, Customer, Item, Money, Order, Payment, ServiceMethod};

use crate::{Ctx, output};

#[derive(Debug, Args)]
pub(crate) struct OrderArgs {
    /// An item: CODE[*QTY][,TOPPING[=AMOUNT][@PORTION]]..., like '14SCREEN*2,P=extra,M@left'.
    /// Repeat for more. `pizza menu` lists codes; `pizza menu --toppings CODE` lists toppings.
    #[arg(long = "item", short, required = true, value_name = "ITEM")]
    items: Vec<Item>,
    /// A coupon code. Repeat for more. `pizza menu --coupons` lists them.
    #[arg(long = "coupon", value_name = "CODE")]
    coupons: Vec<String>,
    /// The store. Defaults to the config file's, then the nearest one that's open.
    #[arg(long, short)]
    store: Option<String>,
    /// Pick it up instead of having it delivered.
    #[arg(long)]
    carryout: bool,
    /// The delivery address. Defaults to the config file's.
    #[arg(long, short)]
    address: Option<String>,
    /// Your name, like "Ada Lovelace".
    #[arg(long, env = "PIZZA_NAME")]
    name: Option<String>,
    /// Your email, for the receipt.
    #[arg(long, env = "PIZZA_EMAIL")]
    email: Option<String>,
    /// Your phone number.
    #[arg(long, env = "PIZZA_PHONE")]
    phone: Option<String>,
    /// Notes for the driver.
    #[arg(long, value_name = "TEXT")]
    notes: Option<String>,
    /// Actually order it. Without this, the order is only priced.
    #[arg(long)]
    place: bool,
    /// How to pay when placing. A card is asked for at a hidden prompt, never as a flag.
    #[arg(long, value_enum, requires = "place")]
    pay: Option<Pay>,
    /// A tip added to a card payment, like 5 or 4.50.
    #[arg(long, requires = "place", value_name = "AMOUNT")]
    tip: Option<String>,
    /// Don't ask before ordering. Without a terminal to ask on, --yes is required.
    #[arg(long, short, requires = "place")]
    yes: bool,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum Pay {
    /// Cash to the driver, or at the counter.
    Cash,
    /// A card, charged when the order is placed.
    Card,
}

pub(crate) async fn run(ctx: &Ctx, args: OrderArgs) -> Result<()> {
    let method = if args.carryout {
        ServiceMethod::Carryout
    } else {
        ServiceMethod::Delivery
    };
    let address = match (method, ctx.address(args.address.as_deref())) {
        (_, Ok(address)) => address,
        (ServiceMethod::Carryout, Err(_)) if args.store.is_some() || ctx.config.store.is_some() => {
            pizza::Address::default()
        }
        (_, Err(error)) => return Err(error),
    };

    let (store_id, address) = if let Ok(store) = ctx.store(args.store.as_deref()) {
        (store, address)
    } else {
        let search = ctx.client.find_stores(&address, method).await?;
        let store = search
            .stores
            .iter()
            .find(|s| s.accepts(method))
            .context("no store near that address is taking orders right now")?;
        if !ctx.json {
            eprintln!(
                "Ordering from store {} ({})",
                store.id,
                store.address_line()
            );
        }
        (store.id.clone(), search.address)
    };

    let customer = customer(ctx, &args);
    let mut order = Order::new(store_id, method)
        .address(address)
        .customer(customer.clone());
    for item in args.items {
        order = order.item(item);
    }
    for coupon in args.coupons {
        order = order.coupon(coupon);
    }
    if let Some(notes) = args.notes {
        order = order.delivery_instructions(notes);
    }

    let priced = ctx.client.price(&order).await?;
    let currency = ctx.client.market().currency();
    output::receipt(ctx, &priced, currency)?;

    if !args.place {
        if !ctx.json {
            eprintln!("\nNothing was ordered. Add --place --pay cash|card to order it.");
        }
        return Ok(());
    }

    let missing = customer.missing();
    if !missing.is_empty() {
        bail!(
            "placing an order needs your {}: pass them as flags or put them in the config file",
            missing.join(", ")
        );
    }
    let payment = match args.pay {
        Some(Pay::Cash) => Payment::Cash,
        Some(Pay::Card) => {
            Payment::Card(read_card(args.tip.as_deref(), &order.address.postal_code)?)
        }
        None => bail!("say how you'll pay: --pay cash or --pay card"),
    };
    let total = match &payment {
        Payment::Card(card) => priced.amounts.customer + card.tip_amount(),
        _ => priced.amounts.customer,
    };

    if !args.yes {
        confirm(&format!(
            "Order this for {total} {currency} ({})?",
            match &payment {
                Payment::Card(card) => format!("{card:?}"),
                _ => "cash".into(),
            }
        ))?;
    }

    let placed = ctx.client.place(&priced, &payment).await?;
    if ctx.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "order_id": placed.order_id,
                "total": placed.total.to_string(),
                "currency": currency,
                "estimated_wait_minutes": placed.estimated_wait_minutes,
            }))?
        );
    } else {
        println!("\n🍕 Ordered. Order {} is on its way.", placed.order_id);
        if !placed.estimated_wait_minutes.is_empty() {
            println!("   About {} minutes.", placed.estimated_wait_minutes);
        }
        println!("   Follow it with: pizza track {}", customer.phone);
    }
    Ok(())
}

fn customer(ctx: &Ctx, args: &OrderArgs) -> Customer {
    let name = args
        .name
        .clone()
        .or_else(|| ctx.config.name.clone())
        .unwrap_or_default();
    let (first, last) = name.trim().split_once(' ').unwrap_or((name.trim(), ""));
    let email = args
        .email
        .clone()
        .or_else(|| ctx.config.email.clone())
        .unwrap_or_default();
    let phone = args
        .phone
        .clone()
        .or_else(|| ctx.config.phone.clone())
        .unwrap_or_default();
    Customer::new(first, last.trim(), email, &phone)
}

fn confirm(question: &str) -> Result<()> {
    if !io::stdin().is_terminal() {
        bail!("not ordering without a yes: pass --yes to order from a script");
    }
    eprint!("{question} Type yes to order: ");
    io::stderr().flush()?;
    let mut answer = String::new();
    io::stdin().lock().read_line(&mut answer)?;
    if answer.trim().eq_ignore_ascii_case("yes") {
        Ok(())
    } else {
        bail!("not ordered")
    }
}

fn read_card(tip: Option<&str>, postal_code: &str) -> Result<Card> {
    if !io::stdin().is_terminal() {
        bail!("card details are only read from a terminal prompt, so they never land in history");
    }
    let number = rpassword::prompt_password("Card number (hidden): ")?;
    let expiry = prompt("Expiry (MM/YY): ")?;
    let cvv = rpassword::prompt_password("Security code (hidden): ")?;
    let postal = if postal_code.is_empty() {
        prompt("Billing postal code: ")?
    } else {
        let answer = prompt(&format!("Billing postal code [{postal_code}]: "))?;
        if answer.is_empty() {
            postal_code.to_owned()
        } else {
            answer
        }
    };
    let mut card = Card::new(&number, &expiry, &cvv, &postal)?;
    if let Some(tip) = tip {
        card = card.tip(parse_money(tip)?);
    }
    Ok(card)
}

fn prompt(question: &str) -> Result<String> {
    eprint!("{question}");
    io::stderr().flush()?;
    let mut answer = String::new();
    io::stdin().lock().read_line(&mut answer)?;
    Ok(answer.trim().to_owned())
}

fn parse_money(text: &str) -> Result<Money> {
    let value: Money = serde_json::from_value(serde_json::Value::String(text.trim().to_owned()))
        .with_context(|| format!("{text:?} isn't an amount"))?;
    if value.cents() < 0 {
        bail!("a tip can't be negative");
    }
    Ok(value)
}
