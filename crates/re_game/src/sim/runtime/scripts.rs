//! Script sessions, callbacks, sequences, timers, teleporters and regions.

use super::*;

pub(crate) fn codex_script_binding_explicitly_owns_thing_handle(
    binding: &crate::CodexSceneScriptBinding,
    thing_handle: u32,
) -> bool {
    binding.thing_handle == thing_handle
        || binding.constructor_args.iter().any(|arg| {
            matches!(
                arg,
                crate::CodexSceneConstructorArg::SceneThing {
                    thing_handle: owned_handle,
                    ..
                } if *owned_handle == thing_handle
            )
        })
}

pub(crate) fn script_session_explicitly_owns_thing_handle(
    session: &ScriptSession,
    thing_handle: u32,
) -> bool {
    session
        .session
        .scene_runtime
        .plan
        .script_bindings
        .iter()
        .any(|binding| codex_script_binding_explicitly_owns_thing_handle(binding, thing_handle))
}

pub(crate) fn script_dispatch_session_indices(
    owner_session_index: Option<usize>,
    session_count: usize,
) -> Vec<usize> {
    match owner_session_index {
        Some(session_index) if session_index < session_count => vec![session_index],
        _ => (0..session_count).collect(),
    }
}

pub(crate) fn sort_region_candidates(candidates: &mut [(bool, InteractionHit)]) {
    candidates.sort_by_key(|(_, hit)| hit.interactable.thing_index);
}

pub(crate) fn prepare_sequence_advance_state(
    sequence: &mut crate::RuntimeSequenceState,
    scene_is_real: bool,
) {
    let Some(mut setup) = sequence.setup_advance else {
        return;
    };
    if let Some(scene_handle) = setup.scene {
        if scene_is_real {
            sequence
                .changed_scenes
                .insert(setup.location, Some(scene_handle));
        }
        setup.scene = None;
        sequence.setup_advance = Some(setup);
    }
}

impl GameRuntime {
    pub fn take_sequence_advance_target(&mut self) -> Option<(String, i32)> {
        let setup = self.world_state.sequence.setup_advance?;
        if setup.entrance_num < 0 {
            return None;
        }
        let location = self.resolve_optional_string_handle(setup.location)?;
        self.world_state.sequence.setup_advance = None;
        Some((location, setup.entrance_num))
    }

    pub fn has_pending_timers(&self) -> bool {
        if !self.pivot_animations.is_empty()
            || !self.frame_animations.is_empty()
            || !self.actor_move_animations.is_empty()
        {
            return true;
        }
        self.sessions
            .iter()
            .any(|session| !session.session.pending_timers().is_empty())
    }

    pub(crate) fn current_sequence_location_index(&self) -> Option<i32> {
        self.sessions.first().and_then(|session| {
            session
                .session
                .script_runtime
                .host()
                .sequence_current_location()
        })
    }

    pub(crate) fn teleporter_targets(&self, reference_position: [f32; 3]) -> Vec<TeleporterTarget> {
        let mut targets = self
            .world_state
            .sequence
            .teleporter_destinations
            .keys()
            .copied()
            .filter_map(|teleporter_guid| {
                let thing = self.world_state.thing(teleporter_guid)?;
                if thing.kind != crate::RuntimeThingKind::Prop
                    || !thing.in_world
                    || thing.removed
                    || thing.render_flags & THING_RENDERFLAG_DONTRENDER != 0
                {
                    return None;
                }
                let position = self.thing_position(teleporter_guid)?;
                Some(TeleporterTarget {
                    teleporter_guid,
                    position,
                    distance: interaction_distance(reference_position, position),
                })
            })
            .collect::<Vec<_>>();
        targets.sort_by(|a, b| a.distance.total_cmp(&b.distance));
        targets
    }

    pub fn click_teleporter_target(
        &self,
        click_position: [f32; 3],
        radius: f32,
    ) -> Option<TeleporterTarget> {
        let radius = radius.max(0.0);
        self.teleporter_targets(click_position)
            .into_iter()
            .filter(|target| target.distance <= radius)
            .min_by(|a, b| a.distance.total_cmp(&b.distance))
    }

    pub fn teleporter_target_for_guid(
        &self,
        teleporter_guid: i32,
        reference_position: [f32; 3],
    ) -> Option<TeleporterTarget> {
        self.teleporter_targets(reference_position)
            .into_iter()
            .find(|target| target.teleporter_guid == teleporter_guid)
    }

    pub(crate) fn script_owner_session_index_for_thing(&self, thing_guid: i32) -> Option<usize> {
        let thing_handle = u32::try_from(thing_guid).ok()?;
        self.sessions
            .iter()
            .position(|session| script_session_explicitly_owns_thing_handle(session, thing_handle))
    }

    pub fn restore_persistent_teleporter_endpoint(
        &mut self,
        endpoint: &PersistentTeleporterEndpoint,
        target: TeleporterArrivalTarget,
    ) {
        self.world_state
            .seed_thing_kind(target.destination_guid, crate::RuntimeThingKind::Prop);
        self.world_state.seed_thing_collision_profile(
            target.destination_guid,
            endpoint.collide_type,
            endpoint.collide_radius_bits,
            endpoint.collide_height_bits,
        );
        if let Some(thing) = self.world_state.things.get_mut(&target.destination_guid) {
            thing.prop_linked_guid = endpoint.creator_guid;
            thing.orientation_bits = Some(target.orientation.map(f32::to_bits));
        }
        self.seed_thing_position(target.destination_guid, target.position);
    }

    pub fn finish_teleporter_arrival(
        &mut self,
        endpoint_guid: i32,
        direction: bool,
    ) -> ScriptEffects {
        let Some(session) = self.sessions.first_mut() else {
            return ScriptEffects::default();
        };
        if !session
            .session
            .script_runtime
            .host_mut()
            .finish_sequence_teleporter_arrival(endpoint_guid, direction)
        {
            return ScriptEffects::default();
        }
        self.collect_post_callback_effects(0)
    }

    pub fn dispatch_actor_beginswing(
        &mut self,
        actor_guid: i32,
        target_guid: i32,
        swing_duration_ms: i32,
    ) -> ScriptEffects {
        let Some(actor_handle) = u32::try_from(actor_guid).ok() else {
            return ScriptEffects::default();
        };
        let mut effects = ScriptEffects::default();
        for session_index in 0..self.sessions.len() {
            let invocations = self.sessions[session_index]
                .session
                .beginswing(actor_handle, target_guid, swing_duration_ms)
                .len();
            if invocations == 0 {
                continue;
            }
            let callback_effects = self.collect_post_callback_effects(session_index);
            Self::merge_script_effects(&mut effects, callback_effects);
        }
        effects
    }

    pub fn dispatch_thing_keytag(&mut self, thing_guid: i32, key_tag: i32) -> ScriptEffects {
        let Some(thing_handle) = u32::try_from(thing_guid).ok() else {
            return ScriptEffects::default();
        };
        let mut effects = ScriptEffects::default();
        for session_index in 0..self.sessions.len() {
            let invocations = self.sessions[session_index]
                .session
                .keytag(thing_handle, key_tag)
                .len();
            if invocations == 0 {
                continue;
            }
            let callback_effects = self.collect_post_callback_effects(session_index);
            Self::merge_script_effects(&mut effects, callback_effects);
        }
        effects
    }

    pub(crate) fn activate_region_triggers_for_thing(
        &mut self,
        triggerer_guid: i32,
        position: [f32; 3],
        sector_index: u32,
    ) -> Vec<(InteractionHit, InteractionReport)> {
        // A region with no script of its own still reaches the scripts that captured it; which
        // callbacks it has depends on those captures, so they are looked up as it is crossed.
        let capturable_regions = self
            .sessions
            .iter()
            .flat_map(|session| {
                let host = session.session.script_runtime.host();
                session.capturable_regions.iter().map(move |region| {
                    let mut region = region.clone();
                    let Ok(thing_guid) = i32::try_from(region.thing_handle) else {
                        return region;
                    };
                    for callback in ["entered", "exited"] {
                        if !host
                            .script_callback_targets_for_thing(thing_guid, callback)
                            .is_empty()
                        {
                            region.callbacks.insert(callback.to_owned());
                        }
                    }
                    region
                })
            })
            .collect::<Vec<_>>();
        let mut candidates = self
            .interactables()
            .filter(|interactable| {
                interactable.callbacks.contains("entered")
                    || interactable.callbacks.contains("exited")
            })
            .chain(capturable_regions.iter())
            .map(|interactable| {
                let distance = interaction_distance(position, interactable.position);
                let inside = interactable.region_volume.as_ref().is_some_and(|volume| {
                    let region_origin = self
                        .thing_position(volume.thing_guid)
                        .unwrap_or(volume.origin);
                    let region_orientation = self
                        .thing_orientation(volume.thing_guid)
                        .unwrap_or(volume.rotation_degrees);
                    self.world_state
                        .thing(volume.thing_guid)
                        .is_none_or(|thing| thing.flags & 1 == 0)
                        && volume.sector_links.contains(&sector_index)
                        && volume.contains_world_point_at(
                            position,
                            region_origin,
                            region_orientation,
                        )
                });
                (
                    inside,
                    InteractionHit {
                        interactable: interactable.clone(),
                        distance,
                    },
                )
            })
            .collect::<Vec<_>>();
        // Sector region slots are populated in authored scene thing order and
        // both SetSector and the region overlap scan walk those slots linearly.
        sort_region_candidates(&mut candidates);
        let inside_now = candidates
            .iter()
            .filter_map(|(inside, hit)| {
                inside.then_some((
                    hit.interactable.session_index,
                    hit.interactable.thing_handle,
                ))
            })
            .collect::<BTreeSet<_>>();
        let mut previous_inside = self
            .region_triggers_inside
            .get(&triggerer_guid)
            .cloned()
            .unwrap_or_default();
        let previous_sector = self.region_trigger_sectors.get(&triggerer_guid).copied();
        let callbacks_suppressed = self
            .world_state
            .thing(triggerer_guid)
            .is_some_and(|thing| thing.flags & 0x1000 != 0);
        let mut reports = Vec::new();

        // SetSector first walks the old sector array and emits exited() for
        // every active old region pointer that does not occur in the new sector.
        // Shared region pointers are remapped to the new bit positions and
        // remain active. This phase does NOT honor the moving thing's 0x1000
        // region-callback suppression flag.
        if let Some(previous_sector) = previous_sector.filter(|old| *old != sector_index) {
            for hit in region_old_only_exit_hits(
                &candidates,
                &previous_inside,
                previous_sector,
                sector_index,
            ) {
                let key = (
                    hit.interactable.session_index,
                    hit.interactable.thing_handle,
                );
                previous_inside.remove(&key);
                if !hit.interactable.callbacks.contains("exited") {
                    continue;
                }
                let report =
                    self.activate_region_interactable(&hit.interactable, "exited", triggerer_guid);
                reports.push((hit.clone(), report));
            }
        }

        self.region_triggers_inside
            .insert(triggerer_guid, inside_now);
        self.region_trigger_sectors
            .insert(triggerer_guid, sector_index);

        // SetPosition then runs the region overlap scan on the new sector. Unlike
        // the SetSector exit phase, this scan updates overlap state but
        // suppresses entered/exited callbacks while the thing has flag 0x1000 set.
        if callbacks_suppressed {
            return reports;
        }
        for (inside, hit) in candidates {
            let key = (
                hit.interactable.session_index,
                hit.interactable.thing_handle,
            );
            let was_inside = previous_inside.contains(&key);
            let callback_name = match (was_inside, inside) {
                (false, true) if hit.interactable.callbacks.contains("entered") => "entered",
                (true, false) if hit.interactable.callbacks.contains("exited") => "exited",
                _ => continue,
            };
            let report =
                self.activate_region_interactable(&hit.interactable, callback_name, triggerer_guid);
            reports.push((hit, report));
        }
        reports
    }

    pub fn advance_region_triggers(
        &mut self,
        collision: &crate::WorldCollisionMesh,
        player_override: Option<(i32, [f32; 3], u32)>,
    ) -> Vec<(InteractionHit, InteractionReport)> {
        let mut pending = std::mem::take(&mut self.region_trigger_dirty_things);
        if let Some((player_guid, _, _)) = player_override {
            if player_guid != 0 {
                pending.insert(player_guid);
            }
        }
        let mut reports = Vec::new();
        while !pending.is_empty() {
            for triggerer_guid in pending {
                if self
                    .world_state
                    .thing(triggerer_guid)
                    .is_some_and(|thing| thing.removed || thing.flags & THING_FLAG_REMOVE != 0)
                {
                    self.region_triggers_inside.remove(&triggerer_guid);
                    self.region_trigger_sectors.remove(&triggerer_guid);
                    continue;
                }
                let override_state =
                    player_override.filter(|(player_guid, _, _)| *player_guid == triggerer_guid);
                let position = override_state.map(|(_, position, _)| position).or_else(|| {
                    self.world_state
                        .thing(triggerer_guid)
                        .and_then(|thing| thing.position_bits)
                        .map(|bits| bits.map(f32::from_bits))
                });
                let Some(position) =
                    position.filter(|position| position.iter().all(|value| value.is_finite()))
                else {
                    continue;
                };
                let old_sector = self.region_trigger_sectors.get(&triggerer_guid).copied();
                let sector_index = override_state
                    .map(|(_, _, sector_index)| sector_index)
                    .or_else(|| collision.find_containing_sector_with_hint(position, old_sector));
                let Some(sector_index) = sector_index else {
                    continue;
                };
                reports.extend(self.activate_region_triggers_for_thing(
                    triggerer_guid,
                    position,
                    sector_index,
                ));
            }
            pending = std::mem::take(&mut self.region_trigger_dirty_things);
        }
        reports
    }

    pub(crate) fn nearest_exit_interaction(
        &self,
        position: [f32; 3],
        radius: f32,
    ) -> Option<InteractionHit> {
        self.nearest_interactions(position, radius)
            .into_iter()
            .find(|hit| hit.interactable.is_exit_like())
    }

    pub(crate) fn activate_region_interactable(
        &mut self,
        interactable: &Interactable,
        callback_name: &str,
        triggerer_guid: i32,
    ) -> InteractionReport {
        let session_index = interactable.session_index;
        let invocations = {
            let Some(session) = self.sessions.get_mut(session_index) else {
                return InteractionReport {
                    callback_name: callback_name.to_owned(),
                    invocations: 0,
                    new_world_commands: 0,
                    render_updates: Vec::new(),
                    sequence_events: Vec::new(),
                };
            };
            match callback_name {
                "entered" => session
                    .session
                    .entered(interactable.thing_handle, triggerer_guid)
                    .len(),
                "exited" => session
                    .session
                    .exited(interactable.thing_handle, triggerer_guid)
                    .len(),
                _ => 0,
            }
        };
        let effects = self.collect_post_callback_effects(session_index);
        InteractionReport {
            callback_name: callback_name.to_owned(),
            invocations,
            new_world_commands: effects.new_world_commands,
            render_updates: effects.render_updates,
            sequence_events: effects.sequence_events,
        }
    }

    /// Reaches the conversation lines that are due. Conversations move on after everything
    /// else in a frame, so one a script has just started, and whatever the script did before
    /// it (a party teleport), shows its first line in the very same frame.
    pub fn advance_conversations(&mut self) -> ScriptAdvanceReport {
        let mut report = ScriptAdvanceReport::default();
        self.advance_live_conversations(re_core::clock::now(), &mut report);
        report
    }

    /// Runs what the scripts' clocks call for this frame. `collision` is the level the actors
    /// they send about walk over.
    pub fn advance_timers(
        &mut self,
        collision: Option<&crate::WorldCollisionMesh>,
    ) -> ScriptAdvanceReport {
        let now = re_core::clock::now();
        let mut report = ScriptAdvanceReport::default();
        let touch_frame_token = self.game_touch_frame_token;
        self.game_touch_frame_token = self.game_touch_frame_token.wrapping_add(1);
        self.advance_proximity_triggers(touch_frame_token, &mut report);
        self.advance_expired_things(now, &mut report);
        self.advance_fading_bodies(now, &mut report);
        for session_index in 0..self.sessions.len() {
            let invocations = {
                let session = &mut self.sessions[session_index];
                let elapsed = now
                    .saturating_duration_since(session.last_timer_tick)
                    .as_millis()
                    .min(i32::MAX as u128) as i32;
                if elapsed <= 0 {
                    0
                } else {
                    // Only whole milliseconds are handed on; the rest of the frame is kept for
                    // the next one, so script timers keep pace with the world's clock.
                    session.last_timer_tick += std::time::Duration::from_millis(elapsed as u64);
                    session.session.advance_timers(elapsed).len()
                }
            };
            if invocations != 0 {
                report.invocations += invocations;
                let effects = self.collect_post_callback_effects(session_index);
                report.new_world_commands += effects.new_world_commands;
                report.render_updates.extend(effects.render_updates);
                report.sequence_events.extend(effects.sequence_events);
            }
        }
        let (pivot_updates, mut frame_arrivals) = self.advance_pivot_animations(now);
        report.render_updates.extend(pivot_updates);
        let (frame_updates, arrivals) = self.advance_frame_animations(now);
        report.render_updates.extend(frame_updates);
        frame_arrivals.extend(arrivals);
        let actor_move_arrivals = if let Some(motion_updates) = self.consume_world_move_stop() {
            report.world_move_stopped = true;
            report.actor_motion_updates.extend(motion_updates);
            Vec::new()
        } else {
            let (actor_move_updates, actor_move_arrivals) =
                self.advance_actor_move_animations(now, collision);
            report.render_updates.extend(actor_move_updates);
            actor_move_arrivals
        };
        self.advance_errands(now, collision, &mut report);
        for arrival in frame_arrivals {
            let invocations = {
                let Some(session) = self.sessions.get_mut(arrival.session_index) else {
                    continue;
                };
                session
                    .session
                    .arrived(arrival.thing_handle, arrival.frame_num)
                    .len()
            };
            if invocations == 0 {
                continue;
            }
            report.invocations += invocations;
            let effects = self.collect_post_callback_effects(arrival.session_index);
            report.new_world_commands += effects.new_world_commands;
            report.render_updates.extend(effects.render_updates);
            report.sequence_events.extend(effects.sequence_events);
        }
        for arrival in actor_move_arrivals {
            let invocations = {
                let Some(session) = self.sessions.get_mut(arrival.session_index) else {
                    continue;
                };
                session.session.arrived(arrival.thing_handle, -1).len()
            };
            if invocations == 0 {
                continue;
            }
            report.invocations += invocations;
            let effects = self.collect_post_callback_effects(arrival.session_index);
            report.new_world_commands += effects.new_world_commands;
            report.render_updates.extend(effects.render_updates);
            report.sequence_events.extend(effects.sequence_events);
        }
        report
            .actor_motion_updates
            .extend(self.sync_send_to_pos_locomotion());
        report
    }

    pub(crate) fn advance_proximity_triggers(
        &mut self,
        frame_token: u32,
        report: &mut ScriptAdvanceReport,
    ) {
        let trigger_guids = self
            .world_state
            .things
            .values()
            .filter(|thing| {
                thing.in_world
                    && thing.flags & THING_FLAG_PROXIMITYTRIGGER != 0
                    && proximity_scan_due(thing.guid, frame_token)
            })
            .map(|thing| thing.guid)
            .collect::<Vec<_>>();

        for trigger_guid in trigger_guids {
            let Some(thing_handle) = u32::try_from(trigger_guid).ok() else {
                continue;
            };
            let Some(session_index) = self.sessions.iter().position(|session| {
                !session
                    .session
                    .script_runtime
                    .host()
                    .script_callback_targets_for_thing(trigger_guid, "touched")
                    .is_empty()
            }) else {
                continue;
            };
            let Some(trigger_position) = self.thing_position(trigger_guid) else {
                continue;
            };
            let mut candidates = self
                .world_state
                .things
                .values()
                .filter_map(|candidate| {
                    let candidate_position = self.thing_position(candidate.guid)?;
                    let distance = self.proximity_query_result_distance(
                        trigger_guid,
                        trigger_position,
                        candidate.guid,
                        candidate_position,
                    )?;
                    Some((candidate.guid, distance))
                })
                .collect::<Vec<_>>();
            candidates.sort_by(|(_, left), (_, right)| left.total_cmp(right));

            for (toucher_guid, _) in candidates {
                let invocations = self.sessions[session_index]
                    .session
                    .touched(thing_handle, toucher_guid)
                    .len();
                if invocations != 0 {
                    report.invocations += invocations;
                    let effects = self.collect_post_callback_effects(session_index);
                    report.new_world_commands += effects.new_world_commands;
                    report.render_updates.extend(effects.render_updates);
                    report.sequence_events.extend(effects.sequence_events);
                }
                if !self.world_state.thing(trigger_guid).is_some_and(|thing| {
                    thing.in_world && thing.flags & THING_FLAG_PROXIMITYTRIGGER != 0
                }) {
                    break;
                }
            }
        }
    }

    /// Lets the scripts begin a loaded scene. What they do is shown with the scene's first
    /// state.
    pub fn begin_scene(&mut self) {
        let mut effects = ScriptEffects::default();
        for session_index in 0..self.sessions.len() {
            let session = &mut self.sessions[session_index].session;
            let client_guid = session.script_runtime.host().current_player_guid();
            if session.begin_scene(client_guid, 0).is_empty() {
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
        self.initial_render_updates.extend(effects.render_updates);
        self.initial_events.extend(effects.sequence_events);
    }

    pub fn end_scene(&mut self, exit_num: i32) -> ScriptEffects {
        let mut effects = ScriptEffects::default();
        for session_index in 0..self.sessions.len() {
            let invocations = {
                let Some(session) = self.sessions.get_mut(session_index) else {
                    continue;
                };
                let client_guid = session.session.script_runtime.host().current_player_guid();
                session.session.end_scene(client_guid, 0, exit_num).len()
            };
            if invocations == 0 {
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

    pub(crate) fn dispatch_exit_state_changed(
        &mut self,
        effects: &mut ScriptEffects,
        depth: usize,
    ) {
        if depth > 8 {
            return;
        }
        for session_index in 0..self.sessions.len() {
            let invocations = {
                let session = &mut self.sessions[session_index];
                session.session.exit_state_changed().len()
            };
            if invocations == 0 {
                continue;
            }
            effects
                .sequence_events
                .push(ScriptSequenceEvent::ExitStateChanged { invocations });
            effects
                .sequence_events
                .extend(self.sequence_events_for_recent_world_commands(session_index, &[]));
            effects
                .sequence_events
                .extend(self.auto_complete_recent_conversations_for_session(session_index));
            self.collect_new_world_command_effects(session_index, effects, depth);
        }
    }

    /// Tells every script of the scene that has `callback`, which takes nothing.
    pub(crate) fn dispatch_to_all(
        &mut self,
        callback: &str,
        effects: &mut ScriptEffects,
        depth: usize,
    ) {
        if depth > 8 {
            return;
        }
        for session_index in 0..self.sessions.len() {
            let session = &mut self.sessions[session_index].session;
            if session
                .invoke_all_callbacks_with_default_args(callback)
                .is_empty()
            {
                continue;
            }
            effects
                .sequence_events
                .extend(self.sequence_events_for_recent_world_commands(session_index, &[]));
            self.collect_new_world_command_effects(session_index, effects, depth);
        }
    }

    pub(crate) fn instantiate_spawned_template_script(
        &mut self,
        session_index: usize,
        thing_guid: i32,
    ) {
        let Some(thing_handle) = u32::try_from(thing_guid).ok() else {
            return;
        };
        let Some(class_name) = self.sessions.get(session_index).and_then(|session| {
            session
                .session
                .script_runtime
                .host()
                .thing_template_script_class_name(thing_guid)
        }) else {
            return;
        };
        if let Some(session) = self.sessions.get_mut(session_index) {
            let _ = session
                .session
                .instantiate_template_thing_script(&class_name, thing_handle);
        }
    }

    pub(crate) fn dispatch_thing_created(
        &mut self,
        source_session_index: usize,
        thing_guid: i32,
        effects: &mut ScriptEffects,
        depth: usize,
    ) {
        if depth > 8 {
            return;
        }
        let Some(thing_handle) = u32::try_from(thing_guid).ok() else {
            return;
        };
        let invocations = {
            let Some(session) = self.sessions.get_mut(source_session_index) else {
                return;
            };
            session.session.created(thing_handle).len()
        };
        if invocations == 0 {
            return;
        }
        effects
            .sequence_events
            .push(ScriptSequenceEvent::ThingCreated {
                thing_guid,
                invocations,
            });
        effects
            .sequence_events
            .extend(self.sequence_events_for_recent_world_commands(source_session_index, &[]));
        effects
            .sequence_events
            .extend(self.auto_complete_recent_conversations_for_session(source_session_index));
        self.collect_new_world_command_effects(source_session_index, effects, depth);
    }

    pub(crate) fn dispatch_thing_destroyed(
        &mut self,
        thing_guid: i32,
        destroyer_guid: i32,
        effects: &mut ScriptEffects,
        depth: usize,
    ) {
        if depth > 8 {
            return;
        }
        let Some(thing_handle) = u32::try_from(thing_guid).ok() else {
            return;
        };
        let owner_session_index = self.script_owner_session_index_for_thing(thing_guid);
        let session_indices =
            script_dispatch_session_indices(owner_session_index, self.sessions.len());
        for session_index in session_indices {
            let invocations = {
                let session = &mut self.sessions[session_index];
                let invocations = session
                    .session
                    .destroyed(thing_handle, destroyer_guid)
                    .len();
                session
                    .session
                    .deactivate_template_thing_scripts(thing_handle);
                invocations
            };
            if invocations == 0 {
                continue;
            }
            effects
                .sequence_events
                .push(ScriptSequenceEvent::ThingDestroyed {
                    thing_guid,
                    destroyer_guid,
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

    pub fn activate_teleporter(&mut self, teleporter_guid: i32, player_guid: i32) -> ScriptEffects {
        if teleporter_guid == 0 || player_guid == 0 || self.sessions.is_empty() {
            return ScriptEffects::default();
        }
        let Some(thing_handle) = u32::try_from(teleporter_guid).ok() else {
            return ScriptEffects::default();
        };
        for session_index in 0..self.sessions.len() {
            let has_template_click = self.sessions[session_index]
                .session
                .script_runtime
                .host()
                .script_callback_targets_for_thing(teleporter_guid, "clicked")
                .iter()
                .any(|target| target.class_name.eq_ignore_ascii_case("Teleporter"));
            if !has_template_click {
                continue;
            }
            let invocations = self.sessions[session_index]
                .session
                .clicked(thing_handle, player_guid);
            if !invocations.is_empty() {
                return self.collect_post_callback_effects(session_index);
            }
        }

        // Compatibility fallback for a runtime restored from state that predates
        // template-script persistence. havenPortal normally reaches this method
        // through Teleporter.clicked(III)V above.
        let outcome = {
            let host = self.sessions[0].session.script_runtime.host_mut();
            crate::CodexHost::call_native(
                host,
                crate::CodexNativeCall {
                    class_name: "CodexSequence",
                    method_name: "ActivateTeleporter",
                    descriptor: "(II)Z",
                    static_method: true,
                    args: &[
                        crate::CodexHostValue::Int(teleporter_guid),
                        crate::CodexHostValue::Int(player_guid),
                    ],
                },
            )
        };
        if outcome != crate::CodexNativeOutcome::Returned(crate::CodexHostValue::Boolean(true)) {
            return ScriptEffects::default();
        }
        self.collect_post_callback_effects(0)
    }

    pub(crate) fn dispatch_camera_path_ended(
        &mut self,
        source_session_index: usize,
        script_guid: i32,
        client_guid: i32,
        effects: &mut ScriptEffects,
        depth: usize,
    ) {
        if depth > 8 || script_guid == 0 {
            return;
        }
        let invocations = {
            let Some(session) = self.sessions.get_mut(source_session_index) else {
                return;
            };
            session.session.path_ended(script_guid, client_guid).len()
        };
        if invocations == 0 {
            return;
        }
        effects
            .sequence_events
            .push(ScriptSequenceEvent::CameraPathEnded {
                script_guid,
                client_guid,
                invocations,
            });
        effects
            .sequence_events
            .extend(self.sequence_events_for_recent_world_commands(source_session_index, &[]));
        effects
            .sequence_events
            .extend(self.auto_complete_recent_conversations_for_session(source_session_index));
        self.collect_new_world_command_effects(source_session_index, effects, depth);
    }

    pub(crate) fn dispatch_thing_triggered(
        &mut self,
        session_index: usize,
        thing_guid: i32,
        triggerer_guid: i32,
        trigger_id: i32,
        params: [u32; 4],
        effects: &mut ScriptEffects,
        depth: usize,
    ) {
        if depth > 8 || thing_guid == 0 {
            return;
        }
        let Some(thing_handle) = u32::try_from(thing_guid).ok() else {
            return;
        };
        let invocations = {
            let Some(session) = self.sessions.get_mut(session_index) else {
                return;
            };
            session
                .session
                .triggered(thing_handle, triggerer_guid, trigger_id, params)
                .len()
        };
        if invocations == 0 {
            return;
        }
        effects
            .sequence_events
            .push(ScriptSequenceEvent::ThingTriggered {
                thing_guid,
                triggerer_guid,
                trigger_id,
                params,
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

    pub fn dispatch_actor_unstill(
        &mut self,
        actor_guid: i32,
        effects: &mut ScriptEffects,
        depth: usize,
    ) {
        if depth > 8
            || !self
                .world_state
                .actor(actor_guid)
                .is_some_and(|actor| actor.still)
        {
            return;
        }
        let Some(actor_handle) = u32::try_from(actor_guid).ok() else {
            return;
        };
        self.world_state
            .apply_command(&crate::RuntimeWorldCommand::ActorSetStill {
                actor_guid,
                old_state: true,
                new_state: false,
            });
        self.seed_actor_still(actor_guid, false);
        effects.new_world_commands += 1;
        for session_index in 0..self.sessions.len() {
            let invocations = {
                let session = &mut self.sessions[session_index];
                session.session.actor_unstill(actor_handle).len()
            };
            if invocations == 0 {
                continue;
            }
            effects
                .sequence_events
                .push(ScriptSequenceEvent::ActorUnstill {
                    actor_guid,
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

    pub(crate) fn dispatch_actor_still(
        &mut self,
        actor_guid: i32,
        effects: &mut ScriptEffects,
        depth: usize,
    ) {
        if depth > 8 {
            return;
        }
        let Some(actor_handle) = u32::try_from(actor_guid).ok() else {
            return;
        };
        for session_index in 0..self.sessions.len() {
            let invocations = {
                let session = &mut self.sessions[session_index];
                session.session.actor_still(actor_handle).len()
            };
            if invocations == 0 {
                continue;
            }
            effects
                .sequence_events
                .push(ScriptSequenceEvent::ActorStill {
                    actor_guid,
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

    pub(crate) fn dispatch_actor_awakened(
        &mut self,
        actor_guid: i32,
        awakener_guid: i32,
        effects: &mut ScriptEffects,
        depth: usize,
    ) {
        if depth > 8 {
            return;
        }
        let Some(actor_handle) = u32::try_from(actor_guid).ok() else {
            return;
        };
        for session_index in 0..self.sessions.len() {
            let invocations = {
                let session = &mut self.sessions[session_index];
                session.session.awaken(actor_handle, awakener_guid).len()
            };
            if invocations == 0 {
                continue;
            }
            effects
                .sequence_events
                .push(ScriptSequenceEvent::ActorAwakened {
                    actor_guid,
                    awakener_guid,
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

    pub(crate) fn apply_new_world_commands_for_session(
        &mut self,
        session_index: usize,
    ) -> (Vec<crate::RuntimeWorldCommand>, Vec<ScriptRenderUpdate>) {
        let Some(session) = self.sessions.get(session_index) else {
            return (Vec::new(), Vec::new());
        };
        let commands = session.session.script_runtime.host().world_commands();
        let start = session.applied_world_command_count.min(commands.len());
        let initial_new_commands = commands[start..].to_vec();
        if initial_new_commands.is_empty() {
            return (Vec::new(), Vec::new());
        }

        // Frenzy removes the mutually-exclusive MESMERIZED/DAZED/AFRAID effects
        // before it switches AiState mode to FRENZIED. Queue those removals
        // through the same host command stream so their normal
        // ActorRemoveEffect/Ended lifecycle remains intact instead of mutating
        // world_state directly.
        let mut game_pre_commands = BTreeMap::<usize, Vec<crate::RuntimeWorldCommand>>::new();
        let frenzy_enters = initial_new_commands
            .iter()
            .enumerate()
            .filter_map(|(command_index, command)| match command {
                crate::RuntimeWorldCommand::ActorSetFrenzyState {
                    actor_guid,
                    old_state: false,
                    new_state: true,
                } => Some((command_index, *actor_guid)),
                _ => None,
            })
            .collect::<Vec<_>>();
        for (command_index, actor_guid) in frenzy_enters {
            let conflicting_effect_guids = self
                .sessions
                .get(session_index)
                .map(|session| {
                    let host = session.session.script_runtime.host();
                    [0x17, 0x1a, 0x19]
                        .into_iter()
                        .filter_map(|effect_type| {
                            host.actor_effect_guid_for_type(actor_guid, effect_type, 0)
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            if let Some(session) = self.sessions.get_mut(session_index) {
                let host = session.session.script_runtime.host_mut();
                for effect_guid in conflicting_effect_guids {
                    if host.queue_remove_actor_effect_by_guid(actor_guid, effect_guid) {
                        game_pre_commands.entry(command_index).or_default().push(
                            crate::RuntimeWorldCommand::ActorRemoveEffect {
                                actor_guid,
                                effect_guid,
                                effect_name: None,
                            },
                        );
                    }
                }
            }
        }

        // Normal application of DAZED and MESMERIZED removes lower-priority
        // mind effects inside the AI effect handler before the new effect's Started
        // callback is dispatched. AFRAID has no such replacement list.
        let mind_effect_enters = initial_new_commands
            .iter()
            .enumerate()
            .filter_map(|(command_index, command)| match command {
                crate::RuntimeWorldCommand::ActorAddEffect {
                    actor_guid,
                    effect_name,
                    creator_guid,
                    ..
                }
                | crate::RuntimeWorldCommand::ActorAddEffectValue {
                    actor_guid,
                    effect_name,
                    creator_guid,
                    ..
                } => Some((command_index, *actor_guid, *effect_name, *creator_guid)),
                _ => None,
            })
            .filter_map(|(command_index, actor_guid, effect_name, creator_guid)| {
                let effect_type = self.sessions.get(session_index).and_then(|session| {
                    session
                        .session
                        .script_runtime
                        .host()
                        .effect_type_for_name_handle(effect_name)
                });
                let Some((effect_type, 0)) = effect_type else {
                    return None;
                };
                (matches!(effect_type, 0x17 | 0x19 | 0x1a)
                    && self.effect_creator_is_actor_or_player(creator_guid)
                    && self.mind_effect_start_allowed(actor_guid, effect_type))
                .then_some((command_index, actor_guid, effect_type))
            })
            .collect::<Vec<_>>();
        for (command_index, actor_guid, effect_type) in mind_effect_enters {
            let conflicting_types: &[u32] = match effect_type {
                0x17 => &[0x1a, 0x19],
                0x1a => &[0x19],
                _ => &[],
            };
            if conflicting_types.is_empty() {
                continue;
            }
            let conflicting_effect_guids = self
                .sessions
                .get(session_index)
                .map(|session| {
                    let host = session.session.script_runtime.host();
                    conflicting_types
                        .iter()
                        .filter_map(|effect_type| {
                            host.actor_effect_guid_for_type(actor_guid, *effect_type, 0)
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            if let Some(session) = self.sessions.get_mut(session_index) {
                let host = session.session.script_runtime.host_mut();
                for effect_guid in conflicting_effect_guids {
                    if host.queue_remove_actor_effect_by_guid(actor_guid, effect_guid) {
                        game_pre_commands.entry(command_index).or_default().push(
                            crate::RuntimeWorldCommand::ActorRemoveEffect {
                                actor_guid,
                                effect_guid,
                                effect_name: None,
                            },
                        );
                    }
                }
            }
        }

        // Possession removes MESMERIZED/DAZED/AFRAID from the possessed target
        // before the Started callback for the new POSSESSING effect is
        // dispatched. Preserve that exact ordering while still recording the
        // removals in the host command stream, just like the FRENZY path above.
        let possessing_enters = initial_new_commands
            .iter()
            .enumerate()
            .filter_map(|(command_index, command)| match command {
                crate::RuntimeWorldCommand::ActorAddEffect {
                    actor_guid,
                    effect_name,
                    creator_guid,
                    ..
                }
                | crate::RuntimeWorldCommand::ActorAddEffectValue {
                    actor_guid,
                    effect_name,
                    creator_guid,
                    ..
                } => Some((command_index, *actor_guid, *effect_name, *creator_guid)),
                _ => None,
            })
            .filter_map(
                |(command_index, target_guid, effect_name, possessor_guid)| {
                    let effect_type = self.sessions.get(session_index).and_then(|session| {
                        session
                            .session
                            .script_runtime
                            .host()
                            .effect_type_for_name_handle(effect_name)
                    });
                    self.possessing_effect_start_allowed(target_guid, effect_type, possessor_guid)
                        .then_some((command_index, target_guid))
                },
            )
            .collect::<Vec<_>>();
        for (command_index, target_guid) in possessing_enters {
            let conflicting_effect_guids = self
                .sessions
                .get(session_index)
                .map(|session| {
                    let host = session.session.script_runtime.host();
                    [0x17, 0x1a, 0x19]
                        .into_iter()
                        .filter_map(|effect_type| {
                            host.actor_effect_guid_for_type(target_guid, effect_type, 0)
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            if let Some(session) = self.sessions.get_mut(session_index) {
                let host = session.session.script_runtime.host_mut();
                for effect_guid in conflicting_effect_guids {
                    if host.queue_remove_actor_effect_by_guid(target_guid, effect_guid) {
                        game_pre_commands.entry(command_index).or_default().push(
                            crate::RuntimeWorldCommand::ActorRemoveEffect {
                                actor_guid: target_guid,
                                effect_guid,
                                effect_name: None,
                            },
                        );
                    }
                }
            }
        }

        let Some(session) = self.sessions.get(session_index) else {
            return (Vec::new(), Vec::new());
        };
        let commands = session.session.script_runtime.host().world_commands();
        let command_count = commands.len();
        let mut new_commands = Vec::with_capacity(command_count.saturating_sub(start));
        for (command_index, command) in initial_new_commands.into_iter().enumerate() {
            if let Some(pre_commands) = game_pre_commands.remove(&command_index) {
                new_commands.extend(pre_commands);
            }
            new_commands.push(command);
        }
        if let Some(session) = self.sessions.get(session_index) {
            let mut effective_commands = Vec::with_capacity(new_commands.len().saturating_add(2));
            for command in new_commands {
                let teleport_commands =
                    party_teleport_transform_commands(&session.alternate_starts, &command);
                effective_commands.push(command);
                effective_commands.extend(teleport_commands);
            }
            new_commands = effective_commands;
        }

        let ai_effect_removals = self
            .sessions
            .get(session_index)
            .map(|session| {
                let host = session.session.script_runtime.host();
                new_commands
                    .iter()
                    .filter_map(|command| match command {
                        crate::RuntimeWorldCommand::ActorRemoveEffect {
                            actor_guid,
                            effect_guid,
                            effect_name,
                        } => Some((*actor_guid, *effect_guid, *effect_name)),
                        _ => None,
                    })
                    .flat_map(|(actor_guid, effect_guid, effect_name)| {
                        self.world_state
                            .actor(actor_guid)
                            .into_iter()
                            .flat_map(move |actor| actor.effects.iter())
                            .filter(move |effect| {
                                if effect_guid != 0 {
                                    effect.effect_guid == effect_guid
                                } else {
                                    effect.effect_name == effect_name
                                }
                            })
                            .filter_map(move |effect| {
                                host.effect_type_for_name_handle(effect.effect_name).map(
                                    |(effect_type, _)| {
                                        (actor_guid, effect.effect_guid, effect_type)
                                    },
                                )
                            })
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let effect_end_now = re_core::clock::now();
        let mut turns = Vec::new();
        for (actor_guid, effect_guid, effect_type) in ai_effect_removals {
            match effect_type {
                0x17 => self.restore_actor_from_mesmerized(actor_guid),
                0x19 => turns.extend(self.restore_actor_from_ai_effect(
                    actor_guid,
                    AI_MODE_RAW_AFRAID,
                    effect_end_now,
                )),
                0x1a => {
                    self.restore_actor_from_ai_effect(
                        actor_guid,
                        AI_MODE_RAW_DAZED,
                        effect_end_now,
                    );
                }
                0x1b => self.apply_pet_effect_ended(effect_guid, effect_end_now),
                0x1c => self.apply_possessing_effect_ended(effect_guid, effect_end_now),
                0x20 => self.apply_majesty_effect_ended_for_actor(actor_guid, effect_guid),
                _ => {}
            }
        }
        let removed_pet_masters = new_commands
            .iter()
            .filter_map(|command| match command {
                crate::RuntimeWorldCommand::ThingRemove { thing_guid } => Some(*thing_guid),
                _ => None,
            })
            .collect::<Vec<_>>();
        let destroy_now = re_core::clock::now();
        for master_guid in removed_pet_masters {
            self.destroy_pet_master(master_guid, destroy_now);
        }
        // An actor made just now starts as its template says before anything else happens to it.
        let made = self.sessions[session_index]
            .session
            .script_runtime
            .host()
            .actors_made_by(&new_commands);
        for (actor_guid, start) in &made {
            self.world_state.seed_actor_start(*actor_guid, start);
            for (index, session) in self.sessions.iter_mut().enumerate() {
                if index != session_index {
                    let host = session.session.script_runtime.host_mut();
                    host.seed_actor_start(*actor_guid, start);
                }
            }
            self.give_made_actor_ai(session_index, *actor_guid);
        }
        self.world_state.apply_commands(&new_commands);
        self.apply_script_session_world_command_side_effects(session_index, &new_commands);
        self.sync_actor_state_from_world_commands_from_session(session_index, &new_commands);
        let mut render_updates = turns;
        render_updates.extend(
            new_commands
                .iter()
                .filter_map(|command| self.render_update_for_world_command(session_index, command)),
        );
        if let Some(session) = self.sessions.get_mut(session_index) {
            session.applied_world_command_count = command_count;
        }
        (new_commands, render_updates)
    }

    pub fn sync_actor_state_from_world_commands(
        &mut self,
        commands: &[crate::RuntimeWorldCommand],
    ) {
        self.sync_actor_state_from_world_commands_inner(None, commands);
    }

    pub(crate) fn sync_actor_state_from_world_commands_from_session(
        &mut self,
        source_session_index: usize,
        commands: &[crate::RuntimeWorldCommand],
    ) {
        self.sync_actor_state_from_world_commands_inner(Some(source_session_index), commands);
    }

    pub(crate) fn sync_actor_state_from_world_commands_inner(
        &mut self,
        source_session_index: Option<usize>,
        commands: &[crate::RuntimeWorldCommand],
    ) {
        for command in commands {
            match *command {
                crate::RuntimeWorldCommand::ActorSetHealth {
                    actor_guid,
                    new_health_bits,
                    ..
                }
                | crate::RuntimeWorldCommand::ActorDamage {
                    actor_guid,
                    new_health_bits,
                    ..
                } => self.seed_actor_health_bits(actor_guid, new_health_bits),
                crate::RuntimeWorldCommand::ActorSetDisciplineLevel {
                    actor_guid,
                    discipline_name,
                    level,
                } => {
                    let name = self.resolve_optional_string_handle(discipline_name);
                    for session in &mut self.sessions {
                        if let Some(name) = &name {
                            session
                                .session
                                .script_runtime
                                .host_mut()
                                .set_actor_discipline_level(actor_guid, name, level);
                        }
                    }
                }
                crate::RuntimeWorldCommand::ActorSetDisciplineSlot {
                    actor_guid,
                    discipline_name,
                    slot,
                } => {
                    let name = self.resolve_optional_string_handle(discipline_name);
                    for session in &mut self.sessions {
                        if let Some(name) = &name {
                            session
                                .session
                                .script_runtime
                                .host_mut()
                                .set_actor_discipline_slot_named(actor_guid, name, slot);
                        }
                    }
                }
                crate::RuntimeWorldCommand::ActorSetStat {
                    actor_guid,
                    stat,
                    new_stat_bits,
                    ..
                } => {
                    for session in &mut self.sessions {
                        session
                            .session
                            .script_runtime
                            .host_mut()
                            .seed_actor_stat_bits(actor_guid, stat, new_stat_bits);
                    }
                }
                crate::RuntimeWorldCommand::ActorSetBaseStat {
                    actor_guid,
                    stat,
                    new_stat_bits,
                    ..
                } => {
                    for session in &mut self.sessions {
                        session
                            .session
                            .script_runtime
                            .host_mut()
                            .seed_actor_base_stat_bits(actor_guid, stat, new_stat_bits);
                    }
                }
                crate::RuntimeWorldCommand::ActorSetBaseSoak {
                    actor_guid,
                    soak_index,
                    new_soak_bits,
                    ..
                } => {
                    let mut soak = self
                        .world_state
                        .actor(actor_guid)
                        .map(|actor| actor.base_soak_bits)
                        .unwrap_or([0; 10]);
                    if let Ok(index) = usize::try_from(soak_index)
                        && let Some(value) = soak.get_mut(index)
                    {
                        *value = new_soak_bits;
                    }
                    for session in &mut self.sessions {
                        session
                            .session
                            .script_runtime
                            .host_mut()
                            .seed_actor_base_soak_bits(actor_guid, soak);
                    }
                }
                crate::RuntimeWorldCommand::PlayerSetName {
                    player_guid,
                    name: Some(name),
                } => {
                    let source = self.sessions.get(source_session_index.unwrap_or(0));
                    let name = source.and_then(|session| {
                        let host = session.session.script_runtime.host();
                        host.string_value(name).map(str::to_owned)
                    });
                    if let Some(name) = name {
                        self.seed_player_name(player_guid, &name);
                    }
                }
                crate::RuntimeWorldCommand::ActorSetFlags {
                    actor_guid,
                    new_flags,
                    flags2,
                    ..
                }
                | crate::RuntimeWorldCommand::ActorClearFlags {
                    actor_guid,
                    new_flags,
                    flags2,
                    ..
                } => {
                    self.seed_actor_flags(actor_guid, new_flags, flags2);
                    if !flags2 && new_flags & THING_AF_DEAD == 0 {
                        self.raise_body(actor_guid);
                    }
                }
                crate::RuntimeWorldCommand::ActorSetTarget {
                    actor_guid,
                    target_guid,
                } => self.seed_actor_target(actor_guid, target_guid),
                crate::RuntimeWorldCommand::ActorSetAiMode {
                    actor_guid,
                    new_mode,
                    ..
                } => self.seed_actor_ai_mode(actor_guid, Some(new_mode)),
                // Every script's host counts the same money.
                crate::RuntimeWorldCommand::ActorAddGold { actor_guid, .. } => {
                    let source = self.sessions.get(source_session_index.unwrap_or(0));
                    if let Some(gold) = source.map(|session| {
                        let host = session.session.script_runtime.host();
                        host.actor_gold(actor_guid)
                    }) {
                        for session in &mut self.sessions {
                            let host = session.session.script_runtime.host_mut();
                            host.seed_actor_gold(actor_guid, gold);
                        }
                    }
                }
                crate::RuntimeWorldCommand::ActorSetTeam { actor_guid, teams } => {
                    self.set_actor_teams(actor_guid, teams);
                }
                crate::RuntimeWorldCommand::ActorSetType {
                    actor_guid,
                    new_type,
                    ..
                } => {
                    if let Ok(archetype) = u8::try_from(new_type) {
                        for session in &mut self.sessions {
                            session
                                .session
                                .script_runtime
                                .host_mut()
                                .seed_actor_archetype(actor_guid, archetype);
                        }
                    }
                }
                crate::RuntimeWorldCommand::ActorActionAttack {
                    actor_guid,
                    target_guid,
                    attack_mode,
                    ..
                } => {
                    self.seed_actor_target(actor_guid, target_guid);
                    if let Ok(attack_mode) = u32::try_from(attack_mode) {
                        self.select_actor_weapon_attack_mode(actor_guid, attack_mode);
                    }
                }
                crate::RuntimeWorldCommand::ActorAddToInventory {
                    actor_guid,
                    item_guid,
                } => {
                    let placement = source_session_index
                        .and_then(|source_session_index| self.sessions.get(source_session_index))
                        .and_then(|session| {
                            session
                                .session
                                .script_runtime
                                .host()
                                .item_inventory_placement(item_guid)
                        });
                    if let Some(placement) = placement {
                        if let Some(thing) = self.world_state.things.get_mut(&item_guid) {
                            thing.item_inventory_slot_code = placement.slot_code;
                        }
                        for (session_index, session) in self.sessions.iter_mut().enumerate() {
                            if Some(session_index) == source_session_index {
                                continue;
                            }
                            session
                                .session
                                .script_runtime
                                .host_mut()
                                .seed_actor_inventory_item_placement(
                                    actor_guid, item_guid, placement,
                                );
                        }
                    } else {
                        self.seed_actor_inventory_item(actor_guid, item_guid);
                    }
                }
                crate::RuntimeWorldCommand::ActorHoldItem {
                    actor_guid,
                    item_guid,
                } => self.seed_actor_held_item(actor_guid, item_guid),
                crate::RuntimeWorldCommand::ActorRemoveFromInventory { item_guid, .. } => {
                    self.seed_remove_inventory_item(item_guid)
                }
                crate::RuntimeWorldCommand::ActorExpandEffect {
                    effect_guid,
                    duration,
                    append_duration,
                    ..
                } => {
                    let now = re_core::clock::now();
                    let game_time_ms = self.game_time_ms_at(now);
                    if let Some(runtime) = self.actor_effect_runtimes.get_mut(&effect_guid) {
                        if append_duration {
                            runtime.expiry_game_time_ms =
                                runtime.expiry_game_time_ms.wrapping_add(duration as u32);
                        } else {
                            runtime.expiry_game_time_ms =
                                game_time_ms.wrapping_add(duration as u32);
                        }
                    }
                }
                crate::RuntimeWorldCommand::ItemSetFlags {
                    item_guid,
                    new_flags,
                    changed_flags,
                    ..
                }
                | crate::RuntimeWorldCommand::ItemClearFlags {
                    item_guid,
                    new_flags,
                    changed_flags,
                    ..
                } => {
                    self.seed_item_flags(item_guid, new_flags);
                    if changed_flags & 0x2 != 0 {
                        let generation = self
                            .item_rollover_refresh_generation
                            .entry(item_guid)
                            .or_insert(0);
                        *generation = generation.wrapping_add(1);
                    }
                }
                crate::RuntimeWorldCommand::AiSetMainFlags { new_flags, .. }
                | crate::RuntimeWorldCommand::AiClearMainFlags { new_flags, .. } => {
                    self.seed_ai_main_flags(new_flags)
                }
                crate::RuntimeWorldCommand::ThingSpawn {
                    spawned_guid,
                    template_name,
                    owner_guid,
                    near_distance_bits,
                    near_flags,
                } => {
                    self.dynamic_things.insert(spawned_guid);
                    self.seed_thing_template_name(spawned_guid, template_name);
                    let source = self.sessions.get(source_session_index.unwrap_or(0));
                    let lifetime_ms = source.and_then(|session| {
                        let host = session.session.script_runtime.host();
                        host.thing_template_lifetime_ms(spawned_guid)
                    });
                    if let Some(lifetime_ms) = lifetime_ms {
                        self.limit_thing_life(spawned_guid, lifetime_ms);
                    }
                    let source = self.sessions.get(source_session_index.unwrap_or(0));
                    if let Some(item) = source.and_then(|session| {
                        let host = session.session.script_runtime.host();
                        host.item_template_state(spawned_guid)
                    }) {
                        self.world_state
                            .seed_item_template_state(spawned_guid, item);
                    }
                    // It first stands just as what made it does, wherever it goes next.
                    if let Some(position) = self.thing_position(owner_guid) {
                        let angles = self.thing_orientation(owner_guid).unwrap_or_default();
                        let place = super::save::origins::thing_matrix(position, angles);
                        self.first_places.insert(spawned_guid, place);
                        // What a scene placed is known by its frames alone, so a thing made
                        // there still has to be told where it is.
                        if self.thing_position(spawned_guid).is_none() {
                            self.seed_thing_position(spawned_guid, position);
                            self.seed_thing_orientation(spawned_guid, angles);
                        }
                    }
                    // An actor comes with the weapon its template made for it.
                    if let Some((weapon_guid, weapon_template)) = self
                        .sessions
                        .get(source_session_index.unwrap_or(0))
                        .and_then(|layer| {
                            layer
                                .session
                                .script_runtime
                                .host()
                                .actor_unarmed_weapon(spawned_guid)
                        })
                    {
                        self.world_state.seed_unarmed_weapon(
                            spawned_guid,
                            weapon_guid,
                            weapon_template,
                        );
                    }
                    if let (Some(distance_bits), Some(flags)) = (near_distance_bits, near_flags) {
                        self.pending_move_near.insert(
                            spawned_guid,
                            PendingMoveNear {
                                target_guid: owner_guid,
                                distance: f32::from_bits(distance_bits),
                                flags,
                            },
                        );
                    }
                }
                crate::RuntimeWorldCommand::ThingFireProjectileAtThing {
                    projectile_guid: spawned_guid,
                    template_name,
                    ..
                }
                | crate::RuntimeWorldCommand::ThingFireProjectileAtPos {
                    projectile_guid: spawned_guid,
                    template_name,
                    ..
                } => self.seed_thing_template_name(spawned_guid, template_name),
                crate::RuntimeWorldCommand::SequenceCreateTeleporter {
                    creator_guid,
                    out_guid,
                    ..
                } => {
                    self.pending_move_near.insert(
                        out_guid,
                        PendingMoveNear {
                            target_guid: creator_guid,
                            distance: 0.0,
                            flags: 3,
                        },
                    );
                }
                crate::RuntimeWorldCommand::ActorShapeShift {
                    actor_guid,
                    template_name,
                    ..
                } => self.seed_actor_shape_shift(actor_guid, template_name),
                crate::RuntimeWorldCommand::ActorEndShapeShift { actor_guid, .. } => {
                    self.seed_actor_shape_shift_ended(actor_guid)
                }
                crate::RuntimeWorldCommand::ActorOverrideWeapon { actor_guid, .. } => {
                    for session in &mut self.sessions {
                        session
                            .session
                            .script_runtime
                            .host_mut()
                            .seed_actor_override_weapon_started(actor_guid);
                    }
                }
                crate::RuntimeWorldCommand::ActorCancelOverrideWeapon { actor_guid } => {
                    for session in &mut self.sessions {
                        session
                            .session
                            .script_runtime
                            .host_mut()
                            .seed_actor_override_weapon_ended(actor_guid);
                    }
                }
                crate::RuntimeWorldCommand::ActorAddEffect {
                    actor_guid,
                    effect_guid,
                    effect_name,
                    ..
                }
                | crate::RuntimeWorldCommand::ActorAddEffectValue {
                    actor_guid,
                    effect_guid,
                    effect_name,
                    ..
                } => self.seed_actor_effect(actor_guid, effect_guid, effect_name),
                crate::RuntimeWorldCommand::ActorRemoveEffect {
                    actor_guid,
                    effect_guid,
                    effect_name,
                } => self.seed_actor_effect_removed(actor_guid, effect_guid, effect_name),
                crate::RuntimeWorldCommand::ActorSetFrenzyState {
                    actor_guid,
                    old_state,
                    new_state,
                } => self.apply_frenzy_state_transition(
                    actor_guid,
                    old_state,
                    new_state,
                    re_core::clock::now(),
                ),
                crate::RuntimeWorldCommand::ThingSetPosition {
                    thing_guid,
                    position_bits: Some(position_bits),
                    ..
                } => self.seed_thing_position(thing_guid, frame_position_from_bits(&position_bits)),
                crate::RuntimeWorldCommand::ThingSetOrientation {
                    thing_guid,
                    orientation_bits: Some(orientation_bits),
                    ..
                } => self.seed_thing_orientation(
                    thing_guid,
                    frame_position_from_bits(&orientation_bits),
                ),
                crate::RuntimeWorldCommand::ThingSetFlags {
                    thing_guid,
                    new_flags,
                    ..
                }
                | crate::RuntimeWorldCommand::ThingClearFlags {
                    thing_guid,
                    new_flags,
                    ..
                } => self.seed_thing_flags(thing_guid, new_flags),
                crate::RuntimeWorldCommand::ThingSetCollideType { thing_guid, .. }
                | crate::RuntimeWorldCommand::ThingSetCollideRadius { thing_guid, .. }
                | crate::RuntimeWorldCommand::ThingSetCollideHeight { thing_guid, .. } => {
                    if let Some((collide_type, radius_bits, height_bits)) =
                        self.world_state.thing(thing_guid).map(|thing| {
                            (
                                thing.collide_type,
                                thing.collide_radius_bits,
                                thing.collide_height_bits,
                            )
                        })
                    {
                        self.seed_thing_collision_profile(
                            thing_guid,
                            collide_type,
                            radius_bits,
                            height_bits,
                        );
                    }
                }
                crate::RuntimeWorldCommand::ThingRemove { thing_guid } => {
                    self.body_fade_times.remove(&thing_guid);
                }
                crate::RuntimeWorldCommand::ThingSetRenderFlags {
                    thing_guid,
                    new_flags,
                    ..
                }
                | crate::RuntimeWorldCommand::ThingClearRenderFlags {
                    thing_guid,
                    new_flags,
                    ..
                } => self.seed_thing_render_flags(thing_guid, new_flags),
                crate::RuntimeWorldCommand::ThingSetPhysicsFlags {
                    thing_guid,
                    new_flags,
                    ..
                }
                | crate::RuntimeWorldCommand::ThingClearPhysicsFlags {
                    thing_guid,
                    new_flags,
                    ..
                } => self.seed_thing_physics_flags(thing_guid, new_flags),
                crate::RuntimeWorldCommand::ThingSetMoveType {
                    thing_guid,
                    new_move_type,
                    ..
                } => self.seed_thing_move_type(thing_guid, new_move_type),
                crate::RuntimeWorldCommand::ThingSetExpireTime {
                    thing_guid,
                    new_expire_time,
                    ..
                } => self.seed_thing_expire_time(thing_guid, new_expire_time),
                crate::RuntimeWorldCommand::ThingSetVelocity {
                    thing_guid,
                    velocity_bits: Some(velocity_bits),
                    rotational: false,
                    ..
                } => self.seed_thing_velocity(thing_guid, velocity_bits.map(f32::from_bits)),
                crate::RuntimeWorldCommand::ThingSetVelocity {
                    thing_guid,
                    velocity_bits: Some(velocity_bits),
                    rotational: true,
                    ..
                } => self.seed_thing_rot_velocity_bits(thing_guid, velocity_bits),
                crate::RuntimeWorldCommand::ThingStop { thing_guid } => {
                    let projectile = self
                        .world_state
                        .thing(thing_guid)
                        .is_some_and(|thing| thing.kind == crate::RuntimeThingKind::Projectile);
                    if projectile {
                        self.seed_thing_velocity(thing_guid, [0.0; 3]);
                    }
                }
                _ => {}
            }
        }
    }

    pub fn render_update_for_world_command(
        &mut self,
        session_index: usize,
        command: &crate::RuntimeWorldCommand,
    ) -> Option<ScriptRenderUpdate> {
        if let Some(session) = self.sessions.get(session_index)
            && let Some(update) = hidden_render_update_for_world_command(session, command)
        {
            return Some(update);
        }
        match *command {
            crate::RuntimeWorldCommand::ThingMoveToFrame {
                thing_guid,
                frame_num,
                speed_bits,
                ..
            } => self.move_to_frame_render_update(
                session_index,
                thing_guid,
                frame_num,
                f32::from_bits(speed_bits),
            ),
            crate::RuntimeWorldCommand::ThingLookAtThing {
                thing_guid,
                target_guid,
            } => self.look_at_thing_render_update(thing_guid, target_guid),
            crate::RuntimeWorldCommand::ThingLookAtPos {
                thing_guid,
                position_bits: Some(position_bits),
                ..
            } => self.look_at_position_render_update(
                thing_guid,
                frame_position_from_bits(&position_bits),
            ),
            crate::RuntimeWorldCommand::ThingLookAtPos {
                position_bits: None,
                ..
            } => None,
            crate::RuntimeWorldCommand::ActorSendToPos {
                actor_guid,
                position_bits: Some(position_bits),
                speed_bits,
                ..
            } => self.start_actor_send_to_pos_render_update(
                session_index,
                actor_guid,
                frame_position_from_bits(&position_bits),
                f32::from_bits(speed_bits),
            ),
            crate::RuntimeWorldCommand::ActorSendToPos {
                actor_guid,
                position_bits: None,
                ..
            } => {
                if let Some(actor) = self.world_state.actors.get_mut(&actor_guid) {
                    actor.send_to_pos = None;
                }
                None
            }
            crate::RuntimeWorldCommand::ThingSpawn {
                owner_guid,
                spawned_guid,
                template_name,
                ..
            } => Some(ScriptRenderUpdate::ParticleThingSpawned {
                source_session_index: session_index,
                thing_guid: spawned_guid,
                owner_guid,
                template_name,
            }),
            crate::RuntimeWorldCommand::ThingFireProjectileAtThing {
                owner_guid,
                projectile_guid,
                template_name,
                target_guid,
                fire_offset_bits,
                ..
            } => Some(ScriptRenderUpdate::ScriptProjectileFired {
                source_session_index: session_index,
                projectile_guid,
                owner_guid,
                template_name,
                target_guid: Some(target_guid),
                target_position_bits: None,
                fire_offset_bits,
            }),
            crate::RuntimeWorldCommand::ThingFireProjectileAtPos {
                owner_guid,
                projectile_guid,
                template_name,
                target_position_bits,
                fire_offset_bits,
                ..
            } => Some(ScriptRenderUpdate::ScriptProjectileFired {
                source_session_index: session_index,
                projectile_guid,
                owner_guid,
                template_name,
                target_guid: None,
                target_position_bits,
                fire_offset_bits,
            }),
            crate::RuntimeWorldCommand::ThingSetEmitterEnabled {
                thing_guid,
                enabled,
            } => Some(ScriptRenderUpdate::ParticleEmitterEnabled {
                thing_guid,
                enabled,
            }),
            crate::RuntimeWorldCommand::ThingSetModel {
                thing_guid,
                model_name,
            } => Some(ScriptRenderUpdate::ModelSet {
                source_session_index: session_index,
                thing_guid,
                model_name,
                loaded: false,
            }),
            crate::RuntimeWorldCommand::PlayerSetHeadModel {
                player_guid,
                head_model_name,
            } => Some(ScriptRenderUpdate::PlayerHeadModelSet {
                source_session_index: session_index,
                player_guid,
                model_name: head_model_name,
            }),
            crate::RuntimeWorldCommand::ActorSetNoItemArmor {
                actor_guid,
                armor_template,
            } => Some(ScriptRenderUpdate::ActorNoItemArmorSet {
                source_session_index: session_index,
                actor_guid,
                armor_name: armor_template,
            }),
            crate::RuntimeWorldCommand::ActorOverrideWeapon { actor_guid, .. }
            | crate::RuntimeWorldCommand::ActorCancelOverrideWeapon { actor_guid } => {
                Some(ScriptRenderUpdate::ActorWeaponVariantSet { actor_guid })
            }
            crate::RuntimeWorldCommand::ActorEnableWeapon { actor_guid, .. } => {
                Some(ScriptRenderUpdate::ActorWeaponVisibilitySet { actor_guid })
            }
            crate::RuntimeWorldCommand::ActorEnableShield { actor_guid, .. } => {
                Some(ScriptRenderUpdate::ActorShieldVisibilitySet { actor_guid })
            }
            crate::RuntimeWorldCommand::ActorEnableArmor { actor_guid, .. } => {
                Some(ScriptRenderUpdate::ActorArmorVisibilitySet { actor_guid })
            }
            crate::RuntimeWorldCommand::ActorShapeShift {
                actor_guid,
                template_name,
                flags,
                ..
            } => Some(ScriptRenderUpdate::ActorShapeShiftSet {
                source_session_index: session_index,
                actor_guid,
                template_name,
                flags,
            }),
            crate::RuntimeWorldCommand::ActorEndShapeShift { actor_guid, .. } => {
                Some(ScriptRenderUpdate::ActorShapeShiftClear { actor_guid })
            }
            crate::RuntimeWorldCommand::ThingAttach {
                thing_guid: parent_guid,
                attach_guid: child_guid,
                attach_bone,
                offset_bits,
                flags,
                ..
            } => Some(ScriptRenderUpdate::ParticleAttached {
                child_guid,
                parent_guid,
                attach_bone,
                offset_bits,
                flags,
            }),
            crate::RuntimeWorldCommand::ThingDetach {
                thing_guid: parent_guid,
                detach_guid: child_guid,
                ..
            } => Some(ScriptRenderUpdate::ParticleDetached {
                child_guid,
                parent_guid,
            }),
            crate::RuntimeWorldCommand::ThingRemove { thing_guid } => {
                Some(ScriptRenderUpdate::ParticleThingRemoved { thing_guid })
            }
            crate::RuntimeWorldCommand::ActorActionCast {
                actor_guid,
                target_guid,
                source_item_guid,
                discipline_name,
                level,
                flags,
                cast_motion_mode,
                max_distance_bits,
                resource_stat,
                resource_cost_bits,
                resource_sufficient,
                recast_time_ms,
            } => Some(ScriptRenderUpdate::ActorCast {
                source_session_index: session_index,
                actor_guid,
                target_guid,
                source_item_guid,
                target_position_bits: None,
                discipline_name,
                level,
                flags,
                motion_mode: cast_motion_mode,
                max_distance_bits,
                resource_stat,
                resource_cost_bits,
                resource_sufficient,
                recast_time_ms,
            }),
            crate::RuntimeWorldCommand::ActorActionCastPos {
                actor_guid,
                position_bits,
                discipline_name,
                level,
                flags,
                cast_motion_mode,
                max_distance_bits,
                resource_stat,
                resource_cost_bits,
                resource_sufficient,
                recast_time_ms,
                ..
            } => Some(ScriptRenderUpdate::ActorCast {
                source_session_index: session_index,
                actor_guid,
                target_guid: 0,
                source_item_guid: 0,
                target_position_bits: position_bits,
                discipline_name,
                level,
                flags,
                motion_mode: cast_motion_mode,
                max_distance_bits,
                resource_stat,
                resource_cost_bits,
                resource_sufficient,
                recast_time_ms,
            }),
            crate::RuntimeWorldCommand::ThingSetPosition {
                thing_guid,
                position_bits: Some(position_bits),
                ..
            } => self.set_position_render_update(
                session_index,
                thing_guid,
                frame_position_from_bits(&position_bits),
            ),
            crate::RuntimeWorldCommand::ThingSetOrientation {
                thing_guid,
                orientation_bits: Some(orientation_bits),
                ..
            } => self.set_orientation_render_update(
                session_index,
                thing_guid,
                frame_position_from_bits(&orientation_bits),
            ),
            crate::RuntimeWorldCommand::ThingSetRenderFlags {
                thing_guid,
                new_flags,
                changed_flags,
                ..
            }
            | crate::RuntimeWorldCommand::ThingClearRenderFlags {
                thing_guid,
                new_flags,
                changed_flags,
                ..
            } if changed_flags & THING_RENDERFLAG_DONTRENDER != 0 => {
                Some(ScriptRenderUpdate::DynamicModelSetHidden {
                    thing_guid,
                    hidden: new_flags & THING_RENDERFLAG_DONTRENDER != 0,
                })
            }
            crate::RuntimeWorldCommand::ThingPlayMotionSetMode {
                thing_guid,
                motion_set_mode,
                motion,
                speed_bits,
            } => Some(ScriptRenderUpdate::ModelMotionSetMode {
                thing_guid,
                motion_set_mode,
                motion,
                speed_bits,
            }),
            crate::RuntimeWorldCommand::ThingRotatePivot {
                thing_guid,
                frame_num,
                duration_bits,
            } => self.start_rotate_pivot_render_update(
                session_index,
                thing_guid,
                frame_num,
                f32::from_bits(duration_bits),
            ),
            crate::RuntimeWorldCommand::ThingStop { thing_guid }
            | crate::RuntimeWorldCommand::ThingClearFrames { thing_guid, .. }
            | crate::RuntimeWorldCommand::ThingAllocateFrames { thing_guid, .. } => {
                if let Ok(thing_handle) = u32::try_from(thing_guid) {
                    let key = (session_index, thing_handle);
                    self.frame_animations.remove(&key);
                    self.pivot_animations.remove(&key);
                }
                if let Some(path) = self.paths.get_mut(&thing_guid) {
                    path.stop();
                }
                self.cancel_actor_move_animation(thing_guid);
                None
            }
            crate::RuntimeWorldCommand::ThingStopAction { thing_guid } => {
                Some(ScriptRenderUpdate::ModelActionStopped { thing_guid })
            }
            crate::RuntimeWorldCommand::ThingStopMotion { thing_guid } => {
                Some(ScriptRenderUpdate::ModelMotionStopped { thing_guid })
            }
            crate::RuntimeWorldCommand::ActorStopAction { actor_guid } => {
                self.cancel_actor_move_animation(actor_guid);
                Some(ScriptRenderUpdate::ActorActionStopped { actor_guid })
            }
            crate::RuntimeWorldCommand::ActorFeed {
                actor_guid,
                target_guid,
            } => Some(ScriptRenderUpdate::ActorFeed {
                actor_guid,
                target_guid,
            }),
            crate::RuntimeWorldCommand::ActorStopFeeding { actor_guid } => {
                Some(ScriptRenderUpdate::ActorStopFeeding { actor_guid })
            }
            crate::RuntimeWorldCommand::ThingSetAlpha {
                thing_guid,
                alpha_bits,
                ramp_time_bits,
            } => Some(ScriptRenderUpdate::ModelAlpha {
                thing_guid,
                alpha_bits,
                ramp_time_bits,
            }),
            crate::RuntimeWorldCommand::ThingSetScale {
                thing_guid,
                scale_bits,
                scale_array,
                scale_vector_bits,
                ramp_time_bits,
            } => {
                if scale_bits.is_none() && scale_vector_bits.is_none() {
                    return None;
                }
                Some(ScriptRenderUpdate::ModelScale {
                    thing_guid,
                    command: crate::RuntimeScaleState {
                        scale_bits,
                        scale_array,
                        scale_vector_bits,
                        ramp_time_bits,
                    },
                })
            }
            crate::RuntimeWorldCommand::ThingSetShell {
                thing_guid,
                material_name,
                flags,
                start_alpha_bits,
                end_alpha_bits,
                ramp_time_bits,
                ..
            } => Some(ScriptRenderUpdate::ModelShellSet {
                source_session_index: session_index,
                thing_guid,
                material_name,
                flags: flags as u32,
                start_alpha_bits,
                end_alpha_bits,
                ramp_time_bits,
            }),
            crate::RuntimeWorldCommand::ThingEndShell { thing_guid } => {
                Some(ScriptRenderUpdate::ModelShellClear { thing_guid })
            }
            _ => camera_screen_effect_command(command).map(|command| {
                ScriptRenderUpdate::CameraScreenEffect {
                    start_time_ms: self.game_time_ms_at(re_core::clock::now()),
                    command,
                }
            }),
        }
    }

    /// A colour that washes over the picture and away again.
    pub fn picture_flash(&self, color: u32, duration_seconds: f32) -> ScriptRenderUpdate {
        ScriptRenderUpdate::CameraScreenEffect {
            start_time_ms: self.game_time_ms_at(re_core::clock::now()),
            command: re_scene::CameraScreenEffectCommand::Flash {
                effect_guid: 0,
                initial: 0.0,
                target: 255.0,
                duration_seconds,
                color,
                bounce: true,
            },
        }
    }

    /// What `new_commands`, and everything else a session's scripts did since it was last
    /// asked, means to the rest of the game.
    pub(crate) fn sequence_events_for_recent_world_commands(
        &mut self,
        session_index: usize,
        new_commands: &[crate::RuntimeWorldCommand],
    ) -> Vec<ScriptSequenceEvent> {
        let Some(session) = self.sessions.get(session_index) else {
            return Vec::new();
        };
        let mut events = Vec::new();
        let (
            conversation_event_count,
            buy_sell_event_count,
            text_event_count,
            console_print_event_count,
        ) = {
            let host = session.session.script_runtime.host();
            events.extend(new_commands.iter().filter_map(|command| {
                match *command {
                    crate::RuntimeWorldCommand::TeleportPartyToConversation {
                        actor_guid,
                        entrance_num,
                    } => Some(ScriptSequenceEvent::PartyTeleport {
                        kind: crate::RuntimePartyTeleportKind::Conversation,
                        actor_guid,
                        entrance_num,
                    }),
                    crate::RuntimeWorldCommand::TeleportPartyToEntrance {
                        actor_guid,
                        entrance_num,
                    } => Some(ScriptSequenceEvent::PartyTeleport {
                        kind: crate::RuntimePartyTeleportKind::Entrance,
                        actor_guid,
                        entrance_num,
                    }),
                    crate::RuntimeWorldCommand::ThingStop { thing_guid } => {
                        Some(ScriptSequenceEvent::ActorOrdersDropped {
                            actor_guid: thing_guid,
                        })
                    }
                    crate::RuntimeWorldCommand::ActorStopAction { actor_guid } => {
                        Some(ScriptSequenceEvent::ActorOrdersDropped { actor_guid })
                    }
                    crate::RuntimeWorldCommand::SequenceChangeChronicle { chronicle_name } => {
                        Some(ScriptSequenceEvent::ChangeChronicle {
                            chronicle: chronicle_name
                                .and_then(|handle| host.string_value(handle).map(str::to_owned)),
                        })
                    }
                    crate::RuntimeWorldCommand::SequenceChangeScene { location, scene } => {
                        Some(ScriptSequenceEvent::ChangeScene {
                            location: location
                                .and_then(|handle| host.string_value(handle).map(str::to_owned)),
                            scene: scene
                                .and_then(|handle| host.string_value(handle).map(str::to_owned)),
                        })
                    }
                    crate::RuntimeWorldCommand::SequenceTakeExit {
                        exit_num,
                        actor_guid,
                    } => Some(ScriptSequenceEvent::TakeExit {
                        exit_num,
                        actor_guid,
                    }),
                    crate::RuntimeWorldCommand::SequenceJump {
                        location,
                        entrance_num,
                    } => Some(ScriptSequenceEvent::Jump {
                        location: location
                            .and_then(|handle| host.string_value(handle).map(str::to_owned)),
                        entrance_num,
                    }),
                    crate::RuntimeWorldCommand::SequenceAdvance { player_guid } => {
                        Some(ScriptSequenceEvent::Advance { player_guid })
                    }
                    crate::RuntimeWorldCommand::SequenceVault { client_guid } => {
                        Some(ScriptSequenceEvent::Vault { client_guid })
                    }
                    crate::RuntimeWorldCommand::SequenceSaveGame => {
                        Some(ScriptSequenceEvent::SaveGame)
                    }
                    crate::RuntimeWorldCommand::SequenceActivateTeleporter {
                        teleporter_guid,
                        paired_guid,
                        destination_location,
                        direction,
                        player_guid,
                    } => Some(ScriptSequenceEvent::TeleporterActivate {
                        teleporter_guid,
                        destination_guid: paired_guid,
                        destination_location,
                        direction,
                        player_guid,
                    }),
                    crate::RuntimeWorldCommand::ThingFoley { thing_guid, mode } => {
                        Some(ScriptSequenceEvent::ThingFoley { thing_guid, mode })
                    }
                    crate::RuntimeWorldCommand::SoundCreateAtThing {
                        sound_guid,
                        name,
                        min_dist_bits,
                        max_dist_bits,
                        volume,
                        flags,
                        thing_guid,
                        ..
                    } => Some(ScriptSequenceEvent::SoundCreateAtThing {
                        sound_guid,
                        name: name.and_then(|handle| host.string_value(handle).map(str::to_owned)),
                        min_dist_bits,
                        max_dist_bits,
                        volume,
                        flags,
                        thing_guid,
                    }),
                    crate::RuntimeWorldCommand::SoundCreateLocal {
                        sound_guid,
                        name,
                        volume,
                        pan,
                        flags,
                        client_guid,
                        ..
                    } => Some(ScriptSequenceEvent::SoundCreateLocal {
                        sound_guid,
                        name: name.and_then(|handle| host.string_value(handle).map(str::to_owned)),
                        volume,
                        pan,
                        flags,
                        client_guid,
                    }),
                    crate::RuntimeWorldCommand::SoundCreateAtPos {
                        sound_guid,
                        name,
                        min_dist_bits,
                        max_dist_bits,
                        volume,
                        pan,
                        flags,
                        position_bits,
                        ..
                    } => Some(ScriptSequenceEvent::SoundCreateAtPos {
                        sound_guid,
                        name: name.and_then(|handle| host.string_value(handle).map(str::to_owned)),
                        min_dist_bits,
                        max_dist_bits,
                        volume,
                        pan,
                        flags,
                        position_bits,
                    }),
                    crate::RuntimeWorldCommand::SoundPlayVoice {
                        source_guid,
                        voice_id,
                        volume,
                    } => Some(ScriptSequenceEvent::SoundPlayVoice {
                        source_guid,
                        voice_id: voice_id
                            .and_then(|handle| host.string_value(handle).map(str::to_owned)),
                        volume,
                    }),
                    crate::RuntimeWorldCommand::SoundStop { sound_guid } => {
                        Some(ScriptSequenceEvent::SoundStop { sound_guid })
                    }
                    crate::RuntimeWorldCommand::SoundStartMusic { name, volume } => {
                        Some(ScriptSequenceEvent::SoundStartMusic {
                            name: name
                                .and_then(|handle| host.string_value(handle).map(str::to_owned)),
                            volume,
                        })
                    }
                    crate::RuntimeWorldCommand::SoundStopMusic => {
                        Some(ScriptSequenceEvent::SoundStopMusic)
                    }
                    crate::RuntimeWorldCommand::SoundSetMusicVolume { volume } => {
                        Some(ScriptSequenceEvent::SoundSetMusicVolume { volume })
                    }
                    crate::RuntimeWorldCommand::SoundStartAmbient { name, volume } => {
                        Some(ScriptSequenceEvent::SoundStartAmbient {
                            name: name
                                .and_then(|handle| host.string_value(handle).map(str::to_owned)),
                            volume,
                        })
                    }
                    crate::RuntimeWorldCommand::SoundStopAmbient => {
                        Some(ScriptSequenceEvent::SoundStopAmbient)
                    }
                    crate::RuntimeWorldCommand::SoundSetAmbientVolume { volume } => {
                        Some(ScriptSequenceEvent::SoundSetAmbientVolume { volume })
                    }
                    _ => camera_sequence_event(session_index, host, command),
                }
            }));

            let conversation_start = session
                .applied_conversation_event_count
                .min(host.conversation_events().len());
            for event in &host.conversation_events()[conversation_start..] {
                if let crate::RuntimeConversationEvent::Execute {
                    script_guid,
                    conversation_name,
                    conversation_file,
                    flags,
                    starter_guid,
                    npc_guid,
                    ..
                } = *event
                {
                    events.push(ScriptSequenceEvent::ConversationExecute {
                        script_guid,
                        conversation_name: conversation_name
                            .and_then(|handle| host.string_value(handle).map(str::to_owned)),
                        conversation_file: conversation_file
                            .and_then(|handle| host.string_value(handle).map(str::to_owned)),
                        flags,
                        starter_guid,
                        npc_guid,
                    });
                }
            }

            let buy_sell_start = session
                .applied_buy_sell_event_count
                .min(host.buy_sell_events().len());
            for event in &host.buy_sell_events()[buy_sell_start..] {
                match *event {
                    crate::RuntimeBuySellEvent::Execute {
                        script_guid,
                        thing_guid,
                        shopper_guid,
                        flags,
                    } => events.push(ScriptSequenceEvent::BuySellExecute {
                        source_session_index: session_index,
                        script_guid,
                        thing_guid,
                        shopper_guid,
                        flags,
                    }),
                    crate::RuntimeBuySellEvent::Add {
                        script_guid,
                        filename,
                        thing_guid,
                        description_id,
                        flags,
                        buy_rate_bits,
                        sell_rate_bits,
                        sell_flags,
                    } => events.push(ScriptSequenceEvent::BuySellAdd {
                        script_guid,
                        filename: filename
                            .and_then(|handle| host.string_value(handle).map(str::to_owned)),
                        thing_guid,
                        description_id: description_id
                            .and_then(|handle| host.string_value(handle).map(str::to_owned)),
                        flags,
                        buy_rate_bits,
                        sell_rate_bits,
                        sell_flags,
                    }),
                    crate::RuntimeBuySellEvent::Begin { script_guid, flags } => {
                        events.push(ScriptSequenceEvent::BuySellBegin { script_guid, flags });
                    }
                    crate::RuntimeBuySellEvent::End { script_guid, flags } => {
                        events.push(ScriptSequenceEvent::BuySellEnd { script_guid, flags });
                    }
                }
            }

            let text_start = session
                .applied_text_event_count
                .min(host.text_events().len());
            for event in &host.text_events()[text_start..] {
                events.push(ScriptSequenceEvent::Text {
                    script_guid: event.script_guid,
                    owner_guid: event.owner_guid,
                    thing_guid: event.thing_guid,
                    text_name: event
                        .text_name
                        .and_then(|handle| host.string_value(handle).map(str::to_owned)),
                });
            }

            let console_start = session
                .applied_console_print_event_count
                .min(host.console_print_events().len());
            for event in &host.console_print_events()[console_start..] {
                events.push(ScriptSequenceEvent::ConsolePrint {
                    operation: event.operation,
                    argument: match event.operation {
                        crate::ConsoleOperation::Format(h) => {
                            host.string_value(h).map(str::to_owned)
                        }
                        _ => None,
                    },
                    localized: event.localized,
                    client_guid: event.client_guid,
                    flags: event.flags,
                    message: event
                        .message
                        .and_then(|handle| host.string_value(handle).map(str::to_owned)),
                    color: event.color,
                });
            }

            (
                host.conversation_events().len(),
                host.buy_sell_events().len(),
                host.text_events().len(),
                host.console_print_events().len(),
            )
        };

        if let Some(session) = self.sessions.get_mut(session_index) {
            session.applied_conversation_event_count = conversation_event_count;
            session.applied_buy_sell_event_count = buy_sell_event_count;
            session.applied_text_event_count = text_event_count;
            session.applied_console_print_event_count = console_print_event_count;
        }
        events
    }
}

/// What a script's camera command puts over the picture, if anything.
pub(crate) fn camera_screen_effect_command(
    command: &crate::RuntimeWorldCommand,
) -> Option<re_scene::CameraScreenEffectCommand> {
    match *command {
        crate::RuntimeWorldCommand::CameraFade {
            fade_guid,
            initial_bits,
            target_bits,
            fade_time_bits,
            bounce,
            ..
        } => Some(re_scene::CameraScreenEffectCommand::Fade {
            effect_guid: fade_guid,
            initial: f32::from_bits(initial_bits),
            target: f32::from_bits(target_bits),
            duration_seconds: f32::from_bits(fade_time_bits),
            bounce,
        }),
        crate::RuntimeWorldCommand::CameraFlash {
            flash_guid,
            initial_bits,
            target_bits,
            fade_time_bits,
            color,
            bounce,
            ..
        } => Some(re_scene::CameraScreenEffectCommand::Flash {
            effect_guid: flash_guid,
            initial: f32::from_bits(initial_bits),
            target: f32::from_bits(target_bits),
            duration_seconds: f32::from_bits(fade_time_bits),
            color: color as u32,
            bounce,
        }),
        crate::RuntimeWorldCommand::CameraFilter {
            filter_guid,
            filter_time_bits,
            color,
            ..
        } => Some(re_scene::CameraScreenEffectCommand::Filter {
            effect_guid: filter_guid,
            duration_seconds: f32::from_bits(filter_time_bits),
            color: color as u32,
        }),
        crate::RuntimeWorldCommand::CameraClearAllEffects { .. } => {
            Some(re_scene::CameraScreenEffectCommand::Clear)
        }

        _ => None,
    }
}

/// What a script's command does to the camera itself: a path, a cutscene, a shot or letting go.
pub(crate) fn camera_sequence_event(
    session_index: usize,
    host: &crate::RuntimeCodexHost,
    command: &crate::RuntimeWorldCommand,
) -> Option<ScriptSequenceEvent> {
    match *command {
        crate::RuntimeWorldCommand::CameraPlayPath {
            client_guid,
            script_guid,
            path_name,
            speed_bits,
        } => Some(ScriptSequenceEvent::CameraPathStarted {
            source_session_index: session_index,
            client_guid,
            script_guid,
            path_name: path_name.and_then(|handle| host.string_value(handle).map(str::to_owned)),
            speed_bits,
        }),
        crate::RuntimeWorldCommand::CameraRelease { client_guid } => {
            Some(ScriptSequenceEvent::CameraReleased { client_guid })
        }
        crate::RuntimeWorldCommand::CameraHold { .. } => Some(ScriptSequenceEvent::CameraHeld),
        crate::RuntimeWorldCommand::CameraSetupCutscene {
            client_guid,
            target0_guid,
            target1_guid,
        } => Some(ScriptSequenceEvent::CameraCutsceneSetup {
            client_guid,
            target0_guid,
            target1_guid,
        }),
        crate::RuntimeWorldCommand::CameraSetShot {
            client_guid,
            shot,
            angle,
            distance,
            side,
            lerp_time_bits,
        } => Some(ScriptSequenceEvent::CameraShotSet {
            client_guid,
            shot,
            angle,
            distance,
            side,
            // The move time is given in seconds and kept in whole milliseconds,
            // cut toward zero.
            lerp_ms: (f32::from_bits(lerp_time_bits) * 1000.0) as i32,
        }),

        _ => None,
    }
}
