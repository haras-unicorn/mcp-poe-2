//! Items: slots, flasks, charms, jewels, variants and runes.

use mcp_poe_2::engine::Engine;
use mcp_poe_2::model::Change;
use mcp_poe_2::settings::Settings;
use mcp_poe_2::stats::compare;

use crate::changes::{allocate, put};
use crate::spark::SPARK;

pub fn puts_an_item_in_a_slot(engine: &Engine) {
  engine.load(SPARK).unwrap();
  let slot = engine
    .items()
    .unwrap()
    .into_iter()
    .find(|slot| slot.slot == "Body Armour")
    .expect("a body armour slot");
  assert_eq!(slot.name, None);

  engine
    .modify(&[put("Body Armour", "Atziri's Splendour")])
    .unwrap();
  let slot = engine
    .items()
    .unwrap()
    .into_iter()
    .find(|slot| slot.slot == "Body Armour")
    .unwrap();
  assert_eq!(slot.name.as_deref(), Some("Atziri's Splendour"));

  engine
    .modify(&[Change::ClearSlot {
      slot: "Body Armour".to_string(),
    }])
    .unwrap();
  let slot = engine
    .items()
    .unwrap()
    .into_iter()
    .find(|slot| slot.slot == "Body Armour")
    .unwrap();
  assert_eq!(slot.name, None);
}

pub fn sockets_runes(engine: &Engine) {
  engine.load(SPARK).unwrap();
  engine
    .modify(&[put("Body Armour", "Atziri's Splendour")])
    .unwrap();
  let runes = engine.runes().unwrap();
  let plain = runes
    .iter()
    .find(|each| each.kind.as_deref() == Some("Rune"))
    .expect("a rune");
  let error = engine
    .modify(&[Change::SetRunes {
      slot: "Body Armour".to_string(),
      runes: vec![plain.name.clone()],
    }])
    .unwrap_err()
    .to_string();
  assert!(error.contains("cannot be socketed"), "{error}");

  let rune = runes
    .iter()
    .find(|each| {
      each.kind.as_deref() == Some("SoulCore")
        && each.slots.iter().any(|slot| slot.name.contains("armour"))
    })
    .expect("a soul core for armour");

  let made = engine
    .modify(&[Change::SetRunes {
      slot: "Body Armour".to_string(),
      runes: vec![rune.name.clone()],
    }])
    .unwrap();
  assert!(made[0].contains(&rune.name), "{made:?}");
  let slot = engine
    .items()
    .unwrap()
    .into_iter()
    .find(|slot| slot.slot == "Body Armour")
    .unwrap();
  assert_eq!(slot.runes[0], rune.name, "{slot:?}");
  assert!(slot.sockets.unwrap() >= 1, "{slot:?}");

  let saved = engine.save().unwrap();
  engine.load(&saved).unwrap();
  let slot = engine
    .items()
    .unwrap()
    .into_iter()
    .find(|slot| slot.slot == "Body Armour")
    .unwrap();
  assert_eq!(slot.runes[0], rune.name, "it did not survive saving");

  for (change, expected) in [
    (
      Change::SetRunes {
        slot: "Body Armour".to_string(),
        runes: vec!["No Such Rune".to_string()],
      },
      "no rune or soul core",
    ),
    (
      Change::SetRunes {
        slot: "Amulet".to_string(),
        runes: vec![rune.name.clone()],
      },
      "no item in",
    ),
  ] {
    let error = engine.modify(&[change]).unwrap_err().to_string();
    assert!(error.contains(expected), "{error}");
  }
}

pub fn sockets_runes_in_the_character(engine: &Engine) {
  let slot_name = "Helmet Rune #1";
  let set = |runes: Vec<String>| Change::SetRunes {
    slot: slot_name.to_string(),
    runes,
  };
  let runes = engine.runes().unwrap();
  let rune = runes
    .iter()
    .find(|each| {
      each.on_character
        && each.kind.as_deref() == Some("Rune")
        && each.slots.iter().any(|slot| slot.name == "armour")
    })
    .expect("a rune that fits the character");
  assert!(
    runes.iter().any(|each| !each.on_character),
    "every rune fits the character"
  );

  engine.load(SPARK).unwrap();
  assert!(
    engine
      .items()
      .unwrap()
      .iter()
      .all(|slot| !slot.slot.contains("Rune #")),
    "a build without Runic Meridians shows slots for the character"
  );
  let made = engine
    .modify(&[set(vec![rune.name.clone()]), set(vec!["None".to_string()])])
    .unwrap();
  assert!(made[0].contains("Runic Meridians"), "{made:?}");

  engine
    .modify(&[
      Change::SetClass {
        name: "Monk".to_string(),
      },
      Change::SetAscendancy {
        name: "Martial Artist".to_string(),
      },
      allocate("Runic Meridians", None),
    ])
    .unwrap();
  let slots = engine.items().unwrap();
  let held: Vec<_> = slots
    .iter()
    .filter(|slot| slot.slot.contains("Rune #"))
    .collect();
  assert_eq!(held.len(), 5, "{held:?}");

  let without = engine.stats().unwrap();
  let made = engine.modify(&[set(vec![rune.name.clone()])]).unwrap();
  assert!(made[0].contains(&rune.name), "{made:?}");
  let with = engine.stats().unwrap();
  assert!(
    !compare(&without, &with, Settings::default().stat_tolerance).is_empty(),
    "the rune on the character changed no number"
  );
  let find = |engine: &Engine| {
    engine
      .items()
      .unwrap()
      .into_iter()
      .find(|slot| slot.slot == slot_name)
      .unwrap()
  };
  assert_eq!(find(engine).runes, vec![rune.name.clone()]);

  let saved = engine.save().unwrap();
  engine.load(&saved).unwrap();
  assert_eq!(
    find(engine).runes,
    vec![rune.name.clone()],
    "it did not survive saving"
  );

  for (change, expected) in [
    (set(vec![rune.name.clone(); 2]), "exactly one"),
    (set(vec!["No Such Rune".to_string()]), "cannot be socketed"),
  ] {
    let error = engine.modify(&[change]).unwrap_err().to_string();
    assert!(error.contains(expected), "{error}");
  }
  engine.modify(&[set(vec!["None".to_string()])]).unwrap();
  assert_eq!(find(engine).runes, vec!["None".to_string()]);
}

pub fn fits_items_in_their_slots(engine: &Engine) {
  engine.load(SPARK).unwrap();
  let slots: Vec<String> = engine
    .items()
    .unwrap()
    .into_iter()
    .map(|slot| slot.slot)
    .collect();
  for name in ["Flask 1", "Flask 2", "Charm 1", "Ring 1"] {
    assert!(
      slots.iter().any(|slot| slot == name),
      "no {name}: {slots:?}"
    );
  }
  // NOTE: the sockets of passive nodes that are not taken, and of items that
  // have none, are not places for a jewel, so they are not listed
  assert!(
    slots
      .iter()
      .all(|slot| !slot.starts_with("Jewel ") && !slot.contains("Jewel Socket")),
    "{slots:?}"
  );

  let uniques = engine.uniques().unwrap();
  let find = |category: &str, base: &str| {
    uniques
      .iter()
      .find(|unique| {
        unique.category == category
          && unique
            .base
            .as_deref()
            .is_some_and(|each| each.contains(base))
      })
      .unwrap_or_else(|| panic!("no unique {base} in {category}"))
  };
  let charm = find("flask", "Charm");
  let held = |engine: &Engine, slot: &str| {
    engine
      .items()
      .unwrap()
      .into_iter()
      .find(|each| each.slot == slot)
      .and_then(|each| each.name)
  };

  // NOTE: PoB empties a slot that cannot hold an item and says nothing, so the
  // change is refused, and says which slots do take the item
  let error = engine
    .modify(&[put("Flask 1", &charm.name)])
    .unwrap_err()
    .to_string();
  assert!(error.contains("does not take"), "{error}");
  assert!(error.contains("Charm 1"), "{error}");
  let made = engine.modify(&[put("Charm 1", &charm.name)]).unwrap();
  assert_eq!(held(engine, "Charm 1"), Some(charm.name.clone()));

  // NOTE: a flask or charm that is not switched on does nothing, and PoB puts
  // them in off, so the answer says so
  let active = |engine: &Engine, slot: &str| {
    engine
      .items()
      .unwrap()
      .into_iter()
      .find(|each| each.slot == slot)
      .and_then(|each| each.active)
  };
  assert!(made[0].contains("not switched on"), "{made:?}");
  assert_eq!(active(engine, "Charm 1"), Some(false));
  assert_eq!(active(engine, "Ring 1"), None);
  engine
    .modify(&[Change::SetSlotActive {
      slot: "Charm 1".to_string(),
      active: true,
    }])
    .unwrap();
  assert_eq!(active(engine, "Charm 1"), Some(true));
  let error = engine
    .modify(&[Change::SetSlotActive {
      slot: "Ring 1".to_string(),
      active: true,
    }])
    .unwrap_err()
    .to_string();
  assert!(error.contains("has no switch"), "{error}");

  let flask = find("flask", "Life Flask");
  engine.modify(&[put("Flask 1", &flask.name)]).unwrap();
  assert_eq!(held(engine, "Flask 1"), Some(flask.name.clone()));
  let error = engine
    .modify(&[put("Flask 2", &flask.name)])
    .unwrap_err()
    .to_string();
  assert!(error.contains("Flask 1"), "{error}");

  // NOTE: a jewel goes in the socket of a passive node, which has to be taken
  // for the socket to do anything
  let socket = engine
    .nodes(None)
    .unwrap()
    .into_iter()
    .find(|node| node.kind.as_deref() == Some("Socket"))
    .expect("a jewel socket in the tree");
  let slot = format!("Jewel {}", socket.id);
  let jewel = find("jewel", "");
  let made = engine.modify(&[put(&slot, &jewel.name)]).unwrap();
  assert!(made[0].contains("is not taken"), "{made:?}");
  engine
    .modify(&[allocate(&socket.id.to_string(), None)])
    .unwrap();
  assert!(engine.items().unwrap().iter().any(|each| each.slot == slot));
  assert_eq!(held(engine, &slot), Some(jewel.name.clone()));

  let saved = engine.save().unwrap();
  engine.load(&saved).unwrap();
  assert_eq!(
    held(engine, &slot),
    Some(jewel.name.clone()),
    "lost in saving"
  );
  assert_eq!(held(engine, "Charm 1"), Some(charm.name.clone()));
  assert_eq!(held(engine, "Flask 1"), Some(flask.name.clone()));
  assert_eq!(
    active(engine, "Charm 1"),
    Some(true),
    "switch lost in saving"
  );

  // NOTE: the weapon set is what the build is swapped to
  assert_eq!(engine.summary().unwrap().weapon_set, 1);
  engine.modify(&[Change::SetWeaponSet { set: 2 }]).unwrap();
  assert_eq!(engine.summary().unwrap().weapon_set, 2);
  let error = engine
    .modify(&[Change::SetWeaponSet { set: 9 }])
    .unwrap_err()
    .to_string();
  assert!(error.contains("weapon sets 1 to"), "{error}");
}

pub fn chooses_a_unique_variant(engine: &Engine) {
  engine.load(SPARK).unwrap();
  let slots = [
    ("helmet", "Helmet"),
    ("body", "Body Armour"),
    ("gloves", "Gloves"),
    ("boots", "Boots"),
    ("amulet", "Amulet"),
    ("ring", "Ring 1"),
    ("belt", "Belt"),
  ];
  let uniques = engine.uniques().unwrap();
  let has_variants = |lines: &[String]| {
    lines
      .iter()
      .filter(|line| line.starts_with("Variant: "))
      .count()
  };
  let (unique, slot) = uniques
    .iter()
    .filter(|unique| has_variants(&unique.lines) >= 3)
    .find_map(|unique| {
      let slot = slots.iter().find(|(kind, _)| *kind == unique.category)?;
      Some((unique, slot.1))
    })
    .expect("a unique with variants that goes in an item slot");
  let names: Vec<String> = unique
    .lines
    .iter()
    .filter_map(|line| line.strip_prefix("Variant: "))
    .map(str::to_string)
    .collect();
  let with = |variant: &str| Change::SetItem {
    slot: slot.to_string(),
    text: None,
    unique: Some(unique.name.clone()),
    variant: Some(variant.to_string()),
  };
  let text = |engine: &Engine| {
    engine
      .items()
      .unwrap()
      .into_iter()
      .find(|each| each.slot == slot)
      .and_then(|each| each.text)
      .unwrap_or_default()
  };

  engine.modify(&[with("2")]).unwrap();
  assert!(
    text(engine).contains("Selected Variant: 2"),
    "{}",
    text(engine)
  );
  engine.modify(&[with(&names[2])]).unwrap();
  assert!(
    text(engine).contains("Selected Variant: 3"),
    "{}",
    text(engine)
  );

  let error = engine
    .modify(&[with("No Such Variant")])
    .unwrap_err()
    .to_string();
  assert!(error.contains("its variants are"), "{error}");
  let plain = uniques
    .iter()
    .find(|unique| {
      has_variants(&unique.lines) == 0 && unique.category == "helmet"
    })
    .expect("a unique without variants");
  let error = engine
    .modify(&[Change::SetItem {
      slot: "Helmet".to_string(),
      text: None,
      unique: Some(plain.name.clone()),
      variant: Some("1".to_string()),
    }])
    .unwrap_err()
    .to_string();
  assert!(error.contains("has no variants"), "{error}");
}
