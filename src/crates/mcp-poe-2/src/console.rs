//! What PoB prints while it works.
//!
//! PoB reports progress, and things it finds wrong, by printing. A server that
//! talks over standard output must not let that text through, so [`Console`]
//! takes the place of Lua's `print` and keeps the text for whoever asks.

use std::sync::{Arc, Mutex, PoisonError};

use mlua::{Lua, Value, Variadic};

/// One line PoB printed, and how many times it printed it
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
  /// The line
  pub text: String,
  /// How many times the same line came
  pub count: usize,
}

/// What PoB printed since the last time somebody asked
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Messages {
  /// The distinct lines, in the order they first came
  pub messages: Vec<Message>,
  /// How many more distinct lines came after there was no room for them
  pub dropped: usize,
}

/// A place where PoB's printing ends up
#[derive(Debug, Clone)]
pub struct Console {
  captured: Arc<Mutex<Messages>>,
  capacity: usize,
}

impl Console {
  /// A console that keeps at most `capacity` distinct lines at a time
  ///
  /// ```
  /// use mcp_poe_2::console::Console;
  ///
  /// let console = Console::new(10);
  /// assert!(console.take().messages.is_empty());
  /// ```
  pub fn new(capacity: usize) -> Self {
    Self {
      captured: Arc::new(Mutex::new(Messages::default())),
      capacity,
    }
  }

  /// Make this console the one that `print` writes to in `lua`
  pub fn install(&self, lua: &Lua) -> mlua::Result<()> {
    let console = self.clone();
    let print = lua.create_function(move |_, values: Variadic<Value>| {
      let text = values
        .iter()
        .map(Value::to_string)
        .collect::<mlua::Result<Vec<_>>>()?
        .join("\t");
      console.record(text);
      Ok(())
    })?;
    lua.globals().set("print", print)
  }

  /// Everything printed since the last call, which is forgotten afterwards
  pub fn take(&self) -> Messages {
    std::mem::take(&mut *self.lock())
  }

  fn record(&self, text: String) {
    tracing::trace!(message = %text, "PoB printed");
    let mut captured = self.lock();
    if let Some(known) = captured
      .messages
      .iter_mut()
      .find(|message| message.text == text)
    {
      known.count = known.count.saturating_add(1);
    } else if captured.messages.len() < self.capacity {
      captured.messages.push(Message { text, count: 1 });
    } else {
      captured.dropped = captured.dropped.saturating_add(1);
    }
  }

  fn lock(&self) -> std::sync::MutexGuard<'_, Messages> {
    self.captured.lock().unwrap_or_else(PoisonError::into_inner)
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn printed(console: &Console, code: &str) -> Messages {
    let lua = Lua::new();
    console.install(&lua).unwrap();
    lua.load(code).exec().unwrap();
    console.take()
  }

  #[test]
  fn print_is_captured_instead_of_written() {
    let messages = printed(&Console::new(10), r#"print("a", 1, nil)"#);
    assert_eq!(messages.messages[0].text, "a\t1\tnil");
  }

  #[test]
  fn the_same_line_is_counted_once() {
    let messages = printed(&Console::new(10), r#"print("x") print("x")"#);
    assert_eq!(messages.messages.len(), 1);
    assert_eq!(messages.messages[0].count, 2);
  }

  #[test]
  fn lines_past_the_capacity_are_counted_and_dropped() {
    let messages = printed(&Console::new(1), r#"print("a") print("b")"#);
    assert_eq!(messages.messages.len(), 1);
    assert_eq!(messages.dropped, 1);
  }

  #[test]
  fn taking_forgets() {
    let console = Console::new(10);
    printed(&console, r#"print("a")"#);
    assert_eq!(console.take(), Messages::default());
  }
}
