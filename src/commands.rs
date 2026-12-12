//! The commands, written once for every chain.

pub(crate) mod order;

use anyhow::{Context, Result, bail};

use crate::Ctx;
use crate::chain::Chain;
use crate::cli::{Command, MenuArgs};
use crate::model::ServiceMethod;
use crate::output;

/// Runs a command against a chain.
pub(crate) async fn run<C: Chain>(chain: &C, ctx: &Ctx, command: Command) -> Result<()> {
    let info = chain.info();
    if !info.countries.contains(&chain.country()) {
        bail!("{} doesn't order in {:?}", info.name, chain.country());
    }
    match command {
        Command::Stores { address, carryout } => {
            let method = if carryout {
                ServiceMethod::Carryout
            } else {
                ServiceMethod::Delivery
            };
            let address = ctx.address(address.as_deref())?;
            let search =
                output::waiting("Finding stores", chain.find_stores(&address, method)).await?;
            output::stores(ctx, info.name, &search, method, chain.country())
        }
        Command::Menu(args) => menu(chain, ctx, args).await,
        Command::Order(args) => order::run(chain, ctx, *args).await,
        Command::Track { phone } => {
            let phone = phone
                .or_else(|| ctx.config.phone.clone())
                .context("give a phone number, or set one in the config file")?;
            let orders = output::waiting("Looking up orders", chain.track(&phone)).await?;
            output::tracking(ctx, &orders)
        }
        Command::Config { .. } => unreachable!("handled before a chain is built"),
    }
}

async fn menu<C: Chain>(chain: &C, ctx: &Ctx, args: MenuArgs) -> Result<()> {
    let store = ctx.store(args.store.as_deref()).context(
        "give a store with --store, or set one in the config file; `pizza stores` finds one",
    )?;
    let menu = output::waiting("Reading the menu", chain.menu(&store)).await?;
    let query = args.query.join(" ");
    if args.coupons {
        output::coupons(ctx, &menu, &query)
    } else if let Some(code) = args.toppings {
        output::toppings(ctx, &menu, &code)
    } else {
        output::menu(ctx, &menu, &query)
    }
}
