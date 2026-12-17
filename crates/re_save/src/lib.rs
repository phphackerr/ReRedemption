//! Single-player save files: the campaign (`!main.nsg`) and a world per visited location
//! (`location_N.nsw`).
mod io;
pub mod nsg;
pub mod nsw;

pub use io::SaveError;
pub use nsg::{NsgFile, parse_nsg};
pub use nsw::{NswFile, parse_nsw};
