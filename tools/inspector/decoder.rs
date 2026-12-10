#![feature(unqualified_local_imports)]

use std::cell::RefCell;

use rgi_core::{Rgi, read_uleb128_u64, write_uleb128_u64, write_uleb128_zigzag_i64};

const STRIDE: usize = 256;

// A fresh Wasm instance owns one replay. Keep the 64-bit arithmetic here so
// JavaScript can display exact decimal values beyond its safe integer range.
thread_local! {
	static BUFFER: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
	static CHECKPOINT_TIMES: RefCell<Vec<i64>> = const { RefCell::new(Vec::new()) };
	static TEXT: RefCell<String> = const { RefCell::new(String::new()) };
}

#[unsafe(no_mangle)]
pub extern "C" fn reserve(len: u32) -> *mut u8 {
	BUFFER.with_borrow_mut(|bytes| {
		bytes.resize(len as usize, 0);
		bytes.as_mut_ptr()
	})
}

#[unsafe(no_mangle)]
pub extern "C" fn decode() -> u32 {
	BUFFER.with_borrow_mut(|bytes| match Rgi::from_bytes(bytes) {
		Ok(replay) => {
			CHECKPOINT_TIMES.with_borrow_mut(|times| {
				*times = replay
					.events()
					.step_by(STRIDE)
					.map(|e| e.time_us.0)
					.collect();
			});
			TEXT.with_borrow_mut(|s| *s = replay.metadata().recorded_at_unix_secs.to_string());
			bytes.clear();
			let mut events = replay.events();
			if let Some(first) = events.next() {
				let mut time = first.time_us.0;
				write_uleb128_zigzag_i64(&mut *bytes, time).expect("writing to Vec");
				for event in events {
					let delta = event.time_us.0.abs_diff(time);
					write_uleb128_u64(&mut *bytes, delta).expect("writing to Vec");
					time = event.time_us.0;
				}
			}
			for event in replay.events() {
				write_uleb128_u64(&mut *bytes, event.payload).expect("writing to Vec");
			}
			1
		}
		Err(error) => {
			*bytes = format!("{error:#}").into_bytes();
			0
		}
	})
}

#[unsafe(no_mangle)]
pub extern "C" fn checkpoint_stride() -> usize {
	STRIDE
}

#[unsafe(no_mangle)]
pub extern "C" fn event_page(start: usize, count: usize, t: usize, p: usize) {
	let block = start / STRIDE;
	let mut time = CHECKPOINT_TIMES.with_borrow(|times| times[block]);
	BUFFER.with_borrow(|body| {
		let mut times = &body[t..];
		let mut payloads = &body[p..];
		let mut page = Vec::with_capacity(count);
		for i in block * STRIDE..start + count {
			let t = body.len() - times.len();
			let p = body.len() - payloads.len();
			let word = read_uleb128_u64(&mut times).expect("validated timestamp");
			let code = read_uleb128_u64(&mut payloads).expect("validated payload");
			if i != block * STRIDE {
				time = time
					.checked_add_unsigned(word)
					.expect("validated timestamp");
			}
			if i >= start {
				let stamp = if i == 0 {
					time.to_string()
				} else {
					word.to_string()
				};
				page.push(serde_json::json!({
					"i": i, "t": t, "p": p, "tEnd": body.len() - times.len(),
					"pEnd": body.len() - payloads.len(), "word": word.to_string(),
					"stamp": stamp, "time": time.to_string(), "code": code.to_string()
				}));
			}
		}
		TEXT.with_borrow_mut(|s| *s = serde_json::to_string(&page).expect("event page JSON"));
	});
}

#[unsafe(no_mangle)]
pub extern "C" fn text_ptr() -> *const u8 {
	TEXT.with_borrow(|s| s.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn text_len() -> usize {
	TEXT.with_borrow(String::len)
}

#[unsafe(no_mangle)]
pub extern "C" fn output_ptr() -> *const u8 {
	BUFFER.with_borrow(|bytes| bytes.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn output_len() -> usize {
	BUFFER.with_borrow(Vec::len)
}
