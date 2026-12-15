//! Makes the blob of Path of Building files that the crate embeds.
//!
//! The files are not in this repository, and they are too big to be in a
//! published crate as they are, so there are two ways to get them:
//!
//! - `MCP_POE_2_POB_ARCHIVE` is the path of a gzipped tar of them, which the Nix
//!   build and the dev shell set. It is unpacked and compressed with Brotli.
//!   When `MCP_POE_2_POB_VENDOR` is set as well, the blob is also written into the
//!   package, as `pob/pob.tar.br`, to be published with the crate.
//! - Without `MCP_POE_2_POB_ARCHIVE`, the blob in the package is used. This is what a
//!   published crate does, and it needs nothing else.
//!
//! The blob is Brotli and not gzip because Cargo gzips the whole package, and
//! gzip cannot make already compressed data smaller. crates.io takes at most 10
//! MiB per crate, so the blob has to be as small as it can be made.

use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use brotli::enc::BrotliEncoderParams;
use flate2::read::GzDecoder;

fn main() -> Result<()> {
  let manifest_dir = directory("CARGO_MANIFEST_DIR")?;
  let blob = directory("OUT_DIR")?.join(BLOB);
  let vendored = manifest_dir.join(VENDORED_DIRECTORY).join(BLOB);

  directive(&format!("rerun-if-env-changed={ARCHIVE_VARIABLE}"))?;
  directive(&format!("rerun-if-env-changed={VENDOR_VARIABLE}"))?;

  match std::env::var_os(ARCHIVE_VARIABLE) {
    Some(archive) => {
      let archive = PathBuf::from(archive);
      directive(&format!("rerun-if-changed={}", archive.display()))?;
      let vendoring = std::env::var_os(VENDOR_VARIABLE).is_some();
      let release = std::env::var("PROFILE").is_ok_and(|p| p == "release");
      let quality = if vendoring || release {
        BEST_QUALITY
      } else {
        QUICK_QUALITY
      };
      pack(&archive, &blob, quality)?;
      if vendoring {
        vendor(&blob, &vendored)?;
      }
    }
    None => {
      anyhow::ensure!(
        vendored.is_file(),
        "there are no files of Path of Building to embed: set \
         {ARCHIVE_VARIABLE} to an archive of them, which docs/src/installation.md \
         says how to make, or use a published crate, which has them inside"
      );
      directive(&format!("rerun-if-changed={}", vendored.display()))?;
      fs::copy(&vendored, &blob).with_context(|| {
        format!(
          "could not copy {} to {}",
          vendored.display(),
          blob.display()
        )
      })?;
    }
  }
  Ok(())
}

fn pack(archive: &Path, blob: &Path, quality: i32) -> Result<()> {
  let archive = File::open(archive)
    .with_context(|| format!("could not open {}", archive.display()))?;
  let mut tar = GzDecoder::new(BufReader::new(archive));
  let mut blob = BufWriter::new(
    File::create(blob)
      .with_context(|| format!("could not create {}", blob.display()))?,
  );
  let params = BrotliEncoderParams {
    quality,
    lgwin: WINDOW_BITS,
    ..Default::default()
  };
  brotli::BrotliCompress(&mut tar, &mut blob, &params)
    .context("could not compress the files of Path of Building")?;
  blob.flush().context("could not write the compressed files")
}

fn vendor(blob: &Path, vendored: &Path) -> Result<()> {
  let directory = vendored
    .parent()
    .context("the vendored blob has no directory")?;
  fs::create_dir_all(directory)
    .with_context(|| format!("could not create {}", directory.display()))?;
  fs::copy(blob, vendored)
    .with_context(|| format!("could not write {}", vendored.display()))?;
  Ok(())
}

fn directory(variable: &str) -> Result<PathBuf> {
  std::env::var_os(variable)
    .map(PathBuf::from)
    .with_context(|| format!("Cargo did not set {variable}"))
}

fn directive(text: &str) -> Result<()> {
  writeln!(std::io::stdout(), "cargo::{text}")
    .context("could not tell Cargo what to do")
}

// NOTE: the path of the gzipped tar of the files, which the Nix build makes
const ARCHIVE_VARIABLE: &str = "MCP_POE_2_POB_ARCHIVE";

// NOTE: set to also write the blob into the package, for publishing
const VENDOR_VARIABLE: &str = "MCP_POE_2_POB_VENDOR";

// NOTE: the name of the blob, in the build directory and in the package
const BLOB: &str = "pob.tar.br";

// NOTE: where the package has the blob. The directory is ignored by git, and
// `include` in `Cargo.toml` is what puts it into the package.
const VENDORED_DIRECTORY: &str = "pob";

// NOTE: Brotli's slowest and smallest setting, for the blob that gets
// published and for release builds, and a fast one for everything else, which
// is only there to have something to test
const BEST_QUALITY: i32 = 11;
const QUICK_QUALITY: i32 = 5;

// NOTE: the largest window Brotli has, as a power of two (16 MiB), so that
// it finds repeats between files that are far apart in the archive
const WINDOW_BITS: i32 = 24;
