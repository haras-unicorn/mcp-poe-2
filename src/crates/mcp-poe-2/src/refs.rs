//! Where builds come from and go to.
//!
//! The tools do not take a PoB code, because an AI would have to write it out
//! letter by letter. They take a [`BuildRef`], which is short: a `file://` URL
//! of a file that holds a code, or an `http://` or `https://` URL of a page
//! that does. [`Builds`] reads and writes them.

use std::fmt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail};
use moka::sync::Cache;
use reqwest::Url;

use crate::settings::Settings;

/// Where a build is kept
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BuildRef {
  /// A file that holds a PoB code
  File(PathBuf),
  /// A page that holds a PoB code and nothing else
  Link(Url),
}

impl BuildRef {
  /// Read a ref from the text of a URL.
  ///
  /// ```
  /// use mcp_poe_2::refs::BuildRef;
  ///
  /// assert!(BuildRef::parse("file:///builds/lich.txt").is_ok());
  /// assert!(BuildRef::parse("https://pobb.in/abc/raw").is_ok());
  /// assert!(BuildRef::parse("/builds/lich.txt").is_err());
  /// ```
  pub fn parse(text: &str) -> Result<Self> {
    let text = text.trim();
    let url = Url::parse(text).map_err(|_| not_a_ref(text))?;
    match url.scheme() {
      "file" => url
        .to_file_path()
        .map(Self::File)
        .map_err(|()| anyhow!("{text} is not a path on this machine")),
      "http" | "https" => Ok(Self::Link(url)),
      _ => Err(not_a_ref(text)),
    }
  }
}

impl fmt::Display for BuildRef {
  fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      Self::File(path) => write!(formatter, "file://{}", path.display()),
      Self::Link(url) => write!(formatter, "{url}"),
    }
  }
}

/// Reads and writes the places builds are kept
#[derive(Debug, Clone)]
pub struct Builds {
  client: reqwest::Client,
  max_bytes: usize,
  links: Cache<Url, String>,
}

impl Builds {
  /// Builds that are read with `client`, and no longer than `settings` allow.
  /// What a link answers is kept for a while, and a file is read every time,
  /// because `modify` writes it.
  pub fn new(client: reqwest::Client, settings: &Settings) -> Self {
    Self {
      client,
      max_bytes: settings.max_code_bytes,
      links: Cache::builder()
        .max_capacity(settings.max_links_kept)
        .time_to_live(Duration::from_secs(settings.link_cache_seconds))
        .build(),
    }
  }

  /// The text of the code at `reference`
  pub async fn read(&self, reference: &BuildRef) -> Result<String> {
    let text = match reference {
      BuildRef::File(path) => {
        let path = path.clone();
        let max_bytes = self.max_bytes;
        tokio::task::spawn_blocking(move || read_file(&path, max_bytes))
          .await
          .context("reading the file was cut short")??
      }
      BuildRef::Link(url) => self.fetch(url).await?,
    };
    if looks_like_a_page(&text) {
      bail!(
        "{reference} is a web page, and not a PoB code. Give the link of the \
         code on its own: pobb.in has one at the end of the link, /raw."
      );
    }
    Ok(text)
  }

  /// Write `code` to `reference`, which has to be a file. The file is replaced
  /// whole or not at all.
  pub async fn write(&self, reference: &BuildRef, code: &str) -> Result<()> {
    let BuildRef::File(path) = reference else {
      bail!("{reference} is a link, and a build can only be written to a file");
    };
    let path = path.clone();
    let text = format!("{code}\n");
    tokio::task::spawn_blocking(move || write_file(&path, &text))
      .await
      .context("writing the file was cut short")?
  }

  /// Write `code` to `reference`, which has to be a file that does not exist
  /// yet. A new build never takes the place of one that was kept.
  pub async fn create(&self, reference: &BuildRef, code: &str) -> Result<()> {
    let BuildRef::File(path) = reference else {
      bail!("{reference} is a link, and a build can only be written to a file");
    };
    let path = path.clone();
    let text = format!("{code}\n");
    tokio::task::spawn_blocking(move || create_file(&path, &text))
      .await
      .context("writing the file was cut short")?
  }

  async fn fetch(&self, url: &Url) -> Result<String> {
    if let Some(text) = self.links.get(url) {
      return Ok(text);
    }
    let text = self.ask(url).await?;
    self.links.insert(url.clone(), text.clone());
    Ok(text)
  }

  async fn ask(&self, url: &Url) -> Result<String> {
    let mut response = self
      .client
      .get(url.clone())
      .send()
      .await
      .with_context(|| format!("could not ask {url}"))?;
    if !response.status().is_success() {
      bail!("{url} answered {}", response.status());
    }
    let mut body = Vec::new();
    while let Some(chunk) = response
      .chunk()
      .await
      .with_context(|| format!("{url} stopped answering"))?
    {
      body.extend_from_slice(&chunk);
      if body.len() > self.max_bytes {
        bail!("{url} is longer than the {} bytes accepted", self.max_bytes);
      }
    }
    String::from_utf8(body).with_context(|| format!("{url} is not text"))
  }
}

fn read_file(path: &Path, max_bytes: usize) -> Result<String> {
  let size = std::fs::metadata(path)
    .with_context(|| format!("could not find {}", path.display()))?
    .len();
  if size > u64::try_from(max_bytes).unwrap_or(u64::MAX) {
    bail!(
      "{} is {size} bytes, and at most {max_bytes} are accepted",
      path.display()
    );
  }
  std::fs::read_to_string(path)
    .with_context(|| format!("could not read {}", path.display()))
}

fn create_file(path: &Path, text: &str) -> Result<()> {
  let exists = path
    .try_exists()
    .with_context(|| format!("could not look at {}", path.display()))?;
  if exists {
    bail!(
      "{} is there already, and a new build does not replace a file. Give a \
       name that is not taken, or change that build with `modify`.",
      path.display()
    );
  }
  write_file(path, text)
}

// NOTE: written next to the file and moved over it, so a build that was kept
// is never left half written
fn write_file(path: &Path, text: &str) -> Result<()> {
  let name = path
    .file_name()
    .with_context(|| format!("{} is not a file", path.display()))?
    .to_string_lossy();
  let partial = path.with_file_name(format!(".{name}.mcp-poe-2-partial"));
  std::fs::write(&partial, text)
    .with_context(|| format!("could not write {}", partial.display()))?;
  std::fs::rename(&partial, path)
    .with_context(|| format!("could not replace {}", path.display()))
}

fn looks_like_a_page(text: &str) -> bool {
  text.trim_start().starts_with('<')
}

fn not_a_ref(text: &str) -> anyhow::Error {
  anyhow!(
    "{text} is not a build ref. A build ref is the URL of a file, like \
     file:///home/me/builds/lich.txt, or of a page that holds a PoB code, \
     like https://pobb.in/abc/raw"
  )
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_file_url_is_a_file() {
    assert_eq!(
      BuildRef::parse("file:///builds/lich.txt").unwrap(),
      BuildRef::File(PathBuf::from("/builds/lich.txt"))
    );
  }

  #[test]
  fn a_web_url_is_a_link() {
    let reference = BuildRef::parse(" https://pobb.in/abc/raw\n").unwrap();
    assert_eq!(reference.to_string(), "https://pobb.in/abc/raw");
  }

  #[test]
  fn a_path_or_a_code_is_not_a_ref() {
    for text in ["/builds/lich.txt", "eNrtV", "ftp://host/file", ""] {
      let error = BuildRef::parse(text).unwrap_err().to_string();
      assert!(error.contains("not a build ref"), "{text}: {error}");
    }
  }

  #[test]
  fn a_page_is_told_from_a_code() {
    assert!(looks_like_a_page("  <!DOCTYPE html><html>"));
    assert!(!looks_like_a_page("eNrtVG1v2zYQ"));
  }
}
