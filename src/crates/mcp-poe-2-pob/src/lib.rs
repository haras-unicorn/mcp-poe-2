//! The files that a headless Path of Building reads, packed into the crate.
//!
//! The crate has them as one tar archive, compressed with Brotli and embedded
//! in the binary. Where they come from is in `build.rs`: the Nix build and the
//! dev shell point `MCP_POE_2_POB_ARCHIVE` at an archive, and a published crate has
//! the blob packed beforehand.

use std::io::Read;

/// The files as a tar archive, decompressed while it is read
#[must_use]
pub fn tar() -> impl Read {
  brotli::Decompressor::new(BLOB, BUFFER_SIZE)
}

// NOTE: made by `build.rs` in the build directory, which is where Cargo wants
// generated files to go
const BLOB: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/pob.tar.br"));

// NOTE: how much of the blob the decompressor takes at a time, a size that is
// the decompressor's own to tune and no one else's
const BUFFER_SIZE: usize = 65_536;

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn the_archive_starts_with_the_manifest_of_path_of_building() {
    let mut header = [0_u8; 512];
    tar().read_exact(&mut header).unwrap();
    assert!(String::from_utf8_lossy(&header).contains("manifest.xml"));
  }
}
