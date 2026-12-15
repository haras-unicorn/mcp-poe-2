//! The search for a better build against a build of level 99 on the live
//! passive tree, which is much bigger than the one the other tests use, so
//! that what a calculation costs and what the limits of a search do are not
//! only known for a small build.

// NOTE: cargo always builds this file as a test, and the attribute tells clippy
// that everything in it, helpers included, may unwrap and index like a test
#![cfg(test)]

use std::time::{Duration, Instant};

use mcp_poe_2::code::decode;
use mcp_poe_2::engine::Engine;
use mcp_poe_2::model::Change;
use mcp_poe_2::optimize::{Kind, Options, Outcome, Stopped, search};
use mcp_poe_2::settings::Settings;
use mcp_poe_2::source::Source;

const TACTICIAN: &str = include_str!("fixtures/tactician-buff-stacker.txt");

const DAMAGE: &str = "CombinedDPS";

// NOTE: what one calculation of this build costs is a few milliseconds on a
// machine of today, and a search is made of thousands of them. The limit is
// far above that, so that only a calculation that has become slow in a way
// that matters fails the test, and not a busy machine.
const MOST_SECONDS_PER_CALCULATION: f64 = 0.15;

// NOTE: a round of the search is not interrupted, so a limit is passed by at
// most what one round costs. On this build that is about a second, and the
// slack is for a machine that is much slower.
const SLACK: Duration = Duration::from_secs(30);

#[test]
fn a_big_build_is_searched_within_its_limits() {
  let settings = Settings::default();
  let engine = Engine::boot(Source::embedded().unwrap(), &settings).unwrap();

  calculates_the_build(&engine, &settings);
  stops_at_its_calculations(&engine, &settings);
  stops_at_its_time(&engine, &settings);
  promises_what_it_found(&engine, &settings);
}

fn load(engine: &Engine, settings: &Settings) {
  let xml = decode(TACTICIAN, settings.limits()).unwrap();
  engine.load(&xml).unwrap();
}

fn options(
  settings: &Settings,
  kinds: &[Kind],
  evaluations: u32,
  time: Duration,
) -> Options {
  Options {
    maximize: DAMAGE.to_string(),
    constraints: Vec::new(),
    kinds: kinds.to_vec(),
    slots: Vec::new(),
    evaluations,
    time,
    reach: settings.optimize_reach,
    min_gain: settings.optimize_min_gain,
    verify: settings.optimize_verify,
    tolerance: settings.stat_tolerance,
    market: None,
  }
}

fn changes_of(outcome: &Outcome) -> Vec<Change> {
  outcome
    .steps
    .iter()
    .flat_map(|step| step.changes.iter().cloned())
    .collect()
}

fn seconds_per_calculation(took: Duration, found: &Outcome) -> f64 {
  took.as_secs_f64() / f64::from(found.evaluations.max(1))
}

fn calculates_the_build(engine: &Engine, settings: &Settings) {
  load(engine, settings);
  let summary = engine.summary().unwrap();
  let versions = engine.versions().unwrap();
  assert_eq!(summary.class, "Mercenary");
  assert_eq!(summary.level, 99);
  assert_eq!(summary.tree_version, versions.latest_tree_version);
  assert!(summary.allocated_nodes > 100, "{}", summary.allocated_nodes);
  assert!(engine.stats().unwrap()[DAMAGE] > 0.0);
}

fn stops_at_its_calculations(engine: &Engine, settings: &Settings) {
  load(engine, settings);
  let asked =
    options(settings, &[Kind::Passives], 300, Duration::from_secs(600));
  let started = Instant::now();
  let found = search(engine, &asked).unwrap();
  let took = started.elapsed();

  assert_eq!(found.stopped, Stopped::Evaluations);
  assert!(
    found.evaluations >= asked.evaluations,
    "{}",
    found.evaluations
  );
  // NOTE: the round that is under way is finished, and the first round
  // calculates every move of its kind, so the limit is passed by about a
  // round and not by more
  assert!(
    found.evaluations <= asked.evaluations.saturating_mul(3),
    "{} calculations for a limit of {}",
    found.evaluations,
    asked.evaluations
  );
  let each = seconds_per_calculation(took, &found);
  assert!(
    each < MOST_SECONDS_PER_CALCULATION,
    "{each} seconds for each of {} calculations, {took:?} in all",
    found.evaluations
  );
}

fn stops_at_its_time(engine: &Engine, settings: &Settings) {
  load(engine, settings);
  let asked = options(
    settings,
    &[Kind::Uniques],
    settings.optimize_evaluations,
    Duration::from_secs(2),
  );
  let started = Instant::now();
  let found = search(engine, &asked).unwrap();
  let took = started.elapsed();

  assert_eq!(found.stopped, Stopped::Time);
  assert!(took >= asked.time, "{took:?}");
  assert!(
    took <= asked.time.saturating_add(SLACK),
    "{took:?} for a limit of {:?}",
    asked.time
  );
  assert!(found.evaluations > 0);
  let each = seconds_per_calculation(took, &found);
  assert!(
    each < MOST_SECONDS_PER_CALCULATION,
    "{each} seconds for each of {} calculations, {took:?} in all",
    found.evaluations
  );
}

fn promises_what_it_found(engine: &Engine, settings: &Settings) {
  load(engine, settings);
  let asked =
    options(settings, &[Kind::Passives], 600, Duration::from_secs(600));
  let found = search(engine, &asked).unwrap();
  assert!(!found.steps.is_empty());
  assert!(found.after[DAMAGE] > found.before[DAMAGE]);

  // NOTE: the changes are the answer, so making them to the build that was
  // searched has to give what the answer says, which is what a caller of
  // `modify` relies on
  load(engine, settings);
  engine.modify(&changes_of(&found)).unwrap();
  let made = engine.stats().unwrap()[DAMAGE];
  assert!(
    (made - found.after[DAMAGE]).abs() <= made.abs() * 1e-9,
    "{made} against {}",
    found.after[DAMAGE]
  );

  // NOTE: the same question has the same answer
  load(engine, settings);
  let again = search(engine, &asked).unwrap();
  assert_eq!(changes_of(&again), changes_of(&found));
  assert_eq!(again.after, found.after);
}
