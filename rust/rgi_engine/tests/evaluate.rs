#![feature(unqualified_local_imports)]
#![allow(clippy::unwrap_used)]

mod support;

#[cfg(test)]
mod tests {
	use std::error::Error as _;
	use std::io::Write;

	use brotli::CompressorWriter;
	use rgi_core::error::{EventError, RgiError};
	use rgi_core::{
		ChartId, Event, IMicroseconds, PlayerName, RecorderConfig, Rgi, RgiChecksum, RgiRecorder,
		Sha256, ZipBombLimit,
	};
	use rgi_engine::{RgiEngineRuntime, RuntimeError};
	use serde_json::json;

	use super::support::{CHART, REPLAY, load_engine};

	fn replay(events: &[(i64, u8)]) -> Vec<u8> {
		encode_replay("custom", &json!(null), events)
	}

	fn header(schema_id: &[u8], player: &[u8], inputs: u32, opts: &[u8], visual: &[u8]) -> Vec<u8> {
		let mut bytes = b"RGI1".to_vec();
		bytes.extend_from_slice(&[0xab; 32]);
		bytes.extend_from_slice(&[0x12; 32]);
		bytes.extend_from_slice(&(-123_456_i64).to_le_bytes());
		bytes.extend_from_slice(&inputs.to_le_bytes());
		bytes.push(u8::try_from(schema_id.len()).unwrap());
		bytes.extend_from_slice(schema_id);
		bytes.push(u8::try_from(player.len()).unwrap());
		bytes.extend_from_slice(player);
		for value in [opts, visual] {
			bytes.extend_from_slice(&u16::try_from(value.len()).unwrap().to_le_bytes());
			bytes.extend_from_slice(value);
		}
		bytes
	}

	fn brotli(bytes: &[u8]) -> Vec<u8> {
		let mut encoder = CompressorWriter::new(Vec::new(), 4096, 1, 18);
		encoder.write_all(bytes).unwrap();
		encoder.into_inner()
	}

	fn config(schema_id: &str, opts: serde_json::Value) -> RecorderConfig {
		RecorderConfig {
			chart_id: ChartId([0xab; 32].into()),
			schema_id: schema_id.parse().unwrap(),
			player: "".parse().unwrap(),
			opts,
			visual: json!({"scrollSpeed": 2}),
		}
	}

	fn encode_replay(schema_id: &str, opts: &serde_json::Value, events: &[(i64, u8)]) -> Vec<u8> {
		let mut recorder =
			RgiRecorder::with_capacity(config(schema_id, opts.clone()), events.len());
		for &(time, key) in events {
			recorder
				.record_event(Event {
					time_us: IMicroseconds(time),
					payload: u64::from(key),
				})
				.unwrap();
		}
		recorder.finish().encode().unwrap()
	}

	#[test]
	fn unset_checksum_roundtrips() {
		let bytes = encode_replay("example.com/ed/7k/v2", &json!({}), &[]);
		assert_eq!(&bytes[4..36], &[0xab; 32]);
		assert_eq!(&bytes[36..68], &[0; 32]);
		assert_eq!(
			Rgi::from_bytes(&bytes).unwrap().metadata().replay_cksum.0,
			Sha256::null()
		);
	}

	#[test]
	fn recording_preserves_ties_and_full_width_events() {
		let events = [
			Event {
				time_us: IMicroseconds(i64::MIN),
				payload: 0x0201,
			},
			Event {
				time_us: IMicroseconds(i64::MIN),
				payload: 3,
			},
			Event {
				time_us: IMicroseconds(i64::MAX),
				payload: u64::MAX,
			},
		];
		let mut recorder = RgiRecorder::with_capacity(config("custom", json!(null)), events.len());
		for event in events {
			recorder.record_event(event).unwrap();
		}
		let bytes = recorder.finish().encode().unwrap();
		let replay = Rgi::from_bytes(&bytes).unwrap();
		assert_eq!(replay.metadata().inputs, 3);
		assert!(replay.events().eq(events));
	}

	#[test]
	fn encoding_rejects_decreasing_timestamps() {
		let mut recorder = RgiRecorder::with_capacity(config("custom", json!(null)), 2);
		for time in [0, -1] {
			recorder
				.record_event(Event {
					time_us: IMicroseconds(time),
					payload: 0,
				})
				.unwrap();
		}
		assert!(matches!(
			recorder.finish().encode(),
			Err(RgiError::Events(EventError::DecreasingTimestamp))
		));
	}

	#[test]
	fn recording_respects_metadata_byte_limits() {
		assert!(PlayerName::new(&"é".repeat(128)).is_err());
		// Two JSON quotes plus 65,533 UTF-8 bytes fit in the u16 prefix.
		let at_limit = json!("é".repeat(32_766) + "x");
		let mut options = config("custom", at_limit.clone());
		options.visual = at_limit.clone();
		let bytes = RgiRecorder::with_capacity(options, 0)
			.finish()
			.encode()
			.unwrap();
		let replay = Rgi::from_bytes(&bytes).unwrap();
		assert_eq!(replay.metadata().opts, at_limit);
		assert_eq!(replay.metadata().visual, at_limit);
		let mut options = config("custom", json!(null));
		options.visual = json!("x".repeat(65_534));
		assert!(
			RgiRecorder::with_capacity(options, 0)
				.finish()
				.encode()
				.is_err()
		);
	}

	#[test]
	fn replay_metadata_schema() {
		let schema_id = format!("opaque id: /{}a", "é".repeat(121));
		assert_eq!(schema_id.len(), 255);
		for opts in [
			json!(null),
			json!(true),
			json!(42),
			json!("text"),
			json!([1, 2]),
			json!({"speed": 2}),
		] {
			let mut bytes = header(
				schema_id.as_bytes(),
				b"",
				0,
				&serde_json::to_vec(&opts).unwrap(),
				br#"{"scrollSpeed":2}"#,
			);
			bytes.extend(brotli(&[]));
			assert_eq!(&bytes[36..68], &[0x12; 32]);
			let decoded = Rgi::from_bytes(&bytes).unwrap();
			let metadata = decoded.metadata();
			assert_eq!(metadata.schema_id.as_str(), schema_id);
			assert_eq!(metadata.player.as_str(), "");
			assert_eq!(metadata.chart_id, ChartId([0xab; 32].into()));
			assert_eq!(metadata.replay_cksum, RgiChecksum([0x12; 32].into()));
			assert_eq!(metadata.recorded_at_unix_secs, -123_456);
			assert_eq!(metadata.inputs, 0);
			assert_eq!(metadata.opts, opts);
			assert_eq!(metadata.visual, json!({"scrollSpeed": 2}));
		}
		for mut invalid in [
			header(b"a", &[0xff], 0, b"null", b"null"),
			header(b"", b"", 0, b"null", b"null"),
			header(&[0xff], b"", 0, b"null", b"null"),
			header(b"a", b"", u32::MAX, b"null", b"null"),
			header(b"a", b"", 1, b"null", b"null"),
			header(b"a", b"", 0, b"", b"null"),
			header(b"a", b"", 0, b"invalid JSON", b"null"),
			header(b"a", b"", 0, b"null", b"invalid JSON"),
		] {
			invalid.extend(brotli(&[]));
			assert!(Rgi::from_bytes(&invalid).is_err());
		}
		let mut oversized = header(b"a", b"", 0, b"null", b"");
		oversized
			.last_chunk_mut::<2>()
			.unwrap()
			.copy_from_slice(&u16::MAX.to_le_bytes());
		oversized.extend(brotli(&[]));
		assert!(Rgi::from_bytes(&oversized).is_err());
		let prefix = header(b"example.com/test", b"", 0, b"null", b"null");
		for (missing, message) in [
			(1, "invalid visual: truncated options"),
			(6, "invalid visual: truncated replay header"),
			(7, "truncated options"),
			(11, "truncated replay header"),
			(13, "invalid player"),
			(14, "invalid schema ID"),
		] {
			let error = Rgi::from_bytes(&prefix[..prefix.len() - missing])
				.err()
				.unwrap();
			assert_eq!(error.to_string(), message);
		}
	}

	#[test]
	fn replay_decode_byte_budget_is_inclusive() {
		let max_bytes = ZipBombLimit::SAFE.max_bytes;
		let max_events = u32::try_from(max_bytes / 2).unwrap();
		for (count, expected_error) in [
			(max_events, EventError::CorruptEventData),
			(max_events + 1, EventError::BodyTooLarge { max_bytes }),
		] {
			let mut bytes = header(b"a", b"", count, b"null", b"null");
			bytes.extend(brotli(&[]));
			let error = Rgi::from_bytes(&bytes).err().unwrap();
			assert_eq!(error.to_string(), expected_error.to_string());
		}
	}

	#[test]
	fn player_name_can_use_all_255_bytes() {
		let player = "猫".repeat(85);
		let mut bytes = header(b"a", player.as_bytes(), 0, b"null", b"null");
		bytes.extend(brotli(&[]));
		assert_eq!(
			Rgi::from_bytes(&bytes).unwrap().metadata().player.as_str(),
			player
		);
	}

	#[test]
	fn rejects_unknown_replay_magic() {
		let mut bytes = header(b"example.com/test", b"", 0, b"null", b"null");
		bytes[..4].copy_from_slice(b"RGI0");
		bytes.extend(brotli(&[]));
		assert_eq!(
			Rgi::from_bytes(&bytes).err().unwrap().to_string(),
			"invalid RGI replay header"
		);
	}

	#[test]
	fn events_require_exactly_one_brotli_stream() {
		let prefix = header(b"a", b"", 0, b"null", b"null");
		assert!(Rgi::from_bytes(&prefix).is_err());
		for tail in [
			brotli(&[0]),
			[brotli(&[]), brotli(&[])].concat(),
			[brotli(&[]), vec![0xff]].concat(),
		] {
			let mut bytes = prefix.clone();
			bytes.extend(tail);
			assert!(Rgi::from_bytes(&bytes).is_err());
		}
		assert!(Rgi::from_bytes(&brotli(&prefix)).is_err());
		let one_event = header(b"a", b"", 1, b"null", b"null");
		let stream = brotli(&[0; 2]);
		for end in 0..stream.len() {
			assert!(Rgi::from_bytes(&[&one_event[..], &stream[..end]].concat()).is_err());
		}
	}

	const RECORDER: &str = include_str!("support/recorder.wat");

	#[test]
	fn setup_receives_opts_after_the_schema_name_and_chart_bytes() {
		let wasm = wat::parse_str(r#"(module
        (memory (export "memory") 1)
        (global $end (mut i32) (i32.const 0))
        (global $start (mut i32) (i32.const 0))
        (func (export "reserve_input") (param $len i32) (result i32)
            (global.set $end (local.get $len)) (i32.const 0))
        (func (export "setup") (param $schema_len i32) (param $chart_len i32) (result i32)
            (global.set $start (i32.add (local.get $schema_len) (local.get $chart_len))) (i32.const 1))
        (func (export "result") (result i64)
            (i64.or (i64.extend_i32_u (global.get $start))
                (i64.shl (i64.extend_i32_u (i32.sub (global.get $end) (global.get $start))) (i64.const 32))))
        (func (export "on_tick") (param i64) (result i32) unreachable)
        (func (export "on_event") (param i64) (result i32) unreachable))"#).unwrap();
		let engine = RgiEngineRuntime::new(&wasm).unwrap();
		for opts in [json!(null), json!([1, 2]), json!({"rate": 1})] {
			assert_eq!(
				engine
					.eval(&encode_replay("custom/猫", &opts, &[]), b"chart")
					.unwrap(),
				opts
			);
		}
	}

	#[test]
	fn ticks_and_inputs_share_one_ordered_timeline() {
		let engine = RgiEngineRuntime::new(&wat::parse_str(RECORDER).unwrap()).unwrap();
		let events = [(-1000, 0), (-345, 1), (0, 2), (0, 3), (2010, 0), (3000, 1)];
		assert_eq!(engine.eval(&replay(&events), &[]).unwrap(), "@abAcdBCaD");
		assert_eq!(engine.eval(&replay(&[]), &[]).unwrap(), "ABCD");
	}

	#[test]
	fn invalid_replays_and_engines_return_errors() {
		let engine = RgiEngineRuntime::new(&wat::parse_str(RECORDER).unwrap()).unwrap();
		assert!(matches!(
			engine.eval(&REPLAY[..REPLAY.len() - 4], &[]),
			Err(RuntimeError::Replay(_))
		));
		let error = RgiEngineRuntime::new(b"not wasm").unwrap_err();
		assert!(matches!(error, RuntimeError::InvalidModule(_)));
		assert!(error.source().is_some());

		let import = wat::parse_str(r#"(module (import "host" "clock" (func)))"#).unwrap();
		assert!(matches!(
			RgiEngineRuntime::new(&import),
			Err(RuntimeError::ImportsForbidden)
		));
		let wrong_signature = RECORDER.replace(
			r#"(export "on_event") (param $t i64)"#,
			r#"(export "on_event") (param $t i32)"#,
		);
		let error = RgiEngineRuntime::new(&wat::parse_str(wrong_signature).unwrap()).unwrap_err();
		assert!(matches!(
			error,
			RuntimeError::InvalidExport {
				name: "on_event",
				..
			}
		));
		assert!(error.source().is_some());
	}

	#[test]
	fn invalid_engine_results_return_typed_errors() {
		let eval = |wasm| {
			RgiEngineRuntime::new(&wat::parse_str(wasm).unwrap())
				.unwrap()
				.eval(&replay(&[]), &[])
				.unwrap_err()
		};
		let no_result = RECORDER.replace("(global.get $result)", "(i64.const 0)");
		assert!(matches!(eval(no_result), RuntimeError::MissingResult));

		let bad_span = RECORDER.replace("(i64.const 32)", "(i64.const 48)");
		assert!(matches!(eval(bad_span), RuntimeError::InvalidOutputBuffer));

		let bad_json = RECORDER.replace("(i32.const 34)", "(i32.const 65)");
		let error = eval(bad_json);
		assert!(matches!(error, RuntimeError::InvalidResultJson(_)));
		assert!(error.source().is_some());
	}

	#[test]
	fn lr2_scores_ed_inputs_through_wasm() {
		let engine = RgiEngineRuntime::new(&load_engine("lr2")).unwrap();
		let id = "example.com/ed/7k/v2";
		let err = engine
			.eval(&encode_replay("other", &json!(null), &[]), CHART)
			.unwrap_err();
		assert!(
			matches!(&err, RuntimeError::PlayRejectedWithMessage(message) if message.contains("unsupported schema other")),
			"{err}"
		);

		// The fixture inputs follow Endless Dream's Java SRandomizer with seed 42.
		let seeded = engine.eval(REPLAY, CHART).unwrap();
		assert_eq!(seeded["lamp"], "FULLCOMBO");
		assert_eq!(seeded["pgreat"], 7);
		assert_eq!(seeded["exscore"], 14);
		let opts = json!({"playside":"p2","input":"bm"});
		let eval = |chart: &[u8], events: &[(i64, u8)]| {
			engine
				.eval(&encode_replay(id, &opts, events), chart)
				.unwrap()
		};
		let chart = b"#BPM 120\n#RANK 2\n#00011:01\n#00012:0001\n#00156:0101\n#00218:01";
		let result = eval(
			chart,
			&[
				(-40_000, 0),
				(-35_000, 1),
				(-20_000, 0),
				(0, 18),
				(50, 19),
				(1_018_500, 2),
				(2_000_000, 16),
				(2_500_000, 17),
			],
		);
		assert_eq!(result["lamp"], "GROOVE");
		assert_eq!(result["notecount"], 4);
		assert_eq!(result["exscore"], 2);
		assert_eq!(result["percent"], 25.0);
		for (key, value) in [
			("pgreat", 0),
			("great", 2),
			("good", 0),
			("bad", 1),
			("poor", 1),
			("kbad", 1),
			("fast", 3),
			("slow", 2),
		] {
			assert_eq!(result[key], value, "{key}");
		}
		// Endless Dream GrooveGauge with GREAT, empty POOR, GREAT, BAD, POOR.
		assert_eq!(result["gauges"]["easy"], 92.0);
		assert_eq!(result["gauges"]["groove"], f64::from(88.32_f32));
		assert_eq!(result["gauges"]["hard"], 0.0);
		assert_eq!(result["gauges"]["exhard"], 0.0);
		let recovered = eval(b"#BPM 120\n#00011:01\n#00119:01", &[(2_000_000, 12)]);
		assert_eq!(recovered["lamp"], "GROOVE");
		assert_eq!(recovered["pgreat"], 1);
		assert_eq!(recovered["poor"], 1);
		let chart=b"#BPM 120\n#BPM01 60\n#STOP01 48\n#00008:0001\n#00009:0001\n#RANDOM 2\n#IF 1\n#00112:01\n#ENDIF\n#IF 2\n#00111:01\n#ENDIF\n#ENDRANDOM\n#00116:01";
		let mods =
			json!({"playside":"p1","input":"kb","branches":[2],"arrange":"2345671","rate":2});
		let replay = encode_replay(id, &mods, &[(2_000_000, 12), (2_000_000, 14)]);
		let result = engine.eval(&replay, chart).unwrap();
		assert_eq!(result["lamp"], "FULLCOMBO");
		assert_eq!(result["pgreat"], 2);
		assert!(engine.eval(&encode_replay(id, &opts, &[]), chart).is_err());
		assert!(
			engine
				.eval(
					&encode_replay(id, &opts, &[(0, 128)]),
					b"#BPM 120\n#00111:01"
				)
				.is_err()
		);
	}

	#[test]
	fn beatoraja_scores_ed_inputs_through_wasm() {
		let id = "example.com/ed/7k/v2";
		let opts = json!({"playside":"p1","input":"kb"});
		let chart = b"#BPM 120\n#RANK 2\n#00011:01\n#00116:01\n#00212:01\n#00313:01";
		let replay = encode_replay(id, &opts, &[(16_000, 0), (2_040_000, 14), (4_230_000, 2)]);
		let engine = RgiEngineRuntime::new(&load_engine("beatoraja")).unwrap();
		let err = engine
			.eval(&encode_replay("other", &json!(null), &[]), CHART)
			.unwrap_err();
		assert!(
			err.to_string().contains("unsupported schema other"),
			"{err}"
		);
		let result = engine.eval(&replay, chart).unwrap();
		for (field, expected) in [
			("pgreat", 0),
			("great", 2),
			("good", 0),
			("bad", 0),
			("poor", 2),
			("kbad", 0),
			("notecount", 4),
			("exscore", 2),
		] {
			assert_eq!(result[field], expected, "{field}");
		}
		assert_eq!(result["gauges"]["hard"], 80.0);
		assert_eq!(result["gauges"]["exhard"], 68.0);
		assert_eq!(result["lamp"], "EXHARD");
	}

	#[test]
	fn beatoraja_scores_charge_notes_and_backspins() {
		let id = "example.com/ed/7k/v2";
		let opts = json!({"playside":"p2","input":"bm"});
		let chart = b"#BPM 120\n#LNMODE 2\n#00051:0101\n#00156:0101\n#00252:0101";
		let replay = encode_replay(
			id,
			&opts,
			&[
				(0, 0),
				(895_000, 1),
				(2_000_000, 14),
				(2_999_000, 15),
				(3_000_000, 16),
			],
		);
		let engine = RgiEngineRuntime::new(&load_engine("beatoraja")).unwrap();
		let result = engine.eval(&replay, chart).unwrap();
		assert_eq!(result["notecount"], 6);
		assert_eq!(result["pgreat"], 3);
		assert_eq!(result["great"], 1);
		assert_eq!(result["poor"], 2);
		assert_eq!(result["exscore"], 7);
	}

	#[test]
	fn beatoraja_hell_charge_ticks_change_gauges_without_adding_judgements() {
		let chart = b"#BPM 120\n#LNMODE 3\n#00051:0101";
		let opts = json!({"playside":"p1","input":"bm"});
		let eval = |events: &[(i64, u8)]| encode_replay("example.com/ed/7k/v2", &opts, events);
		let engine = RgiEngineRuntime::new(&load_engine("beatoraja")).unwrap();
		let missed = engine.eval(&eval(&[]), chart).unwrap();
		assert_eq!(missed["notecount"], 2);
		assert_eq!(missed["poor"], 2);
		assert_eq!(missed["bad"], 0);
		assert_eq!(missed["gauges"]["hard"], 72.5);
		let recovered = engine.eval(&eval(&[(600_000, 0)]), chart).unwrap();
		assert_eq!(recovered["poor"], 2);
		assert!(recovered["gauges"]["hard"].as_f64().unwrap() > 72.5);
	}

	#[test]
	fn rgi1_requires_exactly_n_timestamps_and_n_payloads() {
		let header = header(b"a", b"", 2, b"null", b"null");
		let pack = |body: &[u8]| [&header[..], &brotli(body)].concat();
		for body in [
			&[][..],
			&[1],
			&[1, 0],
			&[1, 0, 3],
			&[1, 0, 3, 128],
			&[1, 0, 3, 0, 128],
			&[1, 0, 3, 0, 0],
		] {
			assert!(Rgi::from_bytes(&pack(body)).is_err(), "{body:?}");
		}
		let bytes = pack(&[1, 0, 0, 128, 1]);
		let replay = Rgi::from_bytes(&bytes).unwrap();
		let values: Vec<_> = replay.events().map(|e| (e.time_us.0, e.payload)).collect();
		assert_eq!(values, [(-1, 0), (-1, 128)]);
		assert!(Rgi::from_bytes(&[&bytes[..], &brotli(&[])].concat()).is_err());
	}

	#[test]
	fn rejects_a_tenth_continuation_byte_in_either_column_and_i64_time_overflow() {
		let one = header(b"a", b"", 1, b"null", b"null");
		let decode =
			|header: &[u8], body: &[u8]| Rgi::from_bytes(&[header, &brotli(body)].concat());
		let mut word = vec![0x80; 9];
		word.push(0);
		assert!(decode(&one, &[word.as_slice(), word.as_slice()].concat()).is_ok());
		for end in [vec![], vec![0]] {
			let long = [&[0x80; 10][..], &end].concat();
			for body in [
				[long.as_slice(), &[0]].concat(),
				[&[0][..], long.as_slice()].concat(),
			] {
				assert!(
					decode(&one, &body)
						.err()
						.unwrap()
						.to_string()
						.contains("exceeds u64")
				);
			}
		}
		let mut max = [0xff; 9];
		max[8] = 0x7f;
		let two = header(b"a", b"", 2, b"null", b"null");
		let overflow = [&[2][..], &max, &[0, 0]].concat();
		assert!(matches!(
			decode(&two, &overflow),
			Err(rgi_core::error::RgiError::Events(
				rgi_core::error::EventError::TimestampOutOfRange
			))
		));
	}
}
