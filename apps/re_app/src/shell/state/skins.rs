//! Loading UI skins, fonts and string tables.

use super::*;

/// Every text there is. Where tables disagree, those all chronicles share have the last word;
/// the texts of the chronicle being played go over these with [`overlay_string_table`].
pub(crate) fn load_window_nls_catalog(
    provider: &re_assets::AssetProvider,
) -> BTreeMap<String, String> {
    fn visit(provider: &re_assets::AssetProvider, directory: &str, tables: &mut Vec<String>) {
        for entry in provider.enumerate(directory) {
            if entry.directory {
                visit(provider, &entry.relative_path, tables);
            } else if entry.relative_path.to_ascii_lowercase().ends_with(".nls") {
                tables.push(entry.relative_path);
            }
        }
    }

    let mut tables = Vec::new();
    visit(provider, "Strings", &mut tables);
    visit(provider, "Misc", &mut tables);
    tables.sort_by_key(|table| match asset_stem_key(table).as_str() {
        added if added.starts_with('_') => 2,
        "system" | "game" | "effects" | "chronicles" => 1,
        _ => 0,
    });
    let mut out = BTreeMap::new();
    for table in &tables {
        overlay_string_table(provider, table, &mut out);
    }
    out
}

/// Puts the texts of `table` over those already in `strings`.
pub(crate) fn overlay_string_table(
    provider: &re_assets::AssetProvider,
    table: &str,
    strings: &mut BTreeMap<String, String>,
) {
    if let Ok(blob) = provider.open(table, re_assets::AssetClass::StringTable) {
        for entry in re_formats::parse_nls(table, &blob.bytes).entries {
            strings.insert(entry.key, entry.text);
        }
    }
}

impl WindowShell {
    /// Takes up the texts of the chronicle about to be played.
    pub(crate) fn read_chronicle_strings(&mut self, chronicle: &str) {
        match re_scene::load_chronicle(&self.provider, chronicle) {
            Ok(info) => {
                for table in &info.string_tables {
                    overlay_string_table(&self.provider, table, &mut self.localized_strings);
                }
            }
            Err(error) => eprintln!("chronicle texts chronicle={chronicle}: {error}"),
        }
    }
}

pub(crate) fn load_window_rollover_font(
    provider: &re_assets::AssetProvider,
) -> Option<re_ui::RolloverBitmapFont> {
    load_window_bitmap_font(provider, r"ui\morpheus15.nfd")
}

pub(crate) fn load_window_bitmap_font(
    provider: &re_assets::AssetProvider,
    path: &str,
) -> Option<re_ui::RolloverBitmapFont> {
    let blob = provider.open(path, re_assets::AssetClass::UiLookup).ok()?;
    let font = re_formats::parse_nfd(&blob.bytes).ok()?;
    Some(re_ui::RolloverBitmapFont {
        nominal_height: font.nominal_height,
        bitmap_width: font.bitmap_width,
        bitmap_height: font.bitmap_height,
        glyphs: std::array::from_fn(|index| {
            let glyph = font.glyphs[index];
            re_ui::RolloverBitmapGlyph {
                advance: glyph.advance,
                bitmap_offset: glyph.bitmap_offset,
                bearing_x: glyph.bearing_x,
                bearing_y: glyph.bearing_y,
                width: glyph.width,
                height: glyph.height,
            }
        }),
        bitmap: font.bitmap,
    })
}

pub(crate) fn load_window_rollover_backgrounds(
    provider: &re_assets::AssetProvider,
) -> Option<re_ui::RolloverBackgroundAssets> {
    fn load(
        provider: &re_assets::AssetProvider,
        path: &str,
    ) -> Option<re_ui::RolloverTextureAsset> {
        let blob = provider.open(path, re_assets::AssetClass::UiLookup).ok()?;
        let image = re_formats::decode_tga(&blob.bytes).ok()?;
        Some(re_ui::RolloverTextureAsset {
            width: u32::from(image.width),
            height: u32::from(image.height),
            rgba_pixels: image.rgba,
        })
    }

    Some(re_ui::RolloverBackgroundAssets {
        left: load(provider, r"ui\Materials\descSmall01.tga")?,
        right: load(provider, r"ui\Materials\descSmall02.tga")?,
    })
}

pub(crate) fn load_window_frontend_menu_skin(
    provider: &re_assets::AssetProvider,
) -> Option<re_ui::FrontendMenuSkinAssets> {
    let read = |path: &str| {
        let file = provider.open(path, re_assets::AssetClass::UiLookup).ok()?;
        Some(re_ui::UiLayout::from_nui(&re_formats::parse_nui(
            &file.bytes,
        )))
    };
    use re_ui::FrontendMenuPage::*;
    let mut pages = std::collections::BTreeMap::new();
    let mut materials = std::collections::BTreeMap::new();
    for (page, file) in [
        (Main, "mainMenu"),
        (SinglePlayer, "sp"),
        (Load, "spLoad"),
        (Save, "spSave"),
        (Credits, "credits"),
        (Options, "options"),
        (Gameplay, "optionsGameplay"),
        (Controls, "optionsControls"),
        (Display, "optionsDisplay"),
        (Advanced, "optionsDisplayAdv"),
        (Sound, "optionsSound"),
    ] {
        let Some(mut layout) = read(&format!(r"ui\{file}.nui")) else {
            eprintln!("Missing menu layout: {file}");
            continue;
        };
        let backgrounds = layout.quads.iter().map(|q| &q.material);
        let images = layout.elements.iter().flat_map(|e| {
            ["bitmap", "rollover", "depressed", "checkedbitmap", "greyed"]
                .into_iter()
                .filter_map(|k| e.attributes.get(k))
        });
        for name in backgrounds.chain(images) {
            if !materials.contains_key(name) {
                if let Some(texture) = load_ui_material(provider, name) {
                    materials.insert(name.clone(), texture);
                } else {
                    eprintln!("Missing menu material: {name}");
                }
            }
        }
        if matches!(page, Main | SinglePlayer | Options) {
            // Localized buttons include a crop of the menu background. Reuse
            // the matching row's left edge when available. Wider unique crops
            // are centered on the SP canvas or on the options row as laid out.
            let rows: Vec<_> = layout.buttons.iter().map(|b| b.rect).collect();
            for button in &mut layout.buttons {
                let Some(image) = button.bitmap.as_ref().and_then(|key| materials.get(key)) else {
                    continue;
                };
                let width = image.width as f32;
                if width > button.rect[2] && image.height as f32 == button.rect[3] {
                    let center = if page == SinglePlayer {
                        320.0
                    } else {
                        button.rect[0] + button.rect[2] * 0.5
                    };
                    button.rect[0] = rows
                        .iter()
                        .find(|row| row[2] == width)
                        .map_or((center - width * 0.5).round(), |row| row[0]);
                    button.rect[2] = width;
                    if let Some(element) =
                        layout.elements.iter_mut().find(|e| e.name == button.name)
                    {
                        element.rect = button.rect;
                    }
                }
            }
        }
        pages.insert(page, layout);
    }
    pages
        .contains_key(&Main)
        .then_some(re_ui::FrontendMenuSkinAssets { pages, materials })
}

pub(crate) fn load_window_escape_menu_skin(
    provider: &re_assets::AssetProvider,
) -> Option<re_ui::EscapeMenuSkinAssets> {
    let load = |name: &str| {
        let blob = provider
            .open(
                format!(r"ui\Materials\{name}.tga"),
                re_assets::AssetClass::UiLookup,
            )
            .ok()?;
        let image = re_formats::decode_tga(&blob.bytes).ok()?;
        Some(re_ui::RolloverTextureAsset {
            width: u32::from(image.width),
            height: u32::from(image.height),
            rgba_pixels: image.rgba,
        })
    };
    let layout_file = provider
        .open(r"ui\escapeMenu.nui", re_assets::AssetClass::UiLookup)
        .ok()?;
    let layout = re_ui::UiLayout::from_nui(&re_formats::parse_nui(&layout_file.bytes));
    Some(re_ui::EscapeMenuSkinAssets {
        background: layout
            .quads
            .iter()
            .map(|quad| load(&quad.material))
            .collect::<Option<Vec<_>>>()?,
        buttons: layout
            .buttons
            .iter()
            .map(|button| {
                Some([
                    load(button.rollover.as_deref()?)?,
                    load(button.depressed.as_deref()?)?,
                ])
            })
            .collect::<Option<Vec<_>>>()?,
        layout,
    })
}

pub(crate) fn load_window_quest_skin(
    provider: &re_assets::AssetProvider,
) -> Option<re_ui::QuestSkinAssets> {
    fn load(
        provider: &re_assets::AssetProvider,
        path: &str,
    ) -> Option<re_ui::RolloverTextureAsset> {
        let blob = provider.open(path, re_assets::AssetClass::UiLookup).ok()?;
        let image = re_formats::decode_tga(&blob.bytes).ok()?;
        Some(re_ui::RolloverTextureAsset {
            width: u32::from(image.width),
            height: u32::from(image.height),
            rgba_pixels: image.rgba,
        })
    }

    let pane = [
        r"ui\Materials\questPane01.tga",
        r"ui\Materials\questPane02.tga",
        r"ui\Materials\questPane03.tga",
        r"ui\Materials\questPane04.tga",
        r"ui\Materials\questPane05.tga",
        r"ui\Materials\questPane06.tga",
        r"ui\Materials\CharacterPane07.tga",
    ]
    .into_iter()
    .map(|path| load(provider, path))
    .collect::<Option<Vec<_>>>()?;
    let mut icon_names = BTreeSet::new();
    for entry in provider.enumerate("quests") {
        if entry.directory || !entry.relative_path.to_ascii_lowercase().ends_with(".nqd") {
            continue;
        }
        let Ok(blob) = provider.open(&entry.relative_path, re_assets::AssetClass::Store) else {
            continue;
        };
        let Some(definition) = re_formats::parse_nqd(&blob.bytes) else {
            continue;
        };
        if definition.icon_template != "-" {
            icon_names.insert(definition.icon_template.clone());
        }
        for item in definition.items {
            if item.icon_template != "-" {
                icon_names.insert(item.icon_template);
            }
        }
    }
    let icons = icon_names
        .into_iter()
        .filter_map(|name| {
            let asset = load(provider, &ui_icon_path(&name))?;
            Some((name, asset))
        })
        .collect();
    Some(re_ui::QuestSkinAssets { pane, icons })
}

/// The file of a UI icon. Item templates and quests name their icons without the `.tga` the
/// files carry.
pub(crate) fn ui_icon_path(name: &str) -> String {
    if std::path::Path::new(name).extension().is_some() {
        format!(r"ui\Icons\{name}")
    } else {
        format!(r"ui\Icons\{name}.tga")
    }
}

pub(crate) fn load_window_inventory_skin(
    provider: &re_assets::AssetProvider,
) -> Option<re_ui::InventorySkinAssets> {
    fn load(
        provider: &re_assets::AssetProvider,
        path: &str,
    ) -> Option<re_ui::RolloverTextureAsset> {
        let blob = provider.open(path, re_assets::AssetClass::UiLookup).ok()?;
        let image = re_formats::decode_tga(&blob.bytes).ok()?;
        Some(re_ui::RolloverTextureAsset {
            width: u32::from(image.width),
            height: u32::from(image.height),
            rgba_pixels: image.rgba,
        })
    }

    let pane = [
        r"ui\Materials\InventoryPane01.tga",
        r"ui\Materials\InventoryPane02.tga",
        r"ui\Materials\InventoryPane03.tga",
        r"ui\Materials\InventoryPane04.tga",
        r"ui\Materials\InventoryPane05.tga",
        r"ui\Materials\InventoryPane06.tga",
        r"ui\Materials\InventoryPane07.tga",
    ]
    .into_iter()
    .map(|path| load(provider, path))
    .collect::<Option<Vec<_>>>()?;
    let mut cache = re_scene::RenderSceneBuildCache::default();
    let metadata = cache.item_template_metadata_catalog(provider).ok()?;
    let icon_names = metadata
        .iter()
        .filter_map(|(_, metadata)| metadata.item_icon_name().map(str::to_owned))
        .collect::<std::collections::BTreeSet<_>>();
    // Each icon comes with the outlined art shown while the pointer is over the item.
    let icons = icon_names
        .into_iter()
        .flat_map(|name| [re_ui::hovered_icon_name(&name), name])
        .filter_map(|name| {
            let asset = load(provider, &ui_icon_path(&name))?;
            Some((name, asset))
        })
        .collect();
    let vault = load_window_vault_skin(provider);
    Some(re_ui::InventorySkinAssets { pane, icons, vault })
}

/// The image of a piece of UI art. Some layouts name their art with the file's extension, some
/// without.
fn load_ui_material(
    provider: &re_assets::AssetProvider,
    material: &str,
) -> Option<re_ui::RolloverTextureAsset> {
    let extension = if material.contains('.') { "" } else { ".tga" };
    let path = format!(r"ui\Materials\{material}{extension}");
    let blob = provider.open(&path, re_assets::AssetClass::UiLookup).ok()?;
    let image = re_formats::decode_tga(&blob.bytes).ok()?;
    Some(re_ui::RolloverTextureAsset {
        width: u32::from(image.width),
        height: u32::from(image.height),
        rgba_pixels: image.rgba,
    })
}

/// The bar that shows how much blood is left in the one drunk from: pictures and their places,
/// from the corner of the bar.
#[derive(Debug, Clone, Default)]
pub(crate) struct FeedBarSkin {
    pub(crate) art: Vec<(String, [f32; 4])>,
    /// The full measure of blood, cut short as it runs out.
    pub(crate) fill: Option<(String, [f32; 4])>,
}

/// The layouts and pictures of the panels that lie over the rest of the UI.
pub(crate) struct WindowPanelSkin {
    pub(crate) message: re_ui::DialogBoxLayout,
    pub(crate) input: re_ui::DialogBoxLayout,
    /// What is on show while a scene loads.
    pub(crate) loading: re_ui::UiPanelFrame,
    pub(crate) feed_bar: FeedBarSkin,
    /// By material name.
    pub(crate) pictures: BTreeMap<String, re_ui::RolloverTextureAsset>,
}

impl Default for WindowPanelSkin {
    fn default() -> Self {
        Self {
            message: re_ui::DialogBoxLayout::message(),
            input: re_ui::DialogBoxLayout::input(),
            loading: re_ui::UiPanelFrame::default(),
            feed_bar: FeedBarSkin::default(),
            pictures: BTreeMap::new(),
        }
    }
}

pub(crate) fn load_window_panel_skin(provider: &re_assets::AssetProvider) -> WindowPanelSkin {
    let layout_of = |path: &str| {
        let file = provider
            .open(path, re_assets::AssetClass::UiLookup)
            .map(|file| re_formats::parse_nui(&file.bytes));
        file.map(|file| re_ui::UiLayout::from_nui(&file))
            .unwrap_or_default()
    };
    let mut skin = WindowPanelSkin::default();
    skin.message = skin.message.read(&layout_of(r"ui\messageBox.nui"), "mb");
    skin.input = skin.input.read(&layout_of(r"ui\inputBox.nui"), "ib");
    let loading = layout_of(r"ui\LoadScreen.nui").quads.into_iter();
    skin.loading.art = loading.map(|quad| (quad.material, quad.rect)).collect();
    let feed_bar = layout_of(r"ui\feedBar.nui");
    skin.feed_bar = FeedBarSkin {
        art: (feed_bar.quads.into_iter())
            .map(|quad| (quad.material, quad.rect))
            .collect(),
        fill: feed_bar
            .elements
            .iter()
            .find(|element| element.name.eq_ignore_ascii_case("feedProgress"))
            .and_then(|bar| Some((bar.attributes.get("fillbitmap")?.clone(), bar.rect))),
    };
    let loading = (skin.loading.art.iter())
        .chain(&skin.feed_bar.art)
        .chain(&skin.feed_bar.fill)
        .map(|(material, _)| material);
    skin.pictures = skin
        .message
        .materials()
        .chain(loading)
        .chain(skin.input.materials())
        .map(String::as_str)
        .chain([GOLD_BUTTON_PRESSED])
        .filter_map(|name| Some((name.to_owned(), load_ui_material(provider, name)?)))
        .collect();
    skin
}

/// The shop's pane from `ui\buySellPane.nui`, with its art.
pub(crate) fn load_window_buy_sell_skin(
    provider: &re_assets::AssetProvider,
) -> Option<re_ui::BuySellSkinAssets> {
    let file = provider
        .open(r"ui\buySellPane.nui", re_assets::AssetClass::UiLookup)
        .ok()?;
    let layout = re_ui::BuySellLayout::from_layout(&re_ui::UiLayout::from_nui(
        &re_formats::parse_nui(&file.bytes),
    ));
    let pane = layout
        .pane
        .iter()
        .map(|quad| load_ui_material(provider, &quad.material))
        .collect::<Option<Vec<_>>>()?;
    Some(re_ui::BuySellSkinAssets {
        pane,
        slider: load_ui_material(provider, &layout.slider)?,
        buy_depressed: load_ui_material(provider, &layout.buy_button.depressed)?,
        buy_greyed: load_ui_material(provider, &layout.buy_button.greyed)?,
        sell_depressed: load_ui_material(provider, &layout.sell_button.depressed)?,
        sell_greyed: load_ui_material(provider, &layout.sell_button.greyed)?,
        done_depressed: load_ui_material(provider, &layout.done_button.depressed)?,
        layout,
    })
}

/// The window books and letters are read in, from `ui\ReadTextBox.nui`, with its art.
pub(crate) fn load_window_read_text_skin(
    provider: &re_assets::AssetProvider,
) -> Option<re_ui::ReadTextSkinAssets> {
    let file = provider
        .open(r"ui\ReadTextBox.nui", re_assets::AssetClass::UiLookup)
        .ok()?;
    let layout = re_ui::ReadTextLayout::from_layout(&re_ui::UiLayout::from_nui(
        &re_formats::parse_nui(&file.bytes),
    ));
    let pane = layout
        .pane
        .iter()
        .map(|quad| load_ui_material(provider, &quad.material))
        .collect::<Option<Vec<_>>>()?;
    Some(re_ui::ReadTextSkinAssets {
        pane,
        slider: load_ui_material(provider, &layout.slider)?,
        ok_depressed: load_ui_material(provider, &layout.ok_depressed)?,
        layout,
    })
}

/// The conversation's boxes from `ui\subtitle.nui` and `ui\conversationPane.nui`, with the
/// answer box's art.
pub(crate) fn load_window_conversation_skin(
    provider: &re_assets::AssetProvider,
) -> Option<re_ui::ConversationSkinAssets> {
    let layout_of = |path: &str| {
        provider
            .open(path, re_assets::AssetClass::UiLookup)
            .ok()
            .map(|file| re_ui::UiLayout::from_nui(&re_formats::parse_nui(&file.bytes)))
    };
    let layout = re_ui::ConversationLayout::from_layouts(
        layout_of(r"ui\subtitle.nui").as_ref(),
        layout_of(r"ui\conversationPane.nui").as_ref(),
    );
    let pane = layout
        .choice_pane
        .iter()
        .map(|quad| load_ui_material(provider, &quad.material))
        .collect::<Option<Vec<_>>>()?;
    Some(re_ui::ConversationSkinAssets { layout, pane })
}

/// The vault pane's layout and art from `ui\VaultPane.nui`.
fn load_window_vault_skin(provider: &re_assets::AssetProvider) -> Option<re_ui::VaultSkinAssets> {
    fn load(
        provider: &re_assets::AssetProvider,
        path: &str,
    ) -> Option<re_ui::RolloverTextureAsset> {
        let blob = provider.open(path, re_assets::AssetClass::UiLookup).ok()?;
        let image = re_formats::decode_tga(&blob.bytes).ok()?;
        Some(re_ui::RolloverTextureAsset {
            width: u32::from(image.width),
            height: u32::from(image.height),
            rgba_pixels: image.rgba,
        })
    }

    let layout_file = provider
        .open(r"ui\VaultPane.nui", re_assets::AssetClass::UiLookup)
        .ok()?;
    let layout = re_ui::VaultLayout::from_layout(&re_ui::UiLayout::from_nui(
        &re_formats::parse_nui(&layout_file.bytes),
    ));
    let pane = layout
        .pane
        .iter()
        .map(|quad| load(provider, &format!(r"ui\Materials\{}.tga", quad.material)))
        .collect::<Option<Vec<_>>>()?;
    Some(re_ui::VaultSkinAssets {
        layout,
        pane,
        ok_depressed: load(provider, r"ui\Materials\OKButtonDep.tga")?,
    })
}

/// The pictures a button wears that strikes, takes or talks: those of the game's cursors.
pub(crate) fn load_window_touch_art(
    provider: &re_assets::AssetProvider,
) -> [Option<re_ui::RolloverTextureAsset>; 4] {
    let names = [
        "cursorAttack",
        "cursorPickup",
        "cursorTalk",
        "cursorDefault",
    ];
    names.map(|name| {
        let path = format!(r"ui\Materials\{name}.tga");
        let blob = provider.open(&path, re_assets::AssetClass::UiLookup).ok()?;
        let image = re_formats::decode_tga(&blob.bytes).ok()?;
        Some(re_ui::RolloverTextureAsset {
            width: u32::from(image.width),
            height: u32::from(image.height),
            rgba_pixels: image.rgba,
        })
    })
}

/// How big a discipline's icon is, and how big the one of the chosen discipline.
const DISCIPLINE_ICON_SIZE: [u32; 2] = [27, 32];
const BIG_DISCIPLINE_ICON_SIZE: [u32; 2] = [40, 48];

/// The icons of all disciplines whose files' names end with `ending`. The files keep padding
/// at the top and right of an icon, which is cut off here.
fn load_window_discipline_icons(
    provider: &re_assets::AssetProvider,
    ending: &str,
    [width, height]: [u32; 2],
) -> Vec<(String, re_ui::RolloverTextureAsset)> {
    let Ok(blob) = provider.open("misc/game.ndd", re_assets::AssetClass::Store) else {
        return Vec::new();
    };
    let mut loaded: Vec<(String, re_ui::RolloverTextureAsset)> = Vec::new();
    for definition in re_formats::parse_ndd(&blob.bytes).definitions {
        let icon = definition.icon;
        if loaded
            .iter()
            .any(|(name, _)| name.eq_ignore_ascii_case(&icon))
        {
            continue;
        }
        let path = format!(r"ui\Icons\{icon}{ending}.tga");
        let Ok(blob) = provider.open(&path, re_assets::AssetClass::UiLookup) else {
            continue;
        };
        if let Ok(image) = re_formats::decode_tga(&blob.bytes) {
            let art = re_ui::RolloverTextureAsset {
                width: u32::from(image.width),
                height: u32::from(image.height),
                rgba_pixels: image.rgba,
            };
            loaded.push((icon, art.bottom_left(width, height)));
        }
    }
    loaded
}

pub(crate) fn load_window_status_bar_skin(
    provider: &re_assets::AssetProvider,
) -> Option<re_ui::StatusBarSkinAssets> {
    fn load(
        provider: &re_assets::AssetProvider,
        path: &str,
    ) -> Option<re_ui::RolloverTextureAsset> {
        let blob = provider.open(path, re_assets::AssetClass::UiLookup).ok()?;
        let image = re_formats::decode_tga(&blob.bytes).ok()?;
        Some(re_ui::RolloverTextureAsset {
            width: u32::from(image.width),
            height: u32::from(image.height),
            rgba_pixels: image.rgba,
        })
    }

    let layout_file = provider
        .open(r"ui\statusBarSP.nui", re_assets::AssetClass::UiLookup)
        .ok()?;
    let layout = re_ui::StatusBarLayout::from_layout(&re_ui::UiLayout::from_nui(
        &re_formats::parse_nui(&layout_file.bytes),
    ));
    let pane = layout
        .pane
        .iter()
        .map(|quad| load(provider, &format!(r"ui\Materials\{}.tga", quad.material)))
        .collect::<Option<Vec<_>>>()?;
    let mut discipline_icons = load_window_discipline_icons(provider, "", DISCIPLINE_ICON_SIZE);
    // The chosen discipline is shown bigger, with art of its own.
    let big = load_window_discipline_icons(provider, "_L", BIG_DISCIPLINE_ICON_SIZE);
    for (name, small) in discipline_icons.clone() {
        let own = big
            .iter()
            .find(|(icon, _)| icon.eq_ignore_ascii_case(&name));
        let art = own.map_or(small, |(_, art)| art.clone());
        discipline_icons.push((re_ui::big_discipline_icon(&name), art));
    }
    Some(re_ui::StatusBarSkinAssets {
        layout,
        pane,
        inventory_checked: load(provider, r"ui\Materials\spsbInventoryButtonDep.tga")?,
        character_checked: load(provider, r"ui\Materials\spsbCharacterButtonDep.tga")?,
        discipline_checked: load(provider, r"ui\Materials\spsbDisciplinesButtonDep.tga")?,
        quest_checked: load(provider, r"ui\Materials\spsbQuestButtonDep.tga")?,
        quest_flash: load(provider, r"ui\Materials\ButtonFlash.tga")?,
        map_depressed: load(provider, r"ui\Materials\spsbMapButtonDep.tga")?,
        attack_checked: load(provider, r"ui\Materials\spsbAttackButtonDep.tga")?,
        neutral_checked: load(provider, r"ui\Materials\spsbNeutralButtonDep.tga")?,
        defense_checked: load(provider, r"ui\Materials\spsbDefensiveButtonDep.tga")?,
        regroup_depressed: load(provider, r"ui\Materials\spsbRegroupButtonDep.tga")?,
        message_slider: load(provider, r"ui\Materials\StatusBarSlider.tga")?,
        party_textures: [
            "statusIndicators0",
            "statusIndicatorsSelected0",
            "statusIndicators1",
            "statusIndicatorsSelected1",
            "statusIndicators2",
            "statusIndicatorsSelected2",
            "statusIndicators3",
            "statusIndicatorsSelected3",
            "StatusIndicators_Health",
            "StatusIndicators_Blood",
            "StatusIndicators_Mana",
            "StatusIndicators_Frenzy",
            "StatusIndicators_Faith",
            "StatusIndicators_party",
        ]
        .into_iter()
        .map(|name| {
            Some((
                name.to_ascii_lowercase(),
                load(provider, &format!(r"ui\Materials\{name}.tga"))?,
            ))
        })
        .collect::<Option<Vec<_>>>()?,
        discipline_icons,
    })
}

pub(crate) fn load_window_map_skin(
    provider: &re_assets::AssetProvider,
    plan: &re_scene::ChronicleMapPlan,
) -> re_ui::MapSkinAssets {
    fn texture_filename(name: &str) -> String {
        let leaf = name
            .replace('/', "\\")
            .rsplit('\\')
            .next()
            .unwrap_or(name)
            .to_owned();
        if leaf.rsplit_once('.').is_some() {
            leaf
        } else {
            format!("{leaf}.tga")
        }
    }

    fn load(
        provider: &re_assets::AssetProvider,
        name: &str,
    ) -> Option<re_ui::RolloverTextureAsset> {
        let filename = texture_filename(name);
        let path = format!(r"ui\Materials\{filename}");
        let blob = provider.open(&path, re_assets::AssetClass::UiLookup).ok()?;
        let image = re_formats::decode_tga(&blob.bytes).ok()?;
        Some(re_ui::RolloverTextureAsset {
            width: u32::from(image.width),
            height: u32::from(image.height),
            rgba_pixels: image.rgba,
        })
    }

    let mut names = BTreeSet::new();
    names.extend(
        plan.backgrounds
            .iter()
            .map(|background| background.material.clone()),
    );
    for marker in &plan.markers {
        let bitmaps = re_scene::chronicle_map_indicator_bitmaps(marker.style);
        names.insert(bitmaps.normal.to_owned());
        names.insert(bitmaps.over.to_owned());
    }
    if let Some(name) = plan.close_button_bitmap.as_ref() {
        names.insert(name.clone());
    }
    if let Some(name) = plan.close_button_depressed_bitmap.as_ref() {
        names.insert(name.clone());
    }

    re_ui::MapSkinAssets {
        textures: names
            .into_iter()
            .filter_map(|name| load(provider, &name).map(|asset| (name, asset)))
            .collect(),
    }
}

pub(crate) fn load_window_advancement_skin(
    provider: &re_assets::AssetProvider,
) -> Option<re_ui::AdvancementSkinAssets> {
    fn load(
        provider: &re_assets::AssetProvider,
        path: &str,
    ) -> Option<re_ui::RolloverTextureAsset> {
        let blob = provider.open(path, re_assets::AssetClass::UiLookup).ok()?;
        let image = re_formats::decode_tga(&blob.bytes).ok()?;
        Some(re_ui::RolloverTextureAsset {
            width: u32::from(image.width),
            height: u32::from(image.height),
            rgba_pixels: image.rgba,
        })
    }

    let load_many = |paths: &[&str]| {
        paths
            .iter()
            .map(|path| load(provider, path))
            .collect::<Option<Vec<_>>>()
    };
    let load_numbered = |prefix: &str, count: usize| {
        (0..count)
            .map(|index| {
                let path = format!(r"ui\Materials\{prefix}{index}.tga");
                load(provider, &path)
            })
            .collect::<Option<Vec<_>>>()
    };
    let group_icons = provider
        .open("misc/game.ndg", re_assets::AssetClass::Store)
        .ok()
        .map(|blob| re_formats::parse_ndg(&blob.bytes))
        .map(|table| {
            let mut loaded = Vec::new();
            for definition in table.definitions {
                if loaded
                    .iter()
                    .any(|(name, _): &(String, re_ui::RolloverTextureAsset)| {
                        name.eq_ignore_ascii_case(&definition.icon)
                    })
                {
                    continue;
                }
                let path = format!(r"ui\Materials\{}", definition.icon);
                if let Some(asset) = load(provider, &path) {
                    loaded.push((definition.icon, asset));
                }
            }
            loaded
        })
        .unwrap_or_default();
    let clan_icons = provider
        .open("misc/game.ncd", re_assets::AssetClass::Store)
        .ok()
        .map(|blob| re_formats::parse_ncd(&blob.bytes))
        .map(|table| {
            let mut loaded = Vec::new();
            for definition in table.definitions {
                if loaded
                    .iter()
                    .any(|(name, _): &(String, re_ui::RolloverTextureAsset)| {
                        name.eq_ignore_ascii_case(&definition.icon)
                    })
                {
                    continue;
                }
                let path = format!(r"ui\Icons\{}.tga", definition.icon);
                if let Some(asset) = load(provider, &path) {
                    loaded.push((definition.icon, asset));
                }
            }
            loaded
        })
        .unwrap_or_default();
    let discipline_icons = load_window_discipline_icons(provider, "", DISCIPLINE_ICON_SIZE);
    let discipline_rollover_icons =
        load_window_discipline_icons(provider, "_R", DISCIPLINE_ICON_SIZE);
    Some(re_ui::AdvancementSkinAssets {
        character_pane: load_many(&[
            r"ui\Materials\CharacterPane01.tga",
            r"ui\Materials\CharacterPane02.tga",
            r"ui\Materials\CharacterPane03.tga",
            r"ui\Materials\CharacterPane04.tga",
            r"ui\Materials\CharacterPane05.tga",
            r"ui\Materials\CharacterPane06.tga",
            r"ui\Materials\CharacterPane07.tga",
        ])?,
        discipline_pane: load_many(&[
            r"ui\Materials\disciplinepane01.tga",
            r"ui\Materials\disciplinepane02.tga",
            r"ui\Materials\disciplinepane03.tga",
            r"ui\Materials\disciplinepane04.tga",
            r"ui\Materials\disciplinepane05.tga",
            r"ui\Materials\disciplinepane06.tga",
            r"ui\Materials\InventoryPane07.tga",
        ])?,
        status_bar: load_many(&[
            r"ui\Materials\statusbaradv01.tga",
            r"ui\Materials\statusbaradv02.tga",
            r"ui\Materials\statusbaradv03.tga",
            r"ui\Materials\statusbaradv04.tga",
            r"ui\Materials\statusbaradv05.tga",
            r"ui\Materials\statusbaradv06.tga",
        ])?,
        add_stat: load(provider, r"ui\Materials\addstatbutton.tga")?,
        add_stat_grey: load(provider, r"ui\Materials\addstatbuttongrey.tga")?,
        add_stat_depressed: load(provider, r"ui\Materials\addStatButtonDepressed.tga")?,
        learn: load(provider, r"ui\Materials\learnbutton.tga")?,
        learn_grey: load(provider, r"ui\Materials\learnbuttongrey.tga")?,
        learn_depressed: load(provider, r"ui\Materials\learnButtonDep.tga")?,
        tab_checked: load(provider, r"ui\Materials\disciplinetab1.tga")?,
        tab_unchecked: load(provider, r"ui\Materials\disciplinetab2.tga")?,
        tab_scroll_left_grey: load(provider, r"ui\Materials\discscrollleftbuttongrey.tga")?,
        tab_scroll_right_grey: load(provider, r"ui\Materials\discscrollrightbuttongrey.tga")?,
        discipline_scroll_up_grey: load(provider, r"ui\Materials\discscrollupbuttongrey.tga")?,
        discipline_scroll_down_grey: load(provider, r"ui\Materials\discscrolldownbuttongrey.tga")?,
        tab_scroll_left_depressed: load(provider, r"ui\Materials\discScrollLeftButtonDep.tga")?,
        tab_scroll_right_depressed: load(provider, r"ui\Materials\discScrollRightButtonDep.tga")?,
        discipline_scroll_up_depressed: load(provider, r"ui\Materials\discScrollUpButtonDep.tga")?,
        discipline_scroll_down_depressed: load(
            provider,
            r"ui\Materials\discScrollDownButtonDep.tga",
        )?,
        reset_depressed: load(provider, r"ui\Materials\ADVresetDep.tga")?,
        ok_depressed: load(provider, r"ui\Materials\ADVokDep.tga")?,
        discipline_levels: load_many(&[
            r"ui\Materials\disclevels0.tga",
            r"ui\Materials\disclevels1.tga",
            r"ui\Materials\disclevels2.tga",
            r"ui\Materials\disclevels3.tga",
            r"ui\Materials\disclevels4.tga",
            r"ui\Materials\disclevels5.tga",
        ])?,
        elemental_soak_slices: ["PieFire", "PieSun", "PieHoly", "PieIce", "PieElectric"]
            .into_iter()
            .map(|prefix| load_numbered(prefix, 7))
            .collect::<Option<Vec<_>>>()?,
        damage_icons: load_many(&[
            r"ui\Materials\BashIcon.tga",
            r"ui\Materials\lethalIcon.tga",
            r"ui\Materials\AggravatedIcon.tga",
            r"ui\Materials\ElectricIcon.tga",
            r"ui\Materials\FireIcon.tga",
            r"ui\Materials\SunIcon.tga",
            r"ui\Materials\HolyIcon.tga",
            r"ui\Materials\IceIcon.tga",
        ])?,
        progress_bars: load_many(&[
            r"ui\Materials\bloodPoolBar.tga",
            r"ui\Materials\manaBar.tga",
            r"ui\Materials\healthBar.tga",
            r"ui\Materials\frenzyBar.tga",
            r"ui\Materials\faithBar.tga",
            r"ui\Materials\humanityBar.tga",
        ])?,
        resource_labels: load_many(&[
            r"ui\Materials\charManaLabel.tga",
            r"ui\Materials\charFaithLabel.tga",
        ])?,
        clan_icons,
        discipline_icons,
        discipline_rollover_icons,
        group_icons,
    })
}

#[test]
#[ignore = "set GAME_DATA to a local game installation"]
fn frontend_menu_loads_game_layouts() {
    let mut provider = re_assets::AssetProvider::new();
    re_assets::mount_default_game_data(&mut provider, std::env::var("GAME_DATA").unwrap()).unwrap();
    let skin = load_window_frontend_menu_skin(&provider).unwrap();
    use re_ui::FrontendMenuPage::*;
    assert_eq!(skin.pages.len(), 11);
    let save = skin.layout(Save);
    assert_eq!(save.element("spSaveList").unwrap().kind, "textlistbox");
    assert!(Save.button_enabled(&save.buttons[save.button_index("spSaveCancelButton").unwrap()]));
    assert!(Save.button_enabled(&save.buttons[save.button_index("spSaveSaveButton").unwrap()]));
    assert!(
        skin.layout(SinglePlayer)
            .button_index("spLoadButton")
            .is_some()
    );
    let load = skin.layout(Load);
    assert_eq!(load.element("spLoadList").unwrap().kind, "textlistbox");
    assert!(load.element("spLoadScrollBar").is_some());
    assert!(Load.button_enabled(&load.buttons[load.button_index("spLoadCancelButton").unwrap()]));
    assert!(Load.button_enabled(&load.buttons[load.button_index("spLoadLoadButton").unwrap()]));
    let main = skin.layout(Main);
    for (page, name, unlocalized, localized) in [
        (Main, "mmOptionsButton", [262., 119.], [228., 182.]),
        (Main, "mmQuitButton", [287., 64.], [262., 119.]),
        (SinglePlayer, "spLoadButton", [228., 182.], [192., 256.]),
        (SinglePlayer, "spMainMenuButton", [228., 182.], [192., 256.]),
        (Options, "opControlsButton", [241., 159.], [224., 194.]),
        (Options, "opDoneButton", [278., 86.], [262., 119.]),
    ] {
        let layout = skin.layout(page);
        let button = &layout.buttons[layout.button_index(name).unwrap()];
        let width = skin.materials[button.bitmap.as_ref().unwrap()].width as f32;
        let expected = if width == localized[1] {
            localized
        } else {
            unlocalized
        };
        assert_eq!([button.rect[0], button.rect[2]], expected);
        assert_eq!(layout.element(name).unwrap().rect, button.rect);
    }
    let mp = &main.buttons[main.button_index("mmMultiPlayerButton").unwrap()];
    assert!(!Main.button_enabled(mp));
    assert!(skin.materials.contains_key(mp.greyed.as_ref().unwrap()));
    assert!(skin.layout(Credits).button_index("closeButton").is_some());
    assert_eq!(skin.layout(Credits).music.as_deref(), Some("DA_Boss_2"));
    let credits = provider
        .open("credits.nls", re_assets::AssetClass::StringTable)
        .unwrap();
    assert!(
        !re_formats::parse_nls("credits", &credits.bytes)
            .entries
            .is_empty()
    );
    let ui = provider
        .open("ui.nag", re_assets::AssetClass::Sound)
        .unwrap();
    for mode in [
        "buttonrollover",
        "buttondepress",
        "buttonrelease",
        "volumetest",
    ] {
        assert!(
            !loaded_foley_mode_entries(&provider, &String::from_utf8_lossy(&ui.bytes), mode)
                .is_empty(),
            "{mode}"
        );
    }
    assert_eq!(skin.layout(Main).music.as_deref(), Some("RedemptionTheme"));
    for layout in skin.pages.values() {
        assert!(!layout.quads.is_empty());
        assert!(!layout.buttons.is_empty());
        for quad in &layout.quads {
            assert!(
                skin.materials.contains_key(&quad.material),
                "{}",
                quad.material
            );
        }
        for button in &layout.buttons {
            for material in [&button.bitmap, &button.rollover, &button.depressed]
                .into_iter()
                .flatten()
            {
                assert!(skin.materials.contains_key(material), "{material}");
            }
        }
    }
    assert!(
        skin.layout(Main)
            .button_index("mmSinglePlayerButton")
            .is_some()
    );
    assert!(
        skin.layout(SinglePlayer)
            .button_index("spNewButton")
            .is_some()
    );
}
