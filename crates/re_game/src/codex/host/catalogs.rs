//! What there is to read, say and buy in the whole game.

use std::collections::BTreeMap;
use std::sync::Arc;

use re_assets::{AssetClass, AssetProvider, DataError};
use re_formats::{BuyCatalog, ChronicleText, ConversationFile};

/// The texts, conversations and shops of the game. They are the same in every scene, so they are
/// read once and shared by all.
#[derive(Clone, Debug, Default)]
pub struct GameCatalogs {
    /// By key, in small letters.
    pub texts: Arc<BTreeMap<String, ChronicleText>>,
    /// By [`conversation_file_key`].
    pub conversations: Arc<BTreeMap<String, ConversationFile>>,
    /// By path, in the order of the paths.
    pub shops: Arc<Vec<(String, BuyCatalog)>>,
}

/// What a conversation file goes by: its name in small letters, wherever it lies.
pub(crate) fn conversation_file_key(value: &str) -> String {
    value
        .trim()
        .replace('/', "\\")
        .rsplit('\\')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
}

impl GameCatalogs {
    pub(super) fn load(provider: &AssetProvider) -> Result<Self, DataError> {
        let mut texts = BTreeMap::new();
        let mut conversations = BTreeMap::new();
        let mut shops = Vec::new();
        let mut folders = vec![String::new()];
        while let Some(folder) = folders.pop() {
            for entry in provider.enumerate(&folder) {
                let path = entry.relative_path;
                if entry.directory {
                    folders.push(path);
                    continue;
                }
                let lower = path.to_ascii_lowercase();
                if lower.ends_with(".ntx") {
                    let blob = provider.open(&path, AssetClass::StringTable)?;
                    let Ok(table) = re_formats::parse_ntx(&path, &blob.bytes) else {
                        continue;
                    };
                    for text in table.texts {
                        texts.insert(text.key.to_ascii_lowercase(), text);
                    }
                } else if lower.ends_with(".nco") && lower.starts_with("conversations") {
                    let blob = provider.open(&path, AssetClass::Conversation)?;
                    let Ok(file) = re_formats::parse_nco(&path, &blob.bytes) else {
                        continue;
                    };
                    conversations.insert(conversation_file_key(&path), file);
                } else if lower.ends_with(".nbs") {
                    let blob = provider.open(&path, AssetClass::Store)?;
                    shops.push((path, re_formats::parse_buy(&blob.bytes)));
                }
            }
        }
        shops.sort_by_key(|(path, _)| path.to_ascii_lowercase());
        Ok(Self {
            texts: Arc::new(texts),
            conversations: Arc::new(conversations),
            shops: Arc::new(shops),
        })
    }
}
