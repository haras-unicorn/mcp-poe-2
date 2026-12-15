//! Changing a build, and starting a new one.

use anyhow::{Result, bail};

use super::answers::{EngineMessage, Modification, NewBuild};
use super::loading::warnings_of;
use super::requests::{ModifyRequest, NewBuildRequest};
use crate::code;
use crate::engine::Engine;
use crate::model::Change;
use crate::pages::Pages;
use crate::settings::Settings;
use crate::stats::compare as compare_stats;

/// A changed build, as the code to write down, with what the change did
#[derive(Debug, Clone, PartialEq)]
pub struct Modified {
  /// What to tell whoever asked
  pub answer: Modification,
  /// The changed build as a PoB code
  pub code: String,
}

/// A new build, as the code to write down, with what was done
#[derive(Debug, Clone, PartialEq)]
pub struct Created {
  /// What to tell whoever asked
  pub answer: NewBuild,
  /// The new build as a PoB code
  pub code: String,
}

/// Make changes to a build. It does not write anything: it returns the
/// changed build as a code, for the caller to write where it belongs.
pub fn modify(
  engine: &Engine,
  settings: &Settings,
  pages: &Pages,
  request: &ModifyRequest,
  build_code: &str,
  written_to: &str,
) -> Result<Modified> {
  if request.changes.is_empty() {
    bail!("there are no changes to make");
  }
  let xml = code::decode(build_code, settings.limits())?;
  let messages = engine.load(&xml)?;
  let before = engine.summary()?;
  let before_stats = engine.stats()?;

  let made = engine.modify(&request.changes)?;
  let after = engine.summary()?;
  let after_stats = engine.stats()?;
  let changed_code = code::encode(&engine.save()?)?;
  let versions = engine.versions()?;

  let changes =
    compare_stats(&before_stats, &after_stats, settings.stat_tolerance);
  let mut warnings = warnings_of(engine, &after, &versions)?;
  if before.main_skill != after.main_skill {
    warnings.push(
      "The main skill changed, so the damage numbers are about a different \
       skill."
        .to_string(),
    );
  }
  let top = pages.top(&changes);
  Ok(Modified {
    answer: Modification {
      made,
      written_to: written_to.to_string(),
      before,
      after,
      note: (top.pages > 1).then(|| {
        "Only the biggest changes are listed. To see all of them, `compare` \
         the original build with the written one, which is possible when the \
         original was kept with `out`."
          .to_string()
      }),
      changes: top,
      engine_messages: messages
        .messages
        .into_iter()
        .map(EngineMessage::from)
        .collect(),
      warnings,
      versions,
    },
    code: changed_code,
  })
}

/// Start a build of a class. It does not write anything: it returns the
/// build as a code, for the caller to write where it belongs.
pub fn create(
  engine: &Engine,
  request: &NewBuildRequest,
  written_to: &str,
) -> Result<Created> {
  let mut changes = vec![Change::SetClass {
    name: request.class.clone(),
  }];
  if let Some(name) = &request.ascendancy {
    changes.push(Change::SetAscendancy { name: name.clone() });
  }
  if let Some(level) = request.level {
    changes.push(Change::SetLevel { level });
  }
  engine.new_build()?;
  let made = engine.modify(&changes)?;
  let summary = engine.summary()?;
  let versions = engine.versions()?;
  let warnings = warnings_of(engine, &summary, &versions)?;
  Ok(Created {
    code: code::encode(&engine.save()?)?,
    answer: NewBuild {
      made,
      written_to: written_to.to_string(),
      summary,
      warnings,
      versions,
    },
  })
}
