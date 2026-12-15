//! The engine against a real Path of Building.
//!
//! Starting PoB takes a second, so everything is asked of one engine, in one
//! test, in order.

// NOTE: cargo always builds this file as a test, and the attribute tells clippy
// that everything in it, helpers included, may unwrap and index like a test
#![cfg(test)]

use mcp_poe_2::engine::Engine;
use mcp_poe_2::settings::Settings;
use mcp_poe_2::source::Source;
use mcp_poe_2::stats::{Stats, compare};
use mcp_poe_2::tools::{LookupKind, LookupRequest, LookupResponse, lookup};

const SPARK: &str = include_str!("fixtures/spark.xml");

#[test]
fn path_of_building_answers() {
  let settings = Settings::default();
  let engine = boot(&settings);

  knows_its_versions(&engine);
  describes_the_build(&engine);
  calculates_the_build(&engine, &settings);
  notices_a_weaker_build(&engine, &settings);
  finds_gems(&engine, &settings);
  finds_nodes_in_every_tree_without_disturbing_the_build(&engine, &settings);
  finds_uniques(&engine, &settings);
  finds_campaign_rewards(&engine, &settings);
  finds_areas(&engine, &settings);
}

fn boot(settings: &Settings) -> Engine {
  let source = Source::embedded().expect("the source is in the binary");
  Engine::boot(source, settings).expect("PoB starts")
}

fn knows_its_versions(engine: &Engine) {
  let versions = engine.versions().unwrap();
  assert!(versions.pob_version.starts_with("0."));
  assert!(
    versions
      .tree_versions
      .contains(&versions.latest_tree_version)
  );
  assert!(versions.tree_versions.len() > 1);
}

fn describes_the_build(engine: &Engine) {
  engine.load(SPARK).unwrap();
  let summary = engine.summary().unwrap();
  assert_eq!(summary.class, "Ranger");
  assert_eq!(summary.ascendancy, None);
  assert_eq!(summary.main_skill.as_deref(), Some("Spark"));
  assert_eq!(summary.skills.len(), 1);
  assert!(summary.skills[0].is_main);
  assert_eq!(summary.skills[0].gems[0].name, "Spark");
  assert_eq!(summary.skills[0].gems[0].level, Some(20));
}

fn calculates_the_build(engine: &Engine, settings: &Settings) {
  engine.load(SPARK).unwrap();
  let stats = engine.stats().unwrap();
  assert!(stats["CombinedDPS"] > 0.0);
  for name in &settings.headline_stats {
    assert!(stats.contains_key(name), "PoB has no stat called {name}");
  }
}

fn notices_a_weaker_build(engine: &Engine, settings: &Settings) {
  let strong = stats_of(engine, SPARK);
  let weak_xml = SPARK.replace(
    r#"gemId="Metadata/Items/Gems/SkillGemSpark" level="20""#,
    r#"gemId="Metadata/Items/Gems/SkillGemSpark" level="1""#,
  );
  let weak = stats_of(engine, &weak_xml);
  assert!(weak["CombinedDPS"] < strong["CombinedDPS"]);

  let again = stats_of(engine, SPARK);
  assert!(
    compare(&strong, &again, settings.stat_tolerance).is_empty(),
    "loading the same build twice gave different numbers"
  );
}

fn finds_gems(engine: &Engine, settings: &Settings) {
  let found = ask(engine, settings, LookupKind::Gem, "spark", 5)
    .gems
    .unwrap();
  assert!(found.total >= 1);
  assert_eq!(found.results[0].name, "Spark");
  assert_eq!(found.results[0].kind.as_deref(), Some("Spell"));
  assert!(found.results[0].tags.iter().any(|tag| tag == "Lightning"));

  let loose = ask(engine, settings, LookupKind::Gem, "sprk", 10)
    .gems
    .unwrap();
  assert!(loose.results.iter().any(|gem| gem.name == "Spark"));
}

fn finds_nodes_in_every_tree_without_disturbing_the_build(
  engine: &Engine,
  settings: &Settings,
) {
  let baseline = stats_of(engine, SPARK);

  let latest = ask(engine, settings, LookupKind::Node, "proficiency", 5)
    .nodes
    .unwrap();
  assert_eq!(latest.results[0].name, "Proficiency");
  assert!(!latest.results[0].stats.is_empty());

  let loose = ask(engine, settings, LookupKind::Node, "proficienc", 5)
    .nodes
    .unwrap();
  assert_eq!(loose.results[0].name, "Proficiency");

  let by_stat = ask(engine, settings, LookupKind::Node, "to dexterity", 3)
    .nodes
    .unwrap();
  assert_eq!(by_stat.results.len(), 3);
  assert!(by_stat.total > 3);

  let mut old_request = request(LookupKind::Node, "proficiency", 5);
  old_request.tree_version = Some("0_3".to_string());
  let old = lookup(engine, settings, &old_request).unwrap();
  assert_eq!(old.tree_version.as_deref(), Some("0_3"));
  assert!(!old.nodes.unwrap().results.is_empty());

  let mut bad_request = request(LookupKind::Node, "proficiency", 5);
  bad_request.tree_version = Some("9_9".to_string());
  let error = lookup(engine, settings, &bad_request).unwrap_err();
  assert!(error.to_string().contains("0_3"));

  let after = stats_of(engine, SPARK);
  assert!(compare(&baseline, &after, settings.stat_tolerance).is_empty());
}

fn finds_uniques(engine: &Engine, settings: &Settings) {
  let found = ask(
    engine,
    settings,
    LookupKind::Unique,
    "atziri's splendour",
    3,
  )
  .uniques
  .unwrap();
  assert_eq!(found.results[0].name, "Atziri's Splendour");
  assert_eq!(found.results[0].category, "body");
  assert!(found.results[0].lines.len() > 5);

  let loose = ask(engine, settings, LookupKind::Unique, "splendor atziri", 5)
    .uniques
    .unwrap();
  assert_eq!(loose.results[0].name, "Atziri's Splendour");
}

fn finds_campaign_rewards(engine: &Engine, settings: &Settings) {
  let by_area = ask(engine, settings, LookupKind::Quest, "clearfell", 5)
    .quests
    .unwrap();
  assert_eq!(by_area.results[0].area, "Clearfell");
  assert_eq!(by_area.results[0].act, Some(1));
  assert!(by_area.results[0].reward.is_some());

  let loose = ask(engine, settings, LookupKind::Quest, "clearfel", 5)
    .quests
    .unwrap();
  assert!(loose.results.iter().any(|quest| quest.area == "Clearfell"));

  let by_reward = ask(engine, settings, LookupKind::Quest, "spirit to", 50)
    .quests
    .unwrap();
  assert!(by_reward.total >= 2);
  assert!(by_reward.results.iter().all(|quest| {
    quest
      .reward
      .as_deref()
      .is_some_and(|r| r.contains("Spirit"))
  }));

  let chosen = ask(engine, settings, LookupKind::Quest, "medallion", 5)
    .quests
    .unwrap();
  assert!(chosen.results[0].reward.is_none());
  assert!(chosen.results[0].choices.len() > 1);
}

fn finds_areas(engine: &Engine, settings: &Settings) {
  let found = ask(engine, settings, LookupKind::Area, "clearfell", 5)
    .areas
    .unwrap();
  assert_eq!(found.results[0].name, "Clearfell");
  assert_eq!(found.results[0].act, Some(1));
  assert!(!found.results[0].is_map);
}

fn ask(
  engine: &Engine,
  settings: &Settings,
  kind: LookupKind,
  query: &str,
  limit: usize,
) -> LookupResponse {
  lookup(engine, settings, &request(kind, query, limit)).unwrap()
}

fn request(kind: LookupKind, query: &str, limit: usize) -> LookupRequest {
  LookupRequest {
    kind,
    query: query.to_string(),
    tree_version: None,
    limit: Some(limit),
  }
}

fn stats_of(engine: &Engine, xml: &str) -> Stats {
  engine.load(xml).unwrap();
  engine.stats().unwrap()
}
