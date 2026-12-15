//! What each tool answers.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::console::Message;
use crate::model::{
  AffixInfo, AreaInfo, AscendancyInfo, BaseInfo, BuildSummary, Change,
  ConfigOption, ConfigValue, Constraint, Found, GemInfo, ItemSlot, MinionInfo,
  NodeInfo, PowerNode, Price, QuestReward, RuneInfo, SkillDps, TakenNode,
  UniqueInfo, Versions,
};
use crate::optimize::{Step, Stopped};
use crate::pages::Page;
use crate::stats::{StatChange, Stats};

/// A line that Path of Building printed while it worked, which is often a
/// complaint about the build
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct EngineMessage {
  /// The line
  pub text: String,
  /// How many times it was printed
  pub count: usize,
}

/// A build, looked at
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Inspection {
  /// The build, if Path of Building could load it
  pub summary: Option<BuildSummary>,
  /// Why the build could not be loaded, which is empty when it could. The
  /// build can be changed with `modify` all the same, unless the problem is
  /// that there is no build to read.
  pub problems: Vec<String>,
  /// Things to tell the user even though the build loaded
  pub warnings: Vec<String>,
  /// What Path of Building printed while it loaded the build
  pub engine_messages: Vec<EngineMessage>,
  /// The slots, when they were asked for
  #[serde(skip_serializing_if = "Option::is_none")]
  pub items: Option<Page<ItemSlot>>,
  /// The nodes that are taken, when they were asked for
  #[serde(skip_serializing_if = "Option::is_none")]
  pub passives: Option<Page<TakenNode>>,
  /// The options that are set, when they were asked for
  #[serde(skip_serializing_if = "Option::is_none")]
  pub config: Option<Page<ConfigValue>>,
  /// What one skill does, when it was asked for
  #[serde(skip_serializing_if = "Option::is_none")]
  pub dps: Option<Dps>,
  /// Which Path of Building, and so which game patch, looked at it
  pub versions: Versions,
}

/// What a skill does, and how Path of Building worked a stat out
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Dps {
  /// The number of the skill group that the numbers are about, from 1
  pub group: u32,
  /// The skill that the numbers are about
  pub skill: Option<String>,
  /// Each skill that counts towards Full DPS, the biggest first. Empty when no
  /// skill group counts, which `modify` can change with `set_group`.
  pub skills: Vec<SkillDps>,
  /// The damage stats of the skill, and of its minion as `Minion.<stat>`
  pub stats: Stats,
  /// How the stat that was asked for was worked out, line by line, when one
  /// was asked for
  #[serde(skip_serializing_if = "Option::is_none")]
  pub breakdown: Option<Page<String>>,
}

/// What Path of Building calculated for a build
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Calculation {
  /// The build the numbers are about
  pub summary: BuildSummary,
  /// The stats asked for, by name
  pub stats: Stats,
  /// Things to tell the user so the numbers are not trusted too far
  pub warnings: Vec<String>,
  /// Which Path of Building, and so which game patch, calculated this
  pub versions: Versions,
}

/// How two builds differ in what Path of Building calculates
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Comparison {
  /// The build as it is
  pub before: BuildSummary,
  /// The build with the change
  pub after: BuildSummary,
  /// The stats that differ, the biggest relative changes first
  pub changes: Page<StatChange>,
  /// Things to tell the user so the numbers are not trusted too far
  pub warnings: Vec<String>,
  /// Which Path of Building, and so which game patch, calculated this
  pub versions: Versions,
}

/// What changing a build did
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Modification {
  /// What each change did, in order
  pub made: Vec<String>,
  /// Where the changed build was written
  pub written_to: String,
  /// The build as it was
  pub before: BuildSummary,
  /// The build as it is now
  pub after: BuildSummary,
  /// The stats that differ, the biggest relative changes first. Only the first
  /// page.
  pub changes: Page<StatChange>,
  /// Says how to read the rest of `changes`, when there is more
  #[serde(skip_serializing_if = "Option::is_none")]
  pub note: Option<String>,
  /// What Path of Building printed while it loaded the build, which is often
  /// a complaint about it
  pub engine_messages: Vec<EngineMessage>,
  /// Things to tell the user so the numbers are not trusted too far
  pub warnings: Vec<String>,
  /// Which Path of Building, and so which game patch, calculated this
  pub versions: Versions,
}

/// A build that was started
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct NewBuild {
  /// What each choice did, in order
  pub made: Vec<String>,
  /// Where the new build was written
  pub written_to: String,
  /// The build as it is: no gems, no items and the passive tree of the class
  pub summary: BuildSummary,
  /// Things to tell the user, including what Path of Building warns about
  pub warnings: Vec<String>,
  /// Which Path of Building, and so which game patch, made it
  pub versions: Versions,
}

/// What each passive node would do to one stat
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PowerAnswer {
  /// The stat the nodes are scored by
  pub stat: String,
  /// What the stat is now
  pub base: f64,
  /// How many passive points away nodes were scored
  pub reach: u32,
  /// The nodes, the most that matter first
  pub nodes: Page<PowerNode>,
  /// Things to tell the user so the numbers are not trusted too far
  pub warnings: Vec<String>,
  /// Which Path of Building, and so which game patch, calculated this
  pub versions: Versions,
}

/// What a constraint was before the search and is after it
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Standing {
  /// The limit
  pub constraint: Constraint,
  /// What the stat was
  pub before: f64,
  /// What the stat is after all the changes. The limit holds.
  pub after: f64,
}

/// Where the prices that limited the search come from
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PriceNote {
  /// The league
  pub league: String,
  /// Who has the prices
  pub source: String,
  /// When they were fetched, as the oldest of the lists says
  pub fetched_at: Option<String>,
  /// The most a unique could cost, in divine orbs
  pub max_divine: f64,
}

/// The best changes found for a build
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct OptimizeAnswer {
  /// The stat that was made as high as it could be
  pub maximize: String,
  /// What it was
  pub before: f64,
  /// What it is after all the changes
  pub after: f64,
  /// How each limit stands. All of them hold after the changes.
  pub constraints: Vec<Standing>,
  /// All the changes, which `modify` takes as they are. Nothing was written.
  pub changes: Vec<Change>,
  /// The moves that make the changes, in the order they were made, each with
  /// what it did and what the numbers were after it
  pub steps: Page<Step>,
  /// Why the search ended: nothing better was found, or a limit was reached
  pub stopped: Stopped,
  /// How many calculations it made
  pub evaluations: u32,
  /// Where the prices come from, when the search was limited by them
  pub prices: Option<PriceNote>,
  /// Things to tell the user so the numbers are not trusted too far
  pub warnings: Vec<String>,
  /// Which Path of Building, and so which game patch, calculated this
  pub versions: Versions,
}

/// What a search of the game data found. Only the searched kind is there.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct LookupResponse {
  /// The gems found
  #[serde(skip_serializing_if = "Option::is_none")]
  pub gems: Option<Found<GemInfo>>,
  /// The nodes found
  #[serde(skip_serializing_if = "Option::is_none")]
  pub nodes: Option<Found<NodeInfo>>,
  /// The uniques found
  #[serde(skip_serializing_if = "Option::is_none")]
  pub uniques: Option<Found<UniqueInfo>>,
  /// The campaign bonuses found
  #[serde(skip_serializing_if = "Option::is_none")]
  pub quests: Option<Found<QuestReward>>,
  /// The areas found
  #[serde(skip_serializing_if = "Option::is_none")]
  pub areas: Option<Found<AreaInfo>>,
  /// The configuration options found
  #[serde(skip_serializing_if = "Option::is_none")]
  pub config: Option<Found<ConfigOption>>,
  /// The ascendancies found
  #[serde(skip_serializing_if = "Option::is_none")]
  pub ascendancies: Option<Found<AscendancyInfo>>,
  /// The minions found
  #[serde(skip_serializing_if = "Option::is_none")]
  pub minions: Option<Found<MinionInfo>>,
  /// The runes and soul cores found
  #[serde(skip_serializing_if = "Option::is_none")]
  pub runes: Option<Found<RuneInfo>>,
  /// The bases found
  #[serde(skip_serializing_if = "Option::is_none")]
  pub bases: Option<Found<BaseInfo>>,
  /// The mods found
  #[serde(skip_serializing_if = "Option::is_none")]
  pub affixes: Option<Found<AffixInfo>>,
  /// The passive tree version the nodes are from, when nodes were searched
  #[serde(skip_serializing_if = "Option::is_none")]
  pub tree_version: Option<String>,
  /// Which Path of Building, and so which game patch, the data is from
  pub versions: Versions,
}

/// What the market asks for the items that were searched for
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PriceAnswer {
  /// The league the prices are for
  pub league: String,
  /// Where the prices come from
  pub source: String,
  /// When the oldest of the prices was fetched, which is not when the trades
  /// happened: poe.ninja sums up the last trades
  pub fetched_at: String,
  /// The categories that were searched
  pub categories: Vec<String>,
  /// The prices found, the best matches first
  pub prices: Found<Price>,
  /// Things to tell the user so the prices are not trusted too far
  pub warnings: Vec<String>,
}

/// One thing a build uses, and what it costs
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CostLine {
  /// Where the build uses it, for example `Helmet`, `Helmet socket 1` or
  /// `skill group 2`
  pub used_in: String,
  /// What it is called
  pub name: String,
  /// The price, when poe.ninja has one
  pub price: Option<Price>,
  /// Why there is no price
  pub note: Option<String>,
}

/// What the priced things cost together, in each currency
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Total {
  /// In divine orbs
  pub divine: f64,
  /// In chaos orbs
  pub chaos: f64,
  /// In exalted orbs
  pub exalted: f64,
}

/// What the things a build uses cost on the market
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CostAnswer {
  /// The league the prices are for
  pub league: String,
  /// Where the prices come from
  pub source: String,
  /// When the oldest of the prices was fetched, if any were
  pub fetched_at: Option<String>,
  /// Each unique item, rune and soul core of the build, and the gems that
  /// have a price, with what they cost
  pub lines: Vec<CostLine>,
  /// The prices of the lines that have one, added up
  pub total: Total,
  /// How many lines have no price, which the total leaves out
  pub unpriced: usize,
  /// Things to tell the user so the prices are not trusted too far
  pub warnings: Vec<String>,
}

impl From<Message> for EngineMessage {
  fn from(message: Message) -> Self {
    Self {
      text: message.text,
      count: message.count,
    }
  }
}
