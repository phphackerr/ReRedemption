//! Leaving a game for the main menu.

use super::*;

impl WindowShell {
    /// Ends the game being played and shows the main menu, with nothing of the game left behind
    /// it.
    pub(crate) fn leave_game(&mut self) {
        self.forget_game();
        self.clear_moving_foley();
        if let Some(audio) = &mut self.audio {
            audio.stop_conversation_voice();
            audio.stop_spoken_voice();
            audio.stop_read_text();
            audio.stop_music();
            audio.stop_ambient();
            audio.stop_scene_environment_sounds();
            audio.set_background_lowered(false);
        }
        self.scene_sector_sounds.clear();
        self.scene_point_sounds.clear();

        self.scene_path = None;
        self.scene_renderer = None;
        self.scene_plan = None;
        self.scene_upload = None;
        self.scene_bounds = None;
        self.particle_renderer = None;
        self.particle_runtime = None;
        self.player = None;
        self.camera = None;
        self.camera_path = None;
        self.cutscene_camera = None;
        self.script_camera_owned = false;
        self.first_person_view = false;
        self.last_frame_player_position = None;

        self.combat = WindowCombatState::default();
        self.active_discipline_casts.clear();
        self.discipline_cooldowns.clear();
        self.discipline_use_counts.clear();
        self.game_control = WindowControlState::default();
        self.desktop_input.keys.clear();
        self.model_alpha_ramps.clear();
        self.model_scale_ramps.clear();
        self.model_shells.clear();
        self.actor_shape_shift_render_snapshots.clear();
        self.actor_shape_shift_foley_names.clear();
        self.model_surface_weapon_by_actor.clear();
        self.open_hands_shown.clear();
        self.model_rollover_target = None;
        self.rollover_described_guid = None;
        self.model_rollover_item_usable = None;
        self.model_rollover_intensities.clear();
        self.model_rollover_colors.clear();
        self.removed_dynamic_model_guids.clear();
        self.dynamic_model_attachments.clear();
        self.thing_lights.clear();
        self.surface_marks.clear();
        self.drifted_actor_models.clear();

        self.escape_menu = None;
        self.dialog = None;
        self.read_text = None;
        self.buy_sell = None;
        self.advancement = None;
        self.map = None;
        self.status_bar_hidden = false;
        self.quest_open = false;
        self.quest_flash_started_at = None;
        self.inventory_open = false;
        self.inventory_drag_item_guid = None;
        self.vault_open = false;
        self.character_open = false;
        self.discipline_open = false;
        self.conversation_ui_open = false;
        self.conversation_choices = None;
        self.conversation_subtitles = Default::default();
        self.conversation_lipsync = None;
        self.spoken_lipsync = None;
        self.spoken_text_until = None;
        self.scene_title = None;
        self.forget_game_over();
        self.message_log.clear();

        self.pause_requested = false;
        self.sync_game_pause();
        self.open_frontend(WindowFrontendMenu::Main);
        self.play_menu_music(WindowFrontendMenu::Main);
        self.update_window_title();
    }

    /// Nothing of a game left for the menu goes into the next one.
    pub(crate) fn forget_game(&mut self) {
        self.script_runtime = None;
        self.current_request = None;
        self.pending_teleporter_arrival = None;
        self.saves.loaded = None;
        self.persistent_rpg_state = PersistentRpgState::default();
        self.sequence_exit_state = SequenceExitState::default();
        // A new game numbers its things from the first guid again.
        self.thing_guid_tables.clear();
        // Nor does it want the scenes the last one was about to walk into.
        self.static_scene_preload_queue.clear();
        self.dispatch_static_scene_preload_schedule();
        if let Some(runtime) = &self.codex_runtime_template {
            runtime.host().thing_guids().set(1);
            runtime.host().effect_guids().set(1);
        }
    }
}
