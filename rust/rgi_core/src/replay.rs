mod events;
mod ids;
pub(crate) mod limits;
mod metadata;
mod recorder;

use crate::error::RgiError;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;

pub use self::events::Event;
pub use self::ids::{ChartId, RgiChecksum};
pub use self::limits::ZipBombLimit;
pub use self::metadata::RgiMetadata;
pub use self::recorder::{RecorderConfig, RgiRecorder};

pub const RGI_HEADER: &[u8; 4] = b"RGI1";

/// An RGI file is a set of inputs for a rhythm game.
///
/// To create RGI files, use the [`RgiRecorder`] in this crate.
#[derive(Debug, Clone)]
pub struct Rgi {
	metadata: RgiMetadata,
	events: Vec<Event>,
}

impl Rgi {
	/// Decode an RGI from a path to a file. This is capped at 8MiB of decoded data to prevent zip bombs,
	/// if you want to decode more than that, use [`Replay::from_file_with_limits`].
	pub fn from_file(p: impl AsRef<Path>) -> Result<Self, RgiError> {
		Self::from_file_with_limits(p, ZipBombLimit::SAFE)
	}

	/// Decode an RGI from a path to a file with limits specified by you.
	pub fn from_file_with_limits(
		p: impl AsRef<Path>,
		limit: ZipBombLimit,
	) -> Result<Self, RgiError> {
		Self::from_reader(BufReader::new(File::open(p)?), limit)
	}

	/// Decode an RGI from in memory bytes. This is capped at 8MiB of decoded data to prevent zip bombs,
	/// if you want to decode more than that, use [`Replay::from_bytes_with_limits`].
	pub fn from_bytes(data: &[u8]) -> Result<Self, RgiError> {
		Self::from_bytes_with_limits(data, ZipBombLimit::SAFE)
	}

	/// Decode an RGI from in memory bytes with limits specified by you.
	pub fn from_bytes_with_limits(data: &[u8], limits: ZipBombLimit) -> Result<Self, RgiError> {
		Self::from_reader(data, limits)
	}

	fn from_reader(mut data: impl BufRead, limits: ZipBombLimit) -> Result<Self, RgiError> {
		let metadata = RgiMetadata::read(&mut data)?;
		let events = events::decode(data, metadata.inputs, limits)?;
		Ok(Self { metadata, events })
	}

	/// Turn this replay into the RGI format.
	pub fn encode(&self) -> Result<Vec<u8>, RgiError> {
		let mut bytes = self.metadata.write()?;
		events::encode(&self.events, &mut bytes)?;
		Ok(bytes)
	}

	pub fn metadata(&self) -> &RgiMetadata {
		&self.metadata
	}

	pub fn events(&self) -> impl Iterator<Item = Event> + '_ {
		self.events.iter().copied()
	}

	pub fn calculate_checksum(&self) -> RgiChecksum {
		RgiChecksum(crate::Sha256::null())
	}
}
