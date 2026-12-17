//! Slot directories, bounded reads and staged replacement.
use super::*;
use re_save::nsg::NsgFile;
use std::{fs, io::Read};
pub(super) fn title(root: &Path, n: u8) -> Option<String> {
    let mut header = [0; NsgFile::HEADER_SIZE];
    fs::File::open(directory(root, n).join("!main.nsg"))
        .ok()?
        .read_exact(&mut header)
        .ok()?;
    NsgFile::header(&header).ok()
}
pub(super) fn directory(root: &Path, number: u8) -> PathBuf {
    root.join("SaveGames").join(format!("SP{number}"))
}
fn read_file(path: &Path, limit: u64) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(limit + 1)
        .read_to_end(&mut bytes)?;
    anyhow::ensure!(bytes.len() as u64 <= limit, "Save file too large");
    Ok(bytes)
}
pub(super) fn read_slot(dir: &Path) -> Result<SaveGame> {
    let mut save = SaveGame::from_campaign(NsgFile::parse(read_file(
        &dir.join("!main.nsg"),
        16 << 20,
    )?)?);
    let mut remaining = 128 << 20;
    for n in 0..save.campaign.locations.len() {
        let path = dir.join(format!("location_{n}.nsw"));
        if !path.try_exists()? {
            continue;
        }
        let b = read_file(&path, remaining.min(32 << 20))?;
        remaining -= b.len() as u64;
        save.add_world(n, b)?;
    }
    anyhow::ensure!(
        save.worlds.contains_key(&save.campaign.current),
        "Missing location_{}.nsw",
        save.campaign.current
    );
    Ok(save)
}

/// The folder the slot's previous save is kept in when a new one replaces it.
fn backup_directory(root: &Path, number: u8) -> PathBuf {
    root.join("SaveGames").join(format!("backup-SP{number}"))
}

/// Writes the save to a staging folder, reads it back, and only then puts it in the slot. A save
/// it replaces is kept as the slot's one backup.
pub(super) fn write_slot(root: &Path, n: u8, save: &SaveGame, overwrite: bool) -> Result<()> {
    anyhow::ensure!((1..30).contains(&n), "Invalid manual slot");
    let parent = root.join("SaveGames");
    fs::create_dir_all(&parent)?;
    let target = directory(root, n);
    let stage = tempfile::Builder::new()
        .prefix(".saving-")
        .tempdir_in(&parent)?;
    for (index, bytes) in &save.worlds {
        fs::write(stage.path().join(format!("location_{index}.nsw")), bytes)?;
    }
    fs::write(stage.path().join("!main.nsg"), save.campaign.main_bytes())?;
    let verified = read_slot(stage.path())?;
    anyhow::ensure!(
        verified.campaign.main_bytes() == save.campaign.main_bytes()
            && verified.worlds == save.worlds,
        "Save verification failed"
    );
    let previous = if target.try_exists()? {
        anyhow::ensure!(
            overwrite && target.is_dir() && !target.is_symlink(),
            "Slot already exists"
        );
        // Kept by hand: dropping it would delete the save it holds.
        let moved = tempfile::Builder::new()
            .prefix(".replaced-")
            .tempdir_in(&parent)?
            .keep();
        let old = moved.join(format!("SP{n}"));
        fs::rename(&target, &old)?;
        Some((moved, old))
    } else {
        None
    };
    if let Err(error) = fs::rename(stage.path(), &target) {
        if let Some((moved, old)) = previous {
            fs::rename(&old, &target)
                .with_context(|| format!("Previous save at {}", old.display()))?;
            let _ = fs::remove_dir(moved);
        }
        return Err(error.into());
    }
    if let Some((moved, old)) = previous {
        let backup = backup_directory(root, n);
        if backup.try_exists()? {
            fs::remove_dir_all(&backup)?;
        }
        fs::rename(&old, &backup)?;
        let _ = fs::remove_dir(moved);
    }
    Ok(())
}
