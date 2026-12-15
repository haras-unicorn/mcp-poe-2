//! Turning what poe.ninja says into prices, and finding the ones asked for.

use std::cmp::Ordering;
use std::collections::HashMap;

use crate::model::{Found, Price};
use crate::ninja::{Core, Entry, ItemOverview, Overview};
use crate::search;

/// Every price in the exchange's list of `category`
///
/// Prices come in the list's own unit, and are turned into divine, chaos and
/// exalted orbs. The currencies that make up the unit have no line of their
/// own, so they are added from the unit.
pub fn list(overview: &Overview, category: &str) -> Vec<Price> {
  let names: HashMap<&str, &str> = overview
    .items
    .iter()
    .chain(&overview.core.items)
    .map(|entry| (entry.id.as_str(), entry.name.as_str()))
    .collect();

  let mut prices: Vec<Price> = overview
    .lines
    .iter()
    .map(|line| Price {
      name: names
        .get(line.id.as_str())
        .map_or_else(|| line.id.clone(), |name| (*name).to_string()),
      base: None,
      category: category.to_string(),
      volume: finite(line.volume_primary_value),
      listings: None,
      corrupted: None,
      change_percent: line
        .sparkline
        .as_ref()
        .and_then(|spark| finite(spark.total_change)),
      ..amounts(&overview.core, line.primary_value)
    })
    .collect();

  let unit_currencies = overview.core.items.iter().filter(|entry| {
    entry.category == category
      && !overview.lines.iter().any(|line| line.id == entry.id)
  });
  for entry in unit_currencies {
    if let Some(value) = worth_in_primary(&overview.core, entry) {
      prices.push(Price {
        name: entry.name.clone(),
        category: category.to_string(),
        ..amounts(&overview.core, value)
      });
    }
  }
  prices
}

/// Every price in the list of the unique items of `category`
pub fn list_items(overview: &ItemOverview, category: &str) -> Vec<Price> {
  overview
    .lines
    .iter()
    .map(|line| Price {
      name: line.name.clone(),
      base: line.base_type.clone(),
      category: category.to_string(),
      listings: line.listing_count,
      corrupted: line.corrupted,
      change_percent: line
        .spark_line
        .as_ref()
        .and_then(|spark| finite(spark.total_change)),
      ..amounts(&overview.core, line.primary_value)
    })
    .collect()
}

/// The best `limit` prices for `query`, with how many matched in all. The
/// words are searched like everything else is (see [`search`]), the kind of
/// item a unique is made from counting as a detail. Of equal matches, the more
/// traded come first.
pub fn find(
  mut prices: Vec<Price>,
  query: &str,
  limit: usize,
  slack: u32,
) -> Found<Price> {
  prices.sort_by(|left, right| {
    more_traded(left, right)
      .then_with(|| left.name.cmp(&right.name))
      .then_with(|| left.base.cmp(&right.base))
  });
  search::find(prices, query, limit, slack)
}

// NOTE: the fields that are not about the amount are filled in by the caller,
// with struct update syntax, which is why the rest are empty here
fn amounts(core: &Core, value: f64) -> Price {
  Price {
    name: String::new(),
    base: None,
    category: String::new(),
    divine: in_currency(core, value, DIVINE),
    chaos: in_currency(core, value, CHAOS),
    exalted: in_currency(core, value, EXALTED),
    volume: None,
    listings: None,
    corrupted: None,
    change_percent: None,
  }
}

fn in_currency(core: &Core, value: f64, currency: &str) -> Option<f64> {
  let converted = if core.primary == currency {
    value
  } else {
    value * core.rates.get(currency)?
  };
  finite(Some(converted))
}

fn finite(value: Option<f64>) -> Option<f64> {
  value.filter(|value| value.is_finite())
}

// NOTE: the unit currencies are not priced by a line, so one is worth what
// the unit says: the unit itself is one, and the others are 1 / their rate
fn worth_in_primary(core: &Core, entry: &Entry) -> Option<f64> {
  if entry.id == core.primary {
    return Some(1.0);
  }
  core
    .rates
    .get(&entry.id)
    .filter(|rate| **rate > 0.0 && rate.is_finite())
    .map(|rate| 1.0 / rate)
}

fn more_traded(left: &Price, right: &Price) -> Ordering {
  right
    .volume
    .unwrap_or(0.0)
    .total_cmp(&left.volume.unwrap_or(0.0))
    .then_with(|| right.listings.cmp(&left.listings))
}

// NOTE: poe.ninja's ids of the three currencies that prices are quoted in
const DIVINE: &str = "divine";
const CHAOS: &str = "chaos";
const EXALTED: &str = "exalted";

#[cfg(test)]
mod tests {
  use super::*;

  const SLACK: u32 = 2;

  fn overview() -> Overview {
    serde_json::from_str(
      r#"{
        "core": {
          "items": [
            { "id": "divine", "name": "Divine Orb", "category": "Currency" },
            { "id": "exalted", "name": "Exalted Orb", "category": "Currency" },
            { "id": "chaos", "name": "Chaos Orb", "category": "Currency" }
          ],
          "rates": { "exalted": 200.0, "chaos": 25.0 },
          "primary": "divine",
          "secondary": "chaos"
        },
        "lines": [
          { "id": "mirror", "primaryValue": 800.0, "volumePrimaryValue": 7000.0,
            "sparkline": { "totalChange": 5.5, "data": [null, 1.0] } },
          { "id": "regal", "primaryValue": 0.01, "volumePrimaryValue": 0.5 },
          { "id": "hinekoras-lock", "primaryValue": 200.0,
            "volumePrimaryValue": 9000.0 }
        ],
        "items": [
          { "id": "mirror", "name": "Mirror of Kalandra", "category": "Currency" },
          { "id": "regal", "name": "Regal Orb", "category": "Currency" },
          { "id": "hinekoras-lock", "name": "Hinekora's Lock", "category": "Currency" }
        ]
      }"#,
    )
    .unwrap()
  }

  fn uniques() -> ItemOverview {
    serde_json::from_str(
      r#"{
        "core": {
          "items": [],
          "rates": { "exalted": 200.0, "chaos": 25.0 },
          "primary": "divine",
          "secondary": "chaos"
        },
        "lines": [
          { "id": 1, "name": "Sable Edge", "baseType": "Covetous Blade",
            "primaryValue": 2.0, "listingCount": 40, "corrupted": false,
            "sparkLine": { "totalChange": -3.0, "data": [] } },
          { "id": 2, "name": "Sable Edge", "baseType": "Covetous Blade",
            "primaryValue": 1.0, "listingCount": 2, "corrupted": true },
          { "id": 3, "name": "Runeseeker's Call", "baseType": "Runic Fork",
            "primaryValue": 4.0, "listingCount": 28 }
        ]
      }"#,
    )
    .unwrap()
  }

  #[test]
  fn a_price_is_given_in_the_three_currencies() {
    let prices = list(&overview(), "Currency");
    let mirror = prices
      .iter()
      .find(|p| p.name == "Mirror of Kalandra")
      .unwrap();
    assert_eq!(mirror.divine, Some(800.0));
    assert_eq!(mirror.chaos, Some(20_000.0));
    assert_eq!(mirror.exalted, Some(160_000.0));
    assert_eq!(mirror.volume, Some(7000.0));
    assert_eq!(mirror.change_percent, Some(5.5));
  }

  #[test]
  fn the_currencies_of_the_unit_are_priced_from_the_unit() {
    let prices = list(&overview(), "Currency");
    let chaos = prices.iter().find(|p| p.name == "Chaos Orb").unwrap();
    assert!((chaos.chaos.unwrap() - 1.0).abs() < 1e-9);
    assert!((chaos.divine.unwrap() - 0.04).abs() < 1e-9);
    let divine = prices.iter().find(|p| p.name == "Divine Orb").unwrap();
    assert_eq!(divine.divine, Some(1.0));
    assert_eq!(divine.chaos, Some(25.0));
    assert_eq!(divine.volume, None);
  }

  #[test]
  fn the_unit_is_not_added_to_other_categories() {
    let prices = list(&overview(), "Fragments");
    assert!(prices.iter().all(|price| price.name != "Chaos Orb"));
  }

  #[test]
  fn unique_items_keep_their_base_listings_and_corruption() {
    let prices = list_items(&uniques(), "UniqueWeapons");
    assert_eq!(prices.len(), 3);
    let sable = &prices[0];
    assert_eq!(sable.base.as_deref(), Some("Covetous Blade"));
    assert_eq!(sable.listings, Some(40));
    assert_eq!(sable.corrupted, Some(false));
    assert_eq!(sable.chaos, Some(50.0));
    assert_eq!(sable.change_percent, Some(-3.0));
    assert_eq!(sable.volume, None);
  }

  #[test]
  fn the_base_of_a_unique_can_be_part_of_the_query() {
    let prices = list_items(&uniques(), "UniqueWeapons");
    let found = find(prices.clone(), "covetous blade sable", 5, SLACK);
    assert_eq!(found.total, 2);
    let found = find(prices, "runic fork", 5, SLACK);
    assert_eq!(found.results[0].name, "Runeseeker's Call");
  }

  #[test]
  fn the_most_listed_of_the_same_unique_comes_first() {
    let found = find(
      list_items(&uniques(), "UniqueWeapons"),
      "sable edge",
      5,
      SLACK,
    );
    assert_eq!(found.results[0].listings, Some(40));
    assert_eq!(found.results[1].listings, Some(2));
  }

  #[test]
  fn a_name_that_is_the_query_comes_first() {
    let found = find(list(&overview(), "Currency"), "regal orb", 5, SLACK);
    assert_eq!(found.results[0].name, "Regal Orb");
  }

  #[test]
  fn words_match_in_any_order_and_apostrophes_do_not_matter() {
    let found = find(list(&overview(), "Currency"), "LOCK hinekoras", 5, SLACK);
    assert_eq!(found.total, 1);
    assert_eq!(found.results[0].name, "Hinekora's Lock");
  }

  #[test]
  fn a_name_with_letters_missing_is_still_found() {
    let prices = list(&overview(), "Currency");
    let found = find(prices.clone(), "hinkora lock", 5, SLACK);
    assert_eq!(found.results[0].name, "Hinekora's Lock");
    let found = find(prices, "mirr kalandra", 5, SLACK);
    assert_eq!(found.results[0].name, "Mirror of Kalandra");
  }

  #[test]
  fn the_limit_cuts_but_the_total_stays() {
    let found = find(list(&overview(), "Currency"), "orb", 2, SLACK);
    assert_eq!(found.total, 4);
    assert_eq!(found.results.len(), 2);
  }

  #[test]
  fn nothing_matches_nothing() {
    assert_eq!(
      find(list(&overview(), "Currency"), "zzz", 5, SLACK).total,
      0
    );
    assert_eq!(find(list(&overview(), "Currency"), "  ", 5, SLACK).total, 0);
  }
}
