//! The tunables of the server. The binary reads them from its configuration,
//! and the defaults are the values worth starting with.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::code::Limits;

/// What the server can be tuned with
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub struct Settings {
  /// The stats a calculation reports when the caller does not name any
  pub headline_stats: Vec<String>,

  /// The most results a lookup returns
  pub max_results: usize,

  /// How many items a page of a long answer holds, in every tool that takes
  /// a `page`
  pub page_size: usize,

  /// How many lines a page of text holds, such as the lines that show how a
  /// stat was worked out. A line is shorter than the items of a list, so this
  /// is more than `page_size`.
  pub table_page_size: usize,

  /// The stats that the dps section of `inspect` reports for a skill, as
  /// Path of Building names them
  pub dps_stats: Vec<String>,

  /// How long what a tool calculated is kept, in seconds, so that the next
  /// page of it does not calculate it again
  pub page_cache_seconds: u64,

  /// How many calculated answers are kept at once, which is how many lists the
  /// pages are cut from. The least used go first.
  pub max_pages_kept: u64,

  /// How many passive points away a node may be for `report` to score it when
  /// the caller names no distance. Every node scored is a calculation, so a
  /// bigger number is slower.
  pub power_reach: u32,

  /// The furthest `report` may be asked to look, in passive points
  pub max_power_reach: u32,

  /// The most calculations a search of `optimize` makes, which is what a
  /// caller may lower and not raise
  pub optimize_evaluations: u32,

  /// The longest a search of `optimize` runs, in seconds, which is what a
  /// caller may lower and not raise
  pub optimize_seconds: u64,

  /// How much better a result of `optimize` has to be than what it started
  /// from for a move to count, as a share of the stat. It keeps the search
  /// from making changes for a gain that is noise.
  pub optimize_min_gain: f64,

  /// How many moves that look best `optimize` calculates for real in each
  /// round, out of the many that its estimates rank
  pub optimize_verify: usize,

  /// How many passive points away a node may be for `optimize` to take it.
  /// A node further away takes the nodes on the way with it, and the search
  /// drops that many to pay for it.
  pub optimize_reach: u32,

  /// How many letters more than its own length the letters of a word of a
  /// search may be spread over in a name. A word with letters missing still
  /// matches, and a bigger number lets more of them be missing, and lets more
  /// nonsense match too.
  pub search_slack: u32,

  /// A stat that moves by less than this did not change
  pub stat_tolerance: f64,

  /// The longest PoB code accepted, in bytes
  pub max_code_bytes: usize,

  /// How long the code of a build that is read from a link is kept before the
  /// link is asked again, in seconds. A build on a page changes about as often
  /// as the game does, and a tool asks for it again with every page of an
  /// answer.
  pub link_cache_seconds: u64,

  /// How many links have their code kept at once
  pub max_links_kept: u64,

  /// The most a PoB code may inflate to, in bytes
  pub max_inflated_bytes: usize,

  /// The most distinct messages kept from what PoB prints while it works
  pub max_console_lines: usize,

  /// The league that prices are for when the caller names none, by the name
  /// poe.ninja shows, for example `Standard`. It changes every league, and
  /// the answer to a league poe.ninja has no prices for lists the ones it has.
  pub league: String,

  /// The poe.ninja exchange categories, of things that are traded in bulk,
  /// that are searched for prices when the caller names none
  pub price_categories: Vec<String>,

  /// The poe.ninja categories of unique items, which are priced one by one,
  /// that are searched for prices when the caller names none. A category the
  /// caller names is looked for here first, and in the exchange otherwise.
  pub item_categories: Vec<String>,

  /// Where poe.ninja's API starts, without a trailing slash
  pub ninja_url: String,

  /// How poe.ninja can reach whoever runs this server, for example an email
  /// address or a link. poe.ninja asks the programs that use its API to say
  /// who they are, so it is added to the name the server gives poe.ninja, and
  /// to nobody else. Leave it out to give only the name and version.
  pub ninja_contact: Option<String>,

  /// How long a price list is kept before poe.ninja is asked again, in
  /// seconds. poe.ninja refreshes its Path of Exile 2 prices about once an
  /// hour and blocks clients that ask too much, so this is also what keeps a
  /// chatty AI from being refused.
  pub price_cache_seconds: u64,

  /// How long to wait for poe.ninja, in seconds
  pub request_timeout_seconds: u64,

  /// The most that poe.ninja may answer with, in bytes
  pub max_price_bytes: usize,

  /// An exchange price with less traded than this, in divine orbs, is called
  /// thin: it comes from a few trades and may be far off
  pub thin_volume: f64,

  /// A unique item with fewer for sale than this is called thin as well
  pub thin_listings: u64,
}

impl Settings {
  /// The size limits that PoB codes are read with
  pub fn limits(&self) -> Limits {
    Limits {
      max_code_bytes: self.max_code_bytes,
      max_inflated_bytes: self.max_inflated_bytes,
    }
  }
}

impl Default for Settings {
  fn default() -> Self {
    Self {
      headline_stats: [
        "FullDPS",
        "CombinedDPS",
        "TotalDPS",
        "TotalDotDPS",
        "AverageHit",
        "Speed",
        "CritChance",
        "CritMultiplier",
        "HitChance",
        "Life",
        "Mana",
        "EnergyShield",
        "Armour",
        "Evasion",
        "Spirit",
        "SpiritUnreserved",
        "FireResist",
        "ColdResist",
        "LightningResist",
        "ChaosResist",
        "TotalEHP",
        "MovementSpeedMod",
        "Str",
        "Dex",
        "Int",
      ]
      .map(String::from)
      .to_vec(),
      table_page_size: 40,
      dps_stats: [
        "FullDPS",
        "CombinedDPS",
        "TotalDPS",
        "TotalDotDPS",
        "WithIgniteDPS",
        "WithBleedDPS",
        "WithPoisonDPS",
        "CullingDPS",
        "AverageHit",
        "Speed",
        "HitChance",
        "CritChance",
        "CritMultiplier",
      ]
      .map(String::from)
      .to_vec(),
      max_results: 25,
      page_size: 30,
      page_cache_seconds: 900,
      max_pages_kept: 64,
      optimize_evaluations: 5000,
      optimize_seconds: 30,
      optimize_min_gain: 0.0005,
      optimize_verify: 40,
      optimize_reach: 2,
      power_reach: 4,
      max_power_reach: 8,
      search_slack: 2,
      stat_tolerance: 1e-9,
      max_code_bytes: 1_048_576,
      link_cache_seconds: 3600,
      max_links_kept: 64,
      max_inflated_bytes: 67_108_864,
      max_console_lines: 200,
      league: "Conquerors of Wraeclast".to_string(),
      price_categories: [
        "Currency",
        "Fragments",
        "Abyss",
        "UncutGems",
        "LineageSupportGems",
        "Essences",
        "SoulCores",
        "Idols",
        "Runes",
        "Ritual",
      ]
      .map(String::from)
      .to_vec(),
      item_categories: [
        "UniqueWeapons",
        "UniqueArmours",
        "UniqueAccessories",
        "UniqueJewels",
        "UniqueFlasks",
      ]
      .map(String::from)
      .to_vec(),
      ninja_url: "https://poe.ninja/poe2/api".to_string(),
      ninja_contact: None,
      price_cache_seconds: 3600,
      request_timeout_seconds: 20,
      max_price_bytes: 8_388_608,
      thin_volume: 1.0,
      thin_listings: 3,
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn missing_keys_fall_back_to_the_defaults() {
    let settings: Settings =
      serde_json::from_str(r#"{ "max_results": 3 }"#).unwrap();
    assert_eq!(settings.max_results, 3);
    assert_eq!(settings.page_size, Settings::default().page_size);
  }

  #[test]
  fn the_limits_follow_the_settings() {
    let limits = Settings::default().limits();
    assert_eq!(limits.max_code_bytes, 1_048_576);
    assert_eq!(limits.max_inflated_bytes, 67_108_864);
  }
}
