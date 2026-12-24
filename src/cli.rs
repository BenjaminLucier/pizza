//! The command line: what `pizza --help` shows.

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand, ValueEnum};
use url::Url;

use crate::chain::ChainId;
use crate::model::{Country, Item, Money};

/// Order pizza from your terminal.
///
/// `pizza order` only prices an order until you add `--place`.
#[derive(Debug, Parser)]
#[command(version, about, long_about, styles = crate::theme::clap_styles())]
pub(crate) struct Cli {
    #[command(subcommand)]
    pub(crate) command: Command,
    #[command(flatten)]
    pub(crate) global: Global,
}

#[derive(Debug, Args)]
pub(crate) struct Global {
    /// Which pizza chain to order from. Defaults to the config file's, then dominos.
    #[arg(long, global = true, env = "PIZZA_CHAIN")]
    pub(crate) chain: Option<ChainId>,
    /// Which country to order in. Defaults to the config file's, then us.
    #[arg(long, global = true, env = "PIZZA_COUNTRY")]
    pub(crate) country: Option<Country>,
    /// Print JSON in place of tables.
    #[arg(long, global = true)]
    pub(crate) json: bool,
    /// The config file to read.
    #[arg(long, global = true, env = "PIZZA_CONFIG", value_name = "PATH")]
    pub(crate) config: Option<PathBuf>,
    /// Send the chain's ordering requests here, for testing.
    #[arg(long, global = true, hide = true, env = "PIZZA_API_URL")]
    pub(crate) api_url: Option<Url>,
    /// Send the chain's tracking requests here, for testing.
    #[arg(long, global = true, hide = true, env = "PIZZA_TRACKER_URL")]
    pub(crate) tracker_url: Option<Url>,
}

#[derive(Debug, Subcommand)]
pub(crate) enum Command {
    /// Find stores near an address.
    Stores {
        /// The address, like "222 2nd St, San Francisco, CA 94105", or a postal code. Defaults to
        /// the config file's.
        address: Option<String>,
        /// Look for carryout instead of delivery.
        #[arg(long)]
        carryout: bool,
    },
    /// Show a store's menu, search it, or list coupons or toppings.
    Menu(MenuArgs),
    /// Price an order, and with --place, order it.
    Order(Box<OrderArgs>),
    /// Track the orders placed with a phone number.
    Track {
        /// The phone number. Defaults to the config file's.
        phone: Option<String>,
    },
    /// Show where the config file is, or create it.
    Config {
        #[command(subcommand)]
        action: Option<ConfigAction>,
    },
}

#[derive(Debug, Args)]
pub(crate) struct MenuArgs {
    /// Words to search for, like "large pepperoni". Leave out to list everything.
    pub(crate) query: Vec<String>,
    /// The store. Defaults to the config file's.
    #[arg(long, short)]
    pub(crate) store: Option<String>,
    /// List coupons instead of food.
    #[arg(long, conflicts_with = "toppings")]
    pub(crate) coupons: bool,
    /// List the toppings that go on this item code, like 14SCREEN.
    #[arg(long, value_name = "CODE")]
    pub(crate) toppings: Option<String>,
}

#[derive(Debug, Args)]
pub(crate) struct OrderArgs {
    /// An item: CODE[*QTY][,TOPPING[=AMOUNT][@PORTION]]..., like '14SCREEN*2,P=extra,M@left'.
    /// Repeat for more. `pizza menu` lists codes; `pizza menu --toppings CODE` lists toppings.
    /// Leave out at a terminal to build the order in a cart, choosing from the menu.
    #[arg(long = "item", short, value_name = "ITEM")]
    pub(crate) items: Vec<Item>,
    /// A coupon code. Repeat for more. `pizza menu --coupons` lists them.
    #[arg(long = "coupon", value_name = "CODE")]
    pub(crate) coupons: Vec<String>,
    /// The store. Defaults to the config file's, then the nearest one that's open.
    #[arg(long, short)]
    pub(crate) store: Option<String>,
    /// Pick it up instead of having it delivered.
    #[arg(long)]
    pub(crate) carryout: bool,
    /// The delivery address. Defaults to the config file's.
    #[arg(long, short)]
    pub(crate) address: Option<String>,
    /// Your name, like "Ada Lovelace".
    #[arg(long, env = "PIZZA_NAME")]
    pub(crate) name: Option<String>,
    /// Your email, for the receipt.
    #[arg(long, env = "PIZZA_EMAIL")]
    pub(crate) email: Option<String>,
    /// Your phone number.
    #[arg(long, env = "PIZZA_PHONE")]
    pub(crate) phone: Option<String>,
    /// Notes for the driver.
    #[arg(long, value_name = "TEXT")]
    pub(crate) notes: Option<String>,
    /// Order for later, in the store's local time: HH:MM for today, or YYYY-MM-DD HH:MM.
    /// Works while the store is closed.
    #[arg(long, value_name = "TIME", value_parser = parse_at)]
    pub(crate) at: Option<jiff::civil::DateTime>,
    /// Actually order it. Without this, the order is only priced. With --json, this prints two
    /// JSON documents: the receipt, then the placed order.
    #[arg(long)]
    pub(crate) place: bool,
    /// How to pay when placing. A card is asked for at a hidden prompt, never as a flag.
    #[arg(long, value_enum, requires = "place")]
    pub(crate) pay: Option<Pay>,
    /// A tip added to a card payment, like 5 or 4.50. A cash tip is given at the door instead.
    #[arg(long, requires = "place", value_name = "AMOUNT")]
    pub(crate) tip: Option<Money>,
    /// Don't ask before ordering. Without a terminal to ask on, --yes is required.
    #[arg(long, short, requires = "place")]
    pub(crate) yes: bool,
}

/// Reads `--at`: a time today, or a date and time.
fn parse_at(text: &str) -> Result<jiff::civil::DateTime, String> {
    let text = text.trim();
    if let Ok(at) = text.parse::<jiff::civil::DateTime>() {
        return Ok(at);
    }
    let time: jiff::civil::Time = text.parse().map_err(|_| {
        format!("'{text}' isn't a time: use HH:MM, like 18:30, or 2026-12-24 18:30")
    })?;
    Ok(jiff::ZonedDateTime::now().date().to_datetime(time))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Pay {
    /// Cash to the driver, or at the counter.
    Cash,
    /// A card, charged when the order is placed.
    Card,
}

#[derive(Debug, Subcommand)]
pub(crate) enum ConfigAction {
    /// Print the config file's path.
    Path,
    /// Print what the config file sets.
    Show,
    /// Write a commented config file to fill in, if there isn't one.
    Init,
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory;

    #[test]
    fn the_command_line_is_well_formed() {
        super::Cli::command().debug_assert();
    }

    #[test]
    fn help_says_that_placing_prints_two_json_documents() {
        let mut cli = super::Cli::command();
        let order = cli.find_subcommand_mut("order").unwrap();
        let help = order.render_long_help().to_string();
        let words = help.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(words.contains("two JSON documents"), "{help}");
    }

    #[test]
    fn at_takes_a_time_today_or_a_date_and_time() {
        let today = jiff::ZonedDateTime::now().date();
        assert_eq!(super::parse_at("18:30"), Ok(today.at(18, 30, 0, 0)));
        let christmas_eve = jiff::civil::date(2026, 12, 24).at(18, 30, 0, 0);
        assert_eq!(super::parse_at("2026-12-24 18:30"), Ok(christmas_eve));
        assert_eq!(super::parse_at("2026-12-24T18:30"), Ok(christmas_eve));
        assert!(super::parse_at("half six").unwrap_err().contains("HH:MM"));
    }
}
