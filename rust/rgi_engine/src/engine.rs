use std::fmt::Display;

#[derive(Debug, Clone)]
pub enum Status {
	Running,
	Done(serde_json::Value),
}

/// An RGI engine is one of the really valuable things unlocked by RGI - this is a spec for an engine, which can
/// take in RGI files + chart files, and "replay" what exactly happened as a result of your keypresses.
///
/// This allows servers to work out what your score is (instead of trusting the client), and also allowing for the
/// post-hoc re-evaluation of scores (for example if you want to change score windows) or evaluate a play on multiple
/// games at once (e.g. working out differences between lr2 and raja scoring).
pub trait RgiEngine: Default {
	type Error: Display;

	fn setup(&mut self, schema: &str, chart: &[u8], opts: &[u8]) -> Result<Status, Self::Error>;
	fn on_tick(&mut self, time_us: i64) -> Result<Status, Self::Error>;
	fn on_event(&mut self, time_us: i64, payload: &[u8]) -> Result<Status, Self::Error>;
}

/// How many microseconds are in an engine tick.
///
/// We have this hardcoded to 1ms effectively. Games are not allowed
/// to offer "time" resolution greater than 1ms.
pub const TICK_US: i64 = 1_000;

pub const RUNNING: i32 = 0;
pub const DONE: i32 = 1;
pub const ERROR: i32 = -1;

#[derive(Default)]
pub struct Guest<E> {
	engine: E,
	pub input: Vec<u8>,
	output: Vec<u8>,
	status: i32,
}

#[derive(Debug, thiserror::Error)]
enum SetupError<E> {
	#[error("invalid setup schema length")]
	SchemaLength,
	#[error("invalid setup chart length")]
	ChartLength,
	#[error(transparent)]
	Utf8(#[from] std::str::Utf8Error),
	#[error("{0}")]
	Engine(E),
}

impl<E: RgiEngine> Guest<E> {
	pub fn setup(&mut self, schema_len: u32, chart_len: u32) -> i32 {
		self.call(|engine, input| {
			let (schema, input) = input
				.split_at_checked(schema_len as usize)
				.ok_or(SetupError::SchemaLength)?;
			let (chart, opts) = input
				.split_at_checked(chart_len as usize)
				.ok_or(SetupError::ChartLength)?;
			engine
				.setup(std::str::from_utf8(schema)?, chart, opts)
				.map_err(SetupError::Engine)
		})
	}
}

impl<E> Guest<E> {
	pub fn call<F: Display>(
		&mut self,
		step: impl FnOnce(&mut E, &[u8]) -> Result<Status, F>,
	) -> i32 {
		self.status = match step(&mut self.engine, &self.input) {
			Ok(Status::Running) => RUNNING,
			Ok(Status::Done(value)) => {
				self.output = value.to_string().into_bytes();
				DONE
			}
			Err(error) => {
				self.output = error.to_string().into_bytes();
				ERROR
			}
		};
		self.status
	}

	pub fn span(&self, status: i32) -> u64 {
		if self.status != status || self.output.is_empty() {
			return 0;
		}
		((self.output.len() as u64) << 32) | u64::from(self.output.as_ptr() as u32)
	}
}

#[macro_export]
macro_rules! export_engine {
	($engine:ty) => {
		use $crate::RgiEngine as _;
		thread_local! {
			static GUEST: std::cell::RefCell<$crate::Guest<$engine>> = Default::default();
		}

		#[unsafe(no_mangle)]
		pub extern "C" fn reserve_input(len: u32) -> u32 {
			GUEST.with_borrow_mut(|guest| {
				guest.input.resize(len as usize, 0);
				guest.input.as_mut_ptr() as u32
			})
		}

		#[unsafe(no_mangle)]
		pub extern "C" fn setup(schema_len: u32, chart_len: u32) -> i32 {
			GUEST.with_borrow_mut(|guest| guest.setup(schema_len, chart_len))
		}

		#[unsafe(no_mangle)]
		pub extern "C" fn on_tick(time_us: i64) -> i32 {
			GUEST.with_borrow_mut(|guest| guest.call(|engine, _| engine.on_tick(time_us)))
		}

		#[unsafe(no_mangle)]
		pub extern "C" fn on_event(time_us: i64) -> i32 {
			GUEST.with_borrow_mut(|guest| {
				guest.call(|engine, input| engine.on_event(time_us, input))
			})
		}

		#[unsafe(no_mangle)]
		pub extern "C" fn result() -> u64 {
			GUEST.with_borrow(|guest| guest.span($crate::DONE))
		}

		#[unsafe(no_mangle)]
		pub extern "C" fn error() -> u64 {
			GUEST.with_borrow(|guest| guest.span($crate::ERROR))
		}
	};
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn result_is_readable_only_after_done() {
		let mut guest = Guest::<()>::default();
		assert_eq!(guest.span(DONE), 0);
		assert_eq!(
			guest.call(|(), _| Ok::<_, std::convert::Infallible>(Status::Running)),
			RUNNING
		);
		assert_eq!(guest.span(DONE), 0);
		assert_eq!(
			guest.call(|(), _| Ok::<_, std::convert::Infallible>(Status::Done(
				serde_json::Value::Null
			))),
			DONE
		);
		assert_eq!(guest.span(DONE) >> 32, 4);
		assert_eq!(guest.output, b"null");
		assert_eq!(guest.call(|(), _| Err("bad chart")), ERROR);
		assert_eq!(guest.span(DONE), 0);
		assert_ne!(guest.span(ERROR), 0);
	}
}
