#![feature(unqualified_local_imports)]

mod check;
mod eval;

use std::{
	fs,
	path::{Path, PathBuf},
};

use anyhow::Context;
use clap::Parser;

#[derive(Parser)]
#[command(
	name = "rgi",
	version,
	about = "Check and evaluate Rhythm Game Inputs (RGI) replays"
)]
enum Cli {
	#[command(about = "Check a .rgi replay and print its metadata")]
	Check {
		#[arg(value_name = "REPLAY.rgi")]
		replay: PathBuf,
		#[arg(short, long, help = "Suppress output on success")]
		quiet: bool,
		#[arg(
			short,
			long,
			value_name = "SCHEMA.json",
			help = "Validate against a local replay schema"
		)]
		schema: Option<PathBuf>,
	},
	#[command(about = "Evaluate a .rgi replay and print the result")]
	Eval {
		#[arg(value_name = "REPLAY.rgi")]
		replay: PathBuf,
		#[arg(long, value_name = "FILE")]
		chart: PathBuf,
		#[arg(long, value_name = "ENGINE.rgengine")]
		engine: PathBuf,
	},
}

fn read(path: &Path) -> anyhow::Result<Vec<u8>> {
	fs::read(path).with_context(|| format!("reading {}", path.display()))
}

fn main() -> anyhow::Result<()> {
	match Cli::parse() {
		Cli::Check {
			replay,
			quiet,
			schema,
		} => check::run(&replay, quiet, schema.as_deref()),
		Cli::Eval {
			replay,
			chart,
			engine,
		} => eval::run(&replay, &chart, &engine),
	}
}
