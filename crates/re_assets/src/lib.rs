use re_core::{join_asset_path, normalize_asset_path};
use re_formats::{decode_tga, tga::TgaError};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use thiserror::Error;

/// Failure while loading or interpreting game data.
#[derive(Debug, Error)]
pub enum DataError {
    #[error(transparent)]
    Assets(#[from] AssetError),
    #[error(transparent)]
    Tga(#[from] re_formats::tga::TgaError),
    #[error(transparent)]
    Nam(#[from] re_formats::nam::NamError),
    #[error(transparent)]
    Nex(#[from] re_formats::nex::NexError),
    #[error(transparent)]
    Ntx(#[from] re_formats::ntx::NtxError),
    #[error(transparent)]
    Nil(#[from] re_formats::nil::NilError),
    #[error(transparent)]
    Nms(#[from] re_formats::nms::NmsError),
    #[error(transparent)]
    Nlp(#[from] re_formats::nlp::NlpError),
    #[error(transparent)]
    Nod(#[from] re_formats::nod::NodError),
    #[error(transparent)]
    Nad(#[from] re_formats::nad::NadError),
    #[error(transparent)]
    Nsd(#[from] re_formats::nsd::NsdError),
    #[error(transparent)]
    Not(#[from] re_formats::not::NotError),
    #[error(transparent)]
    Npd(#[from] re_formats::npd::NpdError),
    #[error(transparent)]
    Nvo(#[from] re_formats::nvo::NvoError),
    #[error(transparent)]
    JavaClass(#[from] re_formats::classfile::JavaClassError),
    #[error("render scene error: {0}")]
    RenderScene(String),
}

#[derive(Debug, Error)]
pub enum AssetError {
    #[error("asset not found: {path} class {class:?}")]
    NotFound { path: String, class: AssetClass },
    #[error("io error for {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("zip error for {path}: {source}")]
    Zip {
        path: String,
        #[source]
        source: zip::result::ZipError,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum AssetClass {
    Anim = 0x00,
    Material = 0x01,
    Model = 0x02,
    Level = 0x03,
    UiLookup = 0x04,
    Unused05 = 0x05,
    Motion = 0x06,
    Template = 0x07,
    Scene = 0x08,
    Misc = 0x09,
    Chronicle = 0x0a,
    Sound = 0x0b,
    Conversation = 0x0c,
    StringTable = 0x0d,
    StringTableAlt = 0x0e,
    MiscAlt = 0x0f,
    Ai = 0x10,
    Explosion = 0x11,
    Quest = 0x12,
    Store = 0x13,
    ChronicleAlt = 0x14,
    StringTableExtra = 0x15,
    Crypt = 0x16,
    Video = 0x17,
    StreamedAudio = 0x18,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AssetSource {
    Loose(PathBuf),
    Archive { archive: PathBuf, member: String },
}

#[derive(Debug, Clone)]
pub struct AssetBlob {
    pub requested_path: String,
    pub resolved_path: String,
    pub source: AssetSource,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Error)]
pub enum TextureAssetError {
    #[error(transparent)]
    Asset(#[from] AssetError),
    #[error(transparent)]
    Tga(#[from] TgaError),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RgbaTextureAsset {
    pub requested_name: String,
    pub resolved_path: String,
    pub width: u16,
    pub height: u16,
    pub rgba: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetDirectoryEntry {
    pub relative_path: String,
    pub directory: bool,
    pub size_bytes: u64,
}

#[derive(Debug)]
struct MountedArchive {
    path: PathBuf,
    /// Reads from the file whatever is asked for: together the archives are far too large to
    /// be kept in memory.
    zip: Mutex<zip::ZipArchive<BufReader<fs::File>>>,
    members: HashMap<String, ArchiveMember>,
}

#[derive(Debug, Clone)]
struct ArchiveMember {
    zip_name: String,
    size_bytes: u64,
}

/// Copies share the archives they read from.
#[derive(Debug, Clone, Default)]
pub struct AssetProvider {
    loose_roots: Vec<PathBuf>,
    archives: Vec<Arc<MountedArchive>>,
}

impl AssetProvider {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn mount_loose_root(&mut self, root: impl AsRef<Path>) -> bool {
        let root = root.as_ref();
        if !root.is_dir() {
            return false;
        }
        self.loose_roots.push(root.to_path_buf());
        true
    }

    pub fn mount_archive(&mut self, path: impl AsRef<Path>) -> Result<bool, AssetError> {
        let path = path.as_ref();
        if !path.is_file() {
            return Ok(false);
        }

        let file = fs::File::open(path).map_err(|source| AssetError::Io {
            path: path.display().to_string(),
            source,
        })?;
        let mut zip =
            zip::ZipArchive::new(BufReader::new(file)).map_err(|source| AssetError::Zip {
                path: path.display().to_string(),
                source,
            })?;
        let members = archive_members(path, &mut zip)?;
        self.archives.push(Arc::new(MountedArchive {
            path: path.to_path_buf(),
            zip: Mutex::new(zip),
            members,
        }));
        Ok(true)
    }

    pub fn open(
        &self,
        relative_path: impl AsRef<str>,
        class: AssetClass,
    ) -> Result<AssetBlob, AssetError> {
        let requested = relative_path.as_ref().to_owned();
        for candidate in build_candidates(&requested, class) {
            if let Some(blob) = self.open_candidate(&requested, &candidate)? {
                return Ok(blob);
            }
        }
        Err(AssetError::NotFound {
            path: requested,
            class,
        })
    }

    pub fn exists(&self, relative_path: impl AsRef<str>, class: AssetClass) -> bool {
        let requested = relative_path.as_ref().to_owned();
        build_candidates(&requested, class)
            .iter()
            .any(|candidate| self.candidate_exists(candidate))
    }

    pub fn enumerate(&self, directory: impl AsRef<str>) -> Vec<AssetDirectoryEntry> {
        let directory = normalize_asset_path(directory.as_ref());
        let mut out = Vec::new();
        let mut seen = HashSet::new();

        for root in &self.loose_roots {
            let disk_dir = if directory.is_empty() {
                root.clone()
            } else {
                root.join(directory.replace('\\', std::path::MAIN_SEPARATOR_STR))
            };
            let Ok(read_dir) = fs::read_dir(&disk_dir) else {
                continue;
            };
            for entry in read_dir.flatten() {
                let file_name = entry.file_name().to_string_lossy().into_owned();
                let relative_path = if directory.is_empty() {
                    file_name
                } else {
                    join_asset_path(&directory, file_name)
                };
                let normalized = normalize_asset_path(&relative_path);
                if !seen.insert(normalized) {
                    continue;
                }
                let metadata = entry.metadata().ok();
                out.push(AssetDirectoryEntry {
                    relative_path,
                    directory: metadata.as_ref().is_some_and(|meta| meta.is_dir()),
                    size_bytes: metadata.map_or(0, |meta| meta.len()),
                });
            }
        }

        let prefix = if directory.is_empty() {
            String::new()
        } else {
            format!("{directory}\\")
        };
        for archive in &self.archives {
            for (member, archive_member) in &archive.members {
                if !member.starts_with(&prefix) {
                    continue;
                }
                let tail = &member[prefix.len()..];
                if tail.is_empty() {
                    continue;
                }
                let (relative_path, directory_entry) = match tail.find('\\') {
                    Some(separator) => {
                        let child = &tail[..separator];
                        (join_asset_path(&directory, child), true)
                    }
                    None => (member.clone(), false),
                };
                let normalized = normalize_asset_path(&relative_path);
                if !seen.insert(normalized) {
                    continue;
                }
                out.push(AssetDirectoryEntry {
                    relative_path,
                    directory: directory_entry,
                    size_bytes: if directory_entry {
                        0
                    } else {
                        archive_member.size_bytes
                    },
                });
            }
        }

        out.sort_by(|left, right| {
            normalize_asset_path(&left.relative_path)
                .cmp(&normalize_asset_path(&right.relative_path))
        });
        out
    }

    fn open_candidate(
        &self,
        requested: &str,
        candidate: &str,
    ) -> Result<Option<AssetBlob>, AssetError> {
        let normalized = normalize_asset_path(candidate);

        for root in &self.loose_roots {
            let disk_path = root.join(candidate.replace('\\', std::path::MAIN_SEPARATOR_STR));
            if disk_path.is_file() {
                let bytes = fs::read(&disk_path).map_err(|source| AssetError::Io {
                    path: disk_path.display().to_string(),
                    source,
                })?;
                return Ok(Some(AssetBlob {
                    requested_path: requested.to_owned(),
                    resolved_path: normalized,
                    source: AssetSource::Loose(disk_path),
                    bytes,
                }));
            }
        }

        for archive in &self.archives {
            if !archive.members.contains_key(&normalized) {
                continue;
            }
            let bytes = read_archive_member(archive, &normalized)?;
            return Ok(Some(AssetBlob {
                requested_path: requested.to_owned(),
                resolved_path: normalized.clone(),
                source: AssetSource::Archive {
                    archive: archive.path.clone(),
                    member: normalized,
                },
                bytes,
            }));
        }

        Ok(None)
    }

    fn candidate_exists(&self, candidate: &str) -> bool {
        let normalized = normalize_asset_path(candidate);
        self.loose_roots.iter().any(|root| {
            root.join(candidate.replace('\\', std::path::MAIN_SEPARATOR_STR))
                .is_file()
        }) || self
            .archives
            .iter()
            .any(|archive| archive.members.contains_key(&normalized))
    }
}

fn archive_members(
    path: &Path,
    archive: &mut zip::ZipArchive<BufReader<fs::File>>,
) -> Result<HashMap<String, ArchiveMember>, AssetError> {
    let mut members = HashMap::new();
    for index in 0..archive.len() {
        let file = archive.by_index(index).map_err(|source| AssetError::Zip {
            path: path.display().to_string(),
            source,
        })?;
        if file.is_dir() {
            continue;
        }
        let zip_name = file
            .name()
            .map_err(|source| AssetError::Zip {
                path: path.display().to_string(),
                source,
            })?
            .into_owned();
        let name = normalize_asset_path(&zip_name);
        if !name.is_empty() {
            members.insert(
                name,
                ArchiveMember {
                    zip_name,
                    size_bytes: file.size(),
                },
            );
        }
    }
    Ok(members)
}

fn read_archive_member(
    archive: &MountedArchive,
    normalized_member: &str,
) -> Result<Vec<u8>, AssetError> {
    if let Some(member) = archive.members.get(normalized_member) {
        let mut zip = archive.zip.lock().map_err(|_| AssetError::Io {
            path: archive.path.display().to_string(),
            source: std::io::Error::other("archive cache lock poisoned"),
        })?;
        let mut file = zip
            .by_name(&member.zip_name)
            .map_err(|source| AssetError::Zip {
                path: archive.path.display().to_string(),
                source,
            })?;
        let mut bytes = Vec::with_capacity(member.size_bytes as usize);
        file.read_to_end(&mut bytes)
            .map_err(|source| AssetError::Io {
                path: archive.path.display().to_string(),
                source,
            })?;
        return Ok(bytes);
    }

    Err(AssetError::NotFound {
        path: normalized_member.to_owned(),
        class: AssetClass::Misc,
    })
}

pub fn mount_default_game_data(
    provider: &mut AssetProvider,
    game_data_root: impl AsRef<Path>,
) -> Result<bool, AssetError> {
    let root = game_data_root.as_ref();
    let mut mounted_any = provider.mount_loose_root(root);
    for archive in [
        "Resource.nob",
        "Levels.nob",
        "LMaterials.nob",
        "Local_Eng.nob",
        "Sounds.nob",
        "Codex.nob",
        "classes.zip",
    ] {
        mounted_any |= provider.mount_archive(root.join(archive))?;
    }
    Ok(mounted_any)
}

pub fn build_candidates(relative_path: &str, class: AssetClass) -> Vec<String> {
    let mut candidates = Vec::new();
    let mut seen = HashSet::new();
    for folder in default_search_folders_for_class(class) {
        let candidate = join_asset_path(folder, relative_path);
        if seen.insert(normalize_asset_path(&candidate)) {
            candidates.push(candidate);
        }
    }
    if seen.insert(normalize_asset_path(relative_path)) {
        candidates.push(relative_path.to_owned());
    }
    candidates
}

pub fn default_search_folders_for_class(class: AssetClass) -> &'static [&'static str] {
    match class {
        AssetClass::Anim => &["3D\\Anims"],
        AssetClass::Material => &[
            "Ui\\Materials",
            "Ui\\Icons",
            "Materials",
            "3D\\Materials",
            "Materials\\General",
            "Materials\\Prague",
            "Materials\\Vienna",
            "Materials\\London",
            "Materials\\New_York",
        ],
        AssetClass::Model => &["3D\\Models"],
        AssetClass::Level => &["Levels"],
        AssetClass::UiLookup => &["", "Ui\\Materials", "Ui\\Icons"],
        AssetClass::Unused05 => &[],
        AssetClass::Motion => &["3D\\Motions"],
        AssetClass::Template => &["Misc\\Templates"],
        AssetClass::Scene => &["Scenes"],
        AssetClass::Misc => &["Misc"],
        AssetClass::Chronicle => &["Chronicles"],
        AssetClass::Sound => &[
            "Sounds\\Objects",
            "Sounds\\Actors",
            "Sounds\\Voice",
            "Sounds\\Environment",
            "Sounds\\Gameplay",
            "Misc\\Foley",
        ],
        AssetClass::Conversation => &["Conversations"],
        AssetClass::StringTable => &["Strings", "Misc"],
        AssetClass::StringTableAlt => &["Strings"],
        AssetClass::MiscAlt => &["Misc"],
        AssetClass::Ai => &["Misc\\AI"],
        AssetClass::Explosion => &["Misc\\Explosions"],
        AssetClass::Quest => &["Quests"],
        AssetClass::Store => &["Stores"],
        AssetClass::ChronicleAlt => &["Chronicles"],
        AssetClass::StringTableExtra => &["Strings"],
        AssetClass::Crypt => &["Crypt"],
        AssetClass::Video => &["Video"],
        AssetClass::StreamedAudio => &["Sounds\\Dialog", "Sounds\\StereoAmbient", "Sounds\\Music"],
    }
}

pub fn load_material_rgba_texture(
    provider: &AssetProvider,
    texture_name: impl AsRef<str>,
) -> Result<RgbaTextureAsset, TextureAssetError> {
    let texture_name = texture_name.as_ref();
    let path = with_extension(texture_name, ".tga");
    let blob = match provider.open(&path, AssetClass::Material) {
        Ok(blob) => blob,
        Err(not_found @ AssetError::NotFound { .. }) => {
            match open_material_texture_basename(provider, &path)? {
                Some(blob) => blob,
                None if is_generated_placeholder_texture(&path) => {
                    return Ok(generated_placeholder_texture(texture_name));
                }
                None => return Err(not_found.into()),
            }
        }
        Err(error) => return Err(error.into()),
    };
    let image = decode_tga(&blob.bytes)?;
    Ok(RgbaTextureAsset {
        requested_name: texture_name.to_owned(),
        resolved_path: blob.resolved_path,
        width: image.width,
        height: image.height,
        rgba: image.rgba,
    })
}

fn open_material_texture_basename(
    provider: &AssetProvider,
    path: &str,
) -> Result<Option<AssetBlob>, AssetError> {
    let Some(file_name) = asset_file_name(path) else {
        return Ok(None);
    };
    if normalize_asset_path(file_name) == normalize_asset_path(path) {
        return Ok(None);
    }
    match provider.open(file_name, AssetClass::Material) {
        Ok(blob) => Ok(Some(blob)),
        Err(AssetError::NotFound { .. }) => Ok(None),
        Err(error) => Err(error),
    }
}

fn asset_file_name(path: &str) -> Option<&str> {
    path.rsplit(['\\', '/']).find(|part| !part.is_empty())
}

fn is_generated_placeholder_texture(path: &str) -> bool {
    normalize_asset_path(with_extension(path, ".tga")) == "notexture.tga"
}

fn generated_placeholder_texture(texture_name: &str) -> RgbaTextureAsset {
    RgbaTextureAsset {
        requested_name: texture_name.to_owned(),
        resolved_path: "<generated:notexture>".to_owned(),
        width: 1,
        height: 1,
        rgba: vec![0xff, 0x00, 0xff, 0xff],
    }
}

fn with_extension(path: &str, extension: &str) -> String {
    if has_extension(path) {
        path.to_owned()
    } else {
        format!("{path}{extension}")
    }
}

fn has_extension(path: &str) -> bool {
    let slash = path.rfind(['\\', '/']);
    let dot = path.rfind('.');
    dot.is_some_and(|dot| slash.is_none_or(|slash| dot > slash))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn material_candidates_match_order() {
        let candidates = build_candidates("foo.nam", AssetClass::Material);
        assert_eq!(candidates[0], r"Ui\Materials\foo.nam");
        assert_eq!(candidates[2], r"Materials\foo.nam");
        assert_eq!(candidates.last().unwrap(), "foo.nam");
    }

    #[test]
    fn appends_tga_extension_for_material_textures() {
        assert_eq!(with_extension("wall01", ".tga"), "wall01.tga");
        assert_eq!(with_extension("wall01.tga", ".tga"), "wall01.tga");
        assert_eq!(
            with_extension(r"folder\wall01", ".tga"),
            r"folder\wall01.tga"
        );
    }

    #[test]
    fn detects_generated_placeholder_texture() {
        assert!(is_generated_placeholder_texture("notexture.tga"));
        assert!(is_generated_placeholder_texture("NoTexture"));
        assert!(!is_generated_placeholder_texture(
            r"materials\notexture.tga"
        ));
    }

    #[test]
    fn extracts_asset_file_name_for_material_fallback() {
        assert_eq!(asset_file_name(r"London\water2.tga"), Some("water2.tga"));
        assert_eq!(asset_file_name("water2.tga"), Some("water2.tga"));
        assert_eq!(asset_file_name(""), None);
    }
}
