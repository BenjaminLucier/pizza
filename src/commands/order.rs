//! `pizza order`: price an order, and with `--place`, order it.

use std::io::{self, IsTerminal};

use anyhow::{Context, Result, bail};
use inquire::{InquireError, Password, PasswordDisplayMode, Text};

use crate::Ctx;
use crate::chain::{Chain, Quote};
use crate::cli::{OrderArgs, Pay};
use crate::model::{Address, Card, Customer, Order, Payment, ServiceMethod};
use crate::output;
use crate::theme::{self, INFO, paint};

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
        let search =
            output::waiting("Finding a store", chain.find_stores(&address, method)).await?;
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
            output::note(&format!(
                "Ordering from {} store {} ({})",
                chain.info().name,
                paint(theme::ACCENT, &store.id),
                store.address
            ))?;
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

    let quote = output::waiting("Pricing the order", chain.price(&order)).await?;
    output::receipt(ctx, quote.receipt())?;

    if !args.place {
        if !ctx.json {
            output::note(&format!(
                "\nNothing was ordered. Add {} to order it.",
                paint(INFO, "--place --pay cash|card")
            ))?;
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

    let placed = output::waiting("Placing the order", chain.place(&quote, &payment)).await?;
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

/// Asks before ordering. Only `yes`, typed out, orders: a stray Enter or `y` doesn't.
fn confirm(question: &str) -> Result<()> {
    if !io::stdin().is_terminal() {
        bail!("not ordering without a yes: pass --yes to order from a script");
    }
    let answer = ask(Text::new(question)
        .with_help_message("type yes to order, anything else to stop")
        .with_render_config(theme::prompt())
        .prompt())?;
    if answer.trim().eq_ignore_ascii_case("yes") {
        Ok(())
    } else {
        bail!("not ordered: type yes in full to confirm, nothing was sent or charged")
    }
}

fn read_card(postal_code: &str) -> Result<Card> {
    if !io::stdin().is_terminal() {
        bail!("card details are only read from a terminal prompt, so they never land in history");
    }
    let hidden = |question| {
        ask(Password::new(question)
            .with_display_mode(PasswordDisplayMode::Hidden)
            .without_confirmation()
            .with_help_message("hidden as you type")
            .with_render_config(theme::prompt())
            .prompt())
    };
    let text = |question, default: &str| {
        let mut prompt = Text::new(question).with_render_config(theme::prompt());
        if !default.is_empty() {
            prompt = prompt.with_default(default);
        }
        ask(prompt.prompt()).map(|answer| answer.trim().to_owned())
    };
    let number = hidden("Card number:")?;
    let expiry = text("Expiry (MM/YY):", "")?;
    let cvv = hidden("Security code:")?;
    let postal = text("Billing postal code:", postal_code)?;
    Ok(Card::new(&number, &expiry, &cvv, &postal)?)
}

/// A prompt's answer. Esc or Ctrl-C at a prompt stops the order rather than the program, so the
/// terminal is left as it was.
fn ask(answer: Result<String, InquireError>) -> Result<String> {
    match answer {
        Err(InquireError::OperationCanceled | InquireError::OperationInterrupted) => {
            bail!("not ordered")
        }
        answer => Ok(answer?),
    }
}

#[cfg(test)]
mod tests;
