//! PoB codes, the text players share to pass a build around.
//!
//! A code is the build's XML, compressed with zlib and written as base64 with
//! `-` and `_` in place of `+` and `/`. [`decode`] and [`encode`] go between
//! the two. [`inflate`] and [`deflate`] are the zlib half on its own, which
//! the engine also hands to PoB.

use std::io::{Read, Write};

use anyhow::{Context, Result, bail};
use base64::Engine as _;
use base64::alphabet;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;

/// How much of a code is accepted. Codes come from outside, so both the text
/// and what it inflates to are capped.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
  /// The longest code text, in bytes
  pub max_code_bytes: usize,
  /// The most a code may inflate to, in bytes
  pub max_inflated_bytes: usize,
}

/// Turn a PoB code into the XML of the build.
///
/// Whitespace is ignored, since codes get wrapped when pasted. Padding is
/// optional and both base64 alphabets are accepted.
///
/// ```
/// use mcp_poe_2::code::{Limits, decode, encode};
///
/// let limits = Limits {
///   max_code_bytes: 1024,
///   max_inflated_bytes: 1024,
/// };
/// let code = encode("<PathOfBuilding2/>")?;
/// assert_eq!(decode(&code, limits)?, "<PathOfBuilding2/>");
/// # Ok::<(), anyhow::Error>(())
/// ```
pub fn decode(code: &str, limits: Limits) -> Result<String> {
  let code = code
    .chars()
    .filter(|character| !character.is_whitespace())
    .map(|character| match character {
      '+' => '-',
      '/' => '_',
      other => other,
    })
    .collect::<String>();
  if code.is_empty() {
    bail!("the code is empty");
  }
  if code.len() > limits.max_code_bytes {
    bail!(
      "the code is {} bytes, and at most {} are accepted",
      code.len(),
      limits.max_code_bytes
    );
  }
  let compressed = DECODER
    .decode(&code)
    .context("the code is not base64, so it is not a PoB code")?;
  let xml = inflate(&compressed, limits.max_inflated_bytes)?;
  String::from_utf8(xml).context("the build inside the code is not UTF-8 text")
}

/// Turn the XML of a build into a PoB code.
///
/// ```
/// use mcp_poe_2::code::encode;
///
/// assert!(!encode("<PathOfBuilding2/>")?.contains('/'));
/// # Ok::<(), anyhow::Error>(())
/// ```
pub fn encode(xml: &str) -> Result<String> {
  Ok(base64::engine::general_purpose::URL_SAFE.encode(deflate(xml.as_bytes())?))
}

/// Inflate zlib data, failing when it would grow past `max_bytes`.
///
/// ```
/// use mcp_poe_2::code::{deflate, inflate};
///
/// let compressed = deflate(b"hello")?;
/// assert_eq!(inflate(&compressed, 16)?, b"hello");
/// assert!(inflate(&compressed, 3).is_err());
/// # Ok::<(), anyhow::Error>(())
/// ```
pub fn inflate(compressed: &[u8], max_bytes: usize) -> Result<Vec<u8>> {
  let one_past_the_limit = u64::try_from(max_bytes)
    .context("the inflate limit does not fit in 64 bits")?
    .saturating_add(1);
  let mut inflated = Vec::new();
  ZlibDecoder::new(compressed)
    .take(one_past_the_limit)
    .read_to_end(&mut inflated)
    .context("the code is not zlib data")?;
  if inflated.len() > max_bytes {
    bail!("the build inside the code is larger than {max_bytes} bytes");
  }
  Ok(inflated)
}

/// Compress data with zlib.
///
/// ```
/// use mcp_poe_2::code::deflate;
///
/// assert!(deflate(b"hello")?.starts_with(&[0x78]));
/// # Ok::<(), anyhow::Error>(())
/// ```
pub fn deflate(data: &[u8]) -> Result<Vec<u8>> {
  let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
  encoder.write_all(data).context("could not compress")?;
  encoder.finish().context("could not finish compressing")
}

// NOTE: players trim the `=` padding when they share codes, and PoB itself
// writes it, so the decoder takes both
const DECODER: GeneralPurpose = GeneralPurpose::new(
  &alphabet::URL_SAFE,
  GeneralPurposeConfig::new()
    .with_decode_padding_mode(DecodePaddingMode::Indifferent),
);

#[cfg(test)]
mod tests {
  use super::*;

  const LIMITS: Limits = Limits {
    max_code_bytes: 4096,
    max_inflated_bytes: 4096,
  };

  #[test]
  fn a_build_survives_the_round_trip() {
    let xml = "<PathOfBuilding2><Build level=\"1\"/></PathOfBuilding2>";
    assert_eq!(decode(&encode(xml).unwrap(), LIMITS).unwrap(), xml);
  }

  #[test]
  fn whitespace_padding_and_the_standard_alphabet_are_fine() {
    let xml = "<a>????????????????????????</a>".repeat(8);
    let code = encode(&xml).unwrap();
    let unpadded = code.trim_end_matches('=');
    let standard = unpadded.replace('-', "+").replace('_', "/");
    let wrapped = standard
      .as_bytes()
      .chunks(20)
      .map(|chunk| String::from_utf8_lossy(chunk).into_owned())
      .collect::<Vec<_>>()
      .join("\n");
    assert_eq!(decode(&wrapped, LIMITS).unwrap(), xml);
  }

  #[test]
  fn text_that_is_not_a_code_is_refused() {
    assert!(decode("", LIMITS).is_err());
    assert!(decode("not a code!", LIMITS).is_err());
    assert!(decode("aGVsbG8", LIMITS).is_err());
  }

  #[test]
  fn a_long_code_is_refused_before_it_is_read() {
    let limits = Limits {
      max_code_bytes: 8,
      ..LIMITS
    };
    let error = decode(&encode("<a/>").unwrap().repeat(4), limits);
    assert!(error.unwrap_err().to_string().contains("at most 8"));
  }

  #[test]
  fn a_code_that_inflates_too_far_is_refused() {
    let bomb = encode(&"a".repeat(100_000)).unwrap();
    let limits = Limits {
      max_code_bytes: bomb.len(),
      max_inflated_bytes: 1000,
    };
    assert!(decode(&bomb, limits).is_err());
  }
}
