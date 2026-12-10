use std::io::Write;

use thiserror::Error;
use wasmi::{
	CompilationMode, Config, EnforcedLimits, Engine, Memory, Module, Store, StoreLimits,
	StoreLimitsBuilder, TypedFunc, WasmParams, WasmResults,
};

use rgi_core::Rgi;
use rgi_core::error::RgiError;

use crate::{TICK_US, engine};

const MAX_TICKS: usize = 600_000;
const MAX_OUTPUT: usize = 1024 * 1024;
const FUEL: u64 = 2_000_000_000;

#[derive(Debug, Error)]
pub enum RuntimeError {
	#[error("engine exceeds module size limit")]
	ModuleTooLarge,
	#[error("invalid Wasm engine")]
	InvalidModule(#[source] wasmi::Error),
	#[error("engine imports are forbidden")]
	ImportsForbidden,
	#[error("missing engine memory")]
	MissingMemory,
	#[error("invalid engine export {name}")]
	InvalidExport {
		name: &'static str,
		#[source]
		source: wasmi::Error,
	},
	#[error("chart exceeds size limit")]
	ChartTooLarge,
	#[error(transparent)]
	Replay(#[from] RgiError),
	#[error(transparent)]
	OptionsJson(#[from] serde_json::Error),
	#[error(transparent)]
	Wasm(#[from] wasmi::Error),
	#[error(transparent)]
	IntegerConversion(#[from] std::num::TryFromIntError),
	#[error("engine exceeded tick budget")]
	TickBudgetExceeded,
	#[error("invalid input buffer")]
	InvalidInputBuffer,
	#[error(transparent)]
	InputWrite(#[from] std::io::Error),
	#[error("engine rejected play")]
	PlayRejected,
	#[error("engine rejected play: {0}")]
	PlayRejectedWithMessage(String),
	#[error("unknown engine status {0}")]
	UnknownStatus(i32),
	#[error("engine finished without a result")]
	MissingResult,
	#[error("engine output exceeds limit")]
	OutputTooLarge,
	#[error("invalid output buffer")]
	InvalidOutputBuffer,
	#[error(transparent)]
	InvalidErrorText(#[from] std::str::Utf8Error),
	#[error("invalid engine result JSON")]
	InvalidResultJson(#[source] serde_json::Error),
}

struct Instance {
	store: Store<StoreLimits>,
	memory: Memory,
	reserve: TypedFunc<u32, u32>,
	setup: TypedFunc<(u32, u32), i32>,
	tick: TypedFunc<i64, i32>,
	event: TypedFunc<i64, i32>,
	result: TypedFunc<(), u64>,
	error: Option<TypedFunc<(), u64>>,
}

#[derive(Debug, Clone)]
pub struct RgiEngineRuntime {
	module: Module,
}

impl RgiEngineRuntime {
	pub fn new(wasm: &[u8]) -> Result<Self, RuntimeError> {
		if wasm.len() > 4 * 1024 * 1024 {
			return Err(RuntimeError::ModuleTooLarge);
		}
		let mut config = Config::default();
		config
			.compilation_mode(CompilationMode::Eager)
			.consume_fuel(true)
			.allow_start_fn(false)
			.wasm_multi_memory(false)
			.enforced_limits(EnforcedLimits::strict());

		let engine = Engine::new(&config);
		let module = Module::new(&engine, wasm).map_err(RuntimeError::InvalidModule)?;
		if module.imports().next().is_some() {
			return Err(RuntimeError::ImportsForbidden);
		}
		Instance::new(&module)?;
		Ok(Self { module })
	}

	pub fn eval(&self, replay: &[u8], chart: &[u8]) -> Result<serde_json::Value, RuntimeError> {
		if chart.len() > 8 * 1024 * 1024 {
			return Err(RuntimeError::ChartTooLarge);
		}
		let replay = Rgi::from_bytes(replay)?;
		let mut guest = Instance::new(&self.module)?;
		let metadata = replay.metadata();
		let schema = metadata.schema_id.as_str().as_bytes();
		let opts = serde_json::to_vec(&metadata.opts)?;
		guest.input(&[schema, chart, &opts])?;
		let mut status = guest.setup.call(
			&mut guest.store,
			(schema.len().try_into()?, chart.len().try_into()?),
		)?;
		let mut events = replay.events();
		let mut next = events.next();
		let start = next.as_ref().map_or(0, |event| event.time_us.0.min(0));
		let mut tick = start
			.checked_sub(start.rem_euclid(TICK_US))
			.unwrap_or(i64::MIN / TICK_US * TICK_US);
		let mut ticks = 0;
		while status == engine::RUNNING {
			if let Some(event) = next.take_if(|e| e.time_us.0 < tick) {
				let bytes = event.payload.to_le_bytes();
				let len = event.payload.bit_width().div_ceil(8).max(1) as usize;
				guest.input(&[&bytes[..len]])?;
				status = guest.event.call(&mut guest.store, event.time_us.0)?;
				next = events.next();
			} else {
				if ticks >= MAX_TICKS {
					return Err(RuntimeError::TickBudgetExceeded);
				}
				status = guest.tick.call(&mut guest.store, tick)?;
				tick += TICK_US;
				ticks += 1;
			}
		}
		guest.result(status)
	}
}

impl Instance {
	fn new(module: &Module) -> Result<Self, RuntimeError> {
		let limits = StoreLimitsBuilder::new()
			.memory_size(64 * 1024 * 1024)
			.memories(1)
			.tables(1)
			.table_elements(16_384)
			.instances(1)
			.build();
		let mut store = Store::new(module.engine(), limits);
		store.limiter(|limits| limits);
		store.set_fuel(FUEL)?;
		let instance = wasmi::Instance::new(&mut store, module, &[])?;
		Ok(Self {
			memory: instance
				.get_memory(&store, "memory")
				.ok_or(RuntimeError::MissingMemory)?,
			reserve: Self::get_func(instance, &store, "reserve_input")?,
			setup: Self::get_func(instance, &store, "setup")?,
			tick: Self::get_func(instance, &store, "on_tick")?,
			event: Self::get_func(instance, &store, "on_event")?,
			result: Self::get_func(instance, &store, "result")?,
			error: instance
				.get_export(&store, "error")
				.map(|_| Self::get_func(instance, &store, "error"))
				.transpose()?,
			store,
		})
	}

	fn get_func<Params: WasmParams, Results: WasmResults>(
		instance: wasmi::Instance,
		store: &Store<StoreLimits>,
		name: &'static str,
	) -> Result<TypedFunc<Params, Results>, RuntimeError> {
		instance
			.get_typed_func(store, name)
			.map_err(|source| RuntimeError::InvalidExport { name, source })
	}

	fn input(&mut self, parts: &[&[u8]]) -> Result<(), RuntimeError> {
		let len = parts.iter().map(|part| part.len()).sum::<usize>();
		let ptr = self.reserve.call(&mut self.store, len.try_into()?)? as usize;
		let mut dest = self
			.memory
			.data_mut(&mut self.store)
			.get_mut(ptr..ptr.saturating_add(len))
			.ok_or(RuntimeError::InvalidInputBuffer)?;
		for part in parts {
			dest.write_all(part)?;
		}
		Ok(())
	}

	fn result(&mut self, status: i32) -> Result<serde_json::Value, RuntimeError> {
		let getter = match status {
			engine::DONE => self.result,
			engine::ERROR => self.error.ok_or(RuntimeError::PlayRejected)?,
			_ => return Err(RuntimeError::UnknownStatus(status)),
		};
		let span = getter.call(&mut self.store, ())?;
		let ptr = usize::try_from(span & u64::from(u32::MAX))?;
		let len = (span >> 32) as usize;
		if status == engine::DONE && len == 0 {
			return Err(RuntimeError::MissingResult);
		}
		if len > MAX_OUTPUT {
			return Err(RuntimeError::OutputTooLarge);
		}
		let bytes = self
			.memory
			.data(&self.store)
			.get(ptr..ptr.saturating_add(len))
			.ok_or(RuntimeError::InvalidOutputBuffer)?;
		if status == engine::ERROR {
			return Err(RuntimeError::PlayRejectedWithMessage(
				std::str::from_utf8(bytes)?.to_owned(),
			));
		}
		serde_json::from_slice(bytes).map_err(RuntimeError::InvalidResultJson)
	}
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
	use super::*;

	#[test]
	fn callbacks_share_one_fuel_budget() {
		let wasm = wat::parse_str(include_str!("../tests/support/recorder.wat")).unwrap();
		let engine = RgiEngineRuntime::new(&wasm).unwrap();
		let mut guest = Instance::new(&engine.module).unwrap();
		guest.store.set_fuel(10_000).unwrap();
		guest.setup.call(&mut guest.store, (0, 0)).unwrap();
		let after_setup = guest.store.get_fuel().unwrap();
		guest.tick.call(&mut guest.store, 0).unwrap();
		assert!(guest.store.get_fuel().unwrap() < after_setup);
		guest.store.set_fuel(0).unwrap();
		let err = guest.event.call(&mut guest.store, 10).unwrap_err();
		assert_eq!(err.as_trap_code(), Some(wasmi::TrapCode::OutOfFuel));
	}
}
