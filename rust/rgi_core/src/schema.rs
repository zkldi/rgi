use std::{fmt, str::FromStr};

use schemars::Schema;
use serde::{Deserialize, Serialize};
use serde_with::{DeserializeFromStr, SerializeDisplay};

use crate::error::SchemaIdError;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RgiSchema {
	pub payload: Schema,
	pub opts: Schema,
	pub visual: Schema,
}

/// An opaque RGI schema identifier, preserved verbatim.
#[derive(Debug, Clone, PartialEq, Eq, Hash, SerializeDisplay, DeserializeFromStr)]
pub struct RgiSchemaId(String);

impl RgiSchemaId {
	pub fn new(value: &str) -> Result<Self, SchemaIdError> {
		if value.is_empty() || value.len() > usize::from(u8::MAX) {
			return Err(SchemaIdError);
		}
		Ok(Self(value.to_owned()))
	}

	pub fn as_str(&self) -> &str {
		self.0.as_str()
	}
}

impl fmt::Display for RgiSchemaId {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.write_str(self.as_str())
	}
}

impl FromStr for RgiSchemaId {
	type Err = SchemaIdError;

	fn from_str(value: &str) -> Result<Self, SchemaIdError> {
		Self::new(value)
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use serde_json::json;

	#[test]
	fn identifier_roundtrips_verbatim() -> serde_json::Result<()> {
		for value in [
			"example.com/ed/7k/v2",
			"https://example.com/foo",
			" 雪 @/\0 ",
		] {
			let id: RgiSchemaId = serde_json::from_value(json!(value))?;
			assert_eq!(id.as_str(), value);
			assert_eq!(serde_json::to_value(id)?, json!(value));
		}
		Ok(())
	}

	#[test]
	fn identifier_fits_the_length_prefix() {
		assert!(RgiSchemaId::new("").is_err());
		let value = "雪".repeat(85);
		assert!(RgiSchemaId::new(&value).is_ok());
		assert!(RgiSchemaId::new(&(value + "a")).is_err());
	}

	#[test]
	fn endpoint_defines_payload_and_options_schemas() -> serde_json::Result<()> {
		let ed: serde_json::Value =
			serde_json::from_str(include_str!("../../../schemas/example.com/ed/7k/v2.json"))?;

		// roundtrips
		let schema: RgiSchema = serde_json::from_value(ed.clone())?;
		assert_eq!(serde_json::to_value(schema)?, ed);

		// rejects invalid stuff
		for invalid in [
			json!({"opts": true, "visual": true}),
			json!({"payload": null, "opts": true, "visual": true}),
			json!({"payload": true, "opts": true}),
			json!({"payload": true, "opts": true, "visual": 42}),
		] {
			assert!(serde_json::from_value::<RgiSchema>(invalid).is_err());
		}
		Ok(())
	}
}
