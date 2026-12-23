//! UI frame assembly.

use super::*;

pub(crate) fn localized_ui_string(strings: &BTreeMap<String, String>, key: &str) -> String {
    strings
        .get(&key.to_ascii_lowercase())
        .cloned()
        .unwrap_or_else(|| key.to_owned())
}

/// Fills in a line that has marks such as `%C`. `parts` holds a value for each mark, written
/// one after another as `%CLucretia%dMajesty`. A small letter's value is itself the key of a
/// line. So is the name of a thing here, which stands for itself when no line has that key.
/// A mark without a value leaves nothing behind.
pub(crate) fn filled_in(strings: &BTreeMap<String, String>, line: &str, parts: &str) -> String {
    let mut pieces = line.split('%');
    let mut filled = pieces.next().unwrap_or_default().to_owned();
    for piece in pieces {
        let mut rest = piece.chars();
        let Some(mark) = rest.next() else {
            continue;
        };
        let value = parts.split('%').find_map(|part| part.strip_prefix(mark));
        filled += &value.map_or_else(String::new, |value| localized_ui_string(strings, value));
        filled += rest.as_str();
    }
    filled
}

/// The colour the game's own lines have in the status bar's message box.
pub(crate) const STATUS_MESSAGE_COLOR: u32 = 0xffff_ffff;

/// The message box's own colour, worn by lines that come without one.
pub(crate) const GAME_MESSAGE_COLOR: u32 = 0xfff0_f0f0;

impl WindowShell {
    /// Adds a line to the status bar's message box in `argb`.
    pub(crate) fn push_status_message(&mut self, text: &str, argb: u32) {
        let Some(font) = self.status_bar_font.as_ref() else {
            return;
        };
        let [_, _, width, height] = self.status_bar_layout().message_box;
        self.message_log.push(
            text,
            argb_to_rgba(argb),
            font,
            [width as i32, height as i32],
        );
        self.hands.told_at = Some(Instant::now());
    }

    /// The lines showing in the status bar's message box.
    pub(crate) fn status_message_lines(&self) -> Vec<re_ui::MessageLogLine> {
        let Some(font) = self.status_bar_font.as_ref() else {
            return Vec::new();
        };
        let [_, _, _, height] = self.status_bar_layout().message_box;
        self.message_log.visible_lines(font, height as i32)
    }
}

pub(crate) fn argb_to_rgba(argb: u32) -> [f32; 4] {
    [
        ((argb >> 16) & 0xff) as f32 / 255.0,
        ((argb >> 8) & 0xff) as f32 / 255.0,
        (argb & 0xff) as f32 / 255.0,
        ((argb >> 24) & 0xff) as f32 / 255.0,
    ]
}

pub(crate) fn game_fixed_string(bytes: &[u8; 32]) -> Option<String> {
    let end = bytes
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(bytes.len());
    let value = re_core::decode_game_text(&bytes[..end]);
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_owned())
}

impl WindowShell {
    pub(crate) fn interaction_query(&self) -> Option<InteractionQuery> {
        let player_position = self.player_position_for_interaction()?;
        let (camera_eye, camera_forward) = self
            .camera
            .as_ref()
            .map(|camera| (camera.eye_position(), camera.forward_direction()))
            .unwrap_or((player_position, [0.0, 1.0, 0.0]));
        Some(InteractionQuery {
            player_position,
            camera_eye,
            camera_forward,
        })
    }

    pub(crate) fn console_teleport(&mut self, args: &[String]) {
        let Ok(position) = parse_console_vec3(args, "teleport") else {
            self.console
                .runtime
                .print_error("usage: teleport <x> <y> <z>");
            return;
        };
        {
            let Some(camera) = &mut self.camera else {
                self.console.runtime.print_error("camera is not ready");
                return;
            };
            if let Some(player) = &mut self.player {
                player.controller.position = position;
                if !player.noclip {
                    let _ = player.controller.snap_to_world(&player.collision);
                }
                sync_camera_to_player(camera, Some(player));
            } else {
                set_camera_eye(camera, position);
            }
        }
        self.sync_and_apply_player_visual_to_controller();
        self.console.runtime.print(format!(
            "teleported pos={:.3},{:.3},{:.3}",
            position[0], position[1], position[2]
        ));
    }

    pub(crate) fn console_gamma(&mut self, value: Option<&str>) {
        let Some(scene) = &mut self.scene_renderer else {
            self.console
                .runtime
                .print_error("scene renderer is not ready");
            return;
        };
        let Some(value) = value else {
            self.console
                .runtime
                .print(format!("gamma={:.3}", scene.gamma()));
            return;
        };
        match parse_console_f32(value, "gamma") {
            Ok(gamma) => {
                let gamma = scene.set_gamma(gamma);
                self.console.runtime.print(format!("gamma={gamma:.3}"));
            }
            Err(error) => self.console.runtime.print_error(error),
        }
    }

    /// `gammaramp` shows how the gamma setting maps the picture; `gammaramp <off|plain|calibrated>`
    /// picks it.
    pub(crate) fn console_gamma_ramp(&mut self, value: Option<&str>) {
        let Some(renderer) = &mut self.renderer else {
            self.console.runtime.print_error("renderer is not ready");
            return;
        };
        if let Some(value) = value {
            let Some(ramp) = re_render::GammaRamp::from_name(value) else {
                let names = re_render::GammaRamp::ALL.map(|ramp| ramp.name()).join(" ");
                self.console
                    .runtime
                    .print_error(format!("unknown gamma ramp {value}; ramps: {names}"));
                return;
            };
            renderer.set_display_gamma_ramp(ramp);
        }
        let ramp = renderer.display_gamma_ramp();
        self.console
            .runtime
            .print(format!("gammaramp={}", ramp.name()));
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    /// `layer` lists the scene layers; `layer <name> <on|off|toggle>` shows or hides one.
    pub(crate) fn console_layer(&mut self, args: &[String]) {
        let Some(scene) = &mut self.scene_renderer else {
            self.console
                .runtime
                .print_error("scene renderer is not ready");
            return;
        };
        let Some(name) = args.first() else {
            let states = re_render::SceneLayer::ALL
                .into_iter()
                .map(|layer| {
                    let state = if scene.layer_visible(layer) {
                        "on"
                    } else {
                        "off"
                    };
                    format!("{}={state}", layer.name())
                })
                .collect::<Vec<_>>()
                .join(" ");
            self.console.runtime.print(format!("layers {states}"));
            return;
        };
        let Some(layer) = re_render::SceneLayer::from_name(name) else {
            let names = re_render::SceneLayer::ALL
                .map(|layer| layer.name())
                .join(" ");
            self.console
                .runtime
                .print_error(format!("unknown layer {name}; layers: {names}"));
            return;
        };
        let visible = match args.get(1).map(|value| value.to_ascii_lowercase()) {
            None => !scene.layer_visible(layer),
            Some(value) if value == "on" || value == "1" || value == "true" => true,
            Some(value) if value == "off" || value == "0" || value == "false" => false,
            Some(value) if value == "toggle" => !scene.layer_visible(layer),
            Some(_) => {
                self.console
                    .runtime
                    .print_error("usage: layer <name> <on|off|toggle>");
                return;
            }
        };
        scene.set_layer_visible(layer, visible);
        let state = if visible { "on" } else { "off" };
        self.console
            .runtime
            .print(format!("layer {}={state}", layer.name()));
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    pub(crate) fn console_fog(&mut self, value: Option<&str>) {
        let Some(scene) = &mut self.scene_renderer else {
            self.console
                .runtime
                .print_error("scene renderer is not ready");
            return;
        };
        let enabled = match value.map(|value| value.to_ascii_lowercase()) {
            None => {
                self.console
                    .runtime
                    .print(format!("fog={}", scene.fog_enabled()));
                return;
            }
            Some(value) if value == "on" || value == "1" || value == "true" => true,
            Some(value) if value == "off" || value == "0" || value == "false" => false,
            Some(value) if value == "toggle" => !scene.fog_enabled(),
            Some(_) => {
                self.console
                    .runtime
                    .print_error("usage: fog <on|off|toggle>");
                return;
            }
        };
        scene.set_fog_enabled(enabled);
        self.console.runtime.print(format!("fog={enabled}"));
    }

    pub(crate) fn console_stats(&mut self) {
        let Some(scene) = &self.scene_renderer else {
            self.console
                .runtime
                .print_error("scene renderer is not ready");
            return;
        };
        let stats = scene.stats();
        self.console.runtime.print(format!(
            "stats scene={} draw_items={} visible_draw_items={} culled_draw_items={} sky_items={} world_items={} model_items={} bind_groups={} fallback_bind_groups={} fallback_base_textures={} fallback_lightmap_textures={}",
            self.scene_path.as_deref().unwrap_or("<none>"),
            stats.draw_items,
            stats.visible_draw_items,
            stats.culled_draw_items,
            stats.sky_items,
            stats.world_items,
            stats.model_items,
            stats.draw_bind_groups,
            stats.fallback_bind_groups,
            stats.fallback_base_textures,
            stats.fallback_lightmap_textures
        ));
        self.perf.last.count(&stats);
        self.console
            .runtime
            .print(format_frame_diagnostics(self.perf.last));
    }

    pub(crate) fn console_perf(&mut self, value: Option<&str>) {
        match value.map(|value| value.to_ascii_lowercase()) {
            None => {
                self.console
                    .runtime
                    .print(format!("perf_enabled={}", self.perf.enabled));
                if let Some(scene) = &self.scene_renderer {
                    self.perf.last.count(&scene.stats());
                }
                self.console.runtime.print(self.perf.summary_line());
            }
            Some(value) if value == "on" || value == "1" || value == "true" => {
                self.perf.enabled = true;
                self.perf.reset_window();
                self.console.runtime.print("perf=on");
            }
            Some(value) if value == "off" || value == "0" || value == "false" => {
                self.perf.enabled = false;
                self.console.runtime.print("perf=off");
            }
            Some(value) if value == "toggle" => {
                self.perf.enabled = !self.perf.enabled;
                self.perf.reset_window();
                self.console.runtime.print(format!(
                    "perf={}",
                    if self.perf.enabled { "on" } else { "off" }
                ));
            }
            Some(value) if value == "reset" => {
                self.perf.reset_window();
                self.console.runtime.print("perf_reset=ok");
            }
            Some(_) => self
                .console
                .runtime
                .print_error("usage: perf [on|off|toggle|reset]"),
        }
    }

    pub(crate) fn emit_pending_console_output(&mut self) {
        let console = &self.console.runtime;
        for line in console.output_since(self.console.emitted_output_lines) {
            println!("console_output kind={:?} text={}", line.kind, line.text);
        }
        self.console.emitted_output_lines = console.printed_lines();
        self.update_window_title();
    }

    pub(crate) fn update_window_title(&self) {
        let Some(window) = &self.window else {
            return;
        };
        let scene = self.scene_path.as_deref().unwrap_or("<no scene>");
        if self.console.active {
            let last_output = self
                .console
                .runtime
                .output()
                .last()
                .map(|line| line.text.as_str())
                .unwrap_or("");
            let input = title_snippet(&self.console.input, 96);
            let last_output = title_snippet(last_output, 120);
            window.set_title(&format!(
                "ReRedemption - console > {}{}{}",
                input,
                if last_output.is_empty() { "" } else { " | " },
                last_output
            ));
        } else {
            window.set_title(&format!("ReRedemption - {}", scene));
        }
    }

    fn performance_overlay(&mut self, height: u32) -> re_ui::PerformanceOverlayFrame {
        // A list that is open hangs where it is told.
        let shown = if self.hands.list.is_some() || self.console_led_by_fingers() {
            re_config::PerformanceDisplay::Off
        } else {
            self.console.performance
        };
        let left = self.console.performance_side == re_config::PerformanceSide::Left;
        let below = self.touch_row_foot(left);
        let (Some(renderer), Some(overlay)) = (&mut self.renderer, &mut self.console_overlay)
        else {
            return Default::default();
        };
        let rows = self.performance.rows(shown, renderer).to_vec();
        if rows.is_empty() {
            return Default::default();
        }
        let scale_factor = self
            .window
            .as_ref()
            .map_or(1., |window| window.scale_factor());
        let size = letter_size(height, scale_factor);
        if self.performance_letter_size.replace(size) != Some(size) {
            overlay.set_performance_font(system_font(size));
        }
        re_ui::PerformanceOverlayFrame {
            widest: if shown == re_config::PerformanceDisplay::Full {
                Performance::WIDEST
            } else {
                &[]
            },
            rows,
            left,
            below,
            letter_size: size as f32,
        }
    }

    pub(crate) fn console_overlay_frame(
        &mut self,
        width: u32,
        height: u32,
    ) -> re_ui::ConsoleOverlayFrame {
        let performance = self.performance_overlay(height);
        self.prepare_finger_console();
        self.sync_buy_sell_shopper();
        let buy_sell = self
            .frontend_menu
            .is_none()
            .then(|| self.buy_sell_overlay_frame())
            .flatten();
        let advancement_hint = self.advancement.as_ref().and_then(|advancement| {
            let cursor = self.desktop_input.pointer.last_cursor?;
            let point = [cursor.x as f32, cursor.y as f32];
            let ui_scale = self.console_ui_scale(width, height);
            if let Some(key) = advancement_hint_key_at_point(point, width, height, ui_scale) {
                return Some(WindowRolloverDescription {
                    text: self.localized_rollover_string(key),
                    argb: 0xffffffff,
                    large_lines: Vec::new(),
                });
            }

            let runtime = self.script_runtime.as_ref()?;
            let unspent_experience = runtime
                .world_state
                .players
                .get(&advancement.player_guid)
                .map(|player| player.unspent_experience)
                .unwrap_or_default();
            if let Some(row) = advancement_row_at_point(point, width, height, ui_scale)
                && let Some((stat, _, _, _, Some(cost))) = runtime
                    .advancement_stat_rows(advancement.player_guid)
                    .get(row)
                    .copied()
                && let Some(name_key) = advancement_stat_name_key(stat)
            {
                return Some(WindowRolloverDescription {
                    text: advancement_cost_hint(
                        &self.localized_rollover_string("UI_ADVANCEMENT_STATCOST"),
                        &self.localized_rollover_string(name_key),
                        cost,
                    ),
                    argb: advancement_cost_hint_color(unspent_experience, cost),
                    large_lines: Vec::new(),
                });
            }

            let discipline_groups = runtime.advancement_discipline_groups(advancement.player_guid);
            let group_count = discipline_groups.len();
            for slot in 0..group_count
                .saturating_sub(advancement.discipline_tab_offset)
                .min(5)
            {
                if re_ui::advancement_overlay_group_tab_rect(width, height, ui_scale, slot)
                    .is_some_and(|rect| point_in_rect(point, rect))
                {
                    let group_index = advancement.discipline_tab_offset + slot;
                    return Some(WindowRolloverDescription {
                        text: self.localized_rollover_string(&discipline_groups[group_index]),
                        argb: 0xffff_ffff,
                        large_lines: Vec::new(),
                    });
                }
            }
            let group_index = advancement
                .discipline_group_index
                .min(group_count.saturating_sub(1));
            let row_offset = advancement
                .discipline_row_offsets
                .get(&group_index)
                .copied()
                .unwrap_or(0);
            let discipline_rows =
                runtime.advancement_discipline_rows_for_group(advancement.player_guid, group_index);
            let visible_rows = discipline_rows.len().saturating_sub(row_offset).min(5);
            if let Some(row) =
                advancement_discipline_slot_at_point(point, width, height, ui_scale, visible_rows)
                && let Some((name, _, level, _)) = discipline_rows.get(row_offset + row)
                && let Some(definition) = runtime.advancement_discipline_definition(name)
            {
                let actor = runtime.world_state.actor(advancement.player_guid)?;
                let requirements_met = definition.stat_checks.iter().flatten().all(|check| {
                    let value = actor
                        .stat_bits
                        .get(&check.stat)
                        .copied()
                        .map(f32::from_bits)
                        .unwrap_or(0.0);
                    if advancement_requirement_is_minimum(check.value) {
                        value >= check.value as f32
                    } else {
                        value <= check.value.saturating_abs() as f32
                    }
                });
                let target_list = self.discipline_target_list(definition.flags);
                let level_line = self.discipline_level_line(
                    *level,
                    runtime.actor_archetype_value(advancement.player_guid) == 2,
                    &definition.blood_costs,
                    &target_list,
                );
                let requirements = definition
                    .stat_checks
                    .iter()
                    .flatten()
                    .filter_map(|check| {
                        let stat_key = advancement_discipline_restriction_stat_key(check.stat)?;
                        let template_key = if advancement_requirement_is_minimum(check.value) {
                            "RPG_RESTRICT_MINSTAT"
                        } else {
                            "RPG_RESTRICT_MAXSTAT"
                        };
                        let mut template = self.localized_rollover_string(template_key);
                        template =
                            template.replacen("%V", &check.value.saturating_abs().to_string(), 1);
                        template =
                            template.replacen("%S", &self.localized_rollover_string(stat_key), 1);
                        Some(template)
                    })
                    .collect::<Vec<_>>()
                    .join("  ");
                return Some(WindowRolloverDescription {
                    text: self.localized_rollover_string(name),
                    argb: if requirements_met {
                        0xffff_ffff
                    } else {
                        0xffff_0000
                    },
                    large_lines: vec![
                        self.localized_rollover_string(&format!("{name}_L")),
                        String::new(),
                        level_line,
                        requirements,
                    ],
                });
            }
            if let Some(row) =
                advancement_discipline_row_at_point(point, width, height, ui_scale, visible_rows)
                && let Some((name, _, _, Some(cost))) = discipline_rows.get(row_offset + row)
            {
                return Some(WindowRolloverDescription {
                    text: advancement_cost_hint(
                        &self.localized_rollover_string("UI_ADVANCEMENT_DISCCOST"),
                        &self.localized_rollover_string(name),
                        *cost,
                    ),
                    argb: advancement_cost_hint_color(unspent_experience, *cost),
                    large_lines: Vec::new(),
                });
            }
            None
        });
        let discipline_pane_hint = if self.discipline_open
            && self.frontend_menu.is_none()
            && self.advancement.is_none()
            && self.map.is_none()
            && self.current_request.is_some()
            && self.read_text.is_none()
            && self.buy_sell.is_none()
            && self.conversation_choices.is_none()
        {
            self.desktop_input.pointer.last_cursor.and_then(|cursor| {
                let point = [cursor.x as f32, cursor.y as f32];
                let player_guid = self.script_runtime.as_ref()?.current_player_guid();
                let (width, height) = self.pane_surface_size()?;
                let (name, level) = self.discipline_pane_row_at_point(point, width, height)?;
                self.status_bar_discipline_rollover(player_guid, &name, level)
            })
        } else {
            None
        };
        let status_discipline_hint = if self.play_shown()
            && self.read_text.is_none()
            && self.conversation_choices.is_none()
        {
            self.desktop_input.pointer.last_cursor.and_then(|cursor| {
                let point = [cursor.x as f32, cursor.y as f32];
                let player_guid = self.script_runtime.as_ref()?.current_player_guid();
                let (slots, current) = status_bar_discipline_slots(self.script_runtime.as_ref()?);
                if let Some(slot) = self.hot_slot_at(point)
                    && let Some(entry) = slots.iter().find(|entry| entry.slot == slot)
                {
                    return self.status_bar_discipline_rollover(
                        player_guid,
                        &entry.name,
                        entry.level,
                    );
                }
                if self.status_bar_shown()
                    && point_in_rect(
                        point,
                        self.status_bar_layout()
                            .current_discipline_rect(width, height),
                    )
                    && let Some(entry) = current.as_ref()
                {
                    return self.status_bar_discipline_rollover(
                        player_guid,
                        &entry.name,
                        entry.level,
                    );
                }
                None
            })
        } else {
            None
        };
        let status_hotspot_hint = if self.status_bar_shown()
            && self.read_text.is_none()
            && self.conversation_choices.is_none()
        {
            self.desktop_input.pointer.last_cursor.and_then(|cursor| {
                let party_guids = self.status_bar_party_guids();
                self.status_bar_layout()
                    .party_hotspot_slot_at(
                        width,
                        height,
                        party_guids.len(),
                        [cursor.x as f32, cursor.y as f32],
                    )
                    .and_then(|slot| party_guids.get(slot).copied())
                    .and_then(|player_guid| self.status_bar_party_rollover(player_guid))
            })
        } else {
            None
        };
        let pointer_away = self.script_camera_owned && self.conversation_choices.is_none();
        let mut large_waits = false;
        let description = if self.menu_blocks_rollover() || pointer_away {
            // Never carry a fading world or HUD tooltip onto a menu or into a scripted scene,
            // where there is no pointer.
            self.rollover_fade = Default::default();
            None
        } else if self.advancement.is_some() {
            advancement_hint
        } else {
            // In the world and in the bar the large description comes a while after the small
            // one, in the panes at once.
            large_waits = !self
                .desktop_input
                .pointer
                .last_cursor
                .is_some_and(|cursor| {
                    self.point_over_side_pane([cursor.x as f32, cursor.y as f32])
                });
            discipline_pane_hint
                .or(status_discipline_hint)
                .or(status_hotspot_hint)
                .or_else(|| self.quest_pane_rollover())
                .or_else(|| self.shop_rollover())
                .or_else(|| self.rollover_description())
        };
        // The boxes fade in as the pointer comes over something and out, still showing the
        // last description, once it leaves.
        self.rollover_fade
            .update(description.as_ref(), large_waits, Instant::now());
        let (rollover, rollover_faded) =
            self.rollover_fade
                .small()
                .map_or((None, 1.0), |((text, argb), faded)| {
                    (
                        Some(re_ui::RolloverOverlayFrame {
                            text: text.clone(),
                            color: argb_to_rgba(*argb),
                        }),
                        faded,
                    )
                });
        let (rollover_large, rollover_large_faded) =
            self.rollover_fade
                .large()
                .map_or((None, 1.0), |(lines, faded)| {
                    (
                        Some(re_ui::RolloverLargeOverlayFrame {
                            lines: lines.clone(),
                        }),
                        faded,
                    )
                });
        let conversation = self.conversation_overlay_frame();
        let advancement_player_name = self
            .advancement
            .as_ref()
            .map(|advancement| advancement.player_guid)
            .map(|player_guid| self.game_advancement_player_name(player_guid));
        let advancement_overlay = self.advancement.as_ref().and_then(|advancement| {
            if let Some(runtime) = self.script_runtime.as_ref() {
                let (earned_experience, total_experience) = runtime
                    .world_state
                    .players
                    .get(&advancement.player_guid)
                    .map(|player| (player.unspent_experience, player.total_experience_awarded))
                    .unwrap_or_default();
                // The character pane writes health / max health through float-to-int
                // truncation into charHealth / charMaxHealth while the advancement
                // character pane is active. Rust's finite float-to-int cast has the same
                // truncation-toward-zero behavior used here.
                let (health, max_health) = runtime
                    .world_state
                    .actor(advancement.player_guid)
                    .map(|actor| {
                        (
                            f32::from_bits(actor.health_bits) as i32,
                            f32::from_bits(actor.max_health_bits) as i32,
                        )
                    })
                    .unwrap_or_default();
                let archetype = runtime.actor_archetype_value(advancement.player_guid);
                let actor_stat = |stat: i32| {
                    runtime
                        .world_state
                        .actor(advancement.player_guid)
                        .and_then(|actor| actor.stat_bits.get(&stat).copied())
                        .map(f32::from_bits)
                        .unwrap_or(0.0) as i32
                };
                let (resource, max_resource, frenzy_or_faith) = if archetype == 2 {
                    (actor_stat(17), actor_stat(18), actor_stat(10))
                } else {
                    (actor_stat(6), actor_stat(16), actor_stat(8))
                };
                let humanity = actor_stat(7);
                let generation = match archetype {
                    0 => actor_stat(9).to_string(),
                    1 => self.localized_rollover_string("UI_GENERAL_GHOUL"),
                    2 => self.localized_rollover_string("UI_GENERAL_HUMAN"),
                    _ => String::new(),
                };
                let status = player_status_key(archetype, total_experience)
                    .map(|key| self.localized_rollover_string(key))
                    .unwrap_or_default();
                let clan_definition = (archetype != 2)
                    .then(|| {
                        runtime
                            .player_clan_definitions
                            .get(&advancement.player_guid)
                    })
                    .flatten();
                let clan = clan_definition
                    .map(|clan| self.localized_rollover_string(&clan.name))
                    .unwrap_or_default();
                let clan_icon = clan_definition.map(|clan| clan.icon.clone());
                // The character pane reads Bash/Lethal/Aggravated base soak and the
                // effective soak values separately.
                let base_soak = runtime
                    .world_state
                    .actor(advancement.player_guid)
                    .map(|actor| {
                        std::array::from_fn(|index| {
                            f32::from_bits(actor.base_soak_bits[index]) as i32
                        })
                    })
                    .unwrap_or([0; 3]);
                let current_soak_bits = runtime.actor_current_soak_bits(advancement.player_guid);
                let soak =
                    std::array::from_fn(|index| f32::from_bits(current_soak_bits[index]) as i32);
                // `characterPane.nui` authors the elemental values in
                // Fire/Sun/Holy/Ice/Electric order, while the damage type enum stores
                // them at 4/5/6/7/3.
                let elemental_soak = [4usize, 5, 6, 7, 3]
                    .map(|index| f32::from_bits(current_soak_bits[index]) as i32);
                let elemental_soak_slices = [4usize, 5, 6, 7, 3].map(|index| {
                    advancement_soak_slice_index(f32::from_bits(current_soak_bits[index]))
                });
                let weapon_damage_display =
                    runtime.actor_active_weapon_damage_display(advancement.player_guid);
                let weapon_damage = weapon_damage_display.map(|(damage, _)| damage);
                // The active mode's damage type feeds the eight-entry imagearray
                // directly; no weapon falls back to type zero (bash).
                let weapon_damage_type = weapon_damage_display
                    .and_then(|(_, damage_type)| usize::try_from(damage_type).ok())
                    .filter(|damage_type| *damage_type < 8)
                    .unwrap_or(0);
                let stats = runtime
                    .advancement_stat_rows(advancement.player_guid)
                    .into_iter()
                    .map(|(_, name, base_value, current_value, cost)| {
                        re_ui::AdvancementOverlayStatRow {
                            label: name.to_owned(),
                            base_value,
                            current_value,
                            cost,
                        }
                    })
                    .collect();
                let discipline_groups =
                    runtime.advancement_discipline_groups(advancement.player_guid);
                let discipline_group_icons =
                    runtime.advancement_discipline_group_icons(&discipline_groups);
                let group_index = advancement
                    .discipline_group_index
                    .min(discipline_groups.len().saturating_sub(1));
                let group_name_key = discipline_groups
                    .get(group_index)
                    .cloned()
                    .unwrap_or_else(|| "none".to_owned());
                let group_name = self.localized_rollover_string(&group_name_key);
                let row_offset = advancement
                    .discipline_row_offsets
                    .get(&group_index)
                    .copied()
                    .unwrap_or(0);
                let discipline_rows = runtime
                    .advancement_discipline_rows_for_group(advancement.player_guid, group_index);
                let discipline_row_count = discipline_rows.len();
                let disciplines = runtime
                    .advancement_discipline_rows_for_group(advancement.player_guid, group_index)
                    .into_iter()
                    .skip(row_offset)
                    .take(5)
                    .map(
                        |(name, icon, level, cost)| re_ui::AdvancementOverlayDisciplineRow {
                            label: self.localized_rollover_string(&name),
                            icon,
                            level,
                            cost,
                        },
                    )
                    .collect();
                Some(re_ui::AdvancementOverlayFrame {
                    name: advancement_player_name.clone().unwrap_or_default(),
                    total_experience,
                    earned_experience,
                    health,
                    max_health,
                    resource,
                    max_resource,
                    frenzy_or_faith,
                    max_frenzy_or_faith: 100,
                    humanity,
                    max_humanity: 100,
                    uses_mana_and_faith: archetype == 2,
                    generation,
                    status,
                    clan,
                    clan_icon,
                    base_soak,
                    soak,
                    elemental_soak,
                    elemental_soak_slices,
                    weapon_damage,
                    weapon_damage_type,
                    stats,
                    discipline_group: group_name,
                    discipline_group_index: group_index,
                    discipline_group_count: discipline_groups.len(),
                    discipline_tab_offset: advancement.discipline_tab_offset,
                    discipline_row_offset: row_offset,
                    discipline_row_count,
                    discipline_group_icons,
                    disciplines,
                    pressed: advancement.pressed_control,
                })
            } else {
                None
            }
        });
        let read_text = if self.advancement.is_none() {
            self.read_text_overlay_frame()
        } else {
            None
        };
        let frontend_menu = self
            .frontend_menu
            .map(|page| re_ui::FrontendMenuOverlayFrame {
                controls: self.frontend_controls(page),
                page,
                hovered_button: self.frontend_button_at_cursor(page),
                pressed_button: self.frontend_menu_pressed_button,
            });
        let quest = (self.quest_open && self.frontend_menu.is_none()).then(|| {
            let rows = self
                .open_quest_rows()
                .into_iter()
                .map(|row| re_ui::QuestOverlayRow {
                    text: self.localized_rollover_string(&row.text_key),
                    icon: row.icon,
                })
                .collect();
            re_ui::QuestOverlayFrame { rows }
        });
        let vault = self.vault_overlay();
        let hovered_item = self.hovered_ui_item_guid();
        let inventory = (self.inventory_open && self.frontend_menu.is_none()).then(|| {
            re_ui::InventoryOverlayFrame {
                gold: self
                    .script_runtime
                    .as_ref()
                    .map(GameRuntime::current_player_gold)
                    .unwrap_or(0),
                items: mark_hovered_items(self.shown_inventory_items(), hovered_item),
                vault,
            }
        });
        let character_player_guid = self
            .script_runtime
            .as_ref()
            .map(GameRuntime::current_player_guid)
            .filter(|guid| *guid != 0);
        let character = if self.character_open && self.frontend_menu.is_none() {
            character_player_guid
                .and_then(|player_guid| self.character_overlay_data(player_guid))
                .map(|data| re_ui::CharacterOverlayFrame { data })
        } else {
            None
        };
        let discipline = if self.discipline_open && self.frontend_menu.is_none() {
            self.script_runtime.as_ref().map(|runtime| {
                let player_guid = runtime.current_player_guid();
                let groups = runtime.discipline_pane_groups(player_guid);
                let group_icons = runtime.advancement_discipline_group_icons(&groups);
                let group_index = self
                    .discipline_pane
                    .group_index
                    .min(groups.len().saturating_sub(1));
                let group = groups
                    .get(group_index)
                    .map(|group| self.localized_rollover_string(group))
                    .unwrap_or_default();
                let rows = runtime.discipline_pane_rows_for_group(player_guid, group_index);
                let row_count = rows.len();
                let current_name = status_bar_discipline_slots(runtime)
                    .1
                    .map(|entry| entry.name);
                let drag_icon =
                    self.discipline_pane
                        .drag_discipline_name
                        .as_ref()
                        .and_then(|drag_name| {
                            rows.iter()
                                .find(|(name, _, _)| name.eq_ignore_ascii_case(drag_name))
                                .map(|(_, icon, _)| icon.clone())
                        });
                let row_offset = self
                    .discipline_pane
                    .row_offsets
                    .get(&group_index)
                    .copied()
                    .unwrap_or(0)
                    .min(row_count.saturating_sub(5));
                let tab_offset = self
                    .discipline_pane
                    .tab_offset
                    .min(groups.len().saturating_sub(5));
                let rows = rows
                    .into_iter()
                    .skip(row_offset)
                    .take(5)
                    .map(|(name, icon, level)| re_ui::DisciplineOverlayRow {
                        label: self.localized_rollover_string(&name),
                        current: current_name
                            .as_ref()
                            .is_some_and(|current| current.eq_ignore_ascii_case(&name)),
                        name,
                        icon,
                        level,
                    })
                    .collect();
                re_ui::DisciplineOverlayFrame {
                    group,
                    group_index,
                    group_count: groups.len(),
                    tab_offset,
                    row_offset,
                    row_count,
                    group_icons,
                    rows,
                    pressed: self.discipline_pane.pressed_control,
                    drag_cursor: drag_icon.zip(self.desktop_input.pointer.last_cursor).map(
                        |(icon, cursor)| re_ui::DisciplineDragCursor {
                            icon,
                            position: [cursor.x.round() as i32, cursor.y.round() as i32],
                        },
                    ),
                }
            })
        } else {
            None
        };
        let held_inventory_item =
            (self.frontend_menu.is_none() && self.map.is_none() && !self.order_refused_lately())
                .then(|| {
                    let cursor = self.desktop_input.pointer.last_cursor?;
                    held_inventory_overlay_item(
                        self.script_runtime.as_ref()?,
                        [cursor.x.round() as i32, cursor.y.round() as i32],
                    )
                })
                .flatten();
        let map = self.map.as_ref().map(|state| {
            let hover_text = state
                .hovered
                .and_then(|hit| re_scene::chronicle_map_hover_key(&state.plan, hit))
                .map(|key| self.localized_rollover_string(key));
            re_ui::MapOverlayFrame {
                plan: state.plan.clone(),
                hovered: state.hovered,
                close_pressed: state.close_pressed,
                hover_text,
            }
        });
        let (status_discipline_slots, status_current_discipline) = self
            .script_runtime
            .as_ref()
            .map(status_bar_discipline_slots)
            .unwrap_or_default();
        let status_bar = self
            .status_bar_shown()
            .then_some(re_ui::StatusBarOverlayFrame {
                inventory_checked: self.inventory_open,
                character_checked: self.character_open,
                discipline_checked: self.discipline_open,
                quest_checked: self.quest_open,
                quest_flash_visible: self.quest_flash_visible,
                map_pressed: self.map_button_pressed,
                party_mode: self
                    .script_runtime
                    .as_ref()
                    .and_then(GameRuntime::current_player_party_mode),
                regroup_pressed: self.regroup_button_pressed,
                party_rows: self.status_bar_party_rows(),
                discipline_slots: status_discipline_slots,
                current_discipline: status_current_discipline,
                quick_use_items: mark_hovered_items(
                    self.script_runtime
                        .as_ref()
                        .map(inventory_overlay_items)
                        .unwrap_or_default()
                        .into_iter()
                        .filter(|item| item.slot_code == 0x200)
                        .collect(),
                    hovered_item,
                ),
                heads_visible: self.status_bar_heads_visible(),
                messages: self.status_message_lines(),
                message_slider: self.message_log_slider(),
            });
        re_ui::ConsoleOverlayFrame {
            performance,
            skin: self.console.skin.clone(),
            active: self.console.active,
            input: self.console.input.clone(),
            output: self
                .console
                .runtime
                .output()
                .iter()
                .take(
                    self.console
                        .runtime
                        .output()
                        .len()
                        .saturating_sub(self.console.scroll),
                )
                .map(|line| re_ui::ConsoleOverlayLine {
                    kind: console_overlay_line_kind(line.kind),
                    text: line.text.clone(),
                })
                .collect(),
            finger_console: self.finger_console_shapes(),
            touch: self.touch_overlay_frame(),
            rollover,
            rollover_large,
            rollover_faded,
            rollover_large_faded,
            rollover_shift: self.rollover_shift(),
            advancement: advancement_overlay,
            character,
            discipline,
            read_text,
            buy_sell,
            conversation,
            quest,
            inventory,
            held_inventory_item,
            map,
            status_bar,
            frontend_menu,
            scene_title: self
                .scene_title_overlay_frame()
                .filter(|_| !self.console_led_by_fingers()),
            game_over: self.game_over_overlay_frame(),
            escape_menu: self
                .escape_menu
                .filter(|_| self.frontend_menu.is_none())
                .map(|menu| re_ui::EscapeMenuOverlayFrame {
                    hovered_button: self.desktop_input.pointer.last_cursor.and_then(|cursor| {
                        self.escape_menu_skin.as_ref()?.layout.button_at(
                            width,
                            height,
                            [cursor.x as f32, cursor.y as f32],
                        )
                    }),
                    pressed_button: menu.pressed_button,
                }),
            panels: self.panel_frames(),
            ui_scale: self.console_ui_scale(width, height),
            pane_zoom: self.pane_zoom(),
        }
    }

    /// The panels over the rest of the UI, the last on top.
    fn panel_frames(&self) -> Vec<re_ui::UiPanelFrame> {
        self.gold_button_frame()
            .into_iter()
            .chain(self.feed_bar_frame())
            .chain(self.dialog_frame())
            .collect()
    }

    pub(crate) fn toggle_window_console(&mut self) {
        self.console.active = !self.console.active;
        if self.console.active && self.console.skin.is_none() {
            self.console.skin =
                super::super::console::load_console_skin(&self.provider).map(std::sync::Arc::new);
        }
        self.console.scroll = 0;
        self.console.history_cursor = None;
        self.desktop_input.keys.clear();
        self.desktop_input.pointer.looking = false;
        self.release_touches();
        self.sync_console_text_input();
        self.update_window_title();
    }

    pub(crate) fn sync_console_text_input(&self) {
        if let Some(window) = &self.window {
            window.set_ime_allowed(self.console.active || self.dialog_takes_text());
            if self.console.active {
                if let Some((width, height)) = self.surface_size() {
                    let [x, y, w, h] = self.console_input_rect(width, height);
                    window.set_ime_cursor_area(
                        PhysicalPosition::new(x as f64, y as f64),
                        PhysicalSize::new(w.max(1.0) as u32, h.max(1.0) as u32),
                    );
                }
            }
        }

        #[cfg(target_os = "android")]
        if let Some(android_app) = &self.android_app {
            if self.console.active || self.dialog_takes_text() {
                android_app.show_soft_input(true);
            } else {
                android_app.hide_soft_input(false);
                hide_android_system_bars(android_app);
            }
        }
    }

    pub(crate) fn console_input_rect(&self, width: u32, height: u32) -> [f32; 4] {
        if let Some(skin) = &self.console.skin {
            return re_ui::ui_screen_rect(width as f32, height as f32, skin.edit);
        }
        re_ui::console_overlay_input_rect(
            width,
            height,
            self.console.runtime.output().len(),
            self.console_ui_scale(width, height),
        )
    }

    pub(crate) fn console_ui_scale(&self, width: u32, height: u32) -> Option<f32> {
        if cfg!(target_os = "android") {
            let short = width.min(height).max(1) as f32;
            Some((short / 520.0).clamp(1.75, 2.35))
        } else {
            None
        }
    }

    pub(crate) fn surface_size(&self) -> Option<(u32, u32)> {
        self.renderer
            .as_ref()
            .map(|renderer| (renderer.config().width, renderer.config().height))
    }

    pub(crate) fn mouse_world_hit(&self) -> Option<re_game::WorldRayHit> {
        let cursor = self.desktop_input.pointer.last_cursor?;
        let (width, height) = self.surface_size()?;
        let camera = self.camera.as_ref()?;
        let player = self.player.as_ref()?;
        screen_floor_hit_from_camera(
            camera,
            [cursor.x, cursor.y],
            width,
            height,
            &player.collision,
        )
    }
}

/// Marks the item the pointer is over, which shows its outlined icon.
fn mark_hovered_items(
    mut items: Vec<re_ui::InventoryOverlayItem>,
    hovered_item: Option<i32>,
) -> Vec<re_ui::InventoryOverlayItem> {
    for item in &mut items {
        item.hovered = Some(item.item_guid) == hovered_item;
    }
    items
}
