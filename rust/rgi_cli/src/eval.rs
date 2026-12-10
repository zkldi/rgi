use std::path::Path;

use rgi_engine::RgiEngineRuntime;

use crate::read;

pub(super) fn run(replay: &Path, chart: &Path, engine: &Path) -> anyhow::Result<()> {
	let engine = RgiEngineRuntime::new(&read(engine)?)?;
	let result = engine.eval(&read(replay)?, &read(chart)?)?;
	println!("{}", serde_json::to_string_pretty(&result)?);
	Ok(())
}
