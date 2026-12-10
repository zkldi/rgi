use std::io::BufRead;

use super::limits::{MAX_PAYLOAD_BYTES, MAX_TIMESTAMP_BYTES, ZipBombLimit};
use crate::error::EventError;
use crate::ints::{
	IMicroseconds, read_uleb128_u64, read_uleb128_zigzag_i64, write_uleb128_u64,
	write_uleb128_zigzag_i64,
};
use brotli::{BrotliDecompressStream, BrotliResult, BrotliState, enc::StandardAlloc};

/// An event is something that occurs in microseconds. Games have 64 bits to work with to encode an event,
/// which ought to be enough.
///
/// Events are encoded in "LEB128" format, which is basically continuation bytes for integers. That means that
/// values are encoded with only the bytes they need to be, which saves tons of space and allows us to support 8bytes
/// without bloating the format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Event {
	pub time_us: IMicroseconds,
	pub payload: u64,
}

// decode the rgi encoded events into vec<event>
pub(super) fn decode(
	data: impl BufRead,
	count: u32,
	limits: ZipBombLimit,
) -> Result<Vec<Event>, EventError> {
	let count = usize::try_from(count).map_err(|_| EventError::BodyTooLarge {
		max_bytes: limits.max_bytes,
	})?;
	if count > limits.max_bytes / 2 {
		return Err(EventError::BodyTooLarge {
			max_bytes: limits.max_bytes,
		});
	}
	let max_body_bytes = limits
		.max_bytes
		.min(count.saturating_mul(MAX_TIMESTAMP_BYTES + MAX_PAYLOAD_BYTES));
	let body = decompress(data, max_body_bytes)?;
	let mut input = body.as_slice();
	if count > input.len() / 2 {
		return Err(EventError::CorruptEventData);
	}
	let mut events = Vec::new();
	let mut time = 0_i64;
	for i in 0..count {
		time = if i == 0 {
			read_uleb128_zigzag_i64(&mut input)?
		} else {
			time.checked_add_unsigned(read_uleb128_u64(&mut input)?)
				.ok_or(EventError::TimestampOutOfRange)?
		};
		events.push(Event {
			time_us: IMicroseconds(time),
			payload: 0,
		});
	}
	for event in &mut events {
		event.payload = read_uleb128_u64(&mut input)?;
	}
	if !input.is_empty() {
		return Err(EventError::CorruptEventData);
	}
	Ok(events)
}

/// encode events into the super-compressed-efficient rgi format.
pub(super) fn encode(events: &[Event], output: &mut Vec<u8>) -> Result<(), EventError> {
	let mut body = Vec::new();
	if let Some((first, rest)) = events.split_first() {
		let mut time = first.time_us.0;
		write_uleb128_zigzag_i64(&mut body, time)?;
		for event in rest {
			let next = event.time_us.0;
			if next < time {
				return Err(EventError::DecreasingTimestamp);
			}
			write_uleb128_u64(&mut body, next.abs_diff(time))?;
			time = next;
		}
	}
	for event in events {
		write_uleb128_u64(&mut body, event.payload)?;
	}
	let params = brotli::enc::BrotliEncoderParams {
		quality: 11,
		lgwin: 18,
		..Default::default()
	};
	brotli::BrotliCompress(&mut body.as_slice(), output, &params)?;
	Ok(())
}

fn decompress(mut reader: impl BufRead, max_body_bytes: usize) -> Result<Vec<u8>, EventError> {
	let mut state = BrotliState::new_strict(
		StandardAlloc::default(),
		StandardAlloc::default(),
		StandardAlloc::default(),
	);
	let mut total = 0;
	let mut buffer = [0; 8192];
	let mut body = Vec::new();
	loop {
		let data = reader.fill_buf()?;
		let eof = data.is_empty();
		let mut remaining = data.len();
		let mut offset = 0;
		let mut available = buffer.len();
		let mut written = 0;
		let status = BrotliDecompressStream(
			&mut remaining,
			&mut offset,
			data,
			&mut available,
			&mut written,
			&mut buffer,
			&mut total,
			&mut state,
		);
		reader.consume(offset);
		if written > max_body_bytes - body.len() {
			return Err(EventError::BodyTooLarge {
				max_bytes: max_body_bytes,
			});
		}
		body.extend_from_slice(&buffer[..written]);
		match status {
			BrotliResult::ResultSuccess if reader.fill_buf()?.is_empty() => return Ok(body),
			BrotliResult::NeedsMoreInput if !eof => {}
			BrotliResult::NeedsMoreOutput => {}
			BrotliResult::ResultSuccess
			| BrotliResult::NeedsMoreInput
			| BrotliResult::ResultFailure => {
				return Err(EventError::CorruptEventData);
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use brotli::enc::BrotliEncoderParams;

	use super::{EventError, ZipBombLimit, decode};

	#[test]
	fn byte_budget_is_inclusive() -> Result<(), EventError> {
		let mut compressed = Vec::new();
		brotli::BrotliCompress(
			&mut &[0, 0x80, 1][..],
			&mut compressed,
			&BrotliEncoderParams::default(),
		)?;
		let read = |max_bytes| decode(compressed.as_slice(), 1, ZipBombLimit { max_bytes });
		assert_eq!(read(3)?[0].payload, 128);
		assert!(matches!(
			read(2),
			Err(EventError::BodyTooLarge { max_bytes: 2 })
		));
		Ok(())
	}

	#[test]
	fn impossible_count_is_rejected_before_decompression() {
		assert!(matches!(
			decode(&[][..], 2, ZipBombLimit { max_bytes: 3 }),
			Err(EventError::BodyTooLarge { max_bytes: 3 })
		));
	}

	#[test]
	fn decompression_respects_declared_count() -> std::io::Result<()> {
		let too_large = super::MAX_TIMESTAMP_BYTES + super::MAX_PAYLOAD_BYTES + 1;
		for (count, len) in [(0, 1), (1, too_large)] {
			let mut compressed = Vec::new();
			brotli::BrotliCompress(
				&mut vec![0; len].as_slice(),
				&mut compressed,
				&BrotliEncoderParams::default(),
			)?;
			assert!(matches!(
				decode(compressed.as_slice(), count, ZipBombLimit::UNLIMITED),
				Err(EventError::BodyTooLarge { max_bytes }) if max_bytes == len - 1
			));
		}
		Ok(())
	}
}
