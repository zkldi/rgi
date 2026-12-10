#![feature(unqualified_local_imports)]
#![allow(clippy::unwrap_used)]

#[path = "../tests/support/mod.rs"]
mod support;

use std::cell::LazyCell;
use std::hint::black_box;

use self::support::{CHART, REPLAY, load_engine};
use criterion::{Criterion, SamplingMode, criterion_group, criterion_main};
use rgi_core::Rgi;
use rgi_engine::RgiEngineRuntime;

fn lr2(c: &mut Criterion) {
	let mut group = c.benchmark_group("lr2");
	group.bench_function("decode_replay", |b| {
		b.iter(|| Rgi::from_bytes(black_box(REPLAY)).unwrap());
	});

	let fixture = LazyCell::new(|| {
		let bytes = load_engine("lr2");
		let engine = RgiEngineRuntime::new(&bytes).unwrap();
		assert_eq!(engine.eval(REPLAY, CHART).unwrap()["exscore"], 14);
		(bytes, engine)
	});
	group.sample_size(20).sampling_mode(SamplingMode::Flat);
	group.bench_function("evaluate", |b| {
		let (bytes, _) = &*fixture;
		b.iter(|| {
			RgiEngineRuntime::new(black_box(bytes.as_slice()))
				.unwrap()
				.eval(black_box(REPLAY), black_box(CHART))
				.unwrap()
		});
	});
	group.bench_function("evaluate_preloaded", |b| {
		let (_, engine) = &*fixture;
		b.iter(|| engine.eval(black_box(REPLAY), black_box(CHART)).unwrap());
	});
	group.finish();
}

criterion_group!(benches, lr2);
criterion_main!(benches);
