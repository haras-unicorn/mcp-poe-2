//! Price lists from poe.ninja that the tools share, and the market price of
//! each unique, for a search that is limited by price.

use std::collections::HashMap;

use anyhow::{Result, bail};

use crate::model::Price;
use crate::ninja::Ninja;
use crate::prices;
use crate::settings::Settings;

/// What uniques cost, fetched for a search that is limited by price
#[derive(Debug, Clone, PartialEq)]
pub struct MarketPrices {
  /// The league
  pub league: String,
  /// The oldest time that a list was fetched
  pub fetched_at: Option<String>,
  /// The price of each unique in divine orbs, by its name in lower case
  pub prices: HashMap<String, f64>,
  /// Lists that could not be fetched
  pub warnings: Vec<String>,
}

/// Fetch what uniques cost, one price for each name, which is the market's
/// (see [`market_order`])
pub async fn market_prices(
  ninja: &Ninja,
  settings: &Settings,
  league: Option<&str>,
) -> Result<MarketPrices> {
  let league = league.unwrap_or(&settings.league);
  let mut listed = Vec::new();
  let mut warnings = Vec::new();
  for category in &settings.item_categories {
    match list_category(ninja, settings, league, category).await {
      Ok(list) => listed.push(list),
      Err(error) => {
        warnings.push(format!("{category} could not be searched: {error:#}"));
      }
    }
  }
  if listed.is_empty() {
    bail!("poe.ninja could not be asked: {}", warnings.join("; "));
  }
  if listed.iter().all(|list| list.prices.is_empty()) {
    return Err(no_such_league(ninja, league).await);
  }
  let fetched_at = listed
    .iter()
    .map(|list| list.fetched_at)
    .min()
    .map(|fetched| fetched.to_rfc3339());
  let everything: Vec<Price> =
    listed.into_iter().flat_map(|list| list.prices).collect();
  Ok(MarketPrices {
    league: league.to_string(),
    fetched_at,
    prices: market_by_name(&everything),
    warnings,
  })
}

fn market_by_name(prices: &[Price]) -> HashMap<String, f64> {
  let mut chosen: HashMap<String, &Price> = HashMap::new();
  for price in prices {
    let name = price.name.to_lowercase();
    let better = chosen.get(&name).is_none_or(|held| {
      market_order(price, held) == std::cmp::Ordering::Greater
    });
    if better {
      chosen.insert(name, price);
    }
  }
  chosen
    .into_iter()
    .filter_map(|(name, price)| price.divine.map(|divine| (name, divine)))
    .collect()
}

// NOTE: the one that is listed most is the market's, and when that ties, the
// one that is traded most
pub(super) fn market_order(left: &Price, right: &Price) -> std::cmp::Ordering {
  left
    .listings
    .unwrap_or(0)
    .cmp(&right.listings.unwrap_or(0))
    .then(
      left
        .volume
        .unwrap_or(0.0)
        .total_cmp(&right.volume.unwrap_or(0.0)),
    )
}

pub(super) struct Listed {
  pub(super) prices: Vec<Price>,
  pub(super) fetched_at: chrono::DateTime<chrono::Utc>,
}

pub(super) async fn list_category(
  ninja: &Ninja,
  settings: &Settings,
  league: &str,
  category: &str,
) -> Result<Listed> {
  if settings.item_categories.iter().any(|name| name == category) {
    let fetched = ninja.items(league, category).await?;
    Ok(Listed {
      prices: prices::list_items(&fetched.overview, category),
      fetched_at: fetched.fetched_at,
    })
  } else {
    let fetched = ninja.exchange(league, category).await?;
    Ok(Listed {
      prices: prices::list(&fetched.overview, category),
      fetched_at: fetched.fetched_at,
    })
  }
}

pub(super) async fn no_such_league(
  ninja: &Ninja,
  league: &str,
) -> anyhow::Error {
  match ninja.leagues().await {
    Ok(leagues) => anyhow::anyhow!(
      "poe.ninja has no prices for the league {league}. Its leagues are: {}",
      leagues.join(", ")
    ),
    Err(error) => anyhow::anyhow!(
      "poe.ninja has no prices for the league {league}, and its leagues could \
       not be listed: {error:#}"
    ),
  }
}
