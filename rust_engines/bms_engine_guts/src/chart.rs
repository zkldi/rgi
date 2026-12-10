use std::collections::HashMap;

use super::shuffle::Shuffle;
use super::{Options, Ruleset};
use anyhow::{Context, bail};

#[derive(Clone, Copy)]
pub(super) struct Note {
	pub time: i64,
	pub end: Option<i64>,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum LongNotes {
	Hold,
	Charge,
	HellCharge,
}
pub(super) struct Chart {
	pub lanes: [Vec<Note>; 8],
	pub mines: Vec<(i64, usize, u16)>,
	pub rank: u32,
	pub total: Option<f64>,
	pub longs: LongNotes,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Cell {
	Empty,
	Hidden,
	Tap,
	Toggle,
	Head,
	Tail,
	Marker,
	Mine(u16),
}
struct Row {
	time: i64,
	cells: [Cell; 8],
}

fn object(bytes: &[u8], base: u16) -> anyhow::Result<u16> {
	anyhow::ensure!(bytes.len() == 2, "expected a two-character BMS object");
	let mut value = 0;
	for &c in bytes {
		let digit = match c {
			b'0'..=b'9' => c - b'0',
			b'A'..=b'Z' => c - b'A' + 10,
			b'a'..=b'z' => c - b'a' + if base == 62 { 36 } else { 10 },
			_ => bail!("invalid BMS object"),
		};
		anyhow::ensure!(
			u16::from(digit) < base,
			"invalid BMS object for base {base}"
		);
		value = value * base + u16::from(digit);
	}
	Ok(value)
}
fn positive(value: &str) -> anyhow::Result<f64> {
	let number: f64 = value.parse()?;
	anyhow::ensure!(
		number.is_finite() && number > 0.0,
		"expected a positive BMS timing value"
	);
	Ok(number)
}
fn lane(channel: u8) -> Option<usize> {
	match channel {
		b'1'..=b'5' => Some(usize::from(channel - b'1')),
		b'6' => Some(7),
		b'8' => Some(5),
		b'9' => Some(6),
		_ => None,
	}
}

impl Chart {
	#[allow(clippy::cast_possible_truncation, clippy::suboptimal_flops)]
	pub(super) fn parse(bytes: &[u8], opts: &Options, rules: Ruleset) -> anyhow::Result<Self> {
		let mut chart = Self {
			lanes: Default::default(),
			mines: Vec::new(),
			rank: 75,
			total: None,
			longs: LongNotes::Hold,
		};
		let mut bpm = None;
		let mut tempos = HashMap::new();
		let mut stops = HashMap::new();
		let mut lengths = [1.0; 1000];
		let mut events = Vec::new();
		let mut base = 36;
		let mut lnobj = None;
		let mut choices = opts.branches.iter();
		let mut randoms = Vec::new();
		let mut conditions = Vec::new();
		for raw in bytes
			.strip_prefix(&[0xef, 0xbb, 0xbf])
			.unwrap_or(bytes)
			.split(|&c| c == b'\n')
		{
			// Scoring directives are ASCII even in Shift-JIS chart files.
			let Some(line) = raw.trim_ascii().strip_prefix(b"#") else {
				continue;
			};
			if line.first().is_some_and(u8::is_ascii_digit) {
				if conditions.contains(&false) {
					continue;
				}
				anyhow::ensure!(line.get(5) == Some(&b':'), "invalid BMS measure line");
				let measure: usize = std::str::from_utf8(&line[..3])?.parse()?;
				anyhow::ensure!(measure < lengths.len(), "invalid measure");
				let ch = [line[3].to_ascii_uppercase(), line[4].to_ascii_uppercase()];
				let data = line[6..].trim_ascii();
				if ch == *b"02" {
					lengths[measure] = positive(std::str::from_utf8(data)?)?;
					continue;
				}
				if matches!(ch[0], b'2' | b'4' | b'6' | b'E') && lane(ch[1]).is_some() {
					bail!("double-play BMS chart");
				}
				if !(matches!(&ch, b"03" | b"08" | b"09")
					|| matches!(ch[0], b'1' | b'3' | b'5' | b'D') && lane(ch[1]).is_some())
				{
					continue;
				}
				anyhow::ensure!(data.len() % 2 == 0, "incomplete BMS object");
				let slots = u32::try_from(data.len() / 2)?;
				for (i, pair) in data.as_chunks::<2>().0.iter().enumerate() {
					if pair == b"00" {
						continue;
					}
					let radix = if ch == *b"03" {
						16
					} else if ch[0] == b'D' {
						36
					} else {
						base
					};
					events.push((
						measure,
						f64::from(u32::try_from(i)?) / f64::from(slots),
						ch,
						object(pair, radix)?,
					));
				}
				continue;
			}
			let split = line
				.iter()
				.position(u8::is_ascii_whitespace)
				.unwrap_or(line.len());
			let name = line[..split].to_ascii_uppercase();
			let arg = || std::str::from_utf8(line[split..].trim_ascii());
			match name.as_slice() {
				b"RANDOM" => {
					let n = arg()?.parse::<u32>()?;
					let choice = *choices.next().context("missing #RANDOM branch")?;
					anyhow::ensure!((1..=n).contains(&choice), "invalid #RANDOM branch");
					randoms.push(choice);
				}
				b"SETRANDOM" => randoms.push(arg()?.parse()?),
				b"IF" => conditions.push(
					*randoms.last().context("#IF without #RANDOM")? == arg()?.parse::<u32>()?,
				),
				b"ELSE" => {
					let v = conditions.last_mut().context("#ELSE without #IF")?;
					*v = !*v;
				}
				b"ENDIF" => {
					conditions.pop().context("#ENDIF without #IF")?;
				}
				b"ENDRANDOM" => {
					randoms.pop().context("unmatched #ENDRANDOM")?;
				}
				_ if conditions.contains(&false) => {}
				b"BPM" => bpm = Some(positive(arg()?)?),
				b"RANK" => {
					chart.rank = match arg()?.parse::<i32>()? {
						0 => 25,
						1 => 50,
						3 => 100,
						4 if rules == Ruleset::Beatoraja => 125,
						_ => 75,
					}
				}
				b"LNMODE" if rules == Ruleset::Beatoraja => {
					chart.longs = match arg()?.parse::<u8>()? {
						3 => LongNotes::HellCharge,
						2 => LongNotes::Charge,
						0..=1 => LongNotes::Hold,
						mode => bail!("unsupported long-note mode {mode}"),
					};
				}
				b"DEFEXRANK" => {
					let r = arg()?.parse::<u32>()?;
					if r > 0 {
						chart.rank = r.saturating_mul(75) / 100;
					}
				}
				b"TOTAL" => {
					let n = arg()?.parse::<f64>()?;
					anyhow::ensure!(n.is_finite(), "invalid #TOTAL");
					chart.total = (n > 0.0).then_some(n);
				}
				b"BASE" => {
					base = arg()?.parse()?;
					anyhow::ensure!(matches!(base, 36 | 62), "unsupported BMS base");
				}
				b"LNOBJ" => lnobj = Some(object(arg()?.as_bytes(), base)?),
				b"PLAYER" => anyhow::ensure!(arg()? == "1", "expected a single-play chart"),
				b"ELSEIF" | b"SWITCH" | b"STP" => bail!(
					"unsupported BMS directive #{}",
					String::from_utf8_lossy(&name)
				),
				key if key.len() == 5 && key.starts_with(b"BPM") => {
					tempos.insert(object(&line[3..5], base)?, positive(arg()?)?);
				}
				key if key.len() == 6 && key.starts_with(b"STOP") => {
					let stop = arg()?.parse::<f64>()?;
					anyhow::ensure!(stop.is_finite() && stop >= 0.0, "invalid #STOP");
					stops.insert(object(&line[4..6], base)?, stop);
				}
				_ => {}
			}
		}
		anyhow::ensure!(
			conditions.is_empty() && choices.next().is_none(),
			"unmatched BMS branches"
		);
		let mut bpm = bpm.context("missing #BPM")?;
		let mut elapsed = 0.0;
		let mut prev = 0.0;
		let mut measure_starts = [0.0; 1000];
		for i in 1..1000 {
			measure_starts[i] = measure_starts[i - 1] + lengths[i - 1];
		}
		events.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)));
		let mut rows = Vec::new();
		for group in events.chunk_by(|a, b| a.0 == b.0 && a.1.total_cmp(&b.1).is_eq()) {
			let (m, f, _, _) = group[0];
			let position = measure_starts[m] + lengths[m] * f;
			elapsed += (position - prev) * 240_000_000.0 / bpm;
			prev = position;
			let time = elapsed;
			anyhow::ensure!(time.is_finite() && time < 9.0e18, "BMS timestamp overflow");
			let mut cells = [Cell::Empty; 8];
			let mut stop = 0.0;
			for &(_, _, ch, val) in group {
				match &ch {
					b"03" => bpm = f64::from(val),
					b"08" => bpm = *tempos.get(&val).context("undefined extended BPM")?,
					b"09" => stop = *stops.get(&val).context("undefined STOP")?,
					_ => {
						let cell = &mut cells[lane(ch[1]).context("invalid BMS lane")?];
						match ch[0] {
							b'3' if *cell == Cell::Empty => *cell = Cell::Hidden,
							b'1' => {
								*cell = if Some(val) == lnobj {
									Cell::Marker
								} else {
									Cell::Tap
								}
							}
							b'5' => *cell = Cell::Toggle,
							b'D' if matches!(cell, Cell::Empty | Cell::Hidden) => {
								*cell = Cell::Mine(val);
							}
							_ => {}
						}
					}
				}
			}
			elapsed += (stop * 1_250_000.0 / bpm).trunc();
			if cells != [Cell::Empty; 8] {
				rows.push(Row {
					time: time as i64,
					cells,
				});
			}
		}
		// ED pads the chart before applying rate. Its key log subtracts the original margin.
		let margin = rows
			.iter()
			.find(|r| {
				r.cells
					.iter()
					.any(|c| !matches!(c, Cell::Empty | Cell::Hidden))
			})
			.map_or(0, |r| (1000 - r.time / 1000).max(0) * 1000);
		for row in &mut rows {
			if opts.rate.to_bits() != 1.0_f64.to_bits() {
				#[allow(clippy::cast_precision_loss)]
				let scaled = (row.time + margin) as f32 / opts.rate as f32;
				row.time = (scaled as i64)
					.checked_sub(margin)
					.context("rate-adjusted time overflow")?;
			}
			if opts.remove_mines {
				for cell in &mut row.cells {
					if matches!(cell, Cell::Mine(_)) {
						*cell = Cell::Empty;
					}
				}
			}
		}
		let mut toggle = [None; 8];
		let mut last_tap: [Option<usize>; 8] = [None; 8];
		for i in 0..rows.len() {
			for l in 0..8 {
				match rows[i].cells[l] {
					Cell::Tap => last_tap[l] = Some(i),
					Cell::Marker => {
						let start = last_tap[l].take().context("unpaired #LNOBJ")?;
						rows[start].cells[l] = Cell::Head;
						rows[i].cells[l] = Cell::Tail;
					}
					Cell::Toggle => {
						last_tap[l] = None;
						rows[i].cells[l] = if toggle[l].take().is_some() {
							Cell::Tail
						} else {
							toggle[l] = Some(i);
							Cell::Head
						};
					}
					_ => {}
				}
			}
		}
		anyhow::ensure!(
			toggle.iter().all(Option::is_none),
			"unterminated BMS long note"
		);
		let mut shuffle = opts.sran_seed.map(Shuffle::new);
		let arrange = opts.lanes()?;
		let mut held: [Option<usize>; 8] = [None; 8];
		for row in rows.into_iter().filter(|r| r.cells != [Cell::Empty; 8]) {
			let map = shuffle
				.as_mut()
				.map_or(arrange, |s| s.map(&row.cells, row.time + margin));
			for (source, cell) in row.cells.into_iter().enumerate() {
				let l = map[source];
				match cell {
					Cell::Head | Cell::Tap => {
						anyhow::ensure!(held[l].is_none(), "overlapping long note");
						if cell == Cell::Head {
							held[l] = Some(chart.lanes[l].len());
						}
						chart.lanes[l].push(Note {
							time: row.time,
							end: None,
						});
					}
					Cell::Tail => {
						let i = held[l].take().context("unpaired long-note tail")?;
						chart.lanes[l][i].end = Some(row.time);
					}
					Cell::Mine(damage) => chart.mines.push((row.time, l, damage)),
					_ => {}
				}
			}
		}
		Ok(chart)
	}
}
