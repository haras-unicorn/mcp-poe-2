//! The MCP server: the tools of [`crate::tools`] on the protocol.
//!
//! This is the only module that knows about MCP. Calculating takes a while
//! and PoB keeps one build at a time, so every tool takes the engine's lock
//! and runs on a thread meant for blocking work. The builds the tools are
//! about are read and written here, so what the tools do is plain functions.

use std::sync::{Arc, Mutex, PoisonError};

use crate::engine::Engine;
use crate::model::Versions;
use crate::ninja::Ninja;
use crate::pages::Pages;
use crate::refs::{BuildRef, Builds};
use crate::settings::Settings;
use crate::tools::{
  self, CalcRequest, Calculation, CompareRequest, Comparison, CostAnswer,
  CostRequest, InspectRequest, Inspection, LookupRequest, LookupResponse,
  Modification, ModifyRequest, NewBuild, NewBuildRequest, OptimizeAnswer,
  OptimizeRequest, PowerAnswer, PriceAnswer, PriceRequest, ReportRequest,
};
use anyhow::anyhow;
use rmcp::handler::server::wrapper::{Json, Parameters};
use rmcp::model::{Implementation, ServerCapabilities, ServerConfig};
use rmcp::{
  ErrorData as McpError, ServerHandler, tool, tool_handler, tool_router,
};

/// The MCP server, which is cheap to clone
#[derive(Clone)]
pub struct McpPoe2 {
  engine: Arc<Mutex<Engine>>,
  settings: Arc<Settings>,
  ninja: Arc<Ninja>,
  builds: Arc<Builds>,
  pages: Arc<Pages>,
  instructions: Arc<str>,
}

#[tool_router]
impl McpPoe2 {
  /// A server that answers with `engine`, is tuned by `settings`, gets its
  /// prices from `ninja` and reads and writes builds with `builds`
  pub fn new(
    engine: Engine,
    settings: Settings,
    ninja: Ninja,
    builds: Builds,
  ) -> anyhow::Result<Self> {
    let instructions = instructions(&engine.versions()?);
    let pages = Pages::from_settings(&settings);
    Ok(Self {
      engine: Arc::new(Mutex::new(engine)),
      settings: Arc::new(settings),
      ninja: Arc::new(ninja),
      builds: Arc::new(builds),
      pages: Arc::new(pages),
      instructions: instructions.into(),
    })
  }

  #[tool(
    description = "Look at a build: its class, level, skill groups and items \
                   in an overview, and with `section` the full text of every \
                   item slot (empty ones too), the passive nodes taken, \
                   the configuration, or with `dps` the damage of a skill: \
                   the Full DPS of each skill, and with a `stat` the lines \
                   that show how PoB worked it out. Names things the way \
                   `modify` takes them. A build that cannot be loaded is an answer, with \
                   the problems, and not an error. The build is a `file://` \
                   URL of a file with a Path of Building code in it, or an \
                   `https://` link to a page that has the code and nothing \
                   else: for a pobb.in link add /raw at the end."
  )]
  async fn inspect(
    &self,
    Parameters(request): Parameters<InspectRequest>,
  ) -> Result<Json<Inspection>, McpError> {
    let build_code = self.read(&request.build).await?;
    self
      .on_engine(move |engine, settings, pages| {
        tools::inspect(engine, settings, pages, &request, &build_code)
      })
      .await
      .map(Json)
  }

  #[tool(
    description = "Calculate a build with PoB's own engine: damage, life, \
                   resistances and so on, plus a summary of the build's \
                   class, skills and gear. Every number about a build has to \
                   come from here and not from memory. Check the warnings \
                   before trusting the numbers. When the main skill \
                   summons a minion, its stats come too, named \
                   `Minion.<stat>`. The build is a `file://` or `https://` \
                   URL, see `inspect`."
  )]
  async fn calc(
    &self,
    Parameters(request): Parameters<CalcRequest>,
  ) -> Result<Json<Calculation>, McpError> {
    let build_code = self.read(&request.build).await?;
    self
      .on_engine(move |engine, settings, _| {
        tools::calculate(engine, settings, &request, &build_code)
      })
      .await
      .map(Json)
  }

  #[tool(
    description = "Calculate two builds and list the stats that differ, the \
                   biggest relative change first. Use it to compare a build \
                   with a changed copy of it, which `modify` makes with its \
                   `out`. A long list comes in pages: ask for another with \
                   `page`."
  )]
  async fn compare(
    &self,
    Parameters(request): Parameters<CompareRequest>,
  ) -> Result<Json<Comparison>, McpError> {
    let before = self.read(&request.before).await?;
    let after = self.read(&request.after).await?;
    self
      .on_engine(move |engine, settings, pages| {
        tools::compare(engine, settings, pages, &request, &before, &after)
      })
      .await
      .map(Json)
  }

  #[tool(description = "Change a build, in order, and write it: take or drop \
                   passive nodes (for one weapon set, if asked, and set to \
                   a choice such as an attribute), choose the class or the \
                   ascendancy, move the passive tree to another tree \
                   version, set the level, put gems in skill groups or take \
                   them out (a gem that summons takes its minion, and which \
                   skill the minion uses; a skill takes its set of stats), \
                   change a skill group itself (its name, whether it is on, \
                   whether it counts towards Full DPS, its main skill, its \
                   weapon sets), switch, add, rename or remove a set of \
                   items, skills, configuration or passive trees, put \
                   an item in a slot (as the text the game copies, or as \
                   the name of a unique) or empty a slot, put runes or soul \
                   cores in the sockets of an item (or on the character, \
                   when the build has Runic Meridians), and set a configuration \
                   option. Name things as `inspect` shows them, and find \
                   names with `lookup`. It answers with what each change \
                   did and what that did to the numbers, the biggest \
                   changes only: `compare` the original with the written \
                   build for all of them. If any change cannot be made, \
                   none are and nothing is written. The build may be one \
                   that has problems, to fix it. Without `out` the build \
                   is replaced, which has to be a file; give `out`, a \
                   `file://` URL, to keep the original.")]
  async fn modify(
    &self,
    Parameters(request): Parameters<ModifyRequest>,
  ) -> Result<Json<Modification>, McpError> {
    let source = BuildRef::parse(&request.build).map_err(invalid)?;
    let target = match &request.out {
      Some(out) => BuildRef::parse(out).map_err(invalid)?,
      None => source.clone(),
    };
    if !matches!(target, BuildRef::File(_)) {
      return Err(invalid(anyhow!(
        "{target} is a link, and a build can only be written to a file, so \
         give `out`"
      )));
    }
    let build_code = self.builds.read(&source).await.map_err(invalid)?;
    let written_to = target.to_string();
    let modified = self
      .on_engine(move |engine, settings, pages| {
        tools::modify(
          engine,
          settings,
          pages,
          &request,
          &build_code,
          &written_to,
        )
      })
      .await?;
    self
      .builds
      .write(&target, &modified.code)
      .await
      .map_err(invalid)?;
    Ok(Json(modified.answer))
  }

  #[tool(
    name = "new",
    description = "Start a build: an empty one of a class, with the \
                   ascendancy and level if given, and nothing else, \
                   written to a file that does not exist yet. A new build \
                   never replaces a file. Then `modify` it: gems, passive \
                   nodes, items and the rest. The class and the \
                   ascendancy are named as `lookup` with the kind \
                   `ascendancy` shows them."
  )]
  async fn start_build(
    &self,
    Parameters(request): Parameters<NewBuildRequest>,
  ) -> Result<Json<NewBuild>, McpError> {
    let target = BuildRef::parse(&request.out).map_err(invalid)?;
    if !matches!(target, BuildRef::File(_)) {
      return Err(invalid(anyhow!(
        "{target} is a link, and a build can only be written to a file"
      )));
    }
    let written_to = target.to_string();
    let created = self
      .on_engine(move |engine, _, _| {
        tools::create(engine, &request, &written_to)
      })
      .await?;
    self
      .builds
      .create(&target, &created.code)
      .await
      .map_err(invalid)?;
    Ok(Json(created.answer))
  }

  #[tool(
    description = "PoB's power report: what each passive node would do to \
                   one stat, as the engine calculates it. By default the \
                   nodes the build does not take, the ones that add the \
                   most first, with how many passive points each is away \
                   and what it adds for each point. `show` can ask for the \
                   nodes that are taken instead, by what dropping them \
                   would cost. `reach` limits how far away a node may be. \
                   Use it to find what to take or drop, then `modify`. A \
                   long list comes in pages: ask for another with `page`."
  )]
  async fn report(
    &self,
    Parameters(request): Parameters<ReportRequest>,
  ) -> Result<Json<PowerAnswer>, McpError> {
    let build_code = self.read(&request.build).await?;
    self
      .on_engine(move |engine, settings, pages| {
        tools::power(engine, settings, pages, &request, &build_code)
      })
      .await
      .map(Json)
  }

  #[tool(description = "Search for changes that make one stat of a build as \
                   high as it can be while others hold, for example \
                   `maximize` FullDPS with `constraints` of at least 75 \
                   FireResist and at least 3500 Life. It tries passive \
                   nodes (the same number of points, moved around: it \
                   does not spend points the build has free, so spend \
                   those first with `report` and `modify`), \
                   support gems of the main skill and unique items, as \
                   `change` says, with Path of Building calculating every \
                   try. It answers with suggestions and writes nothing: \
                   `changes` is a list that `modify` takes as it is, and \
                   `steps` says what each move did to the numbers. The \
                   build has to hold the constraints already, or it is an \
                   error. It never changes the configuration, and it does \
                   not search rare items. `max_price_divine` limits the \
                   uniques by poe.ninja's prices. Check `stopped`: a search \
                   that ran out of calculations or time may have more to \
                   find. A long list of steps comes in pages: ask for \
                   another with `page`.")]
  async fn optimize(
    &self,
    Parameters(request): Parameters<OptimizeRequest>,
  ) -> Result<Json<OptimizeAnswer>, McpError> {
    let build_code = self.read(&request.build).await?;
    let kinds_priced = request.max_price_divine.is_some()
      && request.change.contains(&crate::optimize::Kind::Uniques);
    let market = if kinds_priced {
      Some(
        tools::market_prices(
          &self.ninja,
          &self.settings,
          request.league.as_deref(),
        )
        .await
        .map_err(invalid)?,
      )
    } else {
      None
    };
    self
      .on_engine(move |engine, settings, pages| {
        tools::optimize(
          engine,
          settings,
          pages,
          &request,
          &build_code,
          market.as_ref(),
        )
      })
      .await
      .map(Json)
  }

  #[tool(
    description = "Search the game data in Path of Building: gems, passive \
                   tree nodes of any tree version, unique items, the \
                   permanent bonuses of the campaign (quest), the areas \
                   with their act and level, the options of the \
                   configuration (`config`, what the numbers assume about \
                   the fight), the ascendancies, minions, spectres and \
                   companions, runes and soul cores, the bases items are \
                   made from, and the mods they can get. Facts about the \
                   game have to come from here and not from memory. The \
                   game has no bosses in the data, so there is no lookup \
                   for them. The search is forgiving: words come in any \
                   order, and a word with letters missing still finds its \
                   name, but a wrong or swapped letter does not."
  )]
  async fn lookup(
    &self,
    Parameters(request): Parameters<LookupRequest>,
  ) -> Result<Json<LookupResponse>, McpError> {
    self
      .on_engine(move |engine, settings, _| {
        tools::lookup(engine, settings, &request)
      })
      .await
      .map(Json)
  }

  #[tool(
    description = "What items cost on the market right now, from poe.ninja, \
                   in divine, chaos and exalted orbs: unique weapons, \
                   armour, accessories, jewels and flasks, and bulk items \
                   such as currency, fragments, essences, runes, soul cores \
                   and uncut gems. Rare and magic items are not priced. \
                   Words may come in any order, and a word with letters \
                   missing still finds its name, but a wrong or swapped \
                   letter does not. A unique has a price for each base \
                   type and for corrupted and not. Prices have to come from \
                   here and not from memory, and the answer says the league \
                   and when it was fetched. Check the warnings for prices \
                   that rest on few trades or listings."
  )]
  async fn prices(
    &self,
    Parameters(request): Parameters<PriceRequest>,
  ) -> Result<Json<PriceAnswer>, McpError> {
    tools::price(&self.ninja, &self.settings, &request)
      .await
      .map(Json)
      .map_err(invalid)
  }

  #[tool(
    description = "What a whole build costs on the market right now, from \
                   poe.ninja: each unique item, rune and soul core in it, \
                   and each gem that has a price, with the total in divine, \
                   chaos and exalted orbs. Rare and magic items are not \
                   priced, and the answer says so, so the total is a floor. \
                   Quote its league and its time, and check the warnings. \
                   The build is a `file://` or `https://` URL, see \
                   `inspect`."
  )]
  async fn cost(
    &self,
    Parameters(request): Parameters<CostRequest>,
  ) -> Result<Json<CostAnswer>, McpError> {
    let build_code = self.read(&request.build).await?;
    let wants = self
      .on_engine(move |engine, settings, _| {
        tools::wants(engine, settings, &build_code)
      })
      .await?;
    tools::cost(&self.ninja, &self.settings, &request, wants)
      .await
      .map(Json)
      .map_err(invalid)
  }

  async fn read(&self, text: &str) -> Result<String, McpError> {
    let reference = BuildRef::parse(text).map_err(invalid)?;
    self.builds.read(&reference).await.map_err(invalid)
  }

  async fn on_engine<T, F>(&self, work: F) -> Result<T, McpError>
  where
    T: Send + 'static,
    F: FnOnce(&Engine, &Settings, &Pages) -> anyhow::Result<T> + Send + 'static,
  {
    let engine = Arc::clone(&self.engine);
    let settings = Arc::clone(&self.settings);
    let pages = Arc::clone(&self.pages);
    tokio::task::spawn_blocking(move || {
      let engine = engine.lock().unwrap_or_else(PoisonError::into_inner);
      work(&engine, &settings, &pages)
    })
    .await
    .map_err(|error| McpError::internal_error(error.to_string(), None))?
    .map_err(invalid)
  }
}

#[tool_handler]
impl ServerHandler for McpPoe2 {
  fn get_info(&self) -> ServerConfig {
    ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
      .with_server_info(Implementation::new(
        "mcp-poe-2",
        env!("CARGO_PKG_VERSION"),
      ))
      .with_instructions(self.instructions.to_string())
  }
}

// NOTE: nearly every failure is something wrong with what was asked, such as
// a ref that points nowhere, and the asker needs the reason in words
fn invalid(error: anyhow::Error) -> McpError {
  McpError::invalid_params(format!("{error:#}"), None)
}

fn instructions(versions: &Versions) -> String {
  format!(
    "{INSTRUCTIONS}\n\nThe data is from Path of Building {}. Its passive \
     tree versions are {}, and the latest is {}.",
    versions.pob_version,
    versions.tree_versions.join(", "),
    versions.latest_tree_version,
  )
}

// NOTE: this is read by the AI that uses the server, so it is the one place
// that says how the tools fit together
const INSTRUCTIONS: &str = "Path of Exile 2 build tools. Everything here \
comes from Path of Building (PoB), the community's calculator, so its numbers \
are the ones to quote. Never estimate a number about a build yourself.\n\
\n\
A build is named by a URL and never written out: `file:///path` is a file \
that holds a PoB code, and an `https://` link is a page that holds only the \
code (for pobb.in add /raw to the end of the link). `inspect` shows a build, \
and a build with problems too. Its section `dps` shows how a damage number \
was worked out, for any skill group, with the lines of one stat. `new` \
starts an empty build of a class, written to a file that does not exist \
yet. `calc` calculates it. `modify` changes it and \
says what the change did, and writes it over the file, or to `out` so the \
original is kept, and then `compare` calculates two builds and lists what \
differs. `report` is PoB's power report: what each passive node would add or \
cost for a stat, which says what to take or drop. `optimize` searches for \
the changes that make a stat highest while others hold (a constraint, \
usually about survival): it only suggests, and `modify` makes them. `lookup` searches gems, \
passive nodes, unique items, campaign bonuses, areas, the options of the \
configuration, ascendancies, minions and spectres, runes and soul cores, item \
bases, and item mods (so that an item is written from the data and not from \
memory). It has no campaign route and no bosses, so do not make them up. `prices` and \
`cost` are the tools that are not about a patch but about the market today: \
`cost` prices a whole build, and both say the league and the time to quote.\n\
\n\
Every answer about a build has `warnings`, which are mcp-poe-2's and PoB's own, \
for example a requirement the character does not meet or a skill it cannot \
pay for. Tell the user about them and do not quote numbers without them.\n\
\n\
A long answer comes in pages: it says which page it is and how many there \
are, and the same request with another `page` reads the others.\n\
\n\
Each answer carries the passive tree version the build was made for. When it \
is not the latest, the numbers are for an older patch: say so.";
