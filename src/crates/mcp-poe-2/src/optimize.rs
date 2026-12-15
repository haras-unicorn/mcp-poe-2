//! The search behind `optimize`: change a build so that one stat is as high as
//! it can be while others stay within limits.
//!
//! It is a hill climb. Each round it looks for the best move of each kind it
//! may make, makes the best of those and starts again from there, until
//! nothing helps or the budget is spent. A move is only believed when Path of
//! Building calculated it, and a move that was made is read back and checked
//! once more, because the calculation of a move that is only tried and the
//! build after it is made are not the same thing for every kind of move.
//!
//! Nothing is random and the Lua side lists in a stable order, so the same
//! call gives the same answer.

use std::collections::{BTreeSet, HashMap};
use std::time::{Duration, Instant};

use anyhow::{Result, bail};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::engine::Engine;
use crate::model::{
  AddOption, Change, Constraint, DropOption, Move, PassiveMoves,
};
use crate::stats::{Stats, pick};

/// What a search may change
#[derive(
  Debug,
  Clone,
  Copy,
  PartialEq,
  Eq,
  PartialOrd,
  Ord,
  Serialize,
  Deserialize,
  JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
  /// Which passive nodes are taken, with the points staying what they are
  Passives,
  /// Which support gems are in the main skill group
  SupportGems,
  /// Which unique items are in the slots
  Uniques,
}

/// Why a search stopped
#[derive(
  Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Stopped {
  /// No move of the kinds asked for makes it better. This is the end of the
  /// search and not a limit.
  NothingBetter,
  /// It made as many calculations as it was allowed
  Evaluations,
  /// It ran as long as it was allowed
  Time,
}

/// What a search is asked for
#[derive(Debug, Clone)]
pub struct Options {
  /// The stat to make as high as it can be
  pub maximize: String,
  /// What has to hold all the time
  pub constraints: Vec<Constraint>,
  /// What may be changed
  pub kinds: Vec<Kind>,
  /// The slots that uniques may be put in, all of them when empty
  pub slots: Vec<String>,
  /// The most calculations
  pub evaluations: u32,
  /// The longest it may run
  pub time: Duration,
  /// How many points away a node may be and still be taken
  pub reach: u32,
  /// How much better, as a share of the stat, a move has to make it
  pub min_gain: f64,
  /// How many moves are calculated for real in each round
  pub verify: usize,
  /// A stat that moves by less than this did not change
  pub tolerance: f64,
  /// What a unique may cost, when it is limited
  pub market: Option<Market>,
}

/// What uniques cost, for a search that has a price limit
#[derive(Debug, Clone)]
pub struct Market {
  /// The most a unique may cost, in divine orbs
  pub max_divine: f64,
  /// The price of each unique, in divine orbs, by its name in lower case
  pub prices: HashMap<String, f64>,
}

/// One move that was made
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Step {
  /// What kind of move
  pub kind: Kind,
  /// What it did, in words
  pub what: String,
  /// The changes that make it, which `modify` takes as they are
  pub changes: Vec<Change>,
  /// The maximized stat and the constrained ones, after the move
  pub values: Stats,
  /// How much the move added to the maximized stat
  pub gain: f64,
  /// What the unique costs in divine orbs, when it was priced
  #[serde(skip_serializing_if = "Option::is_none")]
  pub price_divine: Option<f64>,
}

/// What a search found
#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
  /// The stats asked about, before the first move
  pub before: Stats,
  /// The stats asked about, after the last move, read from the changed build
  pub after: Stats,
  /// The moves, in the order they were made
  pub steps: Vec<Step>,
  /// Why it stopped
  pub stopped: Stopped,
  /// How many calculations it made
  pub evaluations: u32,
  /// Things the caller should know about how far to trust it
  pub warnings: Vec<String>,
}

struct Candidate {
  kind: Kind,
  what: String,
  changes: Vec<Change>,
  values: Stats,
  price: Option<f64>,
  slot: Option<String>,
  key: String,
}

struct Search<'a> {
  engine: &'a Engine,
  options: &'a Options,
  names: Vec<String>,
  started: Instant,
  evaluations: u32,
  banned: BTreeSet<String>,
  // NOTE: what each move did to the stat when it was last calculated
  known: HashMap<String, f64>,
  // NOTE: the slot that the last move changed
  touched: Option<String>,
  supports: Option<Vec<String>>,
  skipped: u32,
  first_skipped: Option<String>,
}

// NOTE: how many of the taken nodes that cost least are tried as the ones to
// drop for a node that costs `points`, because every way to choose which
// would be far too many, and the cheapest are the ones that pay best
fn pool(points: u32) -> usize {
  match points {
    0 | 1 => 8,
    2 => 6,
    _ => 5,
  }
}

/// Search for the changes that make `options.maximize` highest while the
/// constraints hold, in the build that was loaded last. The build in the
/// engine is changed, so a caller loads it again before it uses it.
pub fn search(engine: &Engine, options: &Options) -> Result<Outcome> {
  let (mut search, before) = Search::start(engine, options)?;
  let (steps, after, stopped) = search.climb(&before)?;
  Ok(Outcome {
    before,
    after,
    steps,
    stopped,
    evaluations: search.evaluations,
    warnings: search.warnings(),
  })
}

impl<'a> Search<'a> {
  // NOTE: the stats that the search is about must exist, and the build must
  // hold its constraints, because the search only improves a build and does
  // not repair one
  fn start(engine: &'a Engine, options: &'a Options) -> Result<(Self, Stats)> {
    let mut names = vec![options.maximize.clone()];
    names.extend(options.constraints.iter().map(|each| each.stat.clone()));
    names.sort();
    names.dedup();
    if options.kinds.is_empty() {
      bail!("say what may change: `passives`, `support_gems` or `uniques`");
    }

    let stats = engine.stats()?;
    for name in &names {
      if !stats.contains_key(name) {
        bail!("{}", unknown_stat(&stats, name));
      }
    }
    let before = pick(&stats, &names);
    let search = Self {
      engine,
      options,
      names,
      started: Instant::now(),
      evaluations: 0,
      banned: BTreeSet::new(),
      known: HashMap::new(),
      touched: None,
      supports: None,
      skipped: 0,
      first_skipped: None,
    };
    if let Some(broken) = search.broken(&before) {
      bail!(
        "the build already breaks {broken}, and `optimize` only improves a \
         build that holds its constraints. Fix the build first, for example \
         with `modify`, or loosen the limit."
      );
    }
    Ok((search, before))
  }

  // NOTE: takes the best move of all the kinds that may change, again and
  // again, until nothing is better or a limit is reached. It returns the
  // moves, the stats after them and why it stopped.
  fn climb(&mut self, before: &Stats) -> Result<(Vec<Step>, Stats, Stopped)> {
    let points = self.engine.summary()?.allocated_nodes;
    let mut snapshot = self.engine.save()?;
    let mut current = before.clone();
    let mut steps = Vec::new();
    let mut stuck: BTreeSet<Kind> = BTreeSet::new();
    let mut warm: BTreeSet<Kind> = BTreeSet::new();
    let mut kinds = self.options.kinds.clone();
    kinds.sort();
    kinds.dedup();

    let stopped = loop {
      if let Some(stopped) = self.spent() {
        break stopped;
      }
      let open: Vec<Kind> = kinds
        .iter()
        .copied()
        .filter(|kind| !stuck.contains(kind))
        .collect();
      if open.is_empty() {
        break Stopped::NothingBetter;
      }
      let mut best: Option<Candidate> = None;
      for kind in open {
        // NOTE: the first round of a kind calculates all of its moves, and
        // the rounds after it the moves that look best, and all of them again
        // when those find nothing, so that the search ends only when it has
        // looked at everything
        let lazy = warm.contains(&kind);
        let mut found = self.round(kind, &current, lazy)?;
        if found.is_none() && lazy {
          found = self.round(kind, &current, false)?;
        }
        warm.insert(kind);
        match found {
          Some(candidate) => {
            let beats = best.as_ref().is_none_or(|held| {
              self.objective(&candidate.values) > self.objective(&held.values)
            });
            if beats {
              best = Some(candidate);
            }
          }
          None => {
            stuck.insert(kind);
          }
        }
        if self.spent().is_some() {
          break;
        }
      }
      let Some(candidate) = best else {
        continue;
      };

      match self.make(&candidate, &current, points)? {
        Some(real) => {
          steps.push(Step {
            kind: candidate.kind,
            what: candidate.what,
            changes: candidate.changes,
            gain: self.objective(&real) - self.objective(&current),
            values: real.clone(),
            price_divine: candidate.price,
          });
          current = real;
          self.touched = candidate.slot;
          snapshot = self.engine.save()?;
          stuck.clear();
        }
        None => {
          self.engine.load(&snapshot)?;
          self.banned.insert(candidate.key);
        }
      }
    };
    Ok((steps, current, stopped))
  }

  fn warnings(&self) -> Vec<String> {
    let mut warnings = Vec::new();
    if self.skipped > 0 {
      warnings.push(format!(
        "PoB could not calculate {} moves, which were left out. The first: {}",
        self.skipped,
        self.first_skipped.clone().unwrap_or_default()
      ));
    }
    warnings
  }
}

impl Search<'_> {
  fn round(
    &mut self,
    kind: Kind,
    current: &Stats,
    lazy: bool,
  ) -> Result<Option<Candidate>> {
    match kind {
      Kind::Passives => self.passives(current),
      Kind::SupportGems => self.gems(current, lazy),
      Kind::Uniques => self.uniques(current, lazy),
    }
  }

  fn spent(&self) -> Option<Stopped> {
    if self.evaluations >= self.options.evaluations {
      Some(Stopped::Evaluations)
    } else if self.started.elapsed() >= self.options.time {
      Some(Stopped::Time)
    } else {
      None
    }
  }

  fn objective(&self, values: &Stats) -> f64 {
    values
      .get(&self.options.maximize)
      .copied()
      .unwrap_or(f64::NEG_INFINITY)
  }

  // NOTE: the first constraint that does not hold, in words
  fn broken(&self, values: &Stats) -> Option<String> {
    self.options.constraints.iter().find_map(|constraint| {
      let value = values.get(&constraint.stat).copied()?;
      (!constraint.holds(value)).then(|| {
        let limit = match (constraint.at_least, constraint.at_most) {
          (Some(least), Some(most)) => {
            format!("between {least} and {most}")
          }
          (Some(least), None) => format!("at least {least}"),
          (None, Some(most)) => format!("at most {most}"),
          (None, None) => String::new(),
        };
        format!("{} (it is {value}, and has to be {limit})", constraint.stat)
      })
    })
  }

  fn feasible(&self, values: &Stats) -> bool {
    self.options.constraints.iter().all(|constraint| {
      values
        .get(&constraint.stat)
        .is_some_and(|value| constraint.holds(*value))
    })
  }

  // NOTE: a move counts when the constraints hold and the stat is higher by
  // more than noise
  fn better(&self, values: &Stats, current: &Stats) -> bool {
    let now = self.objective(current);
    let gain = self.objective(values) - now;
    self.feasible(values)
      && gain > (self.options.min_gain * now.abs()).max(self.options.tolerance)
  }

  fn calculate(&mut self, step: &Move) -> Option<Stats> {
    self.evaluations = self.evaluations.saturating_add(1);
    match self.engine.try_move(step, &self.names) {
      Ok(values) => Some(values),
      Err(error) => {
        self.skipped = self.skipped.saturating_add(1);
        if self.first_skipped.is_none() {
          self.first_skipped = Some(format!("{error:#}"));
        }
        None
      }
    }
  }

  // NOTE: make the move for real and read the build back. It counts only when
  // it is really better, within the same passive points. A move that does not
  // hold up is not an error: the caller puts the build back and does not try
  // the same move again.
  fn make(
    &self,
    candidate: &Candidate,
    current: &Stats,
    points: u32,
  ) -> Result<Option<Stats>> {
    if self.engine.modify(&candidate.changes).is_err() {
      return Ok(None);
    }
    let real = pick(&self.engine.stats()?, &self.names);
    let spent = self.engine.summary()?.allocated_nodes;
    Ok((spent <= points && self.better(&real, current)).then_some(real))
  }

  fn passives(&mut self, current: &Stats) -> Result<Option<Candidate>> {
    let moves = self.engine.passive_moves(&self.names, self.options.reach)?;
    self.evaluations = self.evaluations.saturating_add(moves.calculations);

    let mut drops: Vec<&DropOption> = moves.drops.iter().collect();
    drops.sort_by(|left, right| {
      self
        .objective(&right.values)
        .total_cmp(&self.objective(&left.values))
    });

    let mut guesses: Vec<(bool, f64, Vec<&DropOption>, &AddOption)> =
      Vec::new();
    for add in &moves.adds {
      let wanted = usize::try_from(add.cost).unwrap_or(usize::MAX);
      let cheapest: Vec<&DropOption> =
        drops.iter().copied().take(pool(add.cost)).collect();
      for paid in combinations(&cheapest, wanted) {
        let guess = self.estimate(&moves, &paid, add);
        guesses.push((
          self.feasible(&guess),
          self.objective(&guess),
          paid,
          add,
        ));
      }
    }
    guesses.sort_by(|left, right| {
      right
        .0
        .cmp(&left.0)
        .then_with(|| right.1.total_cmp(&left.1))
    });

    let mut best: Option<Candidate> = None;
    for (_, _, paid, add) in guesses.into_iter().take(self.options.verify) {
      if self.spent().is_some() {
        break;
      }
      let step = Move::Passives {
        remove: paid.iter().map(|each| each.id).collect(),
        add: vec![add.id],
      };
      let mut changes: Vec<Change> = paid
        .iter()
        .map(|each| Change::DeallocateNode {
          node: each.id.to_string(),
        })
        .collect();
      changes.push(Change::AllocateNode {
        node: add.id.to_string(),
        weapon_set: None,
        choice: None,
      });
      let key = format!("{changes:?}");
      if self.banned.contains(&key) {
        continue;
      }
      let Some(values) = self.calculate(&step) else {
        continue;
      };
      if self.better(&values, current)
        && best.as_ref().is_none_or(|held| {
          self.objective(&values) > self.objective(&held.values)
        })
      {
        let dropped: Vec<&str> =
          paid.iter().map(|each| each.name.as_str()).collect();
        best = Some(Candidate {
          kind: Kind::Passives,
          what: format!(
            "dropped {} and took {}, which is {} passive points",
            dropped.join(", "),
            add.name,
            add.cost
          ),
          changes,
          values,
          price: None,
          slot: None,
          key,
        });
      }
    }
    Ok(best)
  }

  // NOTE: what the build would have after a move, if what each node does to
  // it simply added up. It is only used to choose which moves to calculate.
  fn estimate(
    &self,
    moves: &PassiveMoves,
    paid: &[&DropOption],
    add: &AddOption,
  ) -> Stats {
    self
      .names
      .iter()
      .filter_map(|name| {
        let base = moves.base.get(name).copied()?;
        let mut value = base;
        for each in paid {
          value += each.values.get(name).copied()? - base;
        }
        value += add.values.get(name).copied()? - base;
        Some((name.clone(), value))
      })
      .collect()
  }

  fn gems(&mut self, current: &Stats, lazy: bool) -> Result<Option<Candidate>> {
    if self.supports.is_none() {
      self.supports = Some(
        self
          .engine
          .gems()?
          .into_iter()
          .filter(|gem| {
            gem
              .kind
              .as_deref()
              .is_some_and(|kind| kind.eq_ignore_ascii_case("support"))
          })
          .map(|gem| gem.name)
          .collect(),
      );
    }
    let supports = self.supports.clone().unwrap_or_default();
    let summary = self.engine.summary()?;
    let Some(group) = summary.skills.iter().find(|group| group.is_main) else {
      return Ok(None);
    };

    let mut trials = Vec::new();
    for gem in group.gems.iter().filter(|gem| gem.enabled) {
      if !supports.contains(&gem.name) {
        continue;
      }
      for with in &supports {
        if group.gems.iter().any(|each| &each.name == with) {
          continue;
        }
        trials.push(Trial {
          kind: Kind::SupportGems,
          key: format!("{}|{}|{with}", group.index, gem.name),
          step: Move::Gem {
            group: group.index,
            gem: gem.name.clone(),
            with: with.clone(),
          },
          changes: vec![
            Change::RemoveGem {
              group: group.index,
              gem: gem.name.clone(),
            },
            Change::SetGem {
              group: group.index,
              gem: with.clone(),
              level: None,
              quality: gem.quality,
              enabled: None,
              minion: None,
              minion_skill: None,
              stat_set: None,
              stages: None,
              mines: None,
            },
          ],
          what: format!(
            "put {with} in the place of {} in skill group {}",
            gem.name, group.index
          ),
          price: None,
          slot: None,
        });
      }
    }
    Ok(self.best_of(trials, current, lazy))
  }

  fn uniques(
    &mut self,
    current: &Stats,
    lazy: bool,
  ) -> Result<Option<Candidate>> {
    let moves = self.engine.unique_moves(&self.options.slots)?;
    let worn: BTreeSet<String> = self
      .engine
      .items()?
      .iter()
      .filter_map(|each| each.name.as_deref().map(str::to_lowercase))
      .collect();

    let mut trials = Vec::new();
    for unique in moves {
      let name = unique.name.to_lowercase();
      // NOTE: the same unique twice is not a thing that the game allows for
      // most of them, and a unique that is in the slot is not a change
      if worn.contains(&name) {
        continue;
      }
      let price = match &self.options.market {
        Some(market) => match market.prices.get(&name) {
          Some(price) if *price <= market.max_divine => Some(*price),
          _ => continue,
        },
        None => None,
      };
      let variants: Vec<Option<u32>> = match unique.variants {
        Some(count) => (1..=count).map(Some).collect(),
        None => vec![None],
      };
      for variant in variants {
        let which = variant
          .map(|each| format!(" (variant {each})"))
          .unwrap_or_default();
        trials.push(Trial {
          kind: Kind::Uniques,
          key: format!("{}|{name}|{variant:?}", unique.slot),
          step: Move::Unique {
            slot: unique.slot.clone(),
            unique: unique.name.clone(),
            variant,
          },
          changes: vec![Change::SetItem {
            slot: unique.slot.clone(),
            text: None,
            unique: Some(unique.name.clone()),
            variant: variant.map(|each| each.to_string()),
          }],
          what: format!("put {}{which} in {}", unique.name, unique.slot),
          price,
          slot: Some(unique.slot.clone()),
        });
      }
    }
    Ok(self.best_of(trials, current, lazy))
  }

  // NOTE: the best of some moves, by calculating them. In a round after the
  // first, what each move did last time says which are worth calculating
  // again: the ones that were never calculated, the ones in the slot that
  // changed, and the best of the rest. Calculating all of them in every round
  // is most of the time of a search, and a move that did little last time
  // rarely does much now. When that finds nothing, the caller calculates all.
  fn best_of(
    &mut self,
    mut trials: Vec<Trial>,
    current: &Stats,
    lazy: bool,
  ) -> Option<Candidate> {
    trials.retain(|trial| !self.banned.contains(&trial.key));
    let known = |trial: &Trial| {
      self.known.get(&trial.key).copied().unwrap_or(f64::INFINITY)
    };
    trials.sort_by(|left, right| known(right).total_cmp(&known(left)));

    let mut later = 0usize;
    let mut best: Option<Candidate> = None;
    for trial in trials {
      if lazy {
        let fresh = !self.known.contains_key(&trial.key);
        let here = trial.slot.is_some() && trial.slot == self.touched;
        if !fresh && !here {
          if later >= self.options.verify.saturating_mul(3) {
            continue;
          }
          later = later.saturating_add(1);
        }
      }
      if self.spent().is_some() {
        break;
      }
      let Some(values) = self.calculate(&trial.step) else {
        continue;
      };
      let gain = self.objective(&values) - self.objective(current);
      self.known.insert(
        trial.key.clone(),
        if self.feasible(&values) {
          gain
        } else {
          f64::NEG_INFINITY
        },
      );
      let beats = best.as_ref().is_none_or(|held| {
        self.objective(&values) > self.objective(&held.values)
      });
      if beats && self.better(&values, current) {
        best = Some(Candidate {
          kind: trial.kind,
          what: trial.what,
          changes: trial.changes,
          values,
          price: trial.price,
          slot: trial.slot,
          key: trial.key,
        });
      }
    }
    best
  }
}

// NOTE: a move that could be calculated, before it is
struct Trial {
  kind: Kind,
  key: String,
  step: Move,
  changes: Vec<Change>,
  what: String,
  price: Option<f64>,
  slot: Option<String>,
}

// NOTE: every way to choose `size` of `items`, in order
fn combinations<T: Copy>(items: &[T], size: usize) -> Vec<Vec<T>> {
  if size == 0 {
    return vec![Vec::new()];
  }
  let mut found = Vec::new();
  for (index, first) in items.iter().enumerate() {
    let rest = items.get(index.saturating_add(1)..).unwrap_or(&[]);
    for tail in combinations(rest, size.saturating_sub(1)) {
      let mut chosen = vec![*first];
      chosen.extend(tail);
      found.push(chosen);
    }
  }
  found
}

fn unknown_stat(all: &Stats, name: &str) -> String {
  let wanted = name.to_lowercase();
  let close: Vec<&str> = all
    .keys()
    .map(String::as_str)
    .filter(|each| {
      let each = each.to_lowercase();
      each.contains(&wanted) || wanted.contains(&each)
    })
    .take(8)
    .collect();
  if close.is_empty() {
    format!("PoB calculates no stat called {name}")
  } else {
    format!(
      "PoB calculates no stat called {name}, the closest are {}",
      close.join(", ")
    )
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn combinations_choose_in_order() {
    assert_eq!(combinations(&[1, 2, 3], 2), [[1, 2], [1, 3], [2, 3]]);
    assert_eq!(combinations(&[1, 2], 3), Vec::<Vec<i32>>::new());
    assert_eq!(combinations(&[1, 2], 0), [Vec::<i32>::new()]);
  }

  #[test]
  fn a_stat_nobody_has_suggests_close_ones() {
    let stats = Stats::from([
      ("FireResist".to_string(), 1.0),
      ("FireResistOverCap".to_string(), 1.0),
      ("Life".to_string(), 1.0),
    ]);
    let said = unknown_stat(&stats, "Fire");
    assert!(said.contains("FireResist, FireResistOverCap"), "{said}");
    assert!(!unknown_stat(&stats, "Nonsense").contains("closest"));
  }
}
