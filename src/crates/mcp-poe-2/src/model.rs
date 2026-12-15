//! What the engine knows about builds and game data, as the tools return it.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Which engine and which game data answer
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Versions {
  /// The Path of Building release, which is also the game patch the data is
  /// from
  pub pob_version: String,
  /// Every passive tree version the engine can load, oldest first
  pub tree_versions: Vec<String>,
  /// The newest passive tree version, which is the live game
  pub latest_tree_version: String,
}

/// A build in a few lines
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct BuildSummary {
  /// The character class
  pub class: String,
  /// The ascendancy, if one was chosen
  pub ascendancy: Option<String>,
  /// The character level
  pub level: u32,
  /// The passive tree version the build was made for
  pub tree_version: String,
  /// How many passive nodes are taken
  pub allocated_nodes: u32,
  /// The weapon set that is active, from 1, which decides what the numbers
  /// are about for the skill groups and passives that are in some sets only
  pub weapon_set: u32,
  /// How many passive points each weapon set holds, which are counted on
  /// their own: the first number is weapon set 1
  pub weapon_set_nodes: Vec<u32>,
  /// Every set of items, skills, configuration and passive trees the build
  /// holds. Only the one marked active is what the numbers are about.
  pub sets: Vec<BuildSet>,
  /// The skill that the numbers are about
  pub main_skill: Option<String>,
  /// The minion that the main skill summons, when it does. Its stats come
  /// with the others, named `Minion.<stat>`.
  pub minion: Option<String>,
  /// Every group of skill gems
  pub skills: Vec<SkillGroup>,
  /// The equipped items
  pub equipment: Vec<EquippedItem>,
}

/// What a build can hold several of, and has one of at a time
#[derive(
  Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum SetKind {
  /// A set of equipped items
  Item,
  /// A set of skill groups
  Skill,
  /// A set of configuration options
  Config,
  /// A passive tree, with its class and ascendancy
  Tree,
}

/// One of the sets that a build holds
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct BuildSet {
  /// Items, skills, configuration or passive trees
  pub kind: SetKind,
  /// The number of the set among its kind, from 1, which is how changes name
  /// it, or by its title
  pub index: u32,
  /// The name it was given, if any
  pub title: Option<String>,
  /// Whether this is the set that the numbers are about
  pub active: bool,
  /// For a passive tree, the version of the tree
  pub tree_version: Option<String>,
}

/// Skill gems that are socketed together
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SkillGroup {
  /// The number of the group, from 1, which is how changes name it
  pub index: u32,
  /// The name the group was given, if any
  pub label: Option<String>,
  /// Whether the numbers are about this group
  pub is_main: bool,
  /// Whether the group is turned on
  pub enabled: bool,
  /// Whether the group counts towards the full damage of the build
  pub include_in_full_dps: bool,
  /// Which of the skills the group gives is the main one, from 1
  pub main_skill: Option<u32>,
  /// The weapon sets the group is in, from 1
  pub weapon_sets: Vec<u32>,
  /// The gems in the group
  pub gems: Vec<GemSlot>,
}

/// What one skill does to the damage of a build, as Path of Building adds up
/// the Full DPS
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SkillDps {
  /// The skill's name
  pub name: String,
  /// The damage per second of one of it
  pub dps: f64,
  /// How many of it count, for example the minions or the totems out at once
  pub count: f64,
}

/// What Path of Building works out for one skill, as the engine hands it over
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct DpsRead {
  /// The number of the skill group that the numbers are about, from 1
  pub group: u32,
  /// The skill that the numbers are about
  pub skill: Option<String>,
  /// Each skill that counts towards Full DPS, the biggest first. Empty when no
  /// skill group counts.
  pub skills: Vec<SkillDps>,
  /// Every stat that was calculated, which the tool picks from
  pub stats: crate::stats::Stats,
  /// The lines that show how a stat was worked out, when one was asked for.
  /// Empty when Path of Building has none for it.
  pub breakdown: Option<Vec<String>>,
}

/// A gem in a skill group
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct GemSlot {
  /// The gem's name
  pub name: String,
  /// The gem's level
  pub level: Option<u32>,
  /// The gem's quality
  pub quality: Option<u32>,
  /// Whether the gem is turned on
  pub enabled: bool,
  /// The minion the gem summons, when it summons one
  pub minion: Option<String>,
  /// The skills the minion can use, in the order `minion_skill` counts. Only
  /// for a gem that is turned on.
  pub minion_skills: Vec<String>,
  /// Which of the minion's skills it uses, from 1
  pub minion_skill: Option<u32>,
  /// The sets of stats of the skill, when it has several, which the numbers
  /// are about one at a time, for example the hit and its explosion
  pub stat_sets: Vec<String>,
  /// Which set of stats the skill uses, from 1
  pub stat_set: Option<u32>,
  /// The stages the skill is set to, when it was set
  pub stages: Option<u32>,
  /// The mines out at once, when it was set
  pub mines: Option<u32>,
}

/// An item in an equipment slot
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct EquippedItem {
  /// The slot, for example `Helmet`
  pub slot: String,
  /// The item's name
  pub name: String,
  /// The kind of item it is made from
  pub base: Option<String>,
  /// Normal, magic, rare or unique
  pub rarity: Option<String>,
}

/// A place for an item, and what is in it
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ItemSlot {
  /// The slot, for example `Helmet`, which is how changes name it
  pub slot: String,
  /// The item's name, or nothing when the slot is empty
  pub name: Option<String>,
  /// The kind of item it is made from
  pub base: Option<String>,
  /// Normal, magic, rare or unique
  pub rarity: Option<String>,
  /// How many sockets the item has, for runes and soul cores. The slots for
  /// runes on the character, which a build that has Runic Meridians shows
  /// last (`Helmet Rune #1` and so on), hold one rune and no item.
  pub sockets: Option<u32>,
  /// What is in each socket, in order, `None` for an empty one
  pub runes: Vec<String>,
  /// The item as text, the way the game copies it and PoB reads it, mods
  /// included
  pub text: Option<String>,
  /// For a flask or charm slot: whether it is switched on. One that is off
  /// does nothing. `modify` switches it with `set_slot_active`.
  #[serde(default)]
  pub active: Option<bool>,
}

/// A passive node that is taken
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct TakenNode {
  /// The node's id in the tree, which is how changes name a node when its
  /// name is shared with others
  pub id: u32,
  /// The node's name
  pub name: String,
  /// Normal, notable, keystone and so on
  pub kind: Option<String>,
  /// The ascendancy the node belongs to, if it is not on the main tree
  pub ascendancy: Option<String>,
  /// The weapon set the node is taken for, when it is taken for one only
  pub weapon_set: Option<u32>,
  /// What the node can be set to, when it has a choice, such as an
  /// attribute. `modify` sets it with `set_node_choice`.
  #[serde(default)]
  pub choices: Vec<String>,
  /// What the node gives
  pub stats: Vec<String>,
}

/// An option of the build's configuration that has a value
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ConfigValue {
  /// The option's name, which is how changes name it
  pub name: String,
  /// What it is set to: a switch, a number or a choice
  pub value: serde_json::Value,
}

/// A change to a build. Everything is named the way `inspect` shows it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "change", rename_all = "snake_case")]
pub enum Change {
  /// Take a passive node, and the nodes it takes to reach it
  AllocateNode {
    /// The node's name, or its id when other nodes share the name
    node: String,
    /// Take it for one weapon set only, from 1. Leave out to take it for all.
    /// Path of Building takes keystones, sockets and ascendancy nodes for all
    /// weapon sets whatever is asked, and the answer says what it did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    weapon_set: Option<u32>,
    /// What to set the node to, for a node with a choice such as an
    /// attribute: one of its `choices`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    choice: Option<String>,
  },
  /// Set a node that is taken to one of its choices, such as an attribute
  SetNodeChoice {
    /// The node's name, or its id when other nodes share the name
    node: String,
    /// One of the node's `choices`
    choice: String,
  },
  /// Move the passive tree to another version of the tree, which Path of
  /// Building does by taking what still connects. The default is the latest.
  SetTreeVersion {
    /// The version, as the instructions list them
    #[serde(default, skip_serializing_if = "Option::is_none")]
    version: Option<String>,
    /// Move every passive tree of the build and not only the active one
    #[serde(default, skip_serializing_if = "Option::is_none")]
    all: Option<bool>,
  },
  /// Make a set the one that the numbers are about
  SwitchSet {
    /// What kind of set
    kind: SetKind,
    /// Its number from 1, or its title
    set: String,
  },
  /// Add a set, empty or a copy of another. A passive tree is always a copy,
  /// of the active one when none is named.
  AddSet {
    /// What kind of set
    kind: SetKind,
    /// A title for it
    #[serde(default, skip_serializing_if = "Option::is_none")]
    title: Option<String>,
    /// The number or title of the set to copy
    #[serde(default, skip_serializing_if = "Option::is_none")]
    copy_of: Option<String>,
  },
  /// Give a set a title
  RenameSet {
    /// What kind of set
    kind: SetKind,
    /// Its number from 1, or its title
    set: String,
    /// The new title
    title: String,
  },
  /// Remove a set. A build keeps at least one of each kind.
  RemoveSet {
    /// What kind of set
    kind: SetKind,
    /// Its number from 1, or its title
    set: String,
  },
  /// Drop a passive node, and the nodes that only it connects
  DeallocateNode {
    /// The node's name, or its id when other nodes share the name
    node: String,
  },
  /// Choose the class. This leaves the character with no ascendancy, and
  /// drops the passives that no longer connect.
  SetClass {
    /// The class's name
    name: String,
  },
  /// Choose the ascendancy
  SetAscendancy {
    /// The ascendancy's name
    name: String,
  },
  /// Set the character level
  SetLevel {
    /// The level, from 1 to 100
    level: u32,
  },
  /// Put a gem in a skill group, or change the one that is there
  SetGem {
    /// The number of the skill group, from 1
    group: u32,
    /// The gem's name
    gem: String,
    /// The level. Leave out for the highest it reaches, or what it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    level: Option<u32>,
    /// The quality. Leave out to keep it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    quality: Option<u32>,
    /// Whether the gem is turned on. Leave out to keep it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    enabled: Option<bool>,
    /// The minion to summon, by name or id, as `lookup` of kind `minion` finds
    /// it. Summon Spectre and Tamed Companion take any spectre or companion,
    /// and a gem that makes one of a few minions (Ancestral Spirits) takes one
    /// of those.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    minion: Option<String>,
    /// Which skill of the gem's minion it uses, by name or by number from 1,
    /// as `inspect` lists them
    #[serde(default, skip_serializing_if = "Option::is_none")]
    minion_skill: Option<String>,
    /// For a skill with sets of stats: which one the numbers are about, by
    /// name or number from 1, as `inspect` lists them
    #[serde(default, skip_serializing_if = "Option::is_none")]
    stat_set: Option<String>,
    /// For a skill that builds up stages: how many
    #[serde(default, skip_serializing_if = "Option::is_none")]
    stages: Option<u32>,
    /// For a skill that lays mines: how many are out at once
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mines: Option<u32>,
  },
  /// Take a gem out of a skill group
  RemoveGem {
    /// The number of the skill group, from 1
    group: u32,
    /// The gem's name
    gem: String,
  },
  /// Add a new skill group at the end
  AddGroup {
    /// A name for the group
    #[serde(default, skip_serializing_if = "Option::is_none")]
    label: Option<String>,
    /// The gems to put in it, by name
    #[serde(default)]
    gems: Vec<String>,
  },
  /// Change a skill group itself, and not its gems. Leave out what is to stay
  /// as it is.
  SetGroup {
    /// The number of the skill group, from 1
    group: u32,
    /// A name for the group
    #[serde(default, skip_serializing_if = "Option::is_none")]
    label: Option<String>,
    /// Whether the group is turned on
    #[serde(default, skip_serializing_if = "Option::is_none")]
    enabled: Option<bool>,
    /// Whether the group counts towards the full damage of the build
    #[serde(default, skip_serializing_if = "Option::is_none")]
    include_in_full_dps: Option<bool>,
    /// Which of the skills the group gives is its main one, from 1, for a
    /// group that gives several
    #[serde(default, skip_serializing_if = "Option::is_none")]
    main_skill: Option<u32>,
    /// The weapon sets the group is in, from 1. At least one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    weapon_sets: Option<Vec<u32>>,
  },
  /// Remove a skill group, with its gems
  RemoveGroup {
    /// The number of the skill group, from 1
    group: u32,
  },
  /// Make a skill group the one the numbers are about
  SetMainGroup {
    /// The number of the skill group, from 1
    group: u32,
  },
  /// Put an item in a slot. Give the item as `text`, or the name of a
  /// `unique`.
  SetItem {
    /// The slot, for example `Helmet`
    slot: String,
    /// The item as text, the way the game copies it
    #[serde(default, skip_serializing_if = "Option::is_none")]
    text: Option<String>,
    /// The name of a unique item, as `lookup` finds it
    #[serde(default, skip_serializing_if = "Option::is_none")]
    unique: Option<String>,
    /// For a unique that has variants, which one: its number from 1, or its
    /// name, as the lines that start with `Variant:` in its text give them.
    /// Path of Building takes the first when none is given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    variant: Option<String>,
  },
  /// Switch a flask or charm on or off. A flask or charm that was just put in
  /// a slot is off, and does nothing until it is on.
  SetSlotActive {
    /// The slot, for example `Flask 1` or `Charm 1`
    slot: String,
    /// On or off
    active: bool,
  },
  /// Make a weapon set the active one, the way the game swaps weapons
  SetWeaponSet {
    /// The weapon set, from 1
    set: u32,
  },
  /// Take the item out of a slot
  ClearSlot {
    /// The slot, for example `Helmet`
    slot: String,
  },
  /// Put runes or soul cores in the sockets of the item in a slot, which has
  /// to be filled. The item keeps everything else. A slot for a rune on the
  /// character (`Helmet Rune #1`, which `inspect` shows for a build that has
  /// Runic Meridians) takes one rune and no item.
  SetRunes {
    /// The slot, for example `Helmet`
    slot: String,
    /// What goes in each socket, in order, by the names `lookup` of kind
    /// `rune` finds. `None` leaves a socket empty. More than the item has
    /// sockets for is an error, unless its kind of item can have that many.
    runes: Vec<String>,
  },
  /// Set an option of the configuration, which is what the numbers assume
  /// about the fight, such as the enemy
  SetConfig {
    /// The option's name, as `inspect` shows it
    name: String,
    /// A switch, a number or a choice
    value: serde_json::Value,
  },
}

/// A passive node and what it does to one stat
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PowerNode {
  /// The node's id in the tree
  pub id: u32,
  /// The node's name
  pub name: String,
  /// Normal, notable, keystone and so on
  pub kind: Option<String>,
  /// The ascendancy the node belongs to, if it is not on the main tree
  pub ascendancy: Option<String>,
  /// Whether the build takes the node. If it does, `change` is what dropping
  /// it would do. If not, it is what taking it would do.
  pub taken: bool,
  /// How many passive points it takes to get the node, which is 0 for a node
  /// that is taken
  pub points: Option<u32>,
  /// How much the stat would change
  pub change: f64,
  /// How much the stat would change for each passive point it takes, which
  /// is how to compare nodes that are different distances away. Missing for
  /// a node that is taken.
  #[serde(default)]
  pub per_point: Option<f64>,
  /// What the node gives
  pub stats: Vec<String>,
}

/// What every node would do to one stat, as the engine calculated it
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PowerReport {
  /// What the stat is now
  pub base: f64,
  /// The nodes, which are in no useful order yet
  pub nodes: Vec<PowerNode>,
}

/// A limit on a stat, which a result of `optimize` has to hold
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Constraint {
  /// The stat, as Path of Building names it, for example `FireResist` or
  /// `Life`. `calc` shows the names.
  pub stat: String,
  /// The stat may not be lower than this
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub at_least: Option<f64>,
  /// The stat may not be higher than this
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub at_most: Option<f64>,
}

impl Constraint {
  /// Whether `value` is within the limits
  pub fn holds(&self, value: f64) -> bool {
    self.at_least.is_none_or(|least| value >= least)
      && self.at_most.is_none_or(|most| value <= most)
  }
}

/// One thing that a search tries, as the engine calculates it
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Move {
  /// Drop nodes and take others, with the nodes on the way
  Passives {
    /// The ids of the nodes to drop
    remove: Vec<u32>,
    /// The ids of the nodes to take
    add: Vec<u32>,
  },
  /// Put a unique item in a slot
  Unique {
    /// The slot
    slot: String,
    /// The item's name
    unique: String,
    /// Which variant, from 1, when it has them
    #[serde(skip_serializing_if = "Option::is_none")]
    variant: Option<u32>,
  },
  /// Put a gem in the place of another in a skill group
  Gem {
    /// The number of the skill group
    group: u32,
    /// The gem that is taken out
    gem: String,
    /// The gem that takes its place
    with: String,
  },
}

/// A taken passive node that can be dropped, with what the build would have
/// without it
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct DropOption {
  /// The node's id
  pub id: u32,
  /// The node's name
  pub name: String,
  /// The stats asked for, after the drop
  pub values: crate::stats::Stats,
}

/// A passive node that can be taken, with what the build would have with it
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct AddOption {
  /// The node's id
  pub id: u32,
  /// The node's name
  pub name: String,
  /// How many passive points it takes, with the nodes on the way
  pub cost: u32,
  /// The ids of the nodes it takes, itself included
  pub path: Vec<u32>,
  /// The stats asked for, after taking it
  pub values: crate::stats::Stats,
}

/// The passive nodes a search may move
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct PassiveMoves {
  /// The stats asked for, as the build has them
  pub base: crate::stats::Stats,
  /// The nodes at the end of a branch, in a stable order
  pub drops: Vec<DropOption>,
  /// The nodes that are within reach, in a stable order
  pub adds: Vec<AddOption>,
  /// How many calculations it took
  pub calculations: u32,
}

/// A unique item that a slot of the build can hold
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct UniqueMove {
  /// The item's name
  pub name: String,
  /// The slot
  pub slot: String,
  /// How many variants it has, when it has several
  pub variants: Option<u32>,
}

/// A skill or support gem found in the game data
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct GemInfo {
  /// The gem's name
  pub name: String,
  /// Whether it is a spell, an attack, a support and so on
  pub kind: Option<String>,
  /// What the gem is tagged with, for example `Lightning`
  pub tags: Vec<String>,
  /// The strength the gem asks for
  pub strength: Option<u32>,
  /// The dexterity the gem asks for
  pub dexterity: Option<u32>,
  /// The intelligence the gem asks for
  pub intelligence: Option<u32>,
  /// The highest level the gem reaches without help
  pub max_level: Option<u32>,
  /// What the gem does, in the game's words
  pub description: Option<String>,
}

/// A choice of an option of the configuration
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ConfigChoice {
  /// What to set the option to
  pub value: String,
  /// What the choice is called
  pub label: String,
}

/// An option of the configuration that `modify` can set, which is what the
/// numbers assume about the fight and the character
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ConfigOption {
  /// The option's name, which is how `modify` sets it
  pub name: String,
  /// What the option is called in Path of Building
  pub label: String,
  /// The part of the configuration it is under
  pub section: Option<String>,
  /// `toggle` takes true or false, `number` a number, `choice` one of its
  /// choices
  pub kind: String,
  /// For a choice, what it can be set to
  pub choices: Vec<ConfigChoice>,
  /// What it is set to when the build does not say
  pub default: Option<serde_json::Value>,
  /// What it does, in Path of Building's words
  pub description: Option<String>,
}

/// An ascendancy and what it gives
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct AscendancyInfo {
  /// The ascendancy's name, which is how `modify` chooses it
  pub name: String,
  /// The class it belongs to
  pub class: String,
  /// Its passive nodes, which are taken with the ascendancy points
  pub nodes: Vec<NodeInfo>,
}

/// A minion, spectre or companion found in the game data
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct MinionInfo {
  /// The id the game gives it, which tells apart the ones with one name
  pub id: String,
  /// Its name
  pub name: String,
  /// `spectre_or_companion` for a monster that the Summon Spectre and Tamed
  /// Companion gems can take, `summoned` for one that a gem makes by itself
  pub kind: String,
  /// What kind of monster it is, for example `Beast`
  pub category: Option<String>,
  /// What it is tagged with
  pub tags: Vec<String>,
  /// The skills it uses
  pub skills: Vec<String>,
  /// Where it is found, when the game says
  pub locations: Vec<String>,
  /// The spirit it costs as a spectre
  pub spectre_spirit: Option<f64>,
  /// The spirit it costs as a companion
  pub companion_spirit: Option<f64>,
  /// How its life compares to a monster of its level
  pub life_multiplier: Option<f64>,
  /// How its damage compares to a monster of its level
  pub damage_multiplier: Option<f64>,
  /// Its fire resistance, in percent
  pub fire_resist: Option<f64>,
  /// Its cold resistance, in percent
  pub cold_resist: Option<f64>,
  /// Its lightning resistance, in percent
  pub lightning_resist: Option<f64>,
  /// Its chaos resistance, in percent
  pub chaos_resist: Option<f64>,
}

/// What a rune does in one kind of item
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct RuneEffect {
  /// The kind of item, for example `body armour` or `weapon`
  pub name: String,
  /// What it gives there
  pub lines: Vec<String>,
  /// What it gives when it is bonded to the item
  pub bonded: Vec<String>,
}

/// A rune, soul core or other thing that goes into the sockets of an item
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct RuneInfo {
  /// Its name, which is how `modify` puts it in a socket
  pub name: String,
  /// `Rune`, `SoulCore`, `Idol`, `AbyssalEye` and so on
  pub kind: Option<String>,
  /// The level a character has to be to use it
  pub level_required: Option<u32>,
  /// How many of it an item or a character may have
  pub limit: Option<u32>,
  /// Whether it can also go on the character itself, which a build with
  /// Runic Meridians can do
  pub on_character: bool,
  /// What it does in each kind of item it fits
  pub slots: Vec<RuneEffect>,
}

/// A kind of item that items are made from
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct BaseInfo {
  /// The base's name, which is what an item's text gives as its base
  pub name: String,
  /// The kind of item, for example `Helmet` or `Bow`
  pub kind: Option<String>,
  /// A narrower kind, for example `Evasion`
  pub subtype: Option<String>,
  /// The tags of the base. A mod can come up on an item when it has one of the
  /// mod's `spawn_on` tags.
  pub tags: Vec<String>,
  /// The level a character has to be to use it
  pub level_required: Option<u32>,
  /// The strength it asks for
  pub strength: Option<u32>,
  /// The dexterity it asks for
  pub dexterity: Option<u32>,
  /// The intelligence it asks for
  pub intelligence: Option<u32>,
  /// What the item has by itself, in the game's words
  pub implicits: Vec<String>,
  /// Its defenses, damage and so on, as Path of Building has them, each as
  /// `group name: value`
  pub properties: Vec<String>,
  /// The most sockets the base is listed with, when it is listed
  pub socket_limit: Option<u32>,
}

/// A mod that an item can get
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct AffixInfo {
  /// The id the game gives the mod, which tells apart tiers and mods that
  /// share a name
  pub id: String,
  /// The name of the affix, for example `of Unfreezing`
  pub name: String,
  /// Where the mod comes from: `Item`, `Jewel`, `Flask`, `Charm`,
  /// `Corruption` or `Desecrated`
  pub source: String,
  /// `Prefix`, `Suffix` and so on
  pub kind: Option<String>,
  /// The mods of one group do not come together on an item
  pub group: Option<String>,
  /// The level an item has to be for the mod to come up
  pub level: Option<u32>,
  /// What it is tagged with, for example `cold`
  pub tags: Vec<String>,
  /// The tags of the bases it can come up on
  pub spawn_on: Vec<String>,
  /// What it gives, with the ranges of the values, which is the text an item
  /// carries once rolled
  pub lines: Vec<String>,
}

/// A passive tree node found in the game data
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct NodeInfo {
  /// The node's id in the tree
  pub id: u32,
  /// The node's name
  pub name: String,
  /// Normal, notable, keystone and so on
  pub kind: Option<String>,
  /// The ascendancy the node belongs to, if it is not on the main tree
  pub ascendancy: Option<String>,
  /// What the node can be set to, when it has a choice, such as an attribute
  #[serde(default)]
  pub choices: Vec<String>,
  /// What the node gives
  pub stats: Vec<String>,
}

/// A unique item found in the game data
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct UniqueInfo {
  /// The item's name
  pub name: String,
  /// The kind of item it is made from
  pub base: Option<String>,
  /// The group the item is listed in, for example `body`
  pub category: String,
  /// The rest of the item's text, mods included. Lines that start with
  /// `{variant:N}` apply only to variant N.
  pub lines: Vec<String>,
}

/// A permanent bonus that the campaign gives, as Path of Building lists it
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct QuestReward {
  /// The act the area is in
  pub act: Option<u32>,
  /// The area where the quest or boss is
  pub area: String,
  /// The level of the area
  pub area_level: Option<u32>,
  /// The quest or boss that gives the reward
  pub source: Option<String>,
  /// What it gives, when it is one fixed bonus
  pub reward: Option<String>,
  /// What it gives when the player picks one of several bonuses
  pub choices: Vec<String>,
  /// The weapon set passive points that come with it, when it gives them
  pub quest_points: Option<u32>,
}

/// An area of the game found in the game data
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct AreaInfo {
  /// The id the game gives the area
  pub id: String,
  /// The area's name
  pub name: String,
  /// The act the area is in
  pub act: Option<u32>,
  /// The level of the monsters in the area
  pub level: Option<u32>,
  /// Whether it is a map of the endgame
  pub is_map: bool,
  /// Whether it is a hideout
  pub is_hideout: bool,
}

/// What an item costs, as poe.ninja has it
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Price {
  /// The item's name
  pub name: String,
  /// The kind of item a unique is made from. The same unique is priced once
  /// for each, and for corrupted and not.
  pub base: Option<String>,
  /// The poe.ninja category it was found in, for example `Currency`
  pub category: String,
  /// The price in divine orbs
  pub divine: Option<f64>,
  /// The price in chaos orbs
  pub chaos: Option<f64>,
  /// The price in exalted orbs
  pub exalted: Option<f64>,
  /// How much of it was traded, in divine orbs, as poe.ninja counts it. A
  /// small number means the price comes from a few trades.
  pub volume: Option<f64>,
  /// How many of a unique are for sale. A small number means the price rests
  /// on a few listings.
  pub listings: Option<u64>,
  /// Whether the price is for the corrupted ones, of a unique
  pub corrupted: Option<bool>,
  /// How much the price changed over the days poe.ninja charts, in percent
  pub change_percent: Option<f64>,
}

/// One match for each thing a lookup can search, with how many matched in all
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Found<T> {
  /// How many things matched, which may be more than were returned
  pub total: usize,
  /// The best matches first
  pub results: Vec<T>,
}
