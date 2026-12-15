//! Logging.

use anyhow::{Context, Result};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::fmt::time::ChronoUtc;

/// Log as JSON lines with timestamps on standard error. Standard output is the
/// protocol's, so a log line there would break the conversation.
pub fn init(level: &str) -> Result<()> {
  tracing_subscriber::fmt()
    .json()
    .with_timer(ChronoUtc::rfc_3339())
    .with_env_filter(filter(level)?)
    .with_writer(std::io::stderr)
    .try_init()
    .map_err(|error| anyhow::anyhow!(error))
    .context("could not set up logging")
}

fn filter(level: &str) -> Result<EnvFilter> {
  EnvFilter::try_new(level)
    .with_context(|| format!("`{level}` is not a log level"))
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn levels_and_targets_are_accepted() {
    assert!(filter("info").is_ok());
    assert!(filter("warn,mcp_poe_2=debug").is_ok());
  }

  #[test]
  fn nonsense_is_refused() {
    assert!(filter("loud=maybe=more").is_err());
  }
}
