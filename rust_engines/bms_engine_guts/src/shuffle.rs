use super::chart::Cell;

// Endless Dream's SRandomizer uses java.util.Random.nextInt(bound).
pub(super) struct Shuffle {
	seed: u64,
	last: [i64; 7],
	sources: Vec<usize>,
	targets: Vec<usize>,
	locks: [Option<usize>; 7],
}
impl Shuffle {
	const MULT: u64 = 0x0005_deec_e66d;
	const MASK: u64 = (1 << 48) - 1;
	pub(super) fn new(seed: u64) -> Self {
		Self {
			seed: (seed ^ Self::MULT) & Self::MASK,
			last: [-10000; 7],
			sources: (0..7).collect(),
			targets: (0..7).collect(),
			locks: [None; 7],
		}
	}
	fn index(&mut self, len: usize) -> usize {
		loop {
			self.seed = self.seed.wrapping_mul(Self::MULT).wrapping_add(11) & Self::MASK;
			let bits = self.seed >> 17;
			let n = len as u64;
			let value = if n.is_power_of_two() {
				(bits * n) >> 31
			} else {
				let r = bits % n;
				if bits - r + n > 1 << 31 {
					continue;
				}
				r
			};
			return usize::try_from(value).unwrap_or_default();
		}
	}
	pub(super) fn map(&mut self, cells: &[Cell; 8], time: i64) -> [usize; 8] {
		let ms = time / 1000;
		let (mut primary, mut backup): (Vec<_>, Vec<_>) = self
			.targets
			.iter()
			.copied()
			.partition(|&l| ms - self.last[l] > 40);
		let (notes, empty): (Vec<_>, Vec<_>) = self
			.sources
			.iter()
			.copied()
			.partition(|&l| matches!(cells[l], Cell::Tap | Cell::Head));
		let mut map = std::array::from_fn(|i| i);
		for src in notes {
			let target = if primary.is_empty() {
				let oldest = backup
					.iter()
					.map(|&l| self.last[l])
					.min()
					.unwrap_or_default();
				let tied: Vec<_> = (0..backup.len())
					.filter(|&i| self.last[backup[i]] == oldest)
					.collect();
				let i = tied[self.index(tied.len())];
				backup.remove(i)
			} else {
				primary.remove(self.index(primary.len()))
			};
			map[src] = target;
			self.last[target] = ms;
		}
		primary.extend(backup);
		for src in empty {
			map[src] = primary.remove(self.index(primary.len()));
		}
		for src in 0..7 {
			if let Some(target) = self.locks[src] {
				map[src] = target;
				if cells[src] == Cell::Tail {
					self.locks[src] = None;
					self.sources.push(src);
					self.targets.push(target);
				}
			} else if cells[src] == Cell::Head {
				self.locks[src] = Some(map[src]);
				self.sources.retain(|&x| x != src);
				self.targets.retain(|&x| x != map[src]);
			}
		}
		map
	}
}
