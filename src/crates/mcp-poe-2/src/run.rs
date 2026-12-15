//! Doing what the command line asked for.

use std::io::Write;
use std::time::Duration;

use anyhow::{Context, Result};
use mcp_poe_2::engine::Engine;
use mcp_poe_2::ninja::Ninja;
use mcp_poe_2::refs::Builds;
use mcp_poe_2::server::McpPoe2;
use mcp_poe_2::settings::Settings;
use mcp_poe_2::source::Source;
use rmcp::ServiceExt;
use rmcp::transport::stdio;
use tokio::signal::unix::{SignalKind, signal};

use crate::config::Config;

/// Print the JSON Schema of the configuration
pub fn print_schema() -> Result<()> {
  print_json(&schemars::schema_for!(Config))
}

/// Print the configuration as it ended up after the file and the environment
pub fn print_config(config: &Config) -> Result<()> {
  print_json(config)
}

/// Start Path of Building and serve the tools on standard input and output
/// until the client leaves or the process is told to stop
pub async fn serve(config: Config) -> Result<()> {
  let pob_src = config.pob_src;
  let settings = config.settings;

  let engine = {
    let settings = settings.clone();
    tokio::task::spawn_blocking(move || {
      let source = match pob_src {
        Some(directory) => Source::directory(&directory)?,
        None => Source::embedded()?,
      };
      Engine::boot(source, &settings)
    })
    .await
    .context("starting Path of Building was cut short")??
  };

  let client = http_client(&settings)?;
  let builds = Builds::new(client.clone(), &settings);
  let ninja = Ninja::new(client, &settings);

  tracing::info!("serving");
  let service = McpPoe2::new(engine, settings, ninja, builds)?
    .serve(stdio())
    .await
    .context("could not start serving")?;
  let mut terminate = signal(SignalKind::terminate())
    .context("could not listen for the signal to stop")?;
  tokio::select! {
    quit = service.waiting() => {
      quit.context("the server stopped unexpectedly")?;
      tracing::info!("the client left");
    }
    _ = tokio::signal::ctrl_c() => tracing::info!("interrupted"),
    _ = terminate.recv() => tracing::info!("told to stop"),
  }
  Ok(())
}

// NOTE: the library asks for a client and does not pick the TLS, so this is
// where it is picked: rustls with the system's roots, and graviola for the
// cryptography. Graviola is pure Rust, so it builds into the static musl
// binary without a C compiler, and it offers the post-quantum hybrid key
// exchange X25519MLKEM768 first, which ring does not have. It only supports
// x86_64 and aarch64.
fn http_client(settings: &Settings) -> Result<reqwest::Client> {
  // NOTE: another provider may be installed already, and that is fine
  rustls_graviola::default_provider().install_default().ok();
  reqwest::Client::builder()
    .user_agent(mcp_poe_2::USER_AGENT)
    .timeout(Duration::from_secs(settings.request_timeout_seconds))
    .build()
    .context("could not make the client that asks poe.ninja and the links")
}

fn print_json<T: serde::Serialize>(value: &T) -> Result<()> {
  let mut text = serde_json::to_string_pretty(value)?;
  text.push('\n');
  std::io::stdout()
    .write_all(text.as_bytes())
    .context("could not write to standard output")
}
