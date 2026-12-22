use crate::*;

/// The surface of the level under the pointer.
pub(crate) fn screen_floor_hit_from_camera(
    camera: &re_scene::SceneDebugCamera,
    cursor: [f64; 2],
    width: u32,
    height: u32,
    collision: &re_game::WorldCollisionMesh,
) -> Option<re_game::WorldRayHit> {
    let ray = screen_ray_from_camera(camera, cursor, width, height)?;
    collision.raycast_seen(
        ray.origin.to_array(),
        ray.direction.to_array(),
        ray.max_distance,
    )
}

#[cfg(test)]
pub(crate) fn screen_pick_distance_for_offsets(
    view_projection: glam::Mat4,
    cursor: [f64; 2],
    width: u32,
    height: u32,
    position: [f32; 3],
    offsets: &[[f32; 3]],
) -> Option<(f32, [f32; 3])> {
    let cursor = glam::Vec2::new(cursor[0] as f32, cursor[1] as f32);
    offsets
        .iter()
        .filter_map(|offset| {
            let sample = [
                position[0] + offset[0],
                position[1] + offset[1],
                position[2] + offset[2],
            ];
            let screen = project_world_position_to_screen(view_projection, width, height, sample)?;
            Some(((glam::Vec2::from_array(screen) - cursor).length(), sample))
        })
        .min_by(|(a, _), (b, _)| a.total_cmp(b))
}

#[cfg(test)]
pub(crate) fn screen_pick_distance_for_bounds(
    view_projection: glam::Mat4,
    cursor: [f64; 2],
    width: u32,
    height: u32,
    bounds: TriggerBounds,
) -> Option<(f32, [f32; 3])> {
    let mut min_screen = glam::Vec2::splat(f32::INFINITY);
    let mut max_screen = glam::Vec2::splat(f32::NEG_INFINITY);
    let mut projected = 0usize;
    for x in [bounds.min[0], bounds.max[0]] {
        for y in [bounds.min[1], bounds.max[1]] {
            for z in [bounds.min[2], bounds.max[2]] {
                let Some(screen) =
                    project_world_position_to_screen(view_projection, width, height, [x, y, z])
                else {
                    continue;
                };
                let screen = glam::Vec2::from_array(screen);
                min_screen = min_screen.min(screen);
                max_screen = max_screen.max(screen);
                projected += 1;
            }
        }
    }
    if projected == 0 || !min_screen.is_finite() || !max_screen.is_finite() {
        return None;
    }
    let cursor = glam::Vec2::new(cursor[0] as f32, cursor[1] as f32);
    let clamped = cursor.clamp(min_screen, max_screen);
    Some(((cursor - clamped).length(), bounds.center()))
}

pub(crate) fn discipline_pointer_route(flags: u32) -> DisciplinePointerRoute {
    if flags & DISCIPLINE_TARGET_AREA != 0 {
        return DisciplinePointerRoute::Area;
    }
    let actor = flags & DISCIPLINE_ACTOR_TARGET_MASK != 0;
    let inventory = flags & DISCIPLINE_TARGET_INVENTORY != 0;
    match (actor, inventory) {
        (true, true) => DisciplinePointerRoute::ActorOrInventory,
        (true, false) => DisciplinePointerRoute::Actor,
        (false, true) => DisciplinePointerRoute::Inventory,
        (false, false) if flags & DISCIPLINE_TARGET_REQUIRED_MASK != 0 => {
            DisciplinePointerRoute::UnsupportedTarget
        }
        (false, false) if flags & DISCIPLINE_TARGET_NONE != 0 => DisciplinePointerRoute::None,
        (false, false) => DisciplinePointerRoute::UnsupportedTarget,
    }
}

pub(crate) fn right_click_drag_threshold_exceeded(
    start: PhysicalPosition<f64>,
    current: PhysicalPosition<f64>,
) -> bool {
    let dx = current.x - start.x;
    let dy = current.y - start.y;
    dx * dx + dy * dy >= RIGHT_CLICK_DRAG_THRESHOLD_PX * RIGHT_CLICK_DRAG_THRESHOLD_PX
}

pub(crate) fn discipline_slot_for_key(code: KeyCode) -> Option<i32> {
    match code {
        KeyCode::Digit1 => Some(0),
        KeyCode::Digit2 => Some(1),
        KeyCode::Digit3 => Some(2),
        KeyCode::Digit4 => Some(3),
        KeyCode::Digit5 => Some(4),
        KeyCode::Digit6 => Some(5),
        _ => None,
    }
}

pub(crate) fn quick_use_slot_for_key(code: KeyCode) -> Option<u32> {
    match code {
        KeyCode::F1 => Some(0),
        KeyCode::F2 => Some(1),
        KeyCode::F3 => Some(2),
        KeyCode::F4 => Some(3),
        KeyCode::F5 => Some(4),
        _ => None,
    }
}

pub(crate) fn npc_chase_destination(
    actor_position: [f32; 3],
    target_position: [f32; 3],
    attack_range: f32,
    chase_distance: f32,
    break_distance: f32,
    dt: f32,
) -> Option<[f32; 3]> {
    let dt = dt.clamp(0.0, 0.05);
    if dt <= 0.0 || !attack_range.is_finite() || attack_range <= 0.0 {
        return None;
    }
    let dx = target_position[0] - actor_position[0];
    let dy = target_position[1] - actor_position[1];
    let distance = (dx * dx + dy * dy).sqrt();
    if !distance.is_finite() || distance <= 0.001 {
        return None;
    }
    let chase_limit = npc_target_break_distance(attack_range, chase_distance, break_distance);
    if distance > chase_limit {
        return None;
    }
    let desired_distance = (attack_range - MOVE_STOP_RADIUS)
        .max(MOVE_STOP_RADIUS)
        .min(attack_range);
    if distance <= desired_distance {
        return None;
    }
    let step = (NPC_CHASE_SPEED * dt).min(distance - desired_distance);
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

pub(crate) fn melee_hit_roll(
    offense_roll: f32,
    defense_roll: f32,
    weapon_accuracy: f32,
    attacker_dexterity: f32,
    xoffense: f32,
    target_dexterity: f32,
    xdefense: f32,
    target_defense_penalty: bool,
    player_facing_dot: Option<f32>,
) -> bool {
    game_melee_hit_margin(
        offense_roll,
        defense_roll,
        weapon_accuracy,
        attacker_dexterity,
        xoffense,
        target_dexterity,
        xdefense,
        target_defense_penalty,
        player_facing_dot,
    ) > 0
}

pub(crate) fn projectile_critical_damage(damage: f32, hit_margin: i32) -> f32 {
    if hit_margin > 60 {
        damage + damage
    } else {
        damage
    }
}

pub(crate) fn projectile_surface_bounce_velocity(
    velocity: [f32; 3],
    surface_normal: [f32; 3],
    restitution: f32,
) -> Option<[f32; 3]> {
    if !velocity.iter().all(|value| value.is_finite())
        || !surface_normal.iter().all(|value| value.is_finite())
        || !restitution.is_finite()
    {
        return None;
    }
    let dot = velocity[0] * surface_normal[0]
        + velocity[1] * surface_normal[1]
        + velocity[2] * surface_normal[2];
    if dot > 1.0 {
        return None;
    }
    let impact_dot = dot.min(-1.0);
    let impulse = 0.1 - (restitution + 1.0) * impact_dot;
    Some([
        (velocity[0] + surface_normal[0] * impulse) * 0.8,
        (velocity[1] + surface_normal[1] * impulse) * 0.8,
        (velocity[2] + surface_normal[2] * impulse) * 0.8,
    ])
}

pub(crate) fn projectile_surface_contact_velocity(
    end_velocity: [f32; 3],
    tick_velocity_delta: [f32; 3],
    hit_distance: f32,
    total_distance: f32,
) -> [f32; 3] {
    if !total_distance.is_finite() || total_distance == 0.0 {
        return end_velocity;
    }
    let fraction = hit_distance / total_distance;
    let rollback = fraction - 1.0;
    [
        end_velocity[0] + tick_velocity_delta[0] * rollback,
        end_velocity[1] + tick_velocity_delta[1] * rollback,
        end_velocity[2] + tick_velocity_delta[2] * rollback,
    ]
}

pub(crate) fn projectile_surface_resting(velocity: [f32; 3]) -> bool {
    velocity.iter().all(|value| value.is_finite())
        && velocity[0] < 1.0
        && velocity[1] < 1.0
        && velocity[2] < 10.0
}

pub(crate) fn projectile_launch_spread_angles(
    accuracy_roll: f32,
    weapon_accuracy: f32,
    actor_accuracy: f32,
    first_angle_roll: f32,
    second_angle_roll: f32,
) -> Option<[f32; 3]> {
    if !accuracy_roll.is_finite()
        || !weapon_accuracy.is_finite()
        || !actor_accuracy.is_finite()
        || !first_angle_roll.is_finite()
        || !second_angle_roll.is_finite()
    {
        return None;
    }
    let spread = 100.0 - (accuracy_roll * 100.0 + weapon_accuracy + actor_accuracy);
    if spread <= 0.0 {
        return None;
    }
    let scale = spread * 0.01;
    // The first random angle goes into Euler Z and the second into Euler X
    // before post-multiplying the target-facing shot basis by the Euler matrix.
    Some([
        (second_angle_roll * 30.0 - 15.0) * scale,
        0.0,
        (first_angle_roll * 30.0 - 15.0) * scale,
    ])
}

pub(crate) fn projectile_spread_rotate_vector(vector: [f32; 3], angles: [f32; 3]) -> [f32; 3] {
    let sx = angles[0].to_radians().sin();
    let cx = angles[0].to_radians().cos();
    let sy = angles[1].to_radians().sin();
    let cy = angles[1].to_radians().cos();
    let sz = angles[2].to_radians().sin();
    let cz = angles[2].to_radians().cos();
    let sx_cz = sx * cz;
    let cx_sz = cx * sz;
    let cx_cz = cx * cz;
    let matrix = [
        cy * cz,
        cy * sz,
        -sy,
        sy * sx_cz - cx_sz,
        sy * sx * sz + cx_cz,
        cy * sx,
        sy * cx_cz + sx * sz,
        sy * cx_sz - sx_cz,
        cx * cy,
    ];
    [
        matrix[0] * vector[0] + matrix[3] * vector[1] + matrix[6] * vector[2],
        matrix[1] * vector[0] + matrix[4] * vector[1] + matrix[7] * vector[2],
        matrix[2] * vector[0] + matrix[5] * vector[1] + matrix[8] * vector[2],
    ]
}

pub(crate) fn set_camera_eye(camera: &mut re_scene::SceneDebugCamera, eye: [f32; 3]) {
    let forward = camera.forward_direction();
    camera.target = [
        eye[0] + forward[0] * camera.distance,
        eye[1] + forward[1] * camera.distance,
        eye[2] + forward[2] * camera.distance,
    ];
}

/// How far the gameplay camera looks down at the player.
pub(crate) const PLAYER_CAMERA_PITCH_DEGREES: f32 = 30.0;
/// Camera distance a scene starts with.
pub(crate) const PLAYER_CAMERA_SCENE_START_DISTANCE: f32 = 354.791;
/// Camera distance restored when a script releases the camera.
pub(crate) const PLAYER_CAMERA_RELEASE_DISTANCE: f32 = 300.0;

/// Puts the camera behind the player, looking down at the default pitch from `distance` away.
pub(crate) fn place_camera_behind_player(
    camera: &mut re_scene::SceneDebugCamera,
    player: Option<&WindowPlayerState>,
    distance: f32,
) {
    let Some(player) = player.filter(|player| player.enabled) else {
        return;
    };
    // The camera's eye sits along +yaw from its target and the player faces along -yaw, so
    // sharing the player's yaw puts the camera at the player's back.
    camera.yaw_radians = player.controller.yaw_radians;
    camera.pitch_radians = PLAYER_CAMERA_PITCH_DEGREES.to_radians();
    camera.distance = distance;
    camera.max_distance = camera.max_distance.max(distance);
    sync_camera_to_player(camera, Some(player));
}

pub(crate) fn sync_camera_to_player(
    camera: &mut re_scene::SceneDebugCamera,
    player: Option<&WindowPlayerState>,
) {
    let Some(player) = player.filter(|player| player.enabled) else {
        return;
    };
    camera.up_direction = None;
    // The camera aims a fixed height above the player's feet, about the top of the head.
    let position = player.controller.position;
    camera.target = [
        position[0],
        position[1],
        position[2] + re_input::PLAYER_CAMERA_AIM_HEIGHT,
    ];
    camera.distance = camera.distance.clamp(0.0, camera.max_distance.max(0.0));
}

pub(crate) fn sync_window_player_visual_state_to_controller(
    player: &mut WindowPlayerState,
) -> Option<WindowPlayerVisualUpdate> {
    let visual = player.visual.as_mut()?;
    let new_position = player.controller.position;
    let new_yaw_degrees =
        player_controller_yaw_to_visual_yaw_degrees(player.controller.yaw_radians);
    let update = WindowPlayerVisualUpdate {
        thing_index: visual.thing_index,
        old_position: visual.position,
        new_position,
        old_yaw_degrees: visual.yaw_degrees,
        new_yaw_degrees,
    };
    visual.position = new_position;
    visual.yaw_degrees = new_yaw_degrees;
    (!window_player_visual_update_is_noop(update)).then_some(update)
}

pub(crate) fn window_player_visual_update_is_noop(update: WindowPlayerVisualUpdate) -> bool {
    let delta = [
        update.new_position[0] - update.old_position[0],
        update.new_position[1] - update.old_position[1],
        update.new_position[2] - update.old_position[2],
    ];
    let moved = delta.iter().any(|value| value.abs() > 0.0001);
    let rotated =
        normalized_degrees_delta(update.old_yaw_degrees, update.new_yaw_degrees).abs() > 0.0001;
    !moved && !rotated
}

pub(crate) fn normalized_degrees_delta(from: f32, to: f32) -> f32 {
    if !from.is_finite() || !to.is_finite() {
        return 0.0;
    }
    let mut delta = (to - from) % 360.0;
    if delta > 180.0 {
        delta -= 360.0;
    } else if delta < -180.0 {
        delta += 360.0;
    }
    delta
}

pub(crate) fn default_window_camera(
    upload: &re_scene::RenderSceneUpload,
    bounds: Option<re_scene::SceneBounds>,
) -> re_scene::SceneDebugCamera {
    upload
        .debug_camera_start
        .map(|start| re_scene::SceneDebugCamera::from_scene_start(start, bounds))
        .unwrap_or_else(|| re_scene::SceneDebugCamera::from_bounds(bounds))
}

pub(crate) fn scene_camera_start_upload_from_render_start(
    start: re_scene::RenderSceneCameraStartPlan,
) -> re_scene::SceneCameraStartUpload {
    re_scene::SceneCameraStartUpload {
        position: start.position,
        forward: start.forward,
        sector_index: start.sector_index,
    }
}

pub(crate) fn build_window_player_state(
    provider: &re_assets::AssetProvider,
    upload: &re_scene::RenderSceneUpload,
    plan: &re_scene::RenderScenePlan,
    bounds: Option<re_scene::SceneBounds>,
    visual: Option<WindowPlayerVisualState>,
) -> Option<WindowPlayerState> {
    let (collision, collision_triangle_foley_ids) =
        build_world_collision_mesh_from_upload(provider, upload, plan)?;
    let start = upload
        .debug_camera_start
        .map(|start| start.position)
        .or_else(|| bounds.map(|bounds| bounds.center()))
        .unwrap_or([0.0; 3]);
    let mut controller = re_game::PlayerController::new(start);
    if let Some(start) = upload.debug_camera_start {
        controller.yaw_radians = visual_yaw_degrees_to_player_controller_yaw(
            player_visual_yaw_degrees_from_forward(start.forward),
        );
    }
    let current_sector_index = controller
        .snap_to_world(&collision)
        .and_then(|hit| hit.sector_index)
        .or_else(|| upload.debug_camera_start.map(|start| start.sector_index));
    Some(WindowPlayerState {
        controller,
        collision,
        collision_triangle_foley_ids,
        current_sector_index,
        visual,
        enabled: true,
        noclip: false,
        health: PLAYER_MAX_HEALTH,
        max_health: PLAYER_MAX_HEALTH,
    })
}

pub(crate) fn sync_window_player_health_from_actor(
    player: &mut WindowPlayerState,
    actor: &re_game::RuntimeActorState,
) {
    let max_health = f32::from_bits(actor.max_health_bits);
    if max_health.is_finite() && max_health > 0.0 {
        player.max_health = max_health;
    }
    if actor.flags & THING_AF_DEAD != 0 {
        player.health = 0.0;
        return;
    }
    let health = f32::from_bits(actor.health_bits);
    if health.is_finite() {
        player.health = health.clamp(0.0, player.max_health);
    }
}

pub(crate) fn select_window_entrance_start(
    plan: &re_scene::RenderScenePlan,
    entrance: i32,
    alternate_source: WindowEntranceStartSource,
    player_source: WindowEntranceStartSource,
) -> Option<(
    re_scene::RenderSceneCameraStartPlan,
    WindowEntranceStartSource,
)> {
    let entrance_num = u32::try_from(entrance).ok()?;
    const PLAYER_START_ORDER: u32 = 0;
    find_window_start_by_entrance(&plan.player_starts, entrance_num, PLAYER_START_ORDER)
        .map(|start| (start, player_source))
        .or_else(|| {
            find_window_start_by_entrance(&plan.alternate_starts, entrance_num, PLAYER_START_ORDER)
                .map(|start| (start, alternate_source))
        })
        .or_else(|| {
            find_window_start_by_index(&plan.alternate_starts, entrance_num)
                .map(|start| (start, alternate_source))
        })
}

pub(crate) fn find_window_start_by_index(
    starts: &[re_scene::RenderSceneCameraStartPlan],
    start_index: u32,
) -> Option<re_scene::RenderSceneCameraStartPlan> {
    starts
        .iter()
        .find(|start| start.start_index == start_index)
        .copied()
}

pub(crate) fn find_window_start_by_entrance(
    starts: &[re_scene::RenderSceneCameraStartPlan],
    entrance_num: u32,
    order: u32,
) -> Option<re_scene::RenderSceneCameraStartPlan> {
    starts
        .iter()
        .find(|start| start.entrance_num == entrance_num && start.order == order)
        .copied()
}

pub(crate) fn window_entrance_start_source_name(source: WindowEntranceStartSource) -> &'static str {
    match source {
        WindowEntranceStartSource::MergedAlternate => "merged_alternate",
        WindowEntranceStartSource::MergedPlayer => "merged_player",
    }
}

pub(crate) fn build_world_collision_mesh_from_upload(
    provider: &re_assets::AssetProvider,
    upload: &re_scene::RenderSceneUpload,
    plan: &re_scene::RenderScenePlan,
) -> Option<(re_game::WorldCollisionMesh, Vec<Option<u8>>)> {
    let world = upload.world.as_ref()?;
    let vertices = world
        .vertices
        .iter()
        .map(|vertex| vertex.position)
        .collect::<Vec<_>>();
    let triangle_count = world.indices.len() / 3;
    let mut triangle_sectors = vec![None; triangle_count];
    for batch in &world.batches {
        let first_triangle = batch.first_index as usize / 3;
        let batch_triangle_count = batch.index_count as usize / 3;
        let end = first_triangle
            .saturating_add(batch_triangle_count)
            .min(triangle_sectors.len());
        for sector in &mut triangle_sectors[first_triangle.min(end)..end] {
            *sector = Some(batch.sector_index);
        }
    }
    let mut triangle_foley_ids = vec![None; triangle_count];
    if let Some(level) = &plan.level {
        let material_foley_ids = level
            .material_names
            .iter()
            .map(|name| game_material_foley_id(provider, name))
            .collect::<Vec<_>>();
        for batch in &level.geometry.batches {
            let first_triangle = batch.first_index as usize / 3;
            let batch_triangle_count = batch.index_count as usize / 3;
            let end = first_triangle
                .saturating_add(batch_triangle_count)
                .min(triangle_foley_ids.len());
            let foley_id = usize::try_from(batch.material_index_raw)
                .ok()
                .and_then(|index| material_foley_ids.get(index).copied());
            for material in &mut triangle_foley_ids[first_triangle.min(end)..end] {
                *material = foley_id;
            }
        }
    }
    let mut collision = re_game::WorldCollisionMesh::from_indexed_vertices_with_triangle_sectors(
        &vertices,
        &world.indices,
        &triangle_sectors,
    );
    if let Some(level) = &plan.level {
        collision.set_sector_topology(&level.sector_topology);
        let mut triangle_path_nodes = vec![None; triangle_count];
        let mut triangle_view_planes = vec![None; triangle_count];
        let mut triangle_walked_on = vec![false; triangle_count];
        let mut triangle_polished = vec![false; triangle_count];
        for batch in &level.geometry.batches {
            if batch.flags & re_scene::LEVEL_BATCH_SEEN_PAST != 0 {
                continue;
            }
            let walked_on = batch.flags & re_scene::LEVEL_BATCH_WALKED_ON != 0;
            let polished = batch.flags & re_scene::LEVEL_BATCH_POLISHED != 0;
            let first_polygon = batch.first_polygon as usize;
            let polygons = level
                .geometry
                .polygons
                .iter()
                .skip(first_polygon)
                .take(batch.polygon_count as usize);
            for polygon in polygons {
                let first_triangle = polygon.first_index as usize / 3;
                let end = first_triangle
                    .saturating_add(polygon.index_count as usize / 3)
                    .min(triangle_view_planes.len());
                triangle_view_planes[first_triangle.min(end)..end].fill(Some(polygon.plane));
                triangle_walked_on[first_triangle.min(end)..end].fill(walked_on);
                triangle_polished[first_triangle.min(end)..end].fill(polished);
            }
        }
        collision.set_view_planes(triangle_view_planes);
        collision.set_polished(triangle_polished);
        collision.set_walk_floors(&triangle_walked_on);
        for polygon in &level.geometry.polygons {
            if polygon.path_node_index_raw == u32::MAX {
                continue;
            }
            let first_triangle = polygon.first_index as usize / 3;
            let end = first_triangle
                .saturating_add(polygon.index_count as usize / 3)
                .min(triangle_path_nodes.len());
            for node in &mut triangle_path_nodes[first_triangle.min(end)..end] {
                *node = Some(polygon.path_node_index_raw);
            }
        }
        collision.set_path_nodes(triangle_path_nodes, level.path_nodes.clone());
    }
    (!collision.is_empty()).then_some((collision, triangle_foley_ids))
}

pub(crate) fn game_material_foley_id(
    provider: &re_assets::AssetProvider,
    material_name: &str,
) -> u8 {
    let leaf = material_name
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(material_name);
    let path = if leaf.rsplit_once('.').is_some() {
        material_name.to_owned()
    } else {
        format!("{material_name}.nam")
    };
    let Ok(blob) = provider.open(&path, re_assets::AssetClass::Material) else {
        return 5;
    };
    let text = String::from_utf8_lossy(&blob.bytes);
    let Ok(material) = re_formats::parse_nam(&text) else {
        return 5;
    };
    let sound_name = material
        .commands
        .iter()
        .find(|command| command.keyword.eq_ignore_ascii_case("sound"))
        .and_then(|command| command.args.first())
        .map(String::as_str);
    material_foley_id_from_sound(sound_name)
}

pub(crate) fn material_foley_id_from_sound(sound_name: Option<&str>) -> u8 {
    match sound_name
        .map(|value| value.to_ascii_lowercase())
        .as_deref()
    {
        Some("carpet") => 0,
        Some("dirt") => 1,
        Some("metal") => 2,
        Some("wet") => 3,
        Some("snow") => 4,
        Some("stone") => 5,
        Some("street") => 6,
        Some("wood") => 7,
        Some("creaky") => 8,
        Some("silent") => 9,
        _ => 5,
    }
}

pub(crate) fn build_window_interaction_positions_from_render_plan(
    plan: &re_scene::RenderScenePlan,
) -> BTreeMap<usize, [f32; 3]> {
    let mut positions = BTreeMap::new();
    for instance in &plan.instances {
        if let Some(position) = instance.first_frame_position {
            positions.entry(instance.thing_index).or_insert(position);
        }
    }
    for drawable in &plan.drawables {
        if let Some(position) = drawable.frame_position {
            positions.entry(drawable.thing_index).or_insert(position);
        }
    }
    positions
}

pub(crate) fn build_window_interaction_bounds_from_render_plan(
    plan: &re_scene::RenderScenePlan,
) -> BTreeMap<usize, TriggerBounds> {
    let mut bounds_by_thing = BTreeMap::new();
    for drawable in &plan.drawables {
        if !is_window_trigger_region_drawable(drawable) {
            continue;
        }
        let Some(bounds) = window_trigger_bounds_for_drawable(drawable) else {
            continue;
        };
        bounds_by_thing
            .entry(drawable.thing_index)
            .and_modify(|existing: &mut TriggerBounds| existing.include(bounds))
            .or_insert(bounds);
    }
    bounds_by_thing
}

pub(crate) fn build_window_region_volumes_from_render_plan(
    plan: &re_scene::RenderScenePlan,
) -> BTreeMap<usize, RegionVolume> {
    let mut region_sector_links = plan
        .drawables
        .iter()
        .filter(|drawable| is_window_trigger_region_drawable(drawable))
        .map(|drawable| {
            let sector_links = plan
                .instances
                .iter()
                .find(|instance| instance.thing_index == drawable.thing_index)
                .map(|instance| instance.sector_links.clone())
                .unwrap_or_default();
            (drawable.thing_index, sector_links)
        })
        .collect::<BTreeMap<_, _>>();
    cap_region_sector_links(&mut region_sector_links);
    let mut volumes = BTreeMap::new();
    for drawable in &plan.drawables {
        if !is_window_trigger_region_drawable(drawable) {
            continue;
        }
        let Some(origin) = drawable.frame_position else {
            continue;
        };
        let Ok(thing_guid) = i32::try_from(drawable.thing_guid) else {
            continue;
        };
        let rotation_degrees = drawable.frame_aux_vector.unwrap_or([0.0; 3]);
        let sector_links = region_sector_links
            .get(&drawable.thing_index)
            .cloned()
            .unwrap_or_default();
        if sector_links.is_empty() {
            continue;
        }
        let planes = region_planes(&drawable.model_collision_planes);
        if planes.is_empty() {
            continue;
        }
        volumes.insert(
            drawable.thing_index,
            RegionVolume {
                thing_guid,
                origin,
                rotation_degrees,
                sector_links,
                planes,
            },
        );
    }
    volumes
}

pub(crate) fn cap_region_sector_links(region_sector_links: &mut BTreeMap<usize, Vec<u32>>) {
    let mut sector_region_counts = BTreeMap::<u32, usize>::new();
    for sector_links in region_sector_links.values_mut() {
        sector_links.retain(|sector_index| {
            let count = sector_region_counts.entry(*sector_index).or_default();
            if *count >= 32 {
                return false;
            }
            *count += 1;
            true
        });
    }
}

pub(crate) fn region_planes(authored_planes: &[[f32; 4]]) -> Vec<RegionPlane> {
    authored_planes
        .iter()
        .filter(|plane| plane.iter().all(|value| value.is_finite()))
        .map(|plane| RegionPlane {
            normal: [plane[0], plane[1], plane[2]],
            distance: plane[3],
        })
        .collect()
}

pub(crate) fn build_window_actor_render_bounds_from_render_plan(
    plan: &re_scene::RenderScenePlan,
) -> BTreeMap<i32, TriggerBounds> {
    let actor_guids = plan
        .drawables
        .iter()
        .filter(|drawable| is_window_actor_drawable(drawable))
        .filter_map(|drawable| i32::try_from(drawable.thing_guid).ok())
        .collect::<BTreeSet<_>>();
    let mut bounds_by_actor = BTreeMap::new();
    for drawable in &plan.drawables {
        if !is_window_actor_drawable(drawable) {
            continue;
        }
        let Ok(actor_guid) = i32::try_from(drawable.thing_guid) else {
            continue;
        };
        if !actor_guids.contains(&actor_guid) {
            continue;
        }
        let Some(bounds) = window_trigger_bounds_for_drawable(drawable) else {
            continue;
        };
        // An actor walks away from where the scene put it, so its body is kept as it
        // sits around the actor rather than where it stood when the scene loaded.
        let origin = drawable.frame_position.unwrap_or([0.0; 3]);
        let bounds = TriggerBounds {
            min: std::array::from_fn(|axis| bounds.min[axis] - origin[axis]),
            max: std::array::from_fn(|axis| bounds.max[axis] - origin[axis]),
        };
        bounds_by_actor
            .entry(actor_guid)
            .and_modify(|existing: &mut TriggerBounds| existing.include(bounds))
            .or_insert(bounds);
    }
    bounds_by_actor
}

pub(crate) fn build_window_thing_types_from_render_plan(
    plan: &re_scene::RenderScenePlan,
) -> BTreeMap<i32, u32> {
    plan.instances
        .iter()
        .filter_map(|instance| {
            let guid = i32::try_from(instance.thing_guid).ok()?;
            (guid != 0).then_some((guid, instance.thing_type?))
        })
        .collect()
}

pub(crate) fn build_window_thing_collision_profiles_from_render_plan(
    plan: &re_scene::RenderScenePlan,
) -> BTreeMap<i32, (i32, u32, u32, u32, i32, u32)> {
    plan.instances
        .iter()
        .filter_map(|instance| {
            let guid = i32::try_from(instance.thing_guid).ok()?;
            (guid != 0).then_some((
                guid,
                (
                    instance.collide_type,
                    instance.collide_radius_bits,
                    instance.collide_height_bits,
                    instance.proximity_radius_bits,
                    instance.container_flags,
                    instance.container_health_bits,
                ),
            ))
        })
        .collect()
}

pub(crate) fn build_window_thing_flags_from_render_plan(
    plan: &re_scene::RenderScenePlan,
) -> BTreeMap<i32, i32> {
    plan.instances
        .iter()
        .filter_map(|instance| {
            let guid = i32::try_from(instance.thing_guid).ok()?;
            (guid != 0).then_some((guid, instance.thing_flags? as i32))
        })
        .collect()
}

pub(crate) fn build_window_thing_render_flags_from_render_plan(
    plan: &re_scene::RenderScenePlan,
) -> BTreeMap<i32, i32> {
    plan.drawables
        .iter()
        .filter_map(|drawable| {
            let guid = i32::try_from(drawable.thing_guid).ok()?;
            (guid != 0).then_some((guid, drawable.render_flags? as i32))
        })
        .collect()
}

pub(crate) fn build_window_thing_render_bounds_from_render_plan(
    plan: &re_scene::RenderScenePlan,
) -> BTreeMap<i32, TriggerBounds> {
    let mut bounds_by_thing = BTreeMap::new();
    for instance in &plan.instances {
        let Ok(thing_guid) = i32::try_from(instance.thing_guid) else {
            continue;
        };
        if thing_guid == 0 {
            continue;
        }
        let Some(bounds) = window_primary_model_bounds_for_thing(plan, thing_guid) else {
            continue;
        };
        bounds_by_thing.insert(thing_guid, bounds);
    }
    bounds_by_thing
}

pub(crate) fn window_primary_model_bounds_for_thing(
    plan: &re_scene::RenderScenePlan,
    thing_guid: i32,
) -> Option<TriggerBounds> {
    let thing_guid = u32::try_from(thing_guid).ok()?;
    let drawable_index = plan
        .instances
        .iter()
        .find(|instance| instance.thing_guid == thing_guid)?
        .drawable_index?;
    let drawable = plan.drawables.get(usize::try_from(drawable_index).ok()?)?;
    window_local_bounds_for_drawable(drawable)
}

pub(crate) fn is_window_actor_drawable(drawable: &re_scene::RenderSceneDrawable) -> bool {
    matches!(drawable.thing_type, Some(0 | 7))
}

pub(crate) fn is_window_trigger_region_drawable(drawable: &re_scene::RenderSceneDrawable) -> bool {
    drawable.thing_type == Some(3)
        || drawable
            .template_name
            .as_deref()
            .is_some_and(|name| name.to_ascii_lowercase().starts_with("trigger_region"))
}

pub(crate) fn window_local_bounds_for_drawable(
    drawable: &re_scene::RenderSceneDrawable,
) -> Option<TriggerBounds> {
    if let Some((min, max)) = drawable.model_bounds
        && min.iter().chain(max.iter()).all(|value| value.is_finite())
        && (0..3).all(|axis| max[axis] >= min[axis])
    {
        return Some(TriggerBounds { min, max });
    }
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for vertex in &drawable.geometry.vertices {
        let position = vertex.position;
        if !position.iter().all(|value| value.is_finite()) {
            continue;
        }
        for axis in 0..3 {
            min[axis] = min[axis].min(position[axis]);
            max[axis] = max[axis].max(position[axis]);
        }
    }
    min.iter()
        .chain(max.iter())
        .all(|value| value.is_finite())
        .then_some(TriggerBounds { min, max })
        .filter(|bounds| (0..3).all(|axis| bounds.max[axis] >= bounds.min[axis]))
}

pub(crate) fn window_trigger_bounds_for_drawable(
    drawable: &re_scene::RenderSceneDrawable,
) -> Option<TriggerBounds> {
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for vertex in &drawable.geometry.vertices {
        let position = transform_window_model_position(
            vertex.position,
            drawable.frame_position,
            drawable.frame_aux_vector,
        );
        if !position.iter().all(|value| value.is_finite()) {
            continue;
        }
        for axis in 0..3 {
            min[axis] = min[axis].min(position[axis]);
            max[axis] = max[axis].max(position[axis]);
        }
    }
    min.iter()
        .chain(max.iter())
        .all(|value| value.is_finite())
        .then_some(TriggerBounds { min, max })
        .filter(|bounds| (0..3).all(|axis| bounds.max[axis] >= bounds.min[axis]))
}

pub(crate) fn transform_window_model_position(
    position: [f32; 3],
    translation: Option<[f32; 3]>,
    rotation_degrees: Option<[f32; 3]>,
) -> [f32; 3] {
    let rotated = rotate_window_model_vector(position, rotation_degrees);
    translation.map_or(rotated, |translation| {
        [
            rotated[0] + translation[0],
            rotated[1] + translation[1],
            rotated[2] + translation[2],
        ]
    })
}

pub(crate) fn rotate_window_model_vector(
    vector: [f32; 3],
    rotation_degrees: Option<[f32; 3]>,
) -> [f32; 3] {
    let Some(rotation_degrees) = rotation_degrees else {
        return vector;
    };
    if !rotation_degrees.iter().all(|value| value.is_finite()) {
        return vector;
    }
    let rotation = glam::Mat3::from_euler(
        glam::EulerRot::XYZ,
        rotation_degrees[0].to_radians(),
        rotation_degrees[1].to_radians(),
        rotation_degrees[2].to_radians(),
    );
    (rotation * glam::Vec3::from_array(vector)).to_array()
}

pub(crate) fn build_window_actor_weapon_templates(
    actor_weapons: &[re_scene::RenderSceneActorWeaponPlan],
) -> BTreeMap<i32, String> {
    actor_weapons
        .iter()
        .filter_map(|weapon| {
            let actor_guid = i32::try_from(weapon.thing_guid).ok()?;
            Some((actor_guid, weapon.weapon_template_name.clone()))
        })
        .collect()
}

pub(crate) fn build_window_actor_mind_flags(
    actor_ai: &[re_scene::RenderSceneActorAiPlan],
) -> BTreeMap<i32, i32> {
    actor_ai
        .iter()
        .filter_map(|ai| {
            let actor_guid = i32::try_from(ai.thing_guid).ok()?;
            let mind_flags = i32::try_from(ai.mind_flags).ok()?;
            Some((actor_guid, mind_flags))
        })
        .collect()
}

pub(crate) fn initial_ai_mode(thing_type: Option<u32>, behavior_class: u32) -> i32 {
    if thing_type == Some(7) {
        return AI_MODE_RAW_PARTY;
    }
    match behavior_class {
        1 => AI_MODE_RAW_PEDWANDER,
        3 => AI_MODE_RAW_PEDFLY,
        4 => AI_MODE_RAW_STATIC,
        _ => AI_MODE_RAW_ENEMYSEARCH,
    }
}

pub(crate) fn build_window_actor_ai_profiles(
    actor_ai: &[re_scene::RenderSceneActorAiPlan],
) -> BTreeMap<i32, ActorAiProfile> {
    actor_ai
        .iter()
        .filter_map(|ai| {
            let actor_guid = i32::try_from(ai.thing_guid).ok()?;
            Some((
                actor_guid,
                ActorAiProfile {
                    class_name: ai.ai_class_name.clone(),
                    team: ai.team,
                    behavior_class: ai.behavior_class,
                    interest_num: ai.interest_num,
                    wander_radius: f32::from_bits(ai.wander_radius_bits),
                    walk_speed: ai
                        .walk_speed_bits
                        .map(f32::from_bits)
                        .filter(|speed| speed.is_finite() && *speed > 0.0)
                        .unwrap_or(NPC_CHASE_SPEED),
                    run_speed: ai
                        .run_speed_bits
                        .map(f32::from_bits)
                        .filter(|speed| speed.is_finite() && *speed > 0.0)
                        .unwrap_or(NPC_CHASE_SPEED),
                    move_flags: ai.move_flags,
                    move_rate_ms: ai.move_rate_ms,
                    move_distance: f32::from_bits(ai.move_distance_bits),
                    mind_flags: ai.mind_flags,
                    initial_mode_raw: initial_ai_mode(ai.thing_type, ai.behavior_class),
                    attack_type: ai.attack_type,
                    attack_flags: ai.attack_flags,
                    attack_rate_ms: ai.attack_rate_ms,
                    attack_alt_probability: f32::from_bits(ai.attack_alt_probability_bits),
                    chase_distance: f32::from_bits(ai.chase_distance_bits),
                    search_style: ai.search_style,
                    search_distance: f32::from_bits(ai.search_distance_bits),
                    break_distance: f32::from_bits(ai.break_distance_bits),
                    very_low_health_percent: f32::from_bits(ai.very_low_health_percent_bits),
                    low_health_percent: f32::from_bits(ai.low_health_percent_bits),
                    high_damage_percent: f32::from_bits(ai.high_damage_percent_bits),
                    low_blood_percent: f32::from_bits(ai.low_blood_percent_bits),
                    discipline_heal_rate_ms: ai.discipline_heal_rate_ms,
                    item_heal_rate_ms: ai.item_heal_rate_ms,
                    item_blood_rate_ms: ai.item_blood_rate_ms,
                    feed_duration_ms: ai.feed_duration_ms,
                    disciplines: ai.disciplines.clone(),
                },
            ))
        })
        .collect()
}
