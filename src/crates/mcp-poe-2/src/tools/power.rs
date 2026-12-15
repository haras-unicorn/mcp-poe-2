//! Which passive nodes or items would add the most.

use anyhow::Result;

use super::answers::PowerAnswer;
use super::loading::{Loaded, load};
use super::requests::{ReportRequest, Show};
use crate::engine::Engine;
use crate::model::{PowerNode, Versions};
use crate::pages::{Pages, key};
use crate::settings::Settings;

struct Scored {
  base: f64,
  reach: u32,
  nodes: Vec<PowerNode>,
  warnings: Vec<String>,
  versions: Versions,
}

/// Score the passive nodes by one stat
pub fn power(
  engine: &Engine,
  settings: &Settings,
  pages: &Pages,
  request: &ReportRequest,
  build_code: &str,
) -> Result<PowerAnswer> {
  let reach = request
    .reach
    .unwrap_or(settings.power_reach)
    .min(settings.max_power_reach);
  let options = [
    build_code,
    &request.stat,
    &format!("{:?}", request.show),
    &reach.to_string(),
  ];
  let scored = pages.cached(&key("report", &options), || {
    score(engine, settings, request, build_code, reach)
  })?;
  Ok(PowerAnswer {
    stat: request.stat.clone(),
    base: scored.base,
    reach: scored.reach,
    nodes: pages.page(&scored.nodes, request.page)?,
    warnings: scored.warnings.clone(),
    versions: scored.versions.clone(),
  })
}

fn score(
  engine: &Engine,
  settings: &Settings,
  request: &ReportRequest,
  build_code: &str,
  reach: u32,
) -> Result<Scored> {
  let Loaded { warnings, .. } = load(engine, settings, build_code)?;
  let versions = engine.versions()?;
  let scored = engine.power(&request.stat, reach)?;

  let mut nodes: Vec<PowerNode> = scored
    .nodes
    .into_iter()
    .filter(|node| node.change.abs() > settings.stat_tolerance)
    .filter(|node| match request.show {
      Show::Add => !node.taken,
      Show::Drop => node.taken,
      Show::Both => true,
    })
    .map(with_per_point)
    .collect();
  nodes.sort_by(|left, right| match request.show {
    Show::Add => right.change.total_cmp(&left.change),
    Show::Drop => left.change.total_cmp(&right.change),
    Show::Both => right.change.abs().total_cmp(&left.change.abs()),
  });

  Ok(Scored {
    base: scored.base,
    reach,
    nodes,
    warnings,
    versions,
  })
}

fn with_per_point(mut node: PowerNode) -> PowerNode {
  node.per_point = node
    .points
    .filter(|points| *points > 0)
    .map(|points| node.change / f64::from(points));
  node
}
