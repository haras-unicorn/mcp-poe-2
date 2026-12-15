//! What an AI asks of each tool. The doc comments here are what it sees as the
//! tool's instructions, so they are written to it.

use schemars::JsonSchema;
use serde::Deserialize;

use crate::model::{Change, Constraint};
use crate::optimize::Kind;

/// What to show of a build besides its overview
#[derive(
  Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Section {
  /// Only the overview, which has the class, the skill groups and a line for
  /// each item
  #[default]
  Overview,
  /// Every slot, empty ones too, with the full text of the item in it
  Items,
  /// The passive nodes that are taken, with what they give
  Passives,
  /// The options of the configuration that are set, which is what the numbers
  /// assume about the fight
  Config,
  /// The damage of one skill, and with a `stat`, how Path of Building worked
  /// that stat out. Without a `skill` it is the main skill, with the Full
  /// DPS of every skill that counts towards it.
  Dps,
}

/// A build to look at
#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct InspectRequest {
  /// Where the build is: `file:///path/to/build.txt` for a file that holds a
  /// Path of Building code, or the `https://` link of a page that holds one and
  /// nothing else, like pobb.in with `/raw` added at the end of the link
  pub build: String,

  /// What to show besides the overview. Leave empty for the overview alone.
  #[serde(default)]
  pub section: Section,

  /// Which page of the section to read, counting from 1. Leave empty for the
  /// first.
  #[serde(default)]
  pub page: Option<usize>,

  /// For the section `dps` only: the skill to read, as the number of its skill
  /// group, or the name of a gem in it. Leave empty for the main skill.
  #[serde(default)]
  pub skill: Option<String>,

  /// For the section `dps` only: a stat to show the working of, as Path of
  /// Building names it, for example `TotalDPS` or `Speed`. The lines come in
  /// pages. Leave empty to see the usual damage stats and no lines.
  #[serde(default)]
  pub stat: Option<String>,
}

/// A build to calculate
#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct CalcRequest {
  /// Where the build is, as a `file://` or `https://` URL, see `inspect`
  pub build: String,

  /// Names of the stats to return, as Path of Building calls them, for
  /// example `Life` or `FireResist`. Leave empty for the usual headline stats.
  #[serde(default)]
  pub stats: Vec<String>,

  /// Return every stat PoB calculated, which is several hundred. Use it only
  /// when looking for something specific, and prefer naming the stats.
  #[serde(default)]
  pub all: bool,
}

/// Two builds to compare
#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct CompareRequest {
  /// Where the build is as it is, as a `file://` or `https://` URL
  pub before: String,
  /// Where the build with the change is, as a `file://` or `https://` URL
  pub after: String,

  /// Which page of the changes to read, counting from 1. Leave empty for the
  /// first.
  #[serde(default)]
  pub page: Option<usize>,
}

/// Changes to make to a build
#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct ModifyRequest {
  /// Where the build is, as a `file://` or `https://` URL. It may be a build
  /// that has problems, so as to fix it.
  pub build: String,

  /// The changes to make, in order. Name things as `inspect` shows them. If
  /// one cannot be made, none are and nothing is written.
  pub changes: Vec<Change>,

  /// Where to write the changed build, as a `file://` URL. Leave empty to
  /// replace the build itself, which has to be a file then. Give it to keep
  /// the original, for example to `compare` the two.
  #[serde(default)]
  pub out: Option<String>,
}

/// A build to start
#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct NewBuildRequest {
  /// Where to write the new build, as a `file://` URL. Nothing may be there
  /// yet: a new build never replaces a file.
  pub out: String,

  /// The character class, as `lookup` with the kind `ascendancy` shows it, for
  /// example `Witch`
  pub class: String,

  /// The ascendancy of the class. Leave empty to choose none yet.
  #[serde(default)]
  pub ascendancy: Option<String>,

  /// The character level. Leave empty for the level that Path of Building
  /// starts a build at, which the answer shows.
  #[serde(default)]
  pub level: Option<u32>,
}

/// Which nodes a report shows
#[derive(
  Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Show {
  /// The nodes the build does not take, by how much they would add
  #[default]
  Add,
  /// The nodes the build takes, by how much dropping them would cost
  Drop,
  /// Both, by how much they matter
  Both,
}

/// A report on the passive nodes
#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct ReportRequest {
  /// Where the build is, as a `file://` or `https://` URL
  pub build: String,

  /// The stat to score the nodes by, as Path of Building calls it, for example
  /// `CombinedDPS`, `Life` or `TotalEHP`
  pub stat: String,

  /// Which nodes to show. Leave empty for the ones the build could take.
  #[serde(default)]
  pub show: Show,

  /// How many passive points away a node may be and still be scored. Leave
  /// empty for the usual, because every node scored is a calculation.
  #[serde(default)]
  pub reach: Option<u32>,

  /// Which page of the nodes to read, counting from 1. Leave empty for the
  /// first.
  #[serde(default)]
  pub page: Option<usize>,
}

/// What a lookup searches
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LookupKind {
  /// Skill and support gems, by name or tag, for example `lightning`
  Gem,
  /// Passive tree nodes, by name or by what they give
  Node,
  /// Unique items, by name or by what is on them
  Unique,
  /// The permanent bonuses the campaign gives, by area, by the quest or boss
  /// that gives them, or by the bonus, for example `spirit` or `act 2`
  Quest,
  /// Areas of the game with their act and level, by name
  Area,
  /// The options of the configuration, which is what the numbers assume about
  /// the fight and the character, for example `boss` or `charges`. The name
  /// it finds is what `modify` sets.
  Config,
  /// The ascendancies of each class, by name, class, or what their nodes give
  Ascendancy,
  /// Minions, spectres and companions, by name, kind of monster or skill. The
  /// name it finds is what `modify` gives a Summon Spectre or Tamed Companion
  /// gem.
  Minion,
  /// Runes, soul cores and the other things that go into item sockets, by
  /// name or by what they give. The name it finds is what `modify` puts in a
  /// socket.
  Rune,
  /// The kinds of item that items are made from, by name, kind or tag, for
  /// example `evasion helmet`. The name it finds is the base line of an item's
  /// text.
  Base,
  /// The mods that items can get, with their tiers, by what they give, for
  /// example `to maximum life`. The lines it finds are what an item's text
  /// carries, and `spawn_on` says which bases' tags let it come up.
  Affix,
}

/// A search of the game data
#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct LookupRequest {
  /// What to search
  pub kind: LookupKind,

  /// The text to look for, in any letter case. Words may come in any order and
  /// may have letters missing, like `proficienc` or `atziri splendor`. Names
  /// match best, but the text of a node or an item is searched too, so
  /// `to dexterity` works.
  pub query: String,

  /// For nodes only: the passive tree version to search, for example `1_0`.
  /// Leave empty for the latest. The versions are in the instructions.
  #[serde(default)]
  pub tree_version: Option<String>,

  /// The most results to return. Leave empty for the usual amount.
  #[serde(default)]
  pub limit: Option<usize>,
}

/// An item to price
#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct PriceRequest {
  /// The item's name, in any letter case, or part of it. Words may come in any
  /// order and may have letters missing, for example `lock hinkora`.
  pub query: String,

  /// The poe.ninja categories to search, for example `Currency`, `Fragments`,
  /// `Essences` or `Runes`. Leave empty to search the usual ones, which asks
  /// poe.ninja about each, so name the category when it is known.
  #[serde(default)]
  pub categories: Vec<String>,

  /// The league, by the name poe.ninja shows. Leave empty for the current one.
  #[serde(default)]
  pub league: Option<String>,

  /// The most results to return. Leave empty for the usual amount.
  #[serde(default)]
  pub limit: Option<usize>,
}

/// A build to price
#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct CostRequest {
  /// Where the build is, as a `file://` or `https://` URL
  pub build: String,

  /// The league, by the name poe.ninja shows. Leave empty for the current one.
  #[serde(default)]
  pub league: Option<String>,
}

/// A search for a better build. It changes nothing and writes nothing: the
/// answer is a list of changes for `modify`.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct OptimizeRequest {
  /// Where the build is, as a `file://` or `https://` URL
  pub build: String,

  /// The stat to make as high as it can be, as Path of Building calls it, for
  /// example `FullDPS`, `CombinedDPS` or `TotalEHP`. `calc` shows the names.
  pub maximize: String,

  /// What has to hold for the build the whole time, for example
  /// `{"stat": "FireResist", "at_least": 75}`. The build has to hold them
  /// before the search starts: one that breaks a limit is an error, and not
  /// something to fix on the way. Leave empty to maximize with no limits.
  #[serde(default)]
  pub constraints: Vec<Constraint>,

  /// What the search may change: `passives` (which nodes are taken, with the
  /// same number of points), `support_gems` (which supports are in the main
  /// skill group) and `uniques` (which unique items are in the slots). Leave
  /// empty for `passives` and `support_gems`. It never changes the
  /// configuration, the level, the class or the main skill, and it does not
  /// search rare items.
  #[serde(default)]
  pub change: Vec<Kind>,

  /// For `uniques`: the slots to look at, for example `Helmet`. Leave empty
  /// for every slot that is in use.
  #[serde(default)]
  pub slots: Vec<String>,

  /// For `uniques`: the most a unique may cost, in divine orbs, by the prices
  /// of poe.ninja. A unique with no price is left out. Leave empty for no
  /// limit, which suggests items that few can afford.
  #[serde(default)]
  pub max_price_divine: Option<f64>,

  /// The league that prices are for. Leave empty for the current one.
  #[serde(default)]
  pub league: Option<String>,

  /// The most calculations to make. It can only be lower than what the server
  /// allows. Leave empty for what the server allows.
  #[serde(default)]
  pub evaluations: Option<u32>,

  /// The most seconds to search. It can only be lower than what the server
  /// allows. Leave empty for what the server allows.
  #[serde(default)]
  pub seconds: Option<u64>,

  /// Which page of the steps to read, counting from 1. Leave empty for the
  /// first.
  #[serde(default)]
  pub page: Option<usize>,
}
