//! The command line.

use std::path::PathBuf;

use clap::{Parser, Subcommand};

/// Path of Exile 2 build tools for AI harnesses, powered by Path of Building.
/// Without a command it serves them over MCP on standard input and output.
#[derive(Debug, Parser)]
#[command(name = "mcp-poe-2", version)]
pub struct Args {
  /// The configuration file. It has to exist. Without this argument,
  /// `mcp-poe-2.toml` in the current directory is read when there is one.
  #[arg(long, global = true, value_name = "PATH")]
  pub config: Option<PathBuf>,

  /// What to do instead of serving
  #[command(subcommand)]
  pub command: Option<Command>,
}

/// What can be done instead of serving
#[derive(Debug, Clone, Copy, PartialEq, Eq, Subcommand)]
pub enum Command {
  /// Print the JSON Schema of the configuration
  Schema,
  /// Print the configuration that the server would run with
  Config,
}

#[cfg(test)]
mod tests {
  use super::*;

  fn parse(arguments: &[&str]) -> Args {
    Args::try_parse_from(
      std::iter::once("mcp-poe-2").chain(arguments.iter().copied()),
    )
    .unwrap()
  }

  #[test]
  fn no_arguments_means_serving() {
    let args = parse(&[]);
    assert_eq!(args.command, None);
    assert_eq!(args.config, None);
  }

  #[test]
  fn the_commands_do_not_serve() {
    assert_eq!(parse(&["schema"]).command, Some(Command::Schema));
    assert_eq!(parse(&["config"]).command, Some(Command::Config));
  }

  #[test]
  fn the_config_file_goes_before_or_after_the_command() {
    let before = parse(&["--config", "a.toml", "config"]);
    let after = parse(&["config", "--config", "a.toml"]);
    assert_eq!(before.config, Some(PathBuf::from("a.toml")));
    assert_eq!(after.config, before.config);
  }

  #[test]
  fn an_unknown_command_is_refused() {
    assert!(Args::try_parse_from(["mcp-poe-2", "serve-faster"]).is_err());
  }
}
