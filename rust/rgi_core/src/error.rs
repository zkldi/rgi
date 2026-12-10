use thiserror::Error;

use crate::replay::limits::MAX_OPTIONS;
use crate::{PlayerNameTooLong, Uleb128ReadError};

#[derive(Debug, Error)]
#[error("schema ID must be 1–255 UTF-8 bytes")]
pub struct SchemaIdError;

#[derive(Debug, Error)]
pub enum HeaderFieldError {
	#[error(transparent)]
	Io(#[from] std::io::Error),
	#[error("truncated replay header")]
	TruncatedHeader,
	#[error("truncated string")]
	TruncatedString,
	#[error(transparent)]
	Utf8(#[from] std::str::Utf8Error),
	#[error("options JSON exceeds the limit of {MAX_OPTIONS} bytes")]
	OptionsTooLong,
	#[error("truncated options")]
	TruncatedOptions,
	#[error("invalid options JSON")]
	Json(#[from] serde_json::Error),
}

#[derive(Debug, Error)]
pub enum MetadataError {
	#[error("invalid RGI replay header")]
	InvalidMagic,
	#[error(transparent)]
	Field(#[from] HeaderFieldError),
	#[error("invalid schema ID")]
	SchemaText(#[source] HeaderFieldError),
	#[error(transparent)]
	SchemaId(#[from] SchemaIdError),
	#[error("invalid player")]
	PlayerText(#[source] HeaderFieldError),
	#[error(transparent)]
	PlayerName(#[from] PlayerNameTooLong),
	#[error("invalid visual: {0}")]
	Visual(#[source] HeaderFieldError),
}

#[derive(Debug, Error)]
pub enum EventError {
	#[error("too many replay events (maximum {})", u32::MAX)]
	TooManyEvents,
	#[error("corrupt event data")]
	CorruptEventData,
	#[error("timestamp is way too big (hundreds of thousands of years in the future)")]
	TimestampOutOfRange,
	#[error("timestamps must be nondecreasing")]
	DecreasingTimestamp,
	#[error("uncompressed event data exceeds the limit of {max_bytes} bytes")]
	BodyTooLarge { max_bytes: usize },
	#[error(transparent)]
	Word(#[from] Uleb128ReadError),

	#[error(transparent)]
	Io(#[from] std::io::Error),
}

#[derive(Debug, Error)]
pub enum RgiError {
	#[error(transparent)]
	Io(#[from] std::io::Error),
	#[error(transparent)]
	Metadata(#[from] MetadataError),
	#[error(transparent)]
	Events(#[from] EventError),
}
