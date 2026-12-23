//! Pedestrian wandering and interest points.

use super::*;

pub(crate) fn pedwander_decision(
    interest_points: &[re_scene::RenderSceneInterestPointPlan],
    interest_num: i32,
    actor_position: [f32; 3],
    wander_radius: f32,
    mind_flags: u32,
    random: &mut re_core::rng::Random,
) -> (Option<[f32; 3]>, Duration) {
    if interest_num >= 0 {
        if let Some(start) = interest_points
            .iter()
            .position(|point| point.interest_num == interest_num)
        {
            let count = interest_points[start..]
                .iter()
                .take_while(|point| point.interest_num == interest_num)
                .count();
            if count != 0 {
                let index = ((random.next_unit() * count as f32) as usize).min(count - 1);
                let destination = interest_points[start + index].position;
                if wander_radius != 0.0
                    && wander_radius
                        < glam::Vec3::from_array(actor_position)
                            .distance(glam::Vec3::from_array(destination))
                {
                    return (None, Duration::from_millis(500));
                }
                return (
                    Some(destination),
                    pedwander_decision_delay(mind_flags, random),
                );
            }
        }
    }
    (None, pedwander_decision_delay(mind_flags, random))
}

pub(crate) fn pedwander_decision_delay(
    mind_flags: u32,
    random: &mut re_core::rng::Random,
) -> Duration {
    let random_span_ms = if mind_flags & 0x1000 != 0 {
        1000.0
    } else {
        5000.0
    };
    let random_ms = (random.next_unit() * random_span_ms) as u64;
    Duration::from_millis(1000 + random_ms)
}

pub(crate) fn pedfly_decision(
    interest_points: &[re_scene::RenderSceneInterestPointPlan],
    interest_num: i32,
    actor_position: [f32; 3],
    collision: Option<&crate::WorldCollisionMesh>,
    random: &mut re_core::rng::Random,
) -> (Option<[f32; 3]>, Duration) {
    if interest_num >= 0 {
        if let Some(start) = interest_points
            .iter()
            .position(|point| point.interest_num == interest_num)
        {
            let count = interest_points[start..]
                .iter()
                .take_while(|point| point.interest_num == interest_num)
                .count();
            if count != 0 {
                let index = ((random.next_unit() * count as f32) as usize).min(count - 1);
                let point = interest_points[start + index];
                let mut source = actor_position;
                source[2] += 50.0;
                let mut destination = point.position;
                destination[2] += 50.0;
                let max_distance = glam::Vec3::from_array(destination)
                    .distance(glam::Vec3::from_array(source))
                    * 0.97500002;
                let corridor_clear = collision.is_some_and(|collision| {
                    let source_sector = collision.find_containing_sector_with_hint(source, None);
                    let destination_sector = collision
                        .find_containing_sector_with_hint(destination, Some(point.sector_index));
                    match (source_sector, destination_sector) {
                        (Some(source_sector), Some(destination_sector)) => {
                            collision.can_ray_pass_through_sector(
                                source,
                                source_sector,
                                destination,
                                max_distance,
                            ) || collision.can_ray_pass_through_sector(
                                destination,
                                destination_sector,
                                source,
                                max_distance,
                            )
                        }
                        _ => false,
                    }
                });
                if !corridor_clear {
                    return (None, Duration::from_millis(500));
                }
                return (Some(point.position), pedfly_decision_delay(random));
            }
        }
    }
    (None, pedfly_decision_delay(random))
}

pub(crate) fn pedfly_decision_delay(random: &mut re_core::rng::Random) -> Duration {
    Duration::from_millis(1000 + (random.next_unit() * 15000.0) as u64)
}

impl GameRuntime {
    pub(crate) fn pedwander_enabled(&self) -> bool {
        self.ai_main_flags() & AIMAIN_FLAG_NOPEDWANDER == 0
    }

    pub(crate) fn pedfly_enabled(&self) -> bool {
        self.ai_main_flags() & AIMAIN_FLAG_NOPEDFLY == 0
    }

    pub fn advance_pedwander_locomotion(
        &mut self,
        dt: f32,
        collision: Option<&crate::WorldCollisionMesh>,
    ) -> ChaseTick {
        let now = re_core::clock::now();
        let actor_guids = self
            .world_state
            .actors
            .values()
            .filter(|actor| actor.ai_mode_raw == Some(AI_MODE_RAW_PEDWANDER))
            .map(|actor| actor.guid)
            .collect::<BTreeSet<_>>();
        if !self.pedwander_enabled() {
            for actor_guid in &actor_guids {
                self.actor_pedwander_destinations.remove(actor_guid);
                self.actor_nav_paths.remove(actor_guid);
                self.actor_next_pedwander_at
                    .insert(*actor_guid, now + Duration::from_millis(1000));
            }
            let previous = std::mem::take(&mut self.pedwander_locomotion);
            let motion_updates = self.sync_chase_locomotion(&previous, &BTreeSet::new());
            return ChaseTick {
                render_updates: Vec::new(),
                motion_updates,
            };
        }
        self.actor_pedwander_destinations
            .retain(|actor_guid, _| actor_guids.contains(actor_guid));
        self.actor_next_pedwander_at
            .retain(|actor_guid, _| actor_guids.contains(actor_guid));

        let mut updates = Vec::new();
        let mut moving_actors = BTreeSet::new();
        let mut running_actors = BTreeSet::new();

        for actor_guid in actor_guids {
            let Some(profile) = self.actor_ai_profiles.get(&actor_guid).cloned() else {
                continue;
            };
            let Some((session_index, thing_handle, thing_index, actor_position)) =
                self.actor_render_position(actor_guid)
            else {
                continue;
            };

            let decision_due = self
                .actor_next_pedwander_at
                .get(&actor_guid)
                .is_none_or(|next| now >= *next);
            if decision_due && self.ai_dispatch_update_allowed_in_world(actor_guid, collision) {
                // One still walking or busy goes nowhere else and weighs it again later.
                let walks = self.actor_pedwander_destinations.contains_key(&actor_guid);
                let interest_num = if walks || self.actor_is_busy(actor_guid, now) {
                    -1
                } else {
                    profile.interest_num
                };
                let (destination, delay) = self.game_random.with_mut(|random| {
                    pedwander_decision(
                        &self.interest_points,
                        interest_num,
                        actor_position,
                        profile.wander_radius,
                        profile.mind_flags,
                        random,
                    )
                });
                let destination = destination.and_then(|destination| {
                    self.walk_order_goal(actor_guid, destination, collision)
                });
                if let Some(destination) = destination {
                    self.actor_pedwander_destinations
                        .insert(actor_guid, destination);
                }
                self.actor_next_pedwander_at.insert(actor_guid, now + delay);
            }

            let Some(destination) = self.actor_pedwander_destinations.get(&actor_guid).copied()
            else {
                continue;
            };
            let delta =
                glam::Vec3::from_array(destination) - glam::Vec3::from_array(actor_position);
            let planar_distance = glam::Vec2::new(delta.x, delta.y).length();
            if !planar_distance.is_finite() || planar_distance <= 1.0 {
                // The next AI update deadline is left intact after the move completes,
                // so the pedestrian stands until that scheduled decision fires.
                self.actor_pedwander_destinations.remove(&actor_guid);
                self.actor_nav_paths.remove(&actor_guid);
                continue;
            }
            let run = profile.mind_flags & 0x1000 != 0;
            let base_speed = if run {
                profile.run_speed
            } else {
                profile.walk_speed
            };
            let speed = base_speed * self.actor_move_speed_multiplier(actor_guid);
            let step = (speed.max(0.0) * dt).min(planar_distance);
            if step <= 0.0 {
                continue;
            }
            let direction = glam::Vec2::new(delta.x, delta.y) / planar_distance;
            let desired_to = [
                actor_position[0] + direction.x * step,
                actor_position[1] + direction.y * step,
                actor_position[2],
            ];
            let to = self.resolve_actor_ground_move(
                actor_guid,
                actor_position,
                desired_to,
                destination,
                collision,
            );
            if interaction_distance(actor_position, to) <= 0.0001 {
                continue;
            }

            if let Some(orientation) = look_at_orientation_from_positions(actor_position, to) {
                let key = (session_index, thing_handle);
                let from_orientation = self
                    .render_orientations
                    .get(&key)
                    .copied()
                    .or_else(|| {
                        self.sessions
                            .get(session_index)
                            .and_then(|session| session.frame_aux_vectors.get(&thing_handle))
                            .and_then(|orientations| orientations.first().copied())
                    })
                    .unwrap_or([0.0; 3]);
                let rotation_degrees = [
                    angle_delta_degrees(from_orientation[0], orientation[0]),
                    angle_delta_degrees(from_orientation[1], orientation[1]),
                    angle_delta_degrees(from_orientation[2], orientation[2]),
                ];
                self.render_orientations.insert(key, orientation);
                self.seed_thing_orientation(actor_guid, orientation);
                if rotation_degrees.iter().any(|value| value.abs() > 0.0001) {
                    updates.push(ScriptRenderUpdate::RotatePivot {
                        thing_index,
                        thing_handle,
                        pivot: actor_position,
                        rotation_degrees,
                    });
                }
            }

            moving_actors.insert(actor_guid);
            if run {
                running_actors.insert(actor_guid);
            }
            self.render_positions
                .insert((session_index, thing_handle), to);
            self.seed_thing_position(actor_guid, to);
            updates.push(ScriptRenderUpdate::Translate {
                thing_index,
                thing_handle,
                from: actor_position,
                to,
            });
        }

        let previous = std::mem::take(&mut self.pedwander_locomotion);
        let motion_updates =
            self.sync_npc_chase_locomotion(&previous, &moving_actors, &running_actors);
        self.pedwander_locomotion = moving_actors;
        ChaseTick {
            render_updates: updates,
            motion_updates,
        }
    }

    pub fn advance_pedfly_locomotion(
        &mut self,
        dt: f32,
        collision: Option<&crate::WorldCollisionMesh>,
    ) -> ChaseTick {
        let now = re_core::clock::now();
        let actor_guids = self
            .world_state
            .actors
            .values()
            .filter(|actor| actor.ai_mode_raw == Some(AI_MODE_RAW_PEDFLY))
            .map(|actor| actor.guid)
            .collect::<BTreeSet<_>>();
        if !self.pedfly_enabled() {
            for actor_guid in &actor_guids {
                self.actor_pedfly_destinations.remove(actor_guid);
                self.actor_next_pedfly_at
                    .insert(*actor_guid, now + Duration::from_millis(1000));
            }
            let previous = std::mem::take(&mut self.pedfly_locomotion);
            let motion_updates = self.sync_chase_locomotion(&previous, &BTreeSet::new());
            return ChaseTick {
                render_updates: Vec::new(),
                motion_updates,
            };
        }
        self.actor_pedfly_destinations
            .retain(|actor_guid, _| actor_guids.contains(actor_guid));
        self.actor_next_pedfly_at
            .retain(|actor_guid, _| actor_guids.contains(actor_guid));

        let mut updates = Vec::new();
        let mut moving_actors = BTreeSet::new();
        for actor_guid in actor_guids {
            let Some(profile) = self.actor_ai_profiles.get(&actor_guid).cloned() else {
                continue;
            };
            let Some((session_index, thing_handle, thing_index, actor_position)) =
                self.actor_render_position(actor_guid)
            else {
                continue;
            };

            let decision_due = self
                .actor_next_pedfly_at
                .get(&actor_guid)
                .is_none_or(|next| now >= *next);
            if decision_due && self.ai_dispatch_update_allowed_in_world(actor_guid, collision) {
                let flies = self.actor_pedfly_destinations.contains_key(&actor_guid);
                let interest_num = if flies || self.actor_is_busy(actor_guid, now) {
                    -1
                } else {
                    profile.interest_num
                };
                let (destination, delay) = self.game_random.with_mut(|random| {
                    pedfly_decision(
                        &self.interest_points,
                        interest_num,
                        actor_position,
                        collision,
                        random,
                    )
                });
                if let Some(destination) = destination {
                    self.actor_pedfly_destinations
                        .insert(actor_guid, destination);
                }
                self.actor_next_pedfly_at.insert(actor_guid, now + delay);
            }

            let Some(destination) = self.actor_pedfly_destinations.get(&actor_guid).copied() else {
                continue;
            };
            let from = glam::Vec3::from_array(actor_position);
            let delta = glam::Vec3::from_array(destination) - from;
            let distance = delta.length();
            if !distance.is_finite() || distance <= 1.0 {
                self.actor_pedfly_destinations.remove(&actor_guid);
                continue;
            }
            let step = (profile.run_speed * dt).min(distance);
            if !step.is_finite() || step <= 0.0 {
                continue;
            }
            let to = (from + delta / distance * step).to_array();
            if let Some(orientation) = look_at_orientation_from_positions(actor_position, to) {
                let key = (session_index, thing_handle);
                let from_orientation = self
                    .render_orientations
                    .get(&key)
                    .copied()
                    .or_else(|| {
                        self.sessions
                            .get(session_index)
                            .and_then(|session| session.frame_aux_vectors.get(&thing_handle))
                            .and_then(|orientations| orientations.first().copied())
                    })
                    .unwrap_or([0.0; 3]);
                let rotation_degrees = [
                    angle_delta_degrees(from_orientation[0], orientation[0]),
                    angle_delta_degrees(from_orientation[1], orientation[1]),
                    angle_delta_degrees(from_orientation[2], orientation[2]),
                ];
                self.render_orientations.insert(key, orientation);
                self.seed_thing_orientation(actor_guid, orientation);
                if rotation_degrees.iter().any(|value| value.abs() > 0.0001) {
                    updates.push(ScriptRenderUpdate::RotatePivot {
                        thing_index,
                        thing_handle,
                        pivot: actor_position,
                        rotation_degrees,
                    });
                }
            }
            moving_actors.insert(actor_guid);
            self.render_positions
                .insert((session_index, thing_handle), to);
            self.seed_thing_position(actor_guid, to);
            updates.push(ScriptRenderUpdate::Translate {
                thing_index,
                thing_handle,
                from: actor_position,
                to,
            });
        }

        let previous = std::mem::take(&mut self.pedfly_locomotion);
        let motion_updates = self.sync_chase_locomotion(&previous, &moving_actors);
        self.pedfly_locomotion = moving_actors;
        ChaseTick {
            render_updates: updates,
            motion_updates,
        }
    }
}
