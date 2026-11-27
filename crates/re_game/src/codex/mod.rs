//! Game side of scripting: the game host that scripts call into, scene script
//! sessions, and checks of the interpreter against the shipped scripts.

pub mod host;
pub(crate) mod scene;
pub(crate) mod vm_scan;

/// The script interpreter bound to the game host.
pub type CodexScriptRuntime = re_codex::CodexScriptRuntime<host::RuntimeCodexHost>;
