//! Motion naming and animation sampling shared by gameplay and rendering.

use std::borrow::Cow;

use crate::*;

const CODEX_EQUIPPED_MOTION_SUFFIXES: [&str; 16] = [
    "",
    "onehand",
    "axe2",
    "sword2",
    "polearm",
    "gun",
    "gun2",
    "bow",
    "shotgun",
    "crossbow",
    "rocket",
    "chainsaw",
    "chaingun",
    "util",
    "util_onehand",
    "util_gun",
];

const CODEX_HURT_MOTION_SUFFIXES: [&str; 13] = [
    "", "onehand", "axe2", "sword2", "polearm", "gun", "gun2", "bow", "shotgun", "crossbow",
    "rocket", "chainsaw", "chaingun",
];

/// The highest motion mode with a name.
pub const LAST_MOTION_MODE: i32 = 256;

pub fn codex_motion_mode_name(motion_set_mode: i32) -> Option<Cow<'static, str>> {
    if let Some(mode_name) = codex_grouped_motion_mode_name(motion_set_mode) {
        return Some(mode_name);
    }
    match motion_set_mode {
        65 => Some(Cow::Borrowed("claw")),
        66 => Some(Cow::Borrowed("swordslash")),
        67 => Some(Cow::Borrowed("swordslash2")),
        68 => Some(Cow::Borrowed("swordthrust")),
        69 => Some(Cow::Borrowed("swordthrust2")),
        70 => Some(Cow::Borrowed("bluntbash")),
        71 => Some(Cow::Borrowed("bluntbash2")),
        72 => Some(Cow::Borrowed("bow")),
        73 => Some(Cow::Borrowed("crossbow")),
        74 => Some(Cow::Borrowed("daggerstab")),
        75 => Some(Cow::Borrowed("daggercut")),
        76 => Some(Cow::Borrowed("swing")),
        77 => Some(Cow::Borrowed("pistol")),
        78 => Some(Cow::Borrowed("rifleaimed")),
        79 => Some(Cow::Borrowed("shotgun")),
        80 => Some(Cow::Borrowed("machinegun")),
        81 => Some(Cow::Borrowed("rocket")),
        82 => Some(Cow::Borrowed("stake")),
        83 => Some(Cow::Borrowed("throw")),
        84 => Some(Cow::Borrowed("polethrust")),
        85 => Some(Cow::Borrowed("poleslash")),
        86 => Some(Cow::Borrowed("bluntslash")),
        87 => Some(Cow::Borrowed("bluntslash2")),
        88 => Some(Cow::Borrowed("clawspecial")),
        89 => Some(Cow::Borrowed("punch")),
        90 => Some(Cow::Borrowed("chainsaw")),
        91 => Some(Cow::Borrowed("toss")),
        92 => Some(Cow::Borrowed("uzi")),
        93 => Some(Cow::Borrowed("flamethrower")),
        94 => Some(Cow::Borrowed("chaingun")),
        95 => Some(Cow::Borrowed("util_swordslash")),
        96 => Some(Cow::Borrowed("util_swordthrust")),
        97 => Some(Cow::Borrowed("util_bluntbash")),
        98 => Some(Cow::Borrowed("util_daggerstab")),
        99 => Some(Cow::Borrowed("util_daggercut")),
        100 => Some(Cow::Borrowed("util_swing")),
        101 => Some(Cow::Borrowed("util_pistol")),
        102 => Some(Cow::Borrowed("util_stake")),
        103 => Some(Cow::Borrowed("util_throw")),
        104 => Some(Cow::Borrowed("util_bluntslash")),
        105 => Some(Cow::Borrowed("util_punch")),
        106 => Some(Cow::Borrowed("util_toss")),
        107 => Some(Cow::Borrowed("util_uzi")),
        108 => Some(Cow::Borrowed("block1h")),
        109 => Some(Cow::Borrowed("block2h")),
        110 => Some(Cow::Borrowed("parry1h")),
        111 => Some(Cow::Borrowed("parry2h")),
        112 => Some(Cow::Borrowed("shield")),
        113 => Some(Cow::Borrowed("duck")),
        114 => Some(Cow::Borrowed("damagelight")),
        115 => Some(Cow::Borrowed("damagemedium")),
        116 => Some(Cow::Borrowed("damageheavy")),
        117 => Some(Cow::Borrowed("talk")),
        118 => Some(Cow::Borrowed("listen")),
        119 => Some(Cow::Borrowed("feed")),
        120 => Some(Cow::Borrowed("embraced")),
        121 => Some(Cow::Borrowed("deathquick")),
        122 => Some(Cow::Borrowed("deathslow")),
        123 => Some(Cow::Borrowed("deathdramatic")),
        124 => Some(Cow::Borrowed("deathsunlight")),
        125 => Some(Cow::Borrowed("deathstaked")),
        126 => Some(Cow::Borrowed("deathclawed")),
        127 => Some(Cow::Borrowed("create")),
        128 => Some(Cow::Borrowed("feeding")),
        129 => Some(Cow::Borrowed("draining")),
        130 => Some(Cow::Borrowed("feedrelease")),
        131 => Some(Cow::Borrowed("feederdrained")),
        132 => Some(Cow::Borrowed("deathdrained")),
        133 => Some(Cow::Borrowed("feedreleased")),
        134 => Some(Cow::Borrowed("feedwrist")),
        135 => Some(Cow::Borrowed("embracedwrist")),
        136 => Some(Cow::Borrowed("feedingwrist")),
        137 => Some(Cow::Borrowed("drainingwrist")),
        138 => Some(Cow::Borrowed("feedreleasewrist")),
        139 => Some(Cow::Borrowed("feedreleasedwrist")),
        145 => Some(Cow::Borrowed("spell")),
        146 => Some(Cow::Borrowed("spellhands")),
        147 => Some(Cow::Borrowed("spellthrow")),
        148 => Some(Cow::Borrowed("spellspit")),
        149 => Some(Cow::Borrowed("awaken")),
        150 => Some(Cow::Borrowed("unstake")),
        151 => Some(Cow::Borrowed("unstaked")),
        167 => Some(Cow::Borrowed("confused")),
        168 => Some(Cow::Borrowed("crouch")),
        234 => Some(Cow::Borrowed("frenzy")),
        235 => Some(Cow::Borrowed("humanitylost")),
        236 => Some(Cow::Borrowed("feedfailed")),
        247 => Some(Cow::Borrowed("throwmiss")),
        248 => Some(Cow::Borrowed("standup")),
        249 => Some(Cow::Borrowed("turnleft")),
        250 => Some(Cow::Borrowed("turnright")),
        256 => Some(Cow::Borrowed("staked")),
        _ => None,
    }
}

pub fn motion_mode_matches(actual: &str, expected: &str) -> bool {
    actual.eq_ignore_ascii_case(expected)
        || normalized_motion_mode_key(actual) == normalized_motion_mode_key(expected)
}

fn codex_grouped_motion_mode_name(motion_set_mode: i32) -> Option<Cow<'static, str>> {
    let (base_name, base_mode, suffixes): (&'static str, i32, &[&'static str]) =
        match motion_set_mode {
            1..=16 => ("walk", 1, &CODEX_EQUIPPED_MOTION_SUFFIXES),
            17..=32 => ("run", 17, &CODEX_EQUIPPED_MOTION_SUFFIXES),
            33..=48 => ("stand", 33, &CODEX_EQUIPPED_MOTION_SUFFIXES),
            49..=64 => ("idle", 49, &CODEX_EQUIPPED_MOTION_SUFFIXES),
            169..=184 => ("dodge", 169, &CODEX_EQUIPPED_MOTION_SUFFIXES),
            195..=210 => ("limp", 195, &CODEX_EQUIPPED_MOTION_SUFFIXES),
            221..=233 => ("hurt", 221, &CODEX_HURT_MOTION_SUFFIXES),
            _ => return codex_numbered_motion_mode_name(motion_set_mode),
        };
    let suffix = suffixes.get((motion_set_mode - base_mode) as usize)?;
    Some(prefixed_motion_mode_name(base_name, suffix))
}

fn codex_numbered_motion_mode_name(motion_set_mode: i32) -> Option<Cow<'static, str>> {
    match motion_set_mode {
        140..=144 => Some(Cow::Owned(format!("special{}", motion_set_mode - 139))),
        152..=156 => Some(Cow::Owned(format!("gesture{}", motion_set_mode - 151))),
        157..=166 => Some(Cow::Owned(format!("action{}", motion_set_mode - 156))),
        185..=189 => Some(Cow::Owned(format!("special{}", motion_set_mode - 179))),
        190..=194 => Some(Cow::Owned(format!("gesture{}", motion_set_mode - 184))),
        211..=220 => Some(Cow::Owned(format!("special{}", motion_set_mode - 200))),
        237..=241 => Some(Cow::Owned(format!("throw{}", motion_set_mode - 236))),
        242..=246 => Some(Cow::Owned(format!("thrown{}", motion_set_mode - 241))),
        251..=255 => Some(Cow::Owned(format!("special{}", motion_set_mode - 230))),
        _ => None,
    }
}

fn prefixed_motion_mode_name(base_name: &'static str, suffix: &'static str) -> Cow<'static, str> {
    if suffix.is_empty() {
        Cow::Borrowed(base_name)
    } else {
        Cow::Owned(format!("{base_name}_{suffix}"))
    }
}

fn normalized_motion_mode_key(value: &str) -> String {
    value
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .map(|ch| ch.to_ascii_lowercase())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_matrices_have_the_sines_the_game_knows() {
        let near = |a: f32, b: f32| assert!((a - b).abs() < 2e-6, "{a} {b}");
        // As its saves have them, cosines a step off and all.
        assert_eq!(
            thing_matrix_from_degrees([0., 0., 180.])[..5],
            [-1., 0., 0., 0., -1.]
        );
        let tilted = thing_matrix_from_degrees([0., 30., 0.]);
        near(tilted[0], 0.865834);
        let turned = thing_matrix_from_degrees([0., 0., 135.]);
        near(turned[0], -0.707107);
        near(turned[1], 0.706836);
        for degrees in 0..720 {
            let (sin, cos) = table_sin_cos(degrees as f32 - 360.);
            assert!((sin - (degrees as f32).to_radians().sin()).abs() < 5e-4);
            assert!((cos - (degrees as f32).to_radians().cos()).abs() < 5e-4);
        }
    }

    fn rigid(angles: [f32; 3], translation: [f32; 3]) -> [f32; 12] {
        let mut m = mat34_from_euler_degrees(angles);
        m[9] = translation[0];
        m[10] = translation[1];
        m[11] = translation[2];
        m
    }

    fn assert_close(a: [f32; 12], b: [f32; 12]) {
        for (x, y) in a.iter().zip(b) {
            assert!((x - y).abs() < 1e-4, "{a:?} != {b:?}");
        }
    }

    #[test]
    fn local_transform_blend_hits_both_ends_and_stays_rigid() {
        let from = rigid([10.0, -35.0, 80.0], [1.0, 2.0, 3.0]);
        let to = rigid([-60.0, 20.0, -150.0], [5.0, -2.0, 0.0]);
        assert_close(blend_local_transform(from, to, 0.0), from);
        assert_close(blend_local_transform(from, to, 1.0), to);

        let mid = blend_local_transform(from, to, 0.5);
        assert_eq!(&mid[9..], &[3.0, 0.0, 1.5]);
        let basis = glam::Mat3::from_cols_array(&[
            mid[0], mid[1], mid[2], mid[3], mid[4], mid[5], mid[6], mid[7], mid[8],
        ]);
        assert!((basis.determinant() - 1.0).abs() < 1e-4);
    }

    #[test]
    fn crossfade_weight_eases_from_zero_to_one() {
        let crossfade = ModelPoseCrossfade {
            from_locals: Vec::new(),
            start_time_ms: 1_000,
            duration_ms: 200,
        };
        assert_eq!(crossfade.weight(900), 0.0);
        assert_eq!(crossfade.weight(1_000), 0.0);
        assert!((crossfade.weight(1_100) - 0.5).abs() < 1e-6);
        assert_eq!(crossfade.weight(1_200), 1.0);
        assert!(!crossfade.finished(1_199));
        assert!(crossfade.finished(1_200));
    }

    #[test]
    fn crossfaded_pose_starts_at_the_captured_pose() {
        let animation = ModelAnimationUpload {
            duration_ms: 30.0,
            bones: vec![crate::ModelAnimationBoneUpload {
                rest_translate: [0.0, 0.0, 0.0],
                rest_matrix_inverse: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0],
                parent_id: -1,
            }],
            ..ModelAnimationUpload::default()
        };
        let captured = rigid([0.0, 0.0, 90.0], [4.0, 0.0, 0.0]);
        let mut scratch = AnimationScratch::default();

        model_skin_matrices_blended(&animation, 0, None, Some((&[captured], 0.0)), &mut scratch)
            .unwrap();
        assert_close(scratch.poses[0], captured);

        model_skin_matrices_blended(&animation, 0, None, Some((&[captured], 1.0)), &mut scratch)
            .unwrap();
        assert_close(scratch.poses[0], rigid([0.0; 3], [0.0; 3]));
    }

    #[test]
    fn codex_motion_mode_names_follow_constants() {
        assert_eq!(codex_motion_mode_name(1).as_deref(), Some("walk"));
        assert_eq!(codex_motion_mode_name(34).as_deref(), Some("stand_onehand"));
        assert_eq!(codex_motion_mode_name(66).as_deref(), Some("swordslash"));
        assert_eq!(
            codex_motion_mode_name(95).as_deref(),
            Some("util_swordslash")
        );
        assert_eq!(codex_motion_mode_name(121).as_deref(), Some("deathquick"));
        assert_eq!(codex_motion_mode_name(157).as_deref(), Some("action1"));
        assert_eq!(codex_motion_mode_name(211).as_deref(), Some("special11"));
        assert_eq!(codex_motion_mode_name(237).as_deref(), Some("throw1"));
        assert_eq!(codex_motion_mode_name(256).as_deref(), Some("staked"));
        assert!(codex_motion_mode_name(0).is_none());
        assert!(codex_motion_mode_name(257).is_none());
    }

    #[test]
    fn a_matrix_gives_back_the_angles_it_was_made_of() {
        for angles in [[0.0, 0.0, 90.0], [10.0, -20.0, 170.0], [-5.0, 30.0, -100.0]] {
            let told = mat34_euler_degrees(mat34_from_euler_degrees(angles));
            let near = angles.iter().zip(told).all(|(a, b)| (a - b).abs() < 0.001);
            assert!(near, "{angles:?} {told:?}");
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ModelLipsyncSample {
    pub shape1: u8,
    pub shape2: u8,
    pub lerp: f32,
}

pub fn sample_model_animation_motion_tag_position(
    animation: &ModelAnimationUpload,
    tag_id: u32,
    animation_time_ms: u64,
    local_offset: [f32; 3],
    frame_position: Option<[f32; 3]>,
    frame_aux_vector: Option<[f32; 3]>,
) -> Option<[f32; 3]> {
    let tag = animation.motion_tags.iter().find(|tag| {
        tag.tag_id == Some(tag_id) || (tag_id == 26 && tag.name.eq_ignore_ascii_case("weapon"))
    })?;
    let bone_index = tag.bone_index as usize;
    let mut scratch = AnimationScratch::default();
    model_skin_matrices_for_time(animation, animation_time_ms, &mut scratch)?;
    let pose = *scratch.poses.get(bone_index)?;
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

pub fn model_skin_matrices_for_time(
    animation: &ModelAnimationUpload,
    animation_time_ms: u64,
    scratch: &mut AnimationScratch,
) -> Option<usize> {
    model_skin_matrices_for_time_with_lipsync(animation, animation_time_ms, None, scratch)
}

pub fn model_skin_matrices_for_time_with_lipsync(
    animation: &ModelAnimationUpload,
    animation_time_ms: u64,
    lipsync: Option<ModelLipsyncSample>,
    scratch: &mut AnimationScratch,
) -> Option<usize> {
    model_skin_matrices_blended(animation, animation_time_ms, lipsync, None, scratch)
}

/// A pose captured from the clip that was playing when a new clip started. The new clip fades
/// in over it so switching motions does not snap the skeleton.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelPoseCrossfade {
    /// Bone-local transforms (rotation plus translation) of the outgoing pose.
    pub from_locals: Vec<[f32; 12]>,
    /// Animation clock value when the fade started.
    pub start_time_ms: u64,
    pub duration_ms: u64,
}

/// How long a newly started motion takes to fully replace the previous pose.
pub const MODEL_MOTION_CROSSFADE_MS: u64 = 200;

impl ModelPoseCrossfade {
    /// Weight of the incoming clip at `animation_time_ms`, eased in and out.
    pub fn weight(&self, animation_time_ms: u64) -> f32 {
        if self.duration_ms == 0 {
            return 1.0;
        }
        let elapsed = animation_time_ms.saturating_sub(self.start_time_ms) as f32;
        let t = (elapsed / self.duration_ms as f32).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }

    pub fn finished(&self, animation_time_ms: u64) -> bool {
        animation_time_ms >= self.start_time_ms.saturating_add(self.duration_ms)
    }
}

/// Evaluates `animation` at `animation_time_ms` and, when `crossfade` is given with a weight
/// below one, blends each bone from the captured pose towards the clip's pose.
pub fn model_skin_matrices_blended(
    animation: &ModelAnimationUpload,
    animation_time_ms: u64,
    lipsync: Option<ModelLipsyncSample>,
    crossfade: Option<(&[[f32; 12]], f32)>,
    scratch: &mut AnimationScratch,
) -> Option<usize> {
    let bone_count = animation.bones.len();
    if bone_count == 0 {
        return None;
    }
    let frame = if animation.duration_ms.is_finite() && animation.duration_ms > 0.0 {
        (animation_time_ms as f32 * NAD_ANIMATION_FRAMES_PER_SECOND / 1000.0)
            .rem_euclid(animation.duration_ms)
    } else {
        0.0
    };

    scratch.rotations.clear();
    scratch.translations.clear();
    scratch.poses.clear();
    scratch.skin_matrices.clear();
    scratch.locals.clear();
    scratch.rotations.resize(bone_count, [0.0; 3]);
    scratch.translations.resize(bone_count, [0.0; 3]);
    scratch.poses.resize(bone_count, [0.0; 12]);
    scratch.skin_matrices.resize(bone_count, [0.0; 12]);
    scratch.locals.resize(bone_count, [0.0; 12]);
    let crossfade = crossfade
        .filter(|(from_locals, weight)| from_locals.len() == bone_count && *weight < 1.0)
        .map(|(from_locals, weight)| (from_locals, weight.max(0.0)));

    for track in &animation.tracks {
        let bone_index = track.bone_index as usize;
        if bone_index >= bone_count {
            continue;
        }
        let value = sample_model_animation_track(track, frame);
        match track.track_type {
            0 => add_assign_vec3(&mut scratch.rotations[bone_index], value),
            1 => add_assign_vec3(&mut scratch.translations[bone_index], value),
            _ => {}
        }
    }

    if let Some(sample) = lipsync {
        let lerp = sample.lerp.clamp(0.0, 1.0);
        apply_model_mouth_shape(animation, sample.shape1, 1.0 - lerp, &mut scratch.rotations);
        apply_model_mouth_shape(animation, sample.shape2, lerp, &mut scratch.rotations);
    }

    for index in 0..bone_count {
        let bone = animation.bones[index];
        if !scratch.rotations[index]
            .iter()
            .all(|value| value.is_finite())
            || !scratch.translations[index]
                .iter()
                .all(|value| value.is_finite())
            || !bone.rest_translate.iter().all(|value| value.is_finite())
            || !bone
                .rest_matrix_inverse
                .iter()
                .all(|value| value.is_finite())
        {
            return None;
        }

        let mut local = mat34_from_euler_degrees(scratch.rotations[index]);
        local[9] = bone.rest_translate[0] + scratch.translations[index][0];
        local[10] = bone.rest_translate[1] + scratch.translations[index][1];
        local[11] = bone.rest_translate[2] + scratch.translations[index][2];
        if let Some((from_locals, weight)) = crossfade {
            local = blend_local_transform(from_locals[index], local, weight);
        }
        scratch.locals[index] = local;

        let pose = if bone.parent_id >= 0 {
            let parent = bone.parent_id as usize;
            if parent >= index {
                return None;
            }
            mat34_multiply(scratch.poses[parent], local)
        } else {
            local
        };
        scratch.poses[index] = pose;
        scratch.skin_matrices[index] = mat34_multiply(pose, bone.rest_matrix_inverse);
    }
    Some(bone_count)
}

pub fn apply_model_mouth_shape(
    animation: &ModelAnimationUpload,
    shape_index: u8,
    weight: f32,
    rotations: &mut [[f32; 3]],
) {
    if weight == 0.0 || shape_index > 8 {
        return;
    }
    let shape = (b'a' + shape_index) as char;
    let Some(mouth) = animation
        .mouth_shapes
        .iter()
        .find(|mouth| mouth.shape.eq_ignore_ascii_case(&shape))
    else {
        return;
    };
    let Some(rotation) = rotations.get_mut(mouth.bone_index as usize) else {
        return;
    };
    let translation = if mouth.has_translation {
        mouth.translation
    } else {
        [0.0; 3]
    };
    for axis in 0..3 {
        rotation[axis] += (mouth.rotation[axis] + translation[axis]) * weight;
    }
}

pub fn sample_model_animation_track(
    track: &crate::ModelAnimationTrackUpload,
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

/// How many steps of a quarter turn the game knows the sines of.
const SINE_STEPS: usize = 4096;

/// The sine and cosine of an angle as the game takes them: between the two nearest of the
/// sines it knows to six digits, with cosines one step off.
fn table_sin_cos(degrees: f32) -> (f32, f32) {
    static SINES: std::sync::LazyLock<Vec<f32>> = std::sync::LazyLock::new(|| {
        let step = std::f64::consts::FRAC_PI_2 / SINE_STEPS as f64;
        (0..SINE_STEPS)
            .map(|n| ((n as f64 * step).sin() * 1e6).round() as f32 / 1e6)
            .collect()
    });
    let turned = degrees.rem_euclid(360.) * (SINE_STEPS as f32 / 90.);
    let step = (turned as usize).min(SINE_STEPS * 4 - 1);
    let (quarter, step, between) = (step / SINE_STEPS, step % SINE_STEPS, turned - step as f32);
    let last = SINE_STEPS - 1;
    let (up, down) = if step == last {
        (1., 0.)
    } else {
        let at = |from: usize, to: usize| SINES[from] + (SINES[to] - SINES[from]) * between;
        (at(step, step + 1), at(last - step, last - step - 1))
    };
    match quarter {
        0 => (up, down),
        1 => (down, -up),
        2 => (-up, -down),
        _ => (-down, up),
    }
}

/// The matrix of a thing turned by `angles`, to the last digit as the game has it.
pub fn thing_matrix_from_degrees(angles: [f32; 3]) -> [f32; 12] {
    mat34_from_sin_cos(angles.map(table_sin_cos))
}

pub fn mat34_from_euler_degrees(angles: [f32; 3]) -> [f32; 12] {
    mat34_from_sin_cos(angles.map(|angle| angle.to_radians().sin_cos()))
}

fn mat34_from_sin_cos([(sx, cx), (sy, cy), (sz, cz)]: [(f32, f32); 3]) -> [f32; 12] {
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

/// The angles, in degrees, that turn a thing the way `matrix` does.
pub fn mat34_euler_degrees(matrix: [f32; 12]) -> [f32; 3] {
    [
        matrix[5].atan2(matrix[8]),
        (-matrix[2]).atan2(matrix[0].hypot(matrix[1])),
        matrix[1].atan2(matrix[0]),
    ]
    .map(f32::to_degrees)
}

pub fn mat34_multiply(lhs: [f32; 12], rhs: [f32; 12]) -> [f32; 12] {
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

pub fn mat34_transform_point(matrix: [f32; 12], point: [f32; 3]) -> [f32; 3] {
    [
        matrix[0] * point[0] + matrix[3] * point[1] + matrix[6] * point[2] + matrix[9],
        matrix[1] * point[0] + matrix[4] * point[1] + matrix[7] * point[2] + matrix[10],
        matrix[2] * point[0] + matrix[5] * point[1] + matrix[8] * point[2] + matrix[11],
    ]
}

pub fn mat34_transform_vector(matrix: [f32; 12], vector: [f32; 3]) -> [f32; 3] {
    [
        matrix[0] * vector[0] + matrix[3] * vector[1] + matrix[6] * vector[2],
        matrix[1] * vector[0] + matrix[4] * vector[1] + matrix[7] * vector[2],
        matrix[2] * vector[0] + matrix[5] * vector[1] + matrix[8] * vector[2],
    ]
}

pub fn model_pose_world_matrix(
    pose: [f32; 12],
    scale: [f32; 3],
    frame_position: Option<[f32; 3]>,
    frame_aux_vector: Option<[f32; 3]>,
) -> [f32; 12] {
    let transform_point = |point: [f32; 3]| {
        transform_model_position(
            multiply_model_vec3(mat34_transform_point(pose, point), scale),
            frame_position,
            frame_aux_vector,
        )
    };
    let origin = transform_point([0.0, 0.0, 0.0]);
    let x = transform_point([1.0, 0.0, 0.0]);
    let y = transform_point([0.0, 1.0, 0.0]);
    let z = transform_point([0.0, 0.0, 1.0]);
    [
        x[0] - origin[0],
        x[1] - origin[1],
        x[2] - origin[2],
        y[0] - origin[0],
        y[1] - origin[1],
        y[2] - origin[2],
        z[0] - origin[0],
        z[1] - origin[1],
        z[2] - origin[2],
        origin[0],
        origin[1],
        origin[2],
    ]
}

pub fn add_assign_vec3(left: &mut [f32; 3], right: [f32; 3]) {
    for index in 0..3 {
        left[index] += right[index];
    }
}

pub fn add_vec3(left: [f32; 3], right: [f32; 3]) -> [f32; 3] {
    [left[0] + right[0], left[1] + right[1], left[2] + right[2]]
}

#[derive(Debug, Default)]
pub struct AnimationScratch {
    pub rotations: Vec<[f32; 3]>,
    pub translations: Vec<[f32; 3]>,
    /// Bone-local transforms of the last evaluated pose, after any crossfade.
    pub locals: Vec<[f32; 12]>,
    pub poses: Vec<[f32; 12]>,
    pub skin_matrices: Vec<[f32; 12]>,
}

/// Blends two bone-local rigid transforms: spherical interpolation of the rotation and linear
/// interpolation of the translation. `weight` 0 gives `from`, 1 gives `to`.
pub fn blend_local_transform(from: [f32; 12], to: [f32; 12], weight: f32) -> [f32; 12] {
    let rotation_of = |m: &[f32; 12]| {
        let basis =
            glam::Mat3::from_cols_array(&[m[0], m[1], m[2], m[3], m[4], m[5], m[6], m[7], m[8]]);
        glam::Quat::from_mat3(&basis).normalize()
    };
    let from_rotation = rotation_of(&from);
    let to_rotation = rotation_of(&to);
    if !from_rotation.is_finite() || !to_rotation.is_finite() {
        return to;
    }
    let rotation = from_rotation.slerp(to_rotation, weight);
    let basis = glam::Mat3::from_quat(rotation).to_cols_array();
    let lerp = |a: f32, b: f32| a + (b - a) * weight;
    [
        basis[0],
        basis[1],
        basis[2],
        basis[3],
        basis[4],
        basis[5],
        basis[6],
        basis[7],
        basis[8],
        lerp(from[9], to[9]),
        lerp(from[10], to[10]),
        lerp(from[11], to[11]),
    ]
}

pub const NAD_ANIMATION_FRAMES_PER_SECOND: f32 = 30.0;

pub fn transform_model_position(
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

pub fn multiply_model_vec3(left: [f32; 3], right: [f32; 3]) -> [f32; 3] {
    [left[0] * right[0], left[1] * right[1], left[2] * right[2]]
}

pub fn rotate_model_vector(vector: [f32; 3], rotation_degrees: Option<[f32; 3]>) -> [f32; 3] {
    ModelTurn::of(rotation_degrees).apply(vector)
}

/// How a model is turned, worked out once for all of its vertices.
#[derive(Debug, Clone, Copy)]
pub struct ModelTurn(Option<[f32; 12]>);

impl ModelTurn {
    pub fn of(rotation_degrees: Option<[f32; 3]>) -> Self {
        Self(rotation_degrees.and_then(crate::thing_transform_for_orientation))
    }

    pub fn apply(&self, vector: [f32; 3]) -> [f32; 3] {
        match self.0 {
            Some(matrix) if vector.iter().all(|value| value.is_finite()) => {
                mat34_transform_vector(matrix, vector)
            }
            _ => vector,
        }
    }
}
