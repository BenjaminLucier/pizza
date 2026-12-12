//! `pizza order`: price an order, and with `--place`, order it.

use std::io::{self, BufRead, IsTerminal, Write};

use anyhow::{Context, Result, bail};

use crate::Ctx;
use crate::chain::{Chain, Quote};
use crate::cli::{OrderArgs, Pay};
use crate::model::{Address, Card, Customer, Order, Payment, ServiceMethod};
use crate::output;

pub(crate) async fn run<C: Chain>(chain: &C, ctx: &Ctx, args: OrderArgs) -> Result<()> {
    let method = if args.carryout {
        ServiceMethod::Carryout
    } else {
        ServiceMethod::Delivery
    };
    let store = ctx.store(args.store.as_deref());
    let address = match ctx.address(args.address.as_deref()) {
        Ok(address) => address,
        // Carryout from a known store needs no address.
        Err(_) if method == ServiceMethod::Carryout && store.is_some() => Address::default(),
        Err(error) => return Err(error),
    };

    let (store_id, address) = if let Some(store) = store {
        (store, address)
    } else {
        let search = chain.find_stores(&address, method).await?;
        // For later, the nearest store will do: Domino's says if it isn't open then.
        let store = search
            .stores
            .iter()
            .find(|s| s.open || args.at.is_some())
            .context(if args.at.is_some() {
                "no store near that address"
            } else {
                "no store near that address is taking orders right now: order for later with --at"
            })?;
        if !ctx.json {
            eprintln!(
                "Ordering from {} store {} ({})",
                chain.info().name,
                store.id,
                store.address
            );
        }
        (store.id.clone(), search.address)
    };

    let customer = customer(ctx, &args);
    let order = Order {
        store_id,
        service_method: method,
        address,
        customer: customer.clone(),
        items: args.items,
        coupons: args.coupons,
        instructions: args.notes.unwrap_or_default(),
        at: args.at,
    };

    let quote = chain.price(&order).await?;
    output::receipt(ctx, quote.receipt())?;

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
            let card = read_card(&order.address.postal_code)?;
            Payment::Card(match args.tip {
                Some(tip) => card.with_tip(tip),
                None => card,
            })
        }
        None => bail!("say how you'll pay: --pay cash or --pay card"),
    };
    let receipt = quote.receipt();
    let total = payment.total(receipt.total);

    if !args.yes {
        let how = match &payment {
            Payment::Card(card) => format!("{} ending {}", card.brand().as_str(), card.last_four()),
            Payment::Cash => "cash".into(),
        };
        let when = match order.at {
            Some(at) => format!(", for {}", at.strftime("%a %b %-d at %H:%M")),
            None => String::new(),
        };
        confirm(&format!(
            "Order this from {} for {total} {} ({how}{when})?",
            chain.info().name,
            receipt.currency
        ))?;
    }

    let placed = chain.place(&quote, &payment).await?;
    output::placed(ctx, &placed, &customer.phone)
}

fn customer(ctx: &Ctx, args: &OrderArgs) -> Customer {
    let pick = |flag: &Option<String>, config: &Option<String>| {
        flag.clone().or_else(|| config.clone()).unwrap_or_default()
    };
    Customer::new(
        &pick(&args.name, &ctx.config.name),
        &pick(&args.email, &ctx.config.email),
        &pick(&args.phone, &ctx.config.phone),
    )
}

fn confirm(question: &str) -> Result<()> {
    if !io::stdin().is_terminal() {
        bail!("not ordering without a yes: pass --yes to order from a script");
    }
    let answer = prompt(&format!("{question} Type yes to order: "))?;
    if answer.eq_ignore_ascii_case("yes") {
        Ok(())
    } else {
        bail!("not ordered")
    }
}

fn read_card(postal_code: &str) -> Result<Card> {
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
    Ok(Card::new(&number, &expiry, &cvv, &postal)?)
}

fn prompt(question: &str) -> Result<String> {
    eprint!("{question}");
    io::stderr().flush()?;
    let mut answer = String::new();
    io::stdin().lock().read_line(&mut answer)?;
    Ok(answer.trim().to_owned())
}

#[cfg(test)]
mod tests;
