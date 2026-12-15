//! The configuration: a file, then the environment on top of it.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use config::{Config as Sources, Environment, File, FileFormat};
use mcp_poe_2::settings::Settings;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// What the server runs with. Every key can be set in the configuration file,
/// and in the environment as `MCP_POE_2__<KEY>`, for example `MCP_POE_2__POB_SRC`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub struct Config {
  /// A checkout of the source of Path of Building for Path of Exile 2 to use
  /// instead of the one in the binary, for trying another version. The source
  /// is the game data and the calculation engine.
  pub pob_src: Option<PathBuf>,

  /// What to log, as a level like `info` or a filter like `warn,mcp_poe_2=debug`
  pub log_level: String,

  /// The tunables of the tools
  #[serde(flatten)]
  pub settings: Settings,
}

impl Config {
  /// Read the configuration from the file at `path`, which has to exist, or
  /// from `mcp-poe-2.toml` in the current directory when there is no `path`, which
  /// may be missing. The environment is read last, so it wins. Passing
  /// `environment` stands in for the real one.
  pub fn load(
    path: Option<&Path>,
    environment: Option<HashMap<String, String>>,
  ) -> Result<Self> {
    let file = match path {
      Some(path) => File::from(path).format(FileFormat::Toml).required(true),
      None => File::new(DEFAULT_FILE, FileFormat::Toml).required(false),
    };
    Sources::builder()
      .add_source(file)
      .add_source(
        Environment::with_prefix(ENVIRONMENT_PREFIX)
          .prefix_separator(SEPARATOR)
          .separator(SEPARATOR)
          .try_parsing(true)
          .list_separator(",")
          .with_list_parse_key("headline_stats")
          .with_list_parse_key("price_categories")
          .with_list_parse_key("item_categories")
          .source(environment),
      )
      .build()
      .context("could not read the configuration")?
      .try_deserialize()
      .context("the configuration is not valid")
  }
}

impl Default for Config {
  fn default() -> Self {
    Self {
      pob_src: None,
      log_level: "info".to_string(),
      settings: Settings::default(),
    }
  }
}

// NOTE: the program is called mcp-poe-2, so its file and its environment variables
// are named after it
const DEFAULT_FILE: &str = "mcp-poe-2.toml";
const ENVIRONMENT_PREFIX: &str = "MCP_POE_2";
const SEPARATOR: &str = "__";

#[cfg(test)]
mod tests {
  use super::*;

  fn environment(entries: &[(&str, &str)]) -> Option<HashMap<String, String>> {
    Some(
      entries
        .iter()
        .map(|(key, value)| ((*key).to_string(), (*value).to_string()))
        .collect(),
    )
  }

  fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/config.toml")
  }

  #[test]
  fn nothing_set_means_the_defaults() {
    assert_eq!(
      Config::load(None, environment(&[])).unwrap(),
      Config::default()
    );
  }

  #[test]
  fn the_environment_sets_keys_with_the_program_name_in_front() {
    let config = Config::load(
      None,
      environment(&[
        ("MCP_POE_2__POB_SRC", "/pob"),
        ("MCP_POE_2__LOG_LEVEL", "debug"),
        ("MCP_POE_2__MAX_RESULTS", "5"),
        ("MCP_POE_2__STAT_TOLERANCE", "0.5"),
        ("MCP_POE_2__HEADLINE_STATS", "Life,Mana"),
        ("OTHER__MAX_RESULTS", "99"),
      ]),
    )
    .unwrap();
    assert_eq!(config.pob_src, Some(PathBuf::from("/pob")));
    assert_eq!(config.log_level, "debug");
    assert_eq!(config.settings.max_results, 5);
    assert_eq!(config.settings.stat_tolerance, 0.5);
    assert_eq!(config.settings.headline_stats, ["Life", "Mana"]);
  }

  #[test]
  fn the_file_sets_keys_and_the_environment_wins() {
    let config = Config::load(
      Some(&fixture()),
      environment(&[("MCP_POE_2__MAX_RESULTS", "5")]),
    )
    .unwrap();
    assert_eq!(config.log_level, "warn");
    assert_eq!(config.settings.page_size, 3);
    assert_eq!(config.settings.max_results, 5);
  }

  #[test]
  fn a_file_that_was_asked_for_has_to_exist() {
    let missing = Path::new("/nowhere/mcp-poe-2.toml");
    assert!(Config::load(Some(missing), environment(&[])).is_err());
  }

  #[test]
  fn a_value_of_the_wrong_kind_is_refused() {
    let result =
      Config::load(None, environment(&[("MCP_POE_2__MAX_RESULTS", "many")]));
    assert!(result.is_err());
  }
}
