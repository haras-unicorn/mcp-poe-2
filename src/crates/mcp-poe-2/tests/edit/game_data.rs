//! What the server can look up: options, ascendancies, minions, runes, bases
//! and mods.

use std::collections::HashSet;

use mcp_poe_2::engine::Engine;

pub fn lists_what_can_be_looked_up(engine: &Engine) {
  let options = engine.config_options().unwrap();
  let boss = options
    .iter()
    .find(|option| option.name == "enemyIsBoss")
    .expect("the boss option");
  assert_eq!(boss.kind, "choice");
  assert!(boss.choices.len() >= 2, "{boss:?}");
  assert!(
    options.iter().all(|option| !option.label.contains('^')),
    "color codes were left in"
  );
  assert!(options.iter().any(|option| option.kind == "toggle"));
  assert!(options.iter().any(|option| option.kind == "number"));

  let ascendancies = engine.ascendancies().unwrap();
  assert!(!ascendancies.is_empty());
  assert!(ascendancies.iter().all(|each| !each.class.is_empty()));
  // NOTE: PoB lists an ascendancy that the tree has no nodes for yet, which
  // is data and not something to hide
  let with_nodes = ascendancies
    .iter()
    .filter(|each| !each.nodes.is_empty())
    .count();
  assert!(
    with_nodes > ascendancies.len() / 2,
    "{with_nodes} have nodes"
  );

  let minions = engine.minions().unwrap();
  assert!(
    minions
      .iter()
      .any(|each| each.kind == "spectre_or_companion"),
    "no spectre"
  );
  assert!(minions.iter().all(|each| !each.name.is_empty()));

  let runes = engine.runes().unwrap();
  assert!(!runes.is_empty());
  assert!(
    runes
      .iter()
      .all(|each| !each.slots.is_empty() && !each.name.is_empty()),
    "a rune fits nothing"
  );
}

pub fn looks_up_bases_and_affixes(engine: &Engine) {
  let bases = engine.bases().unwrap();
  assert!(bases.len() > 100, "{} bases", bases.len());
  assert!(bases.iter().any(|base| {
    base.kind.as_deref() == Some("Helmet") && base.level_required.is_some()
  }));
  assert!(
    bases.iter().any(|base| base
      .properties
      .iter()
      .any(|each| each.starts_with("weapon "))),
    "no weapon has a property"
  );

  let affixes = engine.affixes().unwrap();
  for source in [
    "Item",
    "Jewel",
    "Flask",
    "Charm",
    "Corruption",
    "Desecrated",
  ] {
    assert!(
      affixes.iter().any(|affix| affix.source == source),
      "no mod from {source}"
    );
  }
  let tags: HashSet<&String> =
    bases.iter().flat_map(|base| base.tags.iter()).collect();
  assert!(
    affixes.iter().any(|affix| {
      affix.source == "Item"
        && affix.level.is_some()
        && !affix.lines.is_empty()
        && affix.spawn_on.iter().any(|tag| tags.contains(tag))
    }),
    "no mod can come up on any base"
  );
}
