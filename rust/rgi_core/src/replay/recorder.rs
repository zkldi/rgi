use std::time::{SystemTime, UNIX_EPOCH};

use super::{Event, Rgi, RgiChecksum, RgiMetadata};
use crate::error::EventError;
use crate::{ChartId, PlayerName, RgiSchemaId, Sha256};

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RecorderConfig {
	pub chart_id: ChartId,
	pub schema_id: RgiSchemaId,
	pub player: PlayerName,
	pub opts: serde_json::Value,
	pub visual: serde_json::Value,
}

pub struct RgiRecorder {
	config: RecorderConfig,
	events: Vec<Event>,
}

impl RgiRecorder {
	pub fn with_capacity(config: RecorderConfig, capacity: usize) -> Self {
		Self {
			config,
			events: Vec::with_capacity(capacity),
		}
	}

	/// Record an event at this time in microseconds.
	/// This packs the data as tightly as possible.
	pub fn record_event(&mut self, event: Event) -> Result<(), EventError> {
		if self.events.len() >= u32::MAX as usize {
			return Err(EventError::TooManyEvents);
		}
		self.events.push(event);
		Ok(())
	}

	/// Work out the replay checksum for a replay - this should only be called with a finalised replay
	/// hence private fn
	fn replay_cksum(&self) -> RgiChecksum {
		RgiChecksum(Sha256::null())
	}

	pub fn finish(self) -> Rgi {
		let replay_cksum = self.replay_cksum();
		let Self { config, events } = self;

		let recorded_at_unix_secs = SystemTime::now()
			.duration_since(UNIX_EPOCH)
			.expect("Your system clock is before 1970") // system clock should not be before 1970
			.as_secs()
			.try_into().expect("Your system clock is a billion years in the future.");

		let metadata = RgiMetadata {
			chart_id: config.chart_id,
			replay_cksum,
			recorded_at_unix_secs,
			inputs: u32::try_from(events.len()).expect("record_event bounds the u32 count"),
			schema_id: config.schema_id,
			player: config.player,
			opts: config.opts,
			visual: config.visual,
		};
		let mut r = Rgi { metadata, events };
		r.metadata.replay_cksum = r.calculate_checksum();

		r
	}
}
