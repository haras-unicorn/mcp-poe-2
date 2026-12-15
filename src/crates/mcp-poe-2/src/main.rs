//! The mcp-poe-2 MCP server.

mod args;
mod config;
mod log;
mod run;

use anyhow::Result;
use clap::Parser;

use crate::args::{Args, Command};
use crate::config::Config;

#[tokio::main]
async fn main() -> Result<()> {
  let args = Args::parse();
  match args.command {
    Some(Command::Schema) => run::print_schema(),
    Some(Command::Config) => {
      run::print_config(&Config::load(args.config.as_deref(), None)?)
    }
    None => {
      let config = Config::load(args.config.as_deref(), None)?;
      log::init(&config.log_level)?;
      run::serve(config).await
    }
  }
}
