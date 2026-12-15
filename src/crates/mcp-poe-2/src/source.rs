//! The files of Path of Building, read-only.
//!
//! PoB is a program that opens its own files by relative path, starting from
//! its `src` directory: its Lua code, its game data and a few small files next
//! to them. A [`Source`] is where those files come from. The engine gives them
//! to PoB itself, so PoB never touches the real file system.
//!
//! The files are in the binary, packed by the build, and a directory with a
//! checkout of PoB can stand in for them to try another version.
//!
//! A path is resolved the way the operating system would from `src`, so
//! `Data/Gems.lua` is `src/Data/Gems.lua` and `../manifest.xml` is the manifest
//! of the whole source. A path cannot leave the source.

use std::collections::HashMap;
use std::ffi::OsStr;
use std::fmt;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, Result};

/// The files of one version of Path of Building
#[derive(Debug, Clone)]
pub struct Source {
  files: Files,
}

impl Source {
  /// The files that were packed into this binary when it was built
  pub fn embedded() -> Result<Self> {
    Self::archive(mcp_poe_2_pob::tar())
  }

  /// Read the files from `archive`, which is a tar of the Path of Building
  /// source. Everything is unpacked into memory.
  ///
  /// ```
  /// # use mcp_poe_2::source::Source;
  /// // not an archive, so it is refused
  /// assert!(Source::archive(&b"nonsense"[..]).is_err());
  /// ```
  pub fn archive(archive: impl Read) -> Result<Self> {
    let mut files = HashMap::new();
    let mut archive = tar::Archive::new(archive);
    for entry in archive
      .entries()
      .context("could not read the PoB archive")?
    {
      let mut entry = entry.context("could not read a file of the archive")?;
      let path = entry
        .path()
        .context("a file of the archive has no valid path")?
        .into_owned();
      let mut content = Vec::new();
      entry
        .read_to_end(&mut content)
        .with_context(|| format!("could not unpack {}", path.display()))?;
      files.insert(path, content);
    }
    anyhow::ensure!(
      files.contains_key(Path::new(MANIFEST)),
      "the PoB archive has no {MANIFEST}, is this a PoB source?"
    );
    Ok(Self {
      files: Files::Archive(Arc::new(files)),
    })
  }

  /// Read the files from the directory `root`, which is a checkout of the
  /// Path of Building source
  pub fn directory(root: &Path) -> Result<Self> {
    let root = root.canonicalize().with_context(|| {
      format!("could not find the PoB source at {}", root.display())
    })?;
    let manifest = root.join(MANIFEST);
    anyhow::ensure!(
      manifest.is_file(),
      "{} has no {MANIFEST}, is this a PoB source?",
      root.display()
    );
    Ok(Self {
      files: Files::Directory(root),
    })
  }

  /// What is in the file at `path`, or nothing if there is no such file
  ///
  /// Sprites are the exception: the file always exists and is empty. PoB checks
  /// that they are there before it asks to draw them, and a headless run never
  /// draws.
  #[must_use]
  pub fn read(&self, path: &str) -> Option<Vec<u8>> {
    let resolved = resolve(path)?;
    if is_sprite(&resolved) {
      return Some(Vec::new());
    }
    match &self.files {
      Files::Directory(root) => std::fs::read(root.join(resolved)).ok(),
      Files::Archive(files) => files.get(&resolved).cloned(),
    }
  }

  /// The version of Path of Building, which is the game patch it is for
  pub fn version(&self) -> Result<String> {
    let manifest = self
      .read(&format!("../{MANIFEST}"))
      .with_context(|| format!("could not read {MANIFEST} of PoB"))?;
    let manifest = String::from_utf8(manifest)
      .with_context(|| format!("{MANIFEST} of PoB is not text"))?;
    let (_, after) = manifest
      .split_once(VERSION_MARKER)
      .context("the manifest of PoB has no version")?;
    let (version, _) = after
      .split_once('"')
      .context("the version in the manifest of PoB is cut short")?;
    Ok(version.to_string())
  }
}

#[derive(Clone)]
enum Files {
  Directory(PathBuf),
  Archive(Arc<HashMap<PathBuf, Vec<u8>>>),
}

// NOTE: the files of PoB are tens of megabytes, which is nothing to print
impl fmt::Debug for Files {
  fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      Self::Directory(root) => {
        formatter.debug_tuple("Directory").field(root).finish()
      }
      Self::Archive(files) => {
        write!(formatter, "Archive({} files)", files.len())
      }
    }
  }
}

fn resolve(path: &str) -> Option<PathBuf> {
  if path.starts_with('/') {
    return None;
  }
  let mut parts = vec![WORKING_DIRECTORY];
  for part in path.split('/') {
    match part {
      "" | "." => {}
      ".." => {
        parts.pop()?;
      }
      name => parts.push(name),
    }
  }
  Some(parts.into_iter().collect())
}

fn is_sprite(path: &Path) -> bool {
  path
    .extension()
    .and_then(OsStr::to_str)
    .is_some_and(|extension| SPRITE_EXTENSIONS.contains(&extension))
}

// NOTE: PoB starts in its `src` directory and every relative path it uses is
// from there, which is not a choice of ours
const WORKING_DIRECTORY: &str = "src";

// NOTE: the file that says which version of PoB this is, and where to find it
const MANIFEST: &str = "manifest.xml";

// NOTE: the version is the one thing in PoB's manifest that is read, and it is
// cheaper to look for than to parse the XML around it
const VERSION_MARKER: &str = "<Version number=\"";

// NOTE: the images of the passive tree, which are most of the size of PoB and
// are of no use to a program that draws nothing
const SPRITE_EXTENSIONS: [&str; 5] = ["png", "webp", "jpg", "dds", "zst"];

#[cfg(test)]
mod tests {
  use super::*;

  fn fixture() -> Source {
    Source::directory(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/pob"))
      .unwrap()
  }

  #[test]
  fn paths_start_in_the_src_directory() {
    assert_eq!(
      resolve("Data/Gems.lua"),
      Some(PathBuf::from("src/Data/Gems.lua"))
    );
    assert_eq!(resolve("./a//b.lua"), Some(PathBuf::from("src/a/b.lua")));
  }

  #[test]
  fn paths_can_go_up_to_the_source_but_not_out_of_it() {
    assert_eq!(
      resolve("../manifest.xml"),
      Some(PathBuf::from("manifest.xml"))
    );
    assert_eq!(resolve("a/../b.lua"), Some(PathBuf::from("src/b.lua")));
    assert_eq!(resolve("../../etc/passwd"), None);
    assert_eq!(resolve("/etc/passwd"), None);
  }

  #[test]
  fn reads_the_files_of_the_source() {
    let source = fixture();
    assert_eq!(
      source.read("Hello.lua"),
      Some(b"return \"hello\"\n".to_vec())
    );
    assert_eq!(source.read("Missing.lua"), None);
    assert_eq!(source.read("../../Cargo.toml"), None);
  }

  #[test]
  fn sprites_are_there_and_empty() {
    assert_eq!(fixture().read("TreeData/0_1/frame.webp"), Some(Vec::new()));
  }

  #[test]
  fn knows_the_version() {
    assert_eq!(fixture().version().unwrap(), "9.9.9");
  }

  fn packed(files: &[(&str, &str)]) -> Vec<u8> {
    let mut builder = tar::Builder::new(Vec::new());
    for (path, content) in files {
      let mut header = tar::Header::new_gnu();
      header.set_size(u64::try_from(content.len()).unwrap());
      header.set_mode(0o644);
      builder
        .append_data(&mut header, path, content.as_bytes())
        .unwrap();
    }
    builder.into_inner().unwrap()
  }

  #[test]
  fn an_archive_serves_its_files_the_same_way() {
    let source = Source::archive(
      packed(&[
        ("manifest.xml", "<Version number=\"1.2.3\" />"),
        ("src/Hello.lua", "return \"hello\"\n"),
      ])
      .as_slice(),
    )
    .unwrap();
    assert_eq!(source.version().unwrap(), "1.2.3");
    assert_eq!(
      source.read("Hello.lua"),
      Some(b"return \"hello\"\n".to_vec())
    );
    assert_eq!(source.read("Missing.lua"), None);
    assert_eq!(source.read("../../Cargo.toml"), None);
    assert_eq!(source.read("frame.webp"), Some(Vec::new()));
  }

  #[test]
  fn an_archive_without_a_manifest_is_refused() {
    let result = Source::archive(packed(&[("src/Hello.lua", "")]).as_slice());
    assert!(result.is_err());
  }

  #[test]
  fn the_files_in_the_binary_are_path_of_building() {
    let source = Source::embedded().unwrap();
    assert!(source.version().unwrap().starts_with("0."));
    assert!(source.read("HeadlessWrapper.lua").is_some());
  }

  #[test]
  fn a_directory_that_is_not_a_source_is_refused() {
    let result = Source::directory(Path::new(env!("CARGO_MANIFEST_DIR")));
    assert!(result.is_err());
  }
}
