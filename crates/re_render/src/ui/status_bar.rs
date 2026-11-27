//! Status bar drawing.

use super::*;

pub(crate) fn build_status_bar_skin_vertices(
    width: u32,
    height: u32,
    frame: &StatusBarOverlayFrame,
) -> (
    Vec<RolloverTextureVertex>,
    Vec<String>,
    Vec<String>,
    Vec<String>,
) {
    const STATUS_QUADS: [[f32; 4]; 7] = [
        [0.0, 0.0, 256.0, 128.0],
        [256.0, 0.0, 256.0, 128.0],
        [512.0, 0.0, 128.0, 128.0],
        [144.0, 128.0, 128.0, 11.0],
        [272.0, 128.0, 128.0, 11.0],
        [400.0, 128.0, 64.0, 11.0],
        [464.0, 128.0, 32.0, 11.0],
    ];
    let width = width as f32;
    let height = height as f32;
    let show_quest_overlay = frame.quest_checked || frame.quest_flash_visible;
    let show_party_mode = frame.party_mode.is_some_and(|mode| (0..=2).contains(&mode));
    let mut vertices = Vec::with_capacity(
        (7 + usize::from(frame.inventory_checked)
            + usize::from(frame.character_checked)
            + usize::from(frame.discipline_checked)
            + usize::from(show_quest_overlay)
            + usize::from(frame.map_pressed)
            + usize::from(show_party_mode)
            + usize::from(frame.regroup_pressed)
            + frame.party_rows.len().min(4) * 5
            + frame.discipline_slots.len().min(6)
            + usize::from(frame.current_discipline.is_some())
            + frame.quick_use_items.len())
            * 6,
    );
    for authored in STATUS_QUADS {
        push_textured_rect_px(
            &mut vertices,
            width,
            height,
            ui_screen_rect(width, height, authored),
            [0.0, 0.0, 1.0, 1.0],
        );
    }
    if frame.inventory_checked {
        push_textured_rect_px(
            &mut vertices,
            width,
            height,
            ui_screen_rect(width, height, [129.0, 84.0, 26.0, 32.0]),
            [0.0, 0.0, 1.0, 1.0],
        );
    }
    if frame.character_checked {
        push_textured_rect_px(
            &mut vertices,
            width,
            height,
            ui_screen_rect(width, height, [99.0, 84.0, 26.0, 32.0]),
            [0.0, 0.0, 1.0, 1.0],
        );
    }
    if frame.discipline_checked {
        push_textured_rect_px(
            &mut vertices,
            width,
            height,
            ui_screen_rect(width, height, [129.0, 47.0, 26.0, 32.0]),
            [0.0, 0.0, 1.0, 1.0],
        );
    }
    if show_quest_overlay {
        push_textured_rect_px(
            &mut vertices,
            width,
            height,
            ui_screen_rect(width, height, [99.0, 47.0, 26.0, 32.0]),
            [0.0, 0.0, 1.0, 1.0],
        );
    }
    if frame.map_pressed {
        push_textured_rect_px(
            &mut vertices,
            width,
            height,
            ui_screen_rect(width, height, [114.0, 10.0, 26.0, 32.0]),
            [0.0, 0.0, 1.0, 1.0],
        );
    }
    if let Some(mode) = frame.party_mode
        && let Some(rect) = status_bar_party_mode_button_rect(width as u32, height as u32, mode)
    {
        push_textured_rect_px(&mut vertices, width, height, rect, [0.0, 0.0, 1.0, 1.0]);
    }
    if frame.regroup_pressed {
        push_textured_rect_px(
            &mut vertices,
            width,
            height,
            status_bar_regroup_button_rect(width as u32, height as u32),
            [0.0, 0.0, 1.0, 1.0],
        );
    }
    let mut party_texture_names = Vec::new();
    let party_count = frame.party_rows.len().min(4);
    if party_count != 0 {
        let first_x = 320.0 - 66.0 * 0.5 - (party_count.saturating_sub(1) as f32) * 40.0;
        for (slot, row) in frame.party_rows.iter().take(4).enumerate() {
            let x = first_x + slot as f32 * 80.0;
            let selected = row.selected && party_count > 1;
            let background = if selected {
                format!("statusindicatorsselected{slot}")
            } else {
                format!("statusindicators{slot}")
            };
            push_textured_rect_px(
                &mut vertices,
                width,
                height,
                ui_screen_rect(width, height, [x, 2.0, 66.0, 11.0]),
                [0.0, 0.0, 1.0, 1.0],
            );
            party_texture_names.push(background);

            let mut push_progress = |value: i32, max_value: i32, y: f32, texture: &str| {
                let ratio = if max_value > 0 {
                    (value as f32 / max_value as f32).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                if ratio <= 0.0 {
                    return;
                }
                push_textured_rect_px(
                    &mut vertices,
                    width,
                    height,
                    ui_screen_rect(width, height, [x + 5.0, y, 52.0 * ratio, 3.0]),
                    [0.0, 0.0, ratio, 1.0],
                );
                party_texture_names.push(texture.to_owned());
            };
            push_progress(row.health, row.max_health, 9.0, "statusindicators_health");
            if row.uses_mana_and_faith {
                push_progress(row.resource, row.max_resource, 6.0, "statusindicators_mana");
                push_progress(
                    row.secondary,
                    row.max_secondary,
                    3.0,
                    "statusindicators_faith",
                );
            } else {
                push_progress(
                    row.resource,
                    row.max_resource,
                    6.0,
                    "statusindicators_blood",
                );
                push_progress(
                    row.secondary,
                    row.max_secondary,
                    3.0,
                    "statusindicators_frenzy",
                );
            }
            if row.party_active {
                push_textured_rect_px(
                    &mut vertices,
                    width,
                    height,
                    ui_screen_rect(width, height, [x + 59.0, 4.0, 5.0, 7.0]),
                    [0.0, 0.0, 1.0, 1.0],
                );
                party_texture_names.push("statusindicators_party".to_owned());
            }
        }
    }
    let mut discipline_texture_names = Vec::new();
    let mut discipline_slots = frame
        .discipline_slots
        .iter()
        .filter(|entry| (0..6).contains(&entry.slot))
        .collect::<Vec<_>>();
    discipline_slots.sort_by_key(|entry| entry.slot);
    for entry in discipline_slots {
        let Some(rect) = status_bar_discipline_slot_rect(width as u32, height as u32, entry.slot)
        else {
            continue;
        };
        push_textured_rect_px(&mut vertices, width, height, rect, [0.0, 0.0, 1.0, 1.0]);
        discipline_texture_names.push(entry.icon.to_ascii_lowercase());
    }
    if let Some(entry) = frame.current_discipline.as_ref() {
        push_textured_rect_px(
            &mut vertices,
            width,
            height,
            status_bar_current_discipline_rect(width as u32, height as u32),
            [0.0, 0.0, 1.0, 1.0],
        );
        discipline_texture_names.push(entry.icon.to_ascii_lowercase());
    }
    let mut icon_names = Vec::new();
    let mut quick_use_items = frame
        .quick_use_items
        .iter()
        .filter(|item| item.slot_code == 0x200 && item.grid_x < 5)
        .collect::<Vec<_>>();
    quick_use_items.sort_by_key(|item| item.grid_x);
    for item in quick_use_items {
        let Some(rect) = status_bar_quick_use_slot_rect(width as u32, height as u32, item.grid_x)
        else {
            continue;
        };
        push_textured_rect_px(&mut vertices, width, height, rect, [0.0, 0.0, 1.0, 1.0]);
        icon_names.push(item.icon.to_ascii_lowercase());
    }
    (
        vertices,
        party_texture_names,
        discipline_texture_names,
        icon_names,
    )
}

impl UiOverlayPipeline {
    pub fn set_status_bar_skin(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        assets: Option<&StatusBarSkinAssets>,
    ) {
        self.status_bar_skin = assets.and_then(|assets| {
            if assets.pane.len() != 7 {
                return None;
            }
            let upload = |label: &str, asset: &RolloverTextureAsset| {
                upload_rollover_texture(
                    device,
                    queue,
                    &self.rollover_texture_bind_group_layout,
                    &self.rollover_sampler,
                    label,
                    asset,
                )
            };
            Some(StatusBarGpuSkin {
                pane: assets
                    .pane
                    .iter()
                    .enumerate()
                    .map(|(index, asset)| {
                        upload(&format!("ReRedemption status bar {index}"), asset)
                    })
                    .collect::<Option<Vec<_>>>()?,
                inventory_checked: upload(
                    "ReRedemption status bar inventory checked",
                    &assets.inventory_checked,
                ),
                character_checked: upload(
                    "ReRedemption status bar character checked",
                    &assets.character_checked,
                ),
                discipline_checked: upload(
                    "ReRedemption status bar discipline checked",
                    &assets.discipline_checked,
                ),
                quest_checked: upload(
                    "ReRedemption status bar quest checked",
                    &assets.quest_checked,
                ),
                quest_flash: upload("ReRedemption status bar quest flash", &assets.quest_flash),
                map_depressed: upload(
                    "ReRedemption status bar map depressed",
                    &assets.map_depressed,
                ),
                attack_checked: upload(
                    "ReRedemption status bar attack checked",
                    &assets.attack_checked,
                ),
                neutral_checked: upload(
                    "ReRedemption status bar neutral checked",
                    &assets.neutral_checked,
                ),
                defense_checked: upload(
                    "ReRedemption status bar defense checked",
                    &assets.defense_checked,
                ),
                regroup_depressed: upload(
                    "ReRedemption status bar regroup depressed",
                    &assets.regroup_depressed,
                ),
                party_textures: assets
                    .party_textures
                    .iter()
                    .map(|(name, asset)| {
                        Some((
                            name.to_ascii_lowercase(),
                            upload(&format!("ReRedemption status bar party {name}"), asset)?,
                        ))
                    })
                    .collect::<Option<Vec<_>>>()?,
                discipline_icons: assets
                    .discipline_icons
                    .iter()
                    .map(|(name, asset)| {
                        Some((
                            name.to_ascii_lowercase(),
                            upload(&format!("ReRedemption status bar discipline {name}"), asset)?,
                        ))
                    })
                    .collect::<Option<Vec<_>>>()?,
            })
        });
    }
}
