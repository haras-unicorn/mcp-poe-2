//! Searching the game data.

use anyhow::{Result, bail};

use super::answers::LookupResponse;
use super::requests::{LookupKind, LookupRequest};
use crate::engine::Engine;
use crate::search::find as search;
use crate::settings::Settings;

/// Search the game data
pub fn lookup(
  engine: &Engine,
  settings: &Settings,
  request: &LookupRequest,
) -> Result<LookupResponse> {
  let query = request.query.trim();
  if query.is_empty() {
    bail!("the query is empty");
  }
  let limit = request
    .limit
    .unwrap_or(settings.max_results)
    .min(settings.max_results)
    .max(1);
  let versions = engine.versions()?;
  let mut response = LookupResponse {
    gems: None,
    nodes: None,
    uniques: None,
    quests: None,
    areas: None,
    config: None,
    ascendancies: None,
    minions: None,
    runes: None,
    bases: None,
    affixes: None,
    tree_version: None,
    versions,
  };
  let slack = settings.search_slack;
  match request.kind {
    LookupKind::Gem => {
      response.gems = Some(search(engine.gems()?, query, limit, slack));
    }
    LookupKind::Unique => {
      response.uniques = Some(search(engine.uniques()?, query, limit, slack));
    }
    LookupKind::Quest => {
      response.quests = Some(search(engine.quests()?, query, limit, slack));
    }
    LookupKind::Area => {
      response.areas = Some(search(engine.areas()?, query, limit, slack));
    }
    LookupKind::Config => {
      let options = engine.config_options()?;
      response.config = Some(search(options, query, limit, slack));
    }
    LookupKind::Ascendancy => {
      let found = search(engine.ascendancies()?, query, limit, slack);
      response.ascendancies = Some(found);
    }
    LookupKind::Minion => {
      response.minions = Some(search(engine.minions()?, query, limit, slack));
    }
    LookupKind::Rune => {
      response.runes = Some(search(engine.runes()?, query, limit, slack));
    }
    LookupKind::Base => {
      response.bases = Some(search(engine.bases()?, query, limit, slack));
    }
    LookupKind::Affix => {
      response.affixes = Some(search(engine.affixes()?, query, limit, slack));
    }
    LookupKind::Node => {
      let nodes = engine.nodes(request.tree_version.as_deref())?;
      response.nodes = Some(search(nodes, query, limit, slack));
      response.tree_version = Some(
        request
          .tree_version
          .clone()
          .unwrap_or_else(|| response.versions.latest_tree_version.clone()),
      );
    }
  }
  Ok(response)
}
