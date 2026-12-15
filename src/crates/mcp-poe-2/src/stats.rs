//! The numbers PoB calculates, and the difference between two sets of them.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Every number PoB calculated for a build, by name
pub type Stats = BTreeMap<String, f64>;

/// A stat that is not the same in two builds
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct StatChange {
  /// The stat's name in PoB
  pub name: String,
  /// The value before. A stat that was not there counts as 0.
  pub before: f64,
  /// The value after. A stat that is gone counts as 0.
  pub after: f64,
  /// `after` minus `before`
  pub delta: f64,
  /// The change as a percentage of `before`. Missing when `before` is 0.
  pub percent: Option<f64>,
}

/// The stats with these names. Names PoB did not calculate are left out.
///
/// ```
/// use mcp_poe_2::stats::{Stats, pick};
///
/// let stats = Stats::from([("Life".to_string(), 90.0)]);
/// let names = ["Life".to_string(), "Mana".to_string()];
/// assert_eq!(pick(&stats, &names).len(), 1);
/// ```
pub fn pick(stats: &Stats, names: &[String]) -> Stats {
  names
    .iter()
    .filter_map(|name| stats.get(name).map(|value| (name.clone(), *value)))
    .collect()
}

/// What changed between two sets of stats, the biggest relative changes first.
/// A stat that goes from nothing to something comes before all of them, and
/// stats that move by no more than `tolerance` are left out.
///
/// ```
/// use mcp_poe_2::stats::{Stats, compare};
///
/// let before = Stats::from([("Life".to_string(), 100.0)]);
/// let after = Stats::from([("Life".to_string(), 150.0)]);
/// let changes = compare(&before, &after, 1e-9);
/// assert_eq!(changes[0].percent, Some(50.0));
/// ```
pub fn compare(
  before: &Stats,
  after: &Stats,
  tolerance: f64,
) -> Vec<StatChange> {
  let mut changes = before
    .keys()
    .chain(after.keys())
    .collect::<std::collections::BTreeSet<_>>()
    .into_iter()
    .filter_map(|name| {
      let before = before.get(name).copied().unwrap_or_default();
      let after = after.get(name).copied().unwrap_or_default();
      let delta = after - before;
      (delta.abs() > tolerance).then(|| StatChange {
        name: name.clone(),
        before,
        after,
        delta,
        percent: (before != 0.0).then(|| delta / before.abs() * 100.0),
      })
    })
    .collect::<Vec<_>>();
  changes.sort_by(|left, right| {
    size(right)
      .partial_cmp(&size(left))
      .unwrap_or(Ordering::Equal)
      .then_with(|| left.name.cmp(&right.name))
  });
  changes
}

fn size(change: &StatChange) -> f64 {
  change.percent.map_or(f64::INFINITY, f64::abs)
}

#[cfg(test)]
mod tests {
  use super::*;

  fn stats(entries: &[(&str, f64)]) -> Stats {
    entries
      .iter()
      .map(|(name, value)| ((*name).to_string(), *value))
      .collect()
  }

  #[test]
  fn equal_stats_have_no_changes() {
    let same = stats(&[("Life", 100.0), ("Mana", 50.0)]);
    assert!(compare(&same, &same, 1e-9).is_empty());
  }

  #[test]
  fn a_change_below_the_tolerance_is_not_a_change() {
    let before = stats(&[("Life", 100.0)]);
    let after = stats(&[("Life", 100.0000001)]);
    assert!(compare(&before, &after, 1e-3).is_empty());
    assert_eq!(compare(&before, &after, 1e-9).len(), 1);
  }

  #[test]
  fn changes_are_ordered_by_how_big_they_are_relatively() {
    let before = stats(&[("A", 100.0), ("B", 10.0), ("C", 0.0), ("D", 10.0)]);
    let after = stats(&[("A", 110.0), ("B", 20.0), ("C", 5.0), ("D", 5.0)]);
    let names = compare(&before, &after, 1e-9)
      .into_iter()
      .map(|change| change.name)
      .collect::<Vec<_>>();
    assert_eq!(names, ["C", "B", "D", "A"]);
  }

  #[test]
  fn a_stat_on_one_side_only_counts_as_zero() {
    let changes = compare(&stats(&[]), &stats(&[("Life", 70.0)]), 1e-9);
    assert_eq!(changes[0].before, 0.0);
    assert_eq!(changes[0].percent, None);
    let changes = compare(&stats(&[("Life", 70.0)]), &stats(&[]), 1e-9);
    assert_eq!(changes[0].percent, Some(-100.0));
  }
}
