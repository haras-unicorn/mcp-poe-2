//! Path of Exile 2 build tools for AI harnesses, powered by Path of
//! Building's own calculation engine.
//!
//! [`engine::Engine`] runs Path of Building, headless, inside this process.
//! [`server::McpPoe2`] puts it behind a few MCP tools. The rest is the plain
//! logic around them: [`refs`] says where builds are kept, [`code`] reads PoB
//! codes, [`pages`] cuts long answers up, [`stats`] compares numbers and
//! [`report`] says when not to trust them. Prices are not in PoB, so [`ninja`]
//! fetches them from poe.ninja and [`prices`] makes sense of them. [`search`]
//! finds what a query is after, in both, even when it is spelled loosely.
//! [`optimize`] is the search for a better build.

pub mod code;
pub mod console;
pub mod engine;
pub mod model;
pub mod ninja;
pub mod optimize;
pub mod pages;
pub mod prices;
pub mod refs;
pub mod report;
pub mod search;
pub mod server;
pub mod settings;
pub mod source;
pub mod stats;
pub mod tools;
pub mod utf8;

// NOTE: a const so that the binary's client and `ninja` spell the name the
// same, and it says nothing about who runs the program
/// What the program calls itself to the services it asks: its name and version
pub const USER_AGENT: &str = concat!("mcp-poe-2/", env!("CARGO_PKG_VERSION"));

/// What most users of the library need
pub mod prelude {
  pub use crate::code::Limits;
  pub use crate::model::{BuildSummary, Versions};
  pub use crate::settings::Settings;
  pub use crate::source::Source;
  pub use crate::stats::Stats;
}
