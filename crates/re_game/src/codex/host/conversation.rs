//! Conversation, voice and readable-text host methods.

use super::*;

impl RuntimeCodexHost {
    pub fn conversation_events(&self) -> &[RuntimeConversationEvent] {
        &self.conversation_events
    }

    pub(crate) fn seed_conversation(
        &mut self,
        filename: impl AsRef<str>,
        conversation_name: impl AsRef<str>,
    ) {
        let filename = conversation_file_key(filename.as_ref());
        let conversation_name = conversation_name.as_ref().trim().to_ascii_lowercase();
        if filename.is_empty() || conversation_name.is_empty() {
            return;
        }
        self.conversation_names_by_file
            .entry(filename)
            .or_default()
            .insert(conversation_name);
    }

    pub(crate) fn seed_voice_duration_seconds(
        &mut self,
        voice_id: impl AsRef<str>,
        duration_seconds: u32,
    ) {
        let voice_id = voice_id.as_ref().trim().to_ascii_lowercase();
        if voice_id.is_empty() {
            return;
        }
        self.voice_duration_seconds_by_id
            .insert(voice_id, duration_seconds);
    }

    pub(crate) fn seed_item_read_text_name(&mut self, item_guid: i32, name: [u8; 32]) {
        if item_guid != 0 {
            self.item_read_text_names_by_guid.insert(item_guid, name);
        }
    }

    pub(crate) fn seed_item_read_text_name_str(&mut self, item_guid: i32, name: &str) {
        if item_guid == 0 {
            return;
        }
        let mut game_name = [0u8; 32];
        for (dst, src) in game_name
            .iter_mut()
            .take(31)
            .zip(name.as_bytes().iter().copied())
        {
            *dst = src;
        }
        self.seed_item_read_text_name(item_guid, game_name);
    }

    pub(crate) fn item_read_text_name(&self, item_guid: i32) -> Option<&str> {
        let name = self.item_read_text_names_by_guid.get(&item_guid)?;
        let end = name
            .iter()
            .position(|byte| *byte == 0)
            .unwrap_or(name.len());
        std::str::from_utf8(&name[..end])
            .ok()
            .map(str::trim)
            .filter(|name| !name.is_empty())
    }

    pub(crate) fn execute_conversation(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 7 {
            return CodexNativeOutcome::Fault;
        }
        let Some(script_guid) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(conversation_name) = nullable_handle_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(conversation_file) = nullable_handle_arg(args, 3) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(flags) = int_arg(args, 4) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(starter_guid) = int_arg(args, 5) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(npc_guid) = int_arg(args, 6) else {
            return CodexNativeOutcome::Fault;
        };
        if !self.conversation_names_by_file.is_empty() {
            let Some(conversation_file) =
                conversation_file.and_then(|handle| self.string_value(handle))
            else {
                return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
            };
            let Some(conversation_name) =
                conversation_name.and_then(|handle| self.string_value(handle))
            else {
                return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
            };
            let file_key = conversation_file_key(conversation_file);
            let conversation_key = conversation_name.to_ascii_lowercase();
            if !self
                .conversation_names_by_file
                .get(&file_key)
                .is_some_and(|names| names.contains(&conversation_key))
            {
                return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
            }
        }
        self.conversation_events
            .push(RuntimeConversationEvent::Execute {
                script_guid,
                conversation_name,
                conversation_file,
                flags,
                starter_guid,
                npc_guid,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    }

    pub(crate) fn begin_conversation(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 4 {
            return CodexNativeOutcome::Fault;
        }
        let Some(script_guid) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(flags) = int_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(starter_guid) = int_arg(args, 3) else {
            return CodexNativeOutcome::Fault;
        };
        self.conversation_events
            .push(RuntimeConversationEvent::Begin {
                script_guid,
                flags,
                starter_guid,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    }

    pub(crate) fn end_conversation(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 4 {
            return CodexNativeOutcome::Fault;
        }
        let Some(script_guid) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(flags) = int_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(starter_guid) = int_arg(args, 3) else {
            return CodexNativeOutcome::Fault;
        };
        self.conversation_events
            .push(RuntimeConversationEvent::End {
                script_guid,
                flags,
                starter_guid,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    }

    pub(crate) fn teleport_party_to_conversation(
        &mut self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let Some(actor_guid) = int_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(entrance_num) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        self.world_commands
            .push(RuntimeWorldCommand::TeleportPartyToConversation {
                actor_guid,
                entrance_num,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    }

    pub(crate) fn sound_play_voice(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 3 {
            return CodexNativeOutcome::Fault;
        }
        let Some(source_guid) = int_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(voice_id) = nullable_handle_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(volume) = int_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(voice_id_handle) = voice_id else {
            return CodexNativeOutcome::Returned(CodexHostValue::FloatBits(0.0f32.to_bits()));
        };
        let Some(voice_id_text) = self.string_value(voice_id_handle) else {
            return CodexNativeOutcome::Returned(CodexHostValue::FloatBits(0.0f32.to_bits()));
        };
        let Some(duration_seconds) = self
            .voice_duration_seconds_by_id
            .get(&voice_id_text.to_ascii_lowercase())
            .copied()
        else {
            return CodexNativeOutcome::Returned(CodexHostValue::FloatBits(0.0f32.to_bits()));
        };
        self.world_commands
            .push(RuntimeWorldCommand::SoundPlayVoice {
                source_guid,
                voice_id: Some(voice_id_handle),
                volume,
            });
        CodexNativeOutcome::Returned(CodexHostValue::FloatBits(
            (duration_seconds as f32).to_bits(),
        ))
    }
}
