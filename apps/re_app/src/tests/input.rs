//! Tests: picking and input routing.

use super::*;

#[test]
pub(crate) fn walk_target_pulse_matches_one_second_curve() {
    assert_eq!(game_walk_target_pulse(-0.1), None);
    let (size, intensity) = game_walk_target_pulse(0.0).unwrap();
    assert!((size - 32.0).abs() < 0.0001);
    assert!((intensity - 1.0).abs() < 0.0001);
    let (size, intensity) = game_walk_target_pulse(0.5).unwrap();
    assert!((size - 16.1).abs() < 0.0001);
    assert!((intensity - 0.5).abs() < 0.0001);
    assert_eq!(game_walk_target_pulse(1.0), None);
    assert_eq!(game_walk_target_pulse(1.1), None);
}

#[test]
pub(crate) fn walk_target_world_corners_follow_floor_normal() {
    let corners = walk_target_world_corners([10.0, 20.0, 30.0], [0.0, 0.0, 1.0], 2.0);
    assert_eq!(corners[0], [8.0, 22.0, 30.0]);
    assert_eq!(corners[1], [12.0, 22.0, 30.0]);
    assert_eq!(corners[2], [12.0, 18.0, 30.0]);
    assert_eq!(corners[3], [8.0, 18.0, 30.0]);

    let slope_normal = glam::Vec3::new(0.0, 1.0, 1.0).normalize();
    let slope_corners = walk_target_world_corners([0.0; 3], slope_normal.to_array(), 4.0);
    for corner in slope_corners {
        assert!(glam::Vec3::from_array(corner).dot(slope_normal).abs() < 0.0001);
    }
}

#[test]
pub(crate) fn walk_target_runtime_starts_replaces_and_expires_pulse() {
    let now = Instant::now();
    let mut runtime = WindowSceneParticleRuntime::empty();
    runtime.begin_walk_target_pulse(
        re_game::WorldRayHit {
            position: [1.0, 2.0, 3.0],
            normal: [0.0, 0.0, 1.0],
            triangle_index: 4,
            distance: 10.0,
        },
        now,
    );

    let initial = runtime.walk_target_billboards(now, 11);
    assert_eq!(initial.len(), 1);
    assert_eq!(initial[0].texture_indices, vec![11]);
    assert_eq!(
        initial[0].material_blend,
        re_scene::ParticleMaterialBlend::Alpha
    );
    assert_eq!(initial[0].center, [1.0, 2.0, 3.0]);
    assert_eq!(initial[0].color_rgba, [1.0, 1.0, 1.0, 1.0]);

    let halfway = runtime.walk_target_billboards(now + Duration::from_millis(500), 11);
    assert_eq!(halfway.len(), 1);
    assert!((halfway[0].color_rgba[0] - 0.5).abs() < 0.0001);

    assert!(
        runtime
            .walk_target_billboards(now + Duration::from_millis(1000), 11)
            .is_empty()
    );
    assert!(runtime.walk_target_pulse.is_none());
}

pub(crate) fn test_interaction_hit(distance: f32) -> InteractionHit {
    InteractionHit {
        interactable: Interactable {
            session_index: 0,
            scene_path: "test.nsd".to_owned(),
            thing_handle: 1,
            thing_index: 0,
            class_names: Vec::new(),
            callbacks: BTreeSet::new(),
            position: [distance, 0.0, 0.0],
            trigger_bounds: None,
            region_volume: None,
        },
        distance,
    }
}

#[test]
pub(crate) fn click_target_prefers_closest_candidate() {
    let target = best_click_target(
        Some(test_interaction_hit(90.0)),
        None,
        Some(test_item_target(12.0)),
        None,
        Some(test_attack_target(40.0)),
    )
    .expect("target");

    assert!(matches!(target, ClickTarget::Item(_)));
}

#[test]
pub(crate) fn click_target_tie_keeps_legacy_priority() {
    let target = best_click_target(
        Some(test_interaction_hit(24.0)),
        None,
        Some(test_item_target(24.0)),
        None,
        Some(test_attack_target(24.0)),
    )
    .expect("target");

    assert!(matches!(target, ClickTarget::Interactable(_)));
}

#[test]
pub(crate) fn click_target_accepts_teleporter_candidate() {
    let target = best_click_target(
        Some(test_interaction_hit(90.0)),
        Some(test_teleporter_target(18.0)),
        Some(test_item_target(24.0)),
        None,
        None,
    )
    .expect("target");
    assert!(matches!(target, ClickTarget::Teleporter(_)));
}

#[test]
pub(crate) fn screen_pick_distance_uses_actor_body_sample() {
    let view_projection = glam::Mat4::from_cols(
        glam::Vec4::new(1.0 / 28.0, 0.0, 0.0, 0.0),
        glam::Vec4::ZERO,
        glam::Vec4::new(0.0, 1.0 / 88.0, 0.0, 0.0),
        glam::Vec4::new(0.0, 0.0, 0.0, 1.0),
    );
    let (distance, sample) = screen_pick_distance_for_offsets(
        view_projection,
        [800.0, 0.0],
        800,
        600,
        [0.0, 0.0, 0.0],
        &SCREEN_ACTOR_PICK_OFFSETS,
    )
    .expect("distance");

    assert!(distance < 0.01);
    assert_eq!(sample, [28.0, 0.0, 88.0]);
}

#[test]
pub(crate) fn screen_pick_distance_hits_projected_actor_bounds() {
    let bounds = TriggerBounds {
        min: [10.0, 0.0, 0.0],
        max: [30.0, 0.0, 100.0],
    };
    let view_projection = glam::Mat4::from_cols(
        glam::Vec4::new(1.0 / 40.0, 0.0, 0.0, 0.0),
        glam::Vec4::ZERO,
        glam::Vec4::new(0.0, 1.0 / 100.0, 0.0, 0.0),
        glam::Vec4::new(0.0, 0.0, 0.0, 1.0),
    );
    let (distance, sample) =
        screen_pick_distance_for_bounds(view_projection, [700.0, 150.0], 800, 600, bounds)
            .expect("bounds pick");

    assert!(distance < 0.01);
    assert_eq!(sample, [20.0, 0.0, 50.0]);
}

#[test]
pub(crate) fn fixed_string_uses_zero_terminated_display_key() {
    let mut value = [0u8; 32];
    value[..8].copy_from_slice(b"RPG_NAME");
    assert_eq!(game_fixed_string(&value).as_deref(), Some("RPG_NAME"));
    assert_eq!(game_fixed_string(&[0; 32]), None);
}

#[test]
pub(crate) fn quick_right_click_stays_secondary_action_below_camera_drag_threshold() {
    let start = PhysicalPosition::new(100.0, 100.0);
    assert!(!right_click_drag_threshold_exceeded(
        start,
        PhysicalPosition::new(102.0, 102.0),
    ));
    assert!(right_click_drag_threshold_exceeded(
        start,
        PhysicalPosition::new(104.0, 100.0),
    ));
}
