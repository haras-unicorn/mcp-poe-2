//! A build made for an older passive tree, which is calculated on that tree,
//! and what it takes to bring it to the latest.
//!
//! The build is the Plants Lich of deadrabb1t on Mobalytics, made on the tree
//! `0_4` when the latest is `1_0`.

// NOTE: cargo always builds this file as a test, and the attribute tells clippy
// that everything in it, helpers included, may unwrap and index like a test
#![cfg(test)]

use mcp_poe_2::code::decode;
use mcp_poe_2::engine::Engine;
use mcp_poe_2::model::Change;
use mcp_poe_2::report::warnings;
use mcp_poe_2::settings::Settings;
use mcp_poe_2::source::Source;

const PLANTS_LICH: &str = include_str!("fixtures/plants-lich.txt");

#[test]
fn an_old_build_is_calculated_as_it_is_and_can_be_moved_to_the_latest_tree() {
  let settings = Settings::default();
  let engine = Engine::boot(Source::embedded().unwrap(), &settings).unwrap();
  let xml = decode(PLANTS_LICH, settings.limits()).unwrap();

  is_calculated_on_its_own_tree(&engine, &xml);
  moves_to_the_latest_tree(&engine, &xml);
  chooses_the_ascendancy_again(&engine, &xml);
  stays_on_the_latest_tree_after_saving(&engine, &xml);
}

fn missing_nodes(messages: &mcp_poe_2::console::Messages) -> usize {
  messages
    .messages
    .iter()
    .filter(|message| message.text.contains("missing node"))
    .count()
}

fn is_calculated_on_its_own_tree(engine: &Engine, xml: &str) {
  let messages = engine.load(xml).unwrap();
  let versions = engine.versions().unwrap();
  let summary = engine.summary().unwrap();

  assert_eq!(summary.tree_version, "0_4");
  assert_ne!(summary.tree_version, versions.latest_tree_version);
  assert!(versions.tree_versions.contains(&summary.tree_version));
  assert!(
    missing_nodes(&messages) > 0,
    "PoB did not say which nodes of the old tree it lacks: {messages:?}"
  );
  assert!(engine.stats().unwrap()["CombinedDPS"] > 0.0);

  let said = warnings(&summary, &versions);
  assert!(
    said.iter().any(|line| line.contains("passive tree 0_4")),
    "{said:?}"
  );
}

fn moves_to_the_latest_tree(engine: &Engine, xml: &str) {
  engine.load(xml).unwrap();
  let before = engine.summary().unwrap();
  let versions = engine.versions().unwrap();

  let made = engine
    .modify(&[Change::SetTreeVersion {
      version: None,
      all: None,
    }])
    .unwrap();
  assert!(
    made[0].contains(&format!("passive tree {}", versions.latest_tree_version)),
    "{made:?}"
  );

  let after = engine.summary().unwrap();
  assert_eq!(after.tree_version, versions.latest_tree_version);
  assert!(
    warnings(&after, &versions)
      .iter()
      .all(|line| !line.contains("passive tree")),
    "the build is on the latest tree and is still warned about"
  );
  assert!(engine.stats().unwrap()["CombinedDPS"] > 0.0);

  // NOTE: the latest tree is a different tree and not the old one with a new
  // name, so the nodes that no longer exist are left out and the points they
  // took are free again. This is what PoB does too, and the answer of
  // `modify` says how many are left.
  assert!(after.allocated_nodes > 0);
  assert!(
    after.allocated_nodes < before.allocated_nodes,
    "{} points are taken after, and {} were before",
    after.allocated_nodes,
    before.allocated_nodes
  );
  let left = format!(
    "{} of its {}",
    after.allocated_nodes, before.allocated_nodes
  );
  assert!(made[0].contains(&left), "{made:?} does not say {left}");
}

fn chooses_the_ascendancy_again(engine: &Engine, xml: &str) {
  engine.load(xml).unwrap();
  engine
    .modify(&[Change::SetTreeVersion {
      version: None,
      all: None,
    }])
    .unwrap();

  // NOTE: PoB keeps the name the build had, and the latest tree has no nodes
  // for it, so a build that is moved has to choose its ascendancy again
  let old = engine.summary().unwrap().ascendancy.unwrap();
  let nodes_of = |name: &str| {
    engine
      .ascendancies()
      .unwrap()
      .into_iter()
      .find(|ascendancy| ascendancy.name == name)
      .map(|ascendancy| ascendancy.nodes.len())
  };
  assert_eq!(old, "Abyssal Lich");
  assert_eq!(nodes_of(&old), Some(0));
  assert!(nodes_of("Lich").is_some_and(|nodes| nodes > 0));

  engine
    .modify(&[Change::SetAscendancy {
      name: "Lich".to_string(),
    }])
    .unwrap();
  assert_eq!(
    engine.summary().unwrap().ascendancy.as_deref(),
    Some("Lich")
  );
  assert!(engine.stats().unwrap()["CombinedDPS"] > 0.0);
}

fn stays_on_the_latest_tree_after_saving(engine: &Engine, xml: &str) {
  engine.load(xml).unwrap();
  engine
    .modify(&[Change::SetTreeVersion {
      version: None,
      all: None,
    }])
    .unwrap();
  let moved = engine.summary().unwrap();
  let saved = engine.save().unwrap();

  let messages = engine.load(&saved).unwrap();
  let again = engine.summary().unwrap();
  assert_eq!(again.tree_version, moved.tree_version);
  assert_eq!(again.allocated_nodes, moved.allocated_nodes);
  assert_eq!(
    missing_nodes(&messages),
    0,
    "the saved build still has nodes that PoB lacks: {messages:?}"
  );
}
