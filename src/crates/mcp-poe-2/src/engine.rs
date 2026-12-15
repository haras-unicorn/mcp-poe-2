//! Path of Building, running headless inside this process.
//!
//! PoB is a Lua program that draws a window. Its own headless wrapper lets it
//! run without one, and [`Engine`] starts that in an embedded LuaJIT. From
//! there a build is loaded and PoB calculates it, the same way it does when a
//! player opens the build. Whatever PoB prints is captured by a [`Console`].

use anyhow::{Context, Result, bail};
use mlua::{Function, IntoLuaMulti, Lua, LuaSerdeExt, LuaString, Table, Value};
use serde::de::DeserializeOwned;

use crate::code;
use crate::console::{Console, Messages};
use crate::model::{
  AffixInfo, AreaInfo, AscendancyInfo, BaseInfo, BuildSummary, Change,
  ConfigOption, ConfigValue, DpsRead, GemInfo, ItemSlot, MinionInfo, Move,
  NodeInfo, PassiveMoves, PowerReport, QuestReward, RuneInfo, TakenNode,
  UniqueInfo, UniqueMove, Versions,
};
use crate::settings::Settings;
use crate::source::Source;
use crate::stats::Stats;
use crate::utf8;

/// A running Path of Building
///
/// It is not thread safe in spirit, whatever its type says: PoB keeps one
/// build at a time, so a caller that shares an engine has to take turns.
pub struct Engine {
  lua: Lua,
  api: Table,
  console: Console,
  pob_version: String,
}

impl Engine {
  /// Start PoB with the files of `source`.
  ///
  /// PoB gets all its files from `source` and touches nothing else, so it
  /// does not matter where the process is, and PoB writes nothing.
  pub fn boot(source: Source, settings: &Settings) -> Result<Self> {
    let pob_version = source.version()?;

    let lua = Lua::new();
    let console = Console::new(settings.max_console_lines);
    console.install(&lua)?;
    utf8::install(&lua)?;
    install_files(&lua, source)?;
    // NOTE: a standalone LuaJIT defines `arg`, the command line, and PoB's
    // main script reads it, but an embedded one does not
    lua.globals().set("arg", lua.create_table()?)?;
    lua
      .load(r#"dofile("HeadlessWrapper.lua")"#)
      .exec()
      .with_context(|| not_started(&console))?;
    if !matches!(lua.globals().get::<Value>("newBuild")?, Value::Function(_)) {
      bail!("{}", not_started(&console));
    }
    install_zlib(&lua, settings.max_inflated_bytes)?;
    lua
      .load("newBuild()")
      .exec()
      .context("PoB could not make an empty build")?;
    let api = install_api(&lua)?;

    let booted = console.take();
    tracing::debug!(pob_version, lines = booted.messages.len(), "PoB started");
    Ok(Self {
      lua,
      api,
      console,
      pob_version,
    })
  }

  /// Which PoB this is, and which passive trees it knows
  pub fn versions(&self) -> Result<Versions> {
    #[derive(serde::Deserialize)]
    struct Trees {
      tree_versions: Vec<String>,
      latest_tree_version: String,
    }
    let trees: Trees = self.call("versions", ())?;
    Ok(Versions {
      pob_version: self.pob_version.clone(),
      tree_versions: trees.tree_versions,
      latest_tree_version: trees.latest_tree_version,
    })
  }

  /// Load a build, given as the XML inside a PoB code, so that PoB calculates
  /// it. What PoB printed on the way is returned.
  pub fn load(&self, xml: &str) -> Result<Messages> {
    self.console.take();
    self
      .call::<_, ()>("load", xml)
      .context("PoB could not load the build")?;
    Ok(self.console.take())
  }

  /// Throw away the build that was loaded last and start an empty one, the
  /// way PoB starts a new build
  pub fn new_build(&self) -> Result<()> {
    self
      .call::<_, ()>("new_build", ())
      .context("PoB could not make a new build")
  }

  /// The build that was loaded last, in a few lines
  pub fn summary(&self) -> Result<BuildSummary> {
    self.call("describe", ())
  }

  /// What the build that was loaded last does with one skill: by the number
  /// of its skill group or by the name of a gem in it, the main skill when
  /// none is named. A stat to break down adds the lines that show how PoB
  /// worked it out. The build is left as it was.
  pub fn dps(
    &self,
    skill: Option<&str>,
    stat: Option<&str>,
  ) -> Result<DpsRead> {
    self
      .call::<_, DpsRead>("dps", (skill, stat))
      .map_err(|error| anyhow::anyhow!("{}", plain(&format!("{error:#}"))))
  }

  /// What PoB itself warns about for the build that was loaded last, in its
  /// words
  pub fn warnings(&self) -> Result<Vec<String>> {
    self.call("warnings", ())
  }

  /// Everything PoB calculated for the build that was loaded last
  pub fn stats(&self) -> Result<Stats> {
    self.call("stats", ())
  }

  /// The build that was loaded last, as the XML inside a PoB code, the way
  /// PoB would save it
  pub fn save(&self) -> Result<String> {
    self.call("save", ())
  }

  /// Every slot of the build that was loaded last, empty ones too
  pub fn items(&self) -> Result<Vec<ItemSlot>> {
    self.call("items", ())
  }

  /// The passive nodes that the build that was loaded last takes
  pub fn passives(&self) -> Result<Vec<TakenNode>> {
    self.call("passives", ())
  }

  /// The options of the configuration of the build that was loaded last that
  /// have a value
  pub fn config(&self) -> Result<Vec<ConfigValue>> {
    self.call("config", ())
  }

  /// Make `changes` to the build that was loaded last, in order, and say what
  /// each did. When one cannot be made the error says which and why, and the
  /// build in PoB is half changed, so a build has to be loaded again.
  pub fn modify(&self, changes: &[Change]) -> Result<Vec<String>> {
    // NOTE: a field that is left out in Rust has to be left out in Lua too,
    // because the serializer would make it a null that Lua takes as a value,
    // so the optional fields of a change skip serializing when they are empty
    let list = self.lua.to_value(changes)?;
    self.console.take();
    self
      .call::<_, Vec<String>>("modify", list)
      .map_err(|error| anyhow::anyhow!("{}", plain(&format!("{error:#}"))))
  }

  /// What every passive node would do to `stat`, in the build that was loaded
  /// last, for the nodes that are at most `reach` points away and the ones
  /// that are taken
  pub fn power(&self, stat: &str, reach: u32) -> Result<PowerReport> {
    self
      .call::<_, PowerReport>("power", (stat, reach))
      .map_err(|error| anyhow::anyhow!("{}", plain(&format!("{error:#}"))))
  }

  /// The passive nodes that a search may drop and take in the build that was
  /// loaded last, with the `names` stats the build would have after each. The
  /// nodes it takes are at most `reach` points away.
  pub fn passive_moves(
    &self,
    names: &[String],
    reach: u32,
  ) -> Result<PassiveMoves> {
    let names = self.lua.to_value(names)?;
    self.call("passive_moves", (names, reach))
  }

  /// The unique items that the slots of the build that was loaded last can
  /// hold, for `slots`, or for all that are in use when there are none
  pub fn unique_moves(&self, slots: &[String]) -> Result<Vec<UniqueMove>> {
    let slots = self.lua.to_value(slots)?;
    self.call("unique_moves", slots)
  }

  /// The `names` stats that the build that was loaded last would have after
  /// `step`, which is calculated and not made
  pub fn try_move(&self, step: &Move, names: &[String]) -> Result<Stats> {
    let step = self.lua.to_value(step)?;
    let names = self.lua.to_value(names)?;
    self
      .call::<_, Stats>("try", (step, names))
      .map_err(|error| anyhow::anyhow!("{}", plain(&format!("{error:#}"))))
  }

  /// Every skill and support gem, by name
  pub fn gems(&self) -> Result<Vec<GemInfo>> {
    self.call("gems", ())
  }

  /// Every passive tree node, by name, in the passive tree of `tree_version`,
  /// or the latest one
  pub fn nodes(&self, tree_version: Option<&str>) -> Result<Vec<NodeInfo>> {
    if let Some(requested) = tree_version {
      let known = self.versions()?.tree_versions;
      if !known.iter().any(|version| version == requested) {
        bail!(
          "there is no passive tree version {requested}, the versions are {}",
          known.join(", ")
        );
      }
    }
    self.call("nodes", tree_version)
  }

  /// Every unique item, by name
  pub fn uniques(&self) -> Result<Vec<UniqueInfo>> {
    self.call("uniques", ())
  }

  /// Every permanent bonus of the campaign, in the order of the campaign
  pub fn quests(&self) -> Result<Vec<QuestReward>> {
    self.call("quests", ())
  }

  /// Every area of the game, by name
  pub fn areas(&self) -> Result<Vec<AreaInfo>> {
    self.call("areas", ())
  }

  /// Every option of the configuration, in the order Path of Building shows
  /// them
  pub fn config_options(&self) -> Result<Vec<ConfigOption>> {
    self.call("config_options", ())
  }

  /// Every ascendancy, with its nodes, in the latest passive tree
  pub fn ascendancies(&self) -> Result<Vec<AscendancyInfo>> {
    self.call("ascendancies", ())
  }

  /// Every minion, spectre and companion, by name
  pub fn minions(&self) -> Result<Vec<MinionInfo>> {
    self.call("minions", ())
  }

  /// Every rune, soul core and other thing that goes into the sockets of an
  /// item, by name
  pub fn runes(&self) -> Result<Vec<RuneInfo>> {
    self.call("runes", ())
  }

  /// Every kind of item that items are made from, by name
  pub fn bases(&self) -> Result<Vec<BaseInfo>> {
    self.call("bases", ())
  }

  /// Every mod that an item can get, by name
  pub fn affixes(&self) -> Result<Vec<AffixInfo>> {
    self.call("affixes", ())
  }

  fn call<A, R>(&self, name: &str, arguments: A) -> Result<R>
  where
    A: IntoLuaMulti,
    R: DeserializeOwned,
  {
    let function: Function = self.api.get(name)?;
    let value: Value = function
      .call(arguments)
      .with_context(|| format!("PoB failed in {name}"))?;
    self
      .lua
      .from_value(value)
      .with_context(|| format!("PoB answered {name} with something unexpected"))
  }
}

// NOTE: an error from Lua comes with the stack it happened in, which is no
// use to whoever asked, so only the part before it is kept
fn plain(error: &str) -> &str {
  error
    .split("\nstack traceback:")
    .next()
    .unwrap_or(error)
    .trim()
}

fn not_started(console: &Console) -> String {
  let printed = console
    .take()
    .messages
    .into_iter()
    .map(|message| message.text)
    .collect::<Vec<_>>()
    .join("\n");
  format!("PoB did not finish starting. This is what it printed:\n{printed}")
}

// NOTE: `include_str!` takes a literal, so the files of the api are listed
// here, in the order they are loaded in: a file may use what the ones before
// it share
const API_FILES: [(&str, &str); 12] = [
  ("values.lua", include_str!("engine/api/values.lua")),
  ("build.lua", include_str!("engine/api/build.lua")),
  ("game-data.lua", include_str!("engine/api/game-data.lua")),
  ("contents.lua", include_str!("engine/api/contents.lua")),
  ("named.lua", include_str!("engine/api/named.lua")),
  (
    "changes-passives.lua",
    include_str!("engine/api/changes-passives.lua"),
  ),
  (
    "changes-skills.lua",
    include_str!("engine/api/changes-skills.lua"),
  ),
  (
    "changes-items.lua",
    include_str!("engine/api/changes-items.lua"),
  ),
  ("modify.lua", include_str!("engine/api/modify.lua")),
  ("dps.lua", include_str!("engine/api/dps.lua")),
  ("power.lua", include_str!("engine/api/power.lua")),
  ("optimize.lua", include_str!("engine/api/optimize.lua")),
];

// NOTE: every file adds its functions to the `api` table that the engine
// calls, and what files share among themselves goes in the `lib` table, which
// only they see
fn install_api(lua: &Lua) -> mlua::Result<Table> {
  let api = lua.create_table()?;
  let lib = lua.create_table()?;
  for (name, source) in API_FILES {
    lua
      .load(source)
      .set_name(format!("={name}"))
      .into_function()?
      .call::<()>((&api, &lib))?;
  }
  Ok(api)
}

fn install_files(lua: &Lua, source: Source) -> mlua::Result<()> {
  let read = lua.create_function(move |lua, path: LuaString| {
    let Ok(path) = path.to_str() else {
      return Ok(None);
    };
    source
      .read(&path)
      .map(|content| lua.create_string(content))
      .transpose()
  })?;
  lua
    .load(include_str!("engine/vfs.lua"))
    .set_name("=vfs.lua")
    .into_function()?
    .call::<()>(read)
}

// NOTE: PoB's headless wrapper stubs these two out to nothing, and a build
// that is saved or loaded through them would silently come back empty
fn install_zlib(lua: &Lua, max_inflated_bytes: usize) -> mlua::Result<()> {
  let globals = lua.globals();
  globals.set(
    "Inflate",
    lua.create_function(move |lua, data: LuaString| {
      match code::inflate(&data.as_bytes(), max_inflated_bytes) {
        Ok(inflated) => Ok((Some(lua.create_string(inflated)?), None)),
        Err(error) => Ok((None, Some(format!("{error:#}")))),
      }
    })?,
  )?;
  globals.set(
    "Deflate",
    lua.create_function(|lua, data: LuaString| {
      let deflated = code::deflate(&data.as_bytes())
        .map_err(|error| mlua::Error::external(format!("{error:#}")))?;
      lua.create_string(deflated)
    })?,
  )
}
