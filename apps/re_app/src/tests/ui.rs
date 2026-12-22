//! Tests: UI panes and overlays.

use super::*;

/// Every quest of the game can be read and has its texts and its icon.
#[test]
#[ignore = "GAME_DATA with the game's archives"]
pub(crate) fn the_games_quests_can_be_shown() {
    let mut provider = re_assets::AssetProvider::new();
    re_assets::mount_default_game_data(&mut provider, std::env::var("GAME_DATA").unwrap()).unwrap();
    let strings = load_window_nls_catalog(&provider);
    let skin = load_window_quest_skin(&provider).expect("quest pane");
    let mut count = 0;
    for entry in provider.enumerate("quests") {
        if !entry.relative_path.to_ascii_lowercase().ends_with(".nqd") {
            continue;
        }
        let path = &entry.relative_path;
        let blob = provider
            .open(path, re_assets::AssetClass::Store)
            .expect("quest file");
        let quest = re_formats::parse_nqd(&blob.bytes).unwrap_or_else(|| panic!("{path}"));
        for key in [&quest.text_key, &quest.detail_key] {
            assert!(strings.contains_key(key), "{path}: {key}");
        }
        assert!(
            skin.icons
                .iter()
                .any(|(name, _)| *name == quest.icon_template),
            "{path}: {}",
            quest.icon_template
        );
        count += 1;
    }
    assert_eq!(count, 45);
}

/// The gate to Vysehrad says it is locked only among the texts of the chronicle it is locked in.
#[test]
#[ignore = "GAME_DATA with the game's archives"]
pub(crate) fn a_chronicle_brings_its_own_texts() {
    let mut provider = re_assets::AssetProvider::new();
    re_assets::mount_default_game_data(&mut provider, std::env::var("GAME_DATA").unwrap()).unwrap();
    let mut shell = WindowShell {
        localized_strings: load_window_nls_catalog(&provider),
        provider: provider.into(),
        ..WindowShell::default()
    };
    let locked = |shell: &WindowShell| {
        shell.localized_strings["oldt_exit_desc_7"] != shell.localized_strings["oldt_exit_desc_7_l"]
    };
    for (chronicle, says) in [
        ("prague.nsc", true),
        ("prague2.nsc", false),
        ("prague", true),
    ] {
        shell.read_chronicle_strings(chronicle);
        assert_eq!(locked(&shell), says, "{chronicle}");
    }
}

#[test]
pub(crate) fn quest_flash_phase_matches_half_second_toggle_and_duration() {
    assert!(quest_flash_phase_visible(0));
    assert!(quest_flash_phase_visible(499));
    assert!(!quest_flash_phase_visible(500));
    assert!(!quest_flash_phase_visible(999));
    assert!(quest_flash_phase_visible(1_000));
    assert!(!quest_flash_phase_visible(999_999));
    assert!(!quest_flash_phase_visible(1_000_000));
}

#[test]
pub(crate) fn sequence_advance_opens_advancement_modal_without_immediate_transition() {
    let mut world = re_game::RuntimeWorldState::default();
    world.seed_thing_kind(7, re_game::RuntimeThingKind::Player);
    world.seed_actor_base_stat_bits(7, 0, 40.0f32.to_bits());
    let mut runtime = GameRuntime::from_world_state(world);
    runtime.thing_game_types.insert(7, THING_TYPE_PLAYER);
    let mut shell = WindowShell {
        script_runtime: Some(runtime),
        ..WindowShell::default()
    };

    shell.apply_script_sequence_events(&[ScriptSequenceEvent::Advance { player_guid: 7 }]);

    let advancement = shell.advancement.as_ref().expect("advancement state");
    assert_eq!(advancement.player_guid, 7);
    assert_eq!(
        advancement.original_base_stat_bits.get(&0),
        Some(&40.0f32.to_bits())
    );
    assert!(shell.current_request.is_none());
}

#[test]
pub(crate) fn status_party_command_modifiers_match_ctrl_shift_policy() {
    let mut pressed = re_input::KeyboardState::default();
    assert!(!status_party_current_only_modifier(&pressed));
    assert!(status_party_regroup_active(&pressed));

    pressed.press(KeyCode::ControlLeft);
    assert!(status_party_current_only_modifier(&pressed));
    assert!(status_party_regroup_active(&pressed));

    pressed.clear();
    pressed.press(KeyCode::ControlRight);
    assert!(status_party_current_only_modifier(&pressed));
    assert!(status_party_regroup_active(&pressed));

    pressed.clear();
    pressed.press(KeyCode::ShiftLeft);
    assert!(status_party_current_only_modifier(&pressed));
    assert!(!status_party_regroup_active(&pressed));

    pressed.clear();
    pressed.press(KeyCode::ShiftRight);
    assert!(status_party_current_only_modifier(&pressed));
    assert!(!status_party_regroup_active(&pressed));
}

#[test]
pub(crate) fn initial_ai_mode_matches_behavior_class_mapping() {
    assert_eq!(AI_MODE_RAW_ASLEEP, 5);
    assert_eq!(AI_MODE_RAW_NEUTRAL, 6);
    assert_eq!(AI_MODE_RAW_FRENZIED, 9);
    assert_eq!(AI_MODE_RAW_MESMERIZED, 10);
    assert_eq!(AI_MODE_RAW_DAZED, 11);
    assert_eq!(AI_MODE_RAW_AFRAID, 12);
    assert_eq!(AI_MODE_RAW_POSSESSING, 13);
    assert_eq!(AI_MODE_RAW_MAJESTY, 14);
    assert_eq!(AI_MODE_RAW_DONOTHING, 15);
    assert_eq!(AI_MODE_RAW_STATIC, 15);
    assert_eq!(AI_MODE_RAW_STATIC, AI_MODE_RAW_DONOTHING);
    assert_eq!(initial_ai_mode(Some(7), 0), AI_MODE_RAW_PARTY);
    assert_eq!(initial_ai_mode(Some(0), 0), AI_MODE_RAW_ENEMYSEARCH);
    assert_eq!(initial_ai_mode(Some(0), 1), AI_MODE_RAW_PEDWANDER);
    assert_eq!(initial_ai_mode(Some(0), 3), AI_MODE_RAW_PEDFLY);
    assert_eq!(initial_ai_mode(Some(0), 4), AI_MODE_RAW_STATIC);
}

#[test]
pub(crate) fn model_rollover_intensity_matches_three_per_second_ramp() {
    assert!((model_rollover_intensity(0.0, true, 0.1) - 0.3).abs() < 0.0001);
    assert_eq!(model_rollover_intensity(0.9, true, 0.1), 1.0);
    assert!((model_rollover_intensity(1.0, false, 0.1) - 0.7).abs() < 0.0001);
    assert_eq!(model_rollover_intensity(0.1, false, 0.1), 0.0);
}

#[test]
pub(crate) fn actor_rollover_color_matches_health_gradient() {
    assert_eq!(actor_rollover_argb(0.0, 100.0), 0xffff_0000);
    assert_eq!(actor_rollover_argb(50.0, 100.0), 0xffff_7e7e);
    assert_eq!(actor_rollover_argb(100.0, 100.0), 0xffff_fcfc);
}

#[test]
pub(crate) fn weapon_rollover_speed_matches_recovery_conversion() {
    assert_eq!(weapon_rollover_speed(500), 200);
    assert_eq!(weapon_rollover_speed(1000), 100);
    assert_eq!(weapon_rollover_speed(0), 0);
}

#[test]
pub(crate) fn discipline_hotkeys_map_digits_one_through_six_to_slots_zero_through_five() {
    assert_eq!(discipline_slot_for_key(KeyCode::Digit1), Some(0));
    assert_eq!(discipline_slot_for_key(KeyCode::Digit2), Some(1));
    assert_eq!(discipline_slot_for_key(KeyCode::Digit3), Some(2));
    assert_eq!(discipline_slot_for_key(KeyCode::Digit4), Some(3));
    assert_eq!(discipline_slot_for_key(KeyCode::Digit5), Some(4));
    assert_eq!(discipline_slot_for_key(KeyCode::Digit6), Some(5));
    assert_eq!(discipline_slot_for_key(KeyCode::Digit7), None);
}

#[test]
pub(crate) fn quick_use_hotkeys_map_f1_through_f5_to_belt_slots() {
    assert_eq!(quick_use_slot_for_key(KeyCode::F1), Some(0));
    assert_eq!(quick_use_slot_for_key(KeyCode::F2), Some(1));
    assert_eq!(quick_use_slot_for_key(KeyCode::F3), Some(2));
    assert_eq!(quick_use_slot_for_key(KeyCode::F4), Some(3));
    assert_eq!(quick_use_slot_for_key(KeyCode::F5), Some(4));
    assert_eq!(quick_use_slot_for_key(KeyCode::F6), None);
}

#[test]
pub(crate) fn keytag_animation_events_map_thirteen_through_fifteen_to_zero_through_two() {
    assert_eq!(keytag_value_for_animation_event(12), None);
    assert_eq!(keytag_value_for_animation_event(13), Some(0));
    assert_eq!(keytag_value_for_animation_event(14), Some(1));
    assert_eq!(keytag_value_for_animation_event(15), Some(2));
    assert_eq!(keytag_value_for_animation_event(16), None);
}

#[test]
pub(crate) fn clip_tags_sound_a_fall_a_wing_beat_and_a_drawn_sword() {
    assert_eq!(foley_mode_for_animation_event(7), Some("death_bodyfall"));
    assert_eq!(foley_mode_for_animation_event(9), Some("flap"));
    assert_eq!(foley_mode_for_animation_event(11), Some("anim_idle"));
    assert_eq!(foley_mode_for_animation_event(12), Some("anim_idle2"));
    for other in [0, 4, 6, 8, 10, 13] {
        assert_eq!(foley_mode_for_animation_event(other), None);
    }
}

#[test]
pub(crate) fn current_player_runtime_guid_maps_to_synthetic_render_guid() {
    let runtime_player_guid = 77;
    let mut plan = re_scene::RenderScenePlan::default();
    plan.drawables.push(re_scene::RenderSceneDrawable {
        thing_index: WINDOW_PLAYER_VISUAL_THING_INDEX,
        thing_guid: PLAYER_VISUAL_THING_GUID,
        template_name: Some("player".to_owned()),
        thing_type: Some(THING_TYPE_PLAYER),
        thing_flags: None,
        model_name: "christof.nod".to_owned(),
        frame_position: Some([0.0; 3]),
        frame_aux_vector: None,
        model_bounds: None,
        model_collision_planes: Vec::new(),
        has_surface_values: false,
        has_prelit_colors: false,
        render_flags: None,
        model_lighting: re_scene::RenderModelLighting::default(),
        animation: None,
        motion_set: None,
        runtime: re_scene::RenderModelInstanceRuntime {
            model_name: "christof.nod".to_owned(),
            model_flags: 0,
            allocation_size: 0,
            duplicates_lod_face_indices: false,
            has_saved_surface_table: false,
            surface_color_count_matches_group_vertices: false,
            expected_surface_color_count: 0,
            saved_surface_color_count: 0,
            surface_color_span_range_errors: 0,
            saved_surface_colors: Vec::new(),
            surfaces: Vec::new(),
        },
        geometry: re_scene::RenderModelGeometry::default(),
        render_plan: re_scene::RenderModelRenderPlan::default(),
    });

    assert_eq!(
        resolve_render_actor_thing_guid(
            runtime_player_guid,
            Some(runtime_player_guid),
            Some(PLAYER_VISUAL_THING_GUID),
            Some(&plan),
        ),
        Some(PLAYER_VISUAL_THING_GUID)
    );
    assert_eq!(
        resolve_render_actor_thing_guid(
            runtime_player_guid,
            Some(runtime_player_guid),
            None,
            Some(&plan),
        ),
        Some(PLAYER_VISUAL_THING_GUID)
    );
    assert_eq!(
        resolve_render_actor_thing_guid(88, Some(runtime_player_guid), None, Some(&plan)),
        Some(88)
    );
}

#[test]
pub(crate) fn world_goes_undrawn_only_with_panes_on_both_sides() {
    let mut shell = WindowShell::default();
    assert!(!shell.world_view_hidden());
    shell.inventory_open = true;
    assert!(!shell.world_view_hidden());
    shell.vault_open = true;
    assert!(shell.world_view_hidden());
    shell.vault_open = false;
    shell.character_open = true;
    assert!(shell.world_view_hidden());
    shell.inventory_open = false;
    assert!(!shell.world_view_hidden());
    shell.discipline_open = true;
    assert!(shell.world_view_hidden());
}

#[test]
fn ui_icons_load_with_their_tga_extension() {
    assert_eq!(
        ui_icon_path("swordBroadIcon"),
        r"ui\Icons\swordBroadIcon.tga"
    );
    assert_eq!(ui_icon_path("questIcon.tga"), r"ui\Icons\questIcon.tga");
}

#[test]
pub(crate) fn marks_in_a_line_are_filled_in() {
    let strings = BTreeMap::from([("majesty".to_owned(), "Величие".to_owned())]);
    let filled = |line, parts| filled_in(&strings, line, parts);
    assert_eq!(
        filled("%C uses %d.", "%CKazi, the Mad%dMajesty"),
        "Kazi, the Mad uses Величие."
    );
    assert_eq!(filled("%d %x%d!", "%dMAJESTY"), "Величие Величие!");
    assert_eq!(filled("No marks", ""), "No marks");
}
