//! Sound, music and video host methods.

use super::*;

/// The volume music and ambience play at when asked for `volume`: 100 at most, and for less than
/// none.
fn track_volume(volume: i32) -> i32 {
    if (0..=100).contains(&volume) {
        volume
    } else {
        100
    }
}

impl RuntimeCodexHost {
    /// What the scene itself plays, unless its scripts have begun something else already. Every
    /// layer of the scene is to be given the same `playing`.
    pub(crate) fn seed_playing(&mut self, playing: std::sync::Arc<std::sync::Mutex<Playing>>) {
        let own = std::mem::replace(&mut self.playing, playing);
        let own = own.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let own = own.clone();
        self.change_playing(|playing| {
            for (now, own) in [
                (&mut playing.music, own.music),
                (&mut playing.ambient, own.ambient),
            ] {
                if !own.name.is_empty() {
                    *now = own;
                }
            }
        });
    }

    fn change_playing(&self, change: impl FnOnce(&mut Playing)) {
        let playing = self.playing.lock();
        change(&mut playing.unwrap_or_else(|poisoned| poisoned.into_inner()));
    }

    fn track(&self, of: impl FnOnce(&Playing) -> &Track) -> Track {
        let playing = self.playing.lock();
        of(&playing.unwrap_or_else(|poisoned| poisoned.into_inner())).clone()
    }

    /// The name of what plays, empty when nothing does.
    pub(crate) fn track_name(&mut self, of: impl FnOnce(&Playing) -> &Track) -> CodexNativeOutcome {
        let name = self.track(of).name;
        let handle = self.intern_host_string(name);
        CodexNativeOutcome::Returned(CodexHostValue::Object(handle))
    }

    pub(crate) fn track_volume(&self, of: impl FnOnce(&Playing) -> &Track) -> CodexNativeOutcome {
        CodexNativeOutcome::Returned(CodexHostValue::Int(self.track(of).volume))
    }

    pub fn video_events(&self) -> &[RuntimeVideoEvent] {
        &self.video_events
    }

    pub fn take_video_events(&mut self) -> Vec<RuntimeVideoEvent> {
        std::mem::take(&mut self.video_events)
    }

    pub(crate) fn play_video(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 4 {
            return CodexNativeOutcome::Fault;
        }
        let Some(script_guid) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(bink_name) = nullable_handle_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(id) = int_arg(args, 3) else {
            return CodexNativeOutcome::Fault;
        };
        self.video_events.push(RuntimeVideoEvent {
            script_guid,
            bink_name,
            id,
        });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    }

    pub(crate) fn sound_create_at_thing(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 9 {
            return CodexNativeOutcome::Fault;
        }
        let Some(script_guid) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(name) = nullable_handle_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(min_dist_bits) = float_bits_arg(args, 3) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(max_dist_bits) = float_bits_arg(args, 4) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(volume) = int_arg(args, 5) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(pan) = int_arg(args, 6) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(flags) = int_arg(args, 7) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(thing_guid) = int_arg(args, 8) else {
            return CodexNativeOutcome::Fault;
        };
        let sound_guid = self.next_sound_guid;
        self.next_sound_guid = self.next_sound_guid.saturating_add(1).max(1);
        self.world_commands
            .push(RuntimeWorldCommand::SoundCreateAtThing {
                sound_guid,
                script_guid,
                name,
                min_dist_bits,
                max_dist_bits,
                volume,
                pan,
                flags,
                thing_guid,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Int(sound_guid))
    }

    pub(crate) fn sound_create_local(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 7 {
            return CodexNativeOutcome::Fault;
        }
        let (
            Some(script_guid),
            Some(name),
            Some(volume),
            Some(pan),
            Some(flags),
            Some(client_guid),
        ) = (
            int_arg(args, 1),
            nullable_handle_arg(args, 2),
            int_arg(args, 3),
            int_arg(args, 4),
            int_arg(args, 5),
            int_arg(args, 6),
        )
        else {
            return CodexNativeOutcome::Fault;
        };
        let sound_guid = self.next_sound_guid;
        self.next_sound_guid = self.next_sound_guid.saturating_add(1).max(1);
        self.world_commands
            .push(RuntimeWorldCommand::SoundCreateLocal {
                sound_guid,
                script_guid,
                name,
                volume,
                pan,
                flags,
                client_guid,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Int(sound_guid))
    }

    pub(crate) fn sound_create_at_pos(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 9 {
            return CodexNativeOutcome::Fault;
        }
        let (
            Some(script_guid),
            Some(name),
            Some(min_dist_bits),
            Some(max_dist_bits),
            Some(volume),
            Some(pan),
            Some(flags),
        ) = (
            int_arg(args, 1),
            nullable_handle_arg(args, 2),
            float_bits_arg(args, 3),
            float_bits_arg(args, 4),
            int_arg(args, 5),
            int_arg(args, 6),
            int_arg(args, 7),
        )
        else {
            return CodexNativeOutcome::Fault;
        };
        let Some(Some(position_bits)) = float_array3_arg(args, 8) else {
            return CodexNativeOutcome::Returned(CodexHostValue::Int(0));
        };
        let sound_guid = self.next_sound_guid;
        self.next_sound_guid = self.next_sound_guid.saturating_add(1).max(1);
        self.world_commands
            .push(RuntimeWorldCommand::SoundCreateAtPos {
                sound_guid,
                script_guid,
                name,
                min_dist_bits,
                max_dist_bits,
                volume,
                pan,
                flags,
                position_bits,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Int(sound_guid))
    }

    pub(crate) fn sound_stop(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let Some(sound_guid) = receiver_guid(args) else {
            return CodexNativeOutcome::Fault;
        };
        self.world_commands
            .push(RuntimeWorldCommand::SoundStop { sound_guid });
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    }

    pub(crate) fn thing_set_foley(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        let Some(foley_name) = nullable_handle_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        self.world_commands
            .push(RuntimeWorldCommand::ThingSetFoley {
                thing_guid,
                foley_name,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(
            thing_guid != 0 && foley_name.is_some(),
        ))
    }

    pub(crate) fn start_music(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        let Some((name, volume)) = sound_name_and_volume_args(args) else {
            return CodexNativeOutcome::Fault;
        };
        let title = name.and_then(|name| self.string_value(name));
        let title = title.unwrap_or_default().to_owned();
        let volume = track_volume(volume);
        let name = name.filter(|_| !title.is_empty());
        if name.is_some() {
            self.change_playing(|playing| {
                playing.music = Track {
                    name: title,
                    volume,
                }
            });
            self.world_commands
                .push(RuntimeWorldCommand::SoundStartMusic { name, volume });
        }
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(name.is_some()))
    }

    pub(crate) fn stop_music(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if !args.is_empty() {
            return CodexNativeOutcome::Fault;
        }
        self.change_playing(|playing| playing.music.name.clear());
        self.world_commands
            .push(RuntimeWorldCommand::SoundStopMusic);
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    }

    pub(crate) fn set_music_volume(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let Some(volume) = int_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        let volume = track_volume(volume);
        self.change_playing(|playing| playing.music.volume = volume);
        self.world_commands
            .push(RuntimeWorldCommand::SoundSetMusicVolume { volume });
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    }

    pub(crate) fn start_ambient(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        let Some((name, volume)) = sound_name_and_volume_args(args) else {
            return CodexNativeOutcome::Fault;
        };
        let title = name.and_then(|name| self.string_value(name));
        let title = title.unwrap_or_default().to_owned();
        let volume = track_volume(volume);
        let name = name.filter(|_| !title.is_empty());
        if name.is_some() {
            self.change_playing(|playing| {
                playing.ambient = Track {
                    name: title,
                    volume,
                }
            });
            self.world_commands
                .push(RuntimeWorldCommand::SoundStartAmbient { name, volume });
        }
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(name.is_some()))
    }

    pub(crate) fn stop_ambient(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if !args.is_empty() {
            return CodexNativeOutcome::Fault;
        }
        self.change_playing(|playing| playing.ambient.name.clear());
        self.world_commands
            .push(RuntimeWorldCommand::SoundStopAmbient);
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    }

    pub(crate) fn set_ambient_volume(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let Some(volume) = int_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        let volume = track_volume(volume);
        self.change_playing(|playing| playing.ambient.volume = volume);
        self.world_commands
            .push(RuntimeWorldCommand::SoundSetAmbientVolume { volume });
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    }
}
