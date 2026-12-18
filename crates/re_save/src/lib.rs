//! Single-player save files: the campaign (`!main.nsg`) and a world per visited location
//! (`location_N.nsw`).
pub mod campaign;
mod io;
pub mod nsg;
pub mod nsw;
mod path;
mod stream;
pub mod thing;
pub mod traits;
pub mod world;

pub use campaign::Campaign;
pub use io::SaveError;
pub use nsg::{NsgFile, parse_nsg};
pub use nsw::{NswFile, parse_nsw};
pub use path::PathState;
pub use stream::Name;
pub use world::World;

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn game_saves() -> Vec<PathBuf> {
        let Ok(root) = std::env::var("GAME_DATA") else {
            return Vec::new();
        };
        let mut files = Vec::new();
        for slot in std::fs::read_dir(PathBuf::from(root).join("SaveGames"))
            .into_iter()
            .flatten()
            .flatten()
        {
            for file in std::fs::read_dir(slot.path())
                .into_iter()
                .flatten()
                .flatten()
            {
                files.push(file.path());
            }
        }
        files
    }

    #[test]
    #[ignore = "needs GAME_DATA with the game's own saves"]
    fn game_saves_read_whole_and_write_back_the_same() {
        let files = game_saves();
        assert!(!files.is_empty());
        for path in files {
            let bytes = std::fs::read(&path).unwrap();
            let name = path
                .file_name()
                .unwrap()
                .to_string_lossy()
                .to_ascii_lowercase();
            let written = if name.ends_with(".nsg") {
                Campaign::parse(&bytes).unwrap().to_bytes()
            } else if name.ends_with(".nsw") {
                World::parse(&bytes).unwrap().to_bytes()
            } else {
                continue;
            };
            assert!(written == bytes, "{} differs", path.display());
        }
    }
}
