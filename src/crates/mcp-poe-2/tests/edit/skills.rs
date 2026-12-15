//! Skill groups and gems: levels, groups and the options of a skill.

use mcp_poe_2::engine::Engine;
use mcp_poe_2::model::Change;
use mcp_poe_2::settings::Settings;
use mcp_poe_2::stats::compare;

use crate::changes::{Gem, set_gem};
use crate::spark::{SPARK, change, stats_of};

pub fn changes_the_level_and_the_gems(engine: &Engine) {
  let strong = stats_of(engine, SPARK);

  let weaker = change(
    engine,
    &[set_gem(
      1,
      "Spark",
      Gem {
        level: Some(1),
        ..Gem::default()
      },
    )],
  );
  assert!(weaker["CombinedDPS"] < strong["CombinedDPS"]);

  let low = change(engine, &[Change::SetLevel { level: 5 }]);
  let high = change(engine, &[Change::SetLevel { level: 95 }]);
  assert!(low["Life"] < high["Life"]);

  engine.load(SPARK).unwrap();
  let made = engine
    .modify(&[
      Change::AddGroup {
        label: Some("Support".to_string()),
        gems: vec!["Spark".to_string()],
      },
      Change::SetMainGroup { group: 2 },
    ])
    .unwrap();
  assert_eq!(made.len(), 2);
  let summary = engine.summary().unwrap();
  assert_eq!(summary.skills.len(), 2);
  assert!(summary.skills[1].is_main);
}

pub fn changes_a_skill_group(engine: &Engine) {
  engine.load(SPARK).unwrap();
  let before = engine.summary().unwrap();
  assert!(!before.skills[0].weapon_sets.is_empty());

  let made = engine
    .modify(&[Change::SetGroup {
      group: 1,
      label: Some("Main".to_string()),
      enabled: None,
      include_in_full_dps: Some(true),
      main_skill: Some(1),
      weapon_sets: Some(vec![1]),
    }])
    .unwrap();
  assert!(made[0].contains("Main"), "{made:?}");
  let group = &engine.summary().unwrap().skills[0];
  assert_eq!(group.label.as_deref(), Some("Main"));
  assert!(group.include_in_full_dps);
  assert_eq!(group.weapon_sets, [1]);

  let saved = engine.save().unwrap();
  engine.load(&saved).unwrap();
  let group = &engine.summary().unwrap().skills[0];
  assert_eq!(group.label.as_deref(), Some("Main"));
  assert!(group.include_in_full_dps, "it did not survive saving");

  for (change, expected) in [
    (
      Change::SetGroup {
        group: 1,
        label: None,
        enabled: None,
        include_in_full_dps: None,
        main_skill: Some(99),
        weapon_sets: None,
      },
      "main_skill is from",
    ),
    (
      Change::SetGroup {
        group: 1,
        label: None,
        enabled: None,
        include_in_full_dps: None,
        main_skill: None,
        weapon_sets: Some(vec![9]),
      },
      "weapon sets",
    ),
    (
      Change::SetGroup {
        group: 1,
        label: None,
        enabled: None,
        include_in_full_dps: None,
        main_skill: None,
        weapon_sets: None,
      },
      "give something",
    ),
  ] {
    let error = engine.modify(&[change]).unwrap_err().to_string();
    assert!(error.contains(expected), "{error}");
  }
}

pub fn sets_skill_options(engine: &Engine) {
  engine.load(SPARK).unwrap();
  engine
    .modify(&[
      Change::AddGroup {
        label: None,
        gems: vec!["Ball Lightning".to_string()],
      },
      Change::SetMainGroup { group: 2 },
    ])
    .unwrap();
  let gem = engine.summary().unwrap().skills[1].gems[0].clone();
  assert_eq!(gem.stat_sets.len(), 3, "{gem:?}");
  assert_eq!(gem.stat_set, Some(1));
  let first = engine.stats().unwrap();

  let with = |options: Gem| set_gem(2, "Ball Lightning", options);
  engine
    .modify(&[with(Gem {
      stat_set: Some("Ignited Ground"),
      ..Gem::default()
    })])
    .unwrap();
  let gem = engine.summary().unwrap().skills[1].gems[0].clone();
  assert_eq!(gem.stat_set, Some(3), "{gem:?}");
  let second = engine.stats().unwrap();
  assert!(
    !compare(&first, &second, Settings::default().stat_tolerance).is_empty(),
    "another set of stats changed no number"
  );

  // NOTE: PoB drops stages and mines from a skill that has none, and this
  // version has no skill to try them on, so they are only taken
  engine
    .modify(&[with(Gem {
      stages: Some(4),
      mines: Some(2),
      ..Gem::default()
    })])
    .unwrap();

  let error = engine
    .modify(&[with(Gem {
      stat_set: Some("Nope"),
      ..Gem::default()
    })])
    .unwrap_err()
    .to_string();
  assert!(error.contains("set of stats"), "{error}");
}
