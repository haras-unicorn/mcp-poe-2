//! Changes that are refused, and the reasons that come back.

use mcp_poe_2::engine::Engine;
use mcp_poe_2::model::Change;

use crate::changes::{Gem, allocate, put, set_gem};
use crate::spark::SPARK;

pub fn checks_the_configuration(engine: &Engine) {
  engine.load(SPARK).unwrap();
  let set = |name: &str, value: serde_json::Value| Change::SetConfig {
    name: name.to_string(),
    value,
  };
  engine
    .modify(&[set("enemyIsBoss", serde_json::json!("Boss"))])
    .unwrap();
  for (change, expected) in [
    (
      set("noSuchOption", serde_json::json!(true)),
      "no configuration",
    ),
    (set("enemyIsBoss", serde_json::json!("Nobody")), "is one of"),
    (set("enemyIsBoss", serde_json::json!(3)), "is one of"),
  ] {
    let error = engine.modify(&[change]).unwrap_err().to_string();
    assert!(error.contains(expected), "{error}");
  }
}

pub fn refuses_what_cannot_be_done(engine: &Engine) {
  engine.load(SPARK).unwrap();
  let refusals = [
    (Change::SetLevel { level: 10 }, None),
    (
      allocate("No Such Passive", None),
      Some("there is no passive"),
    ),
    (set_gem(9, "Spark", Gem::default()), Some("no skill group")),
    (put("Nowhere", "Atziri's Splendour"), Some("no slot called")),
  ];
  for (refused, expected) in refusals {
    let result = engine.modify(&[refused]);
    match expected {
      None => assert!(result.is_ok()),
      Some(text) => {
        let error = result.unwrap_err().to_string();
        assert!(error.contains(text), "{error}");
        assert!(error.contains("change 1"), "{error}");
        assert!(!error.contains("stack traceback"), "{error}");
      }
    }
  }
}
