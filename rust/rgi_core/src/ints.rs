use std::io::{self, Write};

use serde::{Deserialize, Serialize};

pub(crate) const MAX_ULEB128_BYTES: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Uleb128ReadError {
	#[error("truncated ULEB128 word")]
	Truncated,
	#[error("ULEB128 word exceeds u64")]
	Overflow,
}

/// Read a uleb128 encoded u64
pub fn read_uleb128_u64(input: &mut &[u8]) -> Result<u64, Uleb128ReadError> {
	let mut value = 0;
	for i in 0..MAX_ULEB128_BYTES {
		let (&byte, rest) = input.split_first().ok_or(Uleb128ReadError::Truncated)?;
		*input = rest;
		if i == MAX_ULEB128_BYTES - 1 && byte > 1 {
			return Err(Uleb128ReadError::Overflow);
		}
		value |= u64::from(byte & 0x7f) << (7 * i);
		if byte < 128 {
			return Ok(value);
		}
	}
	unreachable!("the tenth byte must terminate the word")
}

/// Write a u64 encoded as uleb128
pub fn write_uleb128_u64(mut out: impl Write, mut value: u64) -> io::Result<()> {
	let mut bytes = [0; MAX_ULEB128_BYTES];
	let mut i = 0;
	while value >= 128 {
		bytes[i] = (value.to_le_bytes()[0] & 0x7f) | 0x80;
		value >>= 7;
		i += 1;
	}
	bytes[i] = value.to_le_bytes()[0];
	out.write_all(&bytes[..=i])
}

/// Read a zigzag_uleb128 encoded i64
pub fn read_uleb128_zigzag_i64(input: &mut &[u8]) -> Result<i64, Uleb128ReadError> {
	let word = read_uleb128_u64(input)?;
	Ok((word >> 1).cast_signed() ^ -(word & 1).cast_signed())
}

/// Write a zigzag_uleb128 encoded i64
pub fn write_uleb128_zigzag_i64(out: impl Write, value: i64) -> io::Result<()> {
	write_uleb128_u64(out, ((value << 1) ^ (value >> 63)).cast_unsigned())
}

/// A transparent wrapper around i64 to indicate this unit represents a quantity in signed microseconds.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[repr(transparent)]
pub struct IMicroseconds(pub i64);

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn unsigned_words() -> Result<(), Uleb128ReadError> {
		let mut bytes = Vec::new();
		for value in [0, 127, 128, 624_485, u64::MAX] {
			write_uleb128_u64(&mut bytes, value).expect("writing to a Vec cannot fail");
		}
		assert_eq!(
			bytes,
			[
				0, 127, 0x80, 1, 0xe5, 0x8e, 0x26, 255, 255, 255, 255, 255, 255, 255, 255, 255, 1
			]
		);
		let mut input = bytes.as_slice();
		for value in [0, 127, 128, 624_485, u64::MAX] {
			assert_eq!(read_uleb128_u64(&mut input)?, value);
		}
		assert!(input.is_empty());
		Ok(())
	}

	#[test]
	fn zigzag_words() -> Result<(), Uleb128ReadError> {
		let mut bytes = Vec::new();
		for value in [0, -1, 1, -2, i64::MIN, i64::MAX] {
			write_uleb128_zigzag_i64(&mut bytes, value).expect("writing to a Vec cannot fail");
		}
		assert_eq!(&bytes[..4], &[0, 1, 2, 3]);
		let mut input = bytes.as_slice();
		for value in [0, -1, 1, -2, i64::MIN, i64::MAX] {
			assert_eq!(read_uleb128_zigzag_i64(&mut input)?, value);
		}
		assert!(input.is_empty());
		Ok(())
	}

	#[test]
	fn rejects_invalid_words() {
		assert_eq!(
			read_uleb128_u64(&mut &[0x80][..]),
			Err(Uleb128ReadError::Truncated)
		);
		let mut word = [0x80; MAX_ULEB128_BYTES];
		assert_eq!(
			read_uleb128_u64(&mut word.as_slice()),
			Err(Uleb128ReadError::Overflow)
		);
		word[MAX_ULEB128_BYTES - 1] = 2;
		assert_eq!(
			read_uleb128_zigzag_i64(&mut word.as_slice()),
			Err(Uleb128ReadError::Overflow)
		);
	}
}
