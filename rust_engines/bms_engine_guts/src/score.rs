use super::Ruleset;
use serde_json::{Value, json};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Judge {
	Pgreat,
	Great,
	Good,
	Bad,
	Poor,
	Kbad,
}
use self::Judge::{Bad, Good, Great, Kbad, Pgreat, Poor};

const HISTORY_SAMPLES: usize = 1000;

pub(super) struct Score {
	history: [Vec<f32>; 4],
	rules: Ruleset,
	notes: u32,
	counts: [u32; 6],
	fast: u32,
	slow: u32,
	health: [f32; 4],
	changes: [[f32; 6]; 4],
}

impl Score {
	#[allow(
		clippy::cast_possible_truncation,
		clippy::cast_precision_loss,
		clippy::suboptimal_flops
	)]
	pub(super) fn for_rules(rules: Ruleset, notes: u32, total: Option<f64>) -> Self {
		let changes = match rules {
			Ruleset::Lr2 => Self::lr2_changes(notes, total),
			Ruleset::Beatoraja => {
				let n = f64::from(notes.max(1));
				let total = total.unwrap_or_else(|| (7.605 * n / (0.01 * n + 6.5)).max(260.0));
				let gain = (total / n) as f32;
				let scale = (((2.0 * total - 320.0) / n) as f32).clamp(0.0, 0.15) / 0.15;
				[
					[gain, gain, gain * 0.5, -1.5, -4.5, -1.0],
					[gain, gain, gain * 0.5, -3.0, -6.0, -2.0],
					[0.15 * scale, 0.12 * scale, 0.03 * scale, -5.0, -10.0, -5.0],
					[0.15 * scale, 0.06 * scale, 0.0, -8.0, -16.0, -8.0],
				]
			}
		};
		Self {
			history: Default::default(),
			rules,
			notes,
			counts: [0; 6],
			fast: 0,
			slow: 0,
			health: [20.0, 20.0, 100.0, 100.0],
			changes,
		}
	}

	#[allow(
		clippy::suboptimal_flops,
		clippy::cast_precision_loss,
		clippy::cast_possible_truncation
	)]
	fn lr2_changes(notes: u32, total: Option<f64>) -> [[f32; 6]; 4] {
		let n = f64::from(notes);
		let total = total.unwrap_or_else(|| 160.0 + 0.16 * (n + (n - 400.0).clamp(0.0, 200.0)));
		let count = notes as f32;
		let by_count = match notes {
			0..=20 => 10.0,
			21..30 => 8.0 + 0.2 * (30.0 - count),
			30..60 => 5.0 + 0.2 * (60.0 - count) / 3.0,
			60..125 => 4.0 + (125.0 - count) / 65.0,
			125..250 => 3.0 + 0.008 * (250.0 - count),
			250..500 => 2.0 + 0.004 * (500.0 - count),
			500..1000 => 1.0 + 0.002 * (1000.0 - count),
			_ => 1.0,
		};
		let damage = by_count.max((10.0 / ((total / 16.0).floor() - 5.0).clamp(1.0, 10.0)) as f32);
		let gain = |factor: f32| (f64::from(factor) * total / n.max(1.0)) as f32;
		[
			[gain(1.2), gain(1.2), gain(0.6), -3.2, -4.8, -1.6],
			[gain(1.0), gain(1.0), gain(0.5), -4.0, -6.0, -2.0],
			[0.1, 0.1, 0.05, -6.0 * damage, -10.0 * damage, -2.0 * damage],
			[
				0.1,
				0.1,
				0.05,
				-12.0 * damage,
				-20.0 * damage,
				-2.0 * damage,
			],
		]
	}
	fn change(&mut self, i: usize, amount: f32) {
		let value = self.health[i];
		if value > 0.0 {
			let next = (value + amount).clamp(if i < 2 { 2.0 } else { 0.0 }, 100.0);
			self.health[i] = match self.rules {
				Ruleset::Lr2 if next < 2.0 => 0.0,
				_ => next,
			};
		}
	}
	pub(super) fn gauge(&mut self, j: Judge, rate: f32) {
		for i in 0..4 {
			let mut delta = self.changes[i][j as usize] * rate;
			if i == 2 && delta < 0.0 {
				let hp = self.health[i];
				delta *= match self.rules {
					Ruleset::Lr2 if hp < 32.0 => 0.6,
					Ruleset::Beatoraja if hp < 10.0 => 0.4,
					Ruleset::Beatoraja if hp < 20.0 => 0.5,
					Ruleset::Beatoraja if hp < 30.0 => 0.6,
					Ruleset::Beatoraja if hp < 40.0 => 0.7,
					Ruleset::Beatoraja if hp < 50.0 => 0.8,
					_ => 1.0,
				};
			}
			self.change(i, delta);
		}
	}
	pub(super) fn mine(&mut self, damage: f32) {
		for i in 0..4 {
			self.change(i, -damage);
		}
	}
	pub(super) fn judge(&mut self, j: Judge, offset: i64) {
		self.counts[j as usize] += 1;
		if j != Pgreat {
			if offset >= 0 {
				self.fast += 1;
			} else {
				self.slow += 1;
			}
		}
		self.gauge(j, 1.0);
	}
	pub(super) fn sample_before(&mut self, time: i64, end: i64) {
		if time <= 0 {
			return;
		}
		// Fill completed sample intervals with the gauge before this update.
		let scaled = u128::from(time.unsigned_abs()) * (HISTORY_SAMPLES - 1) as u128;
		let count = scaled
			.div_ceil(u128::from(end.unsigned_abs().max(1)))
			.min((HISTORY_SAMPLES - 1) as u128) as usize;
		self.fill_history(count);
	}
	fn fill_history(&mut self, count: usize) {
		for (series, value) in self.history.iter_mut().zip(self.health) {
			series.resize(count, value);
		}
	}
	pub(super) fn finish_history(&mut self) {
		self.fill_history(HISTORY_SAMPLES);
	}
	pub(super) fn result(&self) -> Value {
		let [easy, groove, hard, exhard] = self.health;
		let [pgreat, great, good, bad, poor, kbad] = self.counts;
		let exscore = 2 * pgreat + great;
		let lamp = if self.notes == 0 {
			"FAILED"
		} else if pgreat + great + good == self.notes {
			"FULLCOMBO"
		} else if exhard > 0.0 {
			"EXHARD"
		} else if hard > 0.0 {
			"HARD"
		} else if groove >= 80.0 {
			"GROOVE"
		} else if easy >= 80.0 {
			"EASY"
		} else {
			"FAILED"
		};
		json!({
			"lamp": lamp, "exscore": exscore, "notecount": self.notes,
			"percent": 50.0 * f64::from(exscore) / f64::from(self.notes.max(1)),
			"pgreat": pgreat, "great": great, "good": good, "bad": bad, "poor": poor, "kbad": kbad,
			"fast": self.fast, "slow": self.slow,
			"gauge_history": {
				"easy": self.history[0], "groove": self.history[1],
				"hard": self.history[2], "exhard": self.history[3]
			},
			"gauges": {"easy": easy, "groove": groove, "hard": hard, "exhard": exhard}
		})
	}
}

pub(super) const BAD_US: i64 = 200_000;

pub(super) struct Windows {
	head: [i64; 3],
	tail: [i64; 3],
	pub late_bad: i64,
	pub early_bad: i64,
	pub late_empty: i64,
	pub early_empty: i64,
}

impl Windows {
	pub(super) fn for_rules(rules: Ruleset, rank_percent: u32, scratch: bool) -> Self {
		match rules {
			Ruleset::Lr2 => Self::lr2(rank_percent),
			Ruleset::Beatoraja => {
				let extra = if scratch { 10_000 } else { 0 };
				let scaled = |us: i64| (us + extra) * i64::from(rank_percent) / 100;
				Self {
					head: [20_000, 60_000, 150_000].map(scaled),
					tail: [120_000, 160_000, 200_000].map(scaled),
					early_bad: scaled(220_000),
					late_bad: scaled(280_000),
					early_empty: 500_000,
					late_empty: 150_000 + extra,
				}
			}
		}
	}
	fn lr2(rank_percent: u32) -> Self {
		let rank = i64::from(rank_percent);
		let head = [
			[0, 8000, 15000, 18000, 21000],
			[0, 24000, 30000, 40000, 60000],
			[0, 40000, 60000, 100_000, 120_000],
		]
		.map(|row| {
			if rank >= 100 {
				(row[4] * rank / 100).min(BAD_US)
			} else {
				let i = usize::try_from(rank / 25).unwrap_or_default();
				row[i] + (row[i + 1] - row[i]) * (rank % 25) / 25
			}
		});
		Self {
			head,
			tail: [head[2]; 3],
			late_bad: BAD_US,
			early_bad: BAD_US,
			late_empty: 0,
			early_empty: 1_000_000,
		}
	}
	pub(super) fn good_us(&self) -> i64 {
		self.head[2]
	}
	fn grade(&self, offset: i64, widths: [i64; 3], outside: Judge) -> Judge {
		let gap = offset.abs();
		if gap <= widths[0] {
			Pgreat
		} else if gap <= widths[1] {
			Great
		} else if gap <= widths[2] {
			Good
		} else if (-self.late_bad..=self.early_bad).contains(&offset) {
			Bad
		} else {
			outside
		}
	}
	pub(super) fn head(&self, offset: i64) -> Judge {
		self.grade(offset, self.head, Kbad)
	}
	pub(super) fn tail(&self, offset: i64) -> Judge {
		self.grade(offset, self.tail, Poor)
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn all_lamps_use_the_strongest_qualifying_gauge() {
		for (misses, total, expected) in [
			(0, 100.0, "FULLCOMBO"),
			(1, 300.0, "EXHARD"),
			(2, 300.0, "HARD"),
			(32, 200.0, "GROOVE"),
			(32, 100.0, "EASY"),
			(100, 100.0, "FAILED"),
		] {
			let mut s = Score::for_rules(Ruleset::Lr2, 100, Some(total));
			for _ in 0..misses {
				s.judge(Poor, -200_001);
			}
			for _ in misses..100 {
				s.judge(Pgreat, 0);
			}
			assert_eq!(s.result()["lamp"], expected);
		}
	}
	#[test]
	fn normal_windows_are_inclusive_to_the_microsecond() {
		let w = Windows::lr2(75);
		for sign in [-1, 1] {
			for (offset, judge) in [
				(18_000, Pgreat),
				(18_001, Great),
				(40_000, Great),
				(40_001, Good),
				(100_000, Good),
				(100_001, Bad),
				(200_000, Bad),
				(200_001, Kbad),
			] {
				assert!(w.head(offset * sign) == judge);
			}
		}
	}
	#[test]
	fn beatoraja_scales_head_and_release_windows_separately() {
		for (scratch, pg, early, late) in [
			(false, 15_000, 165_000, 210_000),
			(true, 22_500, 172_500, 217_500),
		] {
			let w = Windows::for_rules(Ruleset::Beatoraja, 75, scratch);
			assert!(w.head(-pg) == Pgreat && w.head(pg + 1) == Great);
			assert!(w.head(early) == Bad && w.head(early + 1) == Kbad);
			assert!(w.head(-late) == Bad && w.head(-late - 1) == Kbad);
			assert!(w.tail(90_000) == Pgreat && w.head(90_000) == Good);
		}
	}
}
