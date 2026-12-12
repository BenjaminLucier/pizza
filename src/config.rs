//! The optional config file with your details, so every order doesn't need them as flags.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use etcetera::BaseStrategy;
use serde::{Deserialize, Serialize};

use crate::chain::ChainId;
use crate::model::Country;

/// What the config file can hold. Every field is optional; flags and `PIZZA_*` environment
/// variables override it.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Config {
    /// First and last name, such as `Ada Lovelace`.
    pub(crate) name: Option<String>,
    pub(crate) email: Option<String>,
    pub(crate) phone: Option<String>,
    /// The delivery address, on one line.
    pub(crate) address: Option<String>,
    /// The chain to order from.
    pub(crate) chain: Option<ChainId>,
    pub(crate) country: Option<Country>,
    /// A favourite store, by the config's chain's store ID.
    pub(crate) store: Option<String>,
}

pub(crate) const TEMPLATE: &str = r#"# pizza's config file. Every line is optional: flags and PIZZA_* environment variables win.
# Card details are never read from or written to this file.

# name = "Ada Lovelace"
# email = "ada@example.com"
# phone = "415-555-0100"
# address = "222 2nd St, San Francisco, CA 94105"
# chain = "dominos"
# country = "us"
# store = "7764"      # a store of the chain above; `pizza stores` finds one
"#;

impl Config {
    /// The file's path: `--config`/`$PIZZA_CONFIG`, or `config.toml` in the platform's config
    /// directory (`~/.config/pizza/` on Linux and macOS).
    pub(crate) fn path(over: Option<PathBuf>) -> Result<PathBuf> {
        if let Some(path) = over {
            return Ok(path);
        }
        let strategy = etcetera::choose_base_strategy().context("finding your home directory")?;
        Ok(strategy.config_dir().join("pizza").join("config.toml"))
    }

    /// Reads the file, or the empty config when there isn't one.
    pub(crate) fn load(path: &Path) -> Result<Self> {
        match fs::read_to_string(path) {
            Ok(text) => {
                toml::from_str(&text).with_context(|| format!("reading {}", path.display()))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e).with_context(|| format!("reading {}", path.display())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Config, TEMPLATE};

    #[test]
    fn the_template_parses_once_uncommented() {
        let uncommented: String = TEMPLATE
            .lines()
            .filter_map(|line| line.strip_prefix("# ").filter(|l| l.contains(" = ")))
            .map(|line| line.split("  #").next().unwrap())
            .collect::<Vec<_>>()
            .join("\n");
        let config: Config = toml::from_str(&uncommented).unwrap();
        assert_eq!(config.store.as_deref(), Some("7764"));
        assert_eq!(config.chain, Some(crate::chain::ChainId::Dominos));
    }
}
