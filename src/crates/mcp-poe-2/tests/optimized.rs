//! The search for a better build, run to its end on a build of the live game,
//! against the answer that was kept the last time.
//!
//! The search is deterministic, so the same build, the same question and the
//! same Path of Building have to give the same moves. When one of them changes
//! on purpose, so does the answer, and `MCP_POE_2_UPDATE_SNAPSHOT=1 cargo test
//! --test optimized` writes the new one for review and commit.
//!
//! Every kind of change is searched on its own, because each of them ends
//! within a minute, and all of them together take much longer than that.

// NOTE: cargo always builds this file as a test, and the attribute tells clippy
// that everything in it, helpers included, may unwrap and index like a test
#![cfg(test)]

use std::path::PathBuf;
use std::time::Duration;

use mcp_poe_2::code::decode;
use mcp_poe_2::engine::Engine;
use mcp_poe_2::model::{Change, Constraint};
use mcp_poe_2::optimize::{Kind, Options, Stopped, search};
use mcp_poe_2::settings::Settings;
use mcp_poe_2::source::Source;
use serde::{Deserialize, Serialize};

const TACTICIAN: &str = include_str!("fixtures/tactician-buff-stacker.txt");

const MAXIMIZE: &str = "CombinedDPS";

// NOTE: the stats can differ in their last digits from one machine to another,
// and a move that is not the same is a different answer
const RELATIVE_ERROR: f64 = 1e-6;

// NOTE: the snapshot is a file in the source tree, and a check builds in a copy
// of it, so a test only writes there when it is asked to
const UPDATE_VARIABLE: &str = "MCP_POE_2_UPDATE_SNAPSHOT";

// NOTE: "as long as it takes", so that a search stops because it has nothing
// better and not because of a limit, which the test asserts
const FOREVER: Duration = Duration::from_secs(3600);

#[derive(Debug, Serialize, Deserialize)]
struct Snapshot {
  maximize: String,
  searches: Vec<Searched>,
}

#[derive(Debug, Serialize, Deserialize)]
struct Searched {
  kind: Kind,
  before: f64,
  after: f64,
  moves: Vec<Move>,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Move {
  what: String,
  changes: Vec<Change>,
}

#[test]
fn the_changes_found_for_a_build_are_the_ones_found_before() {
  let settings = Settings::default();
  let engine = Engine::boot(Source::embedded().unwrap(), &settings).unwrap();
  let xml = decode(TACTICIAN, settings.limits()).unwrap();
  engine.load(&xml).unwrap();
  let life = engine.stats().unwrap()["Life"];

  let mut searches = Vec::new();
  for kind in [Kind::Passives, Kind::SupportGems, Kind::Uniques] {
    engine.load(&xml).unwrap();
    let found = search(
      &engine,
      &Options {
        maximize: MAXIMIZE.to_string(),
        constraints: vec![
          at_least("Life", life),
          at_least("FireResist", 75.0),
          at_least("ColdResist", 75.0),
          at_least("LightningResist", 75.0),
        ],
        kinds: vec![kind],
        slots: Vec::new(),
        evaluations: u32::MAX,
        time: FOREVER,
        reach: settings.optimize_reach,
        min_gain: settings.optimize_min_gain,
        verify: settings.optimize_verify,
        tolerance: settings.stat_tolerance,
        market: None,
      },
    )
    .unwrap();
    assert_eq!(found.stopped, Stopped::NothingBetter, "{kind:?}");
    searches.push(Searched {
      kind,
      before: found.before[MAXIMIZE],
      after: found.after[MAXIMIZE],
      moves: found
        .steps
        .iter()
        .map(|step| Move {
          what: step.what.clone(),
          changes: step.changes.clone(),
        })
        .collect(),
    });
  }
  let answer = Snapshot {
    maximize: MAXIMIZE.to_string(),
    searches,
  };

  let path = snapshot_path();
  if std::env::var_os(UPDATE_VARIABLE).is_some() {
    let text = serde_json::to_string_pretty(&answer).unwrap();
    std::fs::write(&path, format!("{text}\n")).unwrap();
    return;
  }
  let text = std::fs::read_to_string(&path).unwrap_or_else(|error| {
    panic!(
      "there is no snapshot at {}: {error}. Run the test with \
       {UPDATE_VARIABLE}=1 to write it.",
      path.display()
    )
  });
  assert_same(&serde_json::from_str(&text).unwrap(), &answer);
}

fn at_least(stat: &str, value: f64) -> Constraint {
  Constraint {
    stat: stat.to_string(),
    at_least: Some(value),
    at_most: None,
  }
}

fn snapshot_path() -> PathBuf {
  PathBuf::from(env!("CARGO_MANIFEST_DIR"))
    .join("tests/fixtures/tactician-buff-stacker.optimized.json")
}

fn close(kept: f64, now: f64) -> bool {
  (kept - now).abs() <= kept.abs() * RELATIVE_ERROR
}

fn assert_same(kept: &Snapshot, now: &Snapshot) {
  let hint = format!(
    "The answer changed. If that is on purpose, run the test with \
     {UPDATE_VARIABLE}=1 and commit the new snapshot."
  );
  assert_eq!(kept.maximize, now.maximize, "{hint}");
  assert_eq!(kept.searches.len(), now.searches.len(), "{hint}");
  for (was, is) in kept.searches.iter().zip(&now.searches) {
    let kind = was.kind;
    assert_eq!(was.kind, is.kind, "{hint}");
    assert!(close(was.before, is.before), "{kind:?} before. {hint}");
    for (index, (kept, now)) in was.moves.iter().zip(&is.moves).enumerate() {
      assert_eq!(kept, now, "{kind:?} move {index} is not the same. {hint}");
    }
    assert_eq!(
      was.moves.len(),
      is.moves.len(),
      "{kind:?} has other moves. {hint}"
    );
    assert!(
      close(was.after, is.after),
      "{kind:?} ends at {} and it was {}. {hint}",
      is.after,
      was.after
    );
  }
}
