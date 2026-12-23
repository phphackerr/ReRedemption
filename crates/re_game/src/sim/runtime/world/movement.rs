//! Movement, navigation and transforms.

use super::paths::path_duration_ms;
use super::*;

impl GameRuntime {
    /// How far along its way something flying meets a thing.
    pub(crate) fn flight_distance_to_thing(
        &self,
        flight: ScreenRay,
        target_guid: i32,
        position: [f32; 3],
    ) -> Option<f32> {
        let thing = self.world_state.thing(target_guid)?;
        if thing.flags & THING_FLAG_DISABLECOLLIDE != 0 {
            return None;
        }
        let place = glam::Vec3::from_array(position);
        let radius = f32::from_bits(thing.collide_radius_bits);
        let height = f32::from_bits(thing.collide_height_bits);
        let ScreenRay {
            origin,
            direction,
            max_distance,
        } = flight;
        match thing.collide_type {
            THING_COLLIDE_SPHERE => {
                flight_meets_sphere(origin, direction, max_distance, place, radius)
            }
            THING_COLLIDE_CYL => {
                flight_meets_cylinder(origin, direction, max_distance, place, radius, height)
            }
            _ => self.ray_distance_to_runtime_thing(flight, target_guid, position),
        }
    }

    pub fn ray_distance_to_runtime_thing(
        &self,
        screen_ray: ScreenRay,
        target_guid: i32,
        position: [f32; 3],
    ) -> Option<f32> {
        let thing = self.world_state.thing(target_guid)?;
        // Collision skips THING_FLAG_DISABLECOLLIDE before dispatching to
        // sphere/cylinder/bbox intersection while preserving the base collide type.
        if thing.flags & THING_FLAG_DISABLECOLLIDE != 0 {
            return None;
        }
        let max_distance = screen_ray.max_distance;
        let radius = f32::from_bits(thing.collide_radius_bits);
        let height = f32::from_bits(thing.collide_height_bits);
        match thing.collide_type {
            THING_COLLIDE_NONE => None,
            THING_COLLIDE_SPHERE if radius.is_finite() && radius >= 0.0 => ray_hits_sphere(
                screen_ray.origin,
                screen_ray.direction,
                max_distance,
                glam::Vec3::from_array(position),
                radius,
            ),
            THING_COLLIDE_CYL
                if radius.is_finite() && radius >= 0.0 && height.is_finite() && height >= 0.0 =>
            {
                ray_hits_vertical_cylinder(
                    screen_ray.origin,
                    screen_ray.direction,
                    max_distance,
                    glam::Vec3::from_array(position),
                    radius,
                    height,
                )
            }
            THING_COLLIDE_BBOX => self
                .thing_render_bounds
                .get(&target_guid)
                .copied()
                .and_then(|local_bounds| {
                    let orientation = self.thing_orientation(target_guid).unwrap_or([0.0; 3]);
                    ray_hits_oriented_local_aabb(
                        screen_ray.origin,
                        screen_ray.direction,
                        max_distance,
                        glam::Vec3::from_array(position),
                        orientation,
                        local_bounds,
                    )
                }),
            _ => None,
        }
    }

    pub fn twinkle_segment_has_dynamic_collision(
        &self,
        origin: [f32; 3],
        target: [f32; 3],
        ignored_thing_guid: i32,
    ) -> bool {
        let origin = glam::Vec3::from_array(origin);
        let target = glam::Vec3::from_array(target);
        if !origin.is_finite() || !target.is_finite() {
            return true;
        }
        let delta = target - origin;
        let distance = delta.length();
        if !distance.is_finite() || distance <= 0.0 {
            return false;
        }
        let Some(direction) = delta.try_normalize() else {
            return false;
        };
        let ray = ScreenRay {
            origin,
            direction,
            max_distance: distance,
        };
        self.world_state.things.values().any(|thing| {
            if thing.guid == ignored_thing_guid || !thing.in_world || thing.removed {
                return false;
            }
            let Some(position) = self.thing_position(thing.guid) else {
                return false;
            };
            self.ray_distance_to_runtime_thing(ray, thing.guid, position)
                .is_some()
        })
    }

    pub fn thing_render_position(&self, thing_guid: i32) -> Option<(usize, u32, usize, [f32; 3])> {
        let thing_handle = u32::try_from(thing_guid).ok()?;
        let resolve = |session_index: usize, session: &ScriptSession| {
            let position = self
                .render_positions
                .get(&(session_index, thing_handle))
                .copied()
                .or_else(|| {
                    session
                        .frame_positions
                        .get(&thing_handle)
                        .and_then(|positions| positions.first().copied())
                })?;
            let thing_index = render_thing_index_for_session(session, thing_handle)?;
            Some((session_index, thing_handle, thing_index, position))
        };

        self.sessions
            .iter()
            .enumerate()
            .filter(|(_, session)| {
                script_session_explicitly_owns_thing_handle(session, thing_handle)
            })
            .find_map(|(session_index, session)| resolve(session_index, session))
            .or_else(|| {
                self.sessions
                    .iter()
                    .enumerate()
                    .find_map(|(session_index, session)| resolve(session_index, session))
            })
    }

    pub fn thing_position(&self, thing_guid: i32) -> Option<[f32; 3]> {
        self.thing_render_position(thing_guid)
            .map(|(_, _, _, position)| position)
            .or_else(|| {
                let thing_handle = u32::try_from(thing_guid).ok()?;
                self.render_positions
                    .iter()
                    .find_map(|((_, handle), position)| {
                        (*handle == thing_handle).then_some(*position)
                    })
            })
            .or_else(|| {
                self.world_state
                    .thing(thing_guid)
                    .and_then(|thing| thing.position_bits)
                    .map(|position| position.map(f32::from_bits))
            })
    }

    pub fn thing_orientation(&self, thing_guid: i32) -> Option<[f32; 3]> {
        self.thing_render_position(thing_guid)
            .and_then(|(session_index, thing_handle, _, _)| {
                self.render_orientations
                    .get(&(session_index, thing_handle))
                    .copied()
                    .or_else(|| {
                        self.sessions
                            .get(session_index)?
                            .frame_aux_vectors
                            .get(&thing_handle)
                            .and_then(|orientations| orientations.first().copied())
                    })
            })
            .or_else(|| {
                self.world_state
                    .thing(thing_guid)
                    .and_then(|thing| thing.orientation_bits)
                    .map(|orientation| orientation.map(f32::from_bits))
            })
    }

    /// Current render position of every scripted thing moved or turned, with its orientation
    /// when the runtime knows one (set explicitly or authored in the scene frames).
    pub fn current_render_transforms(&self) -> Vec<(usize, [f32; 3], Option<[f32; 3]>)> {
        self.render_positions
            .keys()
            .chain(self.render_orientations.keys())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .filter_map(|&(session_index, thing_handle)| {
                let session = self.sessions.get(session_index)?;
                let position = self
                    .render_positions
                    .get(&(session_index, thing_handle))
                    .or_else(|| session.frame_positions.get(&thing_handle)?.first())
                    .copied()?;
                let thing_index = render_thing_index_for_session(session, thing_handle)?;
                let orientation = self
                    .render_orientations
                    .get(&(session_index, thing_handle))
                    .copied()
                    .or_else(|| {
                        session
                            .frame_aux_vectors
                            .get(&thing_handle)
                            .and_then(|orientations| orientations.first().copied())
                    });
                Some((thing_index, position, orientation))
            })
            .collect()
    }

    /// Where a thing moved beside another lands, and the way it then faces.
    pub(crate) fn move_near_candidate(
        &self,
        thing_guid: i32,
        target_guid: i32,
        requested_distance: f32,
        flags: i32,
        collision: Option<&crate::WorldCollisionMesh>,
    ) -> Option<([f32; 3], [f32; 3])> {
        let target_position = self.thing_position(target_guid)?;
        let target_orientation = self.thing_orientation(target_guid).unwrap_or([0.0; 3]);
        let thing = self.world_state.thing(thing_guid)?;
        let target = self.world_state.thing(target_guid)?;
        // A thing made just now may not have its template's shape yet.
        let (collide_type, radius_bits, height_bits) = (thing.collide_radius_bits == 0)
            .then(|| {
                self.sessions.iter().find_map(|session| {
                    session
                        .session
                        .script_runtime
                        .host()
                        .thing_template_metadata(thing_guid)
                })
            })
            .flatten()
            .map_or(
                (
                    thing.collide_type,
                    thing.collide_radius_bits,
                    thing.collide_height_bits,
                ),
                |template| {
                    (
                        template.collide_type,
                        template.collide_radius_bits,
                        template.collide_height_bits,
                    )
                },
            );
        // What nothing runs into takes no room, whatever radius it has.
        let room = |collide_type: i32, radius_bits: u32| {
            if collide_type == THING_COLLIDE_NONE {
                0.0
            } else {
                f32::from_bits(radius_bits).max(0.0)
            }
        };
        let thing_radius = room(collide_type, radius_bits);
        let target_radius = room(target.collide_type, target.collide_radius_bits);
        let distance = if requested_distance.is_finite() && requested_distance > 0.0 {
            requested_distance
        } else {
            (thing_radius + target_radius) * 1.1
        };
        if !distance.is_finite() {
            return None;
        }
        let forward = self
            .thing_planar_forward(target_guid)
            .unwrap_or(glam::Vec2::Y);
        let height = f32::from_bits(height_bits).max(1.0);
        const YAW_OFFSETS: [f32; 8] = [0.0, 45.0, -45.0, 90.0, -90.0, 135.0, -135.0, 180.0];

        if target.flags & 0x8000 == 0 {
            for yaw_offset in YAW_OFFSETS {
                let rotation = glam::Mat2::from_angle(yaw_offset.to_radians());
                let planar = rotation * forward;
                let spot = [
                    target_position[0] + planar.x * distance,
                    target_position[1] + planar.y * distance,
                    target_position[2] + 60.0,
                ];
                let candidate = if let Some(collision) = collision {
                    let Some(floor) = collision.floor_beside(target_position, spot) else {
                        continue;
                    };
                    [spot[0], spot[1], floor.z]
                } else {
                    [spot[0], spot[1], target_position[2]]
                };

                if flags & 8 == 0 {
                    if collision.is_some_and(|collision| {
                        collision.blocks_capsule_at(candidate, thing_radius, height)
                    }) {
                        continue;
                    }
                    let blocked_by_dynamic = self.world_state.things.values().any(|other| {
                        if other.guid == thing_guid
                            || other.guid == target_guid
                            || other.removed
                            || other.collide_type == THING_COLLIDE_NONE
                            || other.flags & THING_FLAG_DISABLECOLLIDE != 0
                        {
                            return false;
                        }
                        let Some(other_position) = self.thing_position(other.guid) else {
                            return false;
                        };
                        self.actor_collision_shapes_overlap_within_range(
                            thing_guid,
                            candidate,
                            other.guid,
                            other_position,
                            0.0,
                        )
                    });
                    if blocked_by_dynamic {
                        continue;
                    }
                }
                let facing = [0.0, 0.0, target_orientation[2] + yaw_offset];
                return Some((candidate, facing));
            }
        }
        // MoveNear falls back to the target's exact sector/matrix after all eight
        // probes (and immediately for thing flag 0x8000).
        Some((target_position, target_orientation))
    }

    pub fn resolve_pending_move_near(
        &mut self,
        collision: Option<&crate::WorldCollisionMesh>,
    ) -> usize {
        let pending = std::mem::take(&mut self.pending_move_near);
        let mut moved = 0;
        for (thing_guid, request) in pending {
            let Some((position, orientation)) = self.move_near_candidate(
                thing_guid,
                request.target_guid,
                request.distance,
                request.flags,
                collision,
            ) else {
                continue;
            };
            if request.flags & 1 != 0 {
                self.seed_thing_position(thing_guid, position);
                moved += 1;
            }
            if request.flags & 2 != 0 {
                self.seed_thing_orientation(thing_guid, orientation);
            }
            if request.flags & 3 == 3 && self.first_places.contains_key(&thing_guid) {
                let place = crate::sim::save::origins::thing_matrix(position, orientation);
                self.first_places.insert(thing_guid, place);
            }
        }
        moved
    }

    pub fn thing_frame_position(&self, thing_guid: i32, frame_index: usize) -> Option<[f32; 3]> {
        let thing_handle = u32::try_from(thing_guid).ok()?;
        self.sessions.iter().find_map(|session| {
            session
                .frame_positions
                .get(&thing_handle)
                .and_then(|positions| positions.get(frame_index).copied())
        })
    }

    /// Whether the scene itself has no such actor: it was made in play, or came along with the
    /// leader, who goes where the controls say.
    pub(crate) fn came_into_scene(&self, actor_guid: i32) -> bool {
        self.dynamic_things.contains(&actor_guid)
            || (self.world_state.players.contains_key(&actor_guid)
                && actor_guid != self.current_player_guid())
    }

    pub(crate) fn actor_render_position(
        &self,
        actor_guid: i32,
    ) -> Option<(usize, u32, usize, [f32; 3])> {
        self.thing_render_position(actor_guid).or_else(|| {
            if !self.came_into_scene(actor_guid) {
                return None;
            }
            let handle = u32::try_from(actor_guid).ok()?;
            let mut placed = self.render_positions.keys();
            let layer = placed.find_map(|&(layer, thing)| (thing == handle).then_some(layer));
            Some((
                layer.unwrap_or(0),
                handle,
                MADE_THING_INDEX,
                self.thing_position(actor_guid)?,
            ))
        })
    }

    /// `updates` as the renderer takes them: what was made in play has no place among the
    /// scene's things and is told to stand and face the way it does now.
    pub fn told_by_guid(&self, updates: &[ScriptRenderUpdate]) -> Vec<ScriptRenderUpdate> {
        let mut told = Vec::with_capacity(updates.len());
        for update in updates {
            let thing_handle = match *update {
                ScriptRenderUpdate::Translate {
                    thing_index: MADE_THING_INDEX,
                    thing_handle,
                    ..
                }
                | ScriptRenderUpdate::RotatePivot {
                    thing_index: MADE_THING_INDEX,
                    thing_handle,
                    ..
                } => thing_handle,
                _ => {
                    told.push(update.clone());
                    continue;
                }
            };
            let thing_guid = thing_handle as i32;
            if let Some(to) = self.thing_position(thing_guid) {
                told.push(ScriptRenderUpdate::DynamicModelSetPosition { thing_guid, to });
            }
            if let Some(to) = self.thing_orientation(thing_guid) {
                told.push(ScriptRenderUpdate::DynamicModelSetOrientation { thing_guid, to });
            }
        }
        told
    }

    /// The model an actor is drawn with and where the actor stands, for each actor drawn
    /// from the scene.
    pub fn actor_model_anchors(&self) -> Vec<(i32, usize, [f32; 3])> {
        self.world_state
            .actors
            .keys()
            .filter_map(|&actor_guid| {
                let (_, _, thing_index, position) = self.actor_render_position(actor_guid)?;
                Some((actor_guid, thing_index, position))
            })
            .collect()
    }

    pub fn actor_render_transform(&self, actor_guid: i32) -> Option<([f32; 3], [f32; 3])> {
        let (session_index, thing_handle, _, position) = self.actor_render_position(actor_guid)?;
        let orientation = self
            .render_orientations
            .get(&(session_index, thing_handle))
            .copied()
            .or_else(|| {
                self.sessions
                    .get(session_index)?
                    .frame_aux_vectors
                    .get(&thing_handle)
                    .and_then(|orientations| orientations.first().copied())
            })
            .unwrap_or([0.0; 3]);
        Some((position, orientation))
    }

    pub fn actor_position(&self, actor_guid: i32) -> Option<[f32; 3]> {
        self.thing_position(actor_guid)
    }

    pub fn actor_collision_radius(&self, actor_guid: i32) -> f32 {
        self.world_state
            .thing(actor_guid)
            .map(|thing| f32::from_bits(thing.collide_radius_bits))
            .filter(|radius| radius.is_finite() && *radius >= 0.0)
            .unwrap_or(0.0)
    }

    /// How far above its position a thing reaches: a cylinder's height, or the radius of
    /// anything else.
    pub fn thing_top_height(&self, thing_guid: i32) -> f32 {
        self.world_state
            .thing(thing_guid)
            .map(|thing| {
                f32::from_bits(if thing.collide_type == THING_COLLIDE_CYL {
                    thing.collide_height_bits
                } else {
                    thing.collide_radius_bits
                })
            })
            .filter(|height| height.is_finite() && *height >= 0.0)
            .unwrap_or(0.0)
    }

    pub(crate) fn has_active_actor_move_animation(&self, actor_guid: i32) -> bool {
        let Some(thing_handle) = u32::try_from(actor_guid).ok() else {
            return false;
        };
        self.actor_move_animations
            .keys()
            .any(|(_, handle)| *handle == thing_handle)
    }

    pub(crate) fn actor_has_active_movement(&self, actor_guid: i32) -> bool {
        self.has_active_actor_move_animation(actor_guid)
            || self.npc_chase_locomotion.contains(&actor_guid)
            || self.party_chase_locomotion.contains(&actor_guid)
            || self.party_follow_locomotion.contains(&actor_guid)
            || self.pet_locomotion.contains(&actor_guid)
            || self.afraid_locomotion.contains(&actor_guid)
            || self.dazed_locomotion.contains(&actor_guid)
            || self.pedwander_locomotion.contains(&actor_guid)
            || self.pedfly_locomotion.contains(&actor_guid)
            || self
                .world_state
                .actor(actor_guid)
                .is_some_and(|actor| actor.send_to_pos.is_some())
            || self
                .world_state
                .thing(actor_guid)
                .and_then(|thing| thing.motion)
                .is_some_and(|motion| matches!(motion.motion_set_mode, MOTION_WALK | MOTION_LIMP))
    }

    pub(crate) fn cancel_actor_move_animation(&mut self, actor_guid: i32) {
        let Some(thing_handle) = u32::try_from(actor_guid).ok() else {
            return;
        };
        let keys = self
            .actor_move_animations
            .keys()
            .filter(|(_, handle)| *handle == thing_handle)
            .copied()
            .collect::<Vec<_>>();
        for key in keys {
            self.actor_move_animations.remove(&key);
        }
        if let Some(actor) = self.world_state.actors.get_mut(&actor_guid) {
            actor.send_to_pos = None;
        }
    }

    /// Stops an actor where it stands: whatever walk it was on is given up, with no arrival.
    /// It walks again once ordered to, or once its AI next chooses where to go.
    pub fn halt_actor_walk(&mut self, actor_guid: i32) {
        self.cancel_actor_move_animation(actor_guid);
        self.actor_nav_paths.remove(&actor_guid);
        for destinations in [
            &mut self.actor_mesmerized_destinations,
            &mut self.actor_dazed_destinations,
            &mut self.actor_pet_destinations,
            &mut self.actor_party_follow_destinations,
            &mut self.actor_afraid_destinations,
            &mut self.actor_pedwander_destinations,
            &mut self.actor_pedfly_destinations,
            &mut self.actor_enemy_move_destinations,
            &mut self.actor_guard_move_destinations,
        ] {
            destinations.remove(&actor_guid);
        }
        self.shot_side_steps.remove(&actor_guid);
    }

    pub(crate) fn consume_world_move_stop(&mut self) -> Option<Vec<ActorMotionUpdate>> {
        if !std::mem::take(&mut self.world_move_stop_pending) {
            return None;
        }

        let mut moving_actors = BTreeSet::new();
        moving_actors.extend(
            self.world_state
                .actors
                .values()
                .filter(|actor| actor.send_to_pos.is_some())
                .map(|actor| actor.guid),
        );
        moving_actors.extend(
            self.actor_move_animations
                .values()
                .map(|animation| animation.actor_guid),
        );
        moving_actors.extend(self.mesmerized_locomotion.iter().copied());
        moving_actors.extend(self.pet_locomotion.iter().copied());
        moving_actors.extend(self.party_follow_locomotion.iter().copied());
        moving_actors.extend(self.afraid_locomotion.iter().copied());
        moving_actors.extend(self.dazed_locomotion.iter().copied());
        moving_actors.extend(self.pedwander_locomotion.iter().copied());
        moving_actors.extend(self.pedfly_locomotion.iter().copied());
        moving_actors.extend(self.npc_chase_locomotion.iter().copied());
        moving_actors.extend(self.party_chase_locomotion.iter().copied());
        moving_actors.extend(self.actor_mesmerized_destinations.keys().copied());
        moving_actors.extend(self.actor_dazed_destinations.keys().copied());
        moving_actors.extend(self.actor_pet_destinations.keys().copied());
        moving_actors.extend(self.actor_party_follow_destinations.keys().copied());
        moving_actors.extend(self.actor_afraid_destinations.keys().copied());
        moving_actors.extend(self.actor_pedwander_destinations.keys().copied());
        moving_actors.extend(self.actor_pedfly_destinations.keys().copied());
        moving_actors.extend(self.actor_enemy_move_destinations.keys().copied());
        moving_actors.extend(self.actor_guard_move_destinations.keys().copied());

        self.actor_move_animations.clear();
        self.actor_nav_paths.clear();
        for actor in self.world_state.actors.values_mut() {
            actor.send_to_pos = None;
        }
        self.mesmerized_locomotion.clear();
        self.pet_locomotion.clear();
        self.party_follow_locomotion.clear();
        self.afraid_locomotion.clear();
        self.dazed_locomotion.clear();
        self.pedwander_locomotion.clear();
        self.pedfly_locomotion.clear();
        self.npc_chase_locomotion.clear();
        self.party_chase_locomotion.clear();
        self.actor_mesmerized_destinations.clear();
        self.actor_dazed_destinations.clear();
        self.actor_pet_destinations.clear();
        self.actor_party_follow_destinations.clear();
        self.actor_afraid_destinations.clear();
        self.actor_pedwander_destinations.clear();
        self.actor_pedfly_destinations.clear();
        self.actor_enemy_move_destinations.clear();
        self.shot_side_steps.clear();
        self.actor_guard_move_destinations.clear();
        self.actor_guard_move_running.clear();

        let mut motion_updates = Vec::new();
        for actor_guid in moving_actors {
            let current_mode = self
                .world_state
                .thing(actor_guid)
                .and_then(|thing| thing.motion)
                .map(|motion| motion.motion_set_mode);
            if !matches!(current_mode, Some(MOTION_WALK | MOTION_LIMP | MOTION_RUN)) {
                continue;
            }
            if self.play_actor_motion_set_mode(actor_guid, MOTION_STAND, true, 1.0) {
                motion_updates.push(ActorMotionUpdate {
                    actor_guid,
                    motion_mode: MOTION_STAND,
                    speed: 1.0,
                });
            }
        }
        Some(motion_updates)
    }

    pub(crate) fn actor_collision_shapes_overlap_within_range(
        &self,
        actor_guid: i32,
        actor_position: [f32; 3],
        target_guid: i32,
        target_position: [f32; 3],
        range: f32,
    ) -> bool {
        if !range.is_finite() {
            return false;
        }
        let Some(actor_thing) = self.world_state.thing(actor_guid) else {
            return false;
        };
        let Some(target_thing) = self.world_state.thing(target_guid) else {
            return false;
        };

        let vertical_interval = |thing: &crate::RuntimeThingState,
                                 position: [f32; 3],
                                 bounds: Option<TriggerBounds>| {
            let radius = f32::from_bits(thing.collide_radius_bits).max(0.0);
            let height = f32::from_bits(thing.collide_height_bits).max(0.0);
            match thing.collide_type {
                THING_COLLIDE_CYL => (position[2], position[2] + height),
                THING_COLLIDE_BBOX => bounds
                    .map(|bounds| {
                        let min_z = bounds.min[2].min(bounds.max[2]);
                        let max_z = bounds.min[2].max(bounds.max[2]);
                        (position[2] + min_z, position[2] + max_z)
                    })
                    .unwrap_or((position[2], position[2] + height)),
                _ => (position[2] - radius, position[2] + radius),
            }
        };

        let actor_radius = f32::from_bits(actor_thing.collide_radius_bits);
        let target_radius = f32::from_bits(target_thing.collide_radius_bits);
        if !actor_radius.is_finite()
            || !target_radius.is_finite()
            || actor_radius < 0.0
            || target_radius < 0.0
        {
            return false;
        }
        let (actor_min_z, actor_max_z) = vertical_interval(
            actor_thing,
            actor_position,
            self.thing_render_bounds.get(&actor_guid).copied(),
        );
        let (target_min_z, target_max_z) = vertical_interval(
            target_thing,
            target_position,
            self.thing_render_bounds.get(&target_guid).copied(),
        );
        if ![actor_min_z, actor_max_z, target_min_z, target_max_z]
            .iter()
            .all(|value| value.is_finite())
            || target_min_z > actor_max_z
            || actor_min_z > target_max_z
        {
            return false;
        }

        let dx = actor_position[0] - target_position[0];
        let dy = actor_position[1] - target_position[1];
        let center_distance = (dx * dx + dy * dy).sqrt();
        center_distance.is_finite() && center_distance - actor_radius - target_radius <= range
    }

    /// Whether a walker standing at `walker_position` would touch `other`'s collide shape.
    ///
    /// The walker's shape is its cylinder (or sphere) taken as a vertical segment from its
    /// radius above its feet to its radius below its top, padded by its radius. Against a
    /// cylinder the two must overlap in height and their centres be within both radii on the
    /// ground; against a sphere the segment must come within both radii of its centre;
    /// against a box the padded segment must overlap the box along each of the box's own axes.
    pub(crate) fn walker_touches_thing_at(
        &self,
        walker_guid: i32,
        walker_position: [f32; 3],
        other_guid: i32,
        other_position: [f32; 3],
    ) -> bool {
        let Some(walker) = self.world_state.thing(walker_guid) else {
            return false;
        };
        let Some(other) = self.world_state.thing(other_guid) else {
            return false;
        };
        let radius = f32::from_bits(walker.collide_radius_bits);
        let height = match walker.collide_type {
            THING_COLLIDE_SPHERE => 2.0 * radius,
            THING_COLLIDE_CYL => f32::from_bits(walker.collide_height_bits),
            _ => return false,
        };
        let other_radius = f32::from_bits(other.collide_radius_bits);
        let other_height = f32::from_bits(other.collide_height_bits);
        if ![radius, height, other_radius, other_height]
            .iter()
            .all(|value| value.is_finite())
            || radius < 0.0
        {
            return false;
        }
        let feet = if walker.collide_type == THING_COLLIDE_SPHERE {
            walker_position[2] - radius
        } else {
            walker_position[2]
        };
        let low = glam::Vec3::new(walker_position[0], walker_position[1], feet + radius);
        let high = glam::Vec3::new(
            walker_position[0],
            walker_position[1],
            feet + height - radius,
        );
        let other_at = glam::Vec3::from_array(other_position);
        match other.collide_type {
            THING_COLLIDE_SPHERE => {
                let segment = high - low;
                let along = if segment.length_squared() > 0.0 {
                    ((other_at - low).dot(segment) / segment.length_squared()).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                (low + segment * along).distance(other_at) <= radius + other_radius
            }
            THING_COLLIDE_CYL => {
                other_at.z <= feet + height
                    && feet <= other_at.z + other_height
                    && glam::Vec2::new(low.x - other_at.x, low.y - other_at.y).length()
                        <= radius + other_radius
            }
            THING_COLLIDE_BBOX => {
                let Some(bounds) = self.thing_render_bounds.get(&other_guid).copied() else {
                    return false;
                };
                let orientation = self.thing_orientation(other_guid).unwrap_or([0.0; 3]);
                let to_local = |point: glam::Vec3| {
                    re_scene::thing_inverse_transform_vector_for_orientation(
                        orientation,
                        (point - other_at).to_array(),
                    )
                };
                let (Some(low), Some(high)) = (to_local(low), to_local(high)) else {
                    return false;
                };
                (0..3).all(|axis| {
                    let near = low[axis].min(high[axis]) - radius;
                    let far = low[axis].max(high[axis]) + radius;
                    near <= bounds.max[axis] && bounds.min[axis] <= far
                })
            }
            _ => false,
        }
    }

    /// The thing a walker stepping from `from` to `to` bumps into, if any: the nearest thing
    /// ahead of it whose shape it would touch at `to`. Items, weapons, armour and missiles do
    /// not stop a walker, nor do things set not to collide, things set to be walked through
    /// and dead actors.
    pub fn walker_step_blocker(
        &self,
        walker_guid: i32,
        from: [f32; 3],
        to: [f32; 3],
    ) -> Option<i32> {
        let direction =
            (glam::Vec3::from_array(to) - glam::Vec3::from_array(from)).try_normalize()?;
        self.walker_blocker_ahead(walker_guid, from, direction, to)
    }

    /// The nearest thing lying ahead of a walker at `from` going along `direction` that its
    /// shape would touch at `at`.
    fn walker_blocker_ahead(
        &self,
        walker_guid: i32,
        from: [f32; 3],
        direction: glam::Vec3,
        at: [f32; 3],
    ) -> Option<i32> {
        const WALKED_THROUGH: i32 = 0x0800_0000;
        let from_at = glam::Vec3::from_array(from);
        self.world_state
            .things
            .values()
            .filter(|thing| thing.guid != walker_guid && !thing.removed && thing.in_world)
            .filter(|thing| thing.flags & (THING_FLAG_DISABLECOLLIDE | WALKED_THROUGH) == 0)
            .filter(|thing| {
                !matches!(
                    self.thing_game_types.get(&thing.guid).copied(),
                    Some(
                        THING_TYPE_ITEM
                            | THING_TYPE_PROJECTILE
                            | THING_TYPE_WEAPON
                            | THING_TYPE_ARMOR
                            | 10
                    )
                )
            })
            .filter(|thing| !self.thing_is_dead_actor(thing.guid))
            .filter_map(|thing| {
                let position = self.thing_position(thing.guid)?;
                let other_at = glam::Vec3::from_array(position);
                ((other_at - from_at).dot(direction) > 0.0
                    && self.walker_touches_thing_at(walker_guid, at, thing.guid, position))
                .then(|| (thing.guid, other_at.distance(from_at)))
            })
            .min_by(|left, right| left.1.total_cmp(&right.1))
            .map(|(guid, _)| guid)
    }

    /// Where a walker at `position` heading along `direction` glances off `blocker` instead of
    /// stopping: when the thing is ahead but not dead ahead, the part of the step that runs
    /// into it is taken away and the walker moves `step` along what is left. `None` when the
    /// thing is dead ahead (or behind) or something else stands at that spot.
    pub fn walker_glance_off(
        &self,
        walker_guid: i32,
        position: [f32; 3],
        direction: [f32; 3],
        step: f32,
        blocker: i32,
    ) -> Option<[f32; 3]> {
        let at = glam::Vec3::from_array(position);
        let heading = glam::Vec3::from_array(direction).try_normalize()?;
        let other = glam::Vec3::from_array(self.thing_position(blocker)?);
        let toward = glam::Vec3::new(other.x - at.x, other.y - at.y, 0.0).try_normalize()?;
        let facing = heading.dot(toward);
        if !(facing > 0.0 && facing <= 0.95) {
            return None;
        }
        let glance = (heading - toward * (facing + 0.01)).try_normalize()?;
        let to = (at + glance * step).to_array();
        self.walker_blocker_ahead(walker_guid, position, heading, to)
            .is_none()
            .then_some(to)
    }

    /// A spot beside the way for a walker at `position` heading along `direction` that is
    /// stuck behind a thing: up to sixteen tries, each turning the heading by one of a few
    /// set angles to either side (from just past square to well back) and going 50 to 100
    /// units that way. A try is kept when nothing stands just off the walker that way nor
    /// at the spot, and `reachable` allows the spot (and may move it onto the ground).
    pub fn walker_step_aside(
        &mut self,
        walker_guid: i32,
        position: [f32; 3],
        direction: [f32; 3],
        mut reachable: impl FnMut([f32; 3]) -> Option<[f32; 3]>,
    ) -> Option<[f32; 3]> {
        const TURNS: [(f32, f32); 10] = [
            (91.0, 50.0),
            (-91.0, 50.0),
            (100.0, 100.0),
            (-100.0, 100.0),
            (120.0, 100.0),
            (-120.0, 100.0),
            (140.0, 100.0),
            (95.0, 70.0),
            (-140.0, 100.0),
            (-95.0, 70.0),
        ];
        let at = glam::Vec3::from_array(position);
        let heading = glam::Vec3::from_array(direction).try_normalize()?;
        for _ in 0..16 {
            let pick = ((self.next_random_i15() as f32 / 32767.0 * 10.0) as usize).min(9);
            let (degrees, distance) = TURNS[pick];
            let turned = glam::Quat::from_rotation_z(degrees.to_radians()) * heading;
            let near = (at + turned).to_array();
            let spot = (at + turned * distance).to_array();
            if self
                .walker_blocker_ahead(walker_guid, position, heading, near)
                .is_some()
                || self
                    .walker_blocker_ahead(walker_guid, position, heading, spot)
                    .is_some()
            {
                continue;
            }
            if let Some(spot) = reachable(spot) {
                return Some(spot);
            }
        }
        None
    }

    /// Whether a walker sent to `destination` would stand inside another thing there, in
    /// which case the walk is refused. Any thing set to collide counts but dead actors.
    pub fn walk_destination_taken(&self, walker_guid: i32, destination: [f32; 3]) -> bool {
        self.world_state
            .things
            .values()
            .filter(|thing| thing.guid != walker_guid && !thing.removed && thing.in_world)
            .filter(|thing| thing.flags & THING_FLAG_DISABLECOLLIDE == 0)
            .filter(|thing| !self.thing_is_dead_actor(thing.guid))
            .any(|thing| {
                self.thing_position(thing.guid).is_some_and(|position| {
                    self.walker_touches_thing_at(walker_guid, destination, thing.guid, position)
                })
            })
    }

    fn thing_is_dead_actor(&self, guid: i32) -> bool {
        self.world_state
            .actor(guid)
            .is_some_and(|actor| actor.flags & THING_AF_DEAD != 0)
    }

    pub fn actor_move_speed_multiplier(&self, actor_guid: i32) -> f32 {
        self.actor_effect_type_value(actor_guid, EFFECT_TYPE_MOVESPEED, 0)
            .filter(|value| value.is_finite())
            .unwrap_or(1.0)
    }

    pub fn face_actor_towards_position(
        &mut self,
        actor_guid: i32,
        target_position: [f32; 3],
    ) -> Option<ScriptRenderUpdate> {
        self.look_at_position_render_update(actor_guid, target_position)
    }

    /// Where a walk ordered to `goal` leads: onto the floor there, clear of its walls. Nobody
    /// is sent where there is no floor or where someone or something stands.
    pub(crate) fn walk_order_goal(
        &self,
        actor_guid: i32,
        goal: [f32; 3],
        collision: Option<&crate::WorldCollisionMesh>,
    ) -> Option<[f32; 3]> {
        let Some(collision) = collision else {
            return Some(goal);
        };
        let radius = self.actor_collision_radius(actor_guid);
        let floor = collision.walker_floor(goal, radius)?;
        if self.walk_destination_taken(actor_guid, goal) {
            return None;
        }
        collision
            .keep_off_walls(goal, floor.triangle_index, radius)
            .or(Some([goal[0], goal[1], floor.z]))
    }

    /// Where an actor walking to `nav_target` of its own accord stands after a step from
    /// `from` as long as the one to `desired_to`. It goes over the level's floors, glances off
    /// a thing that is not dead ahead, waits once for someone in its way and otherwise steps
    /// aside around what stands there, trying again a little later when it finds no way.
    pub(crate) fn resolve_actor_ground_move(
        &mut self,
        actor_guid: i32,
        from: [f32; 3],
        desired_to: [f32; 3],
        nav_target: [f32; 3],
        collision: Option<&crate::WorldCollisionMesh>,
    ) -> [f32; 3] {
        let now = re_core::clock::now();
        let Some(mesh) = collision else {
            self.actor_walk_facings.remove(&actor_guid);
            return desired_to;
        };
        self.own_walk_step(actor_guid, from, desired_to, nav_target, mesh, now)
    }

    /// Which way an actor looks that has just walked from `from` to `to`.
    pub(crate) fn walk_orientation(
        &self,
        actor_guid: i32,
        from: [f32; 3],
        to: [f32; 3],
    ) -> Option<[f32; 3]> {
        self.actor_walk_facings
            .get(&actor_guid)
            .map(|facing| facing.orientation)
            .or_else(|| look_at_orientation_from_positions(from, to))
    }

    /// A walker turns to each stop of its walk as it sets out for it, and looks that way until
    /// it is there, also while it slips past someone.
    fn face_next_stop(&mut self, actor_guid: i32, from: [f32; 3], to: [f32; 3], goal: [f32; 3]) {
        let stop = match self.actor_nav_paths.get(&actor_guid) {
            Some(path) => path.waypoints.get(path.next_waypoint).copied(),
            None => Some(goal),
        };
        let looks = self.world_state.thing(actor_guid);
        let looks = looks.and_then(|thing| thing.orientation_bits);
        let known = self.actor_walk_facings.get(&actor_guid);
        let holds = known.is_some_and(|known| {
            stop.is_none_or(|stop| interaction_distance(known.stop, stop) <= 0.1)
                && looks.is_none_or(|looks| looks == known.orientation.map(f32::to_bits))
        });
        if holds {
            return;
        }
        let stop = stop.unwrap_or(goal);
        let (eye, ahead) = if interaction_distance(to, stop) > 1.0 {
            (to, stop)
        } else {
            (from, to)
        };
        if let Some(orientation) = look_at_orientation_from_positions(eye, ahead) {
            self.actor_walk_facings
                .insert(actor_guid, WalkFacing { stop, orientation });
        }
    }

    pub(crate) fn own_walk_step(
        &mut self,
        actor_guid: i32,
        from: [f32; 3],
        desired_to: [f32; 3],
        nav_target: [f32; 3],
        mesh: &crate::WorldCollisionMesh,
        now: Instant,
    ) -> [f32; 3] {
        let mut hindrance = self
            .actor_walk_hindrances
            .remove(&actor_guid)
            .filter(|hindrance| {
                interaction_distance(hindrance.goal, nav_target) <= NPC_NAV_REPATH_DISTANCE
            })
            .unwrap_or(WalkHindrance {
                goal: nav_target,
                aside: None,
                held_until: None,
                waited: false,
            });
        if hindrance.held_until.is_some_and(|until| now < until) {
            self.actor_walk_hindrances.insert(actor_guid, hindrance);
            return from;
        }
        if hindrance.held_until.take().is_some() {
            self.actor_walk_facings.remove(&actor_guid);
        }
        let step = interaction_distance(from, desired_to);
        let goal = hindrance.aside.unwrap_or(nav_target);
        let desired_to = hindrance.aside.map_or(desired_to, |aside| {
            let way = interaction_distance(from, aside);
            lerp_vec3(from, aside, if way > step { step / way } else { 1.0 })
        });
        let to = self.actor_ground_step(actor_guid, from, desired_to, goal, mesh);
        self.face_next_stop(actor_guid, from, to, goal);
        let Some(blocker) = self.walker_step_blocker(actor_guid, from, to) else {
            // Beside the thing it went around, or with no way there: on to the goal itself.
            if hindrance.aside.is_some() {
                if interaction_distance(to, goal) > 0.1 && interaction_distance(from, to) > 0.0001 {
                    hindrance.waited = false;
                    self.actor_walk_hindrances.insert(actor_guid, hindrance);
                } else {
                    self.actor_nav_paths.remove(&actor_guid);
                }
            }
            return to;
        };

        let hold = |ms: u64| Some(now + Duration::from_millis(ms));
        let radius = self.actor_collision_radius(actor_guid);
        let is_player = self.thing_game_types.get(&actor_guid) == Some(&THING_TYPE_PLAYER);
        let stand_at = |spot: [f32; 3]| {
            mesh.walker_floor(spot, radius)
                .map(|floor| [spot[0], spot[1], floor.z])
        };
        let path = self.actor_nav_paths.get_mut(&actor_guid);
        let stop = path
            .as_ref()
            .and_then(|path| path.waypoints.get(path.next_waypoint).copied())
            .unwrap_or(goal);
        let direction = [0, 1, 2].map(|axis| stop[axis] - from[axis]);
        let mut at = from;
        if glam::Vec3::from_array(direction).length() < radius {
            // Near enough to a stop something stands on: on to the next, if there is one.
            match path {
                Some(path) if path.next_waypoint + 1 < path.waypoints.len() => {
                    path.next_waypoint += 1;
                }
                _ => {
                    hindrance.aside = None;
                    hindrance.held_until = hold(500);
                }
            }
        } else if let Some(spot) = self
            .walker_glance_off(
                actor_guid,
                from,
                direction,
                interaction_distance(from, to),
                blocker,
            )
            .and_then(stand_at)
        {
            at = spot;
        } else if !hindrance.waited
            && matches!(
                self.thing_game_types.get(&blocker),
                Some(&(THING_TYPE_ACTOR | THING_TYPE_PLAYER))
            )
        {
            hindrance.waited = true;
            hindrance.held_until = hold(300);
        } else if hindrance.aside.take().is_some() {
            self.actor_nav_paths.remove(&actor_guid);
            hindrance.held_until = hold(100);
        } else {
            hindrance.aside = self.walker_step_aside(actor_guid, from, direction, |spot| {
                let spot = stand_at(spot)?;
                // The walk has to be able to go on from there.
                [(from, spot), (spot, nav_target)]
                    .into_iter()
                    .all(|(from, to)| {
                        mesh.walk_route(from, to, radius, is_player) != crate::WalkRoute::Closed
                    })
                    .then_some(spot)
            });
            if hindrance.aside.is_some() {
                self.actor_nav_paths.remove(&actor_guid);
            } else {
                hindrance.held_until = hold(500);
            }
        }
        self.actor_walk_hindrances.insert(actor_guid, hindrance);
        at
    }

    /// A step over the ground that heeds nothing but the level itself.
    fn actor_ground_step(
        &mut self,
        actor_guid: i32,
        from: [f32; 3],
        desired_to: [f32; 3],
        nav_target: [f32; 3],
        collision: &crate::WorldCollisionMesh,
    ) -> [f32; 3] {
        let shape = actor_pick_shape_from_render_bounds(
            from,
            self.actor_render_bounds.get(&actor_guid).copied(),
        );
        let radius = shape.radius.clamp(10.0, 24.0);
        let height = shape.height.clamp(48.0, 128.0);
        if let Some(to) = self.actor_route_step(actor_guid, from, desired_to, nav_target, collision)
        {
            return to;
        }
        let direct_delta = [desired_to[0] - from[0], desired_to[1] - from[1]];
        let direct = collision.resolve_ground_move(from, direct_delta, radius, height, 18.0, 64.0);
        if direct.moved {
            self.actor_nav_paths.remove(&actor_guid);
            return direct.position;
        }
        if !direct.blocked {
            return direct.position;
        }

        let needs_repath = self.actor_nav_paths.get(&actor_guid).is_none_or(|path| {
            path.next_waypoint >= path.waypoints.len()
                || interaction_distance(path.target, nav_target) > NPC_NAV_REPATH_DISTANCE
        });
        if needs_repath {
            let Some(waypoints) =
                collision.find_ground_path(from, nav_target, radius, height, 18.0, 64.0)
            else {
                self.actor_nav_paths.remove(&actor_guid);
                return from;
            };
            self.actor_nav_paths.insert(
                actor_guid,
                ActorNavPath {
                    target: nav_target,
                    waypoints,
                    next_waypoint: 0,
                },
            );
        }

        let step_length =
            (direct_delta[0] * direct_delta[0] + direct_delta[1] * direct_delta[1]).sqrt();
        if step_length <= 0.0001 {
            return from;
        }
        let Some(path) = self.actor_nav_paths.get_mut(&actor_guid) else {
            return from;
        };
        while let Some(waypoint) = path.waypoints.get(path.next_waypoint).copied() {
            if interaction_distance(from, waypoint) > NPC_NAV_WAYPOINT_REACHED {
                break;
            }
            path.next_waypoint += 1;
        }
        let Some(waypoint) = path.waypoints.get(path.next_waypoint).copied() else {
            self.actor_nav_paths.remove(&actor_guid);
            return from;
        };
        let dx = waypoint[0] - from[0];
        let dy = waypoint[1] - from[1];
        let distance = (dx * dx + dy * dy).sqrt();
        if !distance.is_finite() || distance <= 0.0001 {
            return from;
        }
        let scale = step_length.min(distance) / distance;
        let routed = collision.resolve_ground_move(
            from,
            [dx * scale, dy * scale],
            radius,
            height,
            18.0,
            64.0,
        );
        if routed.moved {
            routed.position
        } else {
            self.actor_nav_paths.remove(&actor_guid);
            from
        }
    }

    /// An actor's step along the way over the level's floors to `nav_target`, as long as the
    /// step towards `desired_to`. The actor stays where it is when there is no way there;
    /// `None` when the floors at either end are not known.
    fn actor_route_step(
        &mut self,
        actor_guid: i32,
        from: [f32; 3],
        desired_to: [f32; 3],
        nav_target: [f32; 3],
        collision: &crate::WorldCollisionMesh,
    ) -> Option<[f32; 3]> {
        let radius = self.actor_collision_radius(actor_guid);
        let is_player = self.thing_game_types.get(&actor_guid) == Some(&THING_TYPE_PLAYER);
        let on_the_way = self.actor_nav_paths.get(&actor_guid).is_some_and(|path| {
            path.next_waypoint < path.waypoints.len()
                && interaction_distance(path.target, nav_target) <= NPC_NAV_REPATH_DISTANCE
        });
        if !on_the_way {
            match collision.walk_route(from, nav_target, radius, is_player) {
                crate::WalkRoute::Unknown if !collision.has_walk_graph() => return None,
                // Off the floors the walk goes straight, whatever lies in between.
                crate::WalkRoute::Unknown => {
                    self.actor_nav_paths.insert(
                        actor_guid,
                        ActorNavPath {
                            target: nav_target,
                            waypoints: vec![nav_target],
                            next_waypoint: 0,
                        },
                    );
                }
                crate::WalkRoute::Closed
                    if collision.path_node_at(nav_target, radius).is_none() =>
                {
                    return None;
                }
                crate::WalkRoute::Closed => {
                    self.actor_nav_paths.remove(&actor_guid);
                    return Some(from);
                }
                crate::WalkRoute::Through(waypoints) => {
                    self.actor_nav_paths.insert(
                        actor_guid,
                        ActorNavPath {
                            target: nav_target,
                            waypoints,
                            next_waypoint: 0,
                        },
                    );
                }
            }
        }
        let path = self.actor_nav_paths.get_mut(&actor_guid)?;
        let step = interaction_distance(from, desired_to);
        while let Some(&stop) = path.waypoints.get(path.next_waypoint) {
            let (to, _, arrived) = collision.walk_towards(from, stop, step, radius);
            if arrived {
                path.next_waypoint += 1;
            }
            // A stop the actor already stands on is passed at once.
            if !arrived || interaction_distance(from, to) > 0.1 {
                return Some(to);
            }
        }
        self.actor_nav_paths.remove(&actor_guid);
        Some(from)
    }

    pub fn seed_thing_position(&mut self, thing_guid: i32, position: [f32; 3]) {
        self.region_trigger_dirty_things.insert(thing_guid);
        let position_bits = [
            position[0].to_bits(),
            position[1].to_bits(),
            position[2].to_bits(),
        ];
        if let Some(thing) = self.world_state.things.get_mut(&thing_guid) {
            thing.position_bits = Some(position_bits);
        }
        for session in &mut self.sessions {
            session
                .session
                .script_runtime
                .host_mut()
                .seed_thing_position_bits(thing_guid, position_bits);
        }
    }

    /// Notes where the player driven by hand stands and faces, for everyone who minds them.
    pub fn stand_driven_player_at(&mut self, player_guid: i32, position: [f32; 3], yaw: f32) {
        let Ok(handle) = u32::try_from(player_guid) else {
            return;
        };
        for ((_, thing), place) in &mut self.render_positions {
            if *thing == handle {
                *place = position;
            }
        }
        let mut turned = false;
        for ((_, thing), facing) in &mut self.render_orientations {
            // The same turn may be told by angles whole turns apart.
            if *thing == handle && angle_delta_degrees(facing[2], yaw).abs() > 0.01 {
                facing[2] = yaw;
                turned = true;
            }
        }
        self.seed_thing_position(player_guid, position);
        if turned {
            self.seed_thing_orientation(player_guid, [0.0, 0.0, yaw]);
        }
    }

    pub fn seed_thing_move_type(&mut self, thing_guid: i32, move_type: i32) {
        self.world_state.seed_thing_move_type(thing_guid, move_type);
        for session in &mut self.sessions {
            session
                .session
                .script_runtime
                .host_mut()
                .seed_thing_move_type(thing_guid, move_type);
        }
    }

    pub fn mark_thing_removed(&mut self, thing_guid: i32) {
        self.world_state.removed_thing_guids.insert(thing_guid);
        let mut flags = THING_FLAG_REMOVE;
        if let Some(thing) = self.world_state.things.get_mut(&thing_guid) {
            thing.in_world = false;
            thing.removed = true;
            thing.flags |= THING_FLAG_REMOVE;
            flags = thing.flags;
        }
        for session in &mut self.sessions {
            session
                .session
                .script_runtime
                .host_mut()
                .seed_thing_flags(thing_guid, flags);
        }
    }

    /// Records a thing standing at `from` as facing `to`, with nothing sent to turn its model.
    pub fn seed_thing_facing(&mut self, thing_guid: i32, from: [f32; 3], to: [f32; 3]) {
        if let Some(orientation) = look_at_orientation_from_positions(from, to) {
            self.seed_thing_orientation(thing_guid, orientation);
        }
    }

    pub fn seed_thing_orientation(&mut self, thing_guid: i32, orientation: [f32; 3]) {
        let orientation_bits = [
            orientation[0].to_bits(),
            orientation[1].to_bits(),
            orientation[2].to_bits(),
        ];
        if let Some(thing) = self.world_state.things.get_mut(&thing_guid) {
            thing.orientation_bits = Some(orientation_bits);
        }
        for session in &mut self.sessions {
            session
                .session
                .script_runtime
                .host_mut()
                .seed_thing_orientation_bits(thing_guid, orientation_bits);
        }
    }

    pub fn seed_thing_collision_profile(
        &mut self,
        thing_guid: i32,
        collide_type: i32,
        radius_bits: u32,
        height_bits: u32,
    ) {
        for session in &mut self.sessions {
            session
                .session
                .script_runtime
                .host_mut()
                .seed_thing_collision_profile(thing_guid, collide_type, radius_bits, height_bits);
        }
    }

    pub fn complete_camera_path(
        &mut self,
        source_session_index: usize,
        script_guid: i32,
        client_guid: i32,
    ) -> ScriptEffects {
        let mut effects = ScriptEffects::default();
        self.dispatch_camera_path_ended(
            source_session_index,
            script_guid,
            client_guid,
            &mut effects,
            0,
        );
        effects
    }

    pub(crate) fn advance_pivot_animations(
        &mut self,
        now: Instant,
    ) -> (Vec<ScriptRenderUpdate>, Vec<ScriptFrameArrival>) {
        if self.pivot_animations.is_empty() {
            return (Vec::new(), Vec::new());
        }
        let mut updates = Vec::new();
        let mut arrivals = Vec::new();
        let mut finished = Vec::new();
        for (key, animation) in &mut self.pivot_animations {
            let elapsed_ms = now.duration_since(animation.started_at).as_secs_f32() * 1000.0;
            let progress = (elapsed_ms / animation.duration_ms).clamp(0.0, 1.0);
            let delta_progress = progress - animation.last_progress;
            if delta_progress > 0.0001 {
                let rotation_degrees = [
                    animation.rotation_degrees[0] * delta_progress,
                    animation.rotation_degrees[1] * delta_progress,
                    animation.rotation_degrees[2] * delta_progress,
                ];
                if let Some(position) = self.render_positions.get_mut(key) {
                    *position = rotate_point_around_pivot_degrees(
                        *position,
                        animation.pivot,
                        rotation_degrees,
                    );
                }
                let orientation = self
                    .render_orientations
                    .entry(*key)
                    .or_insert([0.0, 0.0, 0.0]);
                *orientation = [
                    orientation[0] + rotation_degrees[0],
                    orientation[1] + rotation_degrees[1],
                    orientation[2] + rotation_degrees[2],
                ];
                if let Some(thing_index) = animation.thing_index {
                    updates.push(ScriptRenderUpdate::RotatePivot {
                        thing_index,
                        thing_handle: animation.thing_handle,
                        pivot: animation.pivot,
                        rotation_degrees,
                    });
                } else if let Ok(thing_guid) = i32::try_from(animation.thing_handle) {
                    if let Some(position) = self.render_positions.get(key).copied() {
                        updates.push(ScriptRenderUpdate::DynamicModelSetPosition {
                            thing_guid,
                            to: position,
                        });
                    }
                    updates.push(ScriptRenderUpdate::DynamicModelSetOrientation {
                        thing_guid,
                        to: *orientation,
                    });
                }
                animation.last_progress = progress;
                if let Some(path) = self.paths.get_mut(&(key.1 as i32)) {
                    path.advance(progress);
                }
            }
            if progress >= 1.0 {
                finished.push(*key);
                arrivals.push(ScriptFrameArrival {
                    session_index: key.0,
                    thing_handle: animation.thing_handle,
                    frame_num: animation.frame_num,
                });
            }
        }
        for key in finished {
            if let Some(animation) = self.pivot_animations.remove(&key) {
                self.end_thing_path(animation.thing_handle, animation.frame_num);
            }
        }
        (updates, arrivals)
    }

    pub(crate) fn advance_frame_animations(
        &mut self,
        now: Instant,
    ) -> (Vec<ScriptRenderUpdate>, Vec<ScriptFrameArrival>) {
        if self.frame_animations.is_empty() {
            return (Vec::new(), Vec::new());
        }
        let mut updates = Vec::new();
        let mut arrivals = Vec::new();
        let mut finished = Vec::new();
        for (key, animation) in &mut self.frame_animations {
            let elapsed_ms = now.duration_since(animation.started_at).as_secs_f32() * 1000.0;
            let progress = (elapsed_ms / animation.duration_ms).clamp(0.0, 1.0);
            let delta_progress = progress - animation.last_progress;
            if delta_progress > 0.0001 {
                // The model is moved on from where it was last put, whatever else moved it
                // since, so it lands where the thing now stands.
                let from = self.render_positions.get(key).copied().unwrap_or_else(|| {
                    lerp_vec3(animation.from, animation.to, animation.last_progress)
                });
                let to = lerp_vec3(animation.from, animation.to, progress);
                let moved = interaction_distance(from, to) > 0.001;
                self.render_positions.insert(*key, to);
                let turned = |progress: f32| -> [f32; 3] {
                    std::array::from_fn(|i| {
                        animation.from_orientation[i] + animation.rotation_degrees[i] * progress
                    })
                };
                let orientation = turned(progress);
                let faced = self
                    .render_orientations
                    .get(key)
                    .copied()
                    .unwrap_or_else(|| turned(animation.last_progress));
                let rotation_degrees = std::array::from_fn(|i| orientation[i] - faced[i]);
                let rotated = rotation_degrees
                    .iter()
                    .any(|value: &f32| value.abs() > 0.0001);
                self.render_orientations.insert(*key, orientation);
                if let Some(thing_index) = animation.thing_index {
                    if moved && rotated {
                        updates.push(ScriptRenderUpdate::MoveToFrame {
                            thing_index,
                            thing_handle: animation.thing_handle,
                            from,
                            to,
                            rotation_degrees,
                        });
                    } else if moved {
                        updates.push(ScriptRenderUpdate::Translate {
                            thing_index,
                            thing_handle: animation.thing_handle,
                            from,
                            to,
                        });
                    } else if rotated {
                        updates.push(ScriptRenderUpdate::RotatePivot {
                            thing_index,
                            thing_handle: animation.thing_handle,
                            pivot: to,
                            rotation_degrees,
                        });
                    }
                } else if let Ok(thing_guid) = i32::try_from(animation.thing_handle) {
                    if moved {
                        updates
                            .push(ScriptRenderUpdate::DynamicModelSetPosition { thing_guid, to });
                    }
                    if rotated {
                        updates.push(ScriptRenderUpdate::DynamicModelSetOrientation {
                            thing_guid,
                            to: orientation,
                        });
                    }
                }
                animation.last_progress = progress;
                if let Some(path) = self.paths.get_mut(&(key.1 as i32)) {
                    path.advance(progress);
                }
            }
            if progress >= 1.0 {
                finished.push(*key);
                arrivals.push(ScriptFrameArrival {
                    session_index: key.0,
                    thing_handle: animation.thing_handle,
                    frame_num: animation.frame_num,
                });
            }
        }
        for key in finished {
            if let Some(animation) = self.frame_animations.remove(&key) {
                self.render_positions.insert(key, animation.to);
                self.render_orientations.insert(
                    key,
                    [
                        animation.from_orientation[0] + animation.rotation_degrees[0],
                        animation.from_orientation[1] + animation.rotation_degrees[1],
                        animation.from_orientation[2] + animation.rotation_degrees[2],
                    ],
                );
                self.end_thing_path(animation.thing_handle, animation.frame_num);
            }
        }
        (updates, arrivals)
    }

    /// Takes every actor a script sent somewhere a step further along its way, and tells which
    /// of them got there.
    pub(crate) fn advance_actor_move_animations(
        &mut self,
        now: Instant,
        collision: Option<&crate::WorldCollisionMesh>,
    ) -> (Vec<ScriptRenderUpdate>, Vec<ScriptActorArrival>) {
        let mut updates = Vec::new();
        let mut arrivals = Vec::new();
        let keys = self
            .actor_move_animations
            .keys()
            .copied()
            .collect::<Vec<_>>();
        for key in keys {
            let Some(mut walk) = self.actor_move_animations.remove(&key) else {
                continue;
            };
            match self.step_script_actor_walk(key, &mut walk, now, collision, &mut updates) {
                ScriptWalkStep::Walking => {
                    self.actor_move_animations.insert(key, walk);
                    continue;
                }
                ScriptWalkStep::Arrived => arrivals.push(ScriptActorArrival {
                    session_index: key.0,
                    thing_handle: walk.thing_handle,
                }),
                ScriptWalkStep::GivenUp => {}
            }
            if let Some(actor) = self.world_state.actors.get_mut(&walk.actor_guid) {
                actor.send_to_pos = None;
            }
        }
        (updates, arrivals)
    }

    /// One step of a walk a script ordered. It goes over the level's floors and around what
    /// stands on them as the player's own walks do; only where no floor is marked to be
    /// walked on does it run straight to its goal.
    fn step_script_actor_walk(
        &mut self,
        key: (usize, u32),
        walk: &mut ScriptActorWalk,
        now: Instant,
        collision: Option<&crate::WorldCollisionMesh>,
        updates: &mut Vec<ScriptRenderUpdate>,
    ) -> ScriptWalkStep {
        let actor_guid = walk.actor_guid;
        let seconds = now
            .saturating_duration_since(walk.last_step_at)
            .as_secs_f32();
        walk.last_step_at = walk.last_step_at.max(now);
        if walk.held_until.is_some_and(|until| now < until) {
            return ScriptWalkStep::Walking;
        }
        walk.held_until = None;
        let Some(from) = self
            .render_positions
            .get(&key)
            .copied()
            .or_else(|| self.thing_position(actor_guid))
        else {
            return ScriptWalkStep::GivenUp;
        };
        let radius = self.actor_collision_radius(actor_guid);
        let is_player = self.thing_game_types.get(&actor_guid) == Some(&THING_TYPE_PLAYER);
        if walk.stops.is_none() {
            let goal = walk.aside.unwrap_or(walk.to);
            let route =
                collision.map(|mesh| (mesh, mesh.walk_route(from, goal, radius, is_player)));
            walk.over_floors = false;
            walk.stops = Some(match route {
                Some((_, crate::WalkRoute::Through(stops))) => {
                    walk.over_floors = true;
                    stops.into()
                }
                Some((mesh, crate::WalkRoute::Closed))
                    if mesh.path_node_at(goal, radius).is_some() =>
                {
                    return ScriptWalkStep::GivenUp;
                }
                _ => VecDeque::from([goal]),
            });
        }
        let floors = collision.filter(|_| walk.over_floors);
        let step = walk.speed * seconds;
        let stops = walk.stops.get_or_insert_default();
        let (to, stop, reached) = loop {
            let Some(&stop) = stops.front() else {
                return Self::end_of_script_actor_way(walk);
            };
            let (to, reached) = match floors {
                Some(mesh) => {
                    let (to, _, reached) = mesh.walk_towards(from, stop, step, radius);
                    (to, reached)
                }
                None => {
                    let length = glam::Vec3::from_array(stop).distance(from.into());
                    let reached = length <= step.max(0.1);
                    let part = if reached { 1.0 } else { step / length };
                    (lerp_vec3(from, stop, part), reached)
                }
            };
            // A stop the actor already stands on is passed at once.
            if reached && interaction_distance(from, to) <= 0.1 {
                stops.pop_front();
                continue;
            }
            break (to, stop, reached);
        };
        if walk.faced != Some(stop) {
            walk.faced = Some(stop);
            updates.extend(self.face_actor_towards_render_update(
                actor_guid,
                key,
                walk.thing_index,
                from,
                stop,
            ));
        }
        let mut to = to;
        let mut reached = reached;
        let blocker = floors.and_then(|mesh| {
            let blocker = self.walker_step_blocker(actor_guid, from, to)?;
            Some((mesh, blocker))
        });
        if let Some((mesh, blocker)) = blocker {
            let way = glam::Vec3::from_array(stop) - glam::Vec3::from_array(from);
            let direction = way.to_array();
            let hold = |ms: u64| Some(now + std::time::Duration::from_millis(ms));
            let stand_at = |spot: [f32; 3]| {
                mesh.walker_floor(spot, radius)
                    .map(|floor| [spot[0], spot[1], floor.z])
            };
            if way.length() < radius {
                // Near enough to a stop something stands on: on to the next, if there is one.
                stops.pop_front();
                return if stops.is_empty() {
                    ScriptWalkStep::GivenUp
                } else {
                    ScriptWalkStep::Walking
                };
            }
            if let Some(spot) = self
                .walker_glance_off(actor_guid, from, direction, step, blocker)
                .and_then(stand_at)
            {
                to = spot;
                reached = false;
            } else {
                let someone = matches!(
                    self.thing_game_types.get(&blocker),
                    Some(&(THING_TYPE_ACTOR | THING_TYPE_PLAYER))
                );
                if someone && !walk.waited {
                    walk.waited = true;
                    walk.held_until = hold(300);
                } else if walk.aside.take().is_some() {
                    walk.stops = None;
                    walk.held_until = hold(100);
                } else {
                    let goal = walk.to;
                    walk.aside = self.walker_step_aside(actor_guid, from, direction, |spot| {
                        let spot = stand_at(spot)?;
                        // The walk has to be able to go on from there.
                        [(from, spot), (spot, goal)]
                            .into_iter()
                            .all(|(from, to)| {
                                mesh.walk_route(from, to, radius, is_player)
                                    != crate::WalkRoute::Closed
                            })
                            .then_some(spot)
                    });
                    if walk.aside.is_some() {
                        walk.stops = None;
                    } else {
                        walk.held_until = hold(500);
                    }
                }
                // Whatever comes next, the actor turns to it anew.
                walk.faced = None;
                return ScriptWalkStep::Walking;
            }
        } else {
            walk.waited = false;
        }
        if interaction_distance(from, to) > 0.001 {
            updates.push(ScriptRenderUpdate::Translate {
                thing_index: walk.thing_index,
                thing_handle: walk.thing_handle,
                from,
                to,
            });
        }
        self.render_positions.insert(key, to);
        self.seed_thing_position(actor_guid, to);
        if reached {
            stops.pop_front();
            if stops.is_empty() {
                return Self::end_of_script_actor_way(walk);
            }
        }
        ScriptWalkStep::Walking
    }

    /// The end of the way: the walk's own, or only that of a step aside to go on from.
    fn end_of_script_actor_way(walk: &mut ScriptActorWalk) -> ScriptWalkStep {
        if walk.aside.take().is_some() {
            walk.stops = None;
            return ScriptWalkStep::Walking;
        }
        ScriptWalkStep::Arrived
    }

    pub(crate) fn set_position_render_update(
        &mut self,
        session_index: usize,
        thing_guid: i32,
        to: [f32; 3],
    ) -> Option<ScriptRenderUpdate> {
        let thing_handle = u32::try_from(thing_guid).ok()?;
        let session = self.sessions.get(session_index)?;
        let drawn_from_scene = session.player_visual_guid != Some(thing_handle)
            && render_thing_index_for_session(session, thing_handle).is_some();
        set_position_render_update_for_session(
            session_index,
            session,
            &mut self.render_positions,
            thing_handle,
            to,
        )
        .or_else(|| unmoved_position_render_update(drawn_from_scene, thing_guid, to))
    }

    pub(crate) fn set_orientation_render_update(
        &mut self,
        session_index: usize,
        thing_guid: i32,
        to: [f32; 3],
    ) -> Option<ScriptRenderUpdate> {
        let thing_handle = u32::try_from(thing_guid).ok()?;
        let session = self.sessions.get(session_index)?;
        let drawn_from_scene = session.player_visual_guid != Some(thing_handle)
            && render_thing_index_for_session(session, thing_handle).is_some();
        let update = set_orientation_render_update_for_session(
            session_index,
            session,
            &self.render_positions,
            &mut self.render_orientations,
            thing_handle,
            to,
        )
        .or_else(|| unturned_orientation_render_update(drawn_from_scene, thing_guid, to));
        self.seed_thing_orientation(thing_guid, to);
        update
    }

    pub(crate) fn look_at_position_render_update(
        &mut self,
        thing_guid: i32,
        target_position: [f32; 3],
    ) -> Option<ScriptRenderUpdate> {
        let from_position = self.thing_position(thing_guid)?;
        let to_orientation = look_at_orientation_from_positions(from_position, target_position)?;
        if let Some((session_index, _, _, _)) = self.thing_render_position(thing_guid) {
            self.set_orientation_render_update(session_index, thing_guid, to_orientation)
        } else {
            self.seed_thing_orientation(thing_guid, to_orientation);
            Some(ScriptRenderUpdate::DynamicModelSetOrientation {
                thing_guid,
                to: to_orientation,
            })
        }
    }

    pub(crate) fn move_to_frame_render_update(
        &mut self,
        session_index: usize,
        thing_guid: i32,
        frame_num: i32,
        speed: f32,
    ) -> Option<ScriptRenderUpdate> {
        let thing_handle = u32::try_from(thing_guid).ok()?;
        let frame_index = usize::try_from(frame_num).ok()?;
        let session = self.sessions.get(session_index)?;
        let positions = session.frame_positions.get(&thing_handle)?;
        let to = *positions.get(frame_index)?;
        let key = (session_index, thing_handle);
        let from = self
            .render_positions
            .get(&key)
            .copied()
            .or_else(|| positions.first().copied())?;
        let to_orientation = session
            .frame_aux_vectors
            .get(&thing_handle)
            .and_then(|orientations| orientations.get(frame_index).copied());
        let thing_index = render_thing_index_for_session(session, thing_handle);
        let distance = interaction_distance(from, to);
        let path = self.path_mut(key);
        let from_orientation = path.angles;
        // The thing turns as far as the angles of the frame are from its own, however many
        // turns that is.
        let to_orientation = to_orientation.unwrap_or(from_orientation);
        path.delta = std::array::from_fn(|i| to[i] - from[i]);
        path.angle_delta = std::array::from_fn(|i| to_orientation[i] - from_orientation[i]);
        // A thing that is already there does not turn either.
        if distance == 0.0 {
            return None;
        }
        path.from = from;
        path.from_angles = from_orientation;
        path.go(frame_num, speed / distance);
        let rotation_degrees = path.angle_delta;
        let duration_ms = path_duration_ms(path.rate);
        self.pivot_animations.remove(&key);
        self.frame_animations.insert(
            key,
            ScriptFrameAnimation {
                thing_index,
                thing_handle,
                frame_num,
                from,
                to,
                from_orientation,
                rotation_degrees,
                duration_ms,
                started_at: re_core::clock::now(),
                last_progress: 0.0,
            },
        );
        None
    }

    pub(crate) fn start_rotate_pivot_render_update(
        &mut self,
        session_index: usize,
        thing_guid: i32,
        frame_num: i32,
        duration_seconds: f32,
    ) -> Option<ScriptRenderUpdate> {
        let thing_handle = u32::try_from(thing_guid).ok()?;
        let frame_index = usize::try_from(frame_num).ok()?;
        let session = self.sessions.get(session_index)?;
        let positions = session.frame_positions.get(&thing_handle)?;
        let aux_vectors = session.frame_aux_vectors.get(&thing_handle)?;
        let pivot = *positions.get(frame_index)?;
        let mut rotation_degrees = *aux_vectors.get(frame_index)?;
        if duration_seconds < 0.0 {
            rotation_degrees = [
                -rotation_degrees[0],
                -rotation_degrees[1],
                -rotation_degrees[2],
            ];
        }
        let duration_ms = duration_seconds.abs() * 1000.0;
        if !duration_ms.is_finite() || duration_ms <= 0.001 {
            return None;
        }
        let thing_index = render_thing_index_for_session(session, thing_handle);
        let key = (session_index, thing_handle);
        let mut pivot_from = re_scene::animation::thing_matrix_from_degrees(
            self.thing_orientation(thing_guid).unwrap_or_default(),
        );
        let place = self.thing_position(thing_guid).unwrap_or_default();
        for (value, (place, pivot)) in pivot_from[9..].iter_mut().zip(place.iter().zip(pivot)) {
            *value = place - pivot;
        }
        self.frame_animations.remove(&key);
        let path = self.path_mut(key);
        path.pivot_from = pivot_from;
        path.pivot = pivot;
        path.angle_delta = rotation_degrees;
        path.turn(frame_num, 1.0 / duration_seconds.abs());
        let animation = ScriptPivotAnimation {
            thing_index,
            thing_handle,
            frame_num,
            pivot,
            rotation_degrees,
            duration_ms,
            started_at: re_core::clock::now(),
            last_progress: 0.0,
        };
        self.pivot_animations.insert(key, animation);
        None
    }
}
