//! Party, player and teleporter host methods.

use super::*;

impl RuntimeCodexHost {
    pub fn current_player_guid(&self) -> i32 {
        self.current_player_guid
    }

    pub(crate) fn seed_party_member(&mut self, id: i32, name: &str) {
        self.register_thing_kind(id, RuntimeThingKind::Player);
        self.set_cast_id(name, id);
        if !self.party_roster_explicit {
            self.party_player_guids = vec![self.current_player_guid];
            self.party_roster_explicit = true;
        }
        if !self.party_player_guids.contains(&id) {
            self.party_player_guids.push(id);
        }
    }

    pub(crate) fn seed_current_player_guid(&mut self, player_guid: i32) {
        if player_guid == 0 {
            return;
        }
        self.current_player_guid = player_guid;
        self.register_thing_kind(player_guid, RuntimeThingKind::Player);
    }

    pub(crate) fn seed_sequence_teleporter_endpoint(
        &mut self,
        endpoint_guid: i32,
        creator_guid: i32,
        paired_guid: i32,
        destination_location: i32,
        direction: bool,
        expire_time: i32,
        flags: i32,
    ) {
        if endpoint_guid == 0 || paired_guid == 0 {
            return;
        }
        self.teleporters_by_endpoint.insert(
            endpoint_guid,
            RuntimeTeleporterHostState {
                creator_guid,
                paired_guid,
                destination_location,
                direction,
                expire_time,
                flags,
            },
        );
    }

    pub(crate) fn seed_player_head_model_present(&mut self, player_guid: i32) {
        if player_guid != 0 {
            self.player_head_models_by_guid
                .entry(player_guid)
                .or_insert(None);
        }
    }

    /// The name the player goes by.
    pub(crate) fn player_name(&self, player_guid: i32) -> Option<&str> {
        self.string_value((*self.player_names_by_guid.get(&player_guid)?)?)
    }

    pub(crate) fn seed_player_name(&mut self, player_guid: i32, name: &str) {
        if player_guid != 0 {
            let name = self.intern_host_string(name);
            self.player_names_by_guid.insert(player_guid, Some(name));
        }
    }

    /// Gives the player the head they were saved with.
    pub(crate) fn restore_player_head_model(&mut self, player_guid: i32, model_name: &str) {
        let name = self.intern_host_string(model_name);
        self.player_set_head_model(&[
            CodexHostValue::Object(player_guid as u32),
            CodexHostValue::Object(name),
        ]);
    }

    pub(crate) fn player_set_current(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let player_guid = receiver_guid(args).unwrap_or(0);
        if player_guid != 0 {
            self.current_player_guid = player_guid;
            self.register_thing_kind(player_guid, RuntimeThingKind::Player);
        }
        self.world_commands
            .push(RuntimeWorldCommand::PlayerSetCurrent { player_guid });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(player_guid != 0))
    }

    pub(crate) fn party_player_count(&self) -> i32 {
        self.effective_party_players().len() as i32
    }

    pub(crate) fn player_get_mp_player(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let Some(_index) = int_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        CodexNativeOutcome::Returned(CodexHostValue::Int(0))
    }

    pub(crate) fn player_get_party_player(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let Some(index) = int_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        let player_guid = usize::try_from(index)
            .ok()
            .and_then(|index| self.effective_party_players().get(index).copied())
            .unwrap_or(0);
        CodexNativeOutcome::Returned(CodexHostValue::Int(player_guid))
    }

    pub(crate) fn player_get_name(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let player_guid = receiver_guid(args).unwrap_or(0);
        let name = if player_guid == 0 {
            self.intern_host_string(ERROR_PLAYER_NAME.to_owned())
        } else {
            self.player_names_by_guid
                .get(&player_guid)
                .and_then(|name| *name)
                .unwrap_or_else(|| self.intern_host_string(DEFAULT_PLAYER_NAME.to_owned()))
        };
        CodexNativeOutcome::Returned(CodexHostValue::Object(name))
    }

    pub(crate) fn player_set_name(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let player_guid = receiver_guid(args).unwrap_or(0);
        let Some(name) = nullable_handle_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        if player_guid != 0 {
            self.register_thing_kind(player_guid, RuntimeThingKind::Player);
            self.player_names_by_guid.insert(player_guid, name);
            self.world_commands
                .push(RuntimeWorldCommand::PlayerSetName { player_guid, name });
        }
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(player_guid != 0 && name.is_some()))
    }

    pub(crate) fn player_award_experience(
        &mut self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let player_guid = receiver_guid(args).unwrap_or(0);
        let Some(xp) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        if player_guid != 0 {
            self.register_thing_kind(player_guid, RuntimeThingKind::Player);
            let award = xp.wrapping_abs();
            let experience = self
                .player_experience_by_guid
                .entry(player_guid)
                .or_insert(0);
            *experience = player_experience_add(*experience, award);
            self.world_commands
                .push(RuntimeWorldCommand::PlayerAwardExperience {
                    player_guid,
                    xp: award,
                });
        }
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(player_guid != 0))
    }

    pub(crate) fn player_get_group_level(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let player_guid = receiver_guid(args).unwrap_or(0);
        let Some(group_name) = nullable_handle_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        if player_guid == 0 || group_name.is_none() {
            return CodexNativeOutcome::Returned(CodexHostValue::Int(-1));
        }
        CodexNativeOutcome::Returned(CodexHostValue::Int(
            self.player_group_levels_by_guid
                .get(&(player_guid, group_name))
                .copied()
                .unwrap_or(0),
        ))
    }

    pub(crate) fn player_set_group_level(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 3 {
            return CodexNativeOutcome::Fault;
        }
        let player_guid = receiver_guid(args).unwrap_or(0);
        let Some(group_name) = nullable_handle_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(new_level) = int_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        if player_guid == 0 || group_name.is_none() {
            return CodexNativeOutcome::Returned(CodexHostValue::Int(-1));
        }
        self.register_thing_kind(player_guid, RuntimeThingKind::Player);
        let key = (player_guid, group_name);
        let old_level = self
            .player_group_levels_by_guid
            .insert(key, new_level)
            .unwrap_or(0);
        self.world_commands
            .push(RuntimeWorldCommand::PlayerSetGroupLevel {
                player_guid,
                group_name,
                old_level,
                new_level,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Int(old_level))
    }

    pub(crate) fn player_set_head_model(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let player_guid = receiver_guid(args).unwrap_or(0);
        let Some(head_model_name) = nullable_handle_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let valid_player =
            self.thing_kinds_by_guid.get(&player_guid) == Some(&RuntimeThingKind::Player);
        let has_head_model = self.player_head_models_by_guid.contains_key(&player_guid);
        if !valid_player || !has_head_model || head_model_name.is_none() {
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
        }
        self.player_head_models_by_guid
            .insert(player_guid, head_model_name);
        self.world_commands
            .push(RuntimeWorldCommand::PlayerSetHeadModel {
                player_guid,
                head_model_name,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    }

    pub(crate) fn player_add_to_party(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let player_guid = receiver_guid(args).unwrap_or(0);
        if player_guid == 0 {
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
        }
        self.register_thing_kind(player_guid, RuntimeThingKind::Player);
        if !self.party_roster_explicit {
            self.party_player_guids = self.effective_party_players();
            self.party_roster_explicit = true;
        }
        if !self.party_player_guids.contains(&player_guid) {
            self.party_player_guids.push(player_guid);
        }
        self.world_commands
            .push(RuntimeWorldCommand::PlayerAddToParty { player_guid });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    }

    pub(crate) fn player_remove_from_party(
        &mut self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let player_guid = receiver_guid(args).unwrap_or(0);
        if player_guid == 0 {
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
        }
        if !self.party_roster_explicit {
            self.party_player_guids = self.effective_party_players();
            self.party_roster_explicit = true;
        }
        let old_len = self.party_player_guids.len();
        self.party_player_guids.retain(|&guid| guid != player_guid);
        if old_len != self.party_player_guids.len() {
            self.world_commands
                .push(RuntimeWorldCommand::PlayerRemoveFromParty { player_guid });
        }
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(
            old_len != self.party_player_guids.len(),
        ))
    }

    pub(crate) fn player_award_party_experience(
        &mut self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let Some(xp) = int_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        self.world_commands
            .push(RuntimeWorldCommand::PlayerAwardPartyExperience { xp });
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    }

    pub(crate) fn teleport_party_to_entrance(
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
            .push(RuntimeWorldCommand::TeleportPartyToEntrance {
                actor_guid,
                entrance_num,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    }

    pub(crate) fn sequence_create_teleporter(
        &mut self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        if args.len() != 5 {
            return CodexNativeOutcome::Fault;
        }
        let Some(creator_guid) = int_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(Some(in_template)) = nullable_handle_arg(args, 1) else {
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
        };
        let Some(Some(out_template)) = nullable_handle_arg(args, 2) else {
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
        };
        let Some(expire_time) = int_arg(args, 3) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(flags) = int_arg(args, 4) else {
            return CodexNativeOutcome::Fault;
        };
        if !matches!(
            self.thing_kinds_by_guid.get(&creator_guid),
            Some(RuntimeThingKind::Actor | RuntimeThingKind::Player)
        ) {
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
        }

        let Some(in_name) = self.string_value(in_template).map(str::to_owned) else {
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
        };
        let Some(out_name) = self.string_value(out_template).map(str::to_owned) else {
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
        };
        if !self
            .thing_template_defaults
            .contains_key(&in_name.to_ascii_lowercase())
            || !self
                .thing_template_defaults
                .contains_key(&out_name.to_ascii_lowercase())
        {
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
        }

        // Teleporter creation first finds the slot to replace. In single-player
        // a party Player shares replacement ownership with every other party
        // Player (party members carry actorFlags 0x20000000); non-party creators
        // match their own GUID exactly. Both endpoint cleanups run with force=0.
        // Bit 0 protects both endpoints and the slot owner itself, so a second
        // CreateTeleporter must fail instead of allocating another slot.
        let creator_shares_party_slot = self.thing_kinds_by_guid.get(&creator_guid)
            == Some(&RuntimeThingKind::Player)
            && self.party_player_guids.contains(&creator_guid);
        let existing = self
            .teleporters_by_endpoint
            .iter()
            .find_map(|(&guid, state)| {
                let same_owner = if creator_shares_party_slot {
                    self.party_player_guids.contains(&state.creator_guid)
                        && self.thing_kinds_by_guid.get(&state.creator_guid)
                            == Some(&RuntimeThingKind::Player)
                } else {
                    state.creator_guid == creator_guid
                };
                (same_owner && !state.direction).then_some((guid, *state))
            });
        if let Some((in_guid, state)) = existing {
            let out_guid = state.paired_guid;
            if state.flags & 0x3 == 0 {
                self.world_commands.push(RuntimeWorldCommand::ThingRemove {
                    thing_guid: in_guid,
                });
            }
            if state.flags & 0x5 == 0 {
                self.world_commands.push(RuntimeWorldCommand::ThingRemove {
                    thing_guid: out_guid,
                });
            }
            if state.flags & 0x1 != 0 {
                return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
            }
            self.world_commands
                .push(RuntimeWorldCommand::SequenceClearTeleporter {
                    endpoint_guid: in_guid,
                    paired_guid: out_guid,
                });
            self.teleporters_by_endpoint.remove(&in_guid);
            self.teleporters_by_endpoint.remove(&out_guid);
        }
        if self.teleporters_by_endpoint.len() / 2 >= 16 {
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
        }

        let (in_location, portal_entrance) = self.chronicle.get().portal.unwrap_or_default();
        let out_location = self.current_location;
        let Some(in_guid) = self.spawn_unowned_thing_from_template(&in_name) else {
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
        };
        let Some(out_guid) = self.spawn_unowned_thing_from_template(&out_name) else {
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
        };
        self.teleporters_by_endpoint.insert(
            in_guid,
            RuntimeTeleporterHostState {
                creator_guid,
                paired_guid: out_guid,
                destination_location: out_location,
                direction: false,
                expire_time,
                flags,
            },
        );
        self.teleporters_by_endpoint.insert(
            out_guid,
            RuntimeTeleporterHostState {
                creator_guid,
                paired_guid: in_guid,
                destination_location: in_location,
                direction: true,
                expire_time,
                flags,
            },
        );
        self.world_commands
            .push(RuntimeWorldCommand::SequenceCreateTeleporter {
                creator_guid,
                in_guid,
                out_guid,
                in_location,
                out_location,
                portal_entrance,
                expire_time,
                flags,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    }

    pub(crate) fn sequence_activate_teleporter(
        &mut self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let Some(teleporter_guid) = int_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(player_guid) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        if self.thing_kinds_by_guid.get(&player_guid) != Some(&RuntimeThingKind::Player) {
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
        }
        let Some(mut teleporter) = self.teleporters_by_endpoint.get(&teleporter_guid).copied()
        else {
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
        };
        // Teleporter activation: using the town/in endpoint (direction=false)
        // enters the return phase. Bit 0x100 is set before cleaning endpoint A;
        // low bits 0/1 can preserve that Thing.
        if !teleporter.direction {
            teleporter.flags |= 0x100;
            if let Some(state) = self.teleporters_by_endpoint.get_mut(&teleporter_guid) {
                state.flags = teleporter.flags;
            }
            if let Some(state) = self
                .teleporters_by_endpoint
                .get_mut(&teleporter.paired_guid)
            {
                state.flags = teleporter.flags;
            }
            if teleporter.flags & 0x3 == 0 {
                self.world_commands.push(RuntimeWorldCommand::ThingRemove {
                    thing_guid: teleporter_guid,
                });
            }
        }
        self.world_commands
            .push(RuntimeWorldCommand::SequenceActivateTeleporter {
                teleporter_guid,
                paired_guid: teleporter.paired_guid,
                destination_location: teleporter.destination_location,
                direction: teleporter.direction,
                player_guid,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    }

    pub(crate) fn finish_sequence_teleporter_arrival(
        &mut self,
        teleporter_guid: i32,
        direction: bool,
    ) -> bool {
        if direction {
            return false;
        }
        let Some(teleporter) = self.teleporters_by_endpoint.get(&teleporter_guid).copied() else {
            return false;
        };
        if teleporter.flags & 0x100 == 0 {
            return false;
        }
        // Entrance -2 path: after returning to the dungeon, endpoint B is cleaned
        // unless bits 0/2 protect it. Bit 0 also keeps the teleporter slot itself
        // alive.
        if teleporter.flags & 0x5 == 0 {
            self.world_commands.push(RuntimeWorldCommand::ThingRemove {
                thing_guid: teleporter_guid,
            });
        }
        if teleporter.flags & 0x1 == 0 {
            self.world_commands
                .push(RuntimeWorldCommand::SequenceClearTeleporter {
                    endpoint_guid: teleporter_guid,
                    paired_guid: teleporter.paired_guid,
                });
            self.teleporters_by_endpoint.remove(&teleporter_guid);
            self.teleporters_by_endpoint.remove(&teleporter.paired_guid);
        }
        true
    }
}
