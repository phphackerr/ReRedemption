//! How frenzies, new ranks and the like show in those they befall: a motion, a word, a message.

use super::*;

const MOTION_FRENZY: i32 = 234;
const MOTION_AWAKEN: i32 = 149;
const RANK_MESSAGE_COLOR: u32 = 0xffff_ff00;
const GOLD_MESSAGE_COLOR: u32 = 0xffff_ff00;
/// The red that washes over the picture when the controlled character goes into a frenzy.
const FRENZY_FLASH_COLOR: u32 = 0x00ff_0000;
const FRENZY_FLASH_SECONDS: f32 = 0.8;

impl WindowShell {
    /// Lets wounds and experience tell on everyone, and shows what comes of it.
    pub(crate) fn advance_actor_conditions(&mut self) {
        let Some(runtime) = self.script_runtime.as_mut() else {
            return;
        };
        let effects = runtime.advance_conditions();
        let moments = runtime.take_actor_moments();
        self.apply_window_script_effects("conditions", effects);
        for (actor_guid, moment) in moments {
            self.show_actor_moment(actor_guid, moment);
        }
    }

    fn show_actor_moment(&mut self, actor_guid: i32, moment: ActorMoment) {
        match moment {
            ActorMoment::Frenzy => {
                self.actor_cries(actor_guid, "vox_frenzy");
                self.stop_feeding_of(actor_guid, true);
                self.act_out(actor_guid, MOTION_FRENZY, "frenzy");
                self.tell_of_actor("RPG_FRENZY", actor_guid, STATUS_MESSAGE_COLOR);
                let led = self
                    .script_runtime
                    .as_ref()
                    .is_some_and(|runtime| runtime.current_player_guid() == actor_guid);
                if led {
                    self.flash_picture(FRENZY_FLASH_COLOR, FRENZY_FLASH_SECONDS);
                }
            }
            ActorMoment::FrenzyOver => {
                self.actor_cries(actor_guid, "vox_unfrenzy");
                self.tell_of_actor("RPG_UNFRENZY", actor_guid, STATUS_MESSAGE_COLOR);
            }
            ActorMoment::NearFrenzy => self.actor_remarks(actor_guid, "vox_nearfrenzy"),
            ActorMoment::LowBlood => self.actor_remarks(actor_guid, "vox_lowblood"),
            ActorMoment::NewRank => {
                self.tell_of_actor("RPG_NEWRANKGAINED", actor_guid, RANK_MESSAGE_COLOR);
                self.consume_ui_foley_rng("newrank");
            }
            ActorMoment::Staked => self.show_staked(actor_guid),
            ActorMoment::Unstaked => self.show_unstaked(actor_guid),
            ActorMoment::WokeUp { stirs, delay_ms } => {
                self.actor_cries(actor_guid, "vox_wakeup");
                self.rouse(actor_guid, stirs, delay_ms);
            }
            ActorMoment::Noticed { guard, delay_ms } => {
                self.actor_cries(actor_guid, "vox_alert");
                if guard {
                    self.rouse(actor_guid, true, delay_ms);
                }
            }
            ActorMoment::Taunt => self.actor_cries(actor_guid, "vox_taunt"),
            ActorMoment::Revived => self.actor_remarks(actor_guid, "death_awaken"),
            ActorMoment::PickedUpGold(amount) => {
                let modern = self
                    .script_runtime
                    .as_ref()
                    .is_some_and(|runtime| runtime.buy_sell_chronicle_info_flags(0) & 1 != 0);
                let key = if modern {
                    "RPG_PICKEDUPCASHMD"
                } else {
                    "RPG_PICKEDUPCASHDA"
                };
                let text = self
                    .localized_rollover_string(key)
                    .replace("%D", &amount.to_string());
                self.push_status_message(&text, GOLD_MESSAGE_COLOR);
            }
            ActorMoment::GotGold => self.actor_remarks(actor_guid, "vox_gotcash"),
            ActorMoment::CannotWear => self.actor_remarks(actor_guid, "vox_cannotwear"),
        }
    }

    /// An actor makes ready for a fight: it gets up if it was at rest, and does nothing else
    /// for `delay_ms` at least.
    fn rouse(&mut self, actor_guid: i32, gets_up: bool, delay_ms: i32) {
        let now = re_core::clock::now();
        if gets_up && self.actor_has_motion(actor_guid, MOTION_AWAKEN) {
            if let Some(runtime) = &mut self.script_runtime {
                runtime.halt_actor_walk(actor_guid);
            }
            self.play_actor_interruption(actor_guid, MOTION_AWAKEN, "awaken", now);
        }
        if delay_ms > 0 {
            let ready_at = now + Duration::from_millis(delay_ms as u64);
            let busy_until = self
                .combat
                .action_recovery_until
                .entry(actor_guid)
                .or_insert(ready_at);
            *busy_until = ready_at.max(*busy_until);
        }
    }

    /// An actor cries out, whatever else goes on.
    pub(crate) fn actor_cries(&mut self, actor_guid: i32, voice: &str) {
        let _ = self.consume_thing_foley_rng(actor_guid, voice);
    }

    /// Plays a motion that takes an actor up until it is over, unless something holds the actor.
    fn act_out(&mut self, actor_guid: i32, motion_mode: i32, reason: &'static str) {
        let held = self.script_runtime.as_ref().is_none_or(|runtime| {
            runtime.actor_action_permission(actor_guid) != ActorActionPermission::Allowed
        });
        if held || !self.actor_has_motion(actor_guid, motion_mode) {
            return;
        }
        if let Some(runtime) = &mut self.script_runtime {
            runtime.halt_actor_walk(actor_guid);
        }
        let now = re_core::clock::now();
        self.play_actor_interruption(actor_guid, motion_mode, reason, now);
    }

    pub(crate) fn actor_has_motion(&mut self, actor_guid: i32, motion_mode: i32) -> bool {
        self.resolve_actor_motion_mode(actor_guid, motion_mode)
            .animation_name
            != "none"
    }

    fn tell_of_actor(&mut self, key: &str, actor_guid: i32, color: u32) {
        let name = self.actor_shown_name(actor_guid);
        let text = self.localized_rollover_string(key).replace("%P", &name);
        self.push_status_message(&text, color);
    }

    /// Washes a colour over the picture and away again.
    fn flash_picture(&mut self, color: u32, duration_seconds: f32) {
        let Some(runtime) = self.script_runtime.as_ref() else {
            return;
        };
        let flash = runtime.picture_flash(color, duration_seconds);
        self.apply_window_script_effects(
            "flash",
            ScriptEffects {
                render_updates: vec![flash],
                ..Default::default()
            },
        );
    }
}
