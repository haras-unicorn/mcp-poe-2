//! Minions: summoning them and choosing among them.

use mcp_poe_2::engine::Engine;
use mcp_poe_2::model::Change;

use crate::changes::{Gem, set_gem};
use crate::spark::SPARK;

pub fn summons_a_minion(engine: &Engine) {
  engine.load(SPARK).unwrap();
  let spectre = engine
    .minions()
    .unwrap()
    .into_iter()
    .find(|each| each.kind == "spectre_or_companion")
    .unwrap();
  let made = engine
    .modify(&[
      Change::AddGroup {
        label: None,
        gems: vec!["Summon Spectre".to_string()],
      },
      set_gem(
        2,
        "Summon Spectre",
        Gem {
          minion: Some(&spectre.id),
          ..Gem::default()
        },
      ),
      Change::SetMainGroup { group: 2 },
    ])
    .unwrap();
  assert_eq!(made.len(), 3);
  let summary = engine.summary().unwrap();
  assert_eq!(
    summary.skills[1].gems[0].minion.as_deref(),
    Some(spectre.name.as_str())
  );
  assert_eq!(summary.minion.as_deref(), Some(spectre.name.as_str()));
  let stats = engine.stats().unwrap();
  assert!(
    stats.keys().any(|name| name.starts_with("Minion.")),
    "no stat of the minion: {:?}",
    stats.keys().collect::<Vec<_>>()
  );

  let error = engine
    .modify(&[set_gem(
      1,
      "Spark",
      Gem {
        minion: Some(&spectre.id),
        ..Gem::default()
      },
    )])
    .unwrap_err()
    .to_string();
  assert!(error.contains("takes none"), "{error}");
}

pub fn chooses_among_minions(engine: &Engine) {
  engine.load(SPARK).unwrap();
  let gem = |minion: Option<&str>, minion_skill: Option<&str>| {
    set_gem(
      2,
      "Ancestral Spirits",
      Gem {
        minion,
        minion_skill,
        ..Gem::default()
      },
    )
  };
  engine
    .modify(&[
      Change::AddGroup {
        label: None,
        gems: vec!["Ancestral Spirits".to_string()],
      },
      Change::SetMainGroup { group: 2 },
    ])
    .unwrap();
  let first = engine.summary().unwrap().minion.unwrap();

  engine
    .modify(&[gem(Some("AncestralSpiritHulk"), None)])
    .unwrap();
  let summary = engine.summary().unwrap();
  let chosen = summary.minion.unwrap();
  assert_ne!(chosen, first, "the choice changed nothing");

  let skills = summary.skills[1].gems[0].minion_skills.clone();
  assert!(!skills.is_empty(), "the minion has no skills listed");
  let last = skills.last().unwrap();
  engine.modify(&[gem(None, Some(last))]).unwrap();
  let gem_now = &engine.summary().unwrap().skills[1].gems[0];
  assert_eq!(gem_now.minion_skill, u32::try_from(skills.len()).ok());

  for (change, expected) in [
    (gem(Some("Nobody"), None), "one of"),
    (gem(None, Some("No Such Skill")), "its skills are"),
  ] {
    let error = engine.modify(&[change]).unwrap_err().to_string();
    assert!(error.contains(expected), "{error}");
  }
  engine
    .modify(&[Change::AddGroup {
      label: None,
      gems: vec!["Raging Spirits".to_string()],
    }])
    .unwrap();
  let error = engine
    .modify(&[set_gem(
      3,
      "Raging Spirits",
      Gem {
        minion: Some("Nobody"),
        ..Gem::default()
      },
    )])
    .unwrap_err()
    .to_string();
  assert!(error.contains("only"), "{error}");
}
