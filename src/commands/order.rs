//! `pizza order`: price an order, and with `--place`, order it. Without `--item`, at a terminal,
//! the order is put together in a cart first ([`build`]).

mod build;
mod cart;

use std::io::{self, IsTerminal};

use anyhow::{Context, Result, bail};
use inquire::{CustomType, InquireError, Password, PasswordDisplayMode, Select, Text};

use crate::Ctx;
use crate::chain::{Chain, Quote};
use crate::cli::{OrderArgs, Pay};
use crate::model::{Address, Card, Customer, Money, Order, Payment, Placed, ServiceMethod};
use crate::output;
use crate::theme::{self, INFO, paint};

pub(crate) async fn run<C: Chain>(chain: &C, ctx: &Ctx, args: OrderArgs) -> Result<()> {
    // No items: build the order in a cart, which needs someone at a terminal to ask.
    let in_cart = args.items.is_empty();
    if in_cart && (ctx.json || !io::stdin().is_terminal() || !io::stderr().is_terminal()) {
        bail!(
            "give at least one --item, or run `pizza order` at a terminal to choose from the menu"
        );
    }
    let (store_id, address, method) = where_from(chain, ctx, &args).await?;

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

    let (order, quote) = if in_cart {
        let menu = output::waiting("Reading the menu", chain.menu(&order.store_id)).await?;
        let Some((cart, quote)) = build::build(chain, &menu, &order).await? else {
            output::note("Nothing was ordered.")?;
            return Ok(());
        };
        let order = cart.order(&order);
        // The cart has just shown it at the terminal; print the result again only for a file
        // or pipe, which is where the command's result goes.
        if !io::stdout().is_terminal() {
            output::receipt(ctx, quote.receipt())?;
        }
        let country =
            Some(chain.country()).filter(|c| *c != ctx.config.country.unwrap_or_default());
        let command = cart.command(&order, args.address.as_deref(), country);
        output::note(&format!(
            "\nThe same order, to run again or put in a script:\n  {}",
            paint(INFO, command)
        ))?;
        (order, quote)
    } else {
        let quote = output::waiting("Pricing the order", chain.price(&order)).await?;
        output::receipt(ctx, quote.receipt())?;
        (order, quote)
    };

    // From the cart, checking out asks how to pay; flags still decide when they're given.
    let (pay, tip) = if in_cart && !args.place {
        let Some(chosen) = checkout()? else {
            output::note("Nothing was ordered.")?;
            return Ok(());
        };
        chosen
    } else if args.place {
        (args.pay, args.tip)
    } else {
        if !ctx.json {
            output::note(&format!(
                "\nNothing was ordered. Add {} to order it.",
                paint(INFO, "--place --pay cash|card")
            ))?;
        }
        return Ok(());
    };

    let missing = customer.missing();
    if !missing.is_empty() {
        bail!(
            "placing an order needs your {}: pass them as flags or put them in the config file",
            missing.join(", ")
        );
    }
    let payment = match pay {
        Some(Pay::Cash) => Payment::Cash,
        Some(Pay::Card) => {
            let card = read_card(&order.address.postal_code)?;
            Payment::Card(match tip {
                Some(tip) => card.with_tip(tip),
                None => card,
            })
        }
        None => bail!("say how you'll pay: --pay cash or --pay card"),
    };
    if let Some(text) = left_out_tip(pay, tip) {
        output::warning(&text)?;
    }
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

    let placed = place(chain, &quote, &payment).await?;
    output::placed(ctx, &placed, &customer.phone)
}

/// What to warn about a tip that paying this way leaves out of the order.
fn left_out_tip(pay: Option<Pay>, tip: Option<Money>) -> Option<String> {
    let tip = tip.filter(|tip| pay == Some(Pay::Cash) && *tip != Money::ZERO)?;
    Some(format!(
        "a cash tip is given at the door: the {tip} isn't part of the order"
    ))
}

/// Places the order, and says so when a failure leaves it unknown whether the chain took it.
async fn place<C: Chain>(chain: &C, quote: &C::Quote, payment: &Payment) -> Result<Placed> {
    match output::waiting("Placing the order", chain.place(quote, payment)).await {
        Err(error) if error.may_have_ordered() => Err(error)
            .context("the order may have gone through: check with the store before ordering again"),
        placed => Ok(placed?),
    }
}

/// The store to order from, the address it goes to, and how it's served: the store given or set
/// in the config file, else the nearest one taking orders.
async fn where_from<C: Chain>(
    chain: &C,
    ctx: &Ctx,
    args: &OrderArgs,
) -> Result<(String, Address, ServiceMethod)> {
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

    if let Some(store) = store {
        return Ok((store, address, method));
    }
    {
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
        Ok((store.id.clone(), search.address, method))
    }
}

/// Asks how to pay for the cart, and the tip for a card. `None` for not ordering now.
fn checkout() -> Result<Option<(Option<Pay>, Option<Money>)>> {
    let choices = vec!["Pay by card", "Pay cash", "Don't order now"];
    let how = Select::new("Order it?", choices)
        .without_filtering()
        .with_help_message("nothing is ordered until you type yes at the end")
        .with_render_config(theme::prompt());
    let pay = match ask(how.prompt())? {
        "Pay by card" => Pay::Card,
        "Pay cash" => Pay::Cash,
        _ => return Ok(None),
    };
    let tip = if pay == Pay::Card {
        let prompt = CustomType::<Money>::new("Tip for the driver:")
            .with_default(Money::ZERO)
            .with_error_message("type an amount, like 5 or 4.50")
            .with_render_config(theme::prompt());
        Some(ask(prompt.prompt())?).filter(|tip| *tip != Money::ZERO)
    } else {
        None
    };
    Ok(Some((Some(pay), tip)))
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
    let today = jiff::ZonedDateTime::now().date();
    Ok(Card::new(&number, &expiry, &cvv, &postal, today)?)
}

/// A prompt's answer. Esc or Ctrl-C at a prompt stops the order rather than the program, so the
/// terminal is left as it was.
fn ask<T>(answer: Result<T, InquireError>) -> Result<T> {
    match answer {
        Err(InquireError::OperationCanceled | InquireError::OperationInterrupted) => {
            bail!("not ordered")
        }
        answer => Ok(answer?),
    }
}

#[cfg(test)]
mod tests;
