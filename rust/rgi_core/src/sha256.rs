use std::fmt::{Debug, Display};
use std::fs::File;
use std::io;
use std::path::Path;
use std::str::FromStr;

use serde_with::{DeserializeFromStr, SerializeDisplay};
use sha2::Digest;

pub const SHA256_BYTES: usize = 32;

// taken from backbeat (lol)
#[derive(
	PartialEq, Eq, PartialOrd, Ord, Clone, Copy, Hash, SerializeDisplay, DeserializeFromStr,
)]
pub struct Sha256([u8; SHA256_BYTES]);

impl Debug for Sha256 {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		f.debug_tuple("Sha256").field(&hex::encode(self.0)).finish()
	}
}

#[derive(thiserror::Error, Debug, Clone, Copy, PartialEq, Eq)]
#[error("expected a lowercase sha256 checksum")]
pub struct ParseSha256Error;

impl From<[u8; SHA256_BYTES]> for Sha256 {
	fn from(value: [u8; SHA256_BYTES]) -> Self {
		Self(value)
	}
}

impl FromStr for Sha256 {
	type Err = ParseSha256Error;

	fn from_str(s: &str) -> Result<Self, Self::Err> {
		if s.bytes().any(|byte| byte.is_ascii_uppercase()) {
			return Err(ParseSha256Error);
		}
		let mut bytes = [0; SHA256_BYTES];
		hex::decode_to_slice(s, &mut bytes).map_err(|_| ParseSha256Error)?;
		Ok(Self(bytes))
	}
}

impl Display for Sha256 {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		f.write_str(&hex::encode(self.0))
	}
}

impl Sha256 {
	pub const fn null() -> Self {
		Self([0; SHA256_BYTES])
	}

	pub fn checksum_data(mut content: impl io::Read) -> io::Result<Self> {
		let mut hasher = sha2::Sha256::new();

		io::copy(&mut content, &mut hasher)?;

		Ok(Self(hasher.finalize().into()))
	}

	pub fn checksum_bytes(bytes: &[u8]) -> Self {
		Self(sha2::Sha256::digest(bytes).into())
	}

	pub fn open_and_checksum(path: impl AsRef<Path>) -> io::Result<Self> {
		let file = File::open(path)?;

		Self::checksum_data(file)
	}

	pub const fn as_bytes(&self) -> &[u8; SHA256_BYTES] {
		&self.0
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn serde_requires_canonical_hex() -> serde_json::Result<()> {
		let hex = "0123456789abcdef".repeat(4);
		let hash: Sha256 = serde_json::from_value(serde_json::json!(hex))?;
		assert_eq!(hash.as_bytes()[..8], [1, 35, 69, 103, 137, 171, 205, 239]);
		assert_eq!(serde_json::to_value(hash)?, hex);
		for invalid in [hex.to_uppercase(), hex[..62].to_owned(), "gg".repeat(32)] {
			assert!(serde_json::from_value::<Sha256>(serde_json::json!(invalid)).is_err());
		}
		Ok(())
	}
}
