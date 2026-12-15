//! What PoB warns about, and how much damage each skill does.

use mcp_poe_2::engine::Engine;
use mcp_poe_2::model::Change;
use mcp_poe_2::stats::compare;

use crate::spark::SPARK;

pub fn warns_like_pob(engine: &Engine) {
  engine.load(SPARK).unwrap();
  let warnings = engine.warnings().unwrap();
  assert!(
    warnings.iter().any(|line| line.contains("enough Mana")),
    "{warnings:?}"
  );
  assert!(
    warnings.iter().all(|line| !line.contains('^')),
    "a color code is left in {warnings:?}"
  );

  // NOTE: PoB makes its warnings again with each calculation, so a change
  // takes the ones it fixes away
  engine
    .modify(&[Change::RemoveGem {
      group: 1,
      gem: "Spark".to_string(),
    }])
    .unwrap();
  let warnings = engine.warnings().unwrap();
  assert!(
    warnings.iter().all(|line| !line.contains("Spark")),
    "{warnings:?}"
  );
}

pub fn reads_the_damage_of_skills(engine: &Engine) {
  engine.load(SPARK).unwrap();
  engine
    .modify(&[
      Change::AddGroup {
        label: None,
        gems: vec!["Ball Lightning".to_string()],
      },
      Change::SetGroup {
        group: 1,
        label: None,
        enabled: None,
        include_in_full_dps: Some(true),
        main_skill: None,
        weapon_sets: None,
      },
      Change::SetGroup {
        group: 2,
        label: None,
        enabled: None,
        include_in_full_dps: Some(true),
        main_skill: None,
        weapon_sets: None,
      },
    ])
    .unwrap();
  let before = engine.stats().unwrap();

  let main = engine.dps(None, None).unwrap();
  assert_eq!((main.group, main.skill.as_deref()), (1, Some("Spark")));
  let names: Vec<&str> = main
    .skills
    .iter()
    .map(|skill| skill.name.as_str())
    .collect();
  assert_eq!(names.len(), 2, "{names:?}");
  assert!(names.contains(&"Spark") && names.contains(&"Ball Lightning"));
  assert!(main.skills[0].dps * main.skills[0].count >= main.skills[1].dps);
  assert!(main.breakdown.is_none());

  // NOTE: a skill that is not the main one is read by making it the main
  // one for a moment, and the build is as it was after
  let other = engine
    .dps(Some("Ball Lightning"), Some("TotalDPS"))
    .unwrap();
  assert_eq!(
    (other.group, other.skill.as_deref()),
    (2, Some("Ball Lightning"))
  );
  assert_ne!(other.stats["TotalDPS"], main.stats["TotalDPS"]);
  let lines = other.breakdown.unwrap();
  assert!(lines.iter().any(|line| line.starts_with('=')), "{lines:?}");
  assert!(lines.iter().all(|line| !line.contains('^')), "{lines:?}");
  let by_number = engine.dps(Some("2"), None).unwrap();
  assert_eq!(by_number.skill.as_deref(), Some("Ball Lightning"));
  assert!(engine.summary().unwrap().skills[0].is_main);
  assert!(
    compare(&before, &engine.stats().unwrap(), 1e-9).is_empty(),
    "reading a skill changed the build"
  );

  assert!(
    engine
      .dps(None, Some("NoSuchStat"))
      .unwrap()
      .breakdown
      .unwrap()
      .is_empty()
  );
  for (skill, expected) in
    [("Nope", "no skill group"), ("9", "no skill group 9")]
  {
    let error = engine.dps(Some(skill), None).unwrap_err().to_string();
    assert!(error.contains(expected), "{error}");
  }
}

pub fn reads_the_damage_of_a_minion(engine: &Engine) {
  engine.load(SPARK).unwrap();
  engine
    .modify(&[
      Change::AddGroup {
        label: None,
        gems: vec!["Ancestral Spirits".to_string()],
      },
      Change::SetMainGroup { group: 2 },
    ])
    .unwrap();

  // NOTE: the stats of the minion come with the others as `Minion.<stat>`,
  // and so do the lines of how they were worked out
  let read = engine.dps(None, Some("Minion.ChaosResist")).unwrap();
  assert_eq!(
    (read.group, read.skill.as_deref()),
    (2, Some("Ancestral Spirits"))
  );
  assert!(read.stats.keys().any(|name| name.starts_with("Minion.")));
  let lines = read.breakdown.unwrap();
  assert!(!lines.is_empty(), "the minion has no lines for a stat");
  assert!(lines.iter().all(|line| !line.contains('^')), "{lines:?}");

  // NOTE: a build whose main skill has no minion has no lines for one
  let spark = engine.dps(Some("1"), Some("Minion.ChaosResist")).unwrap();
  assert!(spark.breakdown.unwrap().is_empty());
  assert!(engine.summary().unwrap().skills[1].is_main, "left changed");
}
