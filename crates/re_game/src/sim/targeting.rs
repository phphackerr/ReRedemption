//! Picking, line of sight, AI target/approach geometry and combat rolls.

use super::*;

#[derive(Debug, Clone, Copy)]
pub struct ScreenRay {
    pub origin: glam::Vec3,
    pub direction: glam::Vec3,
    pub max_distance: f32,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct ActorPickShape {
    pub base: glam::Vec3,
    pub radius: f32,
    pub height: f32,
}

pub fn screen_ray_from_camera(
    camera: &re_scene::SceneDebugCamera,
    cursor: [f64; 2],
    width: u32,
    height: u32,
) -> Option<ScreenRay> {
    let width_f = width.max(1) as f32;
    let height_f = height.max(1) as f32;
    let ndc_x = (cursor[0] as f32 / width_f) * 2.0 - 1.0;
    let ndc_y = 1.0 - (cursor[1] as f32 / height_f) * 2.0;
    let view_projection =
        glam::Mat4::from_cols_array_2d(&camera.view_projection_matrix(width, height));
    let inverse = view_projection.inverse();
    let far = inverse.project_point3(glam::Vec3::new(ndc_x, ndc_y, 1.0));
    if !far.is_finite() {
        return None;
    }
    let origin = glam::Vec3::from_array(camera.eye_position());
    let direction = (far - origin).try_normalize()?;
    let max_distance = (camera.max_distance + camera.distance * 2.0).max(4096.0);
    Some(ScreenRay {
        origin,
        direction,
        max_distance,
    })
}

pub(crate) fn actor_pick_shape_from_render_bounds(
    position: [f32; 3],
    bounds: Option<TriggerBounds>,
) -> ActorPickShape {
    let Some(bounds) = bounds else {
        return ActorPickShape {
            base: glam::Vec3::new(position[0], position[1], position[2]),
            radius: 40.0,
            height: ACTOR_PICK_HEIGHT_MIN,
        };
    };
    // The bounds sit around the actor (offsets from its position), so the body stands
    // wherever the actor is now.
    let half_x = ((bounds.max[0] - bounds.min[0]).abs() * 0.5).max(0.0);
    let half_y = ((bounds.max[1] - bounds.min[1]).abs() * 0.5).max(0.0);
    let radius = half_x
        .max(half_y)
        .clamp(ACTOR_PICK_RADIUS_MIN, ACTOR_PICK_RADIUS_MAX);
    let base_z = (position[2] + bounds.min[2]).min(position[2]);
    let height = ((position[2] + bounds.max[2]).max(position[2] + ACTOR_PICK_HEIGHT_MIN) - base_z)
        .max(ACTOR_PICK_HEIGHT_MIN);
    ActorPickShape {
        base: glam::Vec3::new(position[0], position[1], base_z),
        radius,
        height,
    }
}

pub(crate) fn actor_pick_position_from_render_bounds(
    position: [f32; 3],
    bounds: TriggerBounds,
) -> [f32; 3] {
    let shape = actor_pick_shape_from_render_bounds(position, Some(bounds));
    [shape.base.x, shape.base.y, shape.base.z]
}

pub(crate) fn ray_hits_oriented_local_aabb(
    origin: glam::Vec3,
    direction: glam::Vec3,
    max_distance: f32,
    position: glam::Vec3,
    orientation_degrees: [f32; 3],
    local_bounds: TriggerBounds,
) -> Option<f32> {
    if !position.is_finite() || !orientation_degrees.iter().all(|value| value.is_finite()) {
        return None;
    }
    let world_origin = (origin - position).to_array();
    let local_origin = re_scene::thing_inverse_transform_vector_for_orientation(
        orientation_degrees,
        world_origin,
    )?;
    let local_direction = re_scene::thing_inverse_transform_vector_for_orientation(
        orientation_degrees,
        direction.to_array(),
    )?;
    ray_hits_aabb(
        glam::Vec3::from_array(local_origin),
        glam::Vec3::from_array(local_direction),
        max_distance,
        local_bounds,
    )
}

pub(crate) fn ray_hits_sphere(
    origin: glam::Vec3,
    direction: glam::Vec3,
    max_distance: f32,
    center: glam::Vec3,
    radius: f32,
) -> Option<f32> {
    if !origin.is_finite()
        || !direction.is_finite()
        || !center.is_finite()
        || !max_distance.is_finite()
        || max_distance < 0.0
        || !radius.is_finite()
        || radius < 0.0
    {
        return None;
    }
    let direction = direction.try_normalize()?;
    let offset = origin - center;
    let b = offset.dot(direction);
    let c = offset.length_squared() - radius * radius;
    let discriminant = b * b - c;
    if discriminant < 0.0 {
        return None;
    }
    let root = discriminant.sqrt();
    let near = -b - root;
    let far = -b + root;
    let distance = if near >= 0.0 { near } else { far };
    (distance.is_finite() && distance >= 0.0 && distance <= max_distance).then_some(distance)
}

/// How far along its way something flying meets a ball. What starts inside and flies outwards
/// has nothing to meet.
pub(crate) fn flight_meets_sphere(
    origin: glam::Vec3,
    direction: glam::Vec3,
    length: f32,
    center: glam::Vec3,
    radius: f32,
) -> Option<f32> {
    let nearest = (center - origin).dot(direction);
    if !(0.0..=length + radius).contains(&nearest) {
        return None;
    }
    let aside = (origin + direction * nearest).distance(center);
    if aside >= radius {
        return None;
    }
    let distance = nearest - (radius * radius - aside * aside).sqrt();
    Some(if (0.0..=length).contains(&distance) {
        distance
    } else {
        0.0
    })
}

/// How far along its way something flying meets an upright cylinder. What starts inside and
/// flies away from the middle, or straight up, has nothing to meet.
pub(crate) fn flight_meets_cylinder(
    origin: glam::Vec3,
    direction: glam::Vec3,
    length: f32,
    base: glam::Vec3,
    radius: f32,
    height: f32,
) -> Option<f32> {
    let (near, far) = if direction.z == 0.0 {
        if origin.z < base.z || origin.z > base.z + height {
            return None;
        }
        (0.0, length)
    } else {
        let floor = (base.z - origin.z) / direction.z;
        let top = (base.z + height - origin.z) / direction.z;
        let (first, last) = (floor.min(top), floor.max(top));
        if last < 0.0 || first > length {
            return None;
        }
        (first.max(0.0), last.min(length))
    };
    let middle = (base - origin).truncate();
    let nearest = middle.length() / middle.normalize_or_zero().dot(direction.truncate());
    if !(0.0..=length + radius).contains(&nearest) {
        return None;
    }
    let nearest = nearest.clamp(near, far);
    let aside = (middle - direction.truncate() * nearest).length();
    (aside < radius).then(|| (nearest - (radius - aside)).clamp(0.0, length))
}

pub(crate) fn ray_hits_vertical_cylinder(
    origin: glam::Vec3,
    direction: glam::Vec3,
    max_distance: f32,
    base: glam::Vec3,
    radius: f32,
    height: f32,
) -> Option<f32> {
    if !origin.is_finite()
        || !direction.is_finite()
        || !base.is_finite()
        || !max_distance.is_finite()
        || max_distance < 0.0
    {
        return None;
    }
    let direction = direction.try_normalize()?;
    let radius = radius.max(0.0);
    let mut min_z = base.z;
    let mut max_z = base.z + height;
    if max_z < min_z {
        std::mem::swap(&mut min_z, &mut max_z);
    }

    let mut nearest = None;
    let mut consider = |candidate: f32| {
        if candidate < -0.0001 || candidate > max_distance + 0.0001 {
            return;
        }
        let candidate = candidate.max(0.0);
        let z = origin.z + direction.z * candidate;
        if z < min_z - 0.0001 || z > max_z + 0.0001 {
            return;
        }
        if nearest.is_none_or(|current| candidate < current) {
            nearest = Some(candidate);
        }
    };

    let ox = origin.x - base.x;
    let oy = origin.y - base.y;
    let inside_xy = ox * ox + oy * oy <= radius * radius + 0.0001;
    if inside_xy && origin.z >= min_z - 0.0001 && origin.z <= max_z + 0.0001 {
        consider(0.0);
    }

    let a = direction.x * direction.x + direction.y * direction.y;
    let b = 2.0 * (ox * direction.x + oy * direction.y);
    let c = ox * ox + oy * oy - radius * radius;
    if a.abs() > 0.0001 {
        let discriminant = b * b - 4.0 * a * c;
        if discriminant >= 0.0 {
            let root = discriminant.sqrt();
            let inv = 1.0 / (2.0 * a);
            consider((-b - root) * inv);
            consider((-b + root) * inv);
        }
    }

    if direction.z.abs() > 0.0001 {
        for z in [min_z, max_z] {
            let candidate = (z - origin.z) / direction.z;
            if candidate < -0.0001 || candidate > max_distance + 0.0001 {
                continue;
            }
            let x = origin.x + direction.x * candidate - base.x;
            let y = origin.y + direction.y * candidate - base.y;
            if x * x + y * y <= radius * radius + 0.0001 {
                if nearest.is_none_or(|current| candidate.max(0.0) < current) {
                    nearest = Some(candidate.max(0.0));
                }
            }
        }
    }

    nearest
}

pub(crate) fn screen_pick_radius_scale(width: u32, height: u32) -> f32 {
    (width.min(height).max(1) as f32 / 720.0).clamp(1.0, 2.0)
}

pub(crate) fn screen_pick_distance_for_z_offsets(
    view_projection: glam::Mat4,
    cursor: [f64; 2],
    width: u32,
    height: u32,
    position: [f32; 3],
    z_offsets: &[f32],
) -> Option<(f32, [f32; 3])> {
    let cursor = glam::Vec2::new(cursor[0] as f32, cursor[1] as f32);
    z_offsets
        .iter()
        .filter_map(|z_offset| {
            let sample = [position[0], position[1], position[2] + *z_offset];
            let screen = project_world_position_to_screen(view_projection, width, height, sample)?;
            Some(((glam::Vec2::from_array(screen) - cursor).length(), sample))
        })
        .min_by(|(a, _), (b, _)| a.total_cmp(b))
}

pub(crate) fn world_position_visible_from_camera(
    camera: &re_scene::SceneDebugCamera,
    collision: &crate::WorldCollisionMesh,
    position: [f32; 3],
) -> bool {
    let origin = glam::Vec3::from_array(camera.eye_position());
    world_segment_visible_with_padding(collision, origin, glam::Vec3::from_array(position), 18.0)
}

pub(crate) fn rollover_world_occlusion_clear(
    collision: &crate::WorldCollisionMesh,
    origin: glam::Vec3,
    direction: glam::Vec3,
    candidate_distance: f32,
) -> bool {
    if collision.is_empty() {
        return true;
    }
    if !origin.is_finite()
        || !direction.is_finite()
        || !candidate_distance.is_finite()
        || candidate_distance < 0.0
    {
        return false;
    }
    if candidate_distance <= 1.0 {
        return true;
    }
    let Some(direction) = direction.try_normalize() else {
        return false;
    };
    // A wall the camera has gone behind hides nothing from it, nor does a ray of light.
    collision
        .raycast_facing(
            origin.to_array(),
            direction.to_array(),
            candidate_distance - 1.0,
        )
        .is_none()
}

pub(crate) fn world_segment_visible_with_padding(
    collision: &crate::WorldCollisionMesh,
    origin: glam::Vec3,
    target: glam::Vec3,
    target_padding: f32,
) -> bool {
    if collision.is_empty() {
        return true;
    }
    if !origin.is_finite() || !target.is_finite() {
        return false;
    }
    let to_target = target - origin;
    let distance = to_target.length();
    if !distance.is_finite() || distance <= 24.0 {
        return true;
    }
    let Some(direction) = to_target.try_normalize() else {
        return true;
    };
    let max_occluder_distance = (distance - target_padding.max(0.0)).max(1.0);
    collision
        .raycast_solid(
            origin.to_array(),
            direction.to_array(),
            max_occluder_distance,
        )
        .is_none_or(|hit| hit.distance <= 8.0)
}

pub(crate) fn look_at_orientation_from_positions(
    source_position: [f32; 3],
    target_position: [f32; 3],
) -> Option<[f32; 3]> {
    let dx = target_position[0] - source_position[0];
    let dy = target_position[1] - source_position[1];
    if !dx.is_finite() || !dy.is_finite() || dx * dx + dy * dy <= 0.0001 {
        return None;
    }
    // Models face along their own axis, which sits a quarter turn from the movement yaw; use
    // the same conversion as the player so actors look where they walk.
    Some([
        0.0,
        0.0,
        player_controller_yaw_to_visual_yaw_degrees(movement_yaw_from_direction([dx, dy])),
    ])
}

pub(crate) fn runtime_actor_alive_for_combat(actor: &crate::RuntimeActorState) -> bool {
    let health = f32::from_bits(actor.health_bits);
    health.is_finite()
        && health > 0.0
        && actor.flags & (THING_AF_AIPAUSED | THING_AF_NEUTRAL | THING_AF_DEAD) == 0
}

pub(crate) fn actor_effect_byte(value: f32) -> u8 {
    if value.is_finite() {
        value.trunc().clamp(0.0, u8::MAX as f32) as u8
    } else {
        0
    }
}

pub(crate) fn actor_effective_visibility(
    base_visibility: f32,
    combat_swing: bool,
    discipline_cast: bool,
    active_movement: bool,
) -> u8 {
    let visibility = actor_effect_byte(base_visibility);
    if visibility == 0 {
        return 0;
    }
    if combat_swing {
        return visibility.saturating_sub(5);
    }
    if discipline_cast {
        return visibility.saturating_sub(3);
    }
    if active_movement {
        return visibility - 1;
    }
    visibility
}

pub(crate) fn runtime_kind_for_thing_type(game_type: u32) -> crate::RuntimeThingKind {
    match game_type {
        THING_TYPE_ACTOR => crate::RuntimeThingKind::Actor,
        THING_TYPE_PLAYER => crate::RuntimeThingKind::Player,
        THING_TYPE_ITEM => crate::RuntimeThingKind::Item,
        THING_TYPE_WEAPON => crate::RuntimeThingKind::Weapon,
        THING_TYPE_ARMOR => crate::RuntimeThingKind::Armor,
        THING_TYPE_PROP => crate::RuntimeThingKind::Prop,
        _ => crate::RuntimeThingKind::Thing,
    }
}

pub(crate) fn actor_perception_blocks_target(actor_sense: f32, target_visibility: f32) -> bool {
    actor_effect_byte(target_visibility) > actor_effect_byte(actor_sense)
}

pub(crate) fn viewer_visibility_scale(
    viewer_sense: u8,
    target_visibility: u8,
    self_or_allied: bool,
) -> Option<f32> {
    if target_visibility == 0 {
        return Some(1.0);
    }
    if self_or_allied {
        return Some(0.5);
    }
    match viewer_sense.checked_sub(target_visibility) {
        None => None,
        Some(0) => Some(0.3),
        Some(1) => Some(0.5),
        Some(_) => Some(1.0),
    }
}

/// Where a frightened actor runs: away from the threat, up to square to either side of it.
pub(crate) fn afraid_destination(
    actor_position: [f32; 3],
    threat_position: [f32; 3],
    random: &mut re_core::rng::Random,
) -> [f32; 3] {
    let actor_position = glam::Vec3::from_array(actor_position);
    let to_threat = (glam::Vec3::from_array(threat_position) - actor_position).normalize_or_zero();
    let mut turn_degrees = random.next_unit() * 90.0 + 90.0;
    if random.next_unit() < 0.5 {
        turn_degrees = -turn_degrees;
    }
    let distance = random.next_unit() * 200.0 + 40.0;
    let away = glam::Quat::from_rotation_z(turn_degrees.to_radians()) * to_threat;
    (actor_position + away * distance).to_array()
}

pub(crate) fn dazed_destination(
    actor_position: [f32; 3],
    random: &mut re_core::rng::Random,
) -> Option<[f32; 3]> {
    // Heading in [0,359) and distance in [10,40).
    let angle_degrees = random.next_unit() * 359.0;
    let angle = angle_degrees.to_radians();
    let (sin, cos) = angle.sin_cos();
    let distance = random.next_unit() * 30.0 + 10.0;
    Some([
        actor_position[0] + cos * distance,
        actor_position[1] + sin * distance,
        actor_position[2],
    ])
}

pub(crate) fn discipline_cast_method_descriptor(
    target_guid: i32,
    target_position_bits: Option<[u32; 3]>,
) -> &'static str {
    if target_position_bits.is_some() {
        "(IIFFF)I"
    } else if target_guid != 0 {
        "(III)I"
    } else {
        "(II)I"
    }
}

pub(crate) fn discipline_cancast_arguments(
    level: i32,
    actor_guid: i32,
    target_guid: i32,
    target_position_bits: Option<[u32; 3]>,
) -> [crate::codex::host::CodexHostValue; 7] {
    let has_position = target_position_bits.is_some();
    let position_bits = target_position_bits.unwrap_or([0.0f32.to_bits(); 3]);
    [
        crate::codex::host::CodexHostValue::Int(level),
        crate::codex::host::CodexHostValue::Int(actor_guid),
        crate::codex::host::CodexHostValue::Int(target_guid),
        crate::codex::host::CodexHostValue::FloatBits(position_bits[0]),
        crate::codex::host::CodexHostValue::FloatBits(position_bits[1]),
        crate::codex::host::CodexHostValue::FloatBits(position_bits[2]),
        crate::codex::host::CodexHostValue::Boolean(has_position),
    ]
}

pub fn actor_teams_allied(
    actor_team: Option<i32>,
    target_team: Option<i32>,
    target_dominated_team: Option<i32>,
) -> bool {
    let Some(actor_team) = actor_team else {
        return false;
    };
    if target_team == Some(actor_team) {
        return true;
    }
    let friends = match actor_team {
        10 => Some(11),
        11 => Some(10),
        _ => None,
    };
    if friends.is_some() && (target_team == friends || target_dominated_team == friends) {
        return true;
    }
    target_dominated_team.unwrap_or(ACTOR_TEAM_NONE) == actor_team
}

pub(crate) fn attack_target_blocked_by_flags(actor_flags: i32, thing_flags: i32) -> bool {
    actor_flags & COMBAT_TARGET_INACTIVE_MASK != 0
        || thing_flags & COMBAT_TARGET_REJECT_ATTACK_FLAG != 0
}

pub(crate) fn runtime_thing_is_weapon_item(thing: &crate::RuntimeThingState) -> bool {
    matches!(thing.kind, crate::RuntimeThingKind::Weapon)
}

pub(crate) fn runtime_target_is_current_player(target_guid: i32, player_guid: i32) -> bool {
    player_guid != 0 && target_guid == player_guid
}

pub(crate) fn damage_blocked_by_actor_flags(flags: i32, damage_type: i32) -> bool {
    let physical_damage = matches!(
        damage_type,
        DAMAGE_TYPE_NORMAL | DAMAGE_TYPE_LETHAL | DAMAGE_TYPE_AGGRAVATED
    );
    flags & (THING_AF_INVUL | THING_AF_DEAD) != 0
        || (physical_damage && flags & THING_AF_INVULTOPHYSICAL != 0)
}

pub fn npc_target_break_distance(
    attack_range: f32,
    chase_distance: f32,
    break_distance: f32,
) -> f32 {
    let base = if break_distance.is_finite() && break_distance > 0.0 {
        break_distance
    } else if chase_distance.is_finite() && chase_distance > 0.0 {
        chase_distance
    } else {
        attack_range
    };
    base.max(if chase_distance.is_finite() && chase_distance > 0.0 {
        chase_distance
    } else {
        0.0
    })
    .max(if attack_range.is_finite() && attack_range > 0.0 {
        attack_range
    } else {
        0.0
    })
}

pub fn actor_attack_approach_destination(
    actor_position: [f32; 3],
    target_position: [f32; 3],
    attack_range: f32,
    speed: f32,
    dt: f32,
) -> Option<[f32; 3]> {
    // Attack approach moves toward the attack target until the active weapon
    // range can be satisfied. PARTY break-from-combat is handled separately;
    // the attack action itself has no AI ChaseDistance/BreakDistance cap.
    let dt = dt.clamp(0.0, 0.05);
    if dt <= 0.0
        || !attack_range.is_finite()
        || attack_range <= 0.0
        || !speed.is_finite()
        || speed <= 0.0
    {
        return None;
    }
    let dx = target_position[0] - actor_position[0];
    let dy = target_position[1] - actor_position[1];
    let distance = (dx * dx + dy * dy).sqrt();
    if !distance.is_finite() || distance <= 0.001 {
        return None;
    }
    let desired_distance = (attack_range - MOVE_STOP_RADIUS)
        .max(MOVE_STOP_RADIUS)
        .min(attack_range);
    if distance <= desired_distance {
        return None;
    }
    let step = (speed * dt).min(distance - desired_distance);
    if step <= 0.001 {
        return None;
    }
    let scale = step / distance;
    Some([
        actor_position[0] + dx * scale,
        actor_position[1] + dy * scale,
        actor_position[2],
    ])
}

pub(crate) fn attack_approach_uses_run(
    actor_position: [f32; 3],
    target_position: [f32; 3],
) -> bool {
    let distance =
        glam::Vec3::from_array(target_position).distance(glam::Vec3::from_array(actor_position));
    distance.is_finite() && distance > 300.0
}

pub(crate) fn attack_action_range(
    range_far: Option<f32>,
    range_near: Option<f32>,
    attack_flags: u32,
    target_moving: bool,
) -> Option<f32> {
    let far = range_far.filter(|range| range.is_finite() && *range > 0.0)?;
    if !target_moving || attack_flags & 1 != 0 {
        return Some(far);
    }
    let near = range_near
        .filter(|range| range.is_finite() && *range > 0.0)
        .unwrap_or(far);
    Some((far - near) * 0.5 + near)
}

pub(crate) fn walk_motion_mode(move_speed_multiplier: f32) -> i32 {
    if move_speed_multiplier.is_finite() && move_speed_multiplier <= 0.8 {
        MOTION_LIMP
    } else {
        MOTION_WALK
    }
}

pub(crate) fn attack_recovery_duration(
    recovery_ms: i32,
    attack_flags: u32,
    attack_speed_multiplier: f32,
) -> Option<Duration> {
    if recovery_ms <= 0 {
        return None;
    }
    if attack_flags & 1 != 0 {
        return Some(Duration::from_millis(recovery_ms as u64));
    }
    let multiplier = if attack_speed_multiplier.is_finite() && attack_speed_multiplier > 0.0 {
        attack_speed_multiplier
    } else {
        1.0
    };
    let scaled_ms = (recovery_ms as f32 / multiplier).trunc();
    if !scaled_ms.is_finite() || scaled_ms <= 0.0 {
        return None;
    }
    Some(Duration::from_millis(scaled_ms as u64))
}

pub fn game_melee_hit_margin(
    offense_roll: f32,
    defense_roll: f32,
    weapon_accuracy: f32,
    attacker_dexterity: f32,
    xoffense: f32,
    target_dexterity: f32,
    xdefense: f32,
    target_defense_penalty: bool,
    player_facing_dot: Option<f32>,
) -> i32 {
    let offense = offense_roll * (weapon_accuracy + attacker_dexterity) + xoffense;
    let mut defense = defense_roll * target_dexterity + xdefense;
    if target_defense_penalty {
        defense -= 30.0;
    }
    if let Some(dot) = player_facing_dot.filter(|dot| dot.is_finite() && *dot >= 0.2) {
        defense -= dot * 20.0;
    }
    (offense - defense).trunc() as i32
}

pub(crate) fn game_projectile_hit_margin(
    offense_roll: f32,
    defense_roll: f32,
    projectile_accuracy: f32,
    attacker_dexterity: f32,
    xoffense: f32,
    target_dexterity: f32,
    xdefense: f32,
) -> i32 {
    let offense = offense_roll * attacker_dexterity + projectile_accuracy + xoffense;
    let defense = defense_roll * target_dexterity + xdefense;
    (offense - defense).trunc() as i32
}

pub fn projectile_bullet_damage_type(
    projectile_flags: u32,
    target_archetype: u8,
    hit_margin: i32,
    damage_type: i32,
) -> i32 {
    if projectile_flags & PROJECTILE_FLAG_BULLET == 0 || !matches!(target_archetype, 0 | 1) {
        return damage_type;
    }
    if hit_margin < 20 { 0 } else { 1 }
}

pub(crate) fn melee_critical_damage(
    damage: f32,
    weapon_attack_flags: u32,
    target_actor_flags: i32,
    hit_margin: i32,
) -> f32 {
    let mut damage = damage;
    if weapon_attack_flags & 0x10 != 0 && target_actor_flags & 0x400 != 0 {
        damage += damage;
    }
    if hit_margin > 60 {
        damage += damage;
    }
    damage
}

pub(crate) fn stake_attempt_succeeds(
    weapon_attack_flags: u32,
    hit_margin: i32,
    target_archetype: u8,
    target_staked: bool,
    stake_protection: f32,
    roll_unit: f32,
) -> bool {
    if weapon_attack_flags & 8 == 0 || hit_margin <= 60 || target_archetype != 0 || target_staked {
        return false;
    }
    let roll = (roll_unit * 100.0).trunc();
    roll >= stake_protection
}

pub(crate) fn projectile_stake_attempt_succeeds(
    projectile_flags: u32,
    hit_margin: i32,
    target_archetype: u8,
    stake_protection: f32,
    roll_unit: f32,
) -> bool {
    if projectile_flags & PROJECTILE_FLAG_STAKING == 0 || hit_margin <= 60 || target_archetype != 0
    {
        return false;
    }
    let roll = (roll_unit * 100.0).trunc();
    roll > stake_protection
}

pub(crate) fn weapon_damage_roll(
    damage_rating: f32,
    dice_count: usize,
    dice_total: f32,
    remainder_roll: f32,
    xdamage: f32,
    potence: f32,
) -> f32 {
    let remainder = damage_rating - dice_count as f32 * 10.0;
    dice_total + remainder * remainder_roll + xdamage + potence
}

pub(crate) fn projectile_damage_roll(
    damage_rating: f32,
    dice_count: usize,
    dice_total: f32,
    remainder_roll: f32,
) -> f32 {
    // Projectile thing collision uses the same decimal-d10 encoding as weapon
    // damage, but does not add actor Strength/XDamage/Potence.
    weapon_damage_roll(
        damage_rating,
        dice_count,
        dice_total,
        remainder_roll,
        0.0,
        0.0,
    )
}

pub(crate) fn enemy_reposition_destination(
    actor_position: [f32; 3],
    target_position: [f32; 3],
    actor_radius: f32,
    target_radius: f32,
    move_distance: f32,
    random: &mut re_core::rng::Random,
) -> Option<[f32; 3]> {
    let delta = glam::Vec3::from_array(target_position) - glam::Vec3::from_array(actor_position);
    let distance = delta.length();
    if !distance.is_finite() || distance <= 0.0001 {
        return None;
    }
    let clearance = distance - actor_radius.max(0.0) - target_radius.max(0.0);
    if !clearance.is_finite() || clearance < 0.0 {
        return None;
    }

    let direction = delta / distance;
    let angle = (random.next_unit() * 60.0 - 30.0).to_radians();
    let (sin, cos) = angle.sin_cos();
    let rotated = glam::Vec3::new(
        direction.x * cos - direction.y * sin,
        direction.x * sin + direction.y * cos,
        direction.z,
    );
    let mut travel = random.next_unit() * move_distance.max(0.0);
    if travel < 50.0 {
        travel = 50.0;
    } else if clearance < travel {
        travel = clearance;
    }
    Some((glam::Vec3::from_array(actor_position) + rotated * travel).to_array())
}

pub(crate) fn party_formation_destination(
    actor_position: [f32; 3],
    leader_position: [f32; 3],
    slot: u32,
    scale: f32,
    actor_radius: f32,
    leader_radius: f32,
) -> Option<[f32; 3]> {
    if !scale.is_finite() || scale <= 0.0 {
        return None;
    }
    let delta3 = glam::Vec3::new(
        actor_position[0] - leader_position[0],
        actor_position[1] - leader_position[1],
        actor_position[2] - leader_position[2],
    );
    let center_distance = delta3.length();
    if !center_distance.is_finite() || center_distance <= f32::EPSILON {
        return None;
    }
    let actor_radius = if actor_radius.is_finite() && actor_radius >= 0.0 {
        actor_radius
    } else {
        0.0
    };
    let leader_radius = if leader_radius.is_finite() && leader_radius >= 0.0 {
        leader_radius
    } else {
        0.0
    };
    if center_distance - actor_radius - leader_radius <= scale * 180.0 {
        return None;
    }
    let delta = glam::Vec2::new(delta3.x, delta3.y);
    let planar_distance = delta.length();
    if !planar_distance.is_finite() || planar_distance <= f32::EPSILON {
        return None;
    }
    let base = delta / planar_distance;
    let (radius, angle_degrees) = match slot % 6 {
        0 => (130.0, 0.0),
        1 => (130.0, 45.0),
        2 => (130.0, -45.0),
        3 => (80.0, 0.0),
        4 => (80.0, 45.0),
        _ => (80.0, -45.0),
    };
    let radians = angle_degrees * std::f32::consts::PI / 180.0;
    let (sin, cos) = radians.sin_cos();
    let direction = glam::Vec2::new(base.x * cos - base.y * sin, base.x * sin + base.y * cos);
    let offset = direction * (radius * scale);
    Some([
        leader_position[0] + offset.x,
        leader_position[1] + offset.y,
        actor_position[2],
    ])
}

pub(crate) fn party_formation_scale(party_mode: i32) -> f32 {
    match party_mode {
        0 => 2.5,
        2 => 0.8,
        _ => 1.0,
    }
}

pub(crate) fn party_combat_leader_break_scale(party_mode: i32) -> f32 {
    // Party break-from-combat distance. This is deliberately not the
    // formation scale: aggressive/default/defensive party modes use
    // 2.5 / 1.0 / 0.4 when deciding whether combat has carried a follower
    // too far away from the current player.
    match party_mode {
        0 => 2.5,
        2 => 0.4,
        _ => 1.0,
    }
}

pub(crate) fn healing_item_selection<F>(
    world_state: &crate::RuntimeWorldState,
    actor_guid: i32,
    actor_is_player: bool,
    belt_only: bool,
    game_time_ms: u32,
    effect_type_for_name: F,
) -> Option<i32>
where
    F: FnMut(&str) -> Option<(u32, u32)>,
{
    ai_item_selection(
        world_state,
        actor_guid,
        actor_is_player,
        belt_only,
        game_time_ms,
        effect_type_for_name,
        |effect_type, _| matches!(effect_type, 9 | 10),
    )
}

pub(crate) fn blood_item_selection<F>(
    world_state: &crate::RuntimeWorldState,
    actor_guid: i32,
    actor_is_player: bool,
    belt_only: bool,
    actor_archetype: u8,
    game_time_ms: u32,
    effect_type_for_name: F,
) -> Option<i32>
where
    F: FnMut(&str) -> Option<(u32, u32)>,
{
    let resource_subtype = if actor_archetype == 2 { 0x11 } else { 6 };
    ai_item_selection(
        world_state,
        actor_guid,
        actor_is_player,
        belt_only,
        game_time_ms,
        effect_type_for_name,
        move |effect_type, subtype| matches!(effect_type, 1 | 2 | 3) && subtype == resource_subtype,
    )
}

pub(crate) fn party_health_threshold_scale(party_mode: i32) -> f32 {
    match party_mode {
        0 => 1.2,
        2 => 0.75,
        _ => 1.0,
    }
}

/// How much more of its health than usual a party member must lose to one wound to turn on
/// whoever dealt it, by its party mode.
pub(crate) fn party_high_damage_scale(party_mode: i32) -> f32 {
    match party_mode {
        0 => 0.8,
        2 => 1.8,
        _ => 1.0,
    }
}

pub(crate) fn possessing_resource_threshold(
    current: f32,
    max_resource: f32,
    low_blood_percent: f32,
    party_mode: Option<i32>,
) -> bool {
    if !current.is_finite()
        || !max_resource.is_finite()
        || !low_blood_percent.is_finite()
        || max_resource <= 0.0
    {
        return false;
    }
    let scale = party_mode.map(party_health_threshold_scale).unwrap_or(1.0);
    current <= low_blood_percent * max_resource * scale
}

pub(crate) fn ray_hits_aabb(
    origin: glam::Vec3,
    direction: glam::Vec3,
    max_distance: f32,
    bounds: TriggerBounds,
) -> Option<f32> {
    let min = glam::Vec3::from_array(bounds.min);
    let max = glam::Vec3::from_array(bounds.max);
    let mut t_min: f32 = 0.0;
    let mut t_max = max_distance;
    for axis in 0..3 {
        let o = origin[axis];
        let d = direction[axis];
        if d.abs() <= 1.0e-6 {
            if o < min[axis] || o > max[axis] {
                return None;
            }
            continue;
        }
        let inv = 1.0 / d;
        let mut t1 = (min[axis] - o) * inv;
        let mut t2 = (max[axis] - o) * inv;
        if t1 > t2 {
            std::mem::swap(&mut t1, &mut t2);
        }
        t_min = t_min.max(t1);
        t_max = t_max.min(t2);
        if t_min > t_max {
            return None;
        }
    }
    (t_min.is_finite() && t_min <= max_distance).then_some(t_min.max(0.0))
}

pub fn project_world_position_to_screen(
    view_projection: glam::Mat4,
    width: u32,
    height: u32,
    position: [f32; 3],
) -> Option<[f32; 2]> {
    let clip = view_projection * glam::Vec4::new(position[0], position[1], position[2], 1.0);
    if !clip.is_finite() || clip.w <= 0.0001 {
        return None;
    }
    let ndc = clip.truncate() / clip.w;
    if !ndc.is_finite() || !(-1.0..=1.0).contains(&ndc.z) {
        return None;
    }
    let width_f = width.max(1) as f32;
    let height_f = height.max(1) as f32;
    Some([
        (ndc.x + 1.0) * 0.5 * width_f,
        (1.0 - ndc.y) * 0.5 * height_f,
    ])
}

pub fn movement_yaw_from_direction(delta: [f32; 2]) -> f32 {
    (-delta[1]).atan2(-delta[0])
}

pub(crate) fn ai_item_selection<F, P>(
    world_state: &crate::RuntimeWorldState,
    actor_guid: i32,
    actor_is_player: bool,
    belt_only: bool,
    game_time_ms: u32,
    mut effect_type_for_name: F,
    mut effect_matches: P,
) -> Option<i32>
where
    F: FnMut(&str) -> Option<(u32, u32)>,
    P: FnMut(u32, u32) -> bool,
{
    // AI item selection. The inventory, belt restriction, weighting, and
    // time-modulo choice are shared by all nonzero item-selection modes.
    const ITEM_FLAG_AI_IGNORE: i32 = 0x0001_0000;
    const INVENTORY_SLOT_BELT: u32 = 0x200;

    let actor = world_state.actor(actor_guid)?;
    let belt_only = actor_is_player && belt_only;
    let mut candidates = Vec::new();

    for &item_guid in &actor.inventory {
        if world_state.item_flags.get(&item_guid).copied().unwrap_or(0) & ITEM_FLAG_AI_IGNORE != 0 {
            continue;
        }
        let Some(item) = world_state.thing(item_guid) else {
            continue;
        };
        if belt_only && item.item_inventory_slot_code != INVENTORY_SLOT_BELT {
            continue;
        }
        let matching = item.item_template_effects.iter().any(|effect| {
            effect_type_for_name(&effect.name)
                .is_some_and(|(effect_type, subtype)| effect_matches(effect_type, subtype))
        });
        if !matching {
            continue;
        }

        candidates.push(item_guid);
        if actor_is_player && item.item_inventory_slot_code == INVENTORY_SLOT_BELT {
            candidates.extend(std::iter::repeat_n(item_guid, 4));
        }
    }

    (!candidates.is_empty()).then(|| candidates[game_time_ms as usize % candidates.len()])
}

/// Fills in a layer's things that the scene frames left without a value (position or turn) from
/// what the render plan placed them with, keyed by global render thing index.
pub(crate) fn seed_render_vectors_for_script_layer(
    session_index: usize,
    thing_index_offset: usize,
    thing_count: usize,
    thing_guids: &re_scene::templates::ThingGuids,
    render_vectors_by_thing_index: &BTreeMap<usize, [f32; 3]>,
    render_vectors: &mut BTreeMap<(usize, u32), [f32; 3]>,
) {
    for local_thing_index in 0..thing_count {
        let global_thing_index = thing_index_offset.saturating_add(local_thing_index);
        let Some(value) = render_vectors_by_thing_index
            .get(&global_thing_index)
            .copied()
        else {
            continue;
        };
        let thing_handle = thing_guids.guid(global_thing_index);
        render_vectors
            .entry((session_index, thing_handle))
            .or_insert(value);
    }
}

pub fn player_visual_yaw_degrees_from_forward(forward: [f32; 3]) -> f32 {
    if !forward[0].is_finite() || !forward[1].is_finite() {
        return 0.0;
    }
    if forward[0].abs() <= 0.0001 && forward[1].abs() <= 0.0001 {
        return 0.0;
    }
    player_controller_yaw_to_visual_yaw_degrees(movement_yaw_from_direction([
        forward[0], forward[1],
    ]))
}

pub fn player_controller_yaw_to_visual_yaw_degrees(yaw_radians: f32) -> f32 {
    yaw_radians.to_degrees() + PLAYER_VISUAL_YAW_OFFSET_DEGREES
}

/// What pointing at a thing says about it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerMeaning {
    Nothing,
    Attack,
    PickUp,
    Talk,
}
