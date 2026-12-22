//! Conversations, voice lines and readable texts.

use super::*;

impl GameRuntime {
    pub(crate) fn set_conversation_talker(
        &mut self,
        live: &mut LiveConversation,
        actor_guid: Option<i32>,
        sequence_events: &mut Vec<ScriptSequenceEvent>,
    ) {
        if live.flags & CONV_XFLAG_NOTALKLISTEN != 0 {
            live.talking_actor_guid = None;
            return;
        }
        let actor_guid = actor_guid.filter(|guid| *guid > 0);
        if live.talking_actor_guid == actor_guid {
            return;
        }
        if let Some(previous_guid) = live.talking_actor_guid.take() {
            if self.play_actor_motion_set_mode(previous_guid, MOTION_LISTEN, true, 1.0) {
                sequence_events.push(ScriptSequenceEvent::ConversationActorMotion {
                    actor_guid: previous_guid,
                    motion_mode: MOTION_LISTEN,
                });
            }
        }
        if let Some(actor_guid) = actor_guid {
            if self.play_actor_motion_set_mode(actor_guid, MOTION_TALK, true, 1.0) {
                sequence_events.push(ScriptSequenceEvent::ConversationActorMotion {
                    actor_guid,
                    motion_mode: MOTION_TALK,
                });
                live.talking_actor_guid = Some(actor_guid);
            }
        }
    }

    pub(crate) fn conversation_can_skip(flags: i32, force: bool) -> bool {
        force || flags & CONV_XFLAG_NOSKIP == 0
    }

    pub(crate) fn conversation_can_abort(flags: i32, force: bool) -> bool {
        force || flags & CONV_XFLAG_ALLOWABORT != 0
    }

    pub(crate) fn conversation_auto_opens_ui(_flags: i32) -> bool {
        // The shipped Codex API still documents NOAUTOBEGIN (0x1), but the
        // execute path always runs begin-core, which opens the conversation UI
        // unconditionally.
        true
    }

    pub(crate) fn conversation_auto_closes_ui(_flags: i32) -> bool {
        // Likewise NOAUTOEND (0x2) is never read by the conversation state
        // machine; end-core unconditionally unloads the conversation UI.
        true
    }

    pub(crate) fn conversation_voice_volume_percent(game_flags: i32) -> i32 {
        if game_flags & 1 != 0 {
            50
        } else if game_flags & 2 != 0 {
            63
        } else if game_flags & 4 != 0 {
            87
        } else if game_flags & 8 != 0 {
            100
        } else {
            75
        }
    }

    pub(crate) fn voice_text_duration_ms(text: &str) -> i32 {
        // Voice text time copies at most 1023 bytes, then splits on exactly
        // " \r\t\n". Each token is worth 350 ms and a fixed 500 ms is added.
        let bytes = text.as_bytes();
        let bytes = &bytes[..bytes.len().min(1023)];
        let mut tokens = 0i32;
        let mut in_token = false;
        for &byte in bytes {
            let delimiter = matches!(byte, b' ' | b'\r' | b'\t' | b'\n');
            if delimiter {
                in_token = false;
            } else if !in_token {
                tokens += 1;
                in_token = true;
            }
        }
        tokens.saturating_mul(350).saturating_add(500)
    }

    pub(crate) fn conversation_voice_or_text_duration_ms(
        &self,
        voice_key: &str,
        game_flags: i32,
        tail_delay_ms: i32,
    ) -> i32 {
        if game_flags & 0x10 != 0 {
            return tail_delay_ms;
        }
        let voice_key = voice_key.to_ascii_lowercase();
        if let Some(voice_duration_ms) =
            self.conversation_voice_duration_ms.get(&voice_key).copied()
        {
            return i64::from(voice_duration_ms)
                .saturating_add(500)
                .saturating_add(i64::from(tail_delay_ms))
                .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
        }
        let text_duration_ms = self
            .conversation_voice_subtitles
            .get(&voice_key)
            .map(|text| Self::voice_text_duration_ms(text))
            .unwrap_or_else(|| Self::voice_text_duration_ms(""));
        i64::from(text_duration_ms)
            .saturating_add(500)
            .saturating_add(i64::from(tail_delay_ms))
            .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
    }

    pub(crate) fn conversation_playback(
        &self,
        conversation_file: &str,
        conversation_name: &str,
    ) -> Option<crate::ConversationPlayback> {
        let key = script_conversation_file_key(conversation_file);
        let file = self.conversation_catalog.get(&key)?;
        let conversation = re_formats::find_conversation(file, conversation_name)?.clone();
        crate::ConversationPlayback::new(conversation)
    }

    pub(crate) fn conversation_reached_duration_ms(
        &self,
        reached: &crate::ConversationReached,
    ) -> i32 {
        match reached.timing {
            crate::ConversationReachedTiming::FixedMs(duration_ms) => duration_ms,
            crate::ConversationReachedTiming::VoiceOrText {
                game_flags,
                tail_delay_ms,
            } => self.conversation_voice_or_text_duration_ms(
                &reached.voice_key,
                game_flags,
                tail_delay_ms,
            ),
        }
    }

    pub(crate) fn conversation_choice_duration_ms(
        &self,
        choice: &crate::ConversationChoice,
    ) -> i32 {
        self.conversation_voice_or_text_duration_ms(
            &choice.voice_key,
            choice.game_flags,
            choice.tail_delay_ms,
        )
    }

    pub(crate) fn conversation_chosen_args(
        starter_guid: i32,
        post_transition_event_index: usize,
        choice_index: usize,
        duration_ms: i32,
        speaker_guid: i32,
    ) -> [i32; 5] {
        [
            starter_guid,
            i32::try_from(post_transition_event_index).unwrap_or(i32::MAX),
            i32::try_from(choice_index).unwrap_or(i32::MAX),
            duration_ms,
            speaker_guid,
        ]
    }

    /// The cast name `actor_guid` goes by in conversations, as its template writes it.
    pub(crate) fn conversation_cast_name(&self, actor_guid: i32) -> Option<String> {
        let template_name = self.thing_template_name(actor_guid)?;
        self.conversation_actor_cast_names
            .get(&template_name.to_ascii_lowercase())
            .cloned()
    }

    pub(crate) fn conversation_actor_guid_for_cast_name(&self, cast_name_wanted: &str) -> i32 {
        let mut non_party_match = None;
        for actor in self.world_state.actors.values() {
            let Some(template_name) = self.thing_template_name(actor.guid) else {
                continue;
            };
            let Some(cast_name) = self
                .conversation_actor_cast_names
                .get(&template_name.to_ascii_lowercase())
            else {
                continue;
            };
            if !cast_name.eq_ignore_ascii_case(cast_name_wanted) {
                continue;
            }
            // The cast list searches the rebuilt Party hash before the general
            // Actors hash, and removes party names from the latter.
            if actor.flags & THING_AF_INPARTY != 0 {
                return actor.guid;
            }
            non_party_match.get_or_insert(actor.guid);
        }
        non_party_match.unwrap_or(0)
    }

    pub(crate) fn conversation_speaker_guid(&self, reached: &crate::ConversationReached) -> i32 {
        match reached.kind {
            re_formats::ConversationCommandKind::Delay => 0,
            re_formats::ConversationCommandKind::AnswerGoto
            | re_formats::ConversationCommandKind::AnswerReturn => self.current_player_guid(),
            re_formats::ConversationCommandKind::Jump => 0,
            re_formats::ConversationCommandKind::Line => {
                self.conversation_actor_guid_for_cast_name(&reached.speaker_or_event)
            }
        }
    }

    pub(crate) fn conversation_actor_guids(
        &self,
        playback: &crate::ConversationPlayback,
    ) -> Vec<i32> {
        let mut actor_guids = Vec::new();
        let player_guid = self.current_player_guid();
        if player_guid != 0 {
            actor_guids.push(player_guid);
        }
        for actor_name in playback.actor_names() {
            let actor_guid = self.conversation_actor_guid_for_cast_name(&actor_name);
            if actor_guid != 0 && !actor_guids.contains(&actor_guid) {
                actor_guids.push(actor_guid);
            }
        }
        actor_guids
    }

    pub(crate) fn begin_conversation_weapons(
        &mut self,
        actor_guids: &[i32],
        flags: i32,
    ) -> Vec<(i32, Option<bool>)> {
        let snapshot = actor_guids
            .iter()
            .filter_map(|&actor_guid| {
                self.world_state
                    .actor(actor_guid)
                    .map(|actor| (actor_guid, actor.weapon_enabled))
            })
            .collect::<Vec<_>>();
        if flags & CONV_XFLAG_NOREMOVEWEAPONS == 0 {
            for &actor_guid in actor_guids {
                if self.thing_game_types.get(&actor_guid) != Some(&THING_TYPE_PLAYER) {
                    continue;
                }
                let Some(actor) = self.world_state.actors.get_mut(&actor_guid) else {
                    continue;
                };
                actor.flags2 |= ACTOR_OPEN_HANDS_FLAG2;
                if actor.weapon_enabled != Some(false) {
                    actor.weapon_enabled = Some(false);
                    self.conversation_weapon_redraws.push(actor_guid);
                }
            }
        }
        snapshot
    }

    pub(crate) fn begin_conversation_listen(
        &mut self,
        actor_guids: &[i32],
    ) -> Vec<ScriptSequenceEvent> {
        let mut events = Vec::new();
        for &actor_guid in actor_guids {
            if self.play_actor_motion_set_mode(actor_guid, MOTION_LISTEN, true, 1.0) {
                events.push(ScriptSequenceEvent::ConversationActorMotion {
                    actor_guid,
                    motion_mode: MOTION_LISTEN,
                });
            }
        }
        events
    }

    /// Marks the actors of a conversation as held in it: their minds wait while it runs.
    pub(crate) fn hold_conversation_actors(&mut self, actor_guids: &[i32]) {
        for &actor_guid in actor_guids {
            if let Some(actor) = self.world_state.actors.get_mut(&actor_guid) {
                actor.flags2 |= AI_ACTOR_DISPATCH_BLOCKED_FLAG2;
            }
        }
    }

    /// Lets the actors a conversation held go again.
    pub(crate) fn release_conversation_actors(&mut self, live: &LiveConversation) {
        for &(actor_guid, _) in &live.weapon_enabled_before {
            if let Some(actor) = self.world_state.actors.get_mut(&actor_guid) {
                actor.flags2 &= !AI_ACTOR_DISPATCH_BLOCKED_FLAG2;
            }
        }
    }

    pub(crate) fn end_conversation_weapons(&mut self, live: &LiveConversation) {
        if live.flags & CONV_XFLAG_NORESTOREWEAPONS != 0 {
            return;
        }
        for &(actor_guid, weapon_enabled) in &live.weapon_enabled_before {
            if self.thing_game_types.get(&actor_guid) != Some(&THING_TYPE_PLAYER) {
                continue;
            }
            let Some(actor) = self.world_state.actors.get_mut(&actor_guid) else {
                continue;
            };
            actor.flags2 &= !ACTOR_OPEN_HANDS_FLAG2;
            if actor.weapon_enabled != weapon_enabled {
                actor.weapon_enabled = weapon_enabled;
                self.conversation_weapon_redraws.push(actor_guid);
            }
        }
    }

    pub(crate) fn advance_live_conversation_at(
        &mut self,
        live_index: usize,
        now: Instant,
    ) -> (usize, usize, Vec<ScriptSequenceEvent>) {
        if live_index >= self.live_conversations.len() {
            return (usize::MAX, 0, Vec::new());
        }
        let mut live = self.live_conversations.remove(live_index);
        let session_index = live.session_index;
        if live.playback.is_waiting_for_choice() || now < live.next_advance_at {
            self.live_conversations.insert(live_index, live);
            return (session_index, 0, Vec::new());
        }

        let mut invocations = 0usize;
        let mut sequence_events = Vec::new();
        loop {
            let Some(advance) = live.playback.advance() else {
                break;
            };
            match advance {
                crate::ConversationAdvance::Reached(reached) => {
                    let duration_ms = self.conversation_reached_duration_ms(&reached);
                    let speaker_guid = self.conversation_speaker_guid(&reached);
                    let is_answer = matches!(
                        reached.kind,
                        re_formats::ConversationCommandKind::AnswerGoto
                            | re_formats::ConversationCommandKind::AnswerReturn
                    );
                    if reached.kind == re_formats::ConversationCommandKind::Line {
                        let game_flags = match reached.timing {
                            crate::ConversationReachedTiming::VoiceOrText {
                                game_flags, ..
                            } => game_flags,
                            crate::ConversationReachedTiming::FixedMs(_) => 0,
                        };
                        sequence_events.push(ScriptSequenceEvent::ConversationVoice {
                            voice_key: reached.voice_key.clone(),
                            volume_percent: Self::conversation_voice_volume_percent(game_flags),
                            speaker_guid,
                            speaker_name: reached.speaker_or_event.clone(),
                        });
                        self.set_conversation_talker(
                            &mut live,
                            Some(speaker_guid),
                            &mut sequence_events,
                        );
                    } else {
                        sequence_events.push(ScriptSequenceEvent::ConversationClear);
                        if is_answer {
                            self.set_conversation_talker(&mut live, None, &mut sequence_events);
                            sequence_events.push(ScriptSequenceEvent::ConversationChoices {
                                script_guid: live.script_guid,
                                starter_guid: live.starter_guid,
                                voice_keys: live
                                    .playback
                                    .choices()
                                    .iter()
                                    .map(|choice| choice.voice_key.clone())
                                    .collect(),
                            });
                        }
                    }
                    if live.flags & CONV_XFLAG_WANTFEEDBACK != 0
                        && let Some(session) = self.sessions.get_mut(session_index)
                    {
                        let event_index =
                            i32::try_from(reached.cursor.event_index).unwrap_or(i32::MAX);
                        let command_index =
                            i32::try_from(reached.cursor.command_index).unwrap_or(i32::MAX);
                        invocations += session
                            .session
                            .conversation_reached(
                                live.script_guid,
                                [
                                    live.starter_guid,
                                    event_index,
                                    command_index,
                                    duration_ms,
                                    speaker_guid,
                                ],
                            )
                            .len();
                    }
                    if reached.waiting_for_choice {
                        live.next_advance_at = now;
                        break;
                    }
                    if duration_ms > 0 {
                        live.next_advance_at = now
                            .checked_add(std::time::Duration::from_millis(duration_ms as u64))
                            .unwrap_or(now);
                        break;
                    }
                }
                crate::ConversationAdvance::Jump(_) => {
                    sequence_events.push(ScriptSequenceEvent::ConversationClear);
                    continue;
                }
                crate::ConversationAdvance::Ended(ended) => {
                    self.set_conversation_talker(&mut live, None, &mut sequence_events);
                    self.end_conversation_weapons(&live);
                    self.release_conversation_actors(&live);
                    if live.flags & CONV_XFLAG_WANTFEEDBACK != 0
                        && let Some(session) = self.sessions.get_mut(session_index)
                    {
                        invocations += session
                            .session
                            .conversation_ended(
                                live.script_guid,
                                live.starter_guid,
                                false,
                                ended.return_value,
                            )
                            .len();
                    }
                    if Self::conversation_auto_closes_ui(live.flags) {
                        sequence_events.push(ScriptSequenceEvent::ConversationUiClose);
                    }
                    sequence_events.push(ScriptSequenceEvent::ConversationAutoEnd {
                        script_guid: live.script_guid,
                        starter_guid: live.starter_guid,
                        invocations,
                    });
                    return (session_index, invocations, sequence_events);
                }
            }
        }

        if live.playback.is_active() {
            self.live_conversations.insert(live_index, live);
        }
        (session_index, invocations, sequence_events)
    }

    pub(crate) fn advance_live_conversations(
        &mut self,
        now: Instant,
        report: &mut ScriptAdvanceReport,
    ) {
        let due = self
            .live_conversations
            .iter()
            .filter(|live| !live.playback.is_waiting_for_choice() && live.next_advance_at <= now)
            .map(|live| (live.session_index, live.script_guid, live.starter_guid))
            .collect::<Vec<_>>();
        for (session_index, script_guid, starter_guid) in due {
            let Some(live_index) = self.live_conversations.iter().position(|live| {
                live.session_index == session_index
                    && live.script_guid == script_guid
                    && live.starter_guid == starter_guid
            }) else {
                continue;
            };
            let (_, invocations, sequence_events) =
                self.advance_live_conversation_at(live_index, now);
            report.invocations += invocations;
            report.sequence_events.extend(sequence_events);
            if invocations != 0 {
                let effects = self.collect_post_callback_effects(session_index);
                report.new_world_commands += effects.new_world_commands;
                report.render_updates.extend(effects.render_updates);
                report.sequence_events.extend(effects.sequence_events);
            }
        }
        self.drain_conversation_weapon_redraws(&mut report.render_updates);
    }

    pub fn choose_live_conversation(
        &mut self,
        script_guid: i32,
        starter_guid: i32,
        choice_index: usize,
        now: Instant,
    ) -> Option<ScriptEffects> {
        let live_index = self.live_conversations.iter().position(|live| {
            live.script_guid == script_guid
                && live.starter_guid == starter_guid
                && live.playback.is_waiting_for_choice()
        })?;
        let choice = self.live_conversations[live_index]
            .playback
            .choices()
            .get(choice_index)?
            .clone();
        let duration_ms = self.conversation_choice_duration_ms(&choice);
        let mut live = self.live_conversations.remove(live_index);
        let session_index = live.session_index;
        let Some(selection) = live.playback.choose(choice_index) else {
            self.live_conversations.insert(live_index, live);
            return None;
        };
        let speaker_guid = self.current_player_guid();
        let mut talk_listen_events = Vec::new();
        self.set_conversation_talker(&mut live, Some(speaker_guid), &mut talk_listen_events);
        let args = Self::conversation_chosen_args(
            live.starter_guid,
            live.playback.current_event_index(),
            selection.choice_index,
            duration_ms,
            speaker_guid,
        );

        if live.flags & CONV_XFLAG_WANTFEEDBACK != 0
            && let Some(session) = self.sessions.get_mut(session_index)
        {
            let _ = session.session.conversation_chosen(live.script_guid, args);
        }

        live.next_advance_at = if duration_ms > 0 {
            now.checked_add(std::time::Duration::from_millis(duration_ms as u64))
                .unwrap_or(now)
        } else {
            now
        };
        self.live_conversations.insert(live_index, live);

        let mut effects = self.collect_post_callback_effects(session_index);
        effects
            .sequence_events
            .push(ScriptSequenceEvent::ConversationVoice {
                voice_key: choice.voice_key,
                volume_percent: Self::conversation_voice_volume_percent(choice.game_flags),
                speaker_guid,
                speaker_name: self
                    .conversation_cast_name(speaker_guid)
                    .unwrap_or_default(),
            });
        effects.sequence_events.extend(talk_listen_events);
        if duration_ms <= 0 {
            let mut report = ScriptAdvanceReport::default();
            self.advance_live_conversations(now, &mut report);
            effects.new_world_commands += report.new_world_commands;
            effects.render_updates.extend(report.render_updates);
            effects.sequence_events.extend(report.sequence_events);
        }
        Some(effects)
    }

    pub fn skip_live_conversation(&mut self, now: Instant, force: bool) -> Option<ScriptEffects> {
        let live_index = self.live_conversations.len().checked_sub(1)?;
        if !Self::conversation_can_skip(self.live_conversations[live_index].flags, force) {
            return None;
        }
        let mut live = self.live_conversations.remove(live_index);
        live.next_advance_at = now
            .checked_add(std::time::Duration::from_millis(1))
            .unwrap_or(now);
        let mut effects = ScriptEffects::default();
        self.set_conversation_talker(&mut live, None, &mut effects.sequence_events);
        effects
            .sequence_events
            .push(ScriptSequenceEvent::ConversationClear);
        self.live_conversations.insert(live_index, live);
        Some(effects)
    }

    pub fn abort_live_conversation(&mut self, force: bool) -> Option<ScriptEffects> {
        let live = self.live_conversations.last()?;
        if !Self::conversation_can_abort(live.flags, force) {
            return None;
        }

        let live = self.live_conversations.pop()?;
        let mut live = live;
        let session_index = live.session_index;
        let mut invocations = 0usize;
        let mut teardown_events = Vec::new();
        self.set_conversation_talker(&mut live, None, &mut teardown_events);
        self.end_conversation_weapons(&live);
        self.release_conversation_actors(&live);
        if live.flags & CONV_XFLAG_WANTFEEDBACK != 0
            && let Some(session) = self.sessions.get_mut(session_index)
        {
            invocations += session
                .session
                .conversation_ended(
                    live.script_guid,
                    live.starter_guid,
                    true,
                    live.playback.return_value(),
                )
                .len();
        }

        let mut effects = ScriptEffects::default();
        effects.sequence_events.extend(teardown_events);
        effects
            .sequence_events
            .push(ScriptSequenceEvent::ConversationClear);
        if Self::conversation_auto_closes_ui(live.flags) {
            effects
                .sequence_events
                .push(ScriptSequenceEvent::ConversationUiClose);
        }
        effects
            .sequence_events
            .push(ScriptSequenceEvent::ConversationAutoEnd {
                script_guid: live.script_guid,
                starter_guid: live.starter_guid,
                invocations,
            });
        if invocations != 0 {
            let callback_effects = self.collect_post_callback_effects(session_index);
            effects.new_world_commands += callback_effects.new_world_commands;
            effects
                .render_updates
                .extend(callback_effects.render_updates);
            effects
                .sequence_events
                .extend(callback_effects.sequence_events);
        }
        self.drain_conversation_weapon_redraws(&mut effects.render_updates);
        Some(effects)
    }

    /// Asks the renderer to redraw the held weapon of every actor a conversation put it
    /// away from or gave it back to since the last ask.
    pub(crate) fn drain_conversation_weapon_redraws(
        &mut self,
        render_updates: &mut Vec<ScriptRenderUpdate>,
    ) {
        for actor_guid in std::mem::take(&mut self.conversation_weapon_redraws) {
            render_updates.push(ScriptRenderUpdate::ActorWeaponVisibilitySet { actor_guid });
        }
    }

    pub(crate) fn category_thirteen_read_text(
        &self,
        item_guid: i32,
    ) -> Option<re_formats::ChronicleText> {
        let name = self.sessions.iter().find_map(|session| {
            session
                .session
                .script_runtime
                .host()
                .item_read_text_name(item_guid)
                .map(str::to_owned)
        })?;
        resolved_read_text(&self.read_text_catalog, &name)
    }

    pub(crate) fn auto_complete_recent_conversations_for_session(
        &mut self,
        session_index: usize,
    ) -> Vec<ScriptSequenceEvent> {
        enum PendingConversationEvent {
            Execute {
                script_guid: i32,
                conversation_name: Option<String>,
                conversation_file: Option<String>,
                flags: i32,
                starter_guid: i32,
            },
            Begin,
            End {
                flags: i32,
            },
        }

        let pending = {
            let Some(session) = self.sessions.get_mut(session_index) else {
                return Vec::new();
            };
            let host = session.session.script_runtime.host();
            let start = session
                .applied_conversation_feedback_count
                .min(host.conversation_events().len());
            let pending = host.conversation_events()[start..]
                .iter()
                .map(|event| match *event {
                    crate::RuntimeConversationEvent::Execute {
                        script_guid,
                        conversation_name,
                        conversation_file,
                        flags,
                        starter_guid,
                        ..
                    } => PendingConversationEvent::Execute {
                        script_guid,
                        conversation_name: conversation_name
                            .and_then(|handle| host.string_value(handle).map(str::to_owned)),
                        conversation_file: conversation_file
                            .and_then(|handle| host.string_value(handle).map(str::to_owned)),
                        flags,
                        starter_guid,
                    },
                    crate::RuntimeConversationEvent::Begin { .. } => {
                        PendingConversationEvent::Begin
                    }
                    crate::RuntimeConversationEvent::End { flags, .. } => {
                        PendingConversationEvent::End { flags }
                    }
                })
                .collect::<Vec<_>>();
            session.applied_conversation_feedback_count = host.conversation_events().len();
            pending
        };

        let mut feedback_events = Vec::new();
        for event in pending {
            let PendingConversationEvent::Execute {
                script_guid,
                conversation_name,
                conversation_file,
                flags,
                starter_guid,
            } = event
            else {
                match event {
                    PendingConversationEvent::Begin => {}
                    PendingConversationEvent::End { flags } => {
                        feedback_events.extend(self.end_current_live_conversation_explicit(flags));
                    }
                    PendingConversationEvent::Execute { .. } => unreachable!(),
                }
                continue;
            };
            let playback = conversation_file.as_deref().and_then(|conversation_file| {
                conversation_name.as_deref().and_then(|conversation_name| {
                    self.conversation_playback(conversation_file, conversation_name)
                })
            });
            if let Some(playback) = playback {
                // Single-player has one global current conversation. A successful
                // ExecuteConversation silently tears down that current object before
                // installing and beginning the replacement. Failed conversation
                // resolution never reaches this replacement path.
                feedback_events.extend(self.end_current_live_conversation_explicit(0));
                let actor_guids = self.conversation_actor_guids(&playback);
                feedback_events.extend(self.begin_conversation_listen(&actor_guids));
                let weapon_enabled_before = self.begin_conversation_weapons(&actor_guids, flags);
                self.hold_conversation_actors(&actor_guids);
                if flags & CONV_XFLAG_STOPACTORS != 0 {
                    self.world_move_stop_pending = true;
                }
                if Self::conversation_auto_opens_ui(flags) {
                    feedback_events.push(ScriptSequenceEvent::ConversationUiOpen);
                }
                self.live_conversations.push(LiveConversation {
                    session_index,
                    script_guid,
                    starter_guid,
                    flags,
                    talking_actor_guid: None,
                    weapon_enabled_before,
                    playback,
                    // The first line is reached when conversations move on at the end of this
                    // frame, once what the starting script did before it (a party teleport)
                    // has taken hold.
                    next_advance_at: re_core::clock::now(),
                });
                continue;
            }

            // ExecuteConversation simply returns false if construction or
            // conversation resolution fails. It does not synthesize a convended
            // callback for an object that never became current.
        }
        feedback_events
    }

    pub(crate) fn end_current_live_conversation_explicit(
        &mut self,
        _flags: i32,
    ) -> Vec<ScriptSequenceEvent> {
        let mut events = Vec::new();
        if let Some(mut live) = self.live_conversations.pop() {
            self.set_conversation_talker(&mut live, None, &mut events);
            self.end_conversation_weapons(&live);
            self.release_conversation_actors(&live);
            events.push(ScriptSequenceEvent::ConversationClear);
            events.push(ScriptSequenceEvent::ConversationUiClose);
        }
        events
    }
}
