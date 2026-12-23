//! Inventory, equipment, belt and held items.

use super::*;
use anyhow::Context;

/// The cells an item's icon covers, the same the item takes in an inventory grid (an unknown
/// size covers one cell).
pub(crate) fn inventory_icon_grid_size(code: Option<u32>) -> (u32, u32) {
    code.and_then(crate::codex::host::item_icon_grid_dimensions)
        .unwrap_or((1, 1))
}

const ITEM_FOLEY_DROP: u32 = 0x12;
pub(crate) const ITEM_FOLEY_WEAR: u32 = 0x14;
pub(crate) const ITEM_FOLEY_REMOVE: u32 = 0x15;
const ITEM_FOLEY_USE: u32 = 0x16;

/// The sound of an item in the hands of an actor.
pub(crate) fn item_foley(actor_guid: i32, item_guid: i32, mode: u32) -> ScriptSequenceEvent {
    ScriptSequenceEvent::ItemFoley {
        item_guid,
        actor_guid,
        mode,
    }
}

impl GameRuntime {
    pub fn current_player_gold(&self) -> i32 {
        self.actor_gold(self.current_player_guid())
    }

    /// The money an actor has. Its scripts' hosts hold it.
    pub fn actor_gold(&self, actor_guid: i32) -> i32 {
        self.sessions
            .iter()
            .map(|session| session.session.script_runtime.host().actor_gold(actor_guid))
            .find(|gold| *gold != 0)
            .unwrap_or(0)
    }

    pub(crate) fn set_current_player_gold(&mut self, gold: i32) -> anyhow::Result<()> {
        let player = self.current_player_guid();
        let actor = self.world_state.actors.get_mut(&player);
        actor.context("No actor")?.gold = gold;
        for session in &mut self.sessions {
            let host = session.session.script_runtime.host_mut();
            host.seed_actor_gold(player, gold);
        }
        Ok(())
    }

    /// Puts a bag with `amount` of money in front of the current player.
    pub(crate) fn drop_gold_bag(&mut self, amount: i32) -> anyhow::Result<(i32, ScriptEffects)> {
        let player = self.current_player_guid();
        let place = self
            .thing_position(player)
            .context("Missing player position")?;
        let report = self.spawn_unowned_nex_thing(player, "GoldBag", place, [0.; 3]);
        let bag = report.projectile_guid.context("Cannot spawn GoldBag")?;
        let thing = self.world_state.things.get_mut(&bag);
        thing.context("Missing GoldBag")?.item_charges = amount;
        for session in &mut self.sessions {
            let host = session.session.script_runtime.host_mut();
            host.seed_item_charges(bag, amount);
        }
        self.lay_in_front_of(bag, player);
        let effects = ScriptEffects {
            render_updates: report.render_updates,
            new_world_commands: report.new_world_commands,
            ..ScriptEffects::default()
        };
        Ok((bag, effects))
    }

    /// The current player throws away `amount` of their money in a bag. `None` when they have
    /// less or it is nothing.
    pub fn drop_current_player_gold(
        &mut self,
        amount: i32,
    ) -> anyhow::Result<Option<ScriptEffects>> {
        let gold = self.current_player_gold();
        if amount <= 0 || amount > gold {
            return Ok(None);
        }
        let (_, effects) = self.drop_gold_bag(amount)?;
        self.set_current_player_gold(gold - amount)?;
        Ok(Some(effects))
    }

    /// The items an actor carries, in the order they were put in, each where it lies, and the
    /// one in hand, on the cursor, last.
    pub fn carried_items(&self, actor_guid: i32) -> Vec<CarriedItem> {
        let Some(actor) = self.world_state.actor(actor_guid) else {
            return Vec::new();
        };
        let placement = |item_guid: i32| {
            self.sessions.iter().find_map(|session| {
                session
                    .session
                    .script_runtime
                    .host()
                    .item_inventory_placement(item_guid)
            })
        };
        let carried = |item_guid: i32, held: bool| {
            let thing = self.world_state.thing(item_guid)?;
            let placement = (!held).then(|| placement(item_guid)).flatten();
            Some(CarriedItem {
                guid: u32::try_from(item_guid).ok()?,
                template_name: self.thing_template_name(item_guid)?,
                flags: self
                    .world_state
                    .item_flags
                    .get(&item_guid)
                    .map_or(0, |&flags| flags as u32),
                charges: thing.item_charges,
                slot_code: placement.map_or(0x400, |placement| placement.slot_code),
                grid_cell: placement
                    .and_then(|placement| Some([placement.grid_x?, placement.grid_y?])),
            })
        };
        actor
            .inventory
            .iter()
            .rev()
            .filter_map(|&item_guid| carried(item_guid, false))
            .chain(
                actor
                    .held_item_guid
                    .and_then(|item_guid| carried(item_guid, true)),
            )
            .collect()
    }

    pub fn current_player_inventory_items(&self) -> Vec<InventoryItemView> {
        let player_guid = self.current_player_guid();
        let Some(actor) = self.world_state.actor(player_guid) else {
            return Vec::new();
        };
        actor
            .inventory
            .iter()
            .filter_map(|&item_guid| {
                let (metadata, placement) = self.sessions.iter().find_map(|session| {
                    let host = session.session.script_runtime.host();
                    Some((
                        host.thing_template_metadata(item_guid)?,
                        host.item_inventory_placement(item_guid)?,
                    ))
                })?;
                let icon = metadata.item_icon_name()?.to_owned();
                let (grid_width, grid_height) =
                    inventory_icon_grid_size(metadata.item_icon_size_code);
                Some(InventoryItemView {
                    item_guid,
                    icon,
                    slot_code: placement.slot_code,
                    grid_x: placement.grid_x.unwrap_or(0),
                    grid_y: placement.grid_y.unwrap_or(0),
                    grid_width,
                    grid_height,
                })
            })
            .collect()
    }

    pub fn use_current_player_belt_slot(&mut self, slot: u32) -> ScriptEffects {
        if slot >= 5 {
            return ScriptEffects::default();
        }
        let player_guid = self.current_player_guid();
        let Some(item_guid) = self
            .current_player_inventory_items()
            .into_iter()
            .find(|item| item.slot_code == 0x200 && item.grid_x == slot && item.grid_y == 0)
            .map(|item| item.item_guid)
        else {
            return ScriptEffects::default();
        };
        let source_session = self.sessions.iter().position(|session| {
            session
                .session
                .script_runtime
                .host()
                .item_inventory_placement(item_guid)
                .is_some_and(|placement| {
                    placement.slot_code == 0x200
                        && placement.grid_x == Some(slot)
                        && placement.grid_y == Some(0)
                })
        });
        let Some(source_session) = source_session else {
            return ScriptEffects::default();
        };
        let template_name = self.sessions[source_session]
            .session
            .script_runtime
            .host()
            .thing_template_name(item_guid)
            .map(str::to_owned);

        let (used, mut effects) = self.use_item_with_result(item_guid, player_guid);
        if !used {
            return effects;
        }
        let Some(template_name) = template_name else {
            return effects;
        };

        // A new game starts with gameplay flags 0x34, which includes the quick-use
        // auto-refill bit 0x20. The options UI that can toggle it is not implemented yet.
        let refill = self
            .sessions
            .iter()
            .enumerate()
            .find_map(|(session_index, session)| {
                session
                    .session
                    .script_runtime
                    .host()
                    .first_inventory_item_with_template_in_grid(player_guid, &template_name, 0x400)
                    .map(|item_guid| (session_index, item_guid))
            });
        let Some((refill_session, refill_guid)) = refill else {
            return effects;
        };
        let moved = self.sessions[refill_session]
            .session
            .script_runtime
            .host_mut()
            .move_inventory_item_to_grid_cell(player_guid, refill_guid, 0x200, slot, 0);
        if !moved {
            return effects;
        }
        let placement = self.sessions[refill_session]
            .session
            .script_runtime
            .host()
            .item_inventory_placement(refill_guid)
            .expect("successful belt refill keeps placement");
        if let Some(thing) = self.world_state.things.get_mut(&refill_guid) {
            thing.item_inventory_slot_code = placement.slot_code;
        }
        for (session_index, session) in self.sessions.iter_mut().enumerate() {
            if session_index != refill_session {
                session
                    .session
                    .script_runtime
                    .host_mut()
                    .seed_actor_inventory_item_placement(player_guid, refill_guid, placement);
            }
        }
        effects
            .sequence_events
            .push(item_foley(player_guid, refill_guid, ITEM_FOLEY_WEAR));
        effects
    }

    pub fn current_player_held_inventory_item(&self, cursor: [i32; 2]) -> Option<HeldItemView> {
        let player_guid = self.current_player_guid();
        let item_guid = self.world_state.actor(player_guid)?.held_item_guid?;
        let metadata = self.sessions.iter().find_map(|session| {
            session
                .session
                .script_runtime
                .host()
                .thing_template_metadata(item_guid)
        })?;
        let icon = metadata.item_icon_name()?.to_owned();
        let (grid_width, grid_height) = inventory_icon_grid_size(metadata.item_icon_size_code);
        Some(HeldItemView {
            item_guid,
            icon,
            grid_width,
            grid_height,
            cursor,
        })
    }

    pub fn begin_current_player_inventory_drag(&mut self, item_guid: i32) -> (bool, ScriptEffects) {
        let player_guid = self.current_player_guid();
        let Some(actor) = self.world_state.actor(player_guid) else {
            return (false, ScriptEffects::default());
        };
        if actor.held_item_guid.is_some() || !actor.inventory.contains(&item_guid) {
            return (false, ScriptEffects::default());
        }
        if !self.sessions.iter().any(|session| {
            session
                .session
                .script_runtime
                .host()
                .item_inventory_placement(item_guid)
                .is_some()
        }) {
            return (false, ScriptEffects::default());
        }

        let mut effects = ScriptEffects::default();
        if self.item_is_worn(item_guid) {
            effects = self.set_item_worn_state(item_guid, player_guid, false);
            if self.item_is_worn(item_guid) {
                return (false, effects);
            }
        }

        let command = crate::RuntimeWorldCommand::ActorRemoveFromInventory {
            actor_guid: player_guid,
            item_guid,
        };
        self.world_state.apply_command(&command);
        self.seed_remove_inventory_item(item_guid);
        effects.new_world_commands += 1;
        effects
            .sequence_events
            .push(item_foley(player_guid, item_guid, ITEM_FOLEY_REMOVE));
        self.hold_item_from_inventory(player_guid, item_guid, &mut effects);
        let held = self
            .world_state
            .actor(player_guid)
            .is_some_and(|actor| actor.held_item_guid == Some(item_guid));
        (held, effects)
    }

    pub fn place_current_player_held_inventory_item(
        &mut self,
        slot_code: u32,
        grid_x: u32,
        grid_y: u32,
    ) -> ScriptEffects {
        let player_guid = self.current_player_guid();
        let Some(item_guid) = self
            .world_state
            .actor(player_guid)
            .and_then(|actor| actor.held_item_guid)
        else {
            return ScriptEffects::default();
        };
        let target_worn = slot_code & 0x1ff != 0;
        // A worn slot holds one item, whichever of its cells the item is let go over.
        let (grid_x, grid_y) = if target_worn {
            (0, 0)
        } else {
            (grid_x, grid_y)
        };
        let source_session = self.sessions.iter().position(|session| {
            session
                .session
                .script_runtime
                .host()
                .actor_held_inventory_item(player_guid)
                == item_guid
        });
        let Some(source_session) = source_session else {
            return ScriptEffects::default();
        };
        let Some((overlap_count, displaced_item)) = self.sessions[source_session]
            .session
            .script_runtime
            .host()
            .inventory_item_overlap_summary_at_grid_cell(
                player_guid,
                item_guid,
                slot_code,
                grid_x,
                grid_y,
            )
        else {
            return ScriptEffects::default();
        };
        if overlap_count > 1 {
            return ScriptEffects::default();
        }
        let displaced_placement = displaced_item.and_then(|displaced_item| {
            self.sessions[source_session]
                .session
                .script_runtime
                .host()
                .item_inventory_placement(displaced_item)
        });
        if displaced_item.is_some() && displaced_placement.is_none() {
            return ScriptEffects::default();
        }
        let displaced_was_worn = displaced_item.is_some_and(|item| self.item_is_worn(item));
        let mut effects = ScriptEffects::default();

        if let Some(displaced_item) = displaced_item {
            if displaced_was_worn {
                let displaced_effects =
                    self.set_item_worn_state(displaced_item, player_guid, false);
                effects.new_world_commands += displaced_effects.new_world_commands;
                effects
                    .render_updates
                    .extend(displaced_effects.render_updates);
                effects
                    .sequence_events
                    .extend(displaced_effects.sequence_events);
                if self.item_is_worn(displaced_item) {
                    if target_worn {
                        let rollback = self.set_item_worn_state(item_guid, player_guid, false);
                        effects.new_world_commands += rollback.new_world_commands;
                        effects.render_updates.extend(rollback.render_updates);
                        effects.sequence_events.extend(rollback.sequence_events);
                    }
                    return effects;
                }
            }
            let command = crate::RuntimeWorldCommand::ActorRemoveFromInventory {
                actor_guid: player_guid,
                item_guid: displaced_item,
            };
            self.world_state.apply_command(&command);
            self.seed_remove_inventory_item(displaced_item);
            effects.new_world_commands += 1;
        }

        if target_worn {
            let wear_effects = self.set_item_worn_state(item_guid, player_guid, true);
            effects.new_world_commands += wear_effects.new_world_commands;
            effects.render_updates.extend(wear_effects.render_updates);
            effects.sequence_events.extend(wear_effects.sequence_events);
            if !self.item_is_worn(item_guid) {
                self.actor_moments
                    .push((player_guid, ActorMoment::CannotWear));
                if let (Some(displaced_item), Some(displaced_placement)) =
                    (displaced_item, displaced_placement)
                {
                    let restore = self.restore_displaced_inventory_item(
                        source_session,
                        player_guid,
                        displaced_item,
                        displaced_placement,
                        displaced_was_worn,
                    );
                    effects.new_world_commands += restore.new_world_commands;
                    effects.render_updates.extend(restore.render_updates);
                    effects.sequence_events.extend(restore.sequence_events);
                }
                return effects;
            }
        }

        let placed = self.sessions[source_session]
            .session
            .script_runtime
            .host_mut()
            .place_held_inventory_item_to_grid_cell(
                player_guid,
                item_guid,
                slot_code,
                grid_x,
                grid_y,
            );
        if !placed {
            if target_worn {
                let rollback = self.set_item_worn_state(item_guid, player_guid, false);
                effects.new_world_commands += rollback.new_world_commands;
                effects.render_updates.extend(rollback.render_updates);
                effects.sequence_events.extend(rollback.sequence_events);
            }
            if let (Some(displaced_item), Some(displaced_placement)) =
                (displaced_item, displaced_placement)
            {
                let restore = self.restore_displaced_inventory_item(
                    source_session,
                    player_guid,
                    displaced_item,
                    displaced_placement,
                    displaced_was_worn,
                );
                effects.new_world_commands += restore.new_world_commands;
                effects.render_updates.extend(restore.render_updates);
                effects.sequence_events.extend(restore.sequence_events);
            }
            return effects;
        }
        let placement = self.sessions[source_session]
            .session
            .script_runtime
            .host()
            .item_inventory_placement(item_guid)
            .expect("successful held inventory placement keeps placement");
        let command = crate::RuntimeWorldCommand::ActorAddToInventory {
            actor_guid: player_guid,
            item_guid,
        };
        self.world_state.apply_command(&command);
        if let Some(thing) = self.world_state.things.get_mut(&item_guid) {
            thing.item_inventory_slot_code = placement.slot_code;
        }
        for (session_index, session) in self.sessions.iter_mut().enumerate() {
            if session_index != source_session {
                session
                    .session
                    .script_runtime
                    .host_mut()
                    .seed_actor_inventory_item_placement(player_guid, item_guid, placement);
            }
        }
        effects.new_world_commands += 1;
        // Twice at once, which makes it louder.
        for _ in 0..2 {
            effects
                .sequence_events
                .push(item_foley(player_guid, item_guid, ITEM_FOLEY_WEAR));
        }

        if let Some(displaced_item) = displaced_item {
            self.hold_item_from_inventory(player_guid, displaced_item, &mut effects);
        }
        effects
    }

    /// Puts the held item down at `requested_position`, at most 50 units from
    /// `player_position`. The caller passes where the player stands: the runtime does not
    /// follow the player's own walking.
    pub fn drop_current_player_held_inventory_item(
        &mut self,
        requested_position: [f32; 3],
        player_position: [f32; 3],
        collision: &crate::WorldCollisionMesh,
    ) -> ScriptEffects {
        let player_guid = self.current_player_guid();
        let Some(item_guid) = self
            .world_state
            .actor(player_guid)
            .and_then(|actor| actor.held_item_guid)
        else {
            return ScriptEffects::default();
        };
        let actor_position = player_position;
        let delta =
            glam::Vec3::from_array(requested_position) - glam::Vec3::from_array(actor_position);
        let distance = delta.length();
        if !distance.is_finite() {
            return ScriptEffects::default();
        }
        let candidate = if distance > 50.0 {
            let direction = delta / distance;
            let clamped = glam::Vec3::from_array(actor_position) + direction * 50.0;
            clamped.to_array()
        } else {
            requested_position
        };
        let Some(floor) = self.ground_surface_below(item_guid, candidate, collision) else {
            return ScriptEffects::default();
        };
        let drop_position = [candidate[0], candidate[1], floor.z];
        if self
            .world_state
            .thing(item_guid)
            .is_some_and(|thing| thing.flags & crate::runtime_world::THING_FLAG_PLACED == 0)
        {
            let place = super::save::origins::thing_matrix(drop_position, [0.0; 3]);
            self.first_places.insert(item_guid, place);
        }
        let old_render_flags = self
            .world_state
            .thing(item_guid)
            .map(|thing| thing.render_flags)
            .unwrap_or(0);
        let new_render_flags = old_render_flags & !THING_RENDERFLAG_DONTRENDER;

        let commands = [
            crate::RuntimeWorldCommand::ActorHoldItem {
                actor_guid: player_guid,
                item_guid: 0,
            },
            crate::RuntimeWorldCommand::ThingReturnToWorld {
                thing_guid: item_guid,
            },
            crate::RuntimeWorldCommand::ThingSetPosition {
                thing_guid: item_guid,
                position_array: None,
                position_bits: Some([
                    drop_position[0].to_bits(),
                    drop_position[1].to_bits(),
                    drop_position[2].to_bits(),
                ]),
            },
            crate::RuntimeWorldCommand::ThingSetOrientation {
                thing_guid: item_guid,
                orientation_array: None,
                orientation_bits: Some([0.0f32.to_bits(); 3]),
            },
            crate::RuntimeWorldCommand::ThingClearRenderFlags {
                thing_guid: item_guid,
                old_flags: old_render_flags,
                new_flags: new_render_flags,
                changed_flags: THING_RENDERFLAG_DONTRENDER,
            },
        ];
        for command in &commands {
            self.world_state.apply_command(command);
        }
        self.seed_actor_held_item(player_guid, 0);
        self.seed_thing_position(item_guid, drop_position);
        self.seed_thing_orientation(item_guid, [0.0; 3]);
        self.seed_thing_render_flags(item_guid, new_render_flags);

        let mut effects = ScriptEffects {
            new_world_commands: commands.len(),
            sequence_events: vec![ScriptSequenceEvent::ThingFoley {
                thing_guid: item_guid,
                mode: ITEM_FOLEY_DROP,
            }],
            ..ScriptEffects::default()
        };
        if let Some((session_index, thing_handle, thing_index, _)) =
            self.thing_render_position(item_guid)
        {
            effects.render_updates.push(ScriptRenderUpdate::SetHidden {
                thing_index,
                thing_handle,
                hidden: false,
            });
            if let Some(update) =
                self.set_position_render_update(session_index, item_guid, drop_position)
            {
                effects.render_updates.push(update);
            }
            if let Some(update) =
                self.set_orientation_render_update(session_index, item_guid, [0.0; 3])
            {
                effects.render_updates.push(update);
            }
        } else {
            // An item that never lay in the scene (a starting item, one a script made) has no
            // model yet: it gets one from its template, as a thing a script spawns does.
            if let Some((source_session_index, template_name)) = self
                .sessions
                .iter()
                .enumerate()
                .find_map(|(index, session)| {
                    session
                        .session
                        .script_runtime
                        .host()
                        .thing_template_name_handle(item_guid)
                        .map(|handle| (index, handle))
                })
            {
                effects
                    .render_updates
                    .push(ScriptRenderUpdate::DynamicModelSpawn {
                        source_session_index,
                        thing_guid: item_guid,
                        template_name,
                    });
            }
            effects
                .render_updates
                .push(ScriptRenderUpdate::DynamicModelSetHidden {
                    thing_guid: item_guid,
                    hidden: false,
                });
            effects
                .render_updates
                .push(ScriptRenderUpdate::DynamicModelSetPosition {
                    thing_guid: item_guid,
                    to: drop_position,
                });
            effects
                .render_updates
                .push(ScriptRenderUpdate::DynamicModelSetOrientation {
                    thing_guid: item_guid,
                    to: [0.0; 3],
                });
        }

        let Some(item_handle) = u32::try_from(item_guid).ok() else {
            return effects;
        };
        let owner_session_index = self.script_owner_session_index_for_thing(item_guid);
        let session_indices =
            script_dispatch_session_indices(owner_session_index, self.sessions.len());
        for session_index in session_indices {
            let invocations = {
                let session = &mut self.sessions[session_index];
                session.session.dropped(item_handle, drop_position)
            };
            if invocations.is_empty() {
                continue;
            }
            effects
                .sequence_events
                .extend(self.sequence_events_for_recent_world_commands(session_index, &[]));
            effects
                .sequence_events
                .extend(self.auto_complete_recent_conversations_for_session(session_index));
            self.collect_new_world_command_effects(session_index, &mut effects, 0);
        }
        effects
    }

    pub(crate) fn restore_displaced_inventory_item(
        &mut self,
        source_session: usize,
        player_guid: i32,
        item_guid: i32,
        placement: crate::RuntimeInventoryPlacement,
        was_worn: bool,
    ) -> ScriptEffects {
        let mut effects = ScriptEffects::default();
        self.sessions[source_session]
            .session
            .script_runtime
            .host_mut()
            .seed_actor_inventory_item_placement(player_guid, item_guid, placement);
        if let Some(thing) = self.world_state.things.get_mut(&item_guid) {
            thing.item_inventory_slot_code = placement.slot_code;
        }
        let command = crate::RuntimeWorldCommand::ActorAddToInventory {
            actor_guid: player_guid,
            item_guid,
        };
        self.world_state.apply_command(&command);
        for (session_index, session) in self.sessions.iter_mut().enumerate() {
            if session_index != source_session {
                session
                    .session
                    .script_runtime
                    .host_mut()
                    .seed_actor_inventory_item_placement(player_guid, item_guid, placement);
            }
        }
        effects.new_world_commands += 1;
        if was_worn {
            let restore_wear = self.set_item_worn_state(item_guid, player_guid, true);
            effects.new_world_commands += restore_wear.new_world_commands;
            effects.render_updates.extend(restore_wear.render_updates);
            effects.sequence_events.extend(restore_wear.sequence_events);
        }
        effects
    }

    /// Puts a weapon the actor carries in its hand, and the one it had there away. Tells whether
    /// it did: there may be no room, or something against it.
    pub fn change_actor_weapon(
        &mut self,
        actor_guid: i32,
        weapon_guid: i32,
        effects: &mut ScriptEffects,
    ) -> bool {
        const HAND_SLOT: u32 = 8;

        if !self.item_equipment_compatible(actor_guid, weapon_guid) {
            return false;
        }
        let placed = self
            .sessions
            .iter()
            .enumerate()
            .find_map(|(index, session)| {
                let host = session.session.script_runtime.host();
                Some((index, host.item_inventory_placement(weapon_guid)?))
            });
        let Some((session, place)) = placed else {
            return false;
        };
        let old_guid = self
            .world_state
            .actor(actor_guid)
            .and_then(|actor| actor.current_weapon_guid)
            .filter(|&guid| guid != weapon_guid && self.item_is_worn(guid));
        self.take_from_inventory(actor_guid, weapon_guid, effects);
        if let Some(old_guid) = old_guid
            && !self.put_worn_item_away(session, actor_guid, old_guid, effects)
        {
            let restored = self.restore_displaced_inventory_item(
                session,
                actor_guid,
                weapon_guid,
                place,
                false,
            );
            Self::merge_script_effects(effects, restored);
            return false;
        }
        let hand = crate::RuntimeInventoryPlacement {
            slot_code: HAND_SLOT,
            grid_x: Some(0),
            grid_y: Some(0),
        };
        let worn =
            self.restore_displaced_inventory_item(session, actor_guid, weapon_guid, hand, true);
        Self::merge_script_effects(effects, worn);
        if self.item_is_worn(weapon_guid) {
            return true;
        }
        // Something is against it: all goes back to where it was.
        self.take_from_inventory(actor_guid, weapon_guid, effects);
        if let Some(old_guid) = old_guid {
            self.take_from_inventory(actor_guid, old_guid, effects);
            let restored =
                self.restore_displaced_inventory_item(session, actor_guid, old_guid, hand, true);
            Self::merge_script_effects(effects, restored);
        }
        let restored =
            self.restore_displaced_inventory_item(session, actor_guid, weapon_guid, place, false);
        Self::merge_script_effects(effects, restored);
        false
    }

    fn take_from_inventory(
        &mut self,
        actor_guid: i32,
        item_guid: i32,
        effects: &mut ScriptEffects,
    ) {
        self.world_state
            .apply_command(&crate::RuntimeWorldCommand::ActorRemoveFromInventory {
                actor_guid,
                item_guid,
            });
        self.seed_remove_inventory_item(item_guid);
        effects.new_world_commands += 1;
    }

    /// Takes off what an actor wears and finds it room among the things the actor carries.
    fn put_worn_item_away(
        &mut self,
        session: usize,
        actor_guid: i32,
        item_guid: i32,
        effects: &mut ScriptEffects,
    ) -> bool {
        let host = self.sessions[session].session.script_runtime.host();
        let Some(place) = host.item_inventory_placement(item_guid) else {
            return false;
        };
        let off = self.set_item_worn_state(item_guid, actor_guid, false);
        Self::merge_script_effects(effects, off);
        if self.item_is_worn(item_guid) {
            return false;
        }
        self.take_from_inventory(actor_guid, item_guid, effects);
        let host = self.sessions[session].session.script_runtime.host_mut();
        let (place, worn) =
            match host.accept_detached_item_for_nonlocal_actor(actor_guid, item_guid) {
                Some(crate::RuntimeItemAcceptance::Inventory(place)) => (place, false),
                Some(crate::RuntimeItemAcceptance::Held) => {
                    self.hold_item_from_inventory(actor_guid, item_guid, effects);
                    return true;
                }
                None => (place, true),
            };
        let kept =
            self.restore_displaced_inventory_item(session, actor_guid, item_guid, place, worn);
        Self::merge_script_effects(effects, kept);
        !worn
    }

    pub fn actor_equipped_weapon_template_name(&self, actor_guid: i32) -> Option<String> {
        if let Some(template_name) = self.actor_shape_shift_weapon_templates.get(&actor_guid) {
            return template_name.clone();
        }
        let actor = self.world_state.actor(actor_guid)?;
        if let Some(template_name) = actor
            .override_weapon
            .and_then(|override_weapon| override_weapon.weapon_template)
            .and_then(|handle| self.resolve_optional_string_handle(Some(handle)))
        {
            return Some(template_name);
        }
        let weapon_guid = actor.current_weapon_guid?;
        let thing = self.world_state.thing(weapon_guid)?;
        if !runtime_thing_is_weapon_item(thing)
            || self
                .world_state
                .item_flags
                .get(&weapon_guid)
                .copied()
                .unwrap_or(0)
                & ITEM_FLAG_BEINGWORN
                == 0
        {
            return None;
        }
        thing
            .template_name
            .and_then(|handle| self.resolve_optional_string_handle(Some(handle)))
    }

    pub fn actor_equipped_secondary_armor_template_name(&self, actor_guid: i32) -> Option<String> {
        let actor = self.world_state.actor(actor_guid)?;
        let armor_guid = actor.secondary_armor_guid?;
        let thing = self.world_state.thing(armor_guid)?;
        if thing.kind != crate::RuntimeThingKind::Armor
            || thing.item_category != 3
            || self
                .world_state
                .item_flags
                .get(&armor_guid)
                .copied()
                .unwrap_or(0)
                & ITEM_FLAG_BEINGWORN
                == 0
        {
            return None;
        }
        thing
            .template_name
            .and_then(|handle| self.resolve_optional_string_handle(Some(handle)))
    }

    pub fn item_use_effect_stat_requirements_satisfied(
        &self,
        actor_guid: i32,
        item_guid: i32,
    ) -> Option<bool> {
        if self.console_switches.contains("noitemstatchecks")
            && actor_guid == self.current_player_guid()
        {
            return Some(true);
        }
        self.sessions.iter().find_map(|session| {
            session
                .session
                .script_runtime
                .host()
                .actor_item_use_effect_stat_requirements_satisfied(actor_guid, item_guid)
        })
    }

    pub fn consume_discipline_carrier(&mut self, actor_guid: i32, item_guid: i32) -> bool {
        if actor_guid == 0
            || item_guid == 0
            || self
                .world_state
                .actor(actor_guid)
                .and_then(|actor| actor.held_item_guid)
                != Some(item_guid)
            || self
                .world_state
                .thing(item_guid)
                .is_none_or(|item| item.item_category != ITEM_CATEGORY_DISCIPLINE_CARRIER)
        {
            return false;
        }
        self.world_state
            .apply_command(&crate::RuntimeWorldCommand::ActorRemoveFromInventory {
                actor_guid,
                item_guid,
            });
        self.world_state
            .apply_command(&crate::RuntimeWorldCommand::ThingRemove {
                thing_guid: item_guid,
            });
        for session in &mut self.sessions {
            session
                .session
                .script_runtime
                .host_mut()
                .seed_remove_inventory_item(item_guid);
        }
        self.mark_thing_removed(item_guid);
        true
    }

    pub(crate) fn item_requirements_satisfied(
        &self,
        actor_guid: i32,
        item_guid: i32,
    ) -> Option<bool> {
        if self.console_switches.contains("noitemstatchecks")
            && actor_guid == self.current_player_guid()
        {
            return Some(true);
        }
        self.sessions.iter().find_map(|session| {
            session
                .session
                .script_runtime
                .host()
                .actor_item_requirements_satisfied(actor_guid, item_guid)
        })
    }

    pub fn item_rollover_refresh_generation(&self, item_guid: i32) -> u64 {
        self.item_rollover_refresh_generation
            .get(&item_guid)
            .copied()
            .unwrap_or(0)
    }

    pub fn rollover_item_script_usable(&self, actor_guid: i32, item_guid: i32) -> bool {
        let Some(item_handle) = u32::try_from(item_guid).ok() else {
            return true;
        };
        let Some(actor_handle) = u32::try_from(actor_guid).ok() else {
            return true;
        };
        for session in &self.sessions {
            // The scripts answer in a copy of their world, which takes long to make, and most
            // things have no script to ask.
            if !session.session.asks_about_use(item_handle, actor_handle) {
                continue;
            }
            let mut snapshot = session.session.detached_clone();
            let item_invocations = snapshot.can_use(item_handle, actor_guid);
            if !script_callback_invocations_accepted(&item_invocations) {
                return false;
            }
            let actor_invocations = snapshot.actor_can_use(actor_handle, item_guid);
            if !script_callback_invocations_accepted(&actor_invocations) {
                return false;
            }
        }
        true
    }

    pub(crate) fn item_targets(&self, reference_position: [f32; 3]) -> Vec<ItemTarget> {
        let inventory_items = self
            .world_state
            .actors
            .values()
            .flat_map(|actor| actor.inventory.iter().copied())
            .collect::<BTreeSet<_>>();
        let mut targets = self
            .world_state
            .things
            .values()
            .filter(|thing| {
                matches!(
                    thing.kind,
                    crate::RuntimeThingKind::Item
                        | crate::RuntimeThingKind::Weapon
                        | crate::RuntimeThingKind::Armor
                )
            })
            .filter(|thing| {
                thing.in_world
                    && !thing.removed
                    && thing.render_flags & THING_RENDERFLAG_DONTRENDER == 0
            })
            .filter(|thing| !inventory_items.contains(&thing.guid))
            .filter_map(|thing| self.item_target_for_thing(thing, reference_position))
            .collect::<Vec<_>>();
        targets.sort_by(|a, b| a.distance.total_cmp(&b.distance));
        targets
    }

    pub fn click_item_target(&self, click_position: [f32; 3], radius: f32) -> Option<ItemTarget> {
        let radius = radius.max(0.0);
        self.item_targets(click_position)
            .into_iter()
            .filter(|target| target.distance <= radius)
            .min_by(|a, b| a.distance.total_cmp(&b.distance))
    }

    pub fn item_target_for_guid(
        &self,
        item_guid: i32,
        reference_position: [f32; 3],
    ) -> Option<ItemTarget> {
        let thing = self.world_state.thing(item_guid)?;
        self.item_target_for_thing(thing, reference_position)
    }

    pub(crate) fn item_target_for_thing(
        &self,
        thing: &crate::RuntimeThingState,
        reference_position: [f32; 3],
    ) -> Option<ItemTarget> {
        // An item put down from an inventory was never placed by a scene; it is where the
        // runtime last put it.
        let position = self
            .thing_render_position(thing.guid)
            .map(|(_, _, _, position)| position)
            .or_else(|| self.thing_position(thing.guid))?;
        let distance = interaction_distance(reference_position, position);
        let template_name = thing
            .template_name
            .and_then(|handle| self.resolve_optional_string_handle(Some(handle)));
        Some(ItemTarget {
            item_guid: thing.guid,
            position,
            distance,
            template_name,
        })
    }

    pub fn actor_active_weapon_item(&self, actor_guid: i32) -> Option<(i32, String)> {
        self.actor_weapon_item(actor_guid, true)
    }

    /// The weapon the actor holds, also while a script keeps it put away: that only hides the
    /// weapon in the hand, so the character pane still shows its damage.
    pub fn actor_worn_weapon_item(&self, actor_guid: i32) -> Option<(i32, String)> {
        self.actor_weapon_item(actor_guid, false)
    }

    fn actor_weapon_item(
        &self,
        actor_guid: i32,
        honor_weapon_enabled: bool,
    ) -> Option<(i32, String)> {
        if self
            .actor_shape_shift_weapon_templates
            .contains_key(&actor_guid)
        {
            return None;
        }
        if let Some(thrown) = self.thrown_weapon_item(actor_guid) {
            return Some(thrown);
        }
        let actor = self.world_state.actor(actor_guid)?;
        if honor_weapon_enabled && actor.weapon_enabled == Some(false) {
            return None;
        }
        if actor.override_weapon.is_some() {
            return None;
        }
        if let Some(item_guid) = actor.current_weapon_guid
            && let Some(thing) = self.world_state.thing(item_guid)
            && runtime_thing_is_weapon_item(thing)
            && self
                .world_state
                .item_flags
                .get(&item_guid)
                .copied()
                .unwrap_or(0)
                & ITEM_FLAG_BEINGWORN
                != 0
        {
            let template_name = thing
                .template_name
                .and_then(|handle| self.resolve_optional_string_handle(Some(handle)))
                .or_else(|| self.actor_template_weapon(actor_guid))?;
            return Some((item_guid, template_name));
        }
        for &item_guid in &actor.inventory {
            let Some(thing) = self.world_state.thing(item_guid) else {
                continue;
            };
            if !runtime_thing_is_weapon_item(thing) {
                continue;
            }
            if self
                .world_state
                .item_flags
                .get(&item_guid)
                .copied()
                .unwrap_or(0)
                & ITEM_FLAG_BEINGWORN
                == 0
            {
                continue;
            }
            let template_name = thing
                .template_name
                .and_then(|handle| self.resolve_optional_string_handle(Some(handle)))
                .or_else(|| self.actor_template_weapon(actor_guid))?;
            return Some((item_guid, template_name));
        }
        None
    }

    pub(crate) fn reload_weapon_ammo_from_inventory(
        &mut self,
        actor_guid: i32,
        weapon_guid: i32,
        stats: &re_scene::WeaponTemplateCombatStats,
        ammo_type: u32,
    ) -> Option<i32> {
        let Some(actor) = self.world_state.actor(actor_guid) else {
            return None;
        };
        let ammo_guid = actor
            .inventory
            .iter()
            .copied()
            .filter(|guid| *guid != weapon_guid)
            .filter_map(|guid| {
                let item = self.world_state.thing(guid)?;
                (item.item_inventory_slot_code != 0x4000
                    && item.item_category == 9
                    && item.item_subtype == ammo_type)
                    .then_some((guid, item.item_charges))
            })
            .min_by_key(|(_, charges)| *charges)
            .map(|(guid, _)| guid);
        let Some(ammo_guid) = ammo_guid else {
            return None;
        };
        let amount = self
            .world_state
            .thing(ammo_guid)
            .map(|item| item.item_charges.max(0) as u32)
            .unwrap_or(0);

        for (mode_index, mode) in stats.attack_modes.iter().enumerate() {
            if mode.ammo_type.unwrap_or(0) != ammo_type {
                continue;
            }
            let max_ammo = mode.ammo_max.unwrap_or(0);
            let current = self
                .weapon_attack_ammo_current
                .entry((weapon_guid, mode_index as u32))
                .or_insert(mode.ammo_current.unwrap_or(0));
            *current = current.saturating_add(amount).min(max_ammo);
        }

        self.world_state
            .apply_command(&crate::RuntimeWorldCommand::ActorRemoveFromInventory {
                actor_guid,
                item_guid: ammo_guid,
            });
        self.seed_remove_inventory_item(ammo_guid);
        self.world_state
            .apply_command(&crate::RuntimeWorldCommand::ThingRemove {
                thing_guid: ammo_guid,
            });
        self.mark_thing_removed(ammo_guid);
        Some(ammo_guid)
    }

    pub(crate) fn thrown_weapon_item(&self, actor_guid: i32) -> Option<(i32, String)> {
        let item_guid = *self.thrown_weapon_items.get(&actor_guid)?;
        let thing = self.world_state.thing(item_guid)?;
        if thing.removed {
            return None;
        }
        let template_name = thing
            .template_name
            .and_then(|handle| self.resolve_optional_string_handle(Some(handle)))?;
        Some((item_guid, template_name))
    }

    /// Alt-click on the ground with a throwable weapon on the cursor: the item becomes the
    /// actor's weapon until the throw is released or the action is stopped. `None` unless
    /// the cursor holds a weapon whose current mode is thrown.
    pub fn begin_held_weapon_throw(&mut self, actor_guid: i32) -> Option<ScriptEffects> {
        const MODE_THROWN: u32 = 0x20;

        let item_guid = self.world_state.actor(actor_guid)?.held_item_guid?;
        let thing = self.world_state.thing(item_guid)?;
        if !runtime_thing_is_weapon_item(thing) {
            return None;
        }
        let template_name = thing
            .template_name
            .and_then(|handle| self.resolve_optional_string_handle(Some(handle)))?;
        let stats = self
            .weapon_combat_stats
            .get(&template_name.to_ascii_lowercase())?;
        let mode = self
            .weapon_active_attack_modes
            .get(&item_guid)
            .copied()
            .unwrap_or(stats.attack_mode)
            .min(1);
        if stats.attack_modes.get(mode as usize)?.attack_flags & MODE_THROWN == 0 {
            return None;
        }
        self.thrown_weapon_items.insert(actor_guid, item_guid);
        let mut effects = ScriptEffects::default();
        effects
            .render_updates
            .push(ScriptRenderUpdate::ActorWeaponVariantSet { actor_guid });
        Some(effects)
    }

    /// Gives the actor back the weapon it held before a throw. `None` when no throw was
    /// under way.
    pub fn end_held_weapon_throw(&mut self, actor_guid: i32) -> Option<ScriptEffects> {
        self.thrown_weapon_items.remove(&actor_guid)?;
        let mut effects = ScriptEffects::default();
        effects
            .render_updates
            .push(ScriptRenderUpdate::ActorWeaponVariantSet { actor_guid });
        Some(effects)
    }

    pub fn actor_is_throwing_held_weapon(&self, actor_guid: i32) -> bool {
        self.thrown_weapon_items.contains_key(&actor_guid)
    }

    pub fn consume_active_weapon_item_charge(&mut self, actor_guid: i32, cost: i32) -> Option<i32> {
        const ITEM_FLAG_DESTROY_WHEN_EMPTY: i32 = 0x0000_0001;
        const ITEM_FLAG_EXHAUSTED: i32 = 0x0010_0000;

        let (weapon_guid, _) = self.actor_active_weapon_item(actor_guid)?;
        let item = self.world_state.thing(weapon_guid)?.clone();
        let item_flags = self
            .world_state
            .item_flags
            .get(&weapon_guid)
            .copied()
            .unwrap_or(0);
        let remaining = item.item_charges.saturating_sub(cost.max(0));
        if remaining < 1 {
            if item_flags & ITEM_FLAG_DESTROY_WHEN_EMPTY != 0 {
                self.world_state.apply_command(
                    &crate::RuntimeWorldCommand::ActorRemoveFromInventory {
                        actor_guid,
                        item_guid: weapon_guid,
                    },
                );
                self.seed_remove_inventory_item(weapon_guid);
                self.world_state
                    .apply_command(&crate::RuntimeWorldCommand::ThingRemove {
                        thing_guid: weapon_guid,
                    });
                self.mark_thing_removed(weapon_guid);
            } else {
                let exhausted_flags = item_flags | ITEM_FLAG_EXHAUSTED;
                self.world_state
                    .item_flags
                    .insert(weapon_guid, exhausted_flags);
                if let Some(item_state) = self.world_state.things.get_mut(&weapon_guid) {
                    item_state.item_charges = 0;
                }
                for session in &mut self.sessions {
                    let host = session.session.script_runtime.host_mut();
                    host.seed_item_flags(weapon_guid, exhausted_flags);
                    host.seed_item_charges(weapon_guid, 0);
                }
            }
        } else {
            if let Some(item_state) = self.world_state.things.get_mut(&weapon_guid) {
                item_state.item_charges = remaining;
            }
            for session in &mut self.sessions {
                session
                    .session
                    .script_runtime
                    .host_mut()
                    .seed_item_charges(weapon_guid, remaining);
            }
        }
        Some(remaining.max(0))
    }

    pub(crate) fn healing_item_for_actor(&self, actor_guid: i32, game_time_ms: u32) -> Option<i32> {
        let actor_is_player = self.world_state.players.contains_key(&actor_guid);
        healing_item_selection(
            &self.world_state,
            actor_guid,
            actor_is_player,
            self.ai_main_flags() & AIMAIN_FLAG_PARTYQUICKITEMS != 0,
            game_time_ms,
            |effect_name| self.effect_type_for_name(effect_name),
        )
    }

    pub(crate) fn blood_item_for_actor(
        &self,
        actor_guid: i32,
        actor_archetype: u8,
        game_time_ms: u32,
    ) -> Option<i32> {
        let actor_is_player = self.world_state.players.contains_key(&actor_guid);
        blood_item_selection(
            &self.world_state,
            actor_guid,
            actor_is_player,
            self.ai_main_flags() & AIMAIN_FLAG_PARTYQUICKITEMS != 0,
            actor_archetype,
            game_time_ms,
            |effect_name| self.effect_type_for_name(effect_name),
        )
    }

    pub(crate) fn apply_inventory_item_effects(
        &mut self,
        actor_guid: i32,
        item_guid: i32,
    ) -> (bool, ScriptEffects) {
        const ITEM_FLAG_EXHAUSTED: i32 = 0x0010_0000;

        let effects = ScriptEffects::default();
        let Some(item) = self.world_state.thing(item_guid).cloned() else {
            return (false, effects);
        };
        let item_flags = self
            .world_state
            .item_flags
            .get(&item_guid)
            .copied()
            .unwrap_or(0);
        if item.owner_guid != Some(actor_guid)
            || item_flags & ITEM_FLAG_EXHAUSTED != 0
            || matches!(item.item_category, 1 | 7 | 9 | 11 | 12 | 13)
            || item.item_template_effects.is_empty()
        {
            return (false, effects);
        }

        self.apply_item_effect_nodes(actor_guid, item_guid, 2)
    }

    pub(crate) fn apply_item_effect_nodes(
        &mut self,
        actor_guid: i32,
        item_guid: i32,
        mode: i32,
    ) -> (bool, ScriptEffects) {
        let mut effects = ScriptEffects::default();
        let Some(item) = self.world_state.thing(item_guid).cloned() else {
            return (false, effects);
        };
        if item.owner_guid != Some(actor_guid) || item.item_template_effects.is_empty() {
            return (false, effects);
        }

        let source_session_index = self
            .sessions
            .iter()
            .enumerate()
            .find_map(|(index, session)| {
                item.item_template_effects
                    .iter()
                    .any(|effect| {
                        session
                            .session
                            .script_runtime
                            .host()
                            .item_effect_application_metadata(
                                &effect.name,
                                effect.level,
                                effect.value_bits,
                                effect.duration_ms,
                            )
                            .is_some()
                    })
                    .then_some(index)
            });
        let Some(source_session_index) = source_session_index else {
            return (false, effects);
        };

        let mut added_effects = 0usize;
        for (node_index, effect) in item.item_template_effects.iter().enumerate() {
            let added = self
                .sessions
                .get_mut(source_session_index)
                .and_then(|session| {
                    session
                        .session
                        .script_runtime
                        .host_mut()
                        .add_item_actor_effect_at_node_mode(
                            actor_guid,
                            item_guid,
                            &effect.name,
                            effect.level,
                            effect.value_bits,
                            effect.duration_ms,
                            node_index,
                            mode,
                        )
                });
            added_effects += usize::from(added.is_some());
        }
        self.collect_new_world_command_effects(source_session_index, &mut effects, 0);

        (added_effects != 0, effects)
    }

    pub(crate) fn remove_item_effect_nodes(
        &mut self,
        actor_guid: i32,
        item_guid: i32,
        effects: &mut ScriptEffects,
    ) {
        for session_index in 0..self.sessions.len() {
            let removed = self.sessions[session_index]
                .session
                .script_runtime
                .host_mut()
                .remove_item_actor_effect_nodes(actor_guid, item_guid);
            if removed != 0 {
                self.collect_new_world_command_effects(session_index, effects, 0);
            }
        }
    }

    pub(crate) fn consume_inventory_item_charge(
        &mut self,
        actor_guid: i32,
        item_guid: i32,
        cost: i32,
    ) -> bool {
        const ITEM_FLAG_DESTROY_WHEN_EMPTY: i32 = 0x0000_0001;
        const ITEM_FLAG_EXHAUSTED: i32 = 0x0010_0000;

        if cost < 1 {
            return false;
        }
        let Some(item) = self.world_state.thing(item_guid).cloned() else {
            return false;
        };
        let item_flags = self
            .world_state
            .item_flags
            .get(&item_guid)
            .copied()
            .unwrap_or(0);
        let remaining_charges = item.item_charges.saturating_sub(cost);
        if remaining_charges < 1 {
            if item_flags & ITEM_FLAG_DESTROY_WHEN_EMPTY != 0 {
                self.world_state.apply_command(
                    &crate::RuntimeWorldCommand::ActorRemoveFromInventory {
                        actor_guid,
                        item_guid,
                    },
                );
                self.world_state
                    .apply_command(&crate::RuntimeWorldCommand::ThingRemove {
                        thing_guid: item_guid,
                    });
                for session in &mut self.sessions {
                    let host = session.session.script_runtime.host_mut();
                    host.seed_remove_inventory_item(item_guid);
                    host.seed_item_charges(item_guid, 0);
                }
                self.mark_thing_removed(item_guid);
                return true;
            } else {
                let exhausted_flags = item_flags | ITEM_FLAG_EXHAUSTED;
                self.world_state
                    .item_flags
                    .insert(item_guid, exhausted_flags);
                if let Some(item_state) = self.world_state.things.get_mut(&item_guid) {
                    item_state.item_charges = 0;
                }
                for session in &mut self.sessions {
                    let host = session.session.script_runtime.host_mut();
                    host.seed_item_flags(item_guid, exhausted_flags);
                    host.seed_item_charges(item_guid, 0);
                }
            }
        } else {
            if let Some(item_state) = self.world_state.things.get_mut(&item_guid) {
                item_state.item_charges = remaining_charges;
            }
            for session in &mut self.sessions {
                session
                    .session
                    .script_runtime
                    .host_mut()
                    .seed_item_charges(item_guid, remaining_charges);
            }
        }
        false
    }

    pub(crate) fn try_use_healing_item(
        &mut self,
        actor_guid: i32,
        now: Instant,
    ) -> (bool, ScriptEffects) {
        let Some(item_guid) = self.healing_item_for_actor(actor_guid, self.game_time_ms_at(now))
        else {
            return (false, ScriptEffects::default());
        };
        self.use_item_with_result(item_guid, actor_guid)
    }

    pub(crate) fn try_use_blood_item(
        &mut self,
        actor_guid: i32,
        actor_archetype: u8,
        now: Instant,
    ) -> (bool, ScriptEffects) {
        let Some(item_guid) =
            self.blood_item_for_actor(actor_guid, actor_archetype, self.game_time_ms_at(now))
        else {
            return (false, ScriptEffects::default());
        };
        self.use_item_with_result(item_guid, actor_guid)
    }

    pub fn try_party_blood_item_fallback(
        &mut self,
        actor_guid: i32,
        now: Instant,
    ) -> ScriptEffects {
        let Some(actor) = self.world_state.actor(actor_guid) else {
            return ScriptEffects::default();
        };
        if actor.ai_mode_raw != Some(AI_MODE_RAW_PARTY) {
            return ScriptEffects::default();
        }
        let Some(profile) = self.actor_ai_profiles.get(&actor_guid) else {
            return ScriptEffects::default();
        };
        let low_blood_percent = profile.low_blood_percent;
        let item_blood_rate_ms = profile.item_blood_rate_ms;
        let party_scale = self
            .world_state
            .players
            .get(&actor_guid)
            .map(|player| party_health_threshold_scale(player.party_mode))
            .unwrap_or(1.0);
        let Some((actor_archetype, _, resource, max_resource)) =
            self.actor_resource_state(actor_guid)
        else {
            return ScriptEffects::default();
        };
        if !low_blood_percent.is_finite()
            || resource > low_blood_percent.max(0.0) * max_resource * party_scale
            || self
                .actor_next_item_blood_at
                .get(&actor_guid)
                .is_some_and(|next| now < *next)
        {
            return ScriptEffects::default();
        }
        let (used_item, effects) = self.try_use_blood_item(actor_guid, actor_archetype, now);
        if used_item {
            self.actor_next_item_blood_at.insert(
                actor_guid,
                now + Duration::from_millis(item_blood_rate_ms.max(0) as u64),
            );
            self.actor_next_party_follow_at
                .insert(actor_guid, now + Duration::from_millis(500));
        }
        effects
    }

    pub fn cast_selected_discipline_item_target(
        &mut self,
        actor_guid: i32,
        target_guid: i32,
    ) -> Option<ScriptEffects> {
        for session_index in 0..self.sessions.len() {
            let accepted = {
                let session = self.sessions.get_mut(session_index)?;
                session
                    .session
                    .script_runtime
                    .host_mut()
                    .actor_action_cast_selected_item_target(actor_guid, target_guid)
            };
            if accepted {
                return Some(self.collect_post_callback_effects(session_index));
            }
        }
        None
    }

    pub fn transfer_status_bar_held_item(&mut self, player_guid: i32) -> Option<i32> {
        let current_player_guid = self.current_player_guid();
        if current_player_guid == 0
            || player_guid == 0
            || player_guid == current_player_guid
            || !self.world_state.party_player_guids.contains(&player_guid)
        {
            return None;
        }
        let Some(item_guid) = self
            .world_state
            .actor(current_player_guid)
            .and_then(|actor| actor.held_item_guid)
        else {
            return None;
        };
        let (Some(current_position), Some(target_position)) = (
            self.actor_position(current_player_guid),
            self.actor_position(player_guid),
        ) else {
            return None;
        };
        let distance = (glam::Vec3::from_array(current_position)
            - glam::Vec3::from_array(target_position))
        .length();
        if !distance.is_finite() || distance > 400.0 {
            // Status hotspot event 0 accepts exactly 400.0 and rejects only
            // distances above it.
            return None;
        }

        let acceptance = if let Some(session) = self.sessions.first_mut() {
            session
                .session
                .script_runtime
                .host_mut()
                .accept_detached_item_for_nonlocal_actor(player_guid, item_guid)
        } else if self
            .world_state
            .actor(player_guid)
            .is_some_and(|actor| actor.held_item_guid.is_none())
        {
            Some(crate::RuntimeItemAcceptance::Held)
        } else {
            None
        };
        let Some(acceptance) = acceptance else {
            return None;
        };

        self.world_state
            .apply_command(&crate::RuntimeWorldCommand::ActorHoldItem {
                actor_guid: current_player_guid,
                item_guid: 0,
            });
        match acceptance {
            crate::RuntimeItemAcceptance::Inventory(placement) => {
                self.world_state
                    .apply_command(&crate::RuntimeWorldCommand::ActorAddToInventory {
                        actor_guid: player_guid,
                        item_guid,
                    });
                if let Some(thing) = self.world_state.things.get_mut(&item_guid) {
                    thing.item_inventory_slot_code = placement.slot_code;
                }
                for session in &mut self.sessions {
                    let host = session.session.script_runtime.host_mut();
                    host.seed_actor_held_item(current_player_guid, 0);
                    host.seed_actor_inventory_item_placement(player_guid, item_guid, placement);
                }
            }
            crate::RuntimeItemAcceptance::Held => {
                self.world_state
                    .apply_command(&crate::RuntimeWorldCommand::ActorHoldItem {
                        actor_guid: player_guid,
                        item_guid,
                    });
                for session in &mut self.sessions {
                    let host = session.session.script_runtime.host_mut();
                    host.seed_actor_held_item(current_player_guid, 0);
                    host.seed_actor_held_item(player_guid, item_guid);
                }
            }
        }
        Some(item_guid)
    }

    pub(crate) fn seed_actor_inventory_item(&mut self, actor_guid: i32, item_guid: i32) {
        for session in &mut self.sessions {
            session
                .session
                .script_runtime
                .host_mut()
                .seed_actor_inventory_item(actor_guid, item_guid);
        }
    }

    pub(crate) fn seed_actor_held_item(&mut self, actor_guid: i32, item_guid: i32) {
        for session in &mut self.sessions {
            session
                .session
                .script_runtime
                .host_mut()
                .seed_actor_held_item(actor_guid, item_guid);
        }
    }

    pub(crate) fn seed_remove_inventory_item(&mut self, item_guid: i32) {
        for session in &mut self.sessions {
            session
                .session
                .script_runtime
                .host_mut()
                .seed_remove_inventory_item(item_guid);
        }
    }

    /// What play made of an item besides its charges and where it is carried.
    pub(crate) fn item_state(&self, item_guid: i32) -> re_save::nsg::ItemState {
        let placed = self.dynamic_things.contains(&item_guid)
            || self
                .sessions
                .iter()
                .any(|session| session.frame_positions.contains_key(&(item_guid as u32)));
        let placed = if placed {
            crate::runtime_world::THING_FLAG_PLACED
        } else {
            0
        };
        let loaded = |mode| self.weapon_attack_ammo_current.get(&(item_guid, mode));
        re_save::nsg::ItemState {
            first_place: self
                .first_places
                .get(&item_guid)
                .map(|place| place.map(f32::to_bits)),
            thing_flags: self
                .world_state
                .thing(item_guid)
                .map(|thing| (thing.flags | placed) as u32),
            loaded: [loaded(0).copied(), loaded(1).copied()],
            attack_mode: self
                .weapon_active_attack_modes
                .get(&item_guid)
                .map(|&mode| mode as u8),
        }
    }

    /// Takes an item the actor carries in hand, as it was when the scene was left or the game
    /// saved.
    pub(crate) fn put_item_in_hand(&mut self, actor_guid: i32, item_guid: i32) {
        let carries = |actor: &crate::RuntimeActorState| actor.inventory.contains(&item_guid);
        if !self.world_state.actor(actor_guid).is_some_and(carries) {
            return;
        }
        self.seed_remove_inventory_item(item_guid);
        self.hold_item_from_inventory(actor_guid, item_guid, &mut ScriptEffects::default());
    }

    /// Takes in hand what each actor had there.
    pub(crate) fn restore_held_items(&mut self, held_items: &BTreeMap<i32, i32>) {
        for (&actor_guid, &item_guid) in held_items {
            self.put_item_in_hand(actor_guid, item_guid);
        }
    }

    /// Restores what play made of an item.
    pub(crate) fn restore_item_state(&mut self, item_guid: i32, state: &re_save::nsg::ItemState) {
        if self.world_state.thing(item_guid).is_none() {
            return;
        }
        if let Some(flags) = state.thing_flags {
            self.world_state.seed_thing_flags(item_guid, flags as i32);
            self.seed_thing_flags(item_guid, flags as i32);
        }
        if let Some(place) = state.first_place {
            self.first_places
                .insert(item_guid, place.map(f32::from_bits));
        }
        for (mode, loaded) in (0..).zip(state.loaded) {
            if let Some(loaded) = loaded {
                self.weapon_attack_ammo_current
                    .insert((item_guid, mode), loaded);
            }
        }
        if let Some(mode) = state.attack_mode {
            self.weapon_active_attack_modes
                .insert(item_guid, mode.into());
        }
    }

    pub(crate) fn seed_item_flags(&mut self, item_guid: i32, flags: i32) {
        for session in &mut self.sessions {
            session
                .session
                .script_runtime
                .host_mut()
                .seed_item_flags(item_guid, flags);
        }
    }

    pub(crate) fn dispatch_item_pickup(
        &mut self,
        item_guid: i32,
        picker_guid: i32,
        effects: &mut ScriptEffects,
        depth: usize,
    ) -> bool {
        if depth > 8 || item_guid == 0 {
            return false;
        }
        let Some(item_handle) = u32::try_from(item_guid).ok() else {
            return false;
        };
        let mut rejected = false;
        let owner_session_index = self.script_owner_session_index_for_thing(item_guid);
        let session_indices =
            script_dispatch_session_indices(owner_session_index, self.sessions.len());
        for session_index in session_indices {
            let invocations = {
                let session = &mut self.sessions[session_index];
                session.session.pickup(item_handle, picker_guid)
            };
            if invocations.is_empty() {
                continue;
            }
            let accepted = script_callback_invocations_accepted(&invocations);
            rejected |= !accepted;
            effects
                .sequence_events
                .push(ScriptSequenceEvent::ItemPickedUp {
                    item_guid,
                    picker_guid,
                    accepted,
                    invocations: invocations.len(),
                });
            effects
                .sequence_events
                .extend(self.sequence_events_for_recent_world_commands(session_index, &[]));
            effects
                .sequence_events
                .extend(self.auto_complete_recent_conversations_for_session(session_index));
            self.collect_new_world_command_effects(session_index, effects, depth);
        }
        rejected
    }

    /// Takes a world item straight into the picker's hand, as a click on it does while the
    /// inventory is open; it is put away from there like any held item. Money goes to the
    /// purse all the same. Nothing happens while the hand is full or a script turns the
    /// pickup down.
    pub fn pickup_world_item_into_hand(
        &mut self,
        item_guid: i32,
        picker_guid: i32,
    ) -> ScriptEffects {
        if self.sessions.iter().any(|session| {
            let host = session.session.script_runtime.host();
            host.item_is_spent_by_pickup(item_guid)
        }) {
            return self.pickup_world_item(item_guid, picker_guid);
        }
        let mut effects = ScriptEffects::default();
        if item_guid == 0
            || picker_guid == 0
            || self
                .world_state
                .actor(picker_guid)
                .is_none_or(|actor| actor.held_item_guid.is_some())
        {
            return effects;
        }
        if self.dispatch_item_pickup(item_guid, picker_guid, &mut effects, 0) {
            return effects;
        }
        effects
            .sequence_events
            .push(ScriptSequenceEvent::ThingFoley {
                thing_guid: item_guid,
                mode: 0x13,
            });
        let old_render_flags = self
            .world_state
            .thing(item_guid)
            .map(|thing| thing.render_flags)
            .unwrap_or(0);
        let hide_command = crate::RuntimeWorldCommand::ThingSetRenderFlags {
            thing_guid: item_guid,
            old_flags: old_render_flags,
            new_flags: old_render_flags | THING_RENDERFLAG_DONTRENDER,
            changed_flags: THING_RENDERFLAG_DONTRENDER,
        };
        self.world_state.apply_command(&hide_command);
        self.seed_thing_render_flags(item_guid, old_render_flags | THING_RENDERFLAG_DONTRENDER);
        effects.new_world_commands += 1;
        self.hold_item_from_inventory(picker_guid, item_guid, &mut effects);
        if let Some((_, thing_handle, thing_index, _)) = self.thing_render_position(item_guid) {
            effects.render_updates.push(ScriptRenderUpdate::SetHidden {
                thing_index,
                thing_handle,
                hidden: true,
            });
        } else {
            effects
                .render_updates
                .push(ScriptRenderUpdate::DynamicModelSetHidden {
                    thing_guid: item_guid,
                    hidden: true,
                });
        }
        effects
    }

    pub fn pickup_world_item(&mut self, item_guid: i32, picker_guid: i32) -> ScriptEffects {
        let mut effects = ScriptEffects::default();
        if item_guid == 0 || picker_guid == 0 {
            return effects;
        }
        let item_session_index = self
            .script_owner_session_index_for_thing(item_guid)
            .or_else(|| {
                self.thing_render_position(item_guid)
                    .map(|(session_index, _, _, _)| session_index)
            })
            // An item put down from an inventory belongs to no scene; it goes back through a
            // session that knows it, so it is given a place in the grids.
            .or_else(|| {
                self.sessions.iter().position(|session| {
                    session
                        .session
                        .script_runtime
                        .host()
                        .thing_template_metadata(item_guid)
                        .is_some()
                })
            });
        if self.dispatch_item_pickup(item_guid, picker_guid, &mut effects, 0) {
            return effects;
        }
        effects
            .sequence_events
            .push(ScriptSequenceEvent::ThingFoley {
                thing_guid: item_guid,
                mode: 0x13,
            });
        if let Some(item_session_index) = item_session_index {
            let outcome = {
                let host = self.sessions[item_session_index]
                    .session
                    .script_runtime
                    .host_mut();
                crate::CodexHost::call_native(
                    host,
                    crate::CodexNativeCall {
                        class_name: "CodexActor",
                        method_name: "AddToActorInventory",
                        descriptor: "(I)Z",
                        static_method: false,
                        args: &[
                            crate::CodexHostValue::Object(picker_guid as u32),
                            crate::CodexHostValue::Int(item_guid),
                        ],
                    },
                )
            };
            if outcome != crate::CodexNativeOutcome::Returned(crate::CodexHostValue::Boolean(true))
            {
                return effects;
            }
            let (new_commands, render_updates) =
                self.apply_new_world_commands_for_session(item_session_index);
            effects.new_world_commands += new_commands.len();
            effects.render_updates.extend(render_updates);
            let detached_but_alive = self
                .world_state
                .thing(item_guid)
                .is_some_and(|thing| !thing.in_world && !thing.removed);
            if detached_but_alive {
                if let Some((_, thing_handle, thing_index, _)) =
                    self.thing_render_position(item_guid)
                {
                    effects.render_updates.push(ScriptRenderUpdate::SetHidden {
                        thing_index,
                        thing_handle,
                        hidden: true,
                    });
                } else {
                    effects
                        .render_updates
                        .push(ScriptRenderUpdate::DynamicModelSetHidden {
                            thing_guid: item_guid,
                            hidden: true,
                        });
                }
            }
            return effects;
        }
        let old_render_flags = self
            .world_state
            .thing(item_guid)
            .map(|thing| thing.render_flags)
            .unwrap_or(0);
        let hide_command = crate::RuntimeWorldCommand::ThingSetRenderFlags {
            thing_guid: item_guid,
            old_flags: old_render_flags,
            new_flags: old_render_flags | THING_RENDERFLAG_DONTRENDER,
            changed_flags: THING_RENDERFLAG_DONTRENDER,
        };
        let inventory_command = crate::RuntimeWorldCommand::ActorAddToInventory {
            actor_guid: picker_guid,
            item_guid,
        };
        self.world_state.apply_command(&hide_command);
        self.world_state.apply_command(&inventory_command);
        self.seed_thing_render_flags(item_guid, old_render_flags | THING_RENDERFLAG_DONTRENDER);
        self.seed_actor_inventory_item(picker_guid, item_guid);
        effects.new_world_commands += 2;
        if let Some((_, thing_handle, thing_index, _)) = self.thing_render_position(item_guid) {
            effects.render_updates.push(ScriptRenderUpdate::SetHidden {
                thing_index,
                thing_handle,
                hidden: true,
            });
        } else {
            effects
                .render_updates
                .push(ScriptRenderUpdate::DynamicModelSetHidden {
                    thing_guid: item_guid,
                    hidden: true,
                });
        }
        effects
    }

    pub fn set_item_worn_state(
        &mut self,
        item_guid: i32,
        wearer_guid: i32,
        worn: bool,
    ) -> ScriptEffects {
        let mut effects = ScriptEffects::default();
        if item_guid == 0 || wearer_guid == 0 {
            return effects;
        }
        let previous_visible_armor_guid = self
            .world_state
            .actor(wearer_guid)
            .and_then(|actor| actor.visible_armor_guid);
        let previous_weapon_guid = self
            .world_state
            .actor(wearer_guid)
            .and_then(|actor| actor.current_weapon_guid);
        let previous_secondary_armor_guid = self
            .world_state
            .actor(wearer_guid)
            .and_then(|actor| actor.secondary_armor_guid);

        if worn {
            if self.item_is_worn(item_guid) {
                return effects;
            }
            let item_accepted = self.dispatch_item_can_use(item_guid, wearer_guid, &mut effects, 0);
            let actor_accepted =
                self.dispatch_actor_item_can_use(wearer_guid, item_guid, &mut effects, 0);
            let accepted = item_accepted && actor_accepted;
            if !accepted {
                return effects;
            }
            if !self.item_equipment_compatible(wearer_guid, item_guid) {
                return effects;
            }
            // What comes from the hand belongs to nobody until it is put on.
            if let Some(item) = self.world_state.things.get_mut(&item_guid) {
                item.owner_guid.get_or_insert(wearer_guid);
            }
            self.apply_item_flag_change(item_guid, ITEM_FLAG_BEINGWORN, true, &mut effects);
            self.sync_actor_equipment_slot(wearer_guid, item_guid, true);
            self.push_actor_armor_variant_update_if_changed(
                wearer_guid,
                previous_visible_armor_guid,
                &mut effects,
            );
            self.push_actor_weapon_variant_update_if_changed(
                wearer_guid,
                previous_weapon_guid,
                &mut effects,
            );
            self.push_actor_shield_variant_update_if_changed(
                wearer_guid,
                previous_secondary_armor_guid,
                &mut effects,
            );
            let (_, worn_effects) = self.apply_item_effect_nodes(wearer_guid, item_guid, 1);
            effects.new_world_commands += worn_effects.new_world_commands;
            effects.render_updates.extend(worn_effects.render_updates);
            effects.sequence_events.extend(worn_effects.sequence_events);
            self.dispatch_item_worn(item_guid, wearer_guid, &mut effects, 0);
            self.dispatch_actor_item_worn(wearer_guid, item_guid, &mut effects, 0);
        } else {
            if !self.item_is_worn(item_guid) {
                return effects;
            }
            let item_accepted = self.dispatch_item_unworn(item_guid, wearer_guid, &mut effects, 0);
            let actor_accepted =
                self.dispatch_actor_item_unworn(wearer_guid, item_guid, &mut effects, 0);
            let accepted = item_accepted && actor_accepted;
            if accepted {
                self.remove_item_effect_nodes(wearer_guid, item_guid, &mut effects);
                self.apply_item_flag_change(item_guid, ITEM_FLAG_BEINGWORN, false, &mut effects);
                self.sync_actor_equipment_slot(wearer_guid, item_guid, false);
                self.push_actor_armor_variant_update_if_changed(
                    wearer_guid,
                    previous_visible_armor_guid,
                    &mut effects,
                );
                self.push_actor_weapon_variant_update_if_changed(
                    wearer_guid,
                    previous_weapon_guid,
                    &mut effects,
                );
                self.push_actor_shield_variant_update_if_changed(
                    wearer_guid,
                    previous_secondary_armor_guid,
                    &mut effects,
                );
            }
        }
        effects
    }

    pub(crate) fn sync_actor_equipment_slot(
        &mut self,
        actor_guid: i32,
        item_guid: i32,
        worn: bool,
    ) {
        let Some((kind, item_type)) = self
            .world_state
            .thing(item_guid)
            .map(|thing| (thing.kind, thing.item_category))
        else {
            return;
        };
        if item_type == 1 && kind == crate::RuntimeThingKind::Weapon {
            self.world_state
                .seed_actor_weapon_slot(actor_guid, item_guid, worn);
        } else if item_type == 10 {
            self.world_state
                .seed_actor_utility_item_slot(actor_guid, item_guid, worn);
        } else if kind == crate::RuntimeThingKind::Armor {
            self.world_state
                .seed_actor_armor_slot(actor_guid, item_guid, item_type, worn);
        }
    }

    pub fn use_item(&mut self, item_guid: i32, user_guid: i32) -> ScriptEffects {
        self.use_item_with_result(item_guid, user_guid).1
    }

    pub(crate) fn use_item_with_result(
        &mut self,
        item_guid: i32,
        user_guid: i32,
    ) -> (bool, ScriptEffects) {
        let mut effects = ScriptEffects::default();
        if !self.item_use_entry_allowed(item_guid, user_guid) {
            return (false, effects);
        }
        let item_accepted = self.dispatch_item_can_use(item_guid, user_guid, &mut effects, 0);
        let actor_accepted =
            self.dispatch_actor_item_can_use(user_guid, item_guid, &mut effects, 0);
        if !item_accepted
            || !actor_accepted
            || !self.item_can_use_after_callbacks(item_guid, user_guid)
        {
            return (false, effects);
        }
        if let Some(item_category) = self
            .world_state
            .thing(item_guid)
            .map(|item| item.item_category)
        {
            if item_category == 1 {
                if self.category_one_item_hold_allowed(item_guid, user_guid) {
                    effects
                        .sequence_events
                        .push(item_foley(user_guid, item_guid, ITEM_FOLEY_USE));
                    self.hold_item_from_inventory(user_guid, item_guid, &mut effects);
                    return (true, effects);
                }
                return (false, effects);
            }
            if item_category == 11 {
                if self.category_eleven_item_hold_allowed(item_guid, user_guid) {
                    effects
                        .sequence_events
                        .push(item_foley(user_guid, item_guid, ITEM_FOLEY_USE));
                    self.hold_item_from_inventory(user_guid, item_guid, &mut effects);
                    return (true, effects);
                }
                return (false, effects);
            }
        }
        if !self.dispatch_item_used(item_guid, user_guid, &mut effects, 0) {
            return (false, effects);
        }
        let item_category = self
            .world_state
            .thing(item_guid)
            .map(|item| item.item_category)
            .unwrap_or_default();
        effects
            .sequence_events
            .push(item_foley(user_guid, item_guid, ITEM_FOLEY_USE));
        if item_category == 13 {
            if let Some(text) = self.category_thirteen_read_text(item_guid) {
                effects.sequence_events.push(ScriptSequenceEvent::ReadText {
                    owner_guid: user_guid,
                    thing_guid: item_guid,
                    text,
                });
            }
            return (false, effects);
        }
        if item_category != 12 {
            let (_, item_effects) = self.apply_inventory_item_effects(user_guid, item_guid);
            effects.new_world_commands += item_effects.new_world_commands;
            effects.render_updates.extend(item_effects.render_updates);
            effects.sequence_events.extend(item_effects.sequence_events);
        }
        let destroyed = self.consume_inventory_item_charge(user_guid, item_guid, 1);
        (destroyed, effects)
    }

    pub(crate) fn category_one_item_hold_allowed(&self, item_guid: i32, user_guid: i32) -> bool {
        if self
            .world_state
            .actor(user_guid)
            .is_none_or(|actor| actor.held_item_guid.is_some())
        {
            return false;
        }
        self.sessions.iter().any(|session| {
            session
                .session
                .script_runtime
                .host()
                .item_active_weapon_attack_flags(item_guid)
                .is_some_and(|flags| flags & 0x20 != 0)
        })
    }

    pub(crate) fn category_eleven_item_hold_allowed(&self, item_guid: i32, user_guid: i32) -> bool {
        if self
            .world_state
            .actor(user_guid)
            .is_none_or(|actor| actor.held_item_guid.is_some())
        {
            return false;
        }
        self.sessions.iter().any(|session| {
            session
                .session
                .script_runtime
                .host()
                .item_has_resolved_use_effect(item_guid)
                == Some(true)
        })
    }

    pub(crate) fn hold_item_from_inventory(
        &mut self,
        actor_guid: i32,
        item_guid: i32,
        effects: &mut ScriptEffects,
    ) {
        let command = crate::RuntimeWorldCommand::ActorHoldItem {
            actor_guid,
            item_guid,
        };
        self.world_state.apply_command(&command);
        self.seed_actor_held_item(actor_guid, item_guid);
        effects.new_world_commands += 1;
    }

    pub(crate) fn item_use_entry_allowed(&self, item_guid: i32, user_guid: i32) -> bool {
        const ITEM_FLAG_EXHAUSTED: i32 = 0x0010_0000;

        let Some(item) = self.world_state.thing(item_guid) else {
            return false;
        };
        if self
            .world_state
            .item_flags
            .get(&item_guid)
            .copied()
            .unwrap_or(0)
            & ITEM_FLAG_EXHAUSTED
            != 0
            || item.owner_guid != Some(user_guid)
            || matches!(item.item_category, 7 | 9)
        {
            return false;
        }
        if self
            .world_state
            .actor(user_guid)
            .is_none_or(|actor| actor.flags & THING_AF_DEAD != 0)
        {
            return false;
        }
        !self.sessions.iter().any(|session| {
            session
                .session
                .script_runtime
                .host()
                .item_use_grid_allowed(item_guid)
                == Some(false)
        })
    }

    pub fn item_can_use_after_callbacks(&self, item_guid: i32, user_guid: i32) -> bool {
        let Some(actor) = self.world_state.actor(user_guid) else {
            return false;
        };
        let Some(item) = self.world_state.thing(item_guid) else {
            return false;
        };
        if actor.shape_shift.is_some()
            || (item.item_category == 1 && actor.override_weapon.is_some())
        {
            return false;
        }
        self.item_requirements_satisfied(user_guid, item_guid) != Some(false)
    }

    pub(crate) fn item_is_worn(&self, item_guid: i32) -> bool {
        self.world_state
            .item_flags
            .get(&item_guid)
            .copied()
            .unwrap_or(0)
            & ITEM_FLAG_BEINGWORN
            != 0
    }

    pub(crate) fn item_equipment_compatible(&self, actor_guid: i32, item_guid: i32) -> bool {
        const ITEM_FLAG_TWO_HANDED_OR_BLOCKING: i32 = 0x0000_8000;

        let Some(actor) = self.world_state.actor(actor_guid) else {
            return false;
        };
        let Some(item) = self.world_state.thing(item_guid) else {
            return false;
        };
        if actor.shape_shift.is_some() {
            return false;
        }
        if item.item_category == 1 && actor.override_weapon.is_some() {
            return false;
        }
        if self.item_requirements_satisfied(actor_guid, item_guid) == Some(false) {
            return false;
        }

        let item_flags = self
            .world_state
            .item_flags
            .get(&item_guid)
            .copied()
            .unwrap_or(0);
        if item.item_category == 1
            && item_flags & ITEM_FLAG_TWO_HANDED_OR_BLOCKING != 0
            && (actor.secondary_armor_guid.is_some() || actor.utility_item_guid.is_some())
        {
            return false;
        }
        if matches!(item.item_category, 3 | 10)
            && actor.current_weapon_guid.is_some_and(|weapon_guid| {
                self.world_state
                    .item_flags
                    .get(&weapon_guid)
                    .copied()
                    .unwrap_or(0)
                    & ITEM_FLAG_TWO_HANDED_OR_BLOCKING
                    != 0
            })
        {
            return false;
        }
        true
    }

    pub(crate) fn apply_item_flag_change(
        &mut self,
        item_guid: i32,
        changed_flags: i32,
        set: bool,
        effects: &mut ScriptEffects,
    ) {
        let old_flags = self
            .world_state
            .item_flags
            .get(&item_guid)
            .copied()
            .unwrap_or(0);
        let new_flags = if set {
            old_flags | changed_flags
        } else {
            old_flags & !changed_flags
        };
        if old_flags == new_flags {
            return;
        }
        let command = if set {
            crate::RuntimeWorldCommand::ItemSetFlags {
                item_guid,
                old_flags,
                new_flags,
                changed_flags,
            }
        } else {
            crate::RuntimeWorldCommand::ItemClearFlags {
                item_guid,
                old_flags,
                new_flags,
                changed_flags,
            }
        };
        self.world_state.apply_command(&command);
        self.seed_item_flags(item_guid, new_flags);
        effects.new_world_commands += 1;
    }

    pub(crate) fn dispatch_item_can_use(
        &mut self,
        item_guid: i32,
        user_guid: i32,
        effects: &mut ScriptEffects,
        depth: usize,
    ) -> bool {
        self.dispatch_item_bool_callback(
            item_guid,
            user_guid,
            depth,
            effects,
            |session, item_handle, user_guid| session.can_use(item_handle, user_guid),
            |item_guid, user_guid, accepted, invocations| ScriptSequenceEvent::ItemCanUse {
                item_guid,
                user_guid,
                accepted,
                invocations,
            },
        )
    }

    pub(crate) fn dispatch_actor_item_can_use(
        &mut self,
        actor_guid: i32,
        item_guid: i32,
        effects: &mut ScriptEffects,
        depth: usize,
    ) -> bool {
        self.dispatch_actor_item_bool_callback(
            actor_guid,
            item_guid,
            depth,
            effects,
            |session, actor_handle, item_guid| session.actor_can_use(actor_handle, item_guid),
            |actor_guid, item_guid, accepted, invocations| ScriptSequenceEvent::ActorItemCanUse {
                actor_guid,
                item_guid,
                accepted,
                invocations,
            },
        )
    }

    pub(crate) fn dispatch_item_unworn(
        &mut self,
        item_guid: i32,
        wearer_guid: i32,
        effects: &mut ScriptEffects,
        depth: usize,
    ) -> bool {
        self.dispatch_item_bool_callback(
            item_guid,
            wearer_guid,
            depth,
            effects,
            |session, item_handle, wearer_guid| session.unworn(item_handle, wearer_guid),
            |item_guid, wearer_guid, accepted, invocations| ScriptSequenceEvent::ItemUnworn {
                item_guid,
                wearer_guid,
                accepted,
                invocations,
            },
        )
    }

    pub(crate) fn dispatch_actor_item_unworn(
        &mut self,
        actor_guid: i32,
        item_guid: i32,
        effects: &mut ScriptEffects,
        depth: usize,
    ) -> bool {
        self.dispatch_actor_item_bool_callback(
            actor_guid,
            item_guid,
            depth,
            effects,
            |session, actor_handle, item_guid| session.actor_unworn(actor_handle, item_guid),
            |actor_guid, item_guid, accepted, invocations| ScriptSequenceEvent::ActorItemUnworn {
                actor_guid,
                item_guid,
                accepted,
                invocations,
            },
        )
    }

    pub(crate) fn dispatch_item_used(
        &mut self,
        item_guid: i32,
        user_guid: i32,
        effects: &mut ScriptEffects,
        depth: usize,
    ) -> bool {
        self.dispatch_item_bool_callback(
            item_guid,
            user_guid,
            depth,
            effects,
            |session, item_handle, user_guid| session.used(item_handle, user_guid),
            |item_guid, user_guid, accepted, invocations| ScriptSequenceEvent::ItemUsed {
                item_guid,
                user_guid,
                accepted,
                invocations,
            },
        )
    }

    pub(crate) fn dispatch_item_worn(
        &mut self,
        item_guid: i32,
        wearer_guid: i32,
        effects: &mut ScriptEffects,
        depth: usize,
    ) {
        if depth > 8 || item_guid == 0 {
            return;
        }
        let Some(item_handle) = u32::try_from(item_guid).ok() else {
            return;
        };
        for session_index in 0..self.sessions.len() {
            let invocations = {
                let session = &mut self.sessions[session_index];
                session.session.worn(item_handle, wearer_guid).len()
            };
            if invocations == 0 {
                continue;
            }
            effects.sequence_events.push(ScriptSequenceEvent::ItemWorn {
                item_guid,
                wearer_guid,
                invocations,
            });
            effects
                .sequence_events
                .extend(self.sequence_events_for_recent_world_commands(session_index, &[]));
            effects
                .sequence_events
                .extend(self.auto_complete_recent_conversations_for_session(session_index));
            self.collect_new_world_command_effects(session_index, effects, depth);
        }
    }

    pub(crate) fn dispatch_actor_item_worn(
        &mut self,
        actor_guid: i32,
        item_guid: i32,
        effects: &mut ScriptEffects,
        depth: usize,
    ) {
        if depth > 8 || actor_guid == 0 {
            return;
        }
        let Some(actor_handle) = u32::try_from(actor_guid).ok() else {
            return;
        };
        for session_index in 0..self.sessions.len() {
            let invocations = {
                let session = &mut self.sessions[session_index];
                session.session.actor_worn(actor_handle, item_guid).len()
            };
            if invocations == 0 {
                continue;
            }
            effects
                .sequence_events
                .push(ScriptSequenceEvent::ActorItemWorn {
                    actor_guid,
                    item_guid,
                    invocations,
                });
            effects
                .sequence_events
                .extend(self.sequence_events_for_recent_world_commands(session_index, &[]));
            effects
                .sequence_events
                .extend(self.auto_complete_recent_conversations_for_session(session_index));
            self.collect_new_world_command_effects(session_index, effects, depth);
        }
    }

    pub(crate) fn dispatch_actor_item_bool_callback<Invoke, Event>(
        &mut self,
        actor_guid: i32,
        item_guid: i32,
        depth: usize,
        effects: &mut ScriptEffects,
        mut invoke: Invoke,
        event: Event,
    ) -> bool
    where
        Invoke: FnMut(
            &mut crate::CodexSceneSession,
            u32,
            i32,
        ) -> Vec<(usize, crate::CodexScriptInvocation)>,
        Event: Fn(i32, i32, bool, usize) -> ScriptSequenceEvent,
    {
        if depth > 8 || actor_guid == 0 {
            return true;
        }
        let Some(actor_handle) = u32::try_from(actor_guid).ok() else {
            return true;
        };
        let mut accepted = true;
        for session_index in 0..self.sessions.len() {
            let invocations = {
                let session = &mut self.sessions[session_index];
                invoke(&mut session.session, actor_handle, item_guid)
            };
            if invocations.is_empty() {
                continue;
            }
            let session_accepted = script_callback_invocations_accepted(&invocations);
            accepted &= session_accepted;
            effects.sequence_events.push(event(
                actor_guid,
                item_guid,
                session_accepted,
                invocations.len(),
            ));
            effects
                .sequence_events
                .extend(self.sequence_events_for_recent_world_commands(session_index, &[]));
            effects
                .sequence_events
                .extend(self.auto_complete_recent_conversations_for_session(session_index));
            self.collect_new_world_command_effects(session_index, effects, depth);
        }
        accepted
    }

    pub(crate) fn dispatch_item_bool_callback<Invoke, Event>(
        &mut self,
        item_guid: i32,
        actor_guid: i32,
        depth: usize,
        effects: &mut ScriptEffects,
        mut invoke: Invoke,
        event: Event,
    ) -> bool
    where
        Invoke: FnMut(
            &mut crate::CodexSceneSession,
            u32,
            i32,
        ) -> Vec<(usize, crate::CodexScriptInvocation)>,
        Event: Fn(i32, i32, bool, usize) -> ScriptSequenceEvent,
    {
        if depth > 8 || item_guid == 0 {
            return true;
        }
        let Some(item_handle) = u32::try_from(item_guid).ok() else {
            return true;
        };
        let mut accepted = true;
        for session_index in 0..self.sessions.len() {
            let invocations = {
                let session = &mut self.sessions[session_index];
                invoke(&mut session.session, item_handle, actor_guid)
            };
            if invocations.is_empty() {
                continue;
            }
            let session_accepted = script_callback_invocations_accepted(&invocations);
            accepted &= session_accepted;
            effects.sequence_events.push(event(
                item_guid,
                actor_guid,
                session_accepted,
                invocations.len(),
            ));
            effects
                .sequence_events
                .extend(self.sequence_events_for_recent_world_commands(session_index, &[]));
            effects
                .sequence_events
                .extend(self.auto_complete_recent_conversations_for_session(session_index));
            self.collect_new_world_command_effects(session_index, effects, depth);
        }
        accepted
    }
}
