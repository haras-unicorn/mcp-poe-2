//! poe.ninja, where the prices come from.
//!
//! This is the only module that talks to it. poe.ninja has two lists of
//! prices: the exchange, where currency, runes and the like are traded in
//! bulk, and the items, where each unique item is priced by itself.
//! A list is asked for by league and category, and kept for a while so that
//! poe.ninja is not asked the same thing again and again. What an answer means
//! is the business of [`crate::prices`].
//!
//! The client is made by the caller, because the choice of TLS and of root
//! certificates is the binary's.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use chrono::{DateTime, Utc};
use moka::sync::Cache;
use reqwest::{Client, Url};
use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::settings::Settings;

/// What the exchange knows about a league and a category of items
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Overview {
  /// The unit that prices are in, and the other currencies' rates to it
  pub core: Core,
  /// The price of each item
  #[serde(default)]
  pub lines: Vec<Line>,
  /// The names of the items in `lines`
  #[serde(default)]
  pub items: Vec<Entry>,
}

/// What the item list knows about a league and a category of unique items
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ItemOverview {
  /// The unit that prices are in, and the other currencies' rates to it
  pub core: Core,
  /// The price of each item
  #[serde(default)]
  pub lines: Vec<ItemLine>,
}

/// The unit of an overview
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Core {
  /// The currencies that are the unit, with their names
  #[serde(default)]
  pub items: Vec<Entry>,
  /// How many of each currency one unit of `primary` is worth
  #[serde(default)]
  pub rates: HashMap<String, f64>,
  /// The id of the currency that the values of the lines are in
  pub primary: String,
}

/// An item's name
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Entry {
  /// The id that the lines use
  pub id: String,
  /// The name the game shows
  pub name: String,
  /// The category
  #[serde(default)]
  pub category: String,
}

/// The price of something on the exchange
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Line {
  /// The id of the item
  pub id: String,
  /// The price, in the primary currency
  pub primary_value: f64,
  /// What was traded, in the primary currency
  #[serde(default)]
  pub volume_primary_value: Option<f64>,
  /// How the price moved lately
  #[serde(default)]
  pub sparkline: Option<Sparkline>,
}

/// The price of a unique item
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemLine {
  /// The item's name
  pub name: String,
  /// The kind of item it is made from. The same unique has a line for each.
  #[serde(default)]
  pub base_type: Option<String>,
  /// The price, in the primary currency
  pub primary_value: f64,
  /// How many are for sale
  #[serde(default)]
  pub listing_count: Option<u64>,
  /// Whether this line is for corrupted ones
  #[serde(default)]
  pub corrupted: Option<bool>,
  /// How the price moved lately, which poe.ninja spells differently here
  #[serde(default, rename = "sparkLine")]
  pub spark_line: Option<Sparkline>,
}

/// How a price moved
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sparkline {
  /// The change over the whole chart, in percent
  #[serde(default)]
  pub total_change: Option<f64>,
}

/// A list and when it was fetched
#[derive(Debug)]
pub struct Fetched<T> {
  /// What poe.ninja answered
  pub overview: Arc<T>,
  /// When poe.ninja was asked
  pub fetched_at: DateTime<Utc>,
}

// NOTE: derived `Clone` would ask for `T: Clone`, and only the `Arc` is cloned
impl<T> Clone for Fetched<T> {
  fn clone(&self) -> Self {
    Self {
      overview: Arc::clone(&self.overview),
      fetched_at: self.fetched_at,
    }
  }
}

/// A poe.ninja client that remembers what it was told
pub struct Ninja {
  client: Client,
  base_url: String,
  max_bytes: usize,
  user_agent: String,
  exchange: Remembered<Overview>,
  items: Remembered<ItemOverview>,
  leagues: Cache<(), Vec<String>>,
}

// NOTE: the league and the category map to what poe.ninja answered
type Remembered<T> = Cache<(String, String), Fetched<T>>;

impl Ninja {
  /// A client that asks poe.ninja with `client`, as `settings` say
  pub fn new(client: Client, settings: &Settings) -> Self {
    let lifetime = Duration::from_secs(settings.price_cache_seconds);
    Self {
      client,
      base_url: settings.ninja_url.trim_end_matches('/').to_string(),
      max_bytes: settings.max_price_bytes,
      user_agent: match &settings.ninja_contact {
        Some(contact) => format!("{} ({contact})", crate::USER_AGENT),
        None => crate::USER_AGENT.to_string(),
      },
      exchange: Cache::builder().time_to_live(lifetime).build(),
      items: Cache::builder().time_to_live(lifetime).build(),
      leagues: Cache::builder().time_to_live(lifetime).build(),
    }
  }

  /// The exchange's prices of `category` in `league`, from memory when recent
  pub async fn exchange(
    &self,
    league: &str,
    category: &str,
  ) -> Result<Fetched<Overview>> {
    self
      .overview(
        &self.exchange,
        "economy/exchange/current/overview",
        league,
        category,
      )
      .await
  }

  /// The prices of the unique items of `category` in `league`, from memory
  /// when recent
  pub async fn items(
    &self,
    league: &str,
    category: &str,
  ) -> Result<Fetched<ItemOverview>> {
    self
      .overview(
        &self.items,
        "economy/stash/current/item/overview",
        league,
        category,
      )
      .await
  }

  /// The names of the leagues poe.ninja has prices for
  pub async fn leagues(&self) -> Result<Vec<String>> {
    if let Some(leagues) = self.leagues.get(&()) {
      return Ok(leagues);
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct IndexState {
      economy_leagues: Vec<League>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct League {
      display_name: String,
    }
    let url = Url::parse(&format!("{}/data/index-state", self.base_url))
      .context("could not make the address of poe.ninja")?;
    let state: IndexState = self.get(url).await?;
    let leagues: Vec<String> = state
      .economy_leagues
      .into_iter()
      .map(|league| league.display_name)
      .collect();
    self.leagues.insert((), leagues.clone());
    Ok(leagues)
  }

  async fn overview<T: DeserializeOwned + Send + Sync + 'static>(
    &self,
    memory: &Remembered<T>,
    path: &str,
    league: &str,
    category: &str,
  ) -> Result<Fetched<T>> {
    let key = (league.to_string(), category.to_string());
    if let Some(fetched) = memory.get(&key) {
      return Ok(fetched);
    }
    let url = Url::parse_with_params(
      &format!("{}/{path}", self.base_url),
      [("league", league), ("type", category)],
    )
    .context("could not make the address of poe.ninja")?;
    let fetched = Fetched {
      overview: Arc::new(self.get(url).await?),
      fetched_at: Utc::now(),
    };
    memory.insert(key, fetched.clone());
    Ok(fetched)
  }

  async fn get<T: DeserializeOwned>(&self, url: Url) -> Result<T> {
    let mut response = self
      .client
      .get(url)
      .header(reqwest::header::USER_AGENT, &self.user_agent)
      .send()
      .await
      .context("could not reach poe.ninja")?
      .error_for_status()
      .context("poe.ninja refused")?;
    let mut body = Vec::new();
    while let Some(chunk) = response
      .chunk()
      .await
      .context("poe.ninja stopped answering")?
    {
      if body.len().saturating_add(chunk.len()) > self.max_bytes {
        bail!("poe.ninja answered with more than {} bytes", self.max_bytes);
      }
      body.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&body)
      .context("poe.ninja answered with something unexpected")
  }
}
