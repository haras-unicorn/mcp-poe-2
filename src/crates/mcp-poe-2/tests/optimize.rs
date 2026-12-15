//! The search for a better build, against a real Path of Building.

// NOTE: cargo always builds this file as a test, and the attribute tells clippy
// that everything in it, helpers included, may unwrap and index like a test
#![cfg(test)]

use std::collections::HashMap;
use std::time::Duration;

use mcp_poe_2::engine::Engine;
use mcp_poe_2::model::{Change, Constraint};
use mcp_poe_2::optimize::{Kind, Market, Options, Outcome, Stopped, search};
use mcp_poe_2::settings::Settings;
use mcp_poe_2::source::Source;

const SPARK: &str = include_str!("fixtures/spark.xml");

const DAMAGE: &str = "TotalDPS";

#[test]
fn searches_for_better_builds_and_keeps_its_promises() {
  let engine =
    Engine::boot(Source::embedded().unwrap(), &Settings::default()).unwrap();

  refuses_what_cannot_be_searched(&engine);
  improves_support_gems(&engine);
  moves_passives(&engine);
  limits_uniques_by_price(&engine);
  stops_at_its_limits(&engine);
}

fn options(kinds: &[Kind], constraints: Vec<Constraint>) -> Options {
  Options {
    maximize: DAMAGE.to_string(),
    constraints,
    kinds: kinds.to_vec(),
    slots: Vec::new(),
    evaluations: 1500,
    time: Duration::from_secs(120),
    reach: 2,
    min_gain: 0.0005,
    verify: 40,
    tolerance: 1e-9,
    market: None,
  }
}

fn at_least(stat: &str, value: f64) -> Constraint {
  Constraint {
    stat: stat.to_string(),
    at_least: Some(value),
    at_most: None,
  }
}

// NOTE: Spark with a few support gems in its group, which the search can
// swap for others
fn with_supports(engine: &Engine) {
  engine.load(SPARK).unwrap();
  let supports: Vec<String> = engine
    .gems()
    .unwrap()
    .into_iter()
    .filter(|gem| {
      gem
        .kind
        .as_deref()
        .is_some_and(|kind| kind.eq_ignore_ascii_case("support"))
    })
    .map(|gem| gem.name)
    .take(3)
    .collect();
  assert_eq!(supports.len(), 3);
  let changes: Vec<Change> = supports
    .into_iter()
    .map(|gem| Change::SetGem {
      group: 1,
      gem,
      level: None,
      quality: None,
      enabled: None,
      minion: None,
      minion_skill: None,
      stat_set: None,
      stages: None,
      mines: None,
    })
    .collect();
  engine.modify(&changes).unwrap();
}

fn changes_of(outcome: &Outcome) -> Vec<Change> {
  outcome
    .steps
    .iter()
    .flat_map(|step| step.changes.iter().cloned())
    .collect()
}

fn refuses_what_cannot_be_searched(engine: &Engine) {
  engine.load(SPARK).unwrap();
  let life = engine.stats().unwrap()["Life"];

  let broken = search(
    engine,
    &options(&[Kind::Passives], vec![at_least("Life", life + 1000.0)]),
  )
  .unwrap_err()
  .to_string();
  assert!(broken.contains("already breaks Life"), "{broken}");
  assert!(
    broken.contains("only improves a build that holds"),
    "{broken}"
  );

  let mut unknown = options(&[Kind::Passives], Vec::new());
  unknown.maximize = "NoSuchStat".to_string();
  let said = search(engine, &unknown).unwrap_err().to_string();
  assert!(said.contains("no stat called NoSuchStat"), "{said}");

  let said = search(engine, &options(&[], Vec::new()))
    .unwrap_err()
    .to_string();
  assert!(said.contains("say what may change"), "{said}");
}

fn improves_support_gems(engine: &Engine) {
  with_supports(engine);
  let stats = engine.stats().unwrap();
  let life = stats["Life"];
  let asked = options(&[Kind::SupportGems], vec![at_least("Life", life)]);

  let found = search(engine, &asked).unwrap();
  assert!(!found.steps.is_empty());
  assert!(found.after[DAMAGE] > found.before[DAMAGE] * 1.01);
  assert!(found.after["Life"] >= life);
  assert!(found.evaluations > 0);
  for step in &found.steps {
    assert!(step.gain > 0.0, "{step:?}");
    assert!(step.values["Life"] >= life, "{step:?}");
  }

  // NOTE: the changes are the answer, so making them to the build that was
  // searched has to give what the answer says
  with_supports(engine);
  engine.modify(&changes_of(&found)).unwrap();
  let made = engine.stats().unwrap()[DAMAGE];
  assert!(
    (made - found.after[DAMAGE]).abs() <= made.abs() * 1e-9,
    "{made} against {}",
    found.after[DAMAGE]
  );

  // NOTE: the same question has the same answer
  with_supports(engine);
  let again = search(engine, &asked).unwrap();
  assert_eq!(changes_of(&again), changes_of(&found));
  assert_eq!(again.after, found.after);
}

fn moves_passives(engine: &Engine) {
  // NOTE: a build with a point wasted on a node that does nothing for the
  // stat, which a search for passives has to find and spend better
  engine.load(SPARK).unwrap();
  let report = engine.power(DAMAGE, 1).unwrap();
  let wasted = report
    .nodes
    .iter()
    .find(|node| !node.taken && node.points == Some(1) && node.change == 0.0)
    .expect("a node next to the build that adds nothing to the damage");
  engine
    .modify(&[Change::AllocateNode {
      node: wasted.id.to_string(),
      weapon_set: None,
      choice: None,
    }])
    .unwrap();
  let points = engine.summary().unwrap().allocated_nodes;
  let saved = engine.save().unwrap();

  let found = search(engine, &options(&[Kind::Passives], Vec::new())).unwrap();
  assert!(!found.steps.is_empty(), "{found:?}");
  assert!(found.after[DAMAGE] > found.before[DAMAGE]);
  assert!(engine.summary().unwrap().allocated_nodes <= points);

  engine.load(&saved).unwrap();
  engine.modify(&changes_of(&found)).unwrap();
  let made = engine.stats().unwrap()[DAMAGE];
  assert!((made - found.after[DAMAGE]).abs() <= made.abs() * 1e-9);
  assert!(engine.summary().unwrap().allocated_nodes <= points);
}

fn limits_uniques_by_price(engine: &Engine) {
  engine.load(SPARK).unwrap();
  let mut asked = options(&[Kind::Uniques], Vec::new());
  asked.slots = vec!["Weapon 1".to_string()];
  let free = search(engine, &asked).unwrap();
  assert!(!free.steps.is_empty());
  let name = free.steps[0]
    .what
    .strip_prefix("put ")
    .unwrap()
    .split(" in ")
    .next()
    .unwrap()
    .split(" (variant")
    .next()
    .unwrap()
    .to_string();
  assert!(free.steps[0].price_divine.is_none());

  let prices = HashMap::from([(name.to_lowercase(), 3.0)]);
  engine.load(SPARK).unwrap();
  asked.market = Some(Market {
    max_divine: 5.0,
    prices: prices.clone(),
  });
  let affordable = search(engine, &asked).unwrap();
  assert_eq!(affordable.steps.len(), 1);
  assert!(affordable.steps[0].what.contains(&name));
  assert_eq!(affordable.steps[0].price_divine, Some(3.0));

  // NOTE: a unique that costs more than the limit, or has no price, is not
  // suggested
  engine.load(SPARK).unwrap();
  asked.market = Some(Market {
    max_divine: 1.0,
    prices,
  });
  let none = search(engine, &asked).unwrap();
  assert!(none.steps.is_empty());
  assert_eq!(none.stopped, Stopped::NothingBetter);
}

fn stops_at_its_limits(engine: &Engine) {
  with_supports(engine);
  let mut asked = options(&[Kind::SupportGems], Vec::new());
  asked.evaluations = 20;
  let found = search(engine, &asked).unwrap();
  assert_eq!(found.stopped, Stopped::Evaluations);
  assert!(found.evaluations <= 30, "{}", found.evaluations);

  with_supports(engine);
  let mut asked = options(&[Kind::SupportGems], Vec::new());
  asked.time = Duration::ZERO;
  let found = search(engine, &asked).unwrap();
  assert_eq!(found.stopped, Stopped::Time);
  assert!(found.steps.is_empty());
}
