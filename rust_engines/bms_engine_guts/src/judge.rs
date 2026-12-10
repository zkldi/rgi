use super::Ruleset;
use super::chart::{LongNotes, Note};
use super::score::Judge::{Bad, Kbad, Poor};
use super::score::{BAD_US, Judge, Score, Windows};

pub(super) struct Lane {
	notes: Vec<Note>,
	judged: Vec<bool>,
	rules: Ruleset,
	charge: bool,
	hell: Option<HellCharge>,
	first: usize,
	active: Option<Hold>,
}
#[derive(Default)]
struct HellCharge {
	cursor: usize,
	previous: i64,
	balance: i64,
	credited_end: Option<i64>,
}
struct Hold {
	early_release: Option<(Judge, i64)>,
	key: usize,
	end: i64,
	head: Judge,
	offset: i64,
}
impl Lane {
	pub(super) fn new(notes: Vec<Note>, rules: Ruleset, longs: LongNotes) -> Self {
		Self {
			rules,
			charge: longs != LongNotes::Hold,
			hell: (longs == LongNotes::HellCharge).then(HellCharge::default),
			judged: vec![false; notes.len()],
			notes,
			first: 0,
			active: None,
		}
	}
	pub(super) fn advance_hell_charge(&mut self, time: i64, pressed: bool, score: &mut Score) {
		let Some(h) = &mut self.hell else { return };
		let previous = std::mem::replace(&mut h.previous, time);
		while let Some(n) = self.notes.get(h.cursor) {
			if n.time > time {
				break;
			}
			if let Some(end) = n.end
				&& time < end
			{
				if self.judged[h.cursor] {
					let elapsed = (time - previous.max(n.time)).max(0);
					if pressed || h.credited_end == Some(end) {
						h.balance += elapsed;
					} else {
						h.balance -= elapsed;
					}
					if h.balance > 200_000 {
						score.gauge(Judge::Great, 0.5);
						h.balance -= 200_000;
					} else if h.balance < -200_000 {
						score.gauge(Bad, 0.5);
						h.balance += 200_000;
					}
				}
				break;
			}
			h.balance = 0;
			h.cursor += 1;
		}
	}
	pub(super) fn expire(&mut self, time: i64, w: &Windows, score: &mut Score) {
		let grace = if self.charge { w.late_bad } else { 0 };
		if let Some(h) = self.active.take_if(|h| time > h.end + grace) {
			if self.charge {
				score.judge(Poor, h.end - time);
			} else {
				let (judge, offset) = h.early_release.unwrap_or((h.head, h.offset));
				score.judge(judge, offset);
			}
		}
		while let Some(n) = self.notes.get(self.first) {
			if !self.judged[self.first] {
				if time <= n.time + w.late_bad {
					break;
				}
				self.judged[self.first] = true;
				if self.charge && self.rules == Ruleset::Beatoraja && n.end.is_some() {
					score.judge(Poor, n.time - time);
				}
				score.judge(Poor, n.time - time);
			}
			self.first += 1;
		}
	}
	pub(super) fn press(&mut self, time: i64, key: usize, w: &Windows, score: &mut Score) {
		if let Some(h) = &mut self.active {
			h.early_release = None;
			if self.charge && key >= 7 && key != h.key {
				let offset = h.end - time;
				self.finish_charge(w.tail(offset), offset, score);
			}
			return;
		}
		let first = self
			.notes
			.partition_point(|n| n.time < time - w.late_bad.max(w.late_empty));
		let mut target: Option<(usize, Judge)> = None;
		for (i, n) in self.notes.iter().enumerate().skip(first) {
			let offset = n.time - time;
			if offset >= w.early_empty && offset > w.early_bad {
				break;
			}
			if let Some((old, _)) = target
				&& !self.judged[old]
				&& !(self.notes[old].time - time < -w.good_us()
					&& offset <= w.good_us()
					&& !self.judged[i])
			{
				continue;
			}
			let consumed = self.judged[i];
			let grade = if consumed { Kbad } else { w.head(offset) };
			let outside_empty = !(-w.late_empty..w.early_empty).contains(&offset);
			if grade == Kbad && outside_empty
				|| self.rules == Ruleset::Lr2
					&& !consumed && n.end.is_some()
					&& offset < -w.good_us()
			{
				target = None;
				continue;
			}
			if grade == Kbad
				&& target
					.is_some_and(|(old, _)| (self.notes[old].time - time).abs() <= offset.abs())
			{
				continue;
			}
			target = Some((i, grade));
		}
		let Some((i, j)) = target else { return };
		let offset = self.notes[i].time - time;
		if self.rules == Ruleset::Lr2 {
			self.collect_multi_bad(first, i, time, w, score);
		}
		if j == Kbad || self.charge || self.notes[i].end.is_none() {
			score.judge(j, offset);
		}
		if j == Kbad {
			return;
		}
		self.judged[i] = true;
		if let Some(end) = self.notes[i].end {
			self.active = Some(Hold {
				early_release: None,
				key,
				end,
				head: j,
				offset,
			});
		}
	}
	fn collect_multi_bad(
		&mut self,
		first: usize,
		i: usize,
		time: i64,
		w: &Windows,
		score: &mut Score,
	) {
		let offset = self.notes[i].time - time;
		// MultiBadCollector skips leading late long notes and stops at the target for a non-BAD.
		let cutoff = if self.judged[i] { -1 } else { offset };
		let stop_at_target = w.head(cutoff) != Bad || self.notes[i].end.is_some();
		let mut skip_leading_longs = true;
		for k in first..self.notes.len() {
			let n = self.notes[k];
			let gap = n.time - time;
			if gap > BAD_US || (stop_at_target && gap >= cutoff) {
				break;
			}
			if k == i || self.judged[k] || w.head(gap) != Bad {
				continue;
			}
			if skip_leading_longs && gap < cutoff && n.end.is_some() {
				continue;
			}
			skip_leading_longs = false;
			self.judged[k] = true;
			score.judge(Bad, gap);
		}
	}
	fn finish_charge(&mut self, tail: Judge, offset: i64, score: &mut Score) {
		if let Some(h) = self.active.take() {
			if let Some(hell) = &mut self.hell
				&& tail <= Judge::Good
			{
				hell.credited_end = Some(h.end);
			}
			score.judge(tail, offset);
		}
	}
	pub(super) fn release(&mut self, time: i64, key: usize, w: &Windows, score: &mut Score) {
		let Some(h) = &mut self.active else { return };
		if key != h.key {
			return;
		}
		let offset = h.end - time;
		let tail = w.tail(offset);
		if self.charge {
			if key < 7 || tail == Poor {
				self.finish_charge(tail, offset, score);
			}
			return;
		}
		let judge = h.head.max(tail.min(Bad));
		let timing = if offset.abs() >= h.offset.abs() {
			offset
		} else {
			h.offset
		};
		if self.rules == Ruleset::Beatoraja && judge < Bad && timing > 0 {
			h.early_release = Some((judge, offset));
			return;
		}
		score.judge(
			judge,
			if judge >= Bad && timing > 0 {
				offset
			} else {
				timing
			},
		);
		self.active = None;
	}
}
