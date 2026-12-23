//! Model animation data and transform math.

use super::*;

pub(crate) const NOD_INSTANCE_BONE_RUNTIME_SIZE: u32 = 0x110;

pub(crate) const WEAPON_OVERLAY_MOTION_TAG: u32 = 26;

#[derive(Debug, Clone, PartialEq)]
pub struct RenderModelAnimationPlan {
    pub motion_set_name: String,
    pub mode: String,
    pub animation_name: String,
    pub duration_ms: f32,
    pub event_tags: Vec<RenderModelAnimationEventPlan>,
    pub bone_count: u32,
    pub bones: Vec<RenderModelBonePlan>,
    pub tags: Vec<RenderModelMotionTagPlan>,
    pub mouths: Vec<RenderModelMouthShapePlan>,
    pub tracks: Vec<RenderModelAnimationTrack>,
    /// The thing shows this clip's first frame and waits for a script to play a motion. Set
    /// when its motion set has nothing it plays by itself (a chest that only opens, a sheet
    /// that is only thrown off).
    pub hold_first_frame: bool,
    /// The clip runs once from when the thing comes into being and rests on its last frame, like
    /// a barrel falling to pieces.
    pub plays_once: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenderModelAnimationEventPlan {
    pub frame: f32,
    pub tag_type: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderModelMotionSetPlan {
    pub motion_set_name: String,
    pub motions: Vec<RenderModelMotionEntryPlan>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderModelMotionEntryPlan {
    pub index: u32,
    pub mode: String,
    pub animation_name: String,
    pub flags: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenderModelBonePlan {
    pub rest_translate: [f32; 3],
    pub rest_matrix_inverse: [f32; 12],
    pub parent_id: i16,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RenderModelMotionTagPlan {
    pub name: String,
    pub tag_id: Option<u32>,
    pub bone_index: u32,
    pub offset: [f32; 3],
    pub has_offset: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenderModelMouthShapePlan {
    pub shape: char,
    pub bone_index: u32,
    pub rotation: [f32; 3],
    pub translation: [f32; 3],
    pub has_translation: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RenderModelAnimationTrack {
    pub bone_index: u32,
    pub track_type: u32,
    pub keys: Vec<RenderModelAnimationKey>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenderModelAnimationKey {
    pub frame_ms: f32,
    pub frame_scale: f32,
    pub value: [f32; 3],
    pub c_factor: [f32; 3],
    pub b_factor: [f32; 3],
    pub a_factor: [f32; 3],
}

#[derive(Debug, Clone, PartialEq)]
pub struct RenderSkyAnimationPlan {
    pub name: String,
    pub duration_ms: f32,
    pub bone_count: u32,
    pub bones: Vec<RenderSkyBonePlan>,
    pub tracks: Vec<RenderSkyAnimationTrack>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenderSkyBonePlan {
    pub rest_translate: [f32; 3],
    pub rest_matrix_inverse: [f32; 12],
    pub parent_id: i16,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RenderSkyAnimationTrack {
    pub bone_index: u32,
    pub track_type: u32,
    pub keys: Vec<RenderSkyAnimationKey>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenderSkyAnimationKey {
    pub frame_ms: f32,
    pub frame_scale: f32,
    pub value: [f32; 3],
    pub c_factor: [f32; 3],
    pub b_factor: [f32; 3],
    pub a_factor: [f32; 3],
}

pub fn sample_render_model_motion_tag_position(
    animation: &RenderModelAnimationPlan,
    tag_id: u32,
    animation_time_ms: u64,
    local_offset: [f32; 3],
    frame_position: Option<[f32; 3]>,
    frame_aux_vector: Option<[f32; 3]>,
) -> Option<[f32; 3]> {
    let tag = animation
        .tags
        .iter()
        .find(|tag| tag.tag_id == Some(tag_id))
        .or_else(|| {
            if tag_id == WEAPON_OVERLAY_MOTION_TAG {
                animation
                    .tags
                    .iter()
                    .find(|tag| tag.name.eq_ignore_ascii_case("weapon"))
            } else {
                None
            }
        })?;
    let bone_index = tag.bone_index as usize;
    let poses = model_pose_matrices_for_time(animation, animation_time_ms)?;
    let pose = *poses.get(bone_index)?;
    let tag_offset = [
        tag.offset[0] + local_offset[0],
        tag.offset[1] + local_offset[1],
        tag.offset[2] + local_offset[2],
    ];
    let local_position = mat34_transform_point(pose, tag_offset);
    Some(transform_model_position(
        local_position,
        frame_position,
        frame_aux_vector,
    ))
}

pub(crate) fn normalize_vec3_or(value: [f32; 3], fallback: [f32; 3]) -> [f32; 3] {
    if !value.iter().all(|component| component.is_finite()) {
        return fallback;
    }
    let length = (value[0] * value[0] + value[1] * value[1] + value[2] * value[2]).sqrt();
    if length <= 0.0001 {
        return fallback;
    }
    [value[0] / length, value[1] / length, value[2] / length]
}

pub(crate) fn modifier_payload_vec3_value(
    modifiers: &[NotModifier],
    modifier_type: u32,
) -> Option<[f32; 3]> {
    let modifier = modifiers
        .iter()
        .rev()
        .find(|modifier| modifier.modifier_type == modifier_type)?;
    Some([
        f32::from_le_bytes(modifier.payload[0..4].try_into().ok()?),
        f32::from_le_bytes(modifier.payload[4..8].try_into().ok()?),
        f32::from_le_bytes(modifier.payload[8..12].try_into().ok()?),
    ])
}

pub(crate) fn load_sky_animation(
    provider: &AssetProvider,
    animation_name: &str,
    model_name: &str,
    bones: &[NodBone],
    cache: &mut BTreeMap<String, Option<RenderSkyAnimationPlan>>,
) -> Option<RenderSkyAnimationPlan> {
    let key = format!(
        "{}:{}:{}",
        bones.len(),
        model_name.to_ascii_lowercase(),
        animation_name.to_ascii_lowercase()
    );
    if !cache.contains_key(&key) {
        let loaded = provider
            .open(
                re_core::path::with_extension(animation_name, ".nad"),
                AssetClass::Anim,
            )
            .ok()
            .and_then(|blob| parse_nad(&blob.resolved_path, &blob.bytes).ok())
            .map(|animation| sky_animation_plan_from_nad(animation, bones));
        cache.insert(key.clone(), loaded);
    }
    cache.get(&key).cloned().flatten()
}

pub(crate) fn load_model_animation(
    provider: &AssetProvider,
    motion_set_name: &str,
    bone_key: &str,
    bones: &[NodBone],
    cache: &mut RenderSceneBuildCache,
) -> Option<RenderModelAnimationPlan> {
    if bones.is_empty() {
        return None;
    }
    let motion_set = load_motion_set(provider, motion_set_name, cache)?;
    let motion = select_default_motion(&motion_set)?;
    let hold_first_frame = !motion_plays_by_itself(&motion.mode);
    let plays_once =
        motion.flags & (re_formats::MOTION_NO_LOOP | re_formats::MOTION_END_PAUSE) != 0;
    let key = format!(
        "{}:{}:{}:{}",
        bone_key.to_ascii_lowercase(),
        bones.len(),
        motion_set_name.to_ascii_lowercase(),
        motion.animation_name.to_ascii_lowercase()
    );
    if !cache.model_animations.contains_key(&key) {
        let loaded = provider
            .open(
                re_core::path::with_extension(&motion.animation_name, ".nad"),
                AssetClass::Anim,
            )
            .ok()
            .and_then(|blob| parse_nad(&blob.resolved_path, &blob.bytes).ok())
            .map(|animation| {
                model_animation_plan_from_nad(
                    motion_set_name,
                    &motion.mode,
                    &motion.animation_name,
                    animation,
                    bones,
                    &motion_set.tags,
                    &motion_set.mouths,
                )
            })
            .map(|plan| RenderModelAnimationPlan {
                hold_first_frame,
                plays_once,
                ..plan
            });
        cache.model_animations.insert(key.clone(), loaded);
    }
    cache.model_animations.get(&key).cloned().flatten()
}

pub(crate) fn load_model_motion_set_plan(
    provider: &AssetProvider,
    motion_set_name: &str,
    cache: &mut RenderSceneBuildCache,
) -> Option<RenderModelMotionSetPlan> {
    let motion_set = load_motion_set(provider, motion_set_name, cache)?;
    Some(model_motion_set_plan_from_nms(motion_set_name, &motion_set))
}

pub(crate) fn load_motion_set(
    provider: &AssetProvider,
    motion_set_name: &str,
    cache: &mut RenderSceneBuildCache,
) -> Option<MotionSet> {
    let key = motion_set_name.to_ascii_lowercase();
    if !cache.motion_sets.contains_key(&key) {
        let loaded = provider
            .open(
                re_core::path::with_extension(motion_set_name, ".nms"),
                AssetClass::Motion,
            )
            .ok()
            .and_then(|blob| parse_nms(&blob.resolved_path, &blob.bytes).ok());
        cache.motion_sets.insert(key.clone(), loaded);
    }
    cache.motion_sets.get(&key).cloned().flatten()
}

/// Motion modes a thing plays as soon as it exists: its idle loop, or the ambient motion of a
/// flag, a sign or a curtain.
const SELF_PLAYING_MOTION_MODES: [&str; 3] = ["stand", "idle", "create"];

pub(crate) fn motion_plays_by_itself(mode: &str) -> bool {
    SELF_PLAYING_MOTION_MODES
        .iter()
        .any(|self_playing| mode.eq_ignore_ascii_case(self_playing))
}

pub(crate) fn select_default_motion(motion_set: &MotionSet) -> Option<&re_formats::MotionEntry> {
    SELF_PLAYING_MOTION_MODES
        .iter()
        .find_map(|mode| {
            motion_set
                .motions
                .iter()
                .find(|motion| motion.mode.eq_ignore_ascii_case(mode))
        })
        .or_else(|| motion_set.motions.first())
}

pub(crate) fn model_motion_set_plan_from_nms(
    motion_set_name: &str,
    motion_set: &MotionSet,
) -> RenderModelMotionSetPlan {
    RenderModelMotionSetPlan {
        motion_set_name: motion_set_name.to_owned(),
        motions: motion_set
            .motions
            .iter()
            .enumerate()
            .map(|(index, motion)| RenderModelMotionEntryPlan {
                index: index as u32,
                mode: motion.mode.clone(),
                animation_name: motion.animation_name.clone(),
                flags: motion.flags,
            })
            .collect(),
    }
}

pub(crate) fn model_animation_plan_from_nad(
    motion_set_name: &str,
    mode: &str,
    animation_name: &str,
    animation: NadAnimation,
    bones: &[NodBone],
    tags: &[re_formats::MotionTag],
    mouths: &[re_formats::MotionMouthShape],
) -> RenderModelAnimationPlan {
    let event_tags = animation
        .tags
        .iter()
        .map(|tag| RenderModelAnimationEventPlan {
            frame: tag.frame,
            tag_type: tag.tag_type,
        })
        .collect();
    RenderModelAnimationPlan {
        motion_set_name: motion_set_name.to_owned(),
        mode: mode.to_owned(),
        animation_name: animation_name.to_owned(),
        duration_ms: animation.duration_frames,
        event_tags,
        bone_count: bones.len() as u32,
        bones: bones.iter().map(model_animation_bone_from_nod).collect(),
        tags: tags
            .iter()
            .filter(|tag| tag.bone_index < bones.len() as u32)
            .map(model_animation_tag_from_nms)
            .collect(),
        mouths: mouths
            .iter()
            .filter(|mouth| mouth.bone_index < bones.len() as u32)
            .map(|mouth| RenderModelMouthShapePlan {
                shape: mouth.shape,
                bone_index: mouth.bone_index,
                rotation: [mouth.rotation.x, mouth.rotation.y, mouth.rotation.z],
                translation: [
                    mouth.translation.x,
                    mouth.translation.y,
                    mouth.translation.z,
                ],
                has_translation: mouth.has_translation,
            })
            .collect(),
        tracks: animation
            .tracks
            .into_iter()
            .map(model_animation_track_from_nad)
            .collect(),
        hold_first_frame: false,
        plays_once: false,
    }
}

pub(crate) fn model_animation_bone_from_nod(bone: &NodBone) -> RenderModelBonePlan {
    RenderModelBonePlan {
        rest_translate: vec3_to_array(bone.rest_translate),
        rest_matrix_inverse: bone.rest_matrix_inverse.values,
        parent_id: bone.parent_id,
    }
}

pub(crate) fn model_animation_tag_from_nms(
    tag: &re_formats::MotionTag,
) -> RenderModelMotionTagPlan {
    RenderModelMotionTagPlan {
        name: tag.name.clone(),
        tag_id: motion_tag_id(&tag.name),
        bone_index: tag.bone_index,
        offset: vec3_to_array(tag.offset),
        has_offset: tag.has_offset,
    }
}

pub(crate) fn motion_tag_id(name: &str) -> Option<u32> {
    match name.to_ascii_lowercase().as_str() {
        "root" => Some(1),
        "lhip" => Some(2),
        "lknee" => Some(3),
        "lankle" => Some(4),
        "lfoot" => Some(5),
        "rhip" => Some(6),
        "rknee" => Some(7),
        "rankle" => Some(8),
        "rfoot" => Some(9),
        "btunic1" => Some(10),
        "btunic2" => Some(11),
        "btunic3" => Some(12),
        "ftunic1" => Some(13),
        "ftunic2" => Some(14),
        "back1" => Some(15),
        "back2" => Some(16),
        "chest" => Some(17),
        "neck" => Some(18),
        "head" => Some(19),
        "helmet" => Some(20),
        "jaw" => Some(21),
        "rshoulder" => Some(22),
        "relbow" => Some(23),
        "rwrist" => Some(24),
        "rfingers" => Some(25),
        "weapon" => Some(WEAPON_OVERLAY_MOTION_TAG),
        "lshoulder" => Some(27),
        "lelbow" => Some(28),
        "lwrist" => Some(29),
        "lfingers" => Some(30),
        "shield" => Some(31),
        "mcape1" => Some(32),
        "scabbard" => Some(33),
        "user0" => Some(34),
        "user1" => Some(35),
        "user2" => Some(36),
        "user3" => Some(37),
        "user4" => Some(38),
        "user5" => Some(39),
        "user6" => Some(40),
        "user7" => Some(41),
        "user8" => Some(42),
        "user9" => Some(43),
        _ => None,
    }
}

pub(crate) fn model_animation_track_from_nad(track: NadBoneTrack) -> RenderModelAnimationTrack {
    RenderModelAnimationTrack {
        bone_index: track.bone_index,
        track_type: track.track_type,
        keys: track
            .keys
            .into_iter()
            .map(model_animation_key_from_nad)
            .collect(),
    }
}

pub(crate) fn model_animation_key_from_nad(key: NadKeyframe) -> RenderModelAnimationKey {
    RenderModelAnimationKey {
        frame_ms: key.frame,
        frame_scale: key.frame_scale,
        value: vec3_to_array(key.value),
        c_factor: vec3_to_array(key.c_factor),
        b_factor: vec3_to_array(key.b_factor),
        a_factor: vec3_to_array(key.a_factor),
    }
}

pub(crate) fn model_pose_matrices_for_time(
    animation: &RenderModelAnimationPlan,
    animation_time_ms: u64,
) -> Option<Vec<[f32; 12]>> {
    let bone_count = animation.bones.len();
    if bone_count == 0 {
        return None;
    }
    let frame = if animation.duration_ms.is_finite() && animation.duration_ms > 0.0 {
        (animation_time_ms as f32 * 30.0 / 1000.0).rem_euclid(animation.duration_ms)
    } else {
        0.0
    };

    let mut rotations = vec![[0.0f32; 3]; bone_count];
    let mut translations = vec![[0.0f32; 3]; bone_count];
    for track in &animation.tracks {
        let bone_index = track.bone_index as usize;
        if bone_index >= bone_count {
            continue;
        }
        let value = sample_model_animation_track(track, frame);
        match track.track_type {
            0 => add_assign_vec3(&mut rotations[bone_index], value),
            1 => add_assign_vec3(&mut translations[bone_index], value),
            _ => {}
        }
    }

    let mut poses = vec![[0.0f32; 12]; bone_count];
    for index in 0..bone_count {
        let bone = animation.bones[index];
        if !rotations[index].iter().all(|value| value.is_finite())
            || !translations[index].iter().all(|value| value.is_finite())
            || !bone.rest_translate.iter().all(|value| value.is_finite())
        {
            return None;
        }

        let mut local = mat34_from_euler_degrees(rotations[index]);
        local[9] = bone.rest_translate[0] + translations[index][0];
        local[10] = bone.rest_translate[1] + translations[index][1];
        local[11] = bone.rest_translate[2] + translations[index][2];

        poses[index] = if bone.parent_id >= 0 {
            let parent = bone.parent_id as usize;
            if parent >= index {
                return None;
            }
            mat34_multiply(poses[parent], local)
        } else {
            local
        };
    }
    Some(poses)
}

pub(crate) fn sample_model_animation_track(
    track: &RenderModelAnimationTrack,
    frame_ms: f32,
) -> [f32; 3] {
    if track.keys.is_empty() {
        return [0.0; 3];
    }
    let mut key_index = 0usize;
    let last_key = track.keys.len() - 1;
    while key_index < last_key && track.keys[key_index + 1].frame_ms <= frame_ms {
        key_index += 1;
    }
    let key = track.keys[key_index];
    let mut value = key.value;
    let frames_past_base = frame_ms - key.frame_ms;
    if frames_past_base == 0.0 || !key.frame_scale.is_finite() {
        return value;
    }
    let t = frames_past_base * key.frame_scale;
    if !t.is_finite()
        || !key.c_factor.iter().all(|component| component.is_finite())
        || !key.b_factor.iter().all(|component| component.is_finite())
        || !key.a_factor.iter().all(|component| component.is_finite())
    {
        return value;
    }
    let t2 = t * t;
    let t3 = t2 * t;
    for index in 0..3 {
        value[index] +=
            t * key.c_factor[index] + t2 * key.b_factor[index] + t3 * key.a_factor[index];
    }
    value
}

pub(crate) fn mat34_from_euler_degrees(angles: [f32; 3]) -> [f32; 12] {
    let sx = angles[0].to_radians().sin();
    let cx = angles[0].to_radians().cos();
    let sy = angles[1].to_radians().sin();
    let cy = angles[1].to_radians().cos();
    let sz = angles[2].to_radians().sin();
    let cz = angles[2].to_radians().cos();
    let sx_cz = sx * cz;
    let cx_sz = cx * sz;
    let cx_cz = cx * cz;
    [
        cy * cz,
        cy * sz,
        -sy,
        sy * sx_cz - cx_sz,
        sy * sx * sz + cx_cz,
        cy * sx,
        sy * cx_cz + sx * sz,
        sy * cx_sz - sx_cz,
        cx * cy,
        0.0,
        0.0,
        0.0,
    ]
}

pub(crate) fn thing_mat34_from_orientation_degrees(angles: [f32; 3]) -> [f32; 12] {
    let sx = angles[0].to_radians().sin();
    let cx = angles[0].to_radians().cos();
    let sy = angles[1].to_radians().sin();
    let cy = angles[1].to_radians().cos();
    let sz = angles[2].to_radians().sin();
    let cz = angles[2].to_radians().cos();
    [
        cz * cy - sz * sy * sx,
        cz * sy * sx + sz * cy,
        -sy * cx,
        -sz * cx,
        cz * cx,
        sx,
        sz * cy * sx + cz * sy,
        -cz * cy * sx + sz * sy,
        cy * cx,
        0.0,
        0.0,
        0.0,
    ]
}

fn thing_rotation_mat3(angles: [f32; 3]) -> glam::Mat3 {
    let m = thing_mat34_from_orientation_degrees(angles);
    glam::Mat3::from_cols_array(&[m[0], m[1], m[2], m[3], m[4], m[5], m[6], m[7], m[8]])
}

fn thing_orientation_degrees_from_mat3(matrix: glam::Mat3) -> [f32; 3] {
    let c = matrix.to_cols_array();
    thing_orientation_degrees_from_mat34([
        c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7], c[8], 0.0, 0.0, 0.0,
    ])
}

/// The rotation (as thing orientation angles) that turns something oriented `from` into
/// orientation `to`. Subtracting the angles is only right when both differ in yaw alone.
pub fn thing_orientation_rotation_between(from: [f32; 3], to: [f32; 3]) -> [f32; 3] {
    if from[0] == to[0] && from[1] == to[1] {
        return [0.0, 0.0, normalize_signed_degrees(to[2] - from[2])];
    }
    thing_orientation_degrees_from_mat3(
        thing_rotation_mat3(to) * thing_rotation_mat3(from).transpose(),
    )
}

/// The orientation reached by applying `rotation` to something oriented `orientation`.
pub fn thing_orientation_after_rotation(orientation: [f32; 3], rotation: [f32; 3]) -> [f32; 3] {
    if rotation[0] == 0.0 && rotation[1] == 0.0 {
        return [orientation[0], orientation[1], orientation[2] + rotation[2]];
    }
    thing_orientation_degrees_from_mat3(
        thing_rotation_mat3(rotation) * thing_rotation_mat3(orientation),
    )
}

fn normalize_signed_degrees(value: f32) -> f32 {
    let wrapped = (value + 180.0).rem_euclid(360.0) - 180.0;
    if wrapped == -180.0 { 180.0 } else { wrapped }
}

pub fn thing_orientation_degrees_from_mat34(matrix: [f32; 12]) -> [f32; 3] {
    let cx = matrix[3].hypot(matrix[4]);
    let singular_threshold = f32::from_bits(0x3a83_126f);
    if cx < singular_threshold {
        let x = if matrix[5] < 0.0 { -90.0 } else { 90.0 };
        let y = if x < 0.0 {
            (-matrix[1]).atan2(matrix[0]).to_degrees()
        } else {
            matrix[1].atan2(matrix[0]).to_degrees()
        };
        return [x, y, 0.0];
    }
    [
        matrix[5].atan2(cx).to_degrees(),
        (-matrix[2]).atan2(matrix[8]).to_degrees(),
        (-matrix[3]).atan2(matrix[4]).to_degrees(),
    ]
}

pub fn integrate_game_thing_rotational_velocity(
    orientation_degrees: [f32; 3],
    rotational_velocity_degrees: [f32; 3],
    simulation_dt: f32,
) -> [f32; 3] {
    if !orientation_degrees.iter().all(|value| value.is_finite())
        || !rotational_velocity_degrees
            .iter()
            .all(|value| value.is_finite())
        || !simulation_dt.is_finite()
    {
        return orientation_degrees;
    }
    let delta = rotational_velocity_degrees.map(|value| value * simulation_dt);
    if delta.iter().all(|value| *value == 0.0) {
        return orientation_degrees;
    }
    thing_orientation_degrees_from_mat34(mat34_multiply(
        thing_mat34_from_orientation_degrees(orientation_degrees),
        mat34_from_euler_degrees(delta),
    ))
}

pub fn thing_transform_vector_for_orientation(
    orientation_degrees: [f32; 3],
    vector: [f32; 3],
) -> Option<[f32; 3]> {
    if !vector.iter().all(|value| value.is_finite()) {
        return None;
    }
    thing_transform_for_orientation(orientation_degrees)
        .map(|matrix| mat34_transform_vector(matrix, vector))
}

/// What [`thing_transform_vector_for_orientation`] applies to every vector.
pub fn thing_transform_for_orientation(orientation_degrees: [f32; 3]) -> Option<[f32; 12]> {
    orientation_degrees
        .iter()
        .all(|value| value.is_finite())
        .then(|| thing_mat34_from_orientation_degrees(orientation_degrees))
}

pub fn camera_transform_vector_for_orientation(
    orientation_degrees: [f32; 3],
    vector: [f32; 3],
) -> Option<[f32; 3]> {
    if !orientation_degrees.iter().all(|value| value.is_finite())
        || !vector.iter().all(|value| value.is_finite())
    {
        return None;
    }
    Some(mat34_transform_vector(
        mat34_from_euler_degrees(orientation_degrees),
        vector,
    ))
}

pub fn thing_inverse_transform_vector_for_orientation(
    orientation_degrees: [f32; 3],
    vector: [f32; 3],
) -> Option<[f32; 3]> {
    if !orientation_degrees.iter().all(|value| value.is_finite())
        || !vector.iter().all(|value| value.is_finite())
    {
        return None;
    }
    let matrix = thing_mat34_from_orientation_degrees(orientation_degrees);
    Some([
        matrix[0] * vector[0] + matrix[1] * vector[1] + matrix[2] * vector[2],
        matrix[3] * vector[0] + matrix[4] * vector[1] + matrix[5] * vector[2],
        matrix[6] * vector[0] + matrix[7] * vector[1] + matrix[8] * vector[2],
    ])
}

pub fn thing_orientation_for_forward(forward: [f32; 3]) -> Option<[f32; 3]> {
    if !forward.iter().all(|value| value.is_finite()) {
        return None;
    }
    let normalize = |vector: [f32; 3]| {
        let length = (vector[0] * vector[0] + vector[1] * vector[1] + vector[2] * vector[2]).sqrt();
        (length != 0.0).then(|| vector.map(|value| value / length))
    };
    let cross = |left: [f32; 3], right: [f32; 3]| {
        [
            left[1] * right[2] - left[2] * right[1],
            left[2] * right[0] - left[0] * right[2],
            left[0] * right[1] - left[1] * right[0],
        ]
    };
    let forward = normalize(forward)?;
    let mut right = cross(forward, [0.0, 0.0, 1.0]);
    let up = if normalize(right).is_none() {
        let up = normalize(cross([1.0, 0.0, 0.0], forward))?;
        right = cross(forward, up);
        up
    } else {
        right = normalize(right)?;
        cross(right, forward)
    };
    Some(thing_orientation_degrees_from_mat34([
        right[0], right[1], right[2], forward[0], forward[1], forward[2], up[0], up[1], up[2], 0.0,
        0.0, 0.0,
    ]))
}

pub(crate) fn mat34_multiply(lhs: [f32; 12], rhs: [f32; 12]) -> [f32; 12] {
    [
        lhs[6] * rhs[2] + lhs[3] * rhs[1] + lhs[0] * rhs[0],
        lhs[7] * rhs[2] + lhs[4] * rhs[1] + lhs[1] * rhs[0],
        lhs[8] * rhs[2] + lhs[5] * rhs[1] + lhs[2] * rhs[0],
        lhs[6] * rhs[5] + lhs[3] * rhs[4] + lhs[0] * rhs[3],
        lhs[7] * rhs[5] + lhs[4] * rhs[4] + lhs[1] * rhs[3],
        lhs[8] * rhs[5] + lhs[5] * rhs[4] + lhs[2] * rhs[3],
        lhs[6] * rhs[8] + lhs[3] * rhs[7] + lhs[0] * rhs[6],
        lhs[7] * rhs[8] + lhs[4] * rhs[7] + lhs[1] * rhs[6],
        lhs[8] * rhs[8] + lhs[5] * rhs[7] + lhs[2] * rhs[6],
        lhs[6] * rhs[11] + lhs[3] * rhs[10] + lhs[0] * rhs[9] + lhs[9],
        lhs[7] * rhs[11] + lhs[4] * rhs[10] + lhs[1] * rhs[9] + lhs[10],
        lhs[8] * rhs[11] + lhs[5] * rhs[10] + lhs[2] * rhs[9] + lhs[11],
    ]
}

pub(crate) fn mat34_transform_point(matrix: [f32; 12], point: [f32; 3]) -> [f32; 3] {
    [
        matrix[0] * point[0] + matrix[3] * point[1] + matrix[6] * point[2] + matrix[9],
        matrix[1] * point[0] + matrix[4] * point[1] + matrix[7] * point[2] + matrix[10],
        matrix[2] * point[0] + matrix[5] * point[1] + matrix[8] * point[2] + matrix[11],
    ]
}

pub(crate) fn add_assign_vec3(left: &mut [f32; 3], right: [f32; 3]) {
    for index in 0..3 {
        left[index] += right[index];
    }
}

pub(crate) fn mat34_transform_vector(matrix: [f32; 12], vector: [f32; 3]) -> [f32; 3] {
    [
        matrix[0] * vector[0] + matrix[3] * vector[1] + matrix[6] * vector[2],
        matrix[1] * vector[0] + matrix[4] * vector[1] + matrix[7] * vector[2],
        matrix[2] * vector[0] + matrix[5] * vector[1] + matrix[8] * vector[2],
    ]
}

pub(crate) fn sky_animation_plan_from_nad(
    animation: NadAnimation,
    bones: &[NodBone],
) -> RenderSkyAnimationPlan {
    RenderSkyAnimationPlan {
        name: animation.name,
        duration_ms: animation.duration_frames,
        bone_count: bones.len() as u32,
        bones: bones.iter().map(sky_animation_bone_from_nod).collect(),
        tracks: animation
            .tracks
            .into_iter()
            .map(sky_animation_track_from_nad)
            .collect(),
    }
}

pub(crate) fn sky_animation_bone_from_nod(bone: &NodBone) -> RenderSkyBonePlan {
    RenderSkyBonePlan {
        rest_translate: vec3_to_array(bone.rest_translate),
        rest_matrix_inverse: bone.rest_matrix_inverse.values,
        parent_id: bone.parent_id,
    }
}

pub(crate) fn sky_animation_track_from_nad(track: NadBoneTrack) -> RenderSkyAnimationTrack {
    RenderSkyAnimationTrack {
        bone_index: track.bone_index,
        track_type: track.track_type,
        keys: track
            .keys
            .into_iter()
            .map(sky_animation_key_from_nad)
            .collect(),
    }
}

pub(crate) fn sky_animation_key_from_nad(key: NadKeyframe) -> RenderSkyAnimationKey {
    RenderSkyAnimationKey {
        frame_ms: key.frame,
        frame_scale: key.frame_scale,
        value: vec3_to_array(key.value),
        c_factor: vec3_to_array(key.c_factor),
        b_factor: vec3_to_array(key.b_factor),
        a_factor: vec3_to_array(key.a_factor),
    }
}

pub(crate) fn vec3_to_array(value: re_core::Vec3) -> [f32; 3] {
    [value.x, value.y, value.z]
}

pub(crate) fn first_thing_template_record_vec3(
    thing: &re_formats::NsdThing,
    record_type: u32,
) -> Option<[f32; 3]> {
    thing
        .template_records
        .iter()
        .find(|record| record.record_type == record_type)
        .and_then(template_record_payload_vec3)
}

pub(crate) fn template_record_payload_vec3(
    record: &re_formats::NsdTemplateRecord,
) -> Option<[f32; 3]> {
    Some([
        template_record_payload_f32(record, 0)?,
        template_record_payload_f32(record, 1)?,
        template_record_payload_f32(record, 2)?,
    ])
}

pub(crate) fn transform_model_position(
    position: [f32; 3],
    translation: Option<[f32; 3]>,
    rotation_degrees: Option<[f32; 3]>,
) -> [f32; 3] {
    let rotated = rotate_model_vector(position, rotation_degrees);
    translation.map_or(rotated, |translation| {
        [
            rotated[0] + translation[0],
            rotated[1] + translation[1],
            rotated[2] + translation[2],
        ]
    })
}
