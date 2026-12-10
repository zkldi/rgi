#![feature(unqualified_local_imports)]

mod engine;
#[cfg(feature = "runtime")]
mod runtime;

pub use self::engine::{DONE, ERROR, Guest, RUNNING, RgiEngine, Status, TICK_US};
#[cfg(feature = "runtime")]
pub use self::runtime::{RgiEngineRuntime, RuntimeError};
