use std::io::{self, Read};

use crate::error::{HeaderFieldError, MetadataError};

use crate::{PlayerName, RgiSchemaId, Sha256, replay::RGI_HEADER};

use super::{ChartId, RgiChecksum, limits::MAX_OPTIONS};

/// Metadata for an Rgi file. Tells you what chart this is for, when it was recorded,
/// who played it, and what schema to interpret it as (among other things)
#[derive(Debug, Clone, serde::Serialize)]
pub struct RgiMetadata {
	/// Chart file Sha256. One can combine this with [backbeat](https://backbeat.ac) to trivially retrieve the chart
	/// in question.
	pub chart_id: ChartId,
	/// A checksum that identifies the contents of the replay file, for detecting tampering.
	pub replay_cksum: RgiChecksum,
	/// When this play was recorded in unix seconds.
	pub recorded_at_unix_secs: i64,
	/// How many inputs are in this file.
	pub inputs: u32,
	/// The schema reference - usually a url - that tells you how to interpret the events, opts and visuals in this file.
	pub schema_id: RgiSchemaId,
	/// Who got this play - this is a 255byte utf8 string.
	pub player: PlayerName,
	/// Arbitrary JSON defining options that affect gameplay. These are passed to engines for evaluation, and contain things like
	/// what mods were used (e.g. random, mirror, rate mods) and anything else that generally affects gameplay.
	///
	/// The schema for this is defined by the schema_id in the file.
	pub opts: serde_json::Value,
	/// Arbitrary JSON defining visual options that do not affect gameplay (e.g. lane cover position, scroll speed)
	///
	/// The schema for this is defined by the schema_id in the file.
	pub visual: serde_json::Value,
}

impl RgiMetadata {
	pub(crate) fn read(data: &mut impl Read) -> Result<Self, MetadataError> {
		let magic = take::<4>(data)?;
		if &magic != RGI_HEADER {
			return Err(MetadataError::InvalidMagic);
		}
		let chart_id = ChartId(Sha256::from(take(data)?));
		let replay_cksum = RgiChecksum(Sha256::from(take(data)?));
		let recorded_at_unix_secs = i64::from_le_bytes(take(data)?);
		let inputs = u32::from_le_bytes(take(data)?);
		let schema_id = read_u8len_string(data)
			.map_err(MetadataError::SchemaText)?
			.parse()?;
		let player = read_u8len_string(data)
			.map_err(MetadataError::PlayerText)?
			.parse()?;
		let opts = read_u16len_options(data)?;
		let visual = read_u16len_options(data).map_err(MetadataError::Visual)?;

		Ok(Self {
			chart_id,
			replay_cksum,
			recorded_at_unix_secs,
			inputs,
			schema_id,
			player,
			opts,
			visual,
		})
	}

	pub(crate) fn write(&self) -> Result<Vec<u8>, MetadataError> {
		let mut header = RGI_HEADER.to_vec();
		header.extend_from_slice(self.chart_id.0.as_bytes());
		header.extend_from_slice(self.replay_cksum.0.as_bytes());
		header.extend_from_slice(&self.recorded_at_unix_secs.to_le_bytes());
		header.extend_from_slice(&self.inputs.to_le_bytes());

		for field in [self.schema_id.as_str(), self.player.as_str()] {
			let len = u8::try_from(field.len())
				.expect("ReplaySchemaId and PlayerName fit in 255 bytes by their newtypes");
			header.push(len);
			header.extend_from_slice(field.as_bytes());
		}

		for options in [&self.opts, &self.visual] {
			let bytes = serde_json::to_vec(options).map_err(HeaderFieldError::Json)?;
			if bytes.len() > MAX_OPTIONS {
				return Err(HeaderFieldError::OptionsTooLong.into());
			}
			header.extend_from_slice(
				&u16::try_from(bytes.len())
					.map_err(|_| HeaderFieldError::OptionsTooLong)?
					.to_le_bytes(),
			);
			header.extend_from_slice(&bytes);
		}
		Ok(header)
	}
}

/// Read a variable length string of json - i.e. [u16 length][utf8 json bytes of length (u16 length)]
fn read_u16len_options(data: &mut impl Read) -> Result<serde_json::Value, HeaderFieldError> {
	let len = usize::from(u16::from_le_bytes(take(data)?));
	if len > MAX_OPTIONS {
		return Err(HeaderFieldError::OptionsTooLong);
	}
	let mut options = vec![0; len];
	read_field(data, &mut options, HeaderFieldError::TruncatedOptions)?;
	serde_json::from_slice(&options).map_err(HeaderFieldError::Json)
}

/// Read one u8 for length, then the next (u8) bytes as a utf8 string.
fn read_u8len_string(data: &mut impl Read) -> Result<String, HeaderFieldError> {
	let [len] = take(data)?;
	let mut bytes = vec![0; usize::from(len)];
	read_field(data, &mut bytes, HeaderFieldError::TruncatedString)?;
	String::from_utf8(bytes).map_err(|e| HeaderFieldError::Utf8(e.utf8_error()))
}

fn take<const N: usize>(data: &mut impl Read) -> Result<[u8; N], HeaderFieldError> {
	let mut field = [0; N];
	read_field(data, &mut field, HeaderFieldError::TruncatedHeader)?;
	Ok(field)
}

fn read_field(
	data: &mut impl Read,
	buf: &mut [u8],
	truncated: HeaderFieldError,
) -> Result<(), HeaderFieldError> {
	data.read_exact(buf).map_err(|e| match e.kind() {
		io::ErrorKind::UnexpectedEof => truncated,
		_ => HeaderFieldError::Io(e),
	})
}

#[cfg(test)]
mod tests {
	use super::{MAX_OPTIONS, RgiMetadata};

	#[test]
	fn metadata_write_roundtrip() -> Result<(), super::MetadataError> {
		let mut replay = include_bytes!("../../../../fixtures/lr2/replay.rgi").as_slice();
		let mut metadata = RgiMetadata::read(&mut replay)?;
		metadata.player = ("é".repeat(127) + "a").parse()?;
		let header = metadata.write()?;
		let mut input = header.as_slice();
		let decoded = RgiMetadata::read(&mut input)?;
		assert!(input.is_empty());
		assert_eq!(
			serde_json::to_value(decoded).expect("serialize decoded metadata"),
			serde_json::to_value(&metadata).expect("serialize original metadata")
		);

		metadata.visual = "x".repeat(MAX_OPTIONS).into();
		assert!(metadata.write().is_err());
		Ok(())
	}
}
