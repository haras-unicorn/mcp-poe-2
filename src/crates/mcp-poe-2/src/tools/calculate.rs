//! Calculating a build, and comparing two.

use anyhow::Result;

use super::answers::{Calculation, Comparison};
use super::loading::{Loaded, load, pick_with_minion};
use super::requests::{CalcRequest, CompareRequest};
use crate::engine::Engine;
use crate::model::{BuildSummary, Versions};
use crate::pages::{Pages, key};
use crate::settings::Settings;
use crate::stats::{StatChange, compare as compare_stats, pick};

/// Calculate a build
pub fn calculate(
  engine: &Engine,
  settings: &Settings,
  request: &CalcRequest,
  build_code: &str,
) -> Result<Calculation> {
  let Loaded {
    summary,
    stats: all,
    mut warnings,
  } = load(engine, settings, build_code)?;
  let versions = engine.versions()?;
  let names = if request.stats.is_empty() {
    &settings.headline_stats
  } else {
    &request.stats
  };
  let stats = if request.all {
    all
  } else if request.stats.is_empty() {
    pick_with_minion(&all, names)
  } else {
    pick(&all, names)
  };

  warnings.extend(
    names
      .iter()
      .filter(|name| !stats.contains_key(*name) && !request.all)
      .map(|name| format!("PoB calculated no stat called {name}.")),
  );
  Ok(Calculation {
    summary,
    stats,
    warnings,
    versions,
  })
}

struct Compared {
  before: BuildSummary,
  after: BuildSummary,
  changes: Vec<StatChange>,
  warnings: Vec<String>,
  versions: Versions,
}

/// Calculate two builds and say what differs
pub fn compare(
  engine: &Engine,
  settings: &Settings,
  pages: &Pages,
  request: &CompareRequest,
  before_code: &str,
  after_code: &str,
) -> Result<Comparison> {
  let compared = pages
    .cached(&key("compare", &[before_code, after_code]), || {
      compared(engine, settings, before_code, after_code)
    })?;
  Ok(Comparison {
    before: compared.before.clone(),
    after: compared.after.clone(),
    changes: pages.page(&compared.changes, request.page)?,
    warnings: compared.warnings.clone(),
    versions: compared.versions.clone(),
  })
}

fn compared(
  engine: &Engine,
  settings: &Settings,
  before_code: &str,
  after_code: &str,
) -> Result<Compared> {
  let before = load(engine, settings, before_code)?;
  let after = load(engine, settings, after_code)?;
  let versions = engine.versions()?;

  let changes =
    compare_stats(&before.stats, &after.stats, settings.stat_tolerance);

  let mut warnings = Vec::new();
  warnings.extend(
    before
      .warnings
      .into_iter()
      .map(|warning| format!("Before: {warning}")),
  );
  warnings.extend(
    after
      .warnings
      .into_iter()
      .map(|warning| format!("After: {warning}")),
  );
  let (before, after) = (before.summary, after.summary);
  if before.main_skill != after.main_skill {
    warnings.push(
      "The builds have different main skills, so their damage numbers are \
       about different skills."
        .to_string(),
    );
  }
  Ok(Compared {
    before,
    after,
    changes,
    warnings,
    versions,
  })
}
