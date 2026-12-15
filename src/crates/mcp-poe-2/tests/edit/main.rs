//! Changing builds in a real Path of Building: saving, changing, scoring.
//!
//! Starting PoB takes a second, so everything is asked of one engine, in one
//! test, in order. Each module is about one kind of change.

// NOTE: cargo always builds this file as a test, and the attribute tells clippy
// that everything in it, helpers included, may unwrap and index like a test
#![cfg(test)]

mod changes;
mod damage;
mod game_data;
mod items;
mod minions;
mod passives;
mod refusals;
mod saving;
mod sets;
mod skills;
mod spark;

use mcp_poe_2::settings::Settings;

#[test]
fn builds_can_be_saved_changed_and_scored() {
  let settings = Settings::default();
  let engine = spark::boot(&settings);

  saving::saves_a_build_that_loads_the_same(&engine, &settings);
  saving::lists_what_is_in_the_build(&engine);
  passives::scores_the_nodes(&engine);
  skills::changes_the_level_and_the_gems(&engine);
  passives::takes_and_drops_nodes(&engine);
  items::puts_an_item_in_a_slot(&engine);
  refusals::refuses_what_cannot_be_done(&engine);
  game_data::lists_what_can_be_looked_up(&engine);
  skills::changes_a_skill_group(&engine);
  passives::takes_nodes_for_a_weapon_set(&engine);
  items::sockets_runes(&engine);
  minions::summons_a_minion(&engine);
  minions::chooses_among_minions(&engine);
  items::sockets_runes_in_the_character(&engine);
  damage::warns_like_pob(&engine);
  damage::reads_the_damage_of_skills(&engine);
  damage::reads_the_damage_of_a_minion(&engine);
  items::fits_items_in_their_slots(&engine);
  items::chooses_a_unique_variant(&engine);
  game_data::looks_up_bases_and_affixes(&engine);
  sets::holds_several_sets(&engine);
  skills::sets_skill_options(&engine);
  passives::chooses_for_nodes(&engine);
  passives::moves_the_tree_version(&engine);
  refusals::checks_the_configuration(&engine);
}
