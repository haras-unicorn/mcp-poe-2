//! Looking at a build.

use anyhow::{Result, bail};

use super::answers::{Dps, EngineMessage, Inspection};
use super::loading::{pick_with_minion, warnings_of};
use super::requests::{InspectRequest, Section};
use crate::code;
use crate::engine::Engine;
use crate::model::{
  BuildSummary, ConfigValue, DpsRead, ItemSlot, TakenNode, Versions,
};
use crate::pages::{Pages, key};
use crate::settings::Settings;

// NOTE: what `inspect` works out before it cuts a page, which is what is
// kept so that the next page is not worked out again
struct Looked {
  summary: Option<BuildSummary>,
  problems: Vec<String>,
  warnings: Vec<String>,
  engine_messages: Vec<EngineMessage>,
  list: Rows,
  dps: Option<DpsRead>,
  versions: Versions,
}

enum Rows {
  Nothing,
  Items(Vec<ItemSlot>),
  Passives(Vec<TakenNode>),
  Config(Vec<ConfigValue>),
}

/// Look at a build. A build that cannot be loaded is an answer here and not
/// a failure.
pub fn inspect(
  engine: &Engine,
  settings: &Settings,
  pages: &Pages,
  request: &InspectRequest,
  build_code: &str,
) -> Result<Inspection> {
  if request.section != Section::Dps
    && (request.skill.is_some() || request.stat.is_some())
  {
    bail!("`skill` and `stat` are for the section `dps`");
  }
  let section = format!("{:?}", request.section);
  let options = [
    build_code,
    &section,
    request.skill.as_deref().unwrap_or(""),
    request.stat.as_deref().unwrap_or(""),
  ];
  let looked = pages.cached(&key("inspect", &options), || {
    look(engine, settings, request, build_code)
  })?;
  let (mut items, mut passives, mut config) = (None, None, None);
  match &looked.list {
    Rows::Nothing => {}
    Rows::Items(list) => items = Some(pages.page(list, request.page)?),
    Rows::Passives(list) => passives = Some(pages.page(list, request.page)?),
    Rows::Config(list) => config = Some(pages.page(list, request.page)?),
  }
  let dps = looked
    .dps
    .as_ref()
    .map(|read| {
      Ok::<_, anyhow::Error>(Dps {
        group: read.group,
        skill: read.skill.clone(),
        skills: read.skills.clone(),
        stats: pick_with_minion(&read.stats, &settings.dps_stats),
        breakdown: read
          .breakdown
          .as_ref()
          .map(|lines| pages.page_lines(lines, request.page))
          .transpose()?,
      })
    })
    .transpose()?;
  Ok(Inspection {
    summary: looked.summary.clone(),
    problems: looked.problems.clone(),
    warnings: looked.warnings.clone(),
    engine_messages: looked.engine_messages.clone(),
    items,
    passives,
    config,
    dps,
    versions: looked.versions.clone(),
  })
}

fn look(
  engine: &Engine,
  settings: &Settings,
  request: &InspectRequest,
  build_code: &str,
) -> Result<Looked> {
  let versions = engine.versions()?;
  let loaded = code::decode(build_code, settings.limits())
    .and_then(|xml| engine.load(&xml))
    .and_then(|messages| Ok((messages, engine.summary()?)));
  let (messages, summary) = match loaded {
    Ok(loaded) => loaded,
    Err(error) => {
      return Ok(Looked {
        summary: None,
        problems: vec![format!("{error:#}")],
        warnings: Vec::new(),
        engine_messages: Vec::new(),
        list: Rows::Nothing,
        dps: None,
        versions,
      });
    }
  };
  let list = match request.section {
    Section::Overview | Section::Dps => Rows::Nothing,
    Section::Items => Rows::Items(engine.items()?),
    Section::Passives => Rows::Passives(engine.passives()?),
    Section::Config => Rows::Config(engine.config()?),
  };
  let dps = if request.section == Section::Dps {
    let read = engine.dps(request.skill.as_deref(), request.stat.as_deref())?;
    if let (Some(stat), Some([])) = (&request.stat, read.breakdown.as_deref()) {
      bail!(
        "PoB has no lines for how {stat} is worked out. It has them for most \
         stats `calc` returns, but not all, and a minion's are named \
         `Minion.<stat>`."
      );
    }
    Some(read)
  } else {
    None
  };
  Ok(Looked {
    warnings: warnings_of(engine, &summary, &versions)?,
    summary: Some(summary),
    problems: Vec::new(),
    engine_messages: messages
      .messages
      .into_iter()
      .map(EngineMessage::from)
      .collect(),
    list,
    dps,
    versions,
  })
}
