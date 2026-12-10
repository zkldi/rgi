use std::{fmt, str::FromStr};

use serde_with::{DeserializeFromStr, SerializeDisplay};

/// A player name is an indicator of who played this chart. This is a utf-8 string capped at 255 bytes.
#[derive(Debug, Clone, PartialEq, Eq, Hash, SerializeDisplay, DeserializeFromStr)]
pub struct PlayerName(String);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("player name is {0} UTF-8 bytes; maximum is 255")]
pub struct PlayerNameTooLong(pub usize);

impl PlayerName {
	pub fn new(value: &str) -> Result<Self, PlayerNameTooLong> {
		if value.len() > usize::from(u8::MAX) {
			return Err(PlayerNameTooLong(value.len()));
		}
		Ok(Self(value.to_owned()))
	}

	pub fn as_str(&self) -> &str {
		&self.0
	}
}

impl FromStr for PlayerName {
	type Err = PlayerNameTooLong;

	fn from_str(value: &str) -> Result<Self, Self::Err> {
		Self::new(value)
	}
}

impl fmt::Display for PlayerName {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.write_str(self.as_str())
	}
}

#[cfg(test)]
mod tests {
	use super::{PlayerName, PlayerNameTooLong};

	#[test]
	fn length_is_measured_in_utf8_bytes() -> Result<(), PlayerNameTooLong> {
		let name = "é".repeat(127) + "a";
		assert_eq!(PlayerName::new(&name)?.as_str(), name);
		assert_eq!(
			(name + "a").parse::<PlayerName>(),
			Err(PlayerNameTooLong(256))
		);
		assert!(PlayerName::new("").is_ok());
		Ok(())
	}
}
