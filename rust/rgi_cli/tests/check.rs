#![feature(unqualified_local_imports)]

#[cfg(test)]
mod tests {
	use std::process::{Command, Output};

	use serde_json::{Value, json};

	const REPLAY: &str = "fixtures/lr2/replay.rgi";
	const SCHEMA: &str = "schemas/example.com/ed/7k/v2.json";

	fn check(args: &[&str]) -> std::io::Result<Output> {
		Command::new(env!("CARGO_BIN_EXE_rgi"))
			.current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
			.arg("check")
			.args(args)
			.output()
	}

	#[test]
	fn prints_replay_metadata() -> anyhow::Result<()> {
		let output = check(&[REPLAY])?;
		assert!(output.status.success());
		assert!(output.stderr.is_empty());
		assert_eq!(
			serde_json::from_slice::<Value>(&output.stdout)?,
			json!({
				"chart_id": "6652bf6de5b748ff87fd9bd884e26b7540277837a898bc49d851ea963a4680fa",
				"replay_cksum": "3854d45ec8188404b63f6e9a7b89ae5ba0439fade2d0cbad1bdb22365b81db13",
				"player": "Synthetic",
				"recorded_at_unix_secs": 0,
				"inputs": 14,
				"schema_id": "example.com/ed/7k/v2",
				"opts": {"playside": "p1", "input": "kb", "sranSeed": 42},
				"visual": {}
			})
		);
		Ok(())
	}

	#[test]
	fn quiet_still_validates_the_replay_and_schema() -> anyhow::Result<()> {
		let valid = check(&["-q", REPLAY, "-s", SCHEMA])?;
		assert!(
			valid.status.success(),
			"{}",
			String::from_utf8_lossy(&valid.stderr)
		);
		assert!(valid.stdout.is_empty() && valid.stderr.is_empty());

		for (args, expected) in [
			(vec!["--quiet", "fixtures/lr2/chart.bms"], "replay header"),
			(
				vec!["--quiet", "fixtures/replay.rgi", "--schema", SCHEMA],
				"opts",
			),
		] {
			let invalid = check(&args)?;
			assert!(!invalid.status.success());
			assert!(invalid.stdout.is_empty());
			assert!(String::from_utf8(invalid.stderr)?.contains(expected));
		}
		Ok(())
	}
}
