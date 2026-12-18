//! Things going between the frames of their scene.

use super::*;

const GATE: i32 = 9;
const KEY: (usize, u32) = (0, GATE as u32);

/// A scene with a gate that has three frames, the last turned more than half round.
fn scene() -> GameRuntime {
    let mut world = crate::RuntimeWorldState::default();
    world.seed_thing_kind(GATE, crate::RuntimeThingKind::Prop);
    let mut script_runtime = crate::codex::host::test_script_runtime(Vec::new());
    let scene_runtime =
        crate::CodexSceneRuntime::instantiate(Default::default(), &mut script_runtime);
    let mut runtime = GameRuntime::from_world_state(world);
    let places = vec![[0.0; 3], [100.0, 0.0, 0.0], [0.0, 50.0, 0.0]];
    let angles = vec![[0.0, 0.0, 10.0], [0.0, 0.0, 90.0], [0.0, 0.0, 280.0]];
    runtime.render_positions.insert(KEY, places[0]);
    runtime.render_orientations.insert(KEY, angles[0]);
    runtime.sessions.push(ScriptSession {
        scene_path: String::new(),
        thing_index_offset: 0,
        thing_guids: Default::default(),
        player_visual_guid: None,
        alternate_starts: Vec::new(),
        session: crate::CodexSceneSession {
            script_runtime,
            scene_runtime,
        },
        frame_positions: BTreeMap::from([(KEY.1, places)]),
        frame_aux_vectors: BTreeMap::from([(KEY.1, angles)]),
        interactables: Vec::new(),
        capturable_regions: Vec::new(),
        applied_world_command_count: 0,
        applied_conversation_event_count: 0,
        applied_conversation_feedback_count: 0,
        applied_buy_sell_event_count: 0,
        applied_text_event_count: 0,
        applied_console_print_event_count: 0,
        last_timer_tick: Instant::now(),
    });
    runtime
}

fn after(runtime: &GameRuntime, ms: u64) -> Instant {
    let started = runtime
        .frame_animations
        .get(&KEY)
        .map(|animation| animation.started_at)
        .or_else(|| Some(runtime.pivot_animations.get(&KEY)?.started_at));
    started.expect("the gate moves") + Duration::from_millis(ms)
}

fn near(a: [f32; 3], b: [f32; 3]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.01)
}

#[test]
fn a_thing_takes_its_way_at_its_speed_and_turns_all_its_angles() {
    let mut runtime = scene();
    runtime.move_to_frame_render_update(0, GATE, 2, 10.0);
    let now = after(&runtime, 2500);
    let (_, arrivals) = runtime.advance_frame_animations(now);
    assert!(arrivals.is_empty());
    assert!(near(runtime.render_positions[&KEY], [0.0, 25.0, 0.0]));
    assert!(near(runtime.render_orientations[&KEY], [0.0, 0.0, 145.0]));

    let now = after(&runtime, 5000);
    let (_, arrivals) = runtime.advance_frame_animations(now);
    assert_eq!(arrivals[0].frame_num, 2);
    let path = runtime.thing_path(0, GATE);
    assert!(!path.is_moving());
    assert_eq!(
        (path.current_frame, path.progress, path.rate),
        (2, 1.0, 0.2)
    );
    assert!(near(path.angles, [0.0, 0.0, 280.0]));

    // Sent where it is, it stays.
    runtime.move_to_frame_render_update(0, GATE, 2, 10.0);
    assert!(runtime.frame_animations.is_empty());
}

#[test]
fn scripts_hear_of_the_end_of_a_turn_about_a_pivot() {
    let mut runtime = scene();
    runtime.start_rotate_pivot_render_update(0, GATE, 1, -2.0);
    let path = runtime.thing_path(0, GATE);
    assert!(path.is_moving() && path.pivots());
    assert_eq!(path.pivot_from[9..], [-100.0, 0.0, 0.0]);
    let now = after(&runtime, 2000);
    let (_, arrivals) = runtime.advance_pivot_animations(now);
    assert_eq!(arrivals.len(), 1);
    assert_eq!(arrivals[0].frame_num, 1);
    assert!(near(runtime.render_positions[&KEY], [100.0, 100.0, 0.0]));
    let path = runtime.thing_path(0, GATE);
    assert!(!path.is_moving() && !path.pivots());
    assert_eq!(path.current_frame, 1);
    assert!(near(path.angles, [0.0, 0.0, -90.0]));
}

#[test]
fn a_thing_saved_on_its_way_goes_on_when_loaded() {
    for pivots in [false, true] {
        let mut runtime = scene();
        if pivots {
            runtime.start_rotate_pivot_render_update(0, GATE, 1, 4.0);
            let now = after(&runtime, 1000);
            runtime.advance_pivot_animations(now);
        } else {
            runtime.move_to_frame_render_update(0, GATE, 1, 25.0);
            let now = after(&runtime, 1000);
            runtime.advance_frame_animations(now);
        }
        let saved = runtime.thing_path(0, GATE);
        assert!(saved.is_moving());
        assert!((saved.progress - 0.25).abs() < 0.001);

        let mut loaded = scene();
        for (key, value) in &runtime.render_positions {
            loaded.render_positions.insert(*key, *value);
        }
        for (key, value) in &runtime.render_orientations {
            loaded.render_orientations.insert(*key, *value);
        }
        loaded.restore_thing_path(0, GATE, &saved);
        for runtime in [&mut runtime, &mut loaded] {
            let now = after(runtime, 4001);
            let (_, mut arrivals) = runtime.advance_pivot_animations(now);
            arrivals.extend(runtime.advance_frame_animations(now).1);
            assert_eq!(arrivals.len(), 1);
        }
        assert!(near(
            loaded.render_positions[&KEY],
            runtime.render_positions[&KEY]
        ));
        assert!(near(
            loaded.render_orientations[&KEY],
            runtime.render_orientations[&KEY]
        ));
        assert_eq!(loaded.thing_path(0, GATE).current_frame, 1);
    }
}
