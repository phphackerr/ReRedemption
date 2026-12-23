//! Picking, interaction and targeting.

use super::*;

pub(crate) fn proximity_scan_due(thing_guid: i32, frame_token: u32) -> bool {
    ((thing_guid as u32).wrapping_add(frame_token) & 0x0f) == 0
}

pub(crate) fn actor_awaken_target_transition(
    actor_has_ai_state: bool,
    target_guid: i32,
    already_awakened: bool,
) -> bool {
    actor_has_ai_state && target_guid != 0 && !already_awakened
}

pub(crate) fn rollover_limited_screen_ray(mut ray: ScreenRay) -> ScreenRay {
    ray.max_distance = ray.max_distance.min(ROLLOVER_RAY_LIMIT);
    ray
}

pub(crate) fn status_bar_selected_head_target_allowed(
    held_item_category: Option<u32>,
    selected_flags: Option<u32>,
) -> bool {
    held_item_category != Some(ITEM_CATEGORY_DISCIPLINE_CARRIER)
        && selected_flags.is_some_and(|flags| flags & DISCIPLINE_TARGET_HEAD != 0)
}

/// What a click on a thing under the cursor would do by default; it picks the colour the
/// thing is highlighted with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RolloverAction {
    Attack,
    PickUp,
    Use,
    /// A staked ally, which can be picked up.
    StakedAlly,
}

/// The colour (0..255 per channel) added over a highlighted thing's texture: red to attack,
/// teal to pick up, blue to talk to an actor, yellow to use anything else.
pub fn rollover_highlight_rgb(action: Option<RolloverAction>, game_type: u32) -> [u8; 3] {
    match action {
        Some(RolloverAction::Attack) => [0x60, 0x00, 0x00],
        Some(RolloverAction::PickUp) => [0x00, 0x50, 0x50],
        Some(RolloverAction::Use) if matches!(game_type, THING_TYPE_ACTOR | THING_TYPE_PLAYER) => {
            [0x00, 0x00, 0x50]
        }
        Some(RolloverAction::Use) => [0x50, 0x50, 0x00],
        Some(RolloverAction::StakedAlly) | None => [0x10, 0x40, 0x40],
    }
}

impl GameRuntime {
    /// What the cursor over `target_guid` says; `None` over a friend, who changes nothing.
    pub fn pointer_meaning(&self, target_guid: i32) -> Option<PointerMeaning> {
        match self.thing_game_types.get(&target_guid).copied() {
            Some(THING_TYPE_ACTOR | THING_TYPE_PLAYER) => {
                let target = self.world_state.actor(target_guid)?;
                if target.flags & THING_AF_TALKTO != 0 {
                    Some(PointerMeaning::Talk)
                } else if target.flags & THING_AF_PICKUP != 0 {
                    Some(PointerMeaning::PickUp)
                } else {
                    let player_guid = self.current_player_guid();
                    (!self.actors_allied(player_guid, target_guid))
                        .then_some(PointerMeaning::Attack)
                }
            }
            Some(THING_TYPE_ITEM | THING_TYPE_WEAPON | THING_TYPE_ARMOR) => {
                Some(PointerMeaning::PickUp)
            }
            _ => Some(PointerMeaning::Nothing),
        }
    }

    /// Whether `target_guid` is the player or on the player's side.
    pub(crate) fn actors_allied(&self, player_guid: i32, target_guid: i32) -> bool {
        let team = |guid| self.actor_team(guid);
        let target_team_override = self
            .actor_additive_effect_type_value(target_guid, EFFECT_TYPE_TEAMFRIENDLY, 0)
            .filter(|value| value.is_finite() && *value == (*value as i32) as f32)
            .map(|value| value as i32);
        player_guid == target_guid
            || actor_teams_allied(team(player_guid), team(target_guid), target_team_override)
    }

    pub fn interactables(&self) -> impl Iterator<Item = &Interactable> {
        self.sessions
            .iter()
            .flat_map(|session| session.interactables.iter())
    }

    pub fn interactable_by_key(&self, key: PendingInteract) -> Option<Interactable> {
        let thing_guid = i32::try_from(key.thing_handle).unwrap_or(0);
        if self.is_container(thing_guid) {
            return self.openable_container(thing_guid);
        }
        self.sessions
            .get(key.session_index)?
            .interactables
            .iter()
            .find(|interactable| {
                interactable.thing_handle == key.thing_handle
                    && interactable.callbacks.contains("clicked")
            })
            .cloned()
            .or_else(|| self.usable_thing(thing_guid))
    }

    pub fn has_active_actor_targets(&self) -> bool {
        self.world_state
            .actors
            .values()
            .any(|actor| self.actor_can_attack_from_script_target(actor))
    }

    pub(crate) fn rollover_default_action_allowed(
        &self,
        player_guid: i32,
        target_guid: i32,
        game_type: u32,
    ) -> bool {
        self.rollover_default_action(player_guid, target_guid, game_type)
            .is_some()
    }

    /// The colour the thing under the cursor is highlighted with, from what clicking it would do.
    pub fn rollover_highlight_rgb(&self, target_guid: i32) -> [u8; 3] {
        let Some(game_type) = self.thing_game_types.get(&target_guid).copied() else {
            return rollover_highlight_rgb(None, u32::MAX);
        };
        let player_guid = self.current_player_guid();
        let action = (target_guid != player_guid)
            .then(|| self.rollover_default_action(player_guid, target_guid, game_type))
            .flatten();
        rollover_highlight_rgb(action, game_type)
    }

    pub(crate) fn rollover_default_action(
        &self,
        player_guid: i32,
        target_guid: i32,
        game_type: u32,
    ) -> Option<RolloverAction> {
        match game_type {
            THING_TYPE_ITEM | THING_TYPE_WEAPON | THING_TYPE_ARMOR => Some(RolloverAction::PickUp),
            THING_TYPE_PROP => Some(RolloverAction::Use),
            THING_TYPE_ACTOR | THING_TYPE_PLAYER => {
                let target = self.world_state.actor(target_guid)?;
                if target.flags & THING_AF_DEAD != 0 {
                    return None;
                }
                if target.flags & THING_AF_TALKTO != 0 {
                    return Some(RolloverAction::Use);
                }
                if game_type != THING_TYPE_PLAYER && target.flags & THING_AF_PICKUP != 0 {
                    return Some(RolloverAction::Use);
                }
                if target.flags & (THING_AF_TALKTO | THING_AF_NEUTRAL) != 0 {
                    return None;
                }
                if !self.actors_allied(player_guid, target_guid) {
                    Some(RolloverAction::Attack)
                } else if target.flags & THING_AF_STAKED != 0 {
                    Some(RolloverAction::StakedAlly)
                } else {
                    None
                }
            }
            THING_TYPE_CONTAINER => {
                let flags = self.world_state.thing(target_guid)?.container_flags;
                if flags & 1 != 0 {
                    None
                } else if flags & 2 != 0 {
                    // A breakable container is struck open.
                    Some(RolloverAction::Attack)
                } else {
                    Some(RolloverAction::Use)
                }
            }
            _ => None,
        }
    }

    pub(crate) fn rollover_candidate_allowed(
        &self,
        player_guid: i32,
        target_guid: i32,
        game_type: u32,
        discipline_flags: u32,
        max_distance: f32,
        swinging_actors: &BTreeSet<i32>,
        discipline_casting_actors: &BTreeSet<i32>,
    ) -> bool {
        if target_guid == 0 || target_guid == player_guid {
            return false;
        }
        if self.world_state.thing(target_guid).is_some_and(|thing| {
            // What someone has picked up is no longer where it lay.
            !thing.in_world
                || thing.removed
                || thing.render_flags & THING_RENDERFLAG_DONTRENDER != 0
        }) {
            return false;
        }
        let thing_flags = self
            .world_state
            .thing(target_guid)
            .map(|thing| thing.flags)
            .unwrap_or(0);
        if thing_flags & (THING_FLAG_REMOVE | THING_FLAG_NOHIGHLIGHT) != 0 {
            return false;
        }
        let sense = self
            .actor_additive_effect_type_value(player_guid, EFFECT_TYPE_SENSE, 0)
            .unwrap_or(0.0);
        let sense_byte = actor_effect_byte(sense);
        if thing_flags & THING_FLAG_SECRET != 0 && sense_byte == 0 {
            return false;
        }
        if thing_flags & THING_FLAG_TOPSECRET != 0 && sense_byte < 4 {
            return false;
        }
        if matches!(game_type, THING_TYPE_ACTOR | THING_TYPE_PLAYER) {
            let Some(target) = self.world_state.actor(target_guid) else {
                return false;
            };
            if target.flags & THING_AF_STARTHIDDEN != 0 {
                return false;
            }
            let visibility = actor_effective_visibility(
                self.actor_additive_effect_type_value(target_guid, EFFECT_TYPE_HIDE, 0)
                    .unwrap_or(0.0),
                swinging_actors.contains(&target_guid),
                discipline_casting_actors.contains(&target_guid),
                self.actor_has_active_movement(target_guid),
            );
            if actor_perception_blocks_target(sense, visibility as f32) {
                return false;
            }
        }
        if self.rollover_default_action_allowed(player_guid, target_guid, game_type) {
            return true;
        }
        let kind = runtime_kind_for_thing_type(game_type);
        self.discipline_object_target_allowed(
            player_guid,
            target_guid,
            kind,
            discipline_flags & !DISCIPLINE_TARGET_AREA,
            max_distance,
        )
    }

    /// Whether nothing stands between an actor's eyes and the middle of another one.
    pub(crate) fn actor_in_sight(
        &self,
        actor_guid: i32,
        actor_position: [f32; 3],
        target_guid: i32,
        target_position: [f32; 3],
        collision: &crate::WorldCollisionMesh,
    ) -> bool {
        let raised = |guid: i32, position: [f32; 3], share: f32| {
            let height = self.thing_top_height(guid);
            [position[0], position[1], position[2] + height * share]
        };
        let eyes = raised(actor_guid, actor_position, 0.7);
        let middle = raised(target_guid, target_position, 0.5);
        self.sees_point_of(
            actor_guid,
            glam::Vec3::from_array(eyes),
            target_guid,
            glam::Vec3::from_array(middle),
            collision,
        )
    }

    /// Whether neither a wall nor a thing hides `point` of `target_guid` from the `eyes` of
    /// `actor_guid`.
    pub(crate) fn sees_point_of(
        &self,
        actor_guid: i32,
        eyes: glam::Vec3,
        target_guid: i32,
        point: glam::Vec3,
        collision: &crate::WorldCollisionMesh,
    ) -> bool {
        if collision.hides(eyes.to_array(), point.to_array()) {
            return false;
        }
        let way = point - eyes;
        let Some(direction) = way.try_normalize() else {
            return true;
        };
        let ray = ScreenRay {
            origin: eyes,
            direction,
            max_distance: way.length(),
        };
        !self
            .world_state
            .things
            .values()
            .filter(|thing| thing.flags & THING_FLAG_BLOCKS_SIGHT != 0)
            .filter(|thing| thing.guid != actor_guid && thing.guid != target_guid)
            .filter_map(|thing| Some((thing.guid, self.thing_position(thing.guid)?)))
            .any(|(guid, position)| {
                self.ray_distance_to_runtime_thing(ray, guid, position)
                    .is_some()
            })
    }

    pub fn actor_can_perceive_target(
        &self,
        actor_guid: i32,
        target_guid: i32,
        swinging: bool,
        discipline_casting: bool,
    ) -> bool {
        let game_type = self
            .thing_game_types
            .get(&target_guid)
            .copied()
            .unwrap_or_else(|| {
                if self.world_state.actors.contains_key(&target_guid) {
                    THING_TYPE_ACTOR
                } else {
                    u32::MAX
                }
            });
        if !matches!(game_type, THING_TYPE_ACTOR | THING_TYPE_PLAYER) {
            return true;
        }
        let Some(target) = self.world_state.actor(target_guid) else {
            return false;
        };
        if target.flags & THING_AF_STARTHIDDEN != 0 {
            return false;
        }
        let visibility = actor_effective_visibility(
            self.actor_additive_effect_type_value(target_guid, EFFECT_TYPE_HIDE, 0)
                .unwrap_or(0.0),
            swinging,
            discipline_casting,
            self.actor_has_active_movement(target_guid),
        );
        let sense = self
            .actor_additive_effect_type_value(actor_guid, EFFECT_TYPE_SENSE, 0)
            .unwrap_or(0.0);
        !actor_perception_blocks_target(sense, visibility as f32)
    }

    pub fn screen_rollover_world_target(
        &self,
        camera: &re_scene::SceneDebugCamera,
        collision: &crate::WorldCollisionMesh,
        cursor: [f64; 2],
        width: u32,
        height: u32,
        swinging_actors: &BTreeSet<i32>,
        discipline_casting_actors: &BTreeSet<i32>,
    ) -> Option<i32> {
        let screen_ray =
            rollover_limited_screen_ray(screen_ray_from_camera(camera, cursor, width, height)?);
        let player_guid = self.current_player_guid();
        let selected_discipline_targeting = self.selected_discipline_targeting(player_guid);
        let (discipline_flags, discipline_max_distance) =
            selected_discipline_targeting.unwrap_or((DISCIPLINE_TARGET_AREA, 0.0));
        let mut candidates = Vec::new();
        for (&target_guid, &game_type) in &self.thing_game_types {
            if target_guid == 0 || target_guid == player_guid {
                continue;
            }
            let Some(position) = self.thing_position(target_guid) else {
                continue;
            };
            let Some(ray_distance) =
                self.ray_distance_to_runtime_thing(screen_ray, target_guid, position)
            else {
                continue;
            };
            candidates.push((ray_distance, target_guid, game_type));
        }
        candidates.sort_by(|(a, _, _), (b, _, _)| a.total_cmp(b));
        for (ray_distance, target_guid, game_type) in candidates {
            let thing_flags = self
                .world_state
                .thing(target_guid)
                .map(|thing| thing.flags)
                .unwrap_or(0);
            if !self.rollover_candidate_allowed(
                player_guid,
                target_guid,
                game_type,
                discipline_flags,
                discipline_max_distance,
                swinging_actors,
                discipline_casting_actors,
            ) {
                if thing_flags & THING_FLAG_BLOCKSELECT != 0 {
                    return None;
                }
                continue;
            }
            if !rollover_world_occlusion_clear(
                collision,
                screen_ray.origin,
                screen_ray.direction,
                ray_distance,
            ) {
                continue;
            }
            return Some(target_guid);
        }
        None
    }

    /// What a click on `thing_guid`, the thing under the cursor, does, if anything.
    pub fn click_target_for_thing(
        &self,
        thing_guid: i32,
        player_position: [f32; 3],
    ) -> Option<ClickTarget> {
        let player_guid = self.current_player_guid();
        if thing_guid == 0 || thing_guid == player_guid {
            return None;
        }
        if self.is_container(thing_guid) {
            return self
                .container_attack_target(thing_guid, player_position)
                .map(ClickTarget::Attack)
                .or_else(|| {
                    let interactable = self.openable_container(thing_guid)?;
                    Some(ClickTarget::Interactable(InteractionHit {
                        distance: interaction_distance(player_position, interactable.position),
                        interactable,
                    }))
                });
        }
        if let Some(interactable) = self.interactables().find(|interactable| {
            interactable.thing_handle as i32 == thing_guid
                && interactable.callbacks.contains("clicked")
        }) {
            return Some(ClickTarget::Interactable(InteractionHit {
                interactable: interactable.clone(),
                distance: interaction_distance(player_position, interactable.position),
            }));
        }
        if let Some(target) = self.teleporter_target_for_guid(thing_guid, player_position) {
            return Some(ClickTarget::Teleporter(target));
        }
        if let Some(interactable) = self.usable_thing(thing_guid) {
            return Some(ClickTarget::Interactable(InteractionHit {
                distance: interaction_distance(player_position, interactable.position),
                interactable,
            }));
        }
        if let Some(actor) = self.world_state.actor(thing_guid) {
            let target = self.combat_target_for_actor(actor, player_position)?;
            if actor.flags & THING_AF_STAKED != 0 {
                return Some(ClickTarget::Unstake(target));
            }
            let attackable = !self.world_state.players.contains_key(&thing_guid)
                && self.actor_is_attack_target(thing_guid);
            return attackable.then_some(ClickTarget::Attack(target));
        }
        self.item_targets(player_position)
            .into_iter()
            .find(|target| target.item_guid == thing_guid)
            .map(ClickTarget::Item)
    }

    /// Whether the cursor ray misses a thing. A click only reaches a thing through its collision
    /// shape, so one without a shape is always missed.
    pub fn cursor_ray_misses_thing(
        &self,
        camera: &re_scene::SceneDebugCamera,
        cursor: [f64; 2],
        width: u32,
        height: u32,
        thing_guid: i32,
    ) -> bool {
        let Some(screen_ray) = screen_ray_from_camera(camera, cursor, width, height) else {
            return false;
        };
        self.screen_ray_misses_thing(screen_ray, thing_guid)
    }

    pub(crate) fn screen_ray_misses_thing(&self, screen_ray: ScreenRay, thing_guid: i32) -> bool {
        let Some(thing) = self.world_state.thing(thing_guid) else {
            return false;
        };
        if !thing.has_collision_shape() {
            return true;
        }
        let Some(position) = self.thing_position(thing_guid) else {
            return false;
        };
        self.ray_distance_to_runtime_thing(screen_ray, thing_guid, position)
            .is_none()
    }

    pub fn game_screen_click_target(
        &self,
        camera: &re_scene::SceneDebugCamera,
        collision: &crate::WorldCollisionMesh,
        cursor: [f64; 2],
        width: u32,
        height: u32,
        player_position: [f32; 3],
    ) -> Option<ClickTarget> {
        let view_projection =
            glam::Mat4::from_cols_array_2d(&camera.view_projection_matrix(width, height));
        let screen_ray = screen_ray_from_camera(camera, cursor, width, height);
        let radius_scale = screen_pick_radius_scale(width, height);
        let mut candidates = Vec::new();

        for interactable in self
            .interactables()
            .filter(|interactable| self.interactable_takes_click(interactable))
        {
            let pick_position = interactable
                .trigger_bounds
                .map(TriggerBounds::center)
                .unwrap_or(interactable.position);
            let Some((screen_distance, sample_position)) = screen_pick_distance_for_z_offsets(
                view_projection,
                cursor,
                width,
                height,
                pick_position,
                &[0.0, 40.0, 80.0],
            ) else {
                continue;
            };
            if screen_distance > SCREEN_INTERACTION_RADIUS_PX * radius_scale {
                continue;
            }
            if !world_position_visible_from_camera(camera, collision, sample_position) {
                continue;
            }
            candidates.push((
                screen_distance,
                ClickTarget::Interactable(InteractionHit {
                    interactable: interactable.clone(),
                    distance: interaction_distance(player_position, interactable.position),
                }),
            ));
        }

        for target in self.teleporter_targets(player_position) {
            let Some((screen_distance, sample_position)) = screen_pick_distance_for_z_offsets(
                view_projection,
                cursor,
                width,
                height,
                target.position,
                &[0.0, 60.0, 120.0],
            ) else {
                continue;
            };
            if screen_distance > SCREEN_INTERACTION_RADIUS_PX * radius_scale {
                continue;
            }
            if !world_position_visible_from_camera(camera, collision, sample_position) {
                continue;
            }
            candidates.push((screen_distance, ClickTarget::Teleporter(target)));
        }

        for target in self.item_targets(player_position) {
            let Some((screen_distance, sample_position)) = screen_pick_distance_for_z_offsets(
                view_projection,
                cursor,
                width,
                height,
                target.position,
                &[0.0, 12.0, 24.0],
            ) else {
                continue;
            };
            if screen_distance <= SCREEN_ITEM_RADIUS_PX * radius_scale {
                if !world_position_visible_from_camera(camera, collision, sample_position) {
                    continue;
                }
                candidates.push((screen_distance, ClickTarget::Item(target)));
            }
        }

        let player_guid = self.current_player_guid();
        for target in self
            .combat_targets(player_position)
            .into_iter()
            .filter(|target| target.actor_guid != player_guid)
            .filter(|target| {
                self.world_state
                    .actor(target.actor_guid)
                    .is_some_and(|actor| actor.flags & THING_AF_STAKED != 0)
            })
        {
            let Some(screen_ray) = screen_ray else {
                continue;
            };
            let bounds = self.actor_render_bounds.get(&target.actor_guid).copied();
            let shape = actor_pick_shape_from_render_bounds(target.position, bounds);
            let Some(ray_distance) = ray_hits_vertical_cylinder(
                screen_ray.origin,
                screen_ray.direction,
                screen_ray.max_distance.min(ACTOR_PICK_RAY_MAX_DISTANCE),
                shape.base,
                shape.radius,
                shape.height,
            ) else {
                continue;
            };
            let hit_position = (screen_ray.origin + screen_ray.direction * ray_distance).to_array();
            if !world_segment_visible_with_padding(
                collision,
                screen_ray.origin,
                glam::Vec3::from_array(hit_position),
                8.0,
            ) {
                continue;
            }
            candidates.push((
                ray_distance / ACTOR_PICK_RAY_MAX_DISTANCE,
                ClickTarget::Unstake(target),
            ));
        }

        for target in self
            .combat_targets(player_position)
            .into_iter()
            .filter(|target| {
                target.actor_guid != player_guid
                    && !self.world_state.players.contains_key(&target.actor_guid)
            })
            .filter(|target| self.actor_is_attack_target(target.actor_guid))
        {
            let Some(screen_ray) = screen_ray else {
                continue;
            };
            let bounds = self.actor_render_bounds.get(&target.actor_guid).copied();
            let shape = actor_pick_shape_from_render_bounds(target.position, bounds);
            let Some(ray_distance) = ray_hits_vertical_cylinder(
                screen_ray.origin,
                screen_ray.direction,
                screen_ray.max_distance.min(ACTOR_PICK_RAY_MAX_DISTANCE),
                shape.base,
                shape.radius,
                shape.height,
            ) else {
                continue;
            };
            let hit_position = (screen_ray.origin + screen_ray.direction * ray_distance).to_array();
            if !world_segment_visible_with_padding(
                collision,
                screen_ray.origin,
                glam::Vec3::from_array(hit_position),
                8.0,
            ) {
                continue;
            }
            candidates.push((
                ray_distance / ACTOR_PICK_RAY_MAX_DISTANCE,
                ClickTarget::Attack(target),
            ));
        }

        candidates
            .into_iter()
            .filter(|(_, target)| {
                screen_ray.is_none_or(|ray| !self.screen_ray_misses_thing(ray, target.thing_guid()))
            })
            .min_by(|(a_distance, a_target), (b_distance, b_target)| {
                a_distance
                    .total_cmp(b_distance)
                    .then_with(|| a_target.priority().cmp(&b_target.priority()))
            })
            .map(|(_, target)| target)
    }

    /// An actor, or a container that has to be broken, as something to attack.
    pub fn actor_target_for_guid(
        &self,
        actor_guid: i32,
        reference_position: [f32; 3],
    ) -> Option<CombatTarget> {
        let Some(actor) = self.world_state.actor(actor_guid) else {
            return self.container_attack_target(actor_guid, reference_position);
        };
        self.combat_target_for_actor(actor, reference_position)
    }

    pub(crate) fn proximity_query_overlaps_thing(
        &self,
        trigger_guid: i32,
        trigger_position: [f32; 3],
        candidate_guid: i32,
        candidate_position: [f32; 3],
    ) -> bool {
        let Some(trigger) = self.world_state.thing(trigger_guid) else {
            return false;
        };
        let Some(candidate) = self.world_state.thing(candidate_guid) else {
            return false;
        };
        if !candidate.in_world
            || candidate.flags & THING_FLAG_DISABLECOLLIDE != 0
            || !(THING_COLLIDE_SPHERE..=THING_COLLIDE_BBOX).contains(&candidate.collide_type)
        {
            return false;
        }

        let query_radius = self
            .thing_proximity_radius_bits
            .get(&trigger_guid)
            .copied()
            .map(f32::from_bits)
            .unwrap_or(0.0);
        let candidate_radius = f32::from_bits(candidate.collide_radius_bits);
        let candidate_height = f32::from_bits(candidate.collide_height_bits);
        if !query_radius.is_finite()
            || query_radius < 0.0
            || !candidate_radius.is_finite()
            || candidate_radius < 0.0
            || !candidate_height.is_finite()
            || candidate_height < 0.0
        {
            return false;
        }

        let planar_overlaps =
            |left: [f32; 3], left_radius: f32, right: [f32; 3], right_radius: f32| {
                let dx = left[0] - right[0];
                let dy = left[1] - right[1];
                let radius = left_radius + right_radius;
                dx * dx + dy * dy <= radius * radius
            };
        let sphere_overlaps_bbox = |center: [f32; 3], radius: f32| {
            let Some(bounds) = self.thing_render_bounds.get(&candidate_guid).copied() else {
                return false;
            };
            let orientation = self.thing_orientation(candidate_guid).unwrap_or([0.0; 3]);
            let relative = [
                center[0] - candidate_position[0],
                center[1] - candidate_position[1],
                center[2] - candidate_position[2],
            ];
            let Some(local) =
                re_scene::thing_inverse_transform_vector_for_orientation(orientation, relative)
            else {
                return false;
            };
            (0..3).all(|axis| {
                local[axis] - radius <= bounds.max[axis] && local[axis] + radius >= bounds.min[axis]
            })
        };

        if trigger.collide_type != THING_COLLIDE_CYL {
            return match candidate.collide_type {
                THING_COLLIDE_SPHERE => {
                    let dx = trigger_position[0] - candidate_position[0];
                    let dy = trigger_position[1] - candidate_position[1];
                    let dz = trigger_position[2] - candidate_position[2];
                    let radius = query_radius + candidate_radius;
                    dx * dx + dy * dy + dz * dz <= radius * radius
                }
                THING_COLLIDE_CYL => {
                    candidate_position[2] + candidate_height + query_radius >= trigger_position[2]
                        && trigger_position[2] + query_radius >= candidate_position[2]
                        && planar_overlaps(
                            trigger_position,
                            query_radius,
                            candidate_position,
                            candidate_radius,
                        )
                }
                THING_COLLIDE_BBOX => sphere_overlaps_bbox(trigger_position, query_radius),
                _ => false,
            };
        }

        let query_height = f32::from_bits(trigger.collide_height_bits);
        if !query_height.is_finite() || query_height < 0.0 {
            return false;
        }
        match candidate.collide_type {
            THING_COLLIDE_SPHERE => {
                candidate_position[2] + candidate_radius >= trigger_position[2]
                    && trigger_position[2] + query_height + candidate_radius
                        >= candidate_position[2]
                    && planar_overlaps(
                        trigger_position,
                        query_radius,
                        candidate_position,
                        candidate_radius,
                    )
            }
            THING_COLLIDE_CYL => {
                trigger_position[2] + query_height >= candidate_position[2]
                    && candidate_position[2] + candidate_height >= trigger_position[2]
                    && planar_overlaps(
                        trigger_position,
                        query_radius,
                        candidate_position,
                        candidate_radius,
                    )
            }
            THING_COLLIDE_BBOX => {
                let Some(bounds) = self.thing_render_bounds.get(&candidate_guid).copied() else {
                    return false;
                };
                let orientation = self.thing_orientation(candidate_guid).unwrap_or([0.0; 3]);
                let endpoint_a = [
                    trigger_position[0] - candidate_position[0],
                    trigger_position[1] - candidate_position[1],
                    trigger_position[2] + query_radius - candidate_position[2],
                ];
                let endpoint_b = [
                    trigger_position[0] - candidate_position[0],
                    trigger_position[1] - candidate_position[1],
                    trigger_position[2] + query_height - query_radius - candidate_position[2],
                ];
                let Some(local_a) = re_scene::thing_inverse_transform_vector_for_orientation(
                    orientation,
                    endpoint_a,
                ) else {
                    return false;
                };
                let Some(local_b) = re_scene::thing_inverse_transform_vector_for_orientation(
                    orientation,
                    endpoint_b,
                ) else {
                    return false;
                };
                (0..3).all(|axis| {
                    local_a[axis].min(local_b[axis]) - query_radius <= bounds.max[axis]
                        && local_a[axis].max(local_b[axis]) + query_radius >= bounds.min[axis]
                })
            }
            _ => false,
        }
    }

    pub(crate) fn proximity_query_result_distance(
        &self,
        trigger_guid: i32,
        trigger_position: [f32; 3],
        candidate_guid: i32,
        candidate_position: [f32; 3],
    ) -> Option<f32> {
        if !self.proximity_query_overlaps_thing(
            trigger_guid,
            trigger_position,
            candidate_guid,
            candidate_position,
        ) {
            return None;
        }
        let trigger = self.world_state.thing(trigger_guid)?;
        let candidate = self.world_state.thing(candidate_guid)?;
        if candidate.collide_type == THING_COLLIDE_BBOX {
            return Some(0.0);
        }
        let dx = trigger_position[0] - candidate_position[0];
        let dy = trigger_position[1] - candidate_position[1];
        if trigger.collide_type != THING_COLLIDE_CYL
            && candidate.collide_type == THING_COLLIDE_SPHERE
        {
            let dz = trigger_position[2] - candidate_position[2];
            Some((dx * dx + dy * dy + dz * dz).sqrt())
        } else {
            Some((dx * dx + dy * dy).sqrt())
        }
    }

    pub fn clear_actor_targeters(
        &mut self,
        target_guid: i32,
        reason: &'static str,
    ) -> Vec<ActorTargetClearReport> {
        if target_guid == 0 {
            return Vec::new();
        }
        let reports = self
            .world_state
            .actors
            .values()
            .filter(|actor| {
                actor.target_guid == Some(target_guid)
                    || actor
                        .action_attack
                        .is_some_and(|action| action.target_guid == target_guid)
            })
            .map(|actor| ActorTargetClearReport {
                actor_guid: actor.guid,
                target_guid,
                reason,
                distance: None,
                break_distance: None,
            })
            .collect::<Vec<_>>();
        for report in &reports {
            self.clear_actor_combat_target(report.actor_guid);
        }
        reports
    }

    pub(crate) fn seed_actor_target(&mut self, actor_guid: i32, target_guid: i32) {
        let target_state_known = !self.sessions.is_empty();
        let previous_target = self.sessions.first().and_then(|session| {
            session
                .session
                .script_runtime
                .host()
                .actor_target_guid(actor_guid)
        });
        let next_target = (target_guid != 0).then_some(target_guid);
        for session in &mut self.sessions {
            session
                .session
                .script_runtime
                .host_mut()
                .seed_actor_target(actor_guid, target_guid);
        }
        if target_state_known && previous_target != next_target {
            self.mark_ai_update_due(actor_guid, re_core::clock::now());
        }
        if next_target.is_some() {
            self.set_pets_on(actor_guid, target_guid);
        }
    }

    /// Pets go for whatever their master goes for, unless they are out of their minds.
    fn set_pets_on(&mut self, master_guid: i32, target_guid: i32) {
        let Some(pets) = self.actor_pet_master_slots.get(&master_guid).copied() else {
            return;
        };
        for pet_guid in pets {
            let minds = pet_guid != 0
                && pet_guid != target_guid
                && self.world_state.actor(pet_guid).is_some_and(|pet| {
                    pet.target_guid != Some(target_guid)
                        && !pet.ai_mode_locked
                        && !matches!(
                            pet.ai_mode_raw,
                            Some(
                                AI_MODE_RAW_FRENZIED
                                    | AI_MODE_RAW_MESMERIZED
                                    | AI_MODE_RAW_DAZED
                                    | AI_MODE_RAW_AFRAID
                            )
                        )
                });
            if minds {
                self.world_state
                    .apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
                        actor_guid: pet_guid,
                        target_guid,
                    });
                self.seed_actor_target(pet_guid, target_guid);
            }
        }
    }

    pub(crate) fn nearest_interaction(
        &self,
        position: [f32; 3],
        radius: f32,
    ) -> Option<InteractionHit> {
        self.nearest_interactions(position, radius)
            .into_iter()
            .next()
    }

    pub fn nearest_clicked_interaction(
        &self,
        position: [f32; 3],
        radius: f32,
    ) -> Option<InteractionHit> {
        self.nearest_interactions(position, radius)
            .into_iter()
            .find(|hit| self.interactable_takes_click(&hit.interactable))
    }

    /// Whether a click near a thing may be meant for it. An opened container takes none.
    fn interactable_takes_click(&self, interactable: &Interactable) -> bool {
        interactable.callbacks.contains("clicked")
            && i32::try_from(interactable.thing_handle)
                .ok()
                .and_then(|thing_guid| self.world_state.thing(thing_guid))
                .is_none_or(|thing| !thing.is_opened_container())
    }

    pub fn best_interaction(&self, query: InteractionQuery, radius: f32) -> Option<InteractionHit> {
        self.nearest_interaction(query.player_position, radius)
            .or_else(|| self.targeted_interaction(query, radius))
            .or_else(|| self.nearest_exit_interaction(query.player_position, radius.max(1024.0)))
            .or_else(|| self.nearest_interaction(query.player_position, radius.max(768.0)))
    }

    pub fn nearest_interactions(&self, position: [f32; 3], radius: f32) -> Vec<InteractionHit> {
        let radius = radius.max(0.0);
        let mut hits = self
            .interactables()
            .filter_map(|interactable| {
                let distance = interaction_distance(position, interactable.position);
                (distance <= radius).then_some(InteractionHit {
                    interactable: interactable.clone(),
                    distance,
                })
            })
            .collect::<Vec<_>>();
        hits.sort_by(|a, b| a.distance.total_cmp(&b.distance));
        hits
    }

    pub(crate) fn targeted_interaction(
        &self,
        query: InteractionQuery,
        radius: f32,
    ) -> Option<InteractionHit> {
        let forward = normalize_interaction_vector([
            query.camera_forward[0],
            query.camera_forward[1],
            query.camera_forward[2] * 0.55,
        ])?;
        let max_forward = radius.max(4096.0);
        let max_lateral = radius.max(512.0);
        let mut hits = self
            .interactables()
            .filter_map(|interactable| {
                let to = [
                    interactable.position[0] - query.camera_eye[0],
                    interactable.position[1] - query.camera_eye[1],
                    (interactable.position[2] - query.camera_eye[2]) * 0.55,
                ];
                let forward_distance = interaction_dot(to, forward);
                if !(0.0..=max_forward).contains(&forward_distance) {
                    return None;
                }
                let lateral = interaction_lateral_distance(to, forward, forward_distance);
                if lateral > max_lateral {
                    return None;
                }
                let player_distance =
                    interaction_distance(query.player_position, interactable.position);
                let exit_bonus = if interactable.is_exit_like() {
                    -48.0
                } else {
                    0.0
                };
                let score = lateral + forward_distance * 0.025 + exit_bonus;
                Some((
                    score,
                    InteractionHit {
                        interactable: interactable.clone(),
                        distance: player_distance,
                    },
                ))
            })
            .collect::<Vec<_>>();
        hits.sort_by(|a, b| a.0.total_cmp(&b.0));
        hits.into_iter().map(|(_, hit)| hit).next()
    }

    pub fn interaction_diagnostic(&self, query: InteractionQuery, radius: f32) -> String {
        let interactable_count = self.interactables().count();
        let nearest = self.nearest_interaction(query.player_position, f32::INFINITY);
        let nearest_exit = self
            .nearest_interactions(query.player_position, f32::INFINITY)
            .into_iter()
            .find(|hit| hit.interactable.is_exit_like());
        format!(
            "interact radius={:.1} none interactables={} nearest={} nearest_exit={} player={:.1},{:.1},{:.1} eye={:.1},{:.1},{:.1} forward={:.2},{:.2},{:.2}",
            radius,
            interactable_count,
            format_interaction_hit(nearest.as_ref()),
            format_interaction_hit(nearest_exit.as_ref()),
            query.player_position[0],
            query.player_position[1],
            query.player_position[2],
            query.camera_eye[0],
            query.camera_eye[1],
            query.camera_eye[2],
            query.camera_forward[0],
            query.camera_forward[1],
            query.camera_forward[2],
        )
    }

    /// Whether `user_guid`, standing at `user_position`, can use `interactable`: the edges of
    /// their collide shapes are within reach across the floor and the shapes share some
    /// height.
    pub fn use_target_in_reach(
        &self,
        user_guid: i32,
        user_position: [f32; 3],
        interactable: &Interactable,
    ) -> bool {
        let thing_guid = i32::try_from(interactable.thing_handle).unwrap_or(0);
        let thing_position = self
            .thing_position(thing_guid)
            .unwrap_or(interactable.position);
        self.thing_in_reach(user_guid, user_position, thing_guid, thing_position)
    }

    pub(crate) fn thing_in_reach(
        &self,
        user_guid: i32,
        user_position: [f32; 3],
        thing_guid: i32,
        thing_position: [f32; 3],
    ) -> bool {
        if self.world_state.thing(thing_guid).is_some() {
            return self.actor_collision_shapes_overlap_within_range(
                user_guid,
                user_position,
                thing_guid,
                thing_position,
                USE_REACH,
            );
        }
        let dx = user_position[0] - thing_position[0];
        let dy = user_position[1] - thing_position[1];
        (dx * dx + dy * dy).sqrt() - self.actor_collision_radius(user_guid) <= USE_REACH
    }

    /// Where `user_guid` walks to use `interactable`.
    pub fn use_approach_point(
        &self,
        user_guid: i32,
        user_position: [f32; 3],
        interactable: &Interactable,
        collision: &crate::WorldCollisionMesh,
    ) -> Option<[f32; 3]> {
        let thing_guid = i32::try_from(interactable.thing_handle).unwrap_or(0);
        self.thing_approach_point(
            user_guid,
            user_position,
            thing_guid,
            interactable.position,
            collision,
        )
    }

    /// Where `user_guid` walks to get to a thing (at `placed` when its position is not known):
    /// the floor under it, or failing that the floor just before it on the user's side, then a
    /// little further back. `None` when no floor is found there (or the thing is an actor
    /// standing on none).
    pub fn thing_approach_point(
        &self,
        user_guid: i32,
        user_position: [f32; 3],
        thing_guid: i32,
        placed: [f32; 3],
        collision: &crate::WorldCollisionMesh,
    ) -> Option<[f32; 3]> {
        let thing = self.thing_position(thing_guid).unwrap_or(placed);
        let thing_state = self.world_state.thing(thing_guid);
        let floor_below = |x: f32, y: f32, z: f32, depth: f32| {
            collision
                .walk_floor_near(x, y, z + USE_FLOOR_PROBE_RISE, 0.0, depth)
                .map(|hit| [x, y, hit.z])
        };
        let thing_radius = thing_state
            .map(|state| f32::from_bits(state.collide_radius_bits))
            .filter(|radius| radius.is_finite() && *radius >= 0.0)
            .unwrap_or(0.0);
        let thing_depth = match thing_state.map(|state| state.collide_type) {
            Some(THING_COLLIDE_SPHERE) => USE_FLOOR_PROBE_DEPTH + thing_radius,
            Some(THING_COLLIDE_BBOX) => {
                let min_z = self
                    .thing_render_bounds
                    .get(&thing_guid)
                    .map(|bounds| bounds.min[2].min(bounds.max[2]))
                    .unwrap_or(0.0);
                USE_FLOOR_PROBE_DEPTH - min_z
            }
            _ => USE_FLOOR_PROBE_DEPTH,
        };
        if let Some(point) = floor_below(thing[0], thing[1], thing[2], thing_depth) {
            return Some(point);
        }
        if matches!(
            self.thing_game_types.get(&thing_guid),
            Some(&(THING_TYPE_ACTOR | THING_TYPE_PLAYER))
        ) {
            return None;
        }
        let to_thing = [thing[0] - user_position[0], thing[1] - user_position[1]];
        let length = (to_thing[0] * to_thing[0] + to_thing[1] * to_thing[1]).sqrt();
        if !(length > 0.0) {
            return None;
        }
        let direction = [to_thing[0] / length, to_thing[1] / length];
        let user_radius = self.actor_collision_radius(user_guid);
        [
            thing_radius,
            thing_radius + user_radius + USE_APPROACH_CLEARANCE,
        ]
        .into_iter()
        .find_map(|back_off| {
            let x = thing[0] - direction[0] * back_off;
            let y = thing[1] - direction[1] * back_off;
            floor_below(x, y, thing[2], USE_FLOOR_PROBE_DEPTH)
                .or_else(|| floor_below(x, y, user_position[2], USE_FLOOR_PROBE_DEPTH))
        })
    }

    /// `user_guid` clicks a thing. Answers with how many scripts heard of it.
    /// Whether anything comes of a click on `thing_guid` beside the player walking up to it.
    pub fn hears_clicks(&self, thing_guid: i32) -> bool {
        self.is_container(thing_guid)
            || self
                .teleporter_target_for_guid(thing_guid, [0.0; 3])
                .is_some()
            || u32::try_from(thing_guid).is_ok_and(|handle| {
                self.sessions.iter().any(|session| {
                    let session = &session.session;
                    !session
                        .thing_capture_callback_targets(handle, "clicked")
                        .is_empty()
                })
            })
    }

    pub(crate) fn click(&mut self, thing_handle: u32, user_guid: i32) -> (usize, ScriptEffects) {
        let mut effects = ScriptEffects::default();
        let mut invocations = 0;
        // A script of any scene layer may have taken hold of the thing.
        for session_index in 0..self.sessions.len() {
            let session = &mut self.sessions[session_index].session;
            let heard = session.clicked(thing_handle, user_guid).len();
            if heard != 0 {
                invocations += heard;
                effects.extend(self.collect_post_callback_effects(session_index));
            }
        }
        (invocations, effects)
    }

    pub fn activate_interactable(&mut self, interactable: &Interactable) -> InteractionReport {
        let thing_guid = i32::try_from(interactable.thing_handle).unwrap_or(0);
        if self.is_container(thing_guid) {
            let effects = self.open_container(thing_guid, self.current_player_guid());
            return InteractionReport {
                callback_name: "opened".to_owned(),
                invocations: 1,
                new_world_commands: effects.new_world_commands,
                render_updates: effects.render_updates,
                sequence_events: effects.sequence_events,
            };
        }
        let clicked = interactable.callbacks.contains("clicked");
        let player_guid = self.current_player_guid();
        let (invocations, effects) = if clicked {
            self.click(interactable.thing_handle, player_guid)
        } else {
            let session_index = interactable.session_index;
            let session = self.sessions.get_mut(session_index);
            let heard = session.map_or(0, |session| {
                let session = &mut session.session;
                session
                    .entered(interactable.thing_handle, player_guid)
                    .len()
            });
            let effects = match heard {
                0 => ScriptEffects::default(),
                _ => self.collect_post_callback_effects(session_index),
            };
            (heard, effects)
        };
        let callback_name = if clicked { "clicked" } else { "entered" };
        InteractionReport {
            callback_name: callback_name.to_owned(),
            invocations,
            new_world_commands: effects.new_world_commands,
            render_updates: effects.render_updates,
            sequence_events: effects.sequence_events,
        }
    }
}
