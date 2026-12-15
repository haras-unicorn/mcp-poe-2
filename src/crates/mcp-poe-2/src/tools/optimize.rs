//! The search for changes that make a stat higher.

use std::time::Duration;

use anyhow::{Result, bail};

use super::answers::{OptimizeAnswer, PriceNote, Standing};
use super::loading::{load, warnings_of};
use super::market::MarketPrices;
use super::pricing::SOURCE;
use super::requests::OptimizeRequest;
use crate::engine::Engine;
use crate::model::Constraint;
use crate::optimize::{self, Kind, Market, Options, Stopped};
use crate::pages::{Pages, key};
use crate::settings::Settings;
use crate::stats::Stats;

/// Search for changes that make a stat as high as it can be while others
/// hold. The answer is cached by what was asked, so the next page of the steps
/// is not searched for again.
pub fn optimize(
  engine: &Engine,
  settings: &Settings,
  pages: &Pages,
  request: &OptimizeRequest,
  build_code: &str,
  market: Option<&MarketPrices>,
) -> Result<OptimizeAnswer> {
  check(&request.constraints)?;
  let asked = format!(
    "{:?}",
    OptimizeRequest {
      page: None,
      ..request.clone()
    }
  );
  let found = pages.cached(&key("optimize", &[build_code, &asked]), || {
    let mut warnings = Vec::new();
    let options = options_for(request, settings, market, &mut warnings)?;
    load(engine, settings, build_code)?;
    let outcome = optimize::search(engine, &options)?;

    let versions = engine.versions()?;
    let summary = engine.summary()?;
    warnings.extend(warnings_of(engine, &summary, &versions)?);
    warnings.extend(outcome.warnings.iter().cloned());
    if outcome.steps.is_empty() && outcome.stopped == Stopped::NothingBetter {
      warnings.push(
        "Nothing that was tried makes the build better under the limits."
          .to_string(),
      );
    }
    let value =
      |stats: &Stats, stat: &str| stats.get(stat).copied().unwrap_or(0.0);
    let answer = OptimizeAnswer {
      before: value(&outcome.before, &request.maximize),
      after: value(&outcome.after, &request.maximize),
      maximize: request.maximize.clone(),
      constraints: request
        .constraints
        .iter()
        .map(|constraint| Standing {
          constraint: constraint.clone(),
          before: value(&outcome.before, &constraint.stat),
          after: value(&outcome.after, &constraint.stat),
        })
        .collect(),
      changes: outcome
        .steps
        .iter()
        .flat_map(|step| step.changes.iter().cloned())
        .collect(),
      steps: pages.page(&outcome.steps, None)?,
      stopped: outcome.stopped,
      evaluations: outcome.evaluations,
      prices: match (&options.market, market) {
        (Some(limit), Some(fetched)) => Some(PriceNote {
          league: fetched.league.clone(),
          source: SOURCE.to_string(),
          fetched_at: fetched.fetched_at.clone(),
          max_divine: limit.max_divine,
        }),
        _ => None,
      },
      warnings,
      versions,
    };
    Ok((answer, outcome.steps))
  })?;
  let (answer, steps) = &*found;
  Ok(OptimizeAnswer {
    steps: pages.page(steps, request.page)?,
    ..answer.clone()
  })
}

fn check(constraints: &[Constraint]) -> Result<()> {
  for constraint in constraints {
    match (constraint.at_least, constraint.at_most) {
      (None, None) => bail!(
        "the constraint on {} has no limit: give `at_least`, `at_most` or both",
        constraint.stat
      ),
      (Some(least), Some(most)) if least > most => bail!(
        "the constraint on {} asks for at least {least} and at most {most}",
        constraint.stat
      ),
      _ => {}
    }
  }
  Ok(())
}

// NOTE: the limits of the request, held under the ones of the settings, and
// the prices that the unique items are limited by, when it asks for that
fn options_for(
  request: &OptimizeRequest,
  settings: &Settings,
  market: Option<&MarketPrices>,
  warnings: &mut Vec<String>,
) -> Result<Options> {
  let kinds = if request.change.is_empty() {
    vec![Kind::Passives, Kind::SupportGems]
  } else {
    request.change.clone()
  };
  if request.max_price_divine.is_some() && !kinds.contains(&Kind::Uniques) {
    warnings.push(
      "The price limit only applies to uniques, and the search was not \
       asked to change those."
        .to_string(),
    );
  }
  let limit = match (request.max_price_divine, market) {
    (Some(max_divine), Some(fetched)) if kinds.contains(&Kind::Uniques) => {
      warnings.extend(fetched.warnings.iter().cloned());
      Some(Market {
        max_divine,
        prices: fetched.prices.clone(),
      })
    }
    (Some(_), None) if kinds.contains(&Kind::Uniques) => {
      bail!("the prices for a search limited by price were not fetched")
    }
    _ => None,
  };
  Ok(Options {
    maximize: request.maximize.clone(),
    constraints: request.constraints.clone(),
    kinds,
    slots: request.slots.clone(),
    evaluations: request
      .evaluations
      .unwrap_or(settings.optimize_evaluations)
      .min(settings.optimize_evaluations),
    time: Duration::from_secs(
      request
        .seconds
        .unwrap_or(settings.optimize_seconds)
        .min(settings.optimize_seconds),
    ),
    reach: settings.optimize_reach.min(settings.max_power_reach),
    min_gain: settings.optimize_min_gain,
    verify: settings.optimize_verify,
    tolerance: settings.stat_tolerance,
    market: limit,
  })
}
