use std::path::Path;

use anyhow::Context;
use rgi_core::{Rgi, RgiSchema};
use serde_json::Value;

use crate::read;

pub(super) fn run(path: &Path, quiet: bool, schema_path: Option<&Path>) -> anyhow::Result<()> {
	let replay = Rgi::from_bytes(&read(path)?)
		.with_context(|| format!("invalid replay {}", path.display()))?;
	if let Some(path) = schema_path {
		let schema: RgiSchema = serde_json::from_slice(&read(path)?)
			.with_context(|| format!("invalid replay schema {}", path.display()))?;
		validate(&replay, &schema)
			.with_context(|| format!("checking against {}", path.display()))?;
	}
	if !quiet {
		println!("{}", serde_json::to_string_pretty(replay.metadata())?);
	}
	Ok(())
}

fn validate(replay: &Rgi, schema: &RgiSchema) -> anyhow::Result<()> {
	let meta = replay.metadata();
	for (field, definition, value) in [
		("opts", &schema.opts, &meta.opts),
		("visual", &schema.visual, &meta.visual),
	] {
		let validator = jsonschema::validator_for(definition.as_value())
			.with_context(|| format!("invalid {field} schema"))?;
		validator
			.validate(value)
			.map_err(|error| anyhow::anyhow!("{field}{}: {error}", error.instance_path()))?;
	}
	let payload =
		jsonschema::validator_for(schema.payload.as_value()).context("invalid payload schema")?;
	for (index, event) in replay.events().enumerate() {
		let value = Value::from(event.payload);
		payload.validate(&value).map_err(|error| {
			anyhow::anyhow!(
				"event {} payload{}: {error}",
				index + 1,
				error.instance_path()
			)
		})?;
	}
	Ok(())
}
