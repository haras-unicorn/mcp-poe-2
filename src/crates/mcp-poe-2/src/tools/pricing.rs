//! Prices of items, and what a whole build costs.

use anyhow::{Context, Result, bail};

use super::answers::{CostAnswer, CostLine, PriceAnswer, Total};
use super::market::{list_category, market_order, no_such_league};
use super::requests::{CostRequest, PriceRequest};
use crate::code;
use crate::engine::Engine;
use crate::model::Price;
use crate::ninja::Ninja;
use crate::prices;
use crate::settings::Settings;

/// What a build uses that may be bought
#[derive(Debug, Clone, PartialEq)]
pub struct Want {
  /// Where the build uses it
  pub used_in: String,
  /// What it is called
  pub name: String,
  /// The kind of item, for a unique
  pub base: Option<String>,
  /// How it is priced
  pub kind: WantKind,
}

/// Where the price of something comes from
#[derive(Debug, Clone, PartialEq)]
pub enum WantKind {
  /// A unique item, which has a price for each base and for corrupted and not
  Unique,
  /// Something traded in bulk, such as a rune or a soul core
  Bulk,
  /// A gem, which is listed only when it has a price
  Gem,
  /// Something that has no price, and why
  Unpriced(String),
}

/// Price items on poe.ninja. A category that cannot be had is a warning as
/// long as another could.
pub async fn price(
  ninja: &Ninja,
  settings: &Settings,
  request: &PriceRequest,
) -> Result<PriceAnswer> {
  let query = request.query.trim();
  if query.is_empty() {
    bail!("the query is empty");
  }
  let league = request.league.as_deref().unwrap_or(&settings.league);
  let categories: Vec<String> = if request.categories.is_empty() {
    settings
      .price_categories
      .iter()
      .chain(&settings.item_categories)
      .cloned()
      .collect()
  } else {
    request.categories.clone()
  };
  let limit = request
    .limit
    .unwrap_or(settings.max_results)
    .min(settings.max_results)
    .max(1);

  if categories.is_empty() {
    bail!("there are no categories to search");
  }

  let mut listed = Vec::new();
  let mut warnings = Vec::new();
  for category in &categories {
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
  let oldest = listed
    .iter()
    .map(|list| list.fetched_at)
    .min()
    .context("nothing was fetched")?;

  let everything = listed.into_iter().flat_map(|list| list.prices).collect();
  let found = prices::find(everything, query, limit, settings.search_slack);
  warnings.extend(
    found
      .results
      .iter()
      .filter(|price| is_thin(price, settings))
      .map(thin_warning),
  );
  if found.total == 0 {
    warnings.push(format!(
      "Nothing in the categories searched is called like {query}. Only what \
       poe.ninja lists is priced: bulk items and unique gear, not rares."
    ));
  }
  Ok(PriceAnswer {
    league: league.to_string(),
    source: SOURCE.to_string(),
    fetched_at: oldest.to_rfc3339(),
    categories,
    prices: found,
    warnings,
  })
}

/// What a build uses that may be bought: its unique items, and what is
/// socketed in them, and its gems
pub fn wants(
  engine: &Engine,
  settings: &Settings,
  build_code: &str,
) -> Result<Vec<Want>> {
  let xml = code::decode(build_code, settings.limits())?;
  engine.load(&xml)?;
  let summary = engine.summary()?;
  let mut wants = Vec::new();
  for slot in engine.items()? {
    let Some(name) = slot.name else {
      continue;
    };
    let rarity = slot.rarity.as_deref().unwrap_or("").to_ascii_lowercase();
    let kind = if rarity == "unique" {
      WantKind::Unique
    } else {
      WantKind::Unpriced(format!(
        "a {rarity} item has no price, because poe.ninja prices only unique \
         items and things that are traded in bulk"
      ))
    };
    wants.push(Want {
      used_in: slot.slot.clone(),
      name,
      base: slot.base,
      kind,
    });
    for (index, rune) in slot.runes.iter().enumerate() {
      if rune != "None" {
        wants.push(Want {
          used_in: format!("{} socket {}", slot.slot, index.saturating_add(1)),
          name: rune.clone(),
          base: None,
          kind: WantKind::Bulk,
        });
      }
    }
  }
  for group in &summary.skills {
    for gem in &group.gems {
      wants.push(Want {
        used_in: format!("skill group {}", group.index),
        name: gem.name.clone(),
        base: None,
        kind: WantKind::Gem,
      });
    }
  }
  Ok(wants)
}

/// Price what a build uses on poe.ninja. It asks for the lists it needs, and
/// those are kept for a while, so it is as light on poe.ninja as one `prices`
/// call, however many things the build uses.
pub async fn cost(
  ninja: &Ninja,
  settings: &Settings,
  request: &CostRequest,
  wants: Vec<Want>,
) -> Result<CostAnswer> {
  let league = request.league.as_deref().unwrap_or(&settings.league);
  let mut categories: Vec<&String> = Vec::new();
  if wants.iter().any(|want| want.kind == WantKind::Unique) {
    categories.extend(&settings.item_categories);
  }
  if wants
    .iter()
    .any(|want| matches!(want.kind, WantKind::Bulk | WantKind::Gem))
  {
    categories.extend(&settings.price_categories);
  }

  let mut listed = Vec::new();
  let mut warnings = Vec::new();
  for category in &categories {
    match list_category(ninja, settings, league, category).await {
      Ok(list) => listed.push(list),
      Err(error) => {
        warnings.push(format!("{category} could not be searched: {error:#}"));
      }
    }
  }
  if !categories.is_empty() {
    if listed.is_empty() {
      bail!("poe.ninja could not be asked: {}", warnings.join("; "));
    }
    if listed.iter().all(|list| list.prices.is_empty()) {
      return Err(no_such_league(ninja, league).await);
    }
  }
  let fetched_at = listed
    .iter()
    .map(|list| list.fetched_at)
    .min()
    .map(|fetched| fetched.to_rfc3339());
  let everything: Vec<Price> =
    listed.into_iter().flat_map(|list| list.prices).collect();

  let lines = cost_lines(wants, &everything, settings, &mut warnings);
  let sum = |field: fn(&Price) -> Option<f64>| -> f64 {
    lines
      .iter()
      .filter_map(|line| line.price.as_ref().and_then(field))
      .sum()
  };
  let total = Total {
    divine: sum(|price| price.divine),
    chaos: sum(|price| price.chaos),
    exalted: sum(|price| price.exalted),
  };
  let unpriced = lines.iter().filter(|line| line.price.is_none()).count();
  Ok(CostAnswer {
    league: league.to_string(),
    source: SOURCE.to_string(),
    fetched_at,
    lines,
    total,
    unpriced,
    warnings,
  })
}

fn cost_lines(
  wants: Vec<Want>,
  everything: &[Price],
  settings: &Settings,
  warnings: &mut Vec<String>,
) -> Vec<CostLine> {
  let mut lines = Vec::new();
  for want in wants {
    let (price, note) = match &want.kind {
      WantKind::Unpriced(note) => (None, Some(note.clone())),
      WantKind::Gem => match cheapest_match(everything, &want) {
        // NOTE: most gems have no price, because they are not traded, and
        // listing all of them would bury the ones that are
        None => continue,
        found => (found.cloned(), None),
      },
      WantKind::Unique | WantKind::Bulk => {
        match cheapest_match(everything, &want) {
          Some(found) => (Some(found.clone()), None),
          None => (
            None,
            Some("poe.ninja has no price under that name".to_string()),
          ),
        }
      }
    };
    if let Some(found) = &price
      && is_thin(found, settings)
    {
      warnings.push(thin_warning(found));
    }
    lines.push(CostLine {
      used_in: want.used_in,
      name: want.name,
      price,
      note,
    });
  }
  lines
}

// NOTE: the lists name a thing the same way Path of Building does, so an
// exact name is enough, and the one that is listed most is the market's
fn cheapest_match<'a>(prices: &'a [Price], want: &Want) -> Option<&'a Price> {
  let name = want.name.to_lowercase();
  let mut matching: Vec<&Price> = prices
    .iter()
    .filter(|price| price.name.to_lowercase() == name)
    .collect();
  if let Some(base) = &want.base {
    let same: Vec<&Price> = matching
      .iter()
      .copied()
      .filter(|price| {
        price
          .base
          .as_deref()
          .is_some_and(|each| each.eq_ignore_ascii_case(base))
      })
      .collect();
    if !same.is_empty() {
      matching = same;
    }
  }
  matching
    .into_iter()
    .max_by(|left, right| market_order(left, right))
}

fn is_thin(price: &Price, settings: &Settings) -> bool {
  price
    .volume
    .is_some_and(|volume| volume < settings.thin_volume)
    || price
      .listings
      .is_some_and(|listings| listings < settings.thin_listings)
}

fn thin_warning(price: &Price) -> String {
  format!(
    "{} was traded or listed little, so its price may be far off.",
    price.name
  )
}

// NOTE: what the answers call poe.ninja
pub(super) const SOURCE: &str = "poe.ninja";
