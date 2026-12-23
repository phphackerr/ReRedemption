//! The keys of play: panes, the party, the pause and the disciplines chosen by name.

use crate::*;

/// The panes the status bar's buttons and their keys open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StatusBarPane {
    Inventory,
    Character,
    Quests,
    Disciplines,
}

/// What a key does during play.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PlayHotkey {
    Pane(StatusBarPane),
    ClosePanes,
    Map,
    StatusBar,
    Pause,
    NextMember,
    Member(usize),
    PartyMode(i32),
    Regroup,
    Follow,
    Feed,
    Heal,
}

/// The action of `code`. With the free controls the letters that walk and the one that
/// activates things keep their meaning there.
pub(crate) fn play_hotkey(code: KeyCode, free_controls: bool) -> Option<PlayHotkey> {
    if free_controls
        && matches!(
            code,
            KeyCode::KeyA | KeyCode::KeyD | KeyCode::KeyE | KeyCode::KeyQ | KeyCode::KeyF
        )
    {
        return None;
    }
    Some(match code {
        KeyCode::KeyI => PlayHotkey::Pane(StatusBarPane::Inventory),
        KeyCode::KeyC => PlayHotkey::Pane(StatusBarPane::Character),
        KeyCode::KeyQ => PlayHotkey::Pane(StatusBarPane::Quests),
        KeyCode::KeyD => PlayHotkey::Pane(StatusBarPane::Disciplines),
        KeyCode::Backspace => PlayHotkey::ClosePanes,
        KeyCode::KeyM => PlayHotkey::Map,
        KeyCode::F11 => PlayHotkey::StatusBar,
        KeyCode::Pause => PlayHotkey::Pause,
        KeyCode::Tab => PlayHotkey::NextMember,
        KeyCode::F6 => PlayHotkey::Member(0),
        KeyCode::F7 => PlayHotkey::Member(1),
        KeyCode::F8 => PlayHotkey::Member(2),
        KeyCode::F9 => PlayHotkey::Member(3),
        KeyCode::KeyA => PlayHotkey::PartyMode(0),
        KeyCode::KeyN => PlayHotkey::PartyMode(1),
        KeyCode::KeyE => PlayHotkey::PartyMode(2),
        KeyCode::KeyR => PlayHotkey::Regroup,
        KeyCode::KeyG => PlayHotkey::Follow,
        KeyCode::KeyF => PlayHotkey::Feed,
        KeyCode::KeyH => PlayHotkey::Heal,
        _ => return None,
    })
}

impl WindowShell {
    /// Acts on a key of play. Returns whether the key had a meaning.
    pub(crate) fn press_play_hotkey(&mut self, code: KeyCode) -> bool {
        let free_controls = self.control_scheme == re_input::ControlScheme::Free;
        let Some(hotkey) = play_hotkey(code, free_controls) else {
            return false;
        };
        if self.current_request.is_none() || self.script_runtime.is_none() {
            return false;
        }
        match hotkey {
            PlayHotkey::Pane(pane) => self.press_pane_button(pane),
            PlayHotkey::ClosePanes => {
                self.consume_ui_foley_rng("buttondepress");
                self.close_status_bar_panes();
            }
            PlayHotkey::Map => {
                self.consume_ui_foley_rng("buttondepress");
                self.open_chronicle_map();
            }
            PlayHotkey::StatusBar => {
                self.consume_ui_foley_rng("buttondepress");
                self.status_bar_hidden = !self.status_bar_hidden;
            }
            PlayHotkey::Pause => {
                self.pause_requested = !self.pause_requested;
                let key = if self.pause_requested {
                    "UI_STSBPAUSE"
                } else {
                    "UI_STSBUNPAUSE"
                };
                let text = self.localized_rollover_string(key);
                self.push_status_message(&text, STATUS_MESSAGE_COLOR);
            }
            PlayHotkey::NextMember => {
                self.consume_ui_foley_rng("characterchange");
                self.choose_next_party_member();
            }
            PlayHotkey::Member(index) => {
                let member = self
                    .script_runtime
                    .as_ref()
                    .and_then(|runtime| runtime.world_state.party_player_guids.get(index).copied());
                if let Some(member) = member {
                    self.switch_status_bar_player(member);
                }
            }
            PlayHotkey::PartyMode(mode) => {
                if let Some(runtime) = self.script_runtime.as_mut() {
                    runtime.set_party_mode_all(mode);
                }
            }
            PlayHotkey::Regroup => {
                self.consume_ui_foley_rng("buttondepress");
                let active = super::status_party_regroup_active(&self.desktop_input.keys);
                self.activate_party_regroup(active);
            }
            PlayHotkey::Follow => {
                self.consume_ui_foley_rng("buttondepress");
                let player_guid = self.current_player_guid();
                self.activate_party_active_toggle(player_guid);
            }
            PlayHotkey::Feed => {
                self.select_current_player_named_discipline(&["Feed"]);
            }
            PlayHotkey::Heal => {
                self.select_current_player_named_discipline(&["BloodHealing", "Heal"]);
            }
        }
        true
    }

    /// Opens `pane`, or closes it when it is open. A pane takes its side of the screen from
    /// the one that was there.
    pub(crate) fn press_pane_button(&mut self, pane: StatusBarPane) {
        self.consume_ui_foley_rng("buttondepress");
        match pane {
            StatusBarPane::Inventory => {
                self.inventory_open = !self.inventory_open;
                if self.inventory_open {
                    self.close_discipline_pane();
                }
            }
            StatusBarPane::Disciplines if self.discipline_open => self.close_discipline_pane(),
            StatusBarPane::Disciplines => {
                self.discipline_open = true;
                self.inventory_open = false;
                if let Some(runtime) = self.script_runtime.as_ref() {
                    let (group_index, tab_offset) =
                        runtime.current_player_discipline_pane_navigation();
                    self.discipline_pane.group_index = group_index;
                    self.discipline_pane.tab_offset = tab_offset;
                }
                self.tell_of_new_disciplines();
            }
            StatusBarPane::Character => {
                self.character_open = !self.character_open;
                if self.character_open {
                    self.quest_open = false;
                }
            }
            StatusBarPane::Quests => {
                self.quest_open = !self.quest_open;
                if self.quest_open {
                    self.character_open = false;
                    self.quest_flash_started_at = None;
                    self.quest_flash_visible = false;
                }
            }
        }
    }

    fn close_discipline_pane(&mut self) {
        self.discipline_open = false;
        self.discipline_pane.pressed_control = None;
        self.discipline_pane.drag_discipline_name = None;
    }

    /// Hands control to the member after the current one, the first after the last; now and
    /// then the one chosen says so.
    pub(crate) fn choose_next_party_member(&mut self) {
        /// One choice in five is spoken to.
        const SPOKEN_BELOW: u32 = 0x8000 / 5;
        let current = self.current_player_guid();
        let next = self.script_runtime.as_ref().and_then(|runtime| {
            let party = &runtime.world_state.party_player_guids;
            let after = party
                .iter()
                .position(|&guid| guid == current)
                .map_or(0, |index| index + 1);
            party.get(after).or_else(|| party.first()).copied()
        });
        if let Some(next) = next {
            self.switch_status_bar_player(next);
        }
        let chosen = self.current_player_guid();
        let idle = self.game_control.move_target.is_none() && !self.player_attack_busy();
        let alive = self
            .script_runtime
            .as_ref()
            .and_then(|runtime| runtime.world_state.actor(chosen))
            .is_some_and(|actor| actor.flags & THING_AF_DEAD == 0);
        if idle
            && alive
            && self
                .script_runtime
                .as_mut()
                .is_some_and(|runtime| runtime.next_random_i15() < SPOKEN_BELOW)
        {
            let _ = self.consume_thing_foley_rng(chosen, CHOSEN_PLAYER_FOLEY_MODE);
        }
    }

    pub(crate) fn current_player_guid(&self) -> i32 {
        self.script_runtime
            .as_ref()
            .map_or(0, GameRuntime::current_player_guid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_walking_letters_of_the_free_controls_are_no_hotkeys() {
        for code in [KeyCode::KeyA, KeyCode::KeyD, KeyCode::KeyE, KeyCode::KeyQ] {
            assert!(play_hotkey(code, false).is_some());
            assert!(play_hotkey(code, true).is_none());
        }
        assert_eq!(
            play_hotkey(KeyCode::KeyI, true),
            Some(PlayHotkey::Pane(StatusBarPane::Inventory))
        );
        assert_eq!(play_hotkey(KeyCode::KeyF, false), Some(PlayHotkey::Feed));
        assert_eq!(play_hotkey(KeyCode::F9, false), Some(PlayHotkey::Member(3)));
        assert_eq!(play_hotkey(KeyCode::KeyX, false), None);
    }
}
