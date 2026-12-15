//! The Spark build that the tests start from, and an engine to run it.

use mcp_poe_2::engine::Engine;
use mcp_poe_2::model::Change;
use mcp_poe_2::settings::Settings;
use mcp_poe_2::source::Source;
use mcp_poe_2::stats::Stats;

pub const SPARK: &str = include_str!("../fixtures/spark.xml");

pub fn boot(settings: &Settings) -> Engine {
  let source = Source::embedded().expect("the source is in the binary");
  Engine::boot(source, settings).expect("PoB starts")
}

pub fn stats_of(engine: &Engine, xml: &str) -> Stats {
  engine.load(xml).unwrap();
  engine.stats().unwrap()
}

/// The stats of the Spark build with `changes` made to it
pub fn change(engine: &Engine, changes: &[Change]) -> Stats {
  engine.load(SPARK).unwrap();
  engine.modify(changes).unwrap();
  engine.stats().unwrap()
}
