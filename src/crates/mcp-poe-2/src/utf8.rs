//! The `lua-utf8` module that PoB asks for.
//!
//! PoB `require`s a C library called `lua-utf8`, and an embedded LuaJIT does
//! not have one. [`install`] provides the part of it that PoB uses when it
//! calculates a build, which is formatting numbers.
//!
//! `reverse` and `sub` know about characters. `find`, `match` and `gsub` are
//! Lua's own functions, so they work on bytes. That is the same for the plain
//! ASCII patterns PoB gives them. `next` is left out: only the code of PoB's
//! text boxes calls it, which a headless run never reaches, so if that changes
//! the call fails loudly.

use mlua::{Function, Lua, Table};

/// Make `require("lua-utf8")` work in `lua`
pub fn install(lua: &Lua) -> mlua::Result<()> {
  let string: Table = lua.globals().get("string")?;
  let module = lua.create_table()?;
  for name in ["find", "match", "gsub"] {
    module.set(name, string.get::<Function>(name)?)?;
  }
  module.set(
    "reverse",
    lua.create_function(|_, text: String| Ok(reverse(&text)))?,
  )?;
  module.set(
    "sub",
    lua.create_function(
      |_, (text, start, end): (String, i64, Option<i64>)| {
        Ok(sub(&text, start, end))
      },
    )?,
  )?;
  let package: Table = lua.globals().get("package")?;
  let loaded: Table = package.get("loaded")?;
  loaded.set("lua-utf8", module)
}

fn reverse(text: &str) -> String {
  text.chars().rev().collect()
}

/// Characters `start` to `end`, counted from 1, and from the end when
/// negative, the way `string.sub` counts bytes
fn sub(text: &str, start: i64, end: Option<i64>) -> String {
  let characters = text.chars().collect::<Vec<_>>();
  let length = i64::try_from(characters.len()).unwrap_or(i64::MAX);
  let first = resolve(start, length).max(1);
  let last = resolve(end.unwrap_or(-1), length).min(length);
  if first > last {
    return String::new();
  }
  let skipped = usize::try_from(first.saturating_sub(1)).unwrap_or(0);
  let taken =
    usize::try_from(last.saturating_sub(first).saturating_add(1)).unwrap_or(0);
  characters.into_iter().skip(skipped).take(taken).collect()
}

fn resolve(index: i64, length: i64) -> i64 {
  if index >= 0 {
    index
  } else {
    length.saturating_add(index).saturating_add(1)
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn evaluate(code: &str) -> String {
    let lua = Lua::new();
    install(&lua).unwrap();
    lua.load(code).eval().unwrap()
  }

  #[test]
  fn reverse_goes_by_characters() {
    assert_eq!(
      evaluate(r#"return require("lua-utf8").reverse("héllo")"#),
      "olléh"
    );
  }

  #[test]
  fn sub_counts_like_string_sub() {
    assert_eq!(sub("héllo", 2, None), "éllo");
    assert_eq!(sub("héllo", 2, Some(3)), "él");
    assert_eq!(sub("héllo", -3, None), "llo");
    assert_eq!(sub("héllo", 0, Some(2)), "hé");
    assert_eq!(sub("héllo", 4, Some(2)), "");
    assert_eq!(sub("héllo", 2, Some(99)), "éllo");
  }

  #[test]
  fn the_number_formatting_pob_does_works() {
    let formatted = evaluate(
      r#"
      local utf8 = require("lua-utf8")
      local reversed = utf8.reverse("1234567")
      local grouped = utf8.gsub(reversed, "(%d%d%d)", "%1,")
      return utf8.reverse(grouped)
      "#,
    );
    assert_eq!(formatted, "1,234,567");
  }
}
