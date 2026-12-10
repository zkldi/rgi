/// Since an RGI file uses compression, it's worth bounding how much data you're willing to accept
/// to avoid getting zip bombed by a file.
///
/// If you don't know what to do, use [DecodeLimits::SAFE].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ZipBombLimit {
	pub max_bytes: usize,
}

impl ZipBombLimit {
	pub const UNLIMITED: Self = Self {
		max_bytes: usize::MAX,
	};

	/// Cap decoding limits at 8MiB of input data. Be aware that most replay files are like, 10KiB.
	///
	/// 8MiB of event data is ~1 million events or so.
	pub const SAFE: Self = Self {
		max_bytes: 8 * 1024 * 1024,
	};
}

/// Timestamps cannot be longer than 10 bytes long, and even then, they have to fit in a 64bit int.
pub(super) const MAX_TIMESTAMP_BYTES: usize = crate::ints::MAX_ULEB128_BYTES;
/// Payloads cannot be longer than 10 bytes long, and even then, they have to fit in a 64bit int.
pub(super) const MAX_PAYLOAD_BYTES: usize = crate::ints::MAX_ULEB128_BYTES;

/// Options can be - at most, 65535 bytes long.
pub(crate) const MAX_OPTIONS: usize = u16::MAX as usize;
