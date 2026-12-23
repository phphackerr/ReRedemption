//! Status bar drawing.

use super::*;

pub(crate) fn build_status_bar_skin_vertices(
    width: u32,
    height: u32,
    layout: &StatusBarLayout,
    pane_uv: &[[f32; 4]],
    frame: &StatusBarOverlayFrame,
    icon_size: &dyn Fn(&str) -> Option<[f32; 2]>,
) -> (
    Vec<RolloverTextureVertex>,
    Vec<String>,
    Vec<String>,
    Vec<String>,
) {
    let width = width as f32;
    let height = height as f32;
    let show_quest_overlay = frame.quest_checked || frame.quest_flash_visible;
    let show_party_mode = frame.party_mode.is_some_and(|mode| (0..=2).contains(&mode));
    let mut vertices = Vec::with_capacity(
        (layout.pane.len()
            + 1
            + usize::from(frame.inventory_checked)
            + usize::from(frame.character_checked)
            + usize::from(frame.discipline_checked)
            + usize::from(show_quest_overlay)
            + usize::from(frame.map_pressed)
            + usize::from(show_party_mode)
            + usize::from(frame.regroup_pressed)
            + 1
            + frame.party_rows.len().min(4) * 5
            + frame.discipline_slots.len().min(6)
            + usize::from(frame.current_discipline.is_some())
            + frame.quick_use_items.len())
            * 6,
    );
    for (index, quad) in layout.pane.iter().enumerate() {
        push_textured_rect_px(
            &mut vertices,
            width,
            height,
            ui_screen_rect(width, height, quad.rect),
            pane_uv.get(index).copied().unwrap_or([0.0, 0.0, 1.0, 1.0]),
        );
    }
    // The heads' strip is always there: black, with the heads over it when the party has any.
    push_textured_rect_px(
        &mut vertices,
        width,
        height,
        status_bar_heads_screen_rect(width as u32, height as u32),
        [0.0, 0.0, 1.0, 1.0],
    );
    if frame.inventory_checked {
        push_textured_rect_px(
            &mut vertices,
            width,
            height,
            ui_screen_rect(width, height, layout.inventory_button),
            [0.0, 0.0, 1.0, 1.0],
        );
    }
    if frame.character_checked {
        push_textured_rect_px(
            &mut vertices,
            width,
            height,
            ui_screen_rect(width, height, layout.character_button),
            [0.0, 0.0, 1.0, 1.0],
        );
    }
    if frame.discipline_checked {
        push_textured_rect_px(
            &mut vertices,
            width,
            height,
            ui_screen_rect(width, height, layout.discipline_button),
            [0.0, 0.0, 1.0, 1.0],
        );
    }
    if show_quest_overlay {
        push_textured_rect_px(
            &mut vertices,
            width,
            height,
            ui_screen_rect(width, height, layout.quest_button),
            [0.0, 0.0, 1.0, 1.0],
        );
    }
    if frame.map_pressed {
        push_textured_rect_px(
            &mut vertices,
            width,
            height,
            ui_screen_rect(width, height, layout.map_button),
            [0.0, 0.0, 1.0, 1.0],
        );
    }
    if let Some(mode) = frame.party_mode
        && let Some(rect) = layout.party_mode_button_rect(width as u32, height as u32, mode)
    {
        push_textured_rect_px(&mut vertices, width, height, rect, [0.0, 0.0, 1.0, 1.0]);
    }
    if frame.regroup_pressed {
        push_textured_rect_px(
            &mut vertices,
            width,
            height,
            layout.regroup_button_rect(width as u32, height as u32),
            [0.0, 0.0, 1.0, 1.0],
        );
    }
    push_textured_rect_px(
        &mut vertices,
        width,
        height,
        ui_screen_rect(width, height, frame.message_slider),
        [0.0, 0.0, 1.0, 1.0],
    );
    let mut party_texture_names = Vec::new();
    let party_count = frame.party_rows.len().min(4);
    if party_count != 0 {
        for (slot, row) in frame.party_rows.iter().take(4).enumerate() {
            let Some(offset) = layout.party_slot_offset(party_count, slot) else {
                continue;
            };
            let moved = |[x, y, w, h]: [f32; 4]| [x + offset, y, w, h];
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
                ui_screen_rect(width, height, moved(layout.party_indicator)),
                [0.0, 0.0, 1.0, 1.0],
            );
            party_texture_names.push(background);

            let mut push_progress = |value: i32, max_value: i32, bar: usize, texture: &str| {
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
                    {
                        let [x, y, w, h] = moved(layout.party_bars[bar]);
                        ui_screen_rect(width, height, [x, y, w * ratio, h])
                    },
                    [0.0, 0.0, ratio, 1.0],
                );
                party_texture_names.push(texture.to_owned());
            };
            push_progress(row.health, row.max_health, 0, "statusindicators_health");
            if row.uses_mana_and_faith {
                push_progress(row.resource, row.max_resource, 1, "statusindicators_mana");
                push_progress(
                    row.secondary,
                    row.max_secondary,
                    2,
                    "statusindicators_faith",
                );
            } else {
                push_progress(row.resource, row.max_resource, 1, "statusindicators_blood");
                push_progress(
                    row.secondary,
                    row.max_secondary,
                    2,
                    "statusindicators_frenzy",
                );
            }
            if row.party_active {
                push_textured_rect_px(
                    &mut vertices,
                    width,
                    height,
                    ui_screen_rect(width, height, moved(layout.party_checkbox)),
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
        let Some(rect) = layout.discipline_slot_rect(width as u32, height as u32, entry.slot)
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
            layout.current_discipline_rect(width as u32, height as u32),
            [0.0, 0.0, 1.0, 1.0],
        );
        discipline_texture_names.push(big_discipline_icon(&entry.icon).to_ascii_lowercase());
    }
    let mut icon_names = Vec::new();
    let mut quick_use_items = frame
        .quick_use_items
        .iter()
        .filter(|item| item.slot_code == 0x200 && item.grid_x < layout.quick_use_columns)
        .collect::<Vec<_>>();
    quick_use_items.sort_by_key(|item| item.grid_x);
    // Belt icons are drawn like the inventory's: one texel per unit, cut to their cell.
    let [belt_x, belt_y, belt_width, belt_height] = layout.quick_use;
    let cell_width = (belt_width / layout.quick_use_columns.max(1) as f32).floor();
    for item in quick_use_items {
        let icon = inventory_item_icon_name(item, |name| icon_size(name).is_some());
        let ([icon_width, icon_height], uv) =
            inventory_icon_extent([cell_width, belt_height], icon_size(&icon));
        let authored = [
            belt_x + item.grid_x as f32 * cell_width,
            belt_y,
            icon_width,
            icon_height,
        ];
        push_textured_rect_px(
            &mut vertices,
            width,
            height,
            ui_screen_rect(width, height, authored),
            uv,
        );
        icon_names.push(icon);
    }
    (
        vertices,
        party_texture_names,
        discipline_texture_names,
        icon_names,
    )
}

impl UiOverlayPipeline {
    /// Gives the bar the scene its party's heads are drawn with, or takes it away. The scene
    /// draws into `color_format`.
    pub fn set_status_bar_heads(
        &mut self,
        scene: Option<crate::SceneRenderPipeline>,
        color_format: wgpu::TextureFormat,
    ) {
        self.status_bar_heads = scene.map(|scene| StatusBarHeads::new(scene, color_format));
    }

    /// The scene the party's heads are drawn with.
    pub fn status_bar_heads_scene_mut(&mut self) -> Option<&mut crate::SceneRenderPipeline> {
        self.status_bar_heads.as_mut().map(|heads| &mut heads.scene)
    }

    pub fn set_status_bar_skin(
        &mut self,
        device: &wgpu::Device,
        queue: &crate::FrameQueue,
        assets: Option<&StatusBarSkinAssets>,
    ) {
        self.status_bar_skin = assets.and_then(|assets| {
            if assets.pane.len() != assets.layout.pane.len() {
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
                layout: assets.layout.clone(),
                pane: assets
                    .pane
                    .iter()
                    .enumerate()
                    .map(|(index, asset)| {
                        upload(&format!("ReRedemption status bar {index}"), asset)
                    })
                    .collect::<Option<Vec<_>>>()?,
                pane_uv: assets
                    .layout
                    .pane
                    .iter()
                    .zip(&assets.pane)
                    .map(|(quad, asset)| {
                        ui_layout_quad_uv(quad.rect, [asset.width, asset.height])
                    })
                    .collect(),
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
                message_slider: upload(
                    "ReRedemption status bar message slider",
                    &assets.message_slider,
                ),
                heads_backdrop: upload(
                    "ReRedemption status bar heads backdrop",
                    &RolloverTextureAsset {
                        width: 1,
                        height: 1,
                        rgba_pixels: vec![0, 0, 0, 255],
                    },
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

/// Draws the message box's lines with `font`, cut to the box `authored_box` on the UI canvas.
pub(crate) fn push_status_bar_message_vertices(
    vertices: &mut Vec<ConsoleOverlayVertex>,
    width: f32,
    height: f32,
    authored_box: [f32; 4],
    lines: &[MessageLogLine],
    font: &UiFont,
    alpha: f32,
) {
    if font.bitmap_width == 0 || font.bitmap_height == 0 || alpha <= 0.0 {
        return;
    }
    let [box_x, box_y, box_w, box_h] = ui_screen_rect(width, height, authored_box);
    let clip = [box_x, box_y, box_x + box_w, box_y + box_h];
    let scale = height.max(1.0) / 480.0;
    let pad = GLYPH_PAD as f32;
    for line in lines {
        let baseline = box_y + box_h - line.baseline * scale;
        let mut cursor = box_x + line.x * scale;
        for ch in line.text.chars() {
            let code = u32::from(ch).try_into().unwrap_or(b'?') as usize;
            let glyph = font.glyphs[code];
            if glyph.bitmap_offset >= 0 && glyph.width > 0 && glyph.height > 0 {
                let rect = [
                    cursor + (glyph.bearing_x as f32 - pad) * scale,
                    baseline - (glyph.bearing_y + glyph.height) as f32 * scale - pad * scale,
                    (glyph.width as f32 + 2.0 * pad) * scale,
                    (glyph.height as f32 + 2.0 * pad) * scale,
                ];
                if let Some((rect, uv)) = clip_glyph_rect(rect, font.glyph_uv[code], clip) {
                    let [r, g, b, a] = line.color;
                    push_glyph_rect_px(vertices, width, height, rect, uv, [r, g, b, a * alpha]);
                }
            }
            cursor += glyph.advance.max(0) as f32 * scale;
        }
    }
}

/// Cuts a glyph quad and its texture coordinates to `[left, top, right, bottom]`; `None` when
/// nothing of it is left.
fn clip_glyph_rect(
    [x, y, w, h]: [f32; 4],
    [u0, v0, u1, v1]: [f32; 4],
    [left, top, right, bottom]: [f32; 4],
) -> Option<([f32; 4], [f32; 4])> {
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let x0 = x.max(left);
    let x1 = (x + w).min(right);
    let y0 = y.max(top);
    let y1 = (y + h).min(bottom);
    if x0 >= x1 || y0 >= y1 {
        return None;
    }
    let u = |px: f32| u0 + (u1 - u0) * (px - x) / w;
    let v = |py: f32| v0 + (v1 - v0) * (py - y) / h;
    Some(([x0, y0, x1 - x0, y1 - y0], [u(x0), v(y0), u(x1), v(y1)]))
}
