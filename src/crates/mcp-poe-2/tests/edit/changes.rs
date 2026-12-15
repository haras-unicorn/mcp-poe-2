//! Builders for the changes that the tests make.

use mcp_poe_2::model::Change;

/// What a test sets on a gem, which is nothing unless it says so
#[derive(Default)]
pub struct Gem<'a> {
  pub level: Option<u32>,
  pub minion: Option<&'a str>,
  pub minion_skill: Option<&'a str>,
  pub stat_set: Option<&'a str>,
  pub stages: Option<u32>,
  pub mines: Option<u32>,
}

pub fn set_gem(group: u32, gem: &str, options: Gem) -> Change {
  Change::SetGem {
    group,
    gem: gem.to_string(),
    level: options.level,
    quality: None,
    enabled: None,
    minion: options.minion.map(str::to_string),
    minion_skill: options.minion_skill.map(str::to_string),
    stat_set: options.stat_set.map(str::to_string),
    stages: options.stages,
    mines: options.mines,
  }
}

pub fn put(slot: &str, unique: &str) -> Change {
  Change::SetItem {
    slot: slot.to_string(),
    text: None,
    unique: Some(unique.to_string()),
    variant: None,
  }
}

pub fn allocate(node: &str, weapon_set: Option<u32>) -> Change {
  Change::AllocateNode {
    node: node.to_string(),
    weapon_set,
    choice: None,
  }
}
