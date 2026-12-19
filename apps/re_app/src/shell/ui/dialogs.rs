//! Quest, map, read-text, shop and conversation frames.

use super::*;

pub(crate) fn quest_flash_phase_visible(elapsed_ms: u128) -> bool {
    elapsed_ms < 1_000_000 && (elapsed_ms / 500) & 1 == 0
}

impl WindowShell {
    pub(crate) fn effective_chronicle_map_location_flags(
        &self,
        current_location: &str,
    ) -> BTreeMap<String, u32> {
        let mut flags_by_location = BTreeMap::new();
        let Some(runtime) = self.script_runtime.as_ref() else {
            return flags_by_location;
        };
        for (location, flags) in &runtime.world_state.sequence.location_flags {
            let location_name = match location {
                Some(handle) => runtime.resolve_optional_string_handle(Some(*handle)),
                None => Some(current_location.to_owned()),
            };
            let Some(location_name) = location_name else {
                continue;
            };
            *flags_by_location
                .entry(location_name.to_ascii_lowercase())
                .or_insert(0) |= *flags as u32;
        }
        flags_by_location
    }

    pub(crate) fn open_chronicle_map(&mut self) -> bool {
        let Some((chronicle_name, current_location)) = self.current_chronicle_context() else {
            return false;
        };
        let chronicle = match re_scene::load_chronicle(&self.provider, &chronicle_name) {
            Ok(chronicle) => chronicle,
            Err(error) => {
                self.console.runtime.print_error(format!(
                    "failed to load Chronicle map source {chronicle_name}: {error:#}"
                ));
                return false;
            }
        };
        let effective_flags = self.effective_chronicle_map_location_flags(&current_location);
        let plan = match re_scene::build_chronicle_map_plan(
            &self.provider,
            &chronicle,
            &current_location,
            &effective_flags,
        ) {
            Ok(Some(plan)) => plan,
            Ok(None) => {
                self.console
                    .runtime
                    .print(self.localized_rollover_string("UI_MAP_NOMAPAVAILABLE"));
                return false;
            }
            Err(error) => {
                self.console.runtime.print_error(format!(
                    "failed to build Chronicle map for {current_location}: {error:#}"
                ));
                return false;
            }
        };
        let skin = load_window_map_skin(&self.provider, &plan);
        if let (Some(renderer), Some(console_overlay)) =
            (self.renderer.as_ref(), self.console_overlay.as_mut())
        {
            console_overlay.set_map_skin(renderer.device(), renderer.queue(), Some(&skin));
        }
        let hovered = self.desktop_input.pointer.last_cursor.and_then(|cursor| {
            let (width, height) = self.surface_size()?;
            re_ui::map_overlay_hit_at(width, height, &plan, [cursor.x as f32, cursor.y as f32])
        });
        self.close_status_bar_panes();
        self.map = Some(WindowMapState {
            plan,
            hovered,
            close_pressed: false,
        });
        true
    }

    pub(crate) fn update_chronicle_map_hover(&mut self, point: [f32; 2]) -> bool {
        let Some((width, height)) = self.surface_size() else {
            return false;
        };
        let Some(map) = self.map.as_mut() else {
            return false;
        };
        let hovered = re_ui::map_overlay_hit_at(width, height, &map.plan, point);
        let changed = map.hovered != hovered;
        map.hovered = hovered;
        changed
    }

    /// The lines of the quest pane while it is open.
    pub(crate) fn open_quest_rows(&self) -> Vec<re_game::sim::QuestJournalRow> {
        if !self.quest_open || self.frontend_menu.is_some() {
            return Vec::new();
        }
        self.script_runtime
            .as_ref()
            .map(GameRuntime::quest_journal_rows)
            .unwrap_or_default()
    }

    /// Describes the quest under the cursor in the quest pane.
    pub(crate) fn quest_pane_rollover(&self) -> Option<WindowRolloverDescription> {
        const COMPLETE: u32 = 0xff31_7ff4;
        let cursor = self.desktop_input.pointer.last_cursor?;
        let (width, height) = self.surface_size()?;
        let row = re_ui::quest_row_at(
            width as f32,
            height as f32,
            [cursor.x as f32, cursor.y as f32],
        )?;
        let quest = self.open_quest_rows().into_iter().nth(row)?;
        Some(WindowRolloverDescription {
            text: self.localized_rollover_string(&quest.text_key),
            argb: if quest.complete { COMPLETE } else { u32::MAX },
            large_lines: vec![self.localized_rollover_string(&quest.detail_key)],
        })
    }

    /// Keeps the quest button flashing after a change until the quests are looked at.
    pub(crate) fn update_quest_flash(&mut self, now: Instant) {
        if self.quest_open {
            self.quest_flash_started_at = None;
            self.quest_flash_visible = false;
            return;
        }
        let Some(started_at) = self.quest_flash_started_at else {
            self.quest_flash_visible = false;
            return;
        };
        let elapsed_ms = now.saturating_duration_since(started_at).as_millis();
        if elapsed_ms >= 1_000_000 {
            self.quest_flash_started_at = None;
            self.quest_flash_visible = false;
            return;
        }
        self.quest_flash_visible = quest_flash_phase_visible(elapsed_ms);
    }

    pub(crate) fn close_read_text(&mut self) {
        if self.read_text.take().is_none() {
            return;
        }
        if let Some(audio) = &mut self.audio {
            audio.stop_read_text();
        }
        let script_guid = std::mem::take(&mut self.read_text_script_guid);
        let owner_guid = std::mem::take(&mut self.read_text_owner_guid);
        self.desktop_input.keys.clear();
        self.desktop_input.pointer.looking = false;
        self.touch_input.joystick_touch = None;
        self.touch_input.look_touch = None;
        self.touch_input.last_look_position = None;
        if script_guid != 0 && owner_guid != 0 {
            let effects = self
                .script_runtime
                .as_mut()
                .map(|runtime| runtime.text_ended(script_guid, owner_guid))
                .unwrap_or_default();
            self.apply_window_script_effects("script_text_ended", effects);
        }
    }

    pub(crate) fn activate_buy_sell_row(&mut self, action: BuySellRowAction) {
        let Some(state) = self.buy_sell else {
            return;
        };
        let shopper_guid = self
            .script_runtime
            .as_ref()
            .and_then(|runtime| {
                runtime.active_buy_sell_view(state.source_session_index, state.mode)
            })
            .map(|view| view.shopper_guid)
            .unwrap_or(0);
        let chronicle_info_flags = self
            .script_runtime
            .as_ref()
            .map(|runtime| runtime.buy_sell_chronicle_info_flags(state.source_session_index))
            .unwrap_or(0);
        match action {
            BuySellRowAction::Buy { row_index } => {
                let result = self
                    .script_runtime
                    .as_mut()
                    .map(|runtime| {
                        runtime.buy_active_buy_sell_row(state.source_session_index, row_index)
                    })
                    .unwrap_or(Err(re_game::RuntimePurchaseFailure::Invalid));
                match result {
                    Ok(outcome) => {
                        let _ = self.consume_ui_foley_rng(ui_foley_mode_name(11).unwrap());
                        self.console.runtime.print(format!(
                            "buysell_buy item={} price={} remaining_stock={}",
                            outcome.item_guid, outcome.price, outcome.remaining_stock,
                        ));
                    }
                    Err(re_game::RuntimePurchaseFailure::InsufficientGold) => {
                        self.console.runtime.print("buysell_buy insufficient_gold");
                        let _ =
                            self.consume_thing_foley_rng(shopper_guid, CANNOT_AFFORD_FOLEY_MODE);
                        let _ = self.consume_ui_foley_rng(
                            buy_sell_insufficient_gold_ui_foley_mode(chronicle_info_flags),
                        );
                    }
                    Err(re_game::RuntimePurchaseFailure::InventoryFull) => {
                        self.console.runtime.print("buysell_buy inventory_full");
                        let _ = self.consume_ui_foley_rng(ui_foley_mode_name(11).unwrap());
                        let _ =
                            self.consume_thing_foley_rng(shopper_guid, INVENTORY_FULL_FOLEY_MODE);
                    }
                    Err(re_game::RuntimePurchaseFailure::Invalid) => {
                        self.console.runtime.print("buysell_buy rejected")
                    }
                }
            }
            BuySellRowAction::Sell { item_guid } => {
                let outcome = self.script_runtime.as_mut().and_then(|runtime| {
                    runtime.sell_active_buy_sell_item(state.source_session_index, item_guid)
                });
                match outcome {
                    Some(outcome) => {
                        let _ = self.consume_ui_foley_rng(buy_sell_success_ui_foley_mode(
                            chronicle_info_flags,
                        ));
                        self.console.runtime.print(format!(
                            "buysell_sell item={} price={}",
                            outcome.item_guid, outcome.price,
                        ));
                    }
                    None => self.console.runtime.print("buysell_sell rejected"),
                }
            }
        }
    }

    pub(crate) fn close_buy_sell(&mut self, aborted: bool) {
        if self.buy_sell.take().is_none() {
            return;
        }
        if let Some(runtime) = self.script_runtime.as_mut()
            && let Some((outcome, invocations)) = runtime.close_active_buy_sell(aborted)
        {
            self.console.runtime.print(format!(
                "buysell_close script={} aborted={} feedback={} invocations={}",
                outcome.script_guid, outcome.aborted, outcome.feedback_requested, invocations,
            ));
        }
        self.desktop_input.keys.clear();
        self.desktop_input.pointer.looking = false;
        self.touch_input.joystick_touch = None;
        self.touch_input.look_touch = None;
        self.touch_input.last_look_position = None;
    }

    pub(crate) fn request_console_text_input(&self) {
        self.sync_console_text_input();
    }
}

impl WindowShell {
    /// Closes the panes the status bar opens: quests, inventory (and the vault beside it),
    /// character and disciplines.
    pub(crate) fn close_status_bar_panes(&mut self) {
        self.quest_open = false;
        self.inventory_open = false;
        self.vault_open = false;
        self.vault_ok_pressed = false;
        self.character_open = false;
        self.discipline_open = false;
        self.inventory_drag_item_guid = None;
        self.inventory_drag_cell_offset = None;
    }
}
