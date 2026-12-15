//! Loading a build for a tool, and what to warn about it.

use anyhow::Result;

use crate::code;
use crate::engine::Engine;
use crate::model::{BuildSummary, Versions};
use crate::report;
use crate::settings::Settings;
use crate::stats::{Stats, pick};

// NOTE: a build that was loaded and calculated, with everything to say about
// it: what mcp-poe-2 notices, and what PoB itself warns about
pub(super) struct Loaded {
  pub(super) summary: BuildSummary,
  pub(super) stats: Stats,
  pub(super) warnings: Vec<String>,
}

pub(super) fn load(
  engine: &Engine,
  settings: &Settings,
  build_code: &str,
) -> Result<Loaded> {
  let xml = code::decode(build_code, settings.limits())?;
  engine.load(&xml)?;
  let summary = engine.summary()?;
  let warnings = warnings_of(engine, &summary, &engine.versions()?)?;
  Ok(Loaded {
    stats: engine.stats()?,
    summary,
    warnings,
  })
}

// NOTE: the stats of a minion are named `Minion.<stat>`, and a build that has
// one gets them with the stats picked, under the same names
pub(super) fn pick_with_minion(all: &Stats, names: &[String]) -> Stats {
  let mut picked = pick(all, names);
  let minion: Vec<String> =
    names.iter().map(|name| format!("Minion.{name}")).collect();
  picked.extend(pick(all, &minion));
  picked
}

// NOTE: PoB's own warnings come after mcp-poe-2's, and are in PoB's words
pub(super) fn warnings_of(
  engine: &Engine,
  summary: &BuildSummary,
  versions: &Versions,
) -> Result<Vec<String>> {
  let mut warnings = report::warnings(summary, versions);
  warnings.extend(engine.warnings()?);
  Ok(warnings)
}
