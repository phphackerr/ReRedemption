//! Finds the game's files whatever the case of the letters in their names. The game was made for
//! Windows, where it does not count, and does not keep to it.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::SystemTime;

/// Whether files are told apart by the case of the letters. Android's shared storage does not.
const CASE_COUNTS: bool = cfg!(not(any(
    windows,
    target_os = "android",
    target_os = "macos"
)));

/// The names in a folder by their small letters, and when the folder was last changed.
type Names = (SystemTime, Arc<HashMap<String, String>>);

/// Where the file or folder `relative` is below `root`, if it is there. Its parts may be parted
/// by either slash.
pub fn on_disk(root: &Path, relative: &str) -> Option<PathBuf> {
    let parts = || relative.split(['/', '\\']).filter(|part| !part.is_empty());
    let mut path = root.to_path_buf();
    path.extend(parts());
    if path.exists() {
        return Some(path);
    }
    if !CASE_COUNTS {
        return None;
    }
    let mut path = root.to_path_buf();
    for part in parts() {
        let name = names(&path)?.get(&part.to_lowercase())?.clone();
        path.push(name);
    }
    Some(path)
}

/// The names in a folder. Most files are asked for in vain, as they are in the archives, so the
/// folders are not read each time.
fn names(folder: &Path) -> Option<Arc<HashMap<String, String>>> {
    static KNOWN: LazyLock<Mutex<HashMap<PathBuf, Names>>> = LazyLock::new(Default::default);
    let changed = fs::metadata(folder).ok()?.modified().ok()?;
    let mut known = KNOWN.lock().unwrap_or_else(|poison| poison.into_inner());
    if let Some((then, names)) = known.get(folder)
        && *then == changed
    {
        return Some(names.clone());
    }
    let mut names = HashMap::new();
    for entry in fs::read_dir(folder).ok()?.flatten() {
        if let Ok(name) = entry.file_name().into_string() {
            names.insert(name.to_lowercase(), name);
        }
    }
    let names = Arc::new(names);
    known.insert(folder.to_path_buf(), (changed, names.clone()));
    Some(names)
}

#[cfg(test)]
mod tests {
    use crate::{AssetClass, AssetProvider, on_disk};
    use std::fs;

    #[test]
    fn the_case_of_a_name_does_not_matter() {
        let root = std::env::temp_dir().join(format!("re_assets_case_{}", std::process::id()));
        fs::create_dir_all(root.join("Strings/Prague")).unwrap();
        fs::write(root.join("Strings/Prague/Game.NVO"), "text").unwrap();
        let mut provider = AssetProvider::new();
        provider.mount_loose_root(&root);

        let text = provider.open(r"STRINGS\prague\game.nvo", AssetClass::Misc);
        assert_eq!(text.unwrap().bytes, b"text");
        assert!(provider.exists("strings/Prague/GAME.nvo", AssetClass::Misc));
        assert_eq!(provider.enumerate(r"strings\PRAGUE").len(), 1);
        assert!(on_disk(&root, r"strings\london").is_none());
        // What is added later is found too.
        fs::create_dir_all(root.join("Strings/London")).unwrap();
        assert!(on_disk(&root, "strings/London").is_some_and(|path| path.is_dir()));
        fs::remove_dir_all(&root).unwrap();
    }
}
