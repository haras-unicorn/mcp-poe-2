//! The passive tree: scoring nodes, taking and dropping them, and choices.

use mcp_poe_2::engine::Engine;
use mcp_poe_2::model::Change;

use crate::changes::allocate;
use crate::spark::SPARK;

pub fn scores_the_nodes(engine: &Engine) {
  engine.load(SPARK).unwrap();
  let report = engine.power("CombinedDPS", 3).unwrap();
  assert!(report.base > 0.0);
  assert!(
    report
      .nodes
      .iter()
      .any(|node| !node.taken && node.change > 0.0),
    "no node nearby would add damage"
  );
  let error = engine.power("NoSuchStat", 3).unwrap_err();
  assert!(error.to_string().contains("NoSuchStat"), "{error:#}");
}

pub fn takes_and_drops_nodes(engine: &Engine) {
  engine.load(SPARK).unwrap();
  let report = engine.power("CombinedDPS", 2).unwrap();
  let best = report
    .nodes
    .iter()
    .filter(|node| !node.taken && node.change > 0.0)
    .max_by(|left, right| left.change.total_cmp(&right.change))
    .expect("a node that adds damage");
  let taken_before = engine.passives().unwrap().len();

  engine.load(SPARK).unwrap();
  let made = engine
    .modify(&[allocate(&best.id.to_string(), None)])
    .unwrap();
  assert!(made[0].contains("took"), "{made:?}");
  assert!(engine.passives().unwrap().len() > taken_before);
  let after = engine.stats().unwrap();
  assert!(after["CombinedDPS"] > report.base);

  let report = engine.power("CombinedDPS", 2).unwrap();
  let taken = report.nodes.iter().find(|node| node.id == best.id).unwrap();
  assert!(taken.taken, "the nodes that are taken are scored too");
  assert!(
    taken.change < 0.0,
    "dropping a node that adds damage costs it"
  );

  let saved = engine.save().unwrap();
  engine.load(&saved).unwrap();
  assert!(
    engine
      .passives()
      .unwrap()
      .iter()
      .any(|node| node.id == best.id),
    "a node that was taken did not survive saving"
  );

  let made = engine
    .modify(&[Change::DeallocateNode {
      node: best.id.to_string(),
    }])
    .unwrap();
  assert!(made[0].contains("dropped"), "{made:?}");
}

pub fn takes_nodes_for_a_weapon_set(engine: &Engine) {
  engine.load(SPARK).unwrap();
  let report = engine.power("CombinedDPS", 1).unwrap();
  let nearby = report
    .nodes
    .iter()
    .find(|node| !node.taken && node.kind.as_deref() != Some("Keystone"))
    .expect("a node nearby");

  let made = engine
    .modify(&[allocate(&nearby.id.to_string(), Some(1))])
    .unwrap();
  assert!(made[0].contains("weapon set 1"), "{made:?}");
  let taken = engine
    .passives()
    .unwrap()
    .into_iter()
    .find(|node| node.id == nearby.id)
    .expect("the node is taken");
  assert_eq!(taken.weapon_set, Some(1), "{taken:?}");
  assert!(engine.summary().unwrap().weapon_set_nodes[0] >= 1);

  let saved = engine.save().unwrap();
  engine.load(&saved).unwrap();
  let taken = engine
    .passives()
    .unwrap()
    .into_iter()
    .find(|node| node.id == nearby.id)
    .expect("the node survived saving");
  assert_eq!(taken.weapon_set, Some(1), "it did not survive saving");

  let error = engine
    .modify(&[allocate(&nearby.id.to_string(), Some(9))])
    .unwrap_err()
    .to_string();
  assert!(
    error.contains("weapon sets") || error.contains("already taken"),
    "{error}"
  );
}

pub fn chooses_for_nodes(engine: &Engine) {
  engine.load(SPARK).unwrap();
  let attributes: Vec<_> = engine
    .nodes(None)
    .unwrap()
    .into_iter()
    .filter(|node| node.choices.len() > 1 && node.name == "Attribute")
    .collect();
  assert!(!attributes.is_empty(), "no attribute node has choices");
  // NOTE: a change that cannot be made leaves the build as it was when the
  // node is out of reach, so the nodes are tried until one can be taken
  let (near, choices) = attributes
    .iter()
    .find(|node| {
      engine
        .modify(&[allocate(&node.id.to_string(), None)])
        .is_ok()
    })
    .map(|node| (node.clone(), node.choices.clone()))
    .expect("an attribute node that can be taken");
  engine.load(SPARK).unwrap();

  let taken = |engine: &Engine| {
    engine
      .passives()
      .unwrap()
      .into_iter()
      .find(|node| node.id == near.id)
      .expect("the attribute node is taken")
  };
  engine
    .modify(&[Change::AllocateNode {
      node: near.id.to_string(),
      weapon_set: None,
      choice: Some(choices[1].clone()),
    }])
    .unwrap();
  let node = taken(engine);
  assert!(node.choices.len() > 1, "{node:?}");
  assert!(
    node.stats.iter().any(|line| line.contains(&choices[1])),
    "{node:?}"
  );

  engine
    .modify(&[Change::SetNodeChoice {
      node: near.id.to_string(),
      choice: choices[2].clone(),
    }])
    .unwrap();
  let node = taken(engine);
  assert!(
    node.stats.iter().any(|line| line.contains(&choices[2])),
    "{node:?}"
  );

  let error = engine
    .modify(&[Change::SetNodeChoice {
      node: near.id.to_string(),
      choice: "Luck".to_string(),
    }])
    .unwrap_err()
    .to_string();
  assert!(error.contains("can be"), "{error}");
}

pub fn moves_the_tree_version(engine: &Engine) {
  engine.load(SPARK).unwrap();
  let versions = engine.versions().unwrap();
  let oldest = versions.tree_versions[0].clone();
  let upgrade =
    |version: Option<&str>, all: Option<bool>| Change::SetTreeVersion {
      version: version.map(str::to_string),
      all,
    };
  engine.modify(&[upgrade(Some(&oldest), None)]).unwrap();
  assert_eq!(engine.summary().unwrap().tree_version, oldest);
  let made = engine.modify(&[upgrade(None, Some(true))]).unwrap();
  assert!(made[0].contains("every tree"), "{made:?}");
  let latest = engine.summary().unwrap().tree_version;
  assert!(
    latest.starts_with(&versions.latest_tree_version),
    "{latest} is not {}",
    versions.latest_tree_version
  );
  let error = engine
    .modify(&[upgrade(Some("0_0_nope"), None)])
    .unwrap_err()
    .to_string();
  assert!(error.contains("no passive tree version"), "{error}");
}
