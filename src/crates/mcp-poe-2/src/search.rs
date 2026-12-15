//! Finding what was asked for when the words are not quite right.
//!
//! Everything the tools search goes through here: gems, nodes, uniques,
//! campaign bonuses, areas and prices. A query is cut into words, and each
//! word is matched to the names of a thing the way a fuzzy finder does it, by
//! [`nucleo_matcher`] (the matcher of the Helix editor): the letters of the
//! word have to be in the name in order, but not next to each other, so a word
//! with letters missing still matches, and words may come in any order. What
//! the words do not find in a name has to be said by one line of the thing's
//! details, whole, so `to dexterity` finds the nodes that give dexterity and
//! not every node that has a `to` somewhere.
//!
//! This is forgiving about missing letters, and not about wrong or swapped
//! ones: `hienkora` does not find `Hinekora`.

use std::cmp::Reverse;

use nucleo_matcher::{Config, Matcher, Utf32Str};

use crate::model::{
  AffixInfo, AreaInfo, AscendancyInfo, BaseInfo, ConfigOption, Found, GemInfo,
  MinionInfo, NodeInfo, Price, QuestReward, RuneInfo, UniqueInfo,
};

/// Something that can be found by what it is called and what it says
pub trait Searchable {
  /// The names it goes by, which a query is matched to first
  fn names(&self) -> Vec<String>;

  /// The rest of what it says about itself, in lines. The words of a query that
  /// are not in a name have to be in one line of these together.
  fn details(&self) -> Vec<String>;
}

/// The best `limit` of `items` for `query`, with how many matched in all
///
/// A thing called what the query says comes first, then the ones that have
/// every word in a name, the better matches before the worse, then the ones
/// that say the rest of the words in their details. Things that match equally
/// stay in the order they came in, so the caller decides ties. `slack` is how
/// many letters more than its own length the letters of a word may be spread
/// over in a name.
///
/// ```
/// use mcp_poe_2::search::{Searchable, find};
///
/// struct Gem(&'static str);
///
/// impl Searchable for Gem {
///   fn names(&self) -> Vec<String> {
///     vec![self.0.to_string()]
///   }
///   fn details(&self) -> Vec<String> {
///     Vec::new()
///   }
/// }
///
/// let found = find(vec![Gem("Frost Bomb"), Gem("Spark")], "bomb frost", 5, 2);
/// assert_eq!(found.results[0].0, "Frost Bomb");
/// assert_eq!(found.total, 1);
/// ```
pub fn find<T: Searchable>(
  items: Vec<T>,
  query: &str,
  limit: usize,
  slack: u32,
) -> Found<T> {
  let query = Query::new(query, slack);
  if query.words.is_empty() {
    return Found {
      total: 0,
      results: Vec::new(),
    };
  }
  let mut matching = Matching::new();
  let mut ranked: Vec<(Rank, T)> = items
    .into_iter()
    .filter_map(|item| {
      query.rank(&item, &mut matching).map(|rank| (rank, item))
    })
    .collect();
  ranked.sort_by_key(|(rank, _)| *rank);
  Found {
    total: ranked.len(),
    results: ranked
      .into_iter()
      .take(limit)
      .map(|(_, item)| item)
      .collect(),
  }
}

// NOTE: the variants are in the order of how good a match is, which is what
// the derived ordering sorts by
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Tier {
  Exact,
  Names,
  Details,
}

// NOTE: the score is reversed so that a higher one sorts first
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Rank {
  tier: Tier,
  score: Reverse<u32>,
}

struct Query {
  whole: String,
  words: Vec<String>,
  slack: u32,
}

impl Query {
  fn new(text: &str, slack: u32) -> Self {
    let whole = normalize(text);
    let words = whole.split(' ').filter(|word| !word.is_empty());
    Self {
      words: words.map(str::to_string).collect(),
      whole,
      slack,
    }
  }

  fn rank<T: Searchable>(
    &self,
    item: &T,
    matching: &mut Matching,
  ) -> Option<Rank> {
    let names: Vec<String> =
      item.names().iter().map(|n| normalize(n)).collect();
    if names.contains(&self.whole) {
      return Some(Rank {
        tier: Tier::Exact,
        score: Reverse(0),
      });
    }

    let mut score = 0_u32;
    let mut unnamed: Vec<&str> = Vec::new();
    for word in &self.words {
      let best = names
        .iter()
        .filter_map(|name| matching.fuzzy(name, word, self.slack))
        .max();
      match best {
        Some(found) => score = score.saturating_add(found),
        None => unnamed.push(word),
      }
    }
    if unnamed.is_empty() {
      return Some(Rank {
        tier: Tier::Names,
        score: Reverse(score),
      });
    }

    let said = item
      .details()
      .iter()
      .map(|line| normalize(line))
      .any(|line| unnamed.iter().all(|word| line.contains(word)));
    said.then_some(Rank {
      tier: Tier::Details,
      score: Reverse(score),
    })
  }
}

// NOTE: the matcher and the buffers it works in are made once for a search,
// because it asks them for every word of every name
struct Matching {
  matcher: Matcher,
  haystack: Vec<char>,
  needle: Vec<char>,
  indices: Vec<u32>,
}

impl Matching {
  fn new() -> Self {
    Self {
      matcher: Matcher::new(Config::DEFAULT),
      haystack: Vec::new(),
      needle: Vec::new(),
      indices: Vec::new(),
    }
  }

  /// How well `word` is in `name`, if its letters are in order and no further
  /// apart than `slack` more than its length
  fn fuzzy(&mut self, name: &str, word: &str, slack: u32) -> Option<u32> {
    self.haystack.clear();
    self.needle.clear();
    self.indices.clear();
    let haystack = Utf32Str::new(name, &mut self.haystack);
    let needle = Utf32Str::new(word, &mut self.needle);
    let score =
      self
        .matcher
        .fuzzy_indices(haystack, needle, &mut self.indices)?;

    let first = self.indices.iter().min()?;
    let last = self.indices.iter().max()?;
    let spread = last.abs_diff(*first).saturating_add(1);
    let length = u32::try_from(word.chars().count()).unwrap_or(u32::MAX);
    (spread <= length.saturating_add(slack)).then_some(u32::from(score))
  }
}

// NOTE: letter case, apostrophes and everything that is not a letter or a
// digit do not matter, so `Hinekora's Lock` and `hinekoras-lock` are the same
fn normalize(text: &str) -> String {
  let spaced: String = text
    .chars()
    .filter(|character| !matches!(character, '\'' | '\u{2019}'))
    .map(|character| {
      if character.is_alphanumeric() {
        character.to_lowercase().collect::<String>()
      } else {
        " ".to_string()
      }
    })
    .collect();
  spaced.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl Searchable for GemInfo {
  fn names(&self) -> Vec<String> {
    vec![self.name.clone()]
  }

  fn details(&self) -> Vec<String> {
    let mut words = self.tags.clone();
    words.extend(self.kind.clone());
    vec![words.join(" ")]
  }
}

impl Searchable for NodeInfo {
  fn names(&self) -> Vec<String> {
    vec![self.name.clone()]
  }

  fn details(&self) -> Vec<String> {
    let mut lines = self.stats.clone();
    lines.extend(self.ascendancy.clone());
    lines
  }
}

impl Searchable for UniqueInfo {
  fn names(&self) -> Vec<String> {
    vec![self.name.clone()]
  }

  fn details(&self) -> Vec<String> {
    let mut lines: Vec<String> = self.base.iter().cloned().collect();
    lines.extend(self.lines.iter().cloned());
    lines
  }
}

impl Searchable for QuestReward {
  fn names(&self) -> Vec<String> {
    let mut names = vec![self.area.clone()];
    names.extend(self.source.clone());
    names
  }

  fn details(&self) -> Vec<String> {
    let mut lines: Vec<String> = self.reward.iter().cloned().collect();
    lines.extend(self.choices.iter().cloned());
    lines.extend(self.act.map(|act| format!("act {act}")));
    lines
  }
}

impl Searchable for AreaInfo {
  fn names(&self) -> Vec<String> {
    vec![self.name.clone()]
  }

  fn details(&self) -> Vec<String> {
    self
      .act
      .map(|act| format!("act {act}"))
      .into_iter()
      .collect()
  }
}

impl Searchable for ConfigOption {
  fn names(&self) -> Vec<String> {
    vec![self.label.clone(), self.name.clone()]
  }

  fn details(&self) -> Vec<String> {
    let mut lines: Vec<String> = self.description.iter().cloned().collect();
    lines.extend(self.section.clone());
    lines.extend(self.choices.iter().map(|choice| choice.label.clone()));
    lines
  }
}

impl Searchable for AscendancyInfo {
  fn names(&self) -> Vec<String> {
    vec![self.name.clone(), self.class.clone()]
  }

  fn details(&self) -> Vec<String> {
    let mut lines = Vec::new();
    for node in &self.nodes {
      lines.push(node.name.clone());
      lines.extend(node.stats.iter().cloned());
    }
    lines
  }
}

impl Searchable for MinionInfo {
  fn names(&self) -> Vec<String> {
    vec![self.name.clone()]
  }

  fn details(&self) -> Vec<String> {
    let mut words = self.tags.clone();
    words.extend(self.category.clone());
    words.push(self.kind.replace('_', " "));
    let mut lines = vec![words.join(" ")];
    lines.extend(self.skills.iter().cloned());
    lines.extend(self.locations.iter().cloned());
    lines
  }
}

impl Searchable for RuneInfo {
  fn names(&self) -> Vec<String> {
    vec![self.name.clone()]
  }

  fn details(&self) -> Vec<String> {
    let mut lines: Vec<String> = self.kind.iter().cloned().collect();
    for effect in &self.slots {
      lines.extend(effect.lines.iter().cloned());
    }
    lines
  }
}

impl Searchable for BaseInfo {
  fn names(&self) -> Vec<String> {
    vec![self.name.clone()]
  }

  fn details(&self) -> Vec<String> {
    let mut words: Vec<String> = self.kind.iter().cloned().collect();
    words.extend(self.subtype.clone());
    words.extend(self.tags.iter().map(|tag| tag.replace('_', " ")));
    let mut lines = vec![words.join(" ")];
    lines.extend(self.implicits.iter().cloned());
    lines
  }
}

impl Searchable for AffixInfo {
  fn names(&self) -> Vec<String> {
    vec![self.name.clone()]
  }

  fn details(&self) -> Vec<String> {
    let mut lines = self.lines.clone();
    lines.extend(self.group.clone());
    lines.push(self.tags.join(" "));
    lines.push(self.source.clone());
    lines.extend(self.kind.clone());
    lines
  }
}

impl Searchable for Price {
  fn names(&self) -> Vec<String> {
    vec![self.name.clone()]
  }

  fn details(&self) -> Vec<String> {
    self.base.iter().cloned().collect()
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  struct Thing {
    name: &'static str,
    details: &'static [&'static str],
  }

  impl Searchable for Thing {
    fn names(&self) -> Vec<String> {
      vec![self.name.to_string()]
    }

    fn details(&self) -> Vec<String> {
      self.details.iter().map(ToString::to_string).collect()
    }
  }

  fn things() -> Vec<Thing> {
    vec![
      Thing {
        name: "Hinekora's Lock",
        details: &[],
      },
      Thing {
        name: "Chaos Orb",
        details: &[],
      },
      Thing {
        name: "Sable Edge",
        details: &["Covetous Blade", "+10 to Dexterity"],
      },
      Thing {
        name: "Proficiency",
        details: &["+5 to Dexterity", "3% increased Skill Speed"],
      },
    ]
  }

  fn names_found(query: &str) -> Vec<&'static str> {
    find(things(), query, 10, 2)
      .results
      .iter()
      .map(|thing| thing.name)
      .collect()
  }

  #[test]
  fn a_name_that_is_the_query_comes_first() {
    let found = find(
      vec![
        Thing {
          name: "Chaos Orb Fragment",
          details: &[],
        },
        Thing {
          name: "Chaos Orb",
          details: &[],
        },
      ],
      "chaos orb",
      5,
      2,
    );
    assert_eq!(found.results[0].name, "Chaos Orb");
    assert_eq!(found.total, 2);
  }

  #[test]
  fn words_come_in_any_order_and_apostrophes_do_not_matter() {
    assert_eq!(names_found("LOCK hinekoras"), ["Hinekora's Lock"]);
    assert_eq!(names_found("hinekora's lock"), ["Hinekora's Lock"]);
  }

  #[test]
  fn letters_may_be_missing() {
    assert_eq!(names_found("hinkora lock"), ["Hinekora's Lock"]);
    assert_eq!(names_found("chas orb"), ["Chaos Orb"]);
    assert_eq!(names_found("prof"), ["Proficiency"]);
  }

  #[test]
  fn swapped_letters_are_not_forgiven() {
    assert!(names_found("hienkora").is_empty());
  }

  #[test]
  fn letters_far_apart_do_not_make_a_word() {
    assert!(names_found("hlk").is_empty());
  }

  #[test]
  fn what_names_do_not_say_the_details_do_in_one_line() {
    assert_eq!(names_found("sable blade"), ["Sable Edge"]);
    assert_eq!(names_found("to dexterity"), ["Sable Edge", "Proficiency"]);
    assert!(names_found("blade dexterity").is_empty());
  }

  #[test]
  fn a_better_name_comes_before_a_detail() {
    let found = find(
      vec![
        Thing {
          name: "Rune",
          details: &["spirit"],
        },
        Thing {
          name: "Spirit Bond",
          details: &[],
        },
      ],
      "spirit",
      5,
      2,
    );
    assert_eq!(found.results[0].name, "Spirit Bond");
  }

  #[test]
  fn equals_stay_in_the_order_they_came_in() {
    let found = find(
      vec![
        Thing {
          name: "Orb B",
          details: &[],
        },
        Thing {
          name: "Orb A",
          details: &[],
        },
      ],
      "orb",
      5,
      2,
    );
    assert_eq!(found.results[0].name, "Orb B");
  }

  #[test]
  fn the_limit_cuts_but_the_total_stays() {
    let found = find(things(), "to dexterity", 1, 2);
    assert_eq!(found.total, 2);
    assert_eq!(found.results.len(), 1);
  }

  #[test]
  fn nothing_asked_finds_nothing() {
    assert_eq!(find(things(), "  ", 5, 2).total, 0);
    assert_eq!(find(things(), "!!", 5, 2).total, 0);
  }

  #[test]
  fn the_game_data_is_searched_by_the_same_rules() {
    let area = AreaInfo {
      id: "G1_1".to_string(),
      name: "Clearfell".to_string(),
      act: Some(1),
      level: Some(1),
      is_map: false,
      is_hideout: false,
    };
    let found = find(vec![area], "act 1", 5, 2);
    assert_eq!(found.total, 1);
  }
}
