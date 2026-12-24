//! `pizza`: order pizza from your terminal.
//!
//! Commands ([`commands`]) are written once against the traits in [`chain`], and each pizza
//! chain ([`dominos`], so far) implements them over its own API.

mod chain;
mod cli;
mod commands;
mod config;
mod dominos;
mod error;
mod http;
mod model;
mod output;
mod theme;

use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

use anyhow::{Context, Result, bail};
use clap::Parser;
use url::Url;

use crate::chain::{ChainId, Endpoints};
use crate::cli::{Cli, Command, ConfigAction};
use crate::config::Config;
use crate::dominos::Dominos;
use crate::model::Address;

/// What every command needs besides the chain: the config file and the output mode.
pub(crate) struct Ctx {
    pub(crate) config: Config,
    pub(crate) chain: ChainId,
    pub(crate) json: bool,
}

impl Ctx {
    /// The address from a flag, or the config file's.
    pub(crate) fn address(&self, flag: Option<&str>) -> Result<Address> {
        let text = flag
            .or(self.config.address.as_deref())
            .context("give an address, or set one in the config file (pizza config init)")?;
        Ok(text.parse()?)
    }

    /// The store from a flag, or the config file's when it's for this chain.
    pub(crate) fn store(&self, flag: Option<&str>) -> Option<String> {
        let config_store = self
            .config
            .store
            .as_deref()
            .filter(|_| self.config.chain.unwrap_or_default() == self.chain);
        flag.or(config_store).map(str::to_owned)
    }
}

#[tokio::main]
async fn main() -> ExitCode {
    match run(Cli::parse()).await {
        Ok(()) => ExitCode::SUCCESS,
        // A closed pipe, as in `pizza menu | head`, isn't an error: the reader has what it wanted.
        Err(error) if is_broken_pipe(&error) => ExitCode::SUCCESS,
        Err(error) => {
            let bad = theme::BAD;
            let _ = writeln!(anstream::stderr(), "{bad}error:{bad:#} {error:#}");
            ExitCode::FAILURE
        }
    }
}

async fn run(cli: Cli) -> Result<()> {
    let named = cli.global.config.is_some();
    let config_path = Config::path(cli.global.config)?;
    if let Command::Config { action } = &cli.command {
        return config_command(action.as_ref(), &config_path, named);
    }
    let config = load_config(&config_path, named)?;
    let chain = cli.global.chain.or(config.chain).unwrap_or_default();
    let country = cli.global.country.or(config.country).unwrap_or_default();
    let endpoints = Endpoints {
        api: cli.global.api_url.map(with_slash),
        tracker: cli.global.tracker_url.map(with_slash),
    };
    let ctx = Ctx {
        config,
        chain,
        json: cli.global.json,
    };

    // The one place that knows every chain. Everything after works with any of them.
    match chain {
        ChainId::Dominos => {
            let dominos = Dominos::new(country, &endpoints)?;
            commands::run(&dominos, &ctx, cli.command).await
        }
    }
}

/// Whether a write failed because whoever reads the output has stopped. A connection to a chain
/// can break the same way, and that is an error.
fn is_broken_pipe(error: &anyhow::Error) -> bool {
    if error
        .chain()
        .any(|cause| cause.downcast_ref::<error::Error>().is_some())
    {
        return false;
    }
    error
        .chain()
        .filter_map(|cause| cause.downcast_ref::<io::Error>())
        .any(|cause| cause.kind() == io::ErrorKind::BrokenPipe)
}

fn with_slash(mut url: Url) -> Url {
    if !url.path().ends_with('/') {
        let path = format!("{}/", url.path());
        url.set_path(&path);
    }
    url
}

/// The config file, or the empty config when there isn't one. A file that was `named`, with
/// `--config` or `PIZZA_CONFIG`, should be there, so a missing one gets a warning.
fn load_config(path: &Path, named: bool) -> Result<Config> {
    let config = Config::load(path)?;
    if named && config.is_none() {
        output::warning(&format!(
            "there's no config file at {}: going on without one",
            path.display()
        ))?;
    }
    Ok(config.unwrap_or_default())
}

fn config_command(action: Option<&ConfigAction>, path: &Path, named: bool) -> Result<()> {
    match action {
        None | Some(ConfigAction::Path) => writeln!(io::stdout(), "{}", path.display())?,
        Some(ConfigAction::Show) => {
            let text = toml::to_string_pretty(&load_config(path, named)?)?;
            write!(io::stdout(), "{text}")?;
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
            output::note(&format!(
                "{} {}: fill in your details",
                theme::paint(theme::GOOD, "✓ Wrote"),
                theme::paint(theme::INFO, path.display())
            ))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::io;

    use crate::error::Error;

    #[test]
    fn only_a_closed_pipe_ends_quietly() {
        let closed = anyhow::Error::from(io::Error::from(io::ErrorKind::BrokenPipe));
        assert!(super::is_broken_pipe(&closed.context("printing the menu")));
        let full = anyhow::Error::from(io::Error::from(io::ErrorKind::StorageFull));
        assert!(!super::is_broken_pipe(&full));
        assert!(!super::is_broken_pipe(&anyhow::anyhow!(
            "the store is closed"
        )));
    }

    #[tokio::test]
    async fn a_chain_closing_the_connection_is_an_error() {
        struct Closed;
        impl reqwest::dns::Resolve for Closed {
            fn resolve(&self, _: reqwest::dns::Name) -> reqwest::dns::Resolving {
                Box::pin(async { Err(io::Error::from(io::ErrorKind::BrokenPipe).into()) })
            }
        }
        let client = reqwest::Client::builder()
            .no_proxy()
            .dns_resolver(Closed)
            .build()
            .unwrap();
        let source = client.get("http://chain.test").send().await.unwrap_err();
        let lost = anyhow::Error::from(Error::Http {
            chain: "Fake Pizza",
            source,
        });
        assert!(
            lost.chain()
                .any(|cause| cause.downcast_ref::<io::Error>().is_some()),
            "the test needs the closed pipe in the chain: {lost:?}"
        );
        assert!(!super::is_broken_pipe(&lost));
        assert!(!super::is_broken_pipe(&lost.context("placing the order")));
    }
}
