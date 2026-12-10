#![feature(unqualified_local_imports)]

pub mod error;
mod ints;
mod replay;
pub mod schema;
pub mod sha256;
mod strs;

pub use crate::ints::{
	IMicroseconds, Uleb128ReadError, read_uleb128_u64, read_uleb128_zigzag_i64, write_uleb128_u64,
	write_uleb128_zigzag_i64,
};
pub use crate::replay::{
	ChartId, Event, RGI_HEADER, RecorderConfig, Rgi, RgiChecksum, RgiMetadata, RgiRecorder,
	ZipBombLimit,
};
pub use crate::schema::{RgiSchema, RgiSchemaId};
pub use crate::sha256::Sha256;
pub use crate::strs::{PlayerName, PlayerNameTooLong};
