//! The running game: script sessions per scene layer, world state, AI,
//! combat, effects, party and inventory rules.
//!
//! Everything here is platform-independent. The app feeds it input and time,
//! and reads back state and per-frame reports to drive rendering, audio and UI.

mod combat;
mod commands;
mod console_reports;
mod constants;
mod naming;
mod runtime;
pub mod save;
mod state;
mod targeting;
#[cfg(test)]
mod tests;

pub use combat::*;
pub use constants::*;
pub use naming::*;
pub use runtime::*;
pub use state::*;
pub use targeting::*;

#[allow(unused_imports)]
use crate::*;
#[allow(unused_imports)]
use anyhow::{Context, Result, bail};
#[allow(unused_imports)]
use std::collections::{BTreeMap, BTreeSet, VecDeque};
#[allow(unused_imports)]
use std::path::PathBuf;
#[allow(unused_imports)]
use std::sync::Arc;
#[allow(unused_imports)]
use std::time::{Duration, Instant};
