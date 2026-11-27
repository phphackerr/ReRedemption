//! Codex script engine: loads the game's compiled script classes, decodes their
//! bytecode and runs it against a host that implements [`CodexHost`].
//!
//! The engine knows nothing about the game world; everything a script can do to
//! the world goes through the host.

pub mod abi;
pub mod bytecode;
pub mod exec;
pub mod frame;
pub mod runtime_source;
pub mod table;

pub use abi::*;
pub use exec::{CodexScriptExit, CodexScriptInvocation, CodexScriptRuntime};
