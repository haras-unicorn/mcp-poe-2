//! Sets of items, skills, configurations and passive trees.

use mcp_poe_2::engine::Engine;
use mcp_poe_2::model::{BuildSet, Change, SetKind};

use crate::changes::allocate;
use crate::spark::SPARK;

fn summary_sets(engine: &Engine, kind: SetKind) -> Vec<BuildSet> {
  let sets = engine.summary().unwrap().sets;
  sets.into_iter().filter(|set| set.kind == kind).collect()
}

fn active_set(engine: &Engine, kind: SetKind) -> u32 {
  summary_sets(engine, kind)
    .into_iter()
    .find(|set| set.active)
    .expect("a set is active")
    .index
}

pub fn holds_several_sets(engine: &Engine) {
  engine.load(SPARK).unwrap();
  let kinds = [
    SetKind::Item,
    SetKind::Skill,
    SetKind::Config,
    SetKind::Tree,
  ];
  for kind in kinds {
    assert_eq!(summary_sets(engine, kind).len(), 1, "{kind:?}");
    assert_eq!(active_set(engine, kind), 1);
  }
  let nearby = engine
    .power("CombinedDPS", 1)
    .unwrap()
    .nodes
    .into_iter()
    .find(|node| !node.taken && node.kind.as_deref() != Some("Keystone"))
    .expect("a node nearby");
  let add = |kind, title: Option<&str>, copy_of: Option<&str>| Change::AddSet {
    kind,
    title: title.map(str::to_string),
    copy_of: copy_of.map(str::to_string),
  };
  engine
    .modify(&[
      add(SetKind::Item, Some("Late"), None),
      add(SetKind::Skill, None, None),
      add(SetKind::Config, Some("Boss"), Some("1")),
      add(SetKind::Tree, Some("Wide"), None),
    ])
    .unwrap();
  for kind in kinds {
    assert_eq!(summary_sets(engine, kind).len(), 2, "{kind:?}");
  }
  assert_eq!(
    summary_sets(engine, SetKind::Tree)[1].title.as_deref(),
    Some("Wide")
  );

  let before = engine.summary().unwrap().allocated_nodes;
  engine
    .modify(&[
      Change::SwitchSet {
        kind: SetKind::Tree,
        set: "Wide".to_string(),
      },
      allocate(&nearby.id.to_string(), None),
    ])
    .unwrap();
  assert_eq!(active_set(engine, SetKind::Tree), 2);
  assert!(engine.summary().unwrap().allocated_nodes > before);
  engine
    .modify(&[Change::SwitchSet {
      kind: SetKind::Tree,
      set: "1".to_string(),
    }])
    .unwrap();
  assert_eq!(engine.summary().unwrap().allocated_nodes, before);

  engine
    .modify(&[
      Change::SwitchSet {
        kind: SetKind::Skill,
        set: "2".to_string(),
      },
      Change::RenameSet {
        kind: SetKind::Item,
        set: "Late".to_string(),
        title: "Endgame".to_string(),
      },
    ])
    .unwrap();
  let summary = engine.summary().unwrap();
  assert!(summary.skills.is_empty(), "the new skill set has groups");
  assert_eq!(
    summary_sets(engine, SetKind::Item)[1].title.as_deref(),
    Some("Endgame")
  );
  engine
    .modify(&[Change::SwitchSet {
      kind: SetKind::Skill,
      set: "1".to_string(),
    }])
    .unwrap();
  assert!(!engine.summary().unwrap().skills.is_empty());

  engine
    .modify(&[Change::SwitchSet {
      kind: SetKind::Tree,
      set: "2".to_string(),
    }])
    .unwrap();
  let saved = engine.save().unwrap();
  engine.load(&saved).unwrap();
  assert_eq!(active_set(engine, SetKind::Tree), 2, "lost in saving");
  assert_eq!(summary_sets(engine, SetKind::Item).len(), 2);
  assert_eq!(
    summary_sets(engine, SetKind::Item)[1].title.as_deref(),
    Some("Endgame")
  );

  engine
    .modify(&[Change::RemoveSet {
      kind: SetKind::Skill,
      set: "2".to_string(),
    }])
    .unwrap();
  assert_eq!(summary_sets(engine, SetKind::Skill).len(), 1);
  for (change, expected) in [
    (
      Change::RemoveSet {
        kind: SetKind::Skill,
        set: "1".to_string(),
      },
      "only one",
    ),
    (
      Change::SwitchSet {
        kind: SetKind::Item,
        set: "Nope".to_string(),
      },
      "there is no item set",
    ),
  ] {
    let error = engine.modify(&[change]).unwrap_err().to_string();
    assert!(error.contains(expected), "{error}");
  }
}
