//! What follows the death of a party member: control passes to one still alive, and with none
//! left the game is over.

use crate::*;

/// How long the closing words take to appear. They stay until another game is entered.
const GAME_OVER_FADE: Duration = Duration::from_millis(500);
/// Where the box of the closing words stands, from the lower left of the 640x480 canvas.
const GAME_OVER_PLACE: [f32; 2] = [20.0, 430.0];
/// The lines the box has room for.
const GAME_OVER_LINES: usize = 3;
/// The colour a member's death is told in.
const DEATH_MESSAGE_COLOR: u32 = 0xffff_0000;
const MOTION_HUMANITY_LOST: i32 = 235;
const HEAD_MOTION_HUMANITY_LOST: i32 = 6;

pub(crate) struct WindowGameOver {
    lines: Vec<String>,
    shown_at: Instant,
}

impl WindowShell {
    /// Nothing is left of the end of the game before.
    pub(crate) fn forget_game_over(&mut self) {
        self.game_over = None;
        self.fallen_members.clear();
    }

    /// Notes that an actor died, if it is one of the party.
    pub(crate) fn note_fallen_member(&mut self, actor_guid: i32) {
        let member = self
            .script_runtime
            .as_ref()
            .is_some_and(|runtime| runtime.world_state.party_player_guids.contains(&actor_guid));
        if member && !self.fallen_members.contains(&actor_guid) {
            self.fallen_members.push(actor_guid);
        }
    }

    /// Tells of the members that died and sees who leads the party now, if anyone.
    pub(crate) fn advance_game_over(&mut self) {
        for guid in std::mem::take(&mut self.fallen_members) {
            if !self.actor_lives(guid) {
                self.party_member_fell(guid);
            }
        }
        let damned = self
            .script_runtime
            .as_ref()
            .filter(|_| self.game_over.is_none())
            .and_then(GameRuntime::member_without_humanity);
        if let Some(guid) = damned {
            self.humanity_is_gone(guid);
        }
    }

    fn party_member_fell(&mut self, guid: i32) {
        let Some(runtime) = self.script_runtime.as_ref() else {
            return;
        };
        let name = runtime.player_name(guid).unwrap_or_default();
        let key = if runtime.actor_archetype_value(guid) == ACTOR_KIND_VAMPIRE {
            "RPG_DIEDV"
        } else {
            "RPG_DIED"
        };
        let led = guid == runtime.current_player_guid();
        let next = runtime.next_living_party_member();
        let text = self.localized_rollover_string(key).replace("%P", &name);
        self.push_status_message(&text, DEATH_MESSAGE_COLOR);
        self.consume_ui_foley_rng("stmessage1");
        if !led {
            return;
        }
        let ended = self
            .script_runtime
            .as_mut()
            .and_then(|runtime| runtime.abort_live_conversation(true));
        if let Some(effects) = ended {
            self.apply_window_script_effects("conversation_abort", effects);
        }
        match next {
            Some(next) => {
                self.switch_status_bar_player(next);
            }
            None => {
                let text = self.localized_rollover_string("RPG_ENDGAME_PARTYDEAD");
                self.show_game_over(&text);
            }
        }
    }

    /// A vampire with no humanity left is lost to the beast, and the party with it.
    fn humanity_is_gone(&mut self, guid: i32) {
        self.play_actor_reaction_clip(guid, MOTION_HUMANITY_LOST);
        self.actor_remarks(guid, "vox_lostallhumanity");
        if let Some(thing_guid) = self.render_motion_thing_guid_for_actor(guid) {
            self.apply_player_head_motion_mode(thing_guid, HEAD_MOTION_HUMANITY_LOST, 1.0);
        }
        let Some(runtime) = self.script_runtime.as_mut() else {
            return;
        };
        let name = runtime.player_name(guid).unwrap_or_default();
        runtime.lay_party_dead();
        let text = self
            .localized_rollover_string("RPG_ENDGAME_HUMANITYLOST")
            .replace("%P", &name);
        self.show_game_over(&text);
    }

    /// Shows how the game ended, over the world, in place of any other words there. The box is
    /// as wide as the first line, and what comes after wraps in it.
    fn show_game_over(&mut self, text: &str) {
        if self.game_over.is_some() {
            return;
        }
        self.scene_title = None;
        let advice = self.localized_rollover_string("RPG_ENDGAME_PRESSESC");
        let mut lines = vec![text.to_owned()];
        if let Some(font) = &self.game_over_font {
            let width = re_ui::message_log_text_width(text, font);
            lines.extend(re_ui::message_log_wrap(&advice, width, font));
        } else {
            lines.push(advice);
        }
        self.console.runtime.print(format!("game_over text={text}"));
        self.game_over = Some(WindowGameOver {
            lines,
            shown_at: Instant::now(),
        });
    }

    pub(crate) fn game_over_overlay_frame(&self) -> Option<re_ui::GameOverOverlayFrame> {
        let over = self.game_over.as_ref()?;
        let faded = over.shown_at.elapsed().as_secs_f32() / GAME_OVER_FADE.as_secs_f32();
        Some(re_ui::GameOverOverlayFrame {
            lines: over.lines.clone(),
            place: GAME_OVER_PLACE,
            room: GAME_OVER_LINES,
            alpha: faded.min(1.0),
        })
    }
}
