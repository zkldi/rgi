#![feature(unqualified_local_imports)]

#[cfg(test)]
mod tests {
	use std::time::{SystemTime, UNIX_EPOCH};

	use rgi_core::error::{EventError, RgiError};
	use rgi_core::{ChartId, Event, IMicroseconds, RecorderConfig, Rgi, RgiRecorder, Sha256};

	fn recorder() -> RgiRecorder {
		let config = RecorderConfig {
			chart_id: ChartId([7; 32].into()),
			schema_id: "example.com/test".parse().expect("valid schema ID"),
			player: "player".parse().expect("valid player name"),
			opts: false.into(),
			visual: false.into(),
		};
		RgiRecorder::with_capacity(config, 0)
	}

	fn event(time: i64, payload: u64) -> Event {
		Event {
			time_us: IMicroseconds(time),
			payload,
		}
	}

	#[test]
	fn finish_then_serialize_roundtrip() -> Result<(), RgiError> {
		let late = i64::from(i32::MAX) + 1;
		let first = -(1_i64 << 62);
		for events in [
			vec![],
			vec![event(i64::MAX, 0)],
			vec![event(i64::MIN, u64::MAX), event(i64::MAX, u64::MAX)],
			vec![event(-1, 65534), event(late, 0x1234), event(late, 1)],
			vec![
				event(first, u64::MAX),
				event(first + i64::MAX, 1 << 63),
				event(i64::MAX, 1),
			],
		] {
			let mut recorder = recorder();
			for &event in &events {
				recorder.record_event(event)?;
			}
			let before = SystemTime::now()
				.duration_since(UNIX_EPOCH)
				.expect("clock after epoch")
				.as_secs();
			let replay = recorder.finish();
			let after = SystemTime::now()
				.duration_since(UNIX_EPOCH)
				.expect("clock after epoch")
				.as_secs();
			assert!(
				(before..=after).contains(
					&u64::try_from(replay.metadata().recorded_at_unix_secs)
						.expect("positive timestamp")
				)
			);
			assert_eq!(replay.metadata().replay_cksum.0, Sha256::null());
			assert_eq!(
				replay.metadata().inputs,
				u32::try_from(events.len()).expect("test event count")
			);
			assert!(replay.events().eq(events.iter().copied()));
			let decoded = Rgi::from_bytes(&replay.encode()?)?;
			assert!(decoded.events().eq(events));
			assert_eq!(
				serde_json::to_value(replay.metadata()).expect("serializable metadata"),
				serde_json::to_value(decoded.metadata()).expect("serializable metadata")
			);
		}
		Ok(())
	}

	#[test]
	fn rejects_decreasing_timestamps() -> Result<(), EventError> {
		let mut recorder = recorder();
		recorder.record_event(event(i64::MAX, 0))?;
		recorder.record_event(event(i64::MIN, 0))?;
		assert!(matches!(
			recorder.finish().encode(),
			Err(RgiError::Events(EventError::DecreasingTimestamp))
		));
		Ok(())
	}
}
