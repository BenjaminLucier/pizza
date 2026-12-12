//! `pizza`: order Domino's from your terminal.

mod config;
mod order;
mod output;

use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::{Context, Result, bail};
use clap::{Args, Parser, Subcommand};
use pizza::{Address, Client, Market, ServiceMethod};
use url::Url;

use crate::config::Config;

/// Order Domino's pizza from your terminal.
///
/// `pizza order` only prices an order until you add `--place`.
#[derive(Debug, Parser)]
#[command(version, about, long_about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
    #[command(flatten)]
    global: Global,
}

#[derive(Debug, Args)]
struct Global {
    /// Which country's Domino's: us or ca.
    #[arg(long, global = true, env = "PIZZA_MARKET")]
    market: Option<Market>,
    /// Print JSON in place of tables.
    #[arg(long, global = true)]
    json: bool,
    /// The config file to read.
    #[arg(long, global = true, env = "PIZZA_CONFIG", value_name = "PATH")]
    config: Option<PathBuf>,
    /// Send ordering requests here, for testing.
    #[arg(long, global = true, hide = true, env = "PIZZA_API_URL")]
    api_url: Option<Url>,
    /// Send tracking requests here, for testing.
    #[arg(long, global = true, hide = true, env = "PIZZA_TRACKER_URL")]
    tracker_url: Option<Url>,
}

#[derive(Debug, Subcommand)]
enum Command {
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
    Order(Box<order::OrderArgs>),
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
struct MenuArgs {
    /// Words to search for, like "large pepperoni". Leave out to list everything.
    query: Vec<String>,
    /// The store. Defaults to the config file's.
    #[arg(long, short)]
    store: Option<String>,
    /// List coupons instead of food.
    #[arg(long, conflicts_with = "toppings")]
    coupons: bool,
    /// List the toppings that go on this item code, like 14SCREEN.
    #[arg(long, value_name = "CODE")]
    toppings: Option<String>,
}

#[derive(Debug, Subcommand)]
enum ConfigAction {
    /// Print the config file's path.
    Path,
    /// Print the config the commands would use.
    Show,
    /// Write a commented config file to fill in, if there isn't one.
    Init,
}

/// Everything a command needs: the client, the config file and the output mode.
pub(crate) struct Ctx {
    pub(crate) client: Client,
    pub(crate) config: Config,
    pub(crate) json: bool,
}

impl Ctx {
    pub(crate) fn address(&self, flag: Option<&str>) -> Result<Address> {
        let text = flag
            .or(self.config.address.as_deref())
            .context("give an address, or set one in the config file (pizza config init)")?;
        Ok(text.parse()?)
    }

    pub(crate) fn store(&self, flag: Option<&str>) -> Result<String> {
        flag.or(self.config.store.as_deref())
            .map(str::to_owned)
            .context("give a store with --store, or set one in the config file; `pizza stores` finds one")
    }
}

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("pizza: {error:#}");
            ExitCode::FAILURE
        }
    }
}

async fn run(cli: Cli) -> Result<()> {
    let config_path = Config::path(cli.global.config.clone())?;
    if let Command::Config { action } = &cli.command {
        return config_command(action.as_ref(), &config_path);
    }
    let config = Config::load(&config_path)?;
    let market = match (cli.global.market, config.market.as_deref()) {
        (Some(market), _) => market,
        (None, Some(text)) => text.parse()?,
        (None, None) => Market::default(),
    };
    let mut builder = Client::builder().market(market);
    if let Some(url) = cli.global.api_url {
        builder = builder.base_url(url);
    }
    if let Some(url) = cli.global.tracker_url {
        builder = builder.tracker_url(url);
    }
    let ctx = Ctx {
        client: builder.build(),
        config,
        json: cli.global.json,
    };

    match cli.command {
        Command::Stores { address, carryout } => {
            let method = if carryout {
                ServiceMethod::Carryout
            } else {
                ServiceMethod::Delivery
            };
            let address = ctx.address(address.as_deref())?;
            let search = ctx.client.find_stores(&address, method).await?;
            output::stores(&ctx, &search, method)
        }
        Command::Menu(args) => {
            let store = ctx.store(args.store.as_deref())?;
            let menu = ctx.client.menu(&store).await?;
            let query = args.query.join(" ");
            if args.coupons {
                output::coupons(&ctx, &menu, &query)
            } else if let Some(code) = args.toppings {
                output::toppings(&ctx, &menu, &code)
            } else {
                output::menu(&ctx, &menu, &query)
            }
        }
        Command::Order(args) => order::run(&ctx, *args).await,
        Command::Track { phone } => {
            let phone = phone
                .or_else(|| ctx.config.phone.clone())
                .context("give a phone number, or set one in the config file")?;
            let orders = ctx.client.track(&phone).await?;
            output::tracking(&ctx, &orders)
        }
        Command::Config { .. } => unreachable!("handled before loading the config"),
    }
}

fn config_command(action: Option<&ConfigAction>, path: &PathBuf) -> Result<()> {
    match action {
        None | Some(ConfigAction::Path) => println!("{}", path.display()),
        Some(ConfigAction::Show) => {
            let config = Config::load(path)?;
            print!("{}", toml::to_string_pretty(&config)?);
        }
        Some(ConfigAction::Init) => {
            if path.exists() {
                bail!("{} already exists", path.display());
            }
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir)
                    .with_context(|| format!("creating {}", dir.display()))?;
            }
            std::fs::write(path, config::TEMPLATE)
                .with_context(|| format!("writing {}", path.display()))?;
            println!("wrote {}: fill in your details", path.display());
        }
    }
    Ok(())
}
