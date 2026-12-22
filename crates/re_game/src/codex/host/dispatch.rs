//! Host-call dispatch and value conversion.

use super::*;

impl RuntimeCodexHost {
    pub(crate) fn seed_buy_catalog(&mut self, filename: impl AsRef<str>, catalog: BuyCatalog) {
        let filename = normalize_buy_sell_filename(filename.as_ref());
        if filename.is_empty() {
            return;
        }
        let basename = filename
            .replace('\\', "/")
            .rsplit('/')
            .next()
            .unwrap_or(filename.as_str())
            .to_owned();
        self.buy_catalogs_by_name.insert(filename, catalog.clone());
        self.buy_catalogs_by_name.insert(basename, catalog);
    }

    pub(crate) fn seed_treasure_catalog(&mut self, catalog: TreasureCatalog) {
        self.treasure_catalog = catalog;
    }

    pub(crate) fn console_print_events(&self) -> &[RuntimeConsolePrintEvent] {
        &self.console_print_events
    }

    pub(crate) fn register_string(&mut self, handle: u32, value: impl Into<String>) {
        self.strings_by_handle.entry(handle).or_insert(value.into());
    }

    pub fn string_value(&self, handle: u32) -> Option<&str> {
        self.strings_by_handle.get(&handle).map(String::as_str)
    }

    pub(crate) fn intern_host_string(&mut self, value: impl Into<String>) -> u32 {
        let value = value.into();
        if let Some((&handle, _)) = self
            .strings_by_handle
            .iter()
            .find(|(_, existing)| existing.as_str() == value)
        {
            return handle;
        }
        let handle = self.string_handles.take();
        self.strings_by_handle.insert(handle, value);
        handle
    }

    pub(crate) fn call_real(&mut self, call: CodexNativeCall<'_>) -> Option<CodexNativeOutcome> {
        match (call.class_name, call.method_name, call.descriptor) {
            ("CodexQuest", "Load", "(Ljava/lang/String;)I") => Some(self.quest_load(call.args)),
            ("CodexQuest", "Destroy", "()Z") => Some(self.quest_destroy(call.args)),
            ("CodexQuest", "GetFlags", "()I") => Some(self.quest_get_flags(call.args)),
            ("CodexQuest", "SetFlags", "(I)I") => Some(self.quest_set_flags(call.args)),
            ("CodexQuest", "ClearFlags", "(I)I") => Some(self.quest_clear_flags(call.args)),
            ("CodexQuest", "GetNumItems", "()I") => Some(self.quest_get_num_items(call.args)),
            ("CodexQuest", "GetItemFlags", "(I)I") => Some(self.quest_get_item_flags(call.args)),
            ("CodexQuest", "SetItemFlags", "(II)I") => Some(self.quest_set_item_flags(call.args)),
            ("CodexQuest", "ClearItemFlags", "(II)I") => {
                Some(self.quest_clear_item_flags(call.args))
            }
            ("CodexQuest", "GetItemNumSteps", "(I)I") => {
                Some(self.quest_get_item_num_steps(call.args))
            }
            ("CodexQuest", "SetItemNumSteps", "(II)I") => {
                Some(self.quest_set_item_num_steps(call.args))
            }
            ("CodexQuest", "GetItemCurStep", "(I)I") => {
                Some(self.quest_get_item_cur_step(call.args))
            }
            ("CodexQuest", "SetItemCurStep", "(II)I") => {
                Some(self.quest_set_item_cur_step(call.args))
            }
            ("CodexConsole", "PrintFormatNLS", "(IILjava/lang/String;Ljava/lang/String;I)V") => {
                let [client, flags, key, value, color] = call.args else {
                    return Some(CodexNativeOutcome::Fault);
                };
                let value = match value {
                    CodexHostValue::Object(value) => *value,
                    _ => self.intern_host_string(""),
                };
                let result = self.console_print(
                    &[client.clone(), flags.clone(), key.clone(), color.clone()],
                    true,
                );
                if matches!(result, CodexNativeOutcome::Returned(_))
                    && let Some(event) = self.console_print_events.last_mut()
                {
                    event.operation = crate::ConsoleOperation::Format(value);
                }
                Some(result)
            }
            ("CodexConsole", "Clear", "(II)V") => {
                let [CodexHostValue::Int(client), CodexHostValue::Int(flags)] = call.args else {
                    return Some(CodexNativeOutcome::Fault);
                };
                self.console_print_events.push(RuntimeConsolePrintEvent {
                    operation: crate::ConsoleOperation::Clear,
                    client_guid: *client,
                    flags: *flags,
                    message: None,
                    color: 0,
                    localized: false,
                });
                Some(CodexNativeOutcome::Returned(CodexHostValue::Void))
            }
            ("CodexConsole", "Execute", "(Ljava/lang/String;)Z") => {
                let [CodexHostValue::Object(text)] = call.args else {
                    return Some(CodexNativeOutcome::Returned(CodexHostValue::Boolean(false)));
                };
                let allowed = self
                    .string_value(*text)
                    .and_then(crate::parse_console_line)
                    .is_some_and(|line| {
                        crate::CONSOLE_COMMANDS
                            .iter()
                            .any(|c| c.name == line.command)
                            && !matches!(
                                line.command.as_str(),
                                "savepath"
                                    | "advance"
                                    | "enemycount"
                                    | "totals"
                                    | "stcmd"
                                    | "stcmd2"
                                    | "changechronicle"
                                    | "changescene"
                                    | "jump"
                                    | "endgame"
                            )
                    });
                if allowed {
                    self.console_print_events.push(RuntimeConsolePrintEvent {
                        operation: crate::ConsoleOperation::Execute,
                        client_guid: 0,
                        flags: 0,
                        message: Some(*text),
                        color: 0,
                        localized: false,
                    });
                }
                Some(CodexNativeOutcome::Returned(CodexHostValue::Boolean(
                    allowed,
                )))
            }
            ("CodexConsole", "Print", "(IILjava/lang/String;I)V") => {
                Some(self.console_print(call.args, false))
            }
            ("CodexConsole", "PrintNLS", "(IILjava/lang/String;I)V") => {
                Some(self.console_print(call.args, true))
            }
            ("Codex", "SetTimer", "(IIIFFFF)Z") => Some(self.set_timer(call.args)),
            ("Codex", "KillTimer", "(II)Z") => Some(self.kill_timer(call.args)),
            ("Codex", "KillAllTimers", "(I)Z") => Some(self.kill_all_timers(call.args)),
            ("Codex", "CaptureThing", "(III)Z") => Some(self.capture_thing(call.args)),
            ("Codex", "ReleaseThing", "(II)Z") => Some(self.release_thing(call.args)),
            ("Codex", "GetClassThing", "(I)I") => Some(self.get_class_thing(call.args)),
            ("Codex", "ExecuteConversation", "(ILjava/lang/String;Ljava/lang/String;III)Z") => {
                Some(self.execute_conversation(call.args))
            }
            ("Codex", "BeginConversation", "(III)Z") => Some(self.begin_conversation(call.args)),
            ("Codex", "EndConversation", "(III)Z") => Some(self.end_conversation(call.args)),
            ("Codex", "ExecuteBuySell", "(IIII)Z") => Some(self.execute_buy_sell(call.args)),
            ("Codex", "AddBuySell", "(ILjava/lang/String;ILjava/lang/String;IFFI)Z") => {
                Some(self.add_buy_sell(call.args))
            }
            ("Codex", "BeginBuySell", "(II)Z") => Some(self.begin_buy_sell(call.args)),
            ("Codex", "EndBuySell", "(II)Z") => Some(self.end_buy_sell(call.args)),
            ("Codex", "RefillAllBuySells", "()V") => Some(self.refill_all_buy_sells(call.args)),
            ("Codex", "ExecuteText", "(IIILjava/lang/String;)Z") => {
                Some(self.execute_text(call.args))
            }
            ("Codex", "PlayVideo", "(ILjava/lang/String;I)Z") => Some(self.play_video(call.args)),
            ("Codex", "MessageRemoveBySystemId", "(I)V") => {
                Some(self.message_remove_by_system_id(call.args))
            }
            ("Codex", "MaterialSetFrame", "(Ljava/lang/String;I)V") => {
                Some(self.material_set_frame(call.args))
            }
            ("Codex", "PreloadModel", "(Ljava/lang/String;)Z") => {
                Some(self.preload_model(call.args))
            }
            ("Codex", "EnableLightStyle", "(I)V") => Some(self.set_light_style(call.args, true)),
            ("Codex", "DisableLightStyle", "(I)V") => Some(self.set_light_style(call.args, false)),
            ("Codex", "IsActorGuid", "(I)Z") => {
                Some(self.is_guid_kind(call.args, RuntimeThingKind::Actor))
            }
            ("Codex", "IsPlayerGuid", "(I)Z") => {
                Some(self.is_guid_kind(call.args, RuntimeThingKind::Player))
            }
            ("Codex", "IsItemGuid", "(I)Z") => {
                Some(self.is_guid_kind(call.args, RuntimeThingKind::Item))
            }
            ("Codex", "IsArmorGuid", "(I)Z") => {
                Some(self.is_guid_kind(call.args, RuntimeThingKind::Armor))
            }
            ("Codex", "IsWeaponGuid", "(I)Z") => {
                Some(self.is_guid_kind(call.args, RuntimeThingKind::Weapon))
            }
            ("Codex", "IsRegionGuid", "(I)Z") => {
                Some(self.is_guid_kind(call.args, RuntimeThingKind::Region))
            }
            ("Codex", "IsPropGuid", "(I)Z") => {
                Some(self.is_guid_kind(call.args, RuntimeThingKind::Prop))
            }
            ("Codex", "GetChronicleScript", "(I)Ljava/lang/Object;") => {
                Some(CodexNativeOutcome::Returned(CodexHostValue::Null))
            }
            ("CodexPlayer", "GetCurrentPlayer", "()I") => Some(CodexNativeOutcome::Returned(
                CodexHostValue::Int(self.current_player_guid),
            )),
            ("CodexPlayer", "GetNumPartyPlayers", "()I") => Some(CodexNativeOutcome::Returned(
                CodexHostValue::Int(self.party_player_count()),
            )),
            ("CodexPlayer", "GetPartyPlayer", "(I)I") => {
                Some(self.player_get_party_player(call.args))
            }
            ("CodexPlayer", "GetMaxMPPlayers", "()I") => {
                Some(CodexNativeOutcome::Returned(CodexHostValue::Int(0)))
            }
            ("CodexPlayer", "GetNumMPPlayers", "()I") => {
                Some(CodexNativeOutcome::Returned(CodexHostValue::Int(0)))
            }
            ("CodexPlayer", "GetMPPlayer", "(I)I") => Some(self.player_get_mp_player(call.args)),
            ("CodexPlayer", "SetCurrentPlayer", "()Z") => Some(self.player_set_current(call.args)),
            ("CodexPlayer", "GetPlayerName", "()Ljava/lang/String;") => {
                Some(self.player_get_name(call.args))
            }
            ("CodexPlayer", "SetPlayerName", "(Ljava/lang/String;)Z") => {
                Some(self.player_set_name(call.args))
            }
            ("CodexPlayer", "AwardPlayerExperience", "(I)Z") => {
                Some(self.player_award_experience(call.args))
            }
            ("CodexPlayer", "GetPlayerGroupLevel", "(Ljava/lang/String;)I") => {
                Some(self.player_get_group_level(call.args))
            }
            ("CodexPlayer", "SetPlayerGroupLevel", "(Ljava/lang/String;I)I") => {
                Some(self.player_set_group_level(call.args))
            }
            ("CodexPlayer", "SetPlayerHeadModel", "(Ljava/lang/String;)Z") => {
                Some(self.player_set_head_model(call.args))
            }
            ("CodexPlayer", "AddToParty", "()Z") => Some(self.player_add_to_party(call.args)),
            ("CodexPlayer", "RemoveFromParty", "()Z") => {
                Some(self.player_remove_from_party(call.args))
            }
            ("CodexPlayer", "AwardPartyExperience", "(I)V") => {
                Some(self.player_award_party_experience(call.args))
            }
            ("CodexPlayer", "TeleportPartyToConversation", "(II)Z") => {
                Some(self.teleport_party_to_conversation(call.args))
            }
            ("CodexPlayer", "TeleportPartyToEntrance", "(II)Z") => {
                Some(self.teleport_party_to_entrance(call.args))
            }
            ("CodexPlayer", "GetPlayerDisciplineState", "(Ljava/lang/String;)Z") => {
                Some(self.player_get_discipline_state(call.args))
            }
            ("CodexPlayer", "SetPlayerDisciplineState", "(Ljava/lang/String;Z)Z") => {
                Some(self.player_set_discipline_state(call.args))
            }
            ("CodexPlayer", "GetPlayerDisciplineReloadTime", "(I)I") => {
                Some(self.player_get_discipline_reload_time(call.args))
            }
            ("CodexSequence", "GetChronicleFlag", "(I)Z") => {
                Some(self.get_chronicle_flag(call.args))
            }
            ("CodexSequence", "GetCurrentLocation", "()I") => Some(CodexNativeOutcome::Returned(
                CodexHostValue::Int(self.current_location),
            )),
            ("CodexSequence", "GetChronicleInfoFlags", "()I") => Some(
                CodexNativeOutcome::Returned(CodexHostValue::Int(self.chronicle_info_flags)),
            ),
            ("CodexSequence", "SetNSSIndex", "(I)V") => {
                Some(self.sequence_set_nss_index(call.args))
            }
            ("CodexSequence", "GetNSSIndex", "()I") => Some(CodexNativeOutcome::Returned(
                CodexHostValue::Int(self.nss_index),
            )),
            ("CodexSequence", "GetReviveLocation", "()I") => Some(CodexNativeOutcome::Returned(
                CodexHostValue::Int(self.chronicle.get().revive.unwrap_or_default().0),
            )),
            ("CodexSequence", "SetReviveLocation", "(II)Z") => {
                Some(self.sequence_set_revive_location(call.args))
            }
            ("CodexSequence", "GetPortalLocation", "()I") => Some(CodexNativeOutcome::Returned(
                CodexHostValue::Int(self.chronicle.get().portal.unwrap_or_default().0),
            )),
            ("CodexSequence", "SetPortalLocation", "(II)Z") => {
                Some(self.sequence_set_portal_location(call.args))
            }
            ("CodexSequence", "SetChronicleFlag", "(I)Z") => {
                Some(self.set_chronicle_flag(call.args))
            }
            ("CodexSequence", "ClearChronicleFlag", "(I)Z") => {
                Some(self.clear_chronicle_flag(call.args))
            }
            ("CodexSequence", "ToggleChronicleFlag", "(I)Z") => {
                Some(self.toggle_chronicle_flag(call.args))
            }
            ("CodexSequence", "ClearAllChronicleFlags", "()V") => {
                Some(self.clear_all_chronicle_flags(call.args))
            }
            ("CodexSequence", "ChangeChronicle", "(Ljava/lang/String;)V") => {
                Some(self.sequence_change_chronicle(call.args))
            }
            ("CodexSequence", "ChangeScene", "(Ljava/lang/String;Ljava/lang/String;)V") => {
                Some(self.sequence_change_scene(call.args))
            }
            ("CodexSequence", "ChangeExit", "(Ljava/lang/String;ILjava/lang/String;I)Z") => {
                Some(self.sequence_change_exit(call.args))
            }
            ("CodexSequence", "OpenExit", "(Ljava/lang/String;I)V") => {
                Some(self.sequence_open_exit(call.args))
            }
            ("CodexSequence", "CloseExit", "(Ljava/lang/String;I)V") => {
                Some(self.sequence_close_exit(call.args))
            }
            ("CodexSequence", "IsExitClosed", "(Ljava/lang/String;I)Z") => {
                Some(self.sequence_is_exit_closed(call.args))
            }
            ("CodexSequence", "IsExitValid", "(Ljava/lang/String;I)Z") => {
                Some(self.sequence_is_exit_valid(call.args))
            }
            ("CodexSequence", "GetLocationName", "(I)Ljava/lang/String;") => {
                Some(self.sequence_get_location_name(call.args))
            }
            ("CodexSequence", "GetLocationFlags", "(Ljava/lang/String;)I") => {
                Some(self.sequence_location_flags(call.args, |_| (0, 0)))
            }
            ("CodexSequence", "SetLocationFlags", "(Ljava/lang/String;I)I") => {
                Some(self.sequence_location_flags(call.args, |flags| (flags, 0)))
            }
            ("CodexSequence", "ClearLocationFlags", "(Ljava/lang/String;I)I") => {
                Some(self.sequence_location_flags(call.args, |flags| (0, flags)))
            }
            ("CodexSequence", "Jump", "(Ljava/lang/String;I)V") => {
                Some(self.sequence_jump(call.args))
            }
            ("CodexSequence", "TakeExit", "(II)V") => Some(self.sequence_take_exit(call.args)),
            ("CodexSequence", "EndGame", "()V") => Some(self.sequence_end_game(call.args)),
            ("CodexSequence", "SetupAdvance", "(Ljava/lang/String;Ljava/lang/String;I)V") => {
                Some(self.sequence_setup_advance(call.args))
            }
            ("CodexSequence", "SaveBoolean", "(Z)Z") => Some(self.save_boolean(call.args)),
            ("CodexSequence", "RestoreBoolean", "()Z") => Some(self.restore_boolean(call.args)),
            ("CodexSequence", "SaveInt", "(I)Z") => Some(self.save_int(call.args)),
            ("CodexSequence", "RestoreInt", "()I") => Some(self.restore_int(call.args)),
            ("CodexSequence", "SaveFloat", "(F)Z") => Some(self.save_float(call.args)),
            ("CodexSequence", "RestoreFloat", "()F") => Some(self.restore_float(call.args)),
            ("CodexSequence", "SaveString", "(Ljava/lang/String;)I") => {
                Some(self.save_string(call.args))
            }
            ("CodexSequence", "RestoreString", "()Ljava/lang/String;") => {
                Some(self.restore_string(call.args))
            }
            ("CodexSequence", "CreateTeleporter", "(ILjava/lang/String;Ljava/lang/String;II)Z") => {
                Some(self.sequence_create_teleporter(call.args))
            }
            ("CodexSequence", "ActivateTeleporter", "(II)Z") => {
                Some(self.sequence_activate_teleporter(call.args))
            }
            ("CodexSequence", "Advance", "(I)V") => Some(self.sequence_advance(call.args)),
            ("CodexSequence", "Vault", "(I)V") => Some(self.sequence_vault(call.args)),
            ("CodexSequence", "SaveGame", "()V") => Some(self.sequence_save_game(call.args)),
            ("CodexCamera", "SetupCutscene", "(III)V") => {
                Some(self.camera_setup_cutscene(call.args))
            }
            ("CodexCamera", "SetShot", "(IIIIIF)V") => Some(self.camera_set_shot(call.args)),
            ("Codex", "BeginCutscene", "(II)V") => Some(self.begin_cutscene(call.args)),
            ("Codex", "EndCutscene", "(II)V") => Some(self.camera_release(call.args)),
            ("CodexCamera", "Release", "(I)V") => Some(self.camera_release(call.args)),
            ("CodexCamera", "PlayPath", "(IILjava/lang/String;F)Z") => {
                Some(self.camera_play_path(call.args))
            }
            ("CodexCamera", "ClearAllEffects", "(I)V") => {
                Some(self.camera_clear_all_effects(call.args))
            }
            ("CodexCamera", "AddFade", "(IFFFZ)I") => Some(self.camera_add_fade(call.args)),
            ("CodexCamera", "AddFlash", "(IFFFIZ)I") => Some(self.camera_add_flash(call.args)),
            ("CodexCamera", "AddFilter", "(IFI)I") => Some(self.camera_add_filter(call.args)),
            ("CodexSound", "CreateAtThing", "(ILjava/lang/String;FFIIII)I") => {
                Some(self.sound_create_at_thing(call.args))
            }
            ("CodexSound", "CreateLocal", "(ILjava/lang/String;IIII)I") => {
                Some(self.sound_create_local(call.args))
            }
            ("CodexSound", "CreateAtPos", "(ILjava/lang/String;FFIII[F)I") => {
                Some(self.sound_create_at_pos(call.args))
            }
            ("CodexSound", "Stop", "()V") => Some(self.sound_stop(call.args)),
            ("CodexSound", "PlayVoice", "(ILjava/lang/String;I)F") => {
                Some(self.sound_play_voice(call.args))
            }
            ("CodexThing", "GuidFromCastID", "(Ljava/lang/String;)I") => {
                Some(self.guid_from_cast_id(call.args))
            }
            ("CodexThing", "GetName", "()Ljava/lang/String;") => {
                let name = self.thing_name(receiver_guid(call.args).unwrap_or(0));
                let handle = self.intern_host_string(name);
                let name = CodexHostValue::Object(handle);
                Some(CodexNativeOutcome::Returned(name))
            }
            ("CodexThing", "GetThingType", "()I") => {
                let number = self.thing_type_number(receiver_guid(call.args).unwrap_or(0));
                let number = number.map_or(-1, |number| number as i32);
                Some(CodexNativeOutcome::Returned(CodexHostValue::Int(number)))
            }
            ("CodexThing", "GetSurfaceMaterial", "()Ljava/lang/String;") => {
                let name = self.floor_material(receiver_guid(call.args).unwrap_or(0));
                let handle = self.intern_host_string(name);
                let name = CodexHostValue::Object(handle);
                Some(CodexNativeOutcome::Returned(name))
            }
            ("CodexWorld", "CreateThing", "(Ljava/lang/String;[F[F)I") => {
                Some(self.world_create_thing(call.args))
            }
            ("CodexThing", "GetTemplateName", "()Ljava/lang/String;") => {
                Some(self.thing_get_template_name(call.args))
            }
            ("CodexThing", "Trigger", "(IIFFFF)Z") => Some(self.thing_trigger(call.args)),
            ("CodexThing", "SpawnThing", "(Ljava/lang/String;)I") => {
                Some(self.spawn_thing(call.args, false))
            }
            ("CodexThing", "SpawnThingNear", "(Ljava/lang/String;FI)I") => {
                Some(self.spawn_thing(call.args, true))
            }
            ("CodexThing", "Remove", "()Z") => Some(self.thing_remove(call.args)),
            ("CodexThing", "GetThingFlags", "()I") => Some(self.thing_get_flags(call.args)),
            ("CodexThing", "SetThingFlags", "(I)I") => Some(self.thing_set_flags(call.args)),
            ("CodexThing", "ClearThingFlags", "(I)I") => Some(self.thing_clear_flags(call.args)),
            ("CodexThing", "GetRenderFlags", "()I") => Some(self.thing_get_render_flags(call.args)),
            ("CodexThing", "SetRenderFlags", "(I)I") => {
                Some(self.thing_set_render_flags(call.args))
            }
            ("CodexThing", "ClearRenderFlags", "(I)I") => {
                Some(self.thing_clear_render_flags(call.args))
            }
            ("CodexThing", "GetPhysicsFlags", "()I") => {
                Some(self.thing_get_physics_flags(call.args))
            }
            ("CodexThing", "SetPhysicsFlags", "(I)I") => {
                Some(self.thing_set_physics_flags(call.args))
            }
            ("CodexThing", "ClearPhysicsFlags", "(I)I") => {
                Some(self.thing_clear_physics_flags(call.args))
            }
            ("CodexThing", "GetExpireTime", "()I") => Some(self.thing_get_expire_time(call.args)),
            ("CodexThing", "SetExpireTime", "(I)I") => Some(self.thing_set_expire_time(call.args)),
            ("CodexThing", "GetMoveType", "()I") => Some(self.thing_get_move_type(call.args)),
            ("CodexThing", "SetMoveType", "(I)I") => Some(self.thing_set_move_type(call.args)),
            ("CodexThing", "GetCollideType", "()I") => Some(self.thing_get_collide_type(call.args)),
            ("CodexThing", "SetCollideType", "(I)I") => {
                Some(self.thing_set_collide_type(call.args))
            }
            ("CodexThing", "GetCollideRadius", "()F") => {
                Some(self.thing_get_collide_radius(call.args))
            }
            ("CodexThing", "SetCollideRadius", "(F)F") => {
                Some(self.thing_set_collide_radius(call.args))
            }
            ("CodexThing", "GetCollideHeight", "()F") => {
                Some(self.thing_get_collide_height(call.args))
            }
            ("CodexThing", "SetCollideHeight", "(F)F") => {
                Some(self.thing_set_collide_height(call.args))
            }
            ("CodexThing", "GetFramePosition", "(I)[F") => {
                Some(self.thing_get_frame_position(call.args))
            }
            ("CodexThing", "GetFrameOrientation", "(I)[F") => {
                Some(self.thing_get_frame_orientation(call.args))
            }
            ("CodexThing", "GetNumFrames", "()I") => Some(self.thing_get_num_frames(call.args)),
            ("CodexThing", "GetCurFrame", "()I") => Some(self.thing_get_cur_frame(call.args)),
            ("CodexThing", "GetGoalFrame", "()I") => Some(self.thing_get_goal_frame(call.args)),
            ("CodexThing", "GetPosition", "()[F") => Some(self.thing_get_position(call.args)),
            ("CodexThing", "GetOrientation", "()[F") => Some(self.thing_get_orientation(call.args)),
            ("CodexThing", "GetVelocity", "()[F") => {
                Some(self.thing_get_velocity(call.args, false))
            }
            ("CodexThing", "GetRotVelocity", "()[F") => {
                Some(self.thing_get_velocity(call.args, true))
            }
            ("CodexThing", "IsMoving", "()Z") => Some(self.thing_is_moving(call.args)),
            ("CodexThing", "GetLocationNum", "()I") => Some(self.thing_get_location_num(call.args)),
            ("CodexThing", "SetFramePosition", "(I[F)Z") => {
                Some(self.thing_set_frame_position(call.args))
            }
            ("CodexThing", "SetFrameOrientation", "(I[F)Z") => {
                Some(self.thing_set_frame_orientation(call.args))
            }
            ("CodexThing", "ClearFrames", "()Z") => Some(self.thing_clear_frames(call.args)),
            ("CodexThing", "AllocateFrames", "(I)Z") => Some(self.thing_allocate_frames(call.args)),
            ("CodexThing", "SetPosition", "([F)Z") => Some(self.thing_set_position(call.args)),
            ("CodexThing", "SetOrientation", "([F)Z") => {
                Some(self.thing_set_orientation(call.args))
            }
            ("CodexThing", "SetModel", "(Ljava/lang/String;)Z") => {
                Some(self.thing_set_model(call.args))
            }
            ("CodexThing", "SetFoley", "(Ljava/lang/String;)Z") => {
                Some(self.thing_set_foley(call.args))
            }
            ("CodexThing", "MoveToFrame", "(IF)Z") => Some(self.thing_move_to_frame(call.args)),
            ("CodexThing", "Stop", "()Z") => Some(self.thing_stop(call.args)),
            ("CodexThing", "StopMotion", "()V") => Some(self.thing_stop_motion(call.args)),
            ("CodexThing", "StopAction", "()V") => Some(self.thing_stop_action(call.args)),
            ("CodexThing", "AttachThing", "(II[FI)Z") => Some(self.thing_attach(call.args)),
            ("CodexThing", "DetachThing", "(I)Z") => Some(self.thing_detach(call.args)),
            ("CodexThing", "DetachAllThings", "()Z") => Some(self.thing_detach_all(call.args)),
            ("CodexThing", "GetNumAttachments", "()I") => {
                Some(self.thing_get_num_attachments(call.args))
            }
            ("CodexThing", "GetNthAttachment", "(I)I") => {
                Some(self.thing_get_nth_attachment(call.args))
            }
            ("CodexThing", "GetAttachedToThing", "()I") => {
                Some(self.thing_get_attached_to(call.args))
            }
            ("CodexThing", "FindBone", "(I)I") => Some(self.thing_find_bone(call.args)),
            ("CodexThing", "FindBoneOffset", "(I)[F") => {
                Some(self.thing_find_bone_offset(call.args))
            }
            ("CodexThing", "FireProjectileAtThing", "(Ljava/lang/String;I[F)I") => {
                Some(self.thing_fire_projectile_at_thing(call.args))
            }
            ("CodexThing", "FireProjectileAtPos", "(Ljava/lang/String;[F[F)I") => {
                Some(self.thing_fire_projectile_at_pos(call.args))
            }
            ("CodexProjectile", "GetProjectileFlags", "()I") => {
                Some(self.projectile_get_flags(call.args))
            }
            ("CodexProjectile", "SetProjectileFlags", "(I)I") => {
                Some(self.projectile_set_flags(call.args, false))
            }
            ("CodexProjectile", "ClearProjectileFlags", "(I)I") => {
                Some(self.projectile_set_flags(call.args, true))
            }
            ("CodexProjectile", "GetProjectileDamage", "()I") => {
                Some(self.projectile_get_damage(call.args))
            }
            ("CodexProjectile", "SetProjectileDamage", "(I)I") => {
                Some(self.projectile_set_damage(call.args))
            }
            ("CodexProjectile", "GetProjectileDamageType", "()I") => {
                Some(self.projectile_get_damage_type(call.args))
            }
            ("CodexProjectile", "SetProjectileDamageType", "(I)I") => {
                Some(self.projectile_set_damage_type(call.args))
            }
            ("CodexProjectile", "GetProjectileOwner", "()I") => {
                Some(self.projectile_get_owner(call.args))
            }
            ("CodexProjectile", "SetProjectileOwner", "(I)I") => {
                Some(self.projectile_set_owner(call.args))
            }
            ("CodexThing", "SetAlpha", "(FF)V") => Some(self.thing_set_alpha(call.args)),
            ("CodexThing", "SetScale", "(FF)V") => Some(self.thing_set_scale_scalar(call.args)),
            ("CodexThing", "SetScale", "([FF)V") => Some(self.thing_set_scale_vector(call.args)),
            ("CodexThing", "SetShell", "(Ljava/lang/String;IFFFF)V") => {
                Some(self.thing_set_shell(call.args))
            }
            ("CodexThing", "EndShell", "()V") => Some(self.thing_end_shell(call.args)),
            ("CodexThing", "EnableEmitter", "()Z") => Some(self.thing_set_emitter(call.args, true)),
            ("CodexThing", "DisableEmitter", "()Z") => {
                Some(self.thing_set_emitter(call.args, false))
            }
            ("CodexThing", "SetVelocity", "([F)Z") => {
                Some(self.thing_set_velocity(call.args, false))
            }
            ("CodexThing", "SetRotVelocity", "([F)Z") => {
                Some(self.thing_set_velocity(call.args, true))
            }
            ("CodexThing", "GetDescriptionID", "()Ljava/lang/String;") => {
                Some(self.thing_get_description_id(call.args))
            }
            ("CodexThing", "SetDescriptionID", "(Ljava/lang/String;)Z") => {
                Some(self.thing_set_description_id(call.args))
            }
            ("CodexThing", "LookAtThing", "(I)Z") => Some(self.thing_look_at_thing(call.args)),
            ("CodexThing", "LookAtPos", "([F)Z") => Some(self.thing_look_at_pos(call.args)),
            ("CodexThing", "PlayMotionSetMode", "(IZF)I") => {
                Some(self.thing_play_motion_set_mode(call.args))
            }
            ("CodexThing", "FreezeAnimations", "()Z") => {
                Some(self.thing_set_animations_frozen(call.args, true))
            }
            ("CodexThing", "UnfreezeAnimations", "()Z") => {
                Some(self.thing_set_animations_frozen(call.args, false))
            }
            ("CodexThing", "RotatePivot", "(IF)Z") => Some(self.thing_rotate_pivot(call.args)),
            ("CodexActor", "GetActorAura", "()Ljava/lang/String;") => {
                Some(self.get_actor_aura(call.args))
            }
            ("CodexActor", "SetActorAura", "(Ljava/lang/String;)V")
            | ("CodexActor", "SetActorPredefinedAura", "(I)V") => {
                Some(self.set_actor_aura(call.args))
            }
            ("CodexCollision", "Create", "()I") => Some(self.search_create()),
            ("CodexCollision", "Free", "()V") => Some(self.search_free(call.args)),
            ("CodexCollision", "IgnoreAll", "()V") => Some(self.search_ignore_all(call.args)),
            ("CodexCollision", "AcceptType", "(I)V") => Some(self.search_accept_type(call.args)),
            ("CodexCollision", "GetNumResults", "()I") => Some(self.search_count(call.args)),
            ("CodexCollision", "GetResult", "(I)I") => Some(self.search_result(call.args)),
            ("CodexCollision", "ThingsInSphere", "([FFI)I") => Some(self.search_sphere(call.args)),
            ("CodexActor", "GetActorTeam", "()I") => Some(self.actor_get_team(call.args, false)),
            ("CodexActor", "GetActorOriTeam", "()I") => Some(self.actor_get_team(call.args, true)),
            ("CodexActor", "SetActorTeam", "(I)I") => Some(self.actor_set_team(call.args, false)),
            ("CodexActor", "SetActorOriTeam", "(I)I") => Some(self.actor_set_team(call.args, true)),
            ("CodexActor", "GetActorClanId", "()I") => Some(self.actor_get_clan_number(call.args)),
            ("CodexActor", "GetActorClan", "()Ljava/lang/String;") => {
                Some(self.actor_get_clan_text(call.args, |clan| Some(&clan.title), "None"))
            }
            ("CodexActor", "GetActorClanBeckoningTemplate", "()Ljava/lang/String;") => {
                Some(self.actor_get_clan_text(
                    call.args,
                    |clan| clan.beckons.as_deref(),
                    "***ERR:NoBeckoningTemplate***",
                ))
            }
            ("CodexActor", "GetActorClanShapeTemplate", "()Ljava/lang/String;") => {
                Some(self.actor_get_clan_text(
                    call.args,
                    |clan| clan.shape.as_deref(),
                    "***ERR:NoShapeTemplate***",
                ))
            }
            ("CodexActor", "GetActorFlags", "()I") => Some(self.actor_get_flags(call.args, false)),
            ("CodexActor", "GetActorFlags2", "()I") => Some(self.actor_get_flags(call.args, true)),
            ("CodexActor", "SetActorFlags", "(I)I") => Some(self.actor_set_flags(call.args, false)),
            ("CodexActor", "SetActorFlags2", "(I)I") => Some(self.actor_set_flags(call.args, true)),
            ("CodexActor", "ClearActorFlags", "(I)I") => {
                Some(self.actor_clear_flags(call.args, false))
            }
            ("CodexActor", "ClearActorFlags2", "(I)I") => {
                Some(self.actor_clear_flags(call.args, true))
            }
            ("CodexActor", "GetActorHealth", "()F") => Some(self.actor_get_health(call.args)),
            ("CodexActor", "SetActorHealth", "(F)F") => Some(self.actor_set_health(call.args)),
            ("CodexActor", "GetActorMaxHealth", "()F") => {
                Some(self.actor_get_max_health(call.args))
            }
            ("CodexActor", "SetActorMaxHealth", "(F)F") => {
                Some(self.actor_set_max_health(call.args))
            }
            ("CodexActor", "GetActorStat", "(I)F") => Some(self.actor_get_stat(call.args, false)),
            ("CodexActor", "SetActorStat", "(IF)F") => Some(self.actor_set_stat(call.args, false)),
            ("CodexActor", "GetActorBaseSoak", "(I)F") => Some(self.actor_get_base_soak(call.args)),
            ("CodexActor", "SetActorBaseSoak", "(IF)F") => {
                Some(self.actor_set_base_soak(call.args))
            }
            ("CodexActor", "GetActorBaseStat", "(I)F") => {
                Some(self.actor_get_stat(call.args, true))
            }
            ("CodexActor", "SetActorBaseStat", "(IF)F") => {
                Some(self.actor_set_stat(call.args, true))
            }
            ("CodexActor", "HealActor", "(F)Z") => Some(self.actor_heal(call.args)),
            ("CodexActor", "DamageActor", "(FII)Z") => Some(self.actor_damage(call.args)),
            ("CodexActor", "ReviveActor", "(FF)Z") => Some(self.actor_revive(call.args)),
            ("CodexActor", "ActorActionAttack", "(III)Z") => {
                Some(self.actor_action_attack(call.args))
            }
            ("CodexActor", "ActorActionCast", "(ILjava/lang/String;)Z") => {
                Some(self.actor_action_cast(call.args))
            }
            ("CodexActor", "ActorActionCastPos", "([FLjava/lang/String;)Z") => {
                Some(self.actor_action_cast_pos(call.args))
            }
            ("CodexActor", "CancelActorAction", "()Z") => {
                Some(self.actor_stop_action_bool(call.args))
            }
            ("CodexActor", "ActorFrenzy", "()Z") => Some(self.actor_set_frenzy(call.args, true)),
            ("CodexActor", "ActorUnfrenzy", "()Z") => Some(self.actor_set_frenzy(call.args, false)),
            ("CodexActor", "IsActorRestrained", "()Z") => Some(self.actor_is_restrained(call.args)),
            ("CodexActor", "ActorRestrain", "()Z") => {
                Some(self.actor_set_restrained(call.args, true))
            }
            ("CodexActor", "ActorUnrestrain", "()Z") => {
                Some(self.actor_set_restrained(call.args, false))
            }
            ("CodexActor", "ActorStill", "()Z") => Some(self.actor_still(call.args)),
            ("CodexActor", "SendActorToPos", "([FF)Z") => Some(self.actor_send_to_pos(call.args)),
            ("CodexActor", "ActorActionActivate", "(II)Z") => Some(self.actor_use(call.args)),
            ("CodexActor", "StopActorAction", "()V") => Some(self.actor_stop_action(call.args)),
            ("CodexActor", "Feed", "(I)Z") => Some(self.actor_feed(call.args)),
            ("CodexActor", "StopFeeding", "()V") => Some(self.actor_stop_feeding(call.args)),
            ("CodexActor", "StopActorMotion", "()V") => Some(self.thing_stop_motion(call.args)),
            ("CodexActor", "PlayActorMotionSetMode", "(IZF)I") => {
                Some(self.thing_play_motion_set_mode(call.args))
            }
            ("CodexActor", "AIGetTarget", "()I") => Some(self.actor_get_target(call.args)),
            ("CodexActor", "AISetTarget", "(I)Z") => Some(self.actor_set_target(call.args)),
            ("CodexActor", "AIGetMode", "()I") => Some(self.actor_ai_get_mode(call.args)),
            ("CodexActor", "AIIsModeLocked", "()Z") => {
                Some(self.actor_ai_is_mode_locked(call.args))
            }
            ("CodexActor", "AILockMode", "()Z") => {
                Some(self.actor_ai_set_mode_locked(call.args, true))
            }
            ("CodexActor", "AIUnlockMode", "()Z") => {
                Some(self.actor_ai_set_mode_locked(call.args, false))
            }
            ("CodexActor", "AIIsFrenzied", "()Z") => Some(self.actor_ai_is_frenzied(call.args)),
            ("CodexActor", "AIIsPossessed", "()Z") => Some(self.actor_ai_is_possessed(call.args)),
            ("CodexActor", "EnableActorWeapon", "(Z)V") => {
                Some(self.actor_enable_weapon(call.args))
            }
            ("CodexActor", "EnableActorShield", "(Z)V") => {
                Some(self.actor_enable_shield(call.args))
            }
            ("CodexActor", "EnableActorArmor", "(Z)V") => Some(self.actor_enable_armor(call.args)),
            ("CodexActor", "SetActorNoItemArmor", "(Ljava/lang/String;)V") => {
                Some(self.actor_set_no_item_armor(call.args))
            }
            ("CodexActor", "AIIsAfraid", "()I") => Some(self.actor_ai_status_guid(call.args, 12)),
            ("CodexActor", "AIIsDazed", "()I") => Some(self.actor_ai_status_guid(call.args, 11)),
            ("CodexActor", "AIIsMesmerized", "()I") => {
                Some(self.actor_ai_status_guid(call.args, 10))
            }
            ("CodexActor", "AIIsPossessing", "()I") => {
                Some(self.actor_ai_status_guid(call.args, 13))
            }
            ("CodexActor", "AIIsPet", "()I") => Some(self.actor_ai_pet_master_guid(call.args)),
            ("CodexActor", "AIGetNumPets", "()I") => Some(self.actor_ai_get_num_pets(call.args)),
            ("CodexActor", "AIGetMindFlags", "()I") => {
                Some(self.actor_ai_get_mind_flags(call.args))
            }
            ("CodexActor", "CancelOverrideActorWeapon", "()Z") => {
                Some(self.actor_cancel_override_weapon(call.args))
            }
            ("CodexActor", "AddToActorInventory", "(I)Z") => {
                Some(self.actor_add_to_inventory(call.args))
            }
            ("CodexActor", "GetActorFirstInventoryItem", "()I") => {
                Some(self.actor_get_first_inventory_item(call.args))
            }
            ("CodexActor", "GetActorHeldItem", "()I") => Some(self.actor_get_held_item(call.args)),
            ("CodexActor", "DestroyActorHeldItem", "()Z") => {
                Some(self.actor_destroy_held_item(call.args))
            }
            ("CodexActor", "SetActorDisciplineLevel", "(Ljava/lang/String;I)Z") => {
                Some(self.actor_set_discipline_level(call.args))
            }
            ("CodexActor", "GetActorDisciplineLevel", "(Ljava/lang/String;)I") => {
                Some(self.actor_get_discipline_level(call.args))
            }
            ("CodexActor", "SetActorDisciplineSlot", "(Ljava/lang/String;I)Z") => {
                Some(self.actor_set_discipline_slot(call.args))
            }
            ("CodexActor", "SetActorType", "(I)I") => Some(self.actor_set_type(call.args)),
            ("CodexActor", "GetActorType", "()I") => Some(self.actor_get_type(call.args)),
            ("CodexActor", "ActorShapeShift", "(Ljava/lang/String;I)Z") => {
                Some(self.actor_shape_shift(call.args))
            }
            ("CodexActor", "ActorEndShapeShift", "()Z") => {
                Some(self.actor_end_shape_shift(call.args))
            }
            ("CodexActor", "IsActorShapeShifted", "()Z") => {
                Some(self.actor_is_shape_shifted(call.args))
            }
            ("CodexActor", "AddActorEffectByLevel", "(Ljava/lang/String;IIIIIF)I") => {
                Some(self.actor_add_effect_by_level(call.args))
            }
            ("CodexActor", "AddActorEffectByValue", "(Ljava/lang/String;IFIIIF)I") => {
                Some(self.actor_add_effect_by_value(call.args))
            }
            ("CodexActor", "FindActorEffect", "(I)I") => {
                Some(self.actor_find_effect_by_guid(call.args))
            }
            ("CodexActor", "FindActorEffect", "(Ljava/lang/String;)I") => {
                Some(self.actor_find_effect_by_name(call.args))
            }
            ("CodexActor", "FindActorEffect", "(II)I") => {
                Some(self.actor_find_effect_by_type(call.args))
            }
            ("CodexActor", "GetActorEffectLevel", "(I)I") => {
                Some(self.actor_get_effect_level_by_guid(call.args))
            }
            ("CodexActor", "GetActorEffectLevel", "(Ljava/lang/String;)I") => {
                Some(self.actor_get_effect_level_by_name(call.args))
            }
            ("CodexActor", "GetActorEffectValue", "(I)F") => {
                Some(self.actor_get_effect_value_by_guid(call.args))
            }
            ("CodexActor", "GetActorEffectValue", "(Ljava/lang/String;)F") => {
                Some(self.actor_get_effect_value_by_name(call.args))
            }
            ("CodexActor", "GetActorEffectIntParam", "(I)I") => {
                Some(self.actor_get_effect_int_param_by_guid(call.args))
            }
            ("CodexActor", "GetActorEffectIntParam", "(Ljava/lang/String;)I") => {
                Some(self.actor_get_effect_int_param_by_name(call.args))
            }
            ("CodexActor", "GetActorEffectFloatParam", "(I)F") => {
                Some(self.actor_get_effect_float_param_by_guid(call.args))
            }
            ("CodexActor", "GetActorEffectFloatParam", "(Ljava/lang/String;)F") => {
                Some(self.actor_get_effect_float_param_by_name(call.args))
            }
            ("CodexActor", "RemoveActorEffect", "(I)Z") => {
                Some(self.actor_remove_effect_by_guid(call.args))
            }
            ("CodexActor", "RemoveActorEffect", "(Ljava/lang/String;)Z") => {
                Some(self.actor_remove_effect_by_name(call.args))
            }
            ("CodexActor", "ExpandActorEffect", "(IIZ)Z") => {
                Some(self.actor_expand_effect_by_guid(call.args))
            }
            ("CodexActor", "ExpandActorEffect", "(Ljava/lang/String;IZ)Z") => {
                Some(self.actor_expand_effect_by_name(call.args))
            }
            ("CodexActor", "ComputeActorEffectsValue", "(II)F") => {
                Some(self.actor_compute_effects_value(call.args))
            }
            ("CodexActor", "OverrideActorWeapon", "(Ljava/lang/String;ZZ)Z") => {
                Some(self.actor_override_weapon(call.args))
            }
            ("CodexItem", "GetItemFlags", "()I") => Some(self.item_get_flags(call.args)),
            ("CodexItem", "SetItemFlags", "(I)I") => Some(self.item_set_flags(call.args)),
            ("CodexItem", "ClearItemFlags", "(I)I") => Some(self.item_clear_flags(call.args)),
            ("CodexItem", "GetPrevInventoryItem", "()I") => {
                Some(self.item_get_prev_inventory_item(call.args))
            }
            ("CodexItem", "GetNextInventoryItem", "()I") => {
                Some(self.item_get_next_inventory_item(call.args))
            }
            ("CodexItem", "RemoveItemFromInventory", "()I") => {
                Some(self.item_remove_from_inventory(call.args))
            }
            ("Codex", "NetIsConnected", "()Z")
            | ("Codex", "NetIsServer", "()Z")
            | ("Codex", "NetIsClient", "()Z")
            | ("Codex", "NetIsNoAutoConversations", "()Z")
            | ("Codex", "NetIsNoAutoAdvance", "()Z") => {
                Some(CodexNativeOutcome::Returned(CodexHostValue::Boolean(false)))
            }
            ("Codex", "AIGetMainFlags", "()I") => Some(CodexNativeOutcome::Returned(
                CodexHostValue::Int(self.ai_main_flags),
            )),
            ("Codex", "AISetMainFlags", "(I)I") => Some(self.set_ai_main_flags(call.args)),
            ("Codex", "AIClearMainFlags", "(I)I") => Some(self.clear_ai_main_flags(call.args)),
            ("Codex", "GetWeatherEffect", "()Ljava/lang/String;") => {
                let handle = self.intern_host_string(self.chronicle.get().weather);
                let name = CodexHostValue::Object(handle);
                Some(CodexNativeOutcome::Returned(name))
            }
            ("Codex", "SetWeatherEffect", "(Ljava/lang/String;)V") => {
                Some(self.set_weather_effect(call.args))
            }
            ("CodexSound", "StartMusic", "(Ljava/lang/String;I)Z") => {
                Some(self.start_music(call.args))
            }
            ("CodexSound", "StopMusic", "()V") => Some(self.stop_music(call.args)),
            ("CodexSound", "GetMusicName", "()Ljava/lang/String;") => {
                Some(self.track_name(|playing| &playing.music))
            }
            ("CodexSound", "GetMusicVolume", "()I") => {
                Some(self.track_volume(|playing| &playing.music))
            }
            ("CodexSound", "SetMusicVolume", "(I)V") => Some(self.set_music_volume(call.args)),
            ("CodexSound", "StartAmbient", "(Ljava/lang/String;I)Z") => {
                Some(self.start_ambient(call.args))
            }
            ("CodexSound", "StopAmbient", "()V") => Some(self.stop_ambient(call.args)),
            ("CodexSound", "GetAmbientName", "()Ljava/lang/String;") => {
                Some(self.track_name(|playing| &playing.ambient))
            }
            ("CodexSound", "GetAmbientVolume", "()I") => {
                Some(self.track_volume(|playing| &playing.ambient))
            }
            ("CodexSound", "SetAmbientVolume", "(I)V") => Some(self.set_ambient_volume(call.args)),
            _ => None,
        }
    }

    pub(crate) fn console_print(
        &mut self,
        args: &[CodexHostValue],
        localized: bool,
    ) -> CodexNativeOutcome {
        if args.len() != 4 {
            return CodexNativeOutcome::Fault;
        }
        let Some(client_guid) = int_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(flags) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(message) = nullable_handle_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(color) = int_arg(args, 3) else {
            return CodexNativeOutcome::Fault;
        };
        self.console_print_events.push(RuntimeConsolePrintEvent {
            operation: crate::ConsoleOperation::Print,
            client_guid,
            flags,
            message,
            color,
            localized,
        });
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    }

    pub(crate) fn save_string(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let Some(value) = nullable_handle_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        let byte_len = value
            .and_then(|handle| self.string_value(handle))
            .map_or(0, str::len);
        if self.save_stream.is_some() {
            let text = value
                .and_then(|h| self.string_value(h))
                .unwrap_or_default()
                .as_bytes()
                .to_vec();
            if let Some(stream) = &mut self.save_stream {
                stream.extend((text.len() as u32).to_le_bytes());
                stream.extend(text);
            }
        } else {
            self.saved_strings.push_back(value);
        }
        CodexNativeOutcome::Returned(CodexHostValue::Int(
            i32::try_from(byte_len).unwrap_or(i32::MAX),
        ))
    }

    pub(crate) fn restore_string(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if !args.is_empty() {
            return CodexNativeOutcome::Fault;
        }
        if let Some(stream) = &mut self.restore_stream {
            let Some(v) = stream.text() else {
                return CodexNativeOutcome::Fault;
            };
            return CodexNativeOutcome::Returned(CodexHostValue::Object(
                self.intern_host_string(v),
            ));
        }
        CodexNativeOutcome::Returned(optional_object_value(
            self.saved_strings.pop_front().unwrap_or(None),
        ))
    }
}
