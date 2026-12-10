#![feature(unqualified_local_imports)]

mod chart;
mod judge;
mod score;
mod shuffle;

use self::chart::{Chart, LongNotes};
use self::judge::Lane;
use self::score::{Score, Windows};
use anyhow::Context;
use rgi_engine::{RgiEngine, Status};
use serde::Deserialize;
use std::marker::PhantomData;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Ruleset {
	Lr2,
	Beatoraja,
}

pub trait Profile: Default {
	const RULES: Ruleset;
}

macro_rules! profile {
	($name:ident) => {
		#[derive(Default)]
		pub struct $name;
		impl Profile for $name {
			const RULES: Ruleset = Ruleset::$name;
		}
	};
}
profile!(Lr2);
profile!(Beatoraja);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Options {
	playside: String,
	input: String,
	#[serde(default, deserialize_with = "present")]
	arrange: Option<String>,
	#[serde(default, deserialize_with = "present")]
	sran_seed: Option<u64>,
	#[serde(default)]
	branches: Vec<u32>,
	#[serde(default = "one")]
	rate: f64,
	#[serde(default)]
	remove_mines: bool,
	#[serde(default, rename = "bpmGuide")]
	_bpm_guide: bool,
	#[serde(default, rename = "constant")]
	_constant: bool,
}
fn present<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(
	d: D,
) -> anyhow::Result<Option<T>, D::Error> {
	T::deserialize(d).map(Some)
}
fn one() -> f64 {
	1.0
}
impl Options {
	fn lanes(&self) -> anyhow::Result<[usize; 8]> {
		// The arrange string lists the original key at each physical destination.
		let mut map = [7; 8];
		let arrange = self.arrange.as_deref().unwrap_or("1234567");
		anyhow::ensure!(arrange.len() == 7, "arrange needs seven keys");
		for (destination, b) in arrange.bytes().enumerate() {
			anyhow::ensure!((b'1'..=b'7').contains(&b), "invalid arranged key");
			let source = usize::from(b - b'1');
			anyhow::ensure!(map[source] == 7, "duplicate arranged key");
			map[source] = destination;
		}
		Ok(map)
	}
	fn validate(&self) -> anyhow::Result<()> {
		let hundredths = self.rate * 100.0;
		anyhow::ensure!(
			matches!(self.playside.as_str(), "p1" | "p2")
				&& matches!(self.input.as_str(), "bm" | "kb"),
			"invalid playside or input"
		);
		anyhow::ensure!(
			self.sran_seed
				.is_none_or(|s| s < 1 << 48 && self.arrange.is_none()),
			"invalid S-RAN options"
		);
		anyhow::ensure!(
			(0.5..=2.0).contains(&self.rate) && (hundredths - hundredths.round()).abs() < 1e-8,
			"invalid rate"
		);
		Ok(())
	}
}

struct Play {
	lanes: [Lane; 8],
	mines: Vec<(i64, usize, u16)>,
	mine: usize,
	keys: [bool; 11],
	windows: [Windows; 2],
	score: Score,
	end: i64,
}
impl Play {
	fn new(chart: Chart, rules: Ruleset) -> anyhow::Result<Self> {
		let mut count = 0;
		let mut end = chart.mines.last().map_or(0, |m| m.0);
		for n in chart.lanes.iter().flatten() {
			count += 1 + u32::from(chart.longs != LongNotes::Hold && n.end.is_some());
			end = end.max(n.end.unwrap_or(n.time));
		}
		let windows = [false, true].map(|scratch| Windows::for_rules(rules, chart.rank, scratch));
		let end = end
			.checked_add(
				windows
					.iter()
					.map(|w| w.late_bad.max(w.late_empty))
					.max()
					.unwrap_or_default(),
			)
			.context("chart too long")?;
		Ok(Self {
			lanes: chart
				.lanes
				.map(|notes| Lane::new(notes, rules, chart.longs)),
			mines: chart.mines,
			mine: 0,
			keys: [false; 11],
			windows,
			score: Score::for_rules(rules, count, chart.total),
			end,
		})
	}
	fn advance(&mut self, time: i64) {
		self.score.sample_before(time, self.end);
		while let Some(&(at, l, damage)) = self.mines.get(self.mine) {
			if at >= time {
				break;
			}
			if self.keys[l] || l == 7 && self.keys[8] {
				self.score.mine(f32::from(damage));
			}
			self.mine += 1;
		}
		for (i, lane) in self.lanes.iter_mut().enumerate() {
			lane.advance_hell_charge(
				time,
				self.keys[i] || (i == 7 && self.keys[8]),
				&mut self.score,
			);
			lane.expire(time, &self.windows[usize::from(i == 7)], &mut self.score);
		}
	}
}
#[derive(Default)]
pub struct BmsEngine<P: Profile> {
	play: Option<Play>,
	profile: PhantomData<P>,
}
impl<P: Profile> RgiEngine for BmsEngine<P> {
	type Error = anyhow::Error;

	fn setup(&mut self, schema: &str, chart: &[u8], opts: &[u8]) -> anyhow::Result<Status> {
		anyhow::ensure!(
			schema == "example.com/ed/7k/v2",
			"unsupported schema {schema}"
		);
		let opts: Options = serde_json::from_slice(opts)?;
		opts.validate()?;
		self.play = Some(Play::new(Chart::parse(chart, &opts, P::RULES)?, P::RULES)?);
		Ok(Status::Running)
	}
	fn on_tick(&mut self, time: i64) -> anyhow::Result<Status> {
		let p = self.play.as_mut().context("engine not initialized")?;
		p.advance(time);
		Ok(if time > p.end {
			p.score.finish_history();
			Status::Done(p.score.result())
		} else {
			Status::Running
		})
	}
	fn on_event(&mut self, time: i64, payload: &[u8]) -> anyhow::Result<Status> {
		let &[b] = payload else {
			anyhow::bail!("expected one ED input byte")
		};
		anyhow::ensure!(b < 22, "invalid ED input");
		let key = usize::from(b / 2);
		let down = b & 1 == 0;
		let p = self.play.as_mut().context("engine not initialized")?;
		p.advance(time);
		if key < 9 && p.keys[key] != down {
			let lane = &mut p.lanes[key.min(7)];
			if down {
				lane.press(time, key, &p.windows[usize::from(key >= 7)], &mut p.score);
			} else {
				lane.release(time, key, &p.windows[usize::from(key >= 7)], &mut p.score);
			}
		}
		p.keys[key] = down;
		Ok(Status::Running)
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use serde_json::{Value, json};

	fn play(chart: &[u8], opts: &Value, events: &[(i64, u8)]) -> anyhow::Result<Value> {
		let mut engine = BmsEngine::<Lr2>::default();
		engine.setup("example.com/ed/7k/v2", chart, &serde_json::to_vec(opts)?)?;
		for &(time, code) in events {
			engine.on_event(time, &[code])?;
		}
		let Status::Done(result) = engine.on_tick(20_000_000)? else {
			anyhow::bail!("expected a finished play")
		};
		Ok(result)
	}

	#[test]
	fn mines_use_held_state_and_remove_mines() -> anyhow::Result<()> {
		let chart = b"#BPM 120\n#00011:01\n#001D1:0A";
		let mut opts = json!({"playside":"p1","input":"kb"});
		for (release, expected) in [(1_999_999, 100.0), (2_000_001, 90.0)] {
			let r = play(chart, &opts, &[(0, 0), (release, 1)])?;
			assert_eq!(r["gauges"]["hard"], expected);
			assert_eq!(r["lamp"], "FULLCOMBO");
		}
		opts["removeMines"] = json!(true);
		assert_eq!(play(chart, &opts, &[(0, 0)])?["gauges"]["hard"], 100.0);
		Ok(())
	}

	#[test]
	fn combo_selection_scores_a_late_bad_and_the_next_pgreat_on_one_input() -> anyhow::Result<()> {
		let r = play(
			b"#BPM 1500\n#00011:01\n#00111:01",
			&json!({"playside":"p1","input":"bm"}),
			&[(160_000, 0)],
		)?;
		assert_eq!(r["bad"], 1);
		assert_eq!(r["pgreat"], 1);
		assert_eq!(r["poor"], 0);
		assert_eq!(r["lamp"], "HARD");
		Ok(())
	}

	#[test]
	fn validates_opts_and_applies_rate_to_padded_chart_time() -> anyhow::Result<()> {
		let opts = json!({"playside":"p1","input":"kb","rate":2});
		let r = play(b"#BPM 120\n#00011:01", &opts, &[(-500_000, 0)])?;
		assert_eq!(r["pgreat"], 1);
		for invalid in [
			json!({"arrange":"1234566"}),
			json!({"sranSeed":null}),
			json!({"arrange":"1234567","sranSeed":1}),
			json!({"rate":0.991}),
		] {
			let mut opts = opts.clone();
			for (key, v) in invalid.as_object().context("expected object")? {
				opts[key] = v.clone();
			}
			assert!(play(b"#BPM 120\n#00011:01", &opts, &[]).is_err());
		}
		Ok(())
	}
}
