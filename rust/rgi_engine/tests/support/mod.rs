use std::path::Path;
use std::process::Command;

pub(super) const REPLAY: &[u8] = include_bytes!("../../../../fixtures/lr2/replay.rgi");
pub(super) const CHART: &[u8] = include_bytes!("../../../../fixtures/lr2/chart.bms");

pub(super) fn load_engine(name: &str) -> Vec<u8> {
	let workspace = Path::new(env!("CARGO_WORKSPACE_DIR"));
	let target_dir = workspace.join("target");
	let package = format!("rgi_engine_{name}");
	let built = Command::new(env!("CARGO"))
		.current_dir(workspace)
		.args([
			"build",
			"--locked",
			"--release",
			"-p",
			&package,
			"--target",
			"wasm32-unknown-unknown",
			"--target-dir",
		])
		.arg(&target_dir)
		.status()
		.unwrap();
	assert!(built.success());
	std::fs::read(target_dir.join(format!("wasm32-unknown-unknown/release/{package}.wasm")))
		.unwrap()
}
