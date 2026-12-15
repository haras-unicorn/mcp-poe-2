//! Saving a build, and listing what is in it.

use mcp_poe_2::engine::Engine;
use mcp_poe_2::settings::Settings;
use mcp_poe_2::stats::compare;

use crate::spark::{SPARK, stats_of};

pub fn saves_a_build_that_loads_the_same(engine: &Engine, settings: &Settings) {
  let before = stats_of(engine, SPARK);
  let saved = engine.save().unwrap();
  assert!(saved.contains("<PathOfBuilding2"));
  let after = stats_of(engine, &saved);
  let differences = compare(&before, &after, settings.stat_tolerance);
  assert!(
    differences.is_empty(),
    "a saved build calculated differently: {differences:?}"
  );
}

pub fn lists_what_is_in_the_build(engine: &Engine) {
  engine.load(SPARK).unwrap();

  let slots = engine.items().unwrap();
  assert!(slots.iter().any(|slot| slot.slot == "Helmet"), "{slots:?}");

  // NOTE: the fixture takes few or no passives, and PoB counts the start of
  // the class among the ones it takes, which the list leaves out
  let passives = engine.passives().unwrap();
  let counted = usize::try_from(engine.summary().unwrap().allocated_nodes);
  assert!(passives.len() <= counted.unwrap());
  assert!(passives.iter().all(|node| !node.name.is_empty()));

  engine.config().unwrap();
  assert_eq!(engine.summary().unwrap().skills[0].index, 1);
}
