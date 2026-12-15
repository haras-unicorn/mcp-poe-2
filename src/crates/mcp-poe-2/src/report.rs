//! What a reader of a calculation has to be told so they do not trust it too
//! far.

use crate::model::{BuildSummary, Versions};

/// Things to say next to the numbers of a build, if there are any.
///
/// A build made for an older passive tree is calculated on that tree, and
/// moving it to the latest one loses points. A build without a main skill has
/// no damage to speak of.
pub fn warnings(summary: &BuildSummary, versions: &Versions) -> Vec<String> {
  let mut warnings = Vec::new();
  if summary.tree_version != versions.latest_tree_version {
    warnings.push(format!(
      "This build is for passive tree {}, and the latest is {} (PoB {}). The \
       numbers are for the older tree, and the build may not be valid in the \
       live game. `modify` with `set_tree_version` moves it to the latest tree, \
       but that keeps only the nodes the latest tree still has: the points of \
       the others are freed and not spent again, and the ascendancy has to be \
       chosen again.",
      summary.tree_version, versions.latest_tree_version, versions.pob_version
    ));
  }
  if summary.main_skill.is_none() {
    warnings.push(
      "The build has no main skill, so there are no damage numbers."
        .to_string(),
    );
  }
  warnings
}

#[cfg(test)]
mod tests {
  use super::*;

  fn summary(tree_version: &str, main_skill: Option<&str>) -> BuildSummary {
    BuildSummary {
      class: "Witch".to_string(),
      ascendancy: None,
      level: 90,
      tree_version: tree_version.to_string(),
      allocated_nodes: 100,
      weapon_set: 1,
      weapon_set_nodes: Vec::new(),
      sets: Vec::new(),
      main_skill: main_skill.map(String::from),
      minion: None,
      skills: Vec::new(),
      equipment: Vec::new(),
    }
  }

  fn versions() -> Versions {
    Versions {
      pob_version: "0.26.0".to_string(),
      tree_versions: vec!["0_5".to_string(), "1_0".to_string()],
      latest_tree_version: "1_0".to_string(),
    }
  }

  #[test]
  fn a_current_build_with_a_skill_has_nothing_to_say() {
    assert!(warnings(&summary("1_0", Some("Spark")), &versions()).is_empty());
  }

  #[test]
  fn an_old_tree_is_called_out_with_both_versions() {
    let warnings = warnings(&summary("0_5", Some("Spark")), &versions());
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains("0_5") && warnings[0].contains("1_0"));
  }

  #[test]
  fn an_old_tree_says_what_moving_to_the_latest_one_costs() {
    let warnings = warnings(&summary("0_5", Some("Spark")), &versions());
    assert!(warnings[0].contains("set_tree_version"));
    assert!(warnings[0].contains("freed"));
    assert!(warnings[0].contains("ascendancy"));
  }

  #[test]
  fn a_build_without_a_main_skill_is_called_out() {
    assert_eq!(warnings(&summary("1_0", None), &versions()).len(), 1);
  }
}
