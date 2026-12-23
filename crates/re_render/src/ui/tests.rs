use super::*;

#[test]
fn inactive_overlay_builds_no_vertices() {
    let frame = ConsoleOverlayFrame {
        performance: Default::default(),
        skin: None,
        active: false,
        input: "help".to_owned(),
        output: vec![ConsoleOverlayLine {
            kind: ConsoleOverlayLineKind::Normal,
            text: "line".to_owned(),
        }],
        finger_console: Vec::new(),
        touch: TouchOverlayFrame::default(),
        rollover: None,
        rollover_large: None,
        rollover_faded: 0.0,
        rollover_large_faded: 0.0,
        rollover_shift: None,
        pane_zoom: 1.0,
        advancement: None,
        character: None,
        discipline: None,
        read_text: None,
        buy_sell: None,
        conversation: None,
        quest: None,
        inventory: None,
        held_inventory_item: None,
        map: None,
        status_bar: None,
        frontend_menu: None,
        scene_title: None,
        game_over: None,
        escape_menu: None,
        panels: Vec::new(),
        ui_scale: None,
    };

    assert!(build_console_overlay_vertices(1280, 720, &frame).is_empty());
}

#[test]
fn active_overlay_builds_background_and_prompt_vertices() {
    let frame = ConsoleOverlayFrame {
        performance: Default::default(),
        skin: None,
        active: true,
        input: "map p1_cast".to_owned(),
        output: vec![ConsoleOverlayLine {
            kind: ConsoleOverlayLineKind::Debug,
            text: "loaded".to_owned(),
        }],
        finger_console: Vec::new(),
        touch: TouchOverlayFrame::default(),
        rollover: None,
        rollover_large: None,
        rollover_faded: 0.0,
        rollover_large_faded: 0.0,
        rollover_shift: None,
        pane_zoom: 1.0,
        advancement: None,
        character: None,
        discipline: None,
        read_text: None,
        buy_sell: None,
        conversation: None,
        quest: None,
        inventory: None,
        held_inventory_item: None,
        map: None,
        status_bar: None,
        frontend_menu: None,
        scene_title: None,
        game_over: None,
        escape_menu: None,
        panels: Vec::new(),
        ui_scale: None,
    };

    let vertices = build_console_overlay_vertices(1280, 720, &frame);

    assert!(vertices.len() > 12);
    assert_eq!(vertices.len() % 6, 0);
}

#[test]
fn frontend_menu_uses_authored_button_rects_and_states() {
    let renderer = pollster::block_on(crate::HeadlessRenderer::new(
        crate::OffscreenRenderConfig::default(),
    ))
    .expect("headless renderer");
    let mut overlay = UiOverlayPipeline::new(renderer.device(), wgpu::TextureFormat::Rgba8Unorm);
    let layout = |y| UiLayout {
        buttons: vec![UiLayoutButton {
            name: "play".into(),
            rect: [228.0, y, 182.0, 38.0],
            bitmap: Some("normal".into()),
            greyed: None,
            rollover: Some("over".into()),
            depressed: Some("down".into()),
        }],
        ..Default::default()
    };
    let assets = FrontendMenuSkinAssets {
        pages: [
            (FrontendMenuPage::Main, layout(323.0)),
            (FrontendMenuPage::SinglePlayer, layout(341.0)),
        ]
        .into(),
        materials: ["normal", "over", "down"]
            .into_iter()
            .map(|name| {
                (
                    name.into(),
                    RolloverTextureAsset {
                        width: 1,
                        height: 1,
                        rgba_pixels: vec![255; 4],
                    },
                )
            })
            .collect(),
    };
    overlay.set_frontend_menu_skin(renderer.device(), renderer.queue(), Some(&assets));
    let skin = overlay.frontend_menu_skin.as_ref().unwrap();
    for (page, y, pressed_button, material) in [
        (FrontendMenuPage::Main, 119.0, None, "over"),
        (FrontendMenuPage::SinglePlayer, 101.0, Some(0), "down"),
    ] {
        assert_eq!(
            skin.layout(page).button_screen_rect(640, 480, 0),
            Some([228.0, y, 182.0, 38.0])
        );
        let mut bindings = Vec::new();
        let vertices = build_frontend_menu_vertices(
            640,
            480,
            &FrontendMenuOverlayFrame {
                controls: vec![],
                page,
                hovered_button: Some(0),
                pressed_button,
            },
            skin,
            &mut bindings,
        );
        assert_eq!(vertices.len(), 6);
        assert_eq!(bindings, [skin.materials[material].bind_group.clone()]);
    }
}

#[test]
fn rollover_overlay_uses_desc_small_canvas_position() {
    let frame = ConsoleOverlayFrame {
        rollover: Some(RolloverOverlayFrame {
            text: "A".to_owned(),
            color: [1.0, 0.5, 0.5, 1.0],
        }),
        ..ConsoleOverlayFrame::default()
    };

    let vertices = build_console_overlay_vertices(640, 480, &frame);
    assert!(!vertices.is_empty());
    let min_x = vertices
        .iter()
        .map(|vertex| (vertex.position[0] + 1.0) * 320.0)
        .fold(f32::INFINITY, f32::min);
    let min_y = vertices
        .iter()
        .map(|vertex| (1.0 - vertex.position[1]) * 240.0)
        .fold(f32::INFINITY, f32::min);
    assert!(min_x >= 160.0);
    assert!(min_y >= 93.0);
}

#[test]
fn rollover_text_and_box_fade_together() {
    let frame = ConsoleOverlayFrame {
        rollover: Some(RolloverOverlayFrame {
            text: "A".to_owned(),
            color: [1.0, 0.5, 0.5, 0.8],
        }),
        rollover_faded: 0.25,
        ..ConsoleOverlayFrame::default()
    };
    let vertices = build_console_overlay_vertices(640, 480, &frame);
    assert!(!vertices.is_empty());
    assert!(
        vertices
            .iter()
            .all(|vertex| (vertex.color[3] - 0.6).abs() < 1e-5)
    );
    let background = build_rollover_background_vertices(640, 480, 0.75);
    assert!(background.iter().all(|vertex| vertex.alpha == 0.75));
}

#[test]
fn rollover_background_uses_authored_desc_small_texture_crops() {
    let vertices = build_rollover_background_vertices(640, 480, 1.0);
    assert_eq!(vertices.len(), 12);
    assert_eq!(vertices[0].uv, [0.0, 0.0]);
    assert_eq!(vertices[2].uv, [1.0, 42.0 / 64.0]);
    assert_eq!(vertices[6].uv, [0.0, 0.0]);
    assert_eq!(vertices[8].uv, [57.0 / 64.0, 42.0 / 64.0]);
}

#[test]
fn rollover_large_background_uses_authored_desc_large_sp_crop() {
    let vertices = build_rollover_large_background_vertices(640, 480, 1.0);
    assert_eq!(vertices.len(), 12);
    assert_eq!(vertices[0].uv, [0.0, 0.0]);
    assert_eq!(vertices[2].uv, [1.0, 88.0 / 128.0]);
    assert_eq!(vertices[6].uv, [0.0, 0.0]);
    assert_eq!(vertices[8].uv, [1.0, 88.0 / 128.0]);
}

#[test]
fn a_long_description_takes_several_lines_in_the_middle_of_its_box() {
    let font = RolloverBitmapFont {
        nominal_height: 10,
        bitmap_width: 1,
        bitmap_height: 1,
        glyphs: [RolloverBitmapGlyph {
            advance: 20,
            ..RolloverBitmapGlyph::default()
        }; 256],
        bitmap: vec![128],
    };
    let lines = |entries: &[&str]| {
        let entries = entries.iter().map(|&entry| entry.to_owned());
        rollover_large_lines(&entries.collect::<Vec<_>>(), &font)
    };
    let line = |text: &str, top| (text.to_owned(), top);
    assert_eq!(lines(&["Leave Prague"]), [line("Leave Prague", 39)]);
    assert_eq!(
        lines(&["Leave Prague by the gate", "", "Kill"]),
        [
            line("Leave Prague by", 27),
            line("the gate", 37),
            line("Kill", 51)
        ]
    );
}

#[test]
fn rollover_font_uses_coverage_as_glyph_opacity() {
    let mut glyphs = [RolloverBitmapGlyph::default(); 256];
    glyphs[b'A' as usize] = RolloverBitmapGlyph {
        advance: 1,
        bitmap_offset: 0,
        bearing_x: 0,
        bearing_y: 0,
        width: 1,
        height: 1,
    };
    let font = UiFont::new(RolloverBitmapFont {
        nominal_height: 1,
        bitmap_width: 1,
        bitmap_height: 1,
        glyphs,
        bitmap: vec![128],
    });
    let frame = RolloverOverlayFrame {
        text: "A".to_owned(),
        color: [1.0, 0.5, 0.25, 1.0],
    };
    let mut vertices = Vec::new();
    push_rollover_text(
        &mut vertices,
        640.0,
        480.0,
        160.0,
        93.0,
        313.0,
        42.0,
        &frame,
        &font,
        1.0,
        1.0,
    );
    // The glyph is one quad tinted with the text colour; its coverage comes from the atlas.
    assert_eq!(vertices.len(), 6);
    assert_eq!(vertices[0].color, [1.0, 0.5, 0.25, 1.0]);
    let mut font = font;
    let atlas = build_glyph_atlas(&mut [&mut font]);
    let [u0, v0, _, _] = font.glyph_uv[b'A' as usize];
    let x = (u0 * atlas.width as f32).round() as u32 + GLYPH_PAD;
    let y = (v0 * atlas.height as f32).round() as u32 + GLYPH_PAD;
    assert_eq!(atlas.texels[(y * atlas.width + x) as usize], 128);
    // The cell's border stays clear so filtering fades the glyph's edge.
    assert_eq!(atlas.texels[((y - 1) * atlas.width + x) as usize], 0);
}

#[test]
fn glyph_atlas_keeps_each_glyph_upright_and_apart() {
    let mut glyphs = [RolloverBitmapGlyph::default(); 256];
    // Two glyphs side by side in the font bitmap, stored bottom row first.
    for (code, offset) in [(b'a', 0), (b'b', 2)] {
        glyphs[code as usize] = RolloverBitmapGlyph {
            advance: 2,
            bitmap_offset: offset,
            bearing_x: 0,
            bearing_y: 0,
            width: 2,
            height: 2,
        };
    }
    let mut font = UiFont::new(RolloverBitmapFont {
        nominal_height: 2,
        bitmap_width: 4,
        bitmap_height: 2,
        glyphs,
        // bottom row, then top row
        bitmap: vec![1, 2, 5, 6, 3, 4, 7, 8],
    });
    let atlas = build_glyph_atlas(&mut [&mut font]);
    let texel = |code: u8, column: u32, row: u32| {
        let [u0, v0, _, _] = font.glyph_uv[code as usize];
        let x = (u0 * atlas.width as f32).round() as u32 + GLYPH_PAD + column;
        let y = (v0 * atlas.height as f32).round() as u32 + GLYPH_PAD + row;
        atlas.texels[(y * atlas.width + x) as usize]
    };
    assert_eq!([texel(b'a', 0, 0), texel(b'a', 1, 0)], [3, 4]);
    assert_eq!([texel(b'a', 0, 1), texel(b'a', 1, 1)], [1, 2]);
    assert_eq!([texel(b'b', 0, 0), texel(b'b', 1, 1)], [7, 6]);
    let a = font.glyph_uv[b'a' as usize];
    let b = font.glyph_uv[b'b' as usize];
    assert!(a[2] < b[0], "cells must not touch: {a:?} {b:?}");
    assert_eq!(font.glyph_uv[b'c' as usize], [0.0; 4]);
}

#[test]
fn rollover_text_renders_each_textbox_entry_on_its_own_line() {
    let mut glyphs = [RolloverBitmapGlyph::default(); 256];
    glyphs[b'A' as usize] = RolloverBitmapGlyph {
        advance: 1,
        bitmap_offset: 0,
        bearing_x: 0,
        bearing_y: 0,
        width: 1,
        height: 1,
    };
    let font = UiFont::new(RolloverBitmapFont {
        nominal_height: 1,
        bitmap_width: 1,
        bitmap_height: 1,
        glyphs,
        bitmap: vec![255],
    });
    let frame = RolloverOverlayFrame {
        text: "A\nA".to_owned(),
        color: [1.0; 4],
    };
    let mut vertices = Vec::new();
    push_rollover_text(
        &mut vertices,
        640.0,
        480.0,
        160.0,
        93.0,
        313.0,
        42.0,
        &frame,
        &font,
        1.0,
        1.0,
    );
    assert_eq!(vertices.len(), 12);
    let first_y = vertices[0].position[1];
    let second_y = vertices[6].position[1];
    assert_ne!(first_y, second_y);
}

#[test]
fn advancement_textbox_uses_default_font_metrics_when_available() {
    let mut glyphs = [RolloverBitmapGlyph::default(); 256];
    glyphs[b'7' as usize] = RolloverBitmapGlyph {
        advance: 3,
        bitmap_offset: 0,
        bearing_x: 0,
        bearing_y: 0,
        width: 1,
        height: 1,
    };
    let font = UiFont::new(RolloverBitmapFont {
        nominal_height: 1,
        bitmap_width: 1,
        bitmap_height: 1,
        glyphs,
        bitmap: vec![255],
    });
    let mut vertices = Vec::new();
    push_advancement_textbox(
        &mut vertices,
        640.0,
        480.0,
        [108.0, 307.0, 25.0, 15.0],
        "7",
        [1.0, 222.0 / 255.0, 0.0, 1.0],
        Some(&font),
        1.0,
    );

    assert_eq!(vertices.len(), 6);
    assert_eq!(vertices[0].color, [1.0, 222.0 / 255.0, 0.0, 1.0]);
}

#[test]
fn quest_pane_uses_authored_seven_piece_skin_and_eight_text_slots() {
    let frame = QuestOverlayFrame::default();
    let (skin, icons) = build_quest_skin_vertices(640, 480, &frame);
    assert_eq!(skin.len(), 7 * 6);
    assert!(icons.is_empty());
    assert_eq!(skin[0].position, [-1.0, 1.0]);

    let frame = ConsoleOverlayFrame {
        quest: Some(QuestOverlayFrame {
            rows: (0..10)
                .map(|index| QuestOverlayRow {
                    text: format!("quest{index}"),
                    icon: None,
                })
                .collect(),
        }),
        ..ConsoleOverlayFrame::default()
    };
    let vertices = build_console_overlay_vertices(640, 480, &frame);
    assert!(!vertices.is_empty());
    let eight_rows = ConsoleOverlayFrame {
        quest: Some(QuestOverlayFrame {
            rows: (0..8)
                .map(|index| QuestOverlayRow {
                    text: format!("quest{index}"),
                    icon: None,
                })
                .collect(),
        }),
        ..ConsoleOverlayFrame::default()
    };
    assert_eq!(
        vertices,
        build_console_overlay_vertices(640, 480, &eight_rows)
    );

    let icon_frame = QuestOverlayFrame {
        rows: vec![QuestOverlayRow {
            text: "quest".to_owned(),
            icon: Some("QuestCheck.tga".to_owned()),
        }],
    };
    let (skin, icons) = build_quest_skin_vertices(640, 480, &icon_frame);
    assert_eq!(skin.len(), 8 * 6);
    assert_eq!(icons, vec!["questcheck.tga".to_owned()]);
    assert_eq!(skin[7 * 6].position, [-0.88125, 0.87916666]);
}

#[test]
fn status_bar_quest_button_matches_authored_rect_and_checked_quad() {
    assert_eq!(
        StatusBarLayout::fallback().quest_button_rect(640, 480),
        [99.0, 401.0, 26.0, 32.0]
    );
    assert_eq!(
        StatusBarLayout::fallback().inventory_button_rect(640, 480),
        [129.0, 364.0, 26.0, 32.0]
    );
    assert_eq!(
        StatusBarLayout::fallback().character_button_rect(640, 480),
        [99.0, 364.0, 26.0, 32.0]
    );
    assert_eq!(
        StatusBarLayout::fallback().discipline_button_rect(640, 480),
        [129.0, 401.0, 26.0, 32.0]
    );
    assert_eq!(
        StatusBarLayout::fallback().map_button_rect(640, 480),
        [114.0, 438.0, 26.0, 32.0]
    );

    let unchecked = build_status_bar_skin_vertices(
        640,
        480,
        &test_status_bar_layout(),
        &[],
        &StatusBarOverlayFrame::default(),
        &|_| None,
    );
    let checked = build_status_bar_skin_vertices(
        640,
        480,
        &test_status_bar_layout(),
        &[],
        &StatusBarOverlayFrame {
            quest_checked: true,
            ..StatusBarOverlayFrame::default()
        },
        &|_| None,
    );
    let flashing = build_status_bar_skin_vertices(
        640,
        480,
        &test_status_bar_layout(),
        &[],
        &StatusBarOverlayFrame {
            quest_flash_visible: true,
            ..StatusBarOverlayFrame::default()
        },
        &|_| None,
    );
    let character_checked = build_status_bar_skin_vertices(
        640,
        480,
        &test_status_bar_layout(),
        &[],
        &StatusBarOverlayFrame {
            character_checked: true,
            ..StatusBarOverlayFrame::default()
        },
        &|_| None,
    );
    let discipline_checked = build_status_bar_skin_vertices(
        640,
        480,
        &test_status_bar_layout(),
        &[],
        &StatusBarOverlayFrame {
            discipline_checked: true,
            ..StatusBarOverlayFrame::default()
        },
        &|_| None,
    );
    assert_eq!(unchecked.0.len(), 9 * 6);
    assert_eq!(checked.0.len(), 10 * 6);
    assert_eq!(flashing.0.len(), 10 * 6);
    assert_eq!(character_checked.0.len(), 10 * 6);
    assert_eq!(discipline_checked.0.len(), 10 * 6);
    // After the bar's art comes the heads' strip, always.
    let strip = &unchecked.0[7 * 6];
    let expected = re_ui::status_bar_heads_screen_rect(640, 480);
    assert!((strip.position[0] - (expected[0] / 320.0 - 1.0)).abs() < 1.0e-5);
    assert!((strip.position[1] - (1.0 - expected[1] / 240.0)).abs() < 1.0e-5);
}

#[test]
fn status_bar_party_command_controls_match_authored_rects_and_overlays() {
    assert_eq!(
        StatusBarLayout::fallback().party_mode_button_rect(640, 480, 0),
        Some([65.0, 366.0, 26.0, 32.0])
    );
    assert_eq!(
        StatusBarLayout::fallback().party_mode_button_rect(640, 480, 1),
        Some([36.0, 367.0, 26.0, 32.0])
    );
    assert_eq!(
        StatusBarLayout::fallback().party_mode_button_rect(640, 480, 2),
        Some([7.0, 366.0, 26.0, 32.0])
    );
    assert_eq!(
        StatusBarLayout::fallback().party_mode_button_rect(640, 480, 3),
        None
    );
    assert_eq!(
        StatusBarLayout::fallback().party_mode_button_at(640, 480, [66.0, 367.0]),
        Some(0)
    );
    assert_eq!(
        StatusBarLayout::fallback().party_mode_button_at(640, 480, [37.0, 368.0]),
        Some(1)
    );
    assert_eq!(
        StatusBarLayout::fallback().party_mode_button_at(640, 480, [8.0, 367.0]),
        Some(2)
    );
    assert_eq!(
        StatusBarLayout::fallback().regroup_button_rect(640, 480),
        [29.0, 413.0, 40.0, 48.0]
    );

    let (vertices, party_textures, disciplines, icons) = build_status_bar_skin_vertices(
        640,
        480,
        &test_status_bar_layout(),
        &[],
        &StatusBarOverlayFrame {
            party_mode: Some(2),
            regroup_pressed: true,
            ..StatusBarOverlayFrame::default()
        },
        &|_| None,
    );
    assert_eq!(vertices.len(), 11 * 6);
    assert!(party_textures.is_empty());
    assert!(disciplines.is_empty());
    assert!(icons.is_empty());
}

#[test]
fn status_bar_party_indicators_match_centering_and_resource_modes() {
    let frame = StatusBarOverlayFrame {
        party_rows: vec![
            StatusBarPartyOverlayRow {
                selected: true,
                party_active: true,
                health: 50,
                max_health: 100,
                resource: 75,
                max_resource: 100,
                secondary: 25,
                max_secondary: 100,
                ..StatusBarPartyOverlayRow::default()
            },
            StatusBarPartyOverlayRow {
                party_active: true,
                uses_mana_and_faith: true,
                health: 100,
                max_health: 100,
                resource: 40,
                max_resource: 80,
                secondary: 60,
                max_secondary: 100,
                ..StatusBarPartyOverlayRow::default()
            },
        ],
        ..StatusBarOverlayFrame::default()
    };
    let (vertices, party_textures, disciplines, icons) =
        build_status_bar_skin_vertices(640, 480, &test_status_bar_layout(), &[], &frame, &|_| None);

    assert!(icons.is_empty());
    assert!(disciplines.is_empty());
    assert_eq!(vertices.len(), (9 + 10) * 6);
    assert_eq!(
        party_textures,
        vec![
            "statusindicatorsselected0",
            "statusindicators_health",
            "statusindicators_blood",
            "statusindicators_frenzy",
            "statusindicators_party",
            "statusindicators1",
            "statusindicators_health",
            "statusindicators_mana",
            "statusindicators_faith",
            "statusindicators_party",
        ]
    );
    let background = &vertices[9 * 6];
    assert!((background.position[0] - (247.0 / 320.0 - 1.0)).abs() < 1.0e-6);
    let health = &vertices[9 * 6 + 6 + 2];
    assert!((health.uv[0] - 0.5).abs() < 1.0e-6);
    assert_eq!(
        StatusBarLayout::fallback().party_checkbox_rect(640, 480, 2, 0),
        Some([306.0, 469.0, 5.0, 7.0])
    );
    assert_eq!(
        StatusBarLayout::fallback().party_checkbox_rect(640, 480, 2, 1),
        Some([386.0, 469.0, 5.0, 7.0])
    );
    assert_eq!(
        StatusBarLayout::fallback().party_checkbox_slot_at(640, 480, 2, [307.0, 470.0]),
        Some(0)
    );
    assert_eq!(
        StatusBarLayout::fallback().party_checkbox_slot_at(640, 480, 2, [387.0, 470.0]),
        Some(1)
    );
    assert_eq!(
        StatusBarLayout::fallback().party_checkbox_slot_at(640, 480, 2, [391.0, 470.0]),
        None
    );
    assert_eq!(
        StatusBarLayout::fallback().party_hotspot_rect(640, 480, 2, 0),
        Some([247.0, 406.0, 64.0, 70.0])
    );
    assert_eq!(
        StatusBarLayout::fallback().party_hotspot_rect(640, 480, 2, 1),
        Some([327.0, 406.0, 64.0, 70.0])
    );
    assert_eq!(
        StatusBarLayout::fallback().party_hotspot_slot_at(640, 480, 2, [250.0, 410.0]),
        Some(0)
    );
    assert_eq!(
        StatusBarLayout::fallback().party_hotspot_slot_at(640, 480, 2, [330.0, 410.0]),
        Some(1)
    );
    assert_eq!(
        StatusBarLayout::fallback().party_hotspot_slot_at(640, 480, 2, [311.0, 410.0]),
        None
    );
}

#[test]
fn map_skin_uses_authored_geometry_hover_and_depressed_close() {
    let plan = re_scene::ChronicleMapPlan {
        nui_name: "mapTest.nui".to_owned(),
        backgrounds: vec![re_scene::ChronicleMapBackground {
            material: "mapTest01.tga".to_owned(),
            position: [0, 224],
            size: [256, 256],
        }],
        markers: vec![re_scene::ChronicleMapMarker {
            name: "mapTestLocation".to_owned(),
            position: [100, 200],
            size: [16, 16],
            style: re_scene::ChronicleMapIndicatorStyle::Current,
        }],
        locations_text_rect: Some([0, 0, 640, 16]),
        close_button_rect: Some([300, 16, 40, 34]),
        close_button_bitmap: Some("closeButton".to_owned()),
        close_button_depressed_bitmap: Some("closeButtonDep".to_owned()),
    };
    let frame = MapOverlayFrame {
        plan: plan.clone(),
        hovered: Some(re_scene::ChronicleMapHit::Marker(0)),
        close_pressed: true,
        hover_text: Some("Test Location".to_owned()),
    };

    let (vertices, textures) = build_map_skin_vertices(640, 480, &frame);
    assert_eq!(vertices.len(), 3 * 6);
    assert_eq!(textures[0], "maptest01.tga");
    assert_eq!(textures[1], "locationindicatorurhereover.tga");
    assert_eq!(textures[2], "closebuttondep");
    assert_eq!(
        map_overlay_text_rect(640, 480, &plan),
        Some([0.0, 464.0, 640.0, 16.0])
    );
    assert_eq!(
        map_overlay_hit_at(640, 480, &plan, [108.0, 272.0]),
        Some(re_scene::ChronicleMapHit::Marker(0))
    );
    assert_eq!(
        map_overlay_hit_at(640, 480, &plan, [320.0, 447.0]),
        Some(re_scene::ChronicleMapHit::CloseButton)
    );
}

#[test]
fn status_bar_quick_use_grid_matches_authored_five_slots() {
    assert_eq!(
        StatusBarLayout::fallback().quick_use_slot_rect(640, 480, 0),
        Some([496.0, 364.0, 27.0, 32.0])
    );
    assert_eq!(
        StatusBarLayout::fallback().quick_use_slot_rect(640, 480, 4),
        Some([604.0, 364.0, 27.0, 32.0])
    );
    assert_eq!(
        StatusBarLayout::fallback().quick_use_slot_rect(640, 480, 5),
        None
    );
    assert_eq!(
        StatusBarLayout::fallback().quick_use_slot_at(640, 480, [496.0, 364.0]),
        Some(0)
    );
    assert_eq!(
        StatusBarLayout::fallback().quick_use_slot_at(640, 480, [630.9, 395.9]),
        Some(4)
    );
    assert_eq!(
        StatusBarLayout::fallback().quick_use_slot_at(640, 480, [631.0, 395.9]),
        None
    );

    let (vertices, party_textures, disciplines, icons) = build_status_bar_skin_vertices(
        640,
        480,
        &test_status_bar_layout(),
        &[],
        &StatusBarOverlayFrame {
            quick_use_items: vec![InventoryOverlayItem {
                item_guid: 30,
                icon: "BloodVial.tga".to_owned(),
                slot_code: 0x200,
                grid_x: 4,
                grid_y: 0,
                grid_width: 1,
                grid_height: 1,
                hovered: false,
            }],
            ..StatusBarOverlayFrame::default()
        },
        &|_| None,
    );
    assert_eq!(vertices.len(), 10 * 6);
    assert!(party_textures.is_empty());
    assert!(disciplines.is_empty());
    assert_eq!(icons, vec!["bloodvial.tga".to_owned()]);
    let first_icon = &vertices[9 * 6];
    let expected = StatusBarLayout::fallback()
        .quick_use_slot_rect(640, 480, 4)
        .expect("belt slot");
    assert!((first_icon.position[0] - (expected[0] / 320.0 - 1.0)).abs() < 1.0e-5);
    assert!((first_icon.position[1] - (1.0 - expected[1] / 240.0)).abs() < 1.0e-5);

    // A 32x32 icon keeps one texel per unit: its cell is 27 wide, so it is cut, not squeezed.
    let (vertices, ..) = build_status_bar_skin_vertices(
        640,
        480,
        &test_status_bar_layout(),
        &[],
        &StatusBarOverlayFrame {
            quick_use_items: vec![InventoryOverlayItem {
                item_guid: 30,
                icon: "BloodVial.tga".to_owned(),
                slot_code: 0x200,
                grid_x: 4,
                grid_y: 0,
                grid_width: 1,
                grid_height: 1,
                hovered: false,
            }],
            ..StatusBarOverlayFrame::default()
        },
        &|_| Some([32.0, 32.0]),
    );
    let icon = &vertices[9 * 6..10 * 6];
    let span = |axis: usize| {
        icon.iter()
            .map(|v| v.position[axis])
            .fold(f32::MIN, f32::max)
            - icon
                .iter()
                .map(|v| v.position[axis])
                .fold(f32::MAX, f32::min)
    };
    let max_u = icon.iter().map(|v| v.uv[0]).fold(f32::MIN, f32::max);
    assert!((span(0) - 27.0 / 320.0).abs() < 1.0e-5);
    assert!((span(1) - 32.0 / 240.0).abs() < 1.0e-5);
    assert!((max_u - 27.0 / 32.0).abs() < 1.0e-5);
}

#[test]
fn status_bar_discipline_strip_matches_authored_slots_and_current_icon() {
    assert_eq!(
        StatusBarLayout::fallback().discipline_slot_rect(640, 480, 0),
        Some([547.0, 406.0, 27.0, 32.0])
    );
    assert_eq!(
        StatusBarLayout::fallback().discipline_slot_rect(640, 480, 1),
        Some([577.0, 406.0, 27.0, 32.0])
    );
    assert_eq!(
        StatusBarLayout::fallback().discipline_slot_rect(640, 480, 2),
        Some([607.0, 406.0, 27.0, 32.0])
    );
    assert_eq!(
        StatusBarLayout::fallback().discipline_slot_rect(640, 480, 3),
        Some([547.0, 441.0, 27.0, 32.0])
    );
    assert_eq!(
        StatusBarLayout::fallback().discipline_slot_rect(640, 480, 4),
        Some([577.0, 441.0, 27.0, 32.0])
    );
    assert_eq!(
        StatusBarLayout::fallback().discipline_slot_rect(640, 480, 5),
        Some([607.0, 441.0, 27.0, 32.0])
    );
    assert_eq!(
        StatusBarLayout::fallback().discipline_slot_rect(640, 480, 6),
        None
    );
    assert_eq!(
        StatusBarLayout::fallback().discipline_slot_at(640, 480, [548.0, 407.0]),
        Some(0)
    );
    assert_eq!(
        StatusBarLayout::fallback().discipline_slot_at(640, 480, [578.0, 442.0]),
        Some(4)
    );
    assert_eq!(
        StatusBarLayout::fallback().discipline_slot_at(640, 480, [633.9, 472.9]),
        Some(5)
    );
    assert_eq!(
        StatusBarLayout::fallback().discipline_slot_at(640, 480, [634.0, 473.0]),
        None
    );
    assert_eq!(
        StatusBarLayout::fallback().current_discipline_rect(640, 480),
        [495.0, 413.0, 40.0, 48.0]
    );

    let (vertices, party_textures, disciplines, icons) = build_status_bar_skin_vertices(
        640,
        480,
        &test_status_bar_layout(),
        &[],
        &StatusBarOverlayFrame {
            discipline_slots: vec![
                StatusBarDisciplineOverlaySlot {
                    slot: 4,
                    name: "Decay".to_owned(),
                    level: 2,
                    icon: "decayIcon".to_owned(),
                },
                StatusBarDisciplineOverlaySlot {
                    slot: 1,
                    name: "Fireball".to_owned(),
                    level: 3,
                    icon: "fireIcon".to_owned(),
                },
            ],
            current_discipline: Some(StatusBarDisciplineOverlaySlot {
                slot: -1,
                name: "Decay".to_owned(),
                level: 2,
                icon: "decayIcon".to_owned(),
            }),
            ..StatusBarOverlayFrame::default()
        },
        &|_| None,
    );
    assert_eq!(vertices.len(), 12 * 6);
    assert!(party_textures.is_empty());
    assert_eq!(disciplines, vec!["fireicon", "decayicon", "decayicon_l"]);
    assert!(icons.is_empty());
}

#[test]
fn character_pane_skin_uses_seven_piece_layout() {
    let vertices = build_character_pane_skin_vertices(640, 480);
    assert_eq!(vertices.len(), 7 * 6);
    assert_eq!(vertices[0].position, [-1.0, 1.0]);
    let last = &vertices[6 * 6];
    let expected = ui_screen_rect(640.0, 480.0, [131.0, 120.0, 16.0, 8.0]);
    assert!((last.position[0] - (expected[0] / 320.0 - 1.0)).abs() < 1.0e-5);
    assert!((last.position[1] - (1.0 - expected[1] / 240.0)).abs() < 1.0e-5);
}

#[test]
fn discipline_pane_skin_uses_seven_piece_layout() {
    let vertices = build_discipline_pane_skin_vertices(640, 480);
    assert_eq!(vertices.len(), 7 * 6);
    let first = &vertices[0];
    let expected = ui_screen_rect(640.0, 480.0, [384.0, 224.0, 256.0, 256.0]);
    assert!((first.position[0] - (expected[0] / 320.0 - 1.0)).abs() < 1.0e-5);
    assert!((first.position[1] - (1.0 - expected[1] / 240.0)).abs() < 1.0e-5);
    let last = &vertices[6 * 6];
    let expected = ui_screen_rect(640.0, 480.0, [493.0, 120.0, 16.0, 8.0]);
    assert!((last.position[0] - (expected[0] / 320.0 - 1.0)).abs() < 1.0e-5);
    assert!((last.position[1] - (1.0 - expected[1] / 240.0)).abs() < 1.0e-5);
}

#[test]
fn discipline_pane_controls_match_authored_rows_tabs_and_learned_levels() {
    let frame = DisciplineOverlayFrame {
        group: "Thaumaturgy".to_owned(),
        group_index: 2,
        group_count: 6,
        tab_offset: 1,
        row_offset: 1,
        row_count: 7,
        group_icons: (0..6).map(|index| format!("group{index}.tga")).collect(),
        rows: vec![
            DisciplineOverlayRow {
                name: "Awe".to_owned(),
                label: "Awe".to_owned(),
                icon: "awe.tga".to_owned(),
                level: 0,
                current: false,
            },
            DisciplineOverlayRow {
                name: "Entrancement".to_owned(),
                label: "Entrancement".to_owned(),
                icon: "entrancement.tga".to_owned(),
                level: 4,
                current: true,
            },
        ],
        pressed: Some(DisciplinePaneControl::DisciplineScrollDown),
        drag_cursor: Some(DisciplineDragCursor {
            icon: "awe.tga".to_owned(),
            position: [100, 120],
        }),
    };
    let (vertices, textures) = build_discipline_control_vertices(640, 480, &frame);
    assert_eq!(vertices.len(), textures.len() * 6);
    assert_eq!(
        discipline_overlay_tab_rect(640, 480, 0),
        Some([380.0, 45.0, 41.0, 37.0])
    );
    assert_eq!(
        discipline_overlay_row_icon_rect(640, 480, 0),
        Some([364.0, 115.0, 27.0, 32.0])
    );
    assert_eq!(
        discipline_overlay_row_rect(640, 480, 0),
        Some([397.0, 115.0, 142.0, 32.0])
    );
    assert_eq!(
        discipline_overlay_scroll_up_rect(640, 480),
        [365.0, 92.0, 24.0, 15.0]
    );
    assert_eq!(
        discipline_overlay_scroll_down_rect(640, 480),
        [365.0, 302.0, 24.0, 15.0]
    );
    assert!(textures.contains(&AdvancementControlTexture::TabChecked));
    assert!(textures.contains(&AdvancementControlTexture::TabScrollRightGrey));
    assert!(textures.contains(&AdvancementControlTexture::DisciplineScrollDownDepressed));
    assert!(textures.contains(&AdvancementControlTexture::DisciplineLevel(1)));
    assert!(textures.contains(&AdvancementControlTexture::DisciplineLevel(5)));
    assert!(
        textures.contains(&AdvancementControlTexture::DisciplineIcon(
            "awe.tga".to_owned()
        ))
    );
    assert!(
        textures.contains(&AdvancementControlTexture::DisciplineRolloverIcon(
            "entrancement.tga".to_owned()
        ))
    );
    assert_eq!(
        textures.last(),
        Some(&AdvancementControlTexture::DisciplineIcon(
            "awe.tga".to_owned()
        ))
    );
    let cursor = &vertices[vertices.len() - 6..];
    assert!((cursor[0].position[0] - (100.0 / 320.0 - 1.0)).abs() < 1.0e-5);
    assert!((cursor[0].position[1] - (1.0 - 120.0 / 240.0)).abs() < 1.0e-5);
    assert!((cursor[2].position[0] - (127.0 / 320.0 - 1.0)).abs() < 1.0e-5);
    assert!((cursor[2].position[1] - (1.0 - 152.0 / 240.0)).abs() < 1.0e-5);
    assert!(!textures.iter().any(|texture| matches!(
        texture,
        AdvancementControlTexture::Learn
            | AdvancementControlTexture::LearnGrey
            | AdvancementControlTexture::LearnDepressed
    )));
}

#[test]
fn character_pane_controls_exclude_advancement_only_buttons() {
    let frame = AdvancementOverlayFrame {
        health: 50,
        max_health: 100,
        resource: 40,
        max_resource: 100,
        frenzy_or_faith: 30,
        max_frenzy_or_faith: 100,
        humanity: 20,
        max_humanity: 100,
        clan_icon: Some("clan.tga".to_owned()),
        elemental_soak_slices: [0, 1, 2, 3, 4],
        weapon_damage_type: 6,
        stats: (0..10)
            .map(|_| AdvancementOverlayStatRow::default())
            .collect(),
        disciplines: vec![AdvancementOverlayDisciplineRow::default()],
        ..AdvancementOverlayFrame::default()
    };
    let (vertices, textures) = build_character_control_vertices(640, 480, &frame);
    assert_eq!(vertices.len(), textures.len() * 6);
    assert!(
        textures
            .iter()
            .any(|texture| matches!(texture, AdvancementControlTexture::ProgressBar(_)))
    );
    assert!(
        textures
            .iter()
            .any(|texture| matches!(texture, AdvancementControlTexture::ClanIcon(_)))
    );
    assert!(
        textures
            .iter()
            .any(|texture| matches!(texture, AdvancementControlTexture::ElementalSoakSlice(_, _)))
    );
    assert!(
        textures
            .iter()
            .any(|texture| matches!(texture, AdvancementControlTexture::DamageIcon(_)))
    );
    assert!(!textures.iter().any(|texture| matches!(
        texture,
        AdvancementControlTexture::AddStat
            | AdvancementControlTexture::AddStatGrey
            | AdvancementControlTexture::AddStatDepressed
            | AdvancementControlTexture::Learn
            | AdvancementControlTexture::LearnGrey
            | AdvancementControlTexture::LearnDepressed
            | AdvancementControlTexture::TabChecked
            | AdvancementControlTexture::TabUnchecked
            | AdvancementControlTexture::DisciplineLevel(_)
            | AdvancementControlTexture::DisciplineIcon(_)
            | AdvancementControlTexture::GroupIcon(_)
    )));
}

#[test]
fn inventory_pane_uses_authored_right_hand_skin_and_gold_rect() {
    let (skin, icon_names) = build_inventory_skin_vertices(
        640,
        480,
        Some(&InventoryOverlayFrame {
            gold: 1234,
            items: vec![InventoryOverlayItem {
                item_guid: 77,
                icon: "TestIcon.tga".to_owned(),
                slot_code: 0x400,
                grid_x: 2,
                grid_y: 1,
                grid_width: 2,
                grid_height: 1,
                hovered: false,
            }],
            vault: None,
        }),
        None,
        None,
        &|_| None,
    );
    assert_eq!(skin.len(), 8 * 6);
    assert_eq!(icon_names, ["testicon.tga"]);
    assert!((skin[0].position[0] - 0.2).abs() < 1.0e-5);
    assert_eq!(skin[0].position[1], 1.0);

    let icon = &skin[7 * 6];
    let expected = ui_screen_rect(640.0, 480.0, [400.0, 177.0, 54.0, 32.0]);
    assert!((icon.position[0] - (expected[0] / 320.0 - 1.0)).abs() < 1.0e-5);
    assert_eq!(
        inventory_overlay_grid_cell_at(
            640,
            480,
            [
                expected[0] + expected[2] * 0.5,
                expected[1] + expected[3] * 0.5
            ],
        ),
        Some((0x400, 3, 1))
    );
    assert_eq!(
        inventory_overlay_item_cell_offset_at(
            640,
            480,
            &InventoryOverlayItem {
                item_guid: 77,
                icon: "TestIcon.tga".to_owned(),
                slot_code: 0x400,
                grid_x: 2,
                grid_y: 1,
                grid_width: 2,
                grid_height: 1,
                hovered: false,
            },
            [
                expected[0] + expected[2] * 0.5,
                expected[1] + expected[3] * 0.5
            ],
        ),
        Some((1, 0))
    );

    let frame = ConsoleOverlayFrame {
        inventory: Some(InventoryOverlayFrame {
            gold: 1234,
            items: Vec::new(),
            vault: None,
        }),
        ..ConsoleOverlayFrame::default()
    };
    let vertices = build_console_overlay_vertices(640, 480, &frame);
    assert!(!vertices.is_empty());
}

#[test]
fn held_inventory_cursor_uses_center_hotspot_without_pane() {
    let held = InventoryHeldOverlayItem {
        item_guid: 88,
        icon: "HeldIcon.tga".to_owned(),
        grid_width: 2,
        grid_height: 1,
        cursor: [320, 240],
    };
    let (vertices, icon_names) =
        build_inventory_skin_vertices(640, 480, None, Some(&held), None, &|_| None);
    assert_eq!(vertices.len(), 6);
    assert_eq!(icon_names, ["heldicon.tga"]);
    let expected = [293.0, 224.0, 54.0, 32.0];
    let first = &vertices[0];
    assert!((first.position[0] - (expected[0] / 320.0 - 1.0)).abs() < 1.0e-5);
    assert!((first.position[1] - (1.0 - expected[1] / 240.0)).abs() < 1.0e-5);

    let (with_pane, names) = build_inventory_skin_vertices(
        640,
        480,
        Some(&InventoryOverlayFrame {
            gold: 0,
            items: Vec::new(),
            vault: None,
        }),
        Some(&held),
        None,
        &|_| None,
    );
    assert_eq!(with_pane.len(), 8 * 6);
    assert_eq!(names, ["heldicon.tga"]);
}

#[test]
fn the_vault_pane_is_drawn_under_the_inventory_and_its_items() {
    let layout = VaultLayout {
        pane: vec![
            UiLayoutQuad {
                material: "VaultPane01".to_owned(),
                rect: [0.0, 224.0, 256.0, 256.0],
            },
            UiLayoutQuad {
                material: "VaultPane02".to_owned(),
                rect: [256.0, 224.0, 64.0, 256.0],
            },
        ],
        ..VaultLayout::default()
    };
    let frame = |ok_pressed| InventoryOverlayFrame {
        gold: 0,
        items: vec![InventoryOverlayItem {
            item_guid: 5,
            icon: "Stored.tga".to_owned(),
            slot_code: VAULT_SLOT,
            grid_x: 0,
            grid_y: 0,
            grid_width: 1,
            grid_height: 1,
            hovered: false,
        }],
        vault: Some(VaultOverlayFrame {
            character_name: "Christof".to_owned(),
            ok_pressed,
        }),
    };
    let (vertices, names) =
        build_inventory_skin_vertices(640, 480, Some(&frame(false)), None, Some(&layout), &|_| {
            None
        });
    // Two vault quads, the inventory's seven, then the stored item.
    assert_eq!(vertices.len(), (2 + 7 + 1) * 6);
    assert_eq!(names, ["stored.tga"]);
    let item = &vertices[9 * 6];
    let cell = ui_screen_rect(640.0, 480.0, [26.0, 172.0, 27.0, 32.0]);
    assert!((item.position[0] - (cell[0] / 320.0 - 1.0)).abs() < 1.0e-5);
    let (pressed, _) =
        build_inventory_skin_vertices(640, 480, Some(&frame(true)), None, Some(&layout), &|_| None);
    assert_eq!(pressed.len(), (2 + 1 + 7 + 1) * 6);
    assert_eq!(
        vault_grid_cell_at(640, 480, [cell[0] + 1.0, cell[1] + 1.0]),
        Some((VAULT_SLOT, 0, 0))
    );
    assert_eq!(
        inventory_overlay_grid_cell_at(640, 480, [cell[0] + 1.0, cell[1] + 1.0]),
        None
    );
}

#[test]
fn advancement_overlay_draws_control_groups_and_separate_hit_rects() {
    let frame = ConsoleOverlayFrame {
        advancement: Some(AdvancementOverlayFrame {
            name: "Christof".to_owned(),
            total_experience: 9000,
            earned_experience: 2500,
            health: 73,
            max_health: 120,
            resource: 42,
            max_resource: 80,
            frenzy_or_faith: 17,
            max_frenzy_or_faith: 100,
            humanity: 65,
            max_humanity: 100,
            uses_mana_and_faith: false,
            generation: "9".to_owned(),
            status: "Neonate".to_owned(),
            clan: "Brujah".to_owned(),
            clan_icon: Some("brujahIcon".to_owned()),
            base_soak: [3, 2, 1],
            soak: [5, 4, 2],
            elemental_soak: [6, 5, 4, 3, 2],
            elemental_soak_slices: [0, 1, 2, 3, 6],
            weapon_damage: Some(30),
            weapon_damage_type: 1,
            stats: vec![AdvancementOverlayStatRow {
                label: "Strength".to_owned(),
                base_value: 45.0,
                current_value: 47.0,
                cost: Some(180),
            }],
            discipline_group: "dgrp_presence".to_owned(),
            discipline_group_index: 1,
            discipline_group_count: 3,
            discipline_tab_offset: 0,
            discipline_row_offset: 0,
            discipline_row_count: 1,
            discipline_group_icons: vec![
                "TABcommonIcon.tga".to_owned(),
                "TABpresenceIcon.tga".to_owned(),
                "TABauspexIcon.tga".to_owned(),
            ],
            disciplines: vec![AdvancementOverlayDisciplineRow {
                label: "awe".to_owned(),
                icon: String::new(),
                level: 1,
                cost: Some(500),
            }],
            pressed: None,
        }),
        ..ConsoleOverlayFrame::default()
    };

    let vertices = build_console_overlay_vertices(1280, 720, &frame);
    let stat = advancement_overlay_stat_row_rect(1280, 720, None, 0).expect("stat row");
    let discipline =
        advancement_overlay_discipline_row_rect(1280, 720, None, 0).expect("discipline row");
    let reset = advancement_overlay_reset_rect(1280, 720, None);
    let ok = advancement_overlay_ok_rect(1280, 720, None);
    let previous = advancement_overlay_group_prev_rect(1280, 720, None);
    let next = advancement_overlay_group_next_rect(1280, 720, None);

    assert!(!vertices.is_empty());
    assert!(stat[0] < discipline[0]);
    assert!(reset[1] + reset[3] <= ok[1]);
    assert!(previous[0] + previous[2] <= next[0]);

    assert_eq!(
        advancement_overlay_ok_rect(640, 480, None),
        [492.0, 404.0, 32.0, 26.0]
    );
    assert_eq!(
        advancement_overlay_reset_rect(640, 480, None),
        [492.0, 356.0, 32.0, 26.0]
    );
    assert_eq!(
        advancement_overlay_stat_row_rect(640, 480, None, 0),
        Some([94.0, 158.0, 13.0, 15.0])
    );
    assert_eq!(
        advancement_overlay_stat_row_rect(640, 480, None, 6),
        Some([121.0, 111.0, 13.0, 15.0])
    );
    assert_eq!(
        advancement_overlay_discipline_row_rect(640, 480, None, 0),
        Some([512.0, 115.0, 27.0, 32.0])
    );
    assert_eq!(
        advancement_overlay_group_prev_rect(640, 480, None),
        [361.0, 54.0, 15.0, 24.0]
    );
}

#[test]
fn advancement_skin_emits_one_quad_for_each_authored_nui_piece() {
    let vertices = build_advancement_skin_vertices(640, 480);
    assert_eq!(vertices.len(), 20 * 6);
    for quad in vertices.chunks_exact(6) {
        assert_eq!(quad[0].uv, [0.0, 0.0]);
        assert_eq!(quad[2].uv, [1.0, 1.0]);
    }
}

#[test]
fn advancement_tabs_follow_explicit_five_slot_window() {
    let frame = AdvancementOverlayFrame {
        discipline_group_index: 6,
        discipline_group_count: 8,
        discipline_tab_offset: 2,
        discipline_group_icons: (0..8).map(|index| format!("tab{index}.tga")).collect(),
        ..AdvancementOverlayFrame::default()
    };
    let (_, textures) = build_advancement_control_vertices(640, 480, &frame);
    let tabs = &textures[17..27];
    for slot in 0..5 {
        let group_index = 2 + slot;
        assert_eq!(
            tabs[slot * 2],
            if group_index == 6 {
                AdvancementControlTexture::TabChecked
            } else {
                AdvancementControlTexture::TabUnchecked
            }
        );
        assert_eq!(
            tabs[slot * 2 + 1],
            AdvancementControlTexture::GroupIcon(format!("tab{group_index}.tga"))
        );
    }
    assert!(!textures.contains(&AdvancementControlTexture::TabScrollLeftGrey));
    assert!(!textures.contains(&AdvancementControlTexture::TabScrollRightGrey));
    assert!(textures.contains(&AdvancementControlTexture::DisciplineScrollUpGrey));
    assert!(textures.contains(&AdvancementControlTexture::DisciplineScrollDownGrey));

    assert_eq!(
        advancement_overlay_group_tab_rect(640, 480, None, 0),
        Some([380.0, 45.0, 41.0, 37.0])
    );
    assert_eq!(
        advancement_overlay_discipline_prev_rect(640, 480, None),
        [365.0, 92.0, 24.0, 15.0]
    );
    assert_eq!(
        advancement_overlay_discipline_next_rect(640, 480, None),
        [365.0, 302.0, 24.0, 15.0]
    );
}

#[test]
fn advancement_discipline_dots_follow_level_plus_one_image_index() {
    let frame = AdvancementOverlayFrame {
        disciplines: vec![
            AdvancementOverlayDisciplineRow {
                label: "locked".to_owned(),
                icon: "lockedIcon".to_owned(),
                level: -1,
                cost: Some(100),
            },
            AdvancementOverlayDisciplineRow {
                label: "mastered".to_owned(),
                icon: "masteredIcon".to_owned(),
                level: 4,
                cost: None,
            },
        ],
        ..AdvancementOverlayFrame::default()
    };
    let (_, textures) = build_advancement_control_vertices(640, 480, &frame);
    let dots = textures
        .iter()
        .filter(|texture| matches!(texture, AdvancementControlTexture::DisciplineLevel(_)))
        .collect::<Vec<_>>();
    assert_eq!(dots[0], &AdvancementControlTexture::DisciplineLevel(0));
    assert_eq!(dots[1], &AdvancementControlTexture::DisciplineLevel(5));
    let icons = textures
        .iter()
        .filter(|texture| matches!(texture, AdvancementControlTexture::DisciplineIcon(_)))
        .collect::<Vec<_>>();
    assert_eq!(
        icons,
        vec![
            &AdvancementControlTexture::DisciplineIcon("lockedIcon".to_owned()),
            &AdvancementControlTexture::DisciplineIcon("masteredIcon".to_owned()),
        ]
    );
}

#[test]
fn advancement_damage_icons_follow_registered_type_table() {
    let frame = AdvancementOverlayFrame {
        weapon_damage_type: 6,
        ..AdvancementOverlayFrame::default()
    };
    let (_, textures) = build_advancement_control_vertices(640, 480, &frame);
    let damage_icons = textures
        .iter()
        .filter(|texture| matches!(texture, AdvancementControlTexture::DamageIcon(_)))
        .collect::<Vec<_>>();
    assert_eq!(
        damage_icons,
        vec![
            &AdvancementControlTexture::DamageIcon(6),
            &AdvancementControlTexture::DamageIcon(0),
            &AdvancementControlTexture::DamageIcon(1),
            &AdvancementControlTexture::DamageIcon(2),
        ]
    );
}

#[test]
fn advancement_progress_bars_match_clamp_and_pixel_truncation() {
    assert_eq!(progressbar_fill_pixels(-1, 0, 100, 81), 0);
    assert_eq!(progressbar_fill_pixels(0, 0, 100, 81), 0);
    assert_eq!(progressbar_fill_pixels(1, 0, 100, 81), 0);
    assert_eq!(progressbar_fill_pixels(50, 0, 100, 81), 40);
    assert_eq!(progressbar_fill_pixels(99, 0, 100, 81), 80);
    assert_eq!(progressbar_fill_pixels(100, 0, 100, 81), 81);
    assert_eq!(progressbar_fill_pixels(101, 0, 100, 81), 81);
    assert_eq!(progressbar_fill_pixels(50, 0, 0, 81), 0);

    let human = AdvancementOverlayFrame {
        health: 100,
        max_health: 100,
        resource: 100,
        max_resource: 100,
        frenzy_or_faith: 100,
        max_frenzy_or_faith: 100,
        humanity: 100,
        max_humanity: 100,
        uses_mana_and_faith: true,
        ..AdvancementOverlayFrame::default()
    };
    let (_, textures) = build_advancement_control_vertices(640, 480, &human);
    let progress = textures
        .iter()
        .filter(|texture| matches!(texture, AdvancementControlTexture::ProgressBar(_)))
        .collect::<Vec<_>>();
    assert_eq!(
        progress,
        vec![
            &AdvancementControlTexture::ProgressBar(2),
            &AdvancementControlTexture::ProgressBar(1),
            &AdvancementControlTexture::ProgressBar(4),
            &AdvancementControlTexture::ProgressBar(5),
        ]
    );
    assert!(textures.contains(&AdvancementControlTexture::ResourceLabel(0)));
    assert!(textures.contains(&AdvancementControlTexture::ResourceLabel(1)));

    let vampire = AdvancementOverlayFrame {
        uses_mana_and_faith: false,
        ..human
    };
    let (_, textures) = build_advancement_control_vertices(640, 480, &vampire);
    let progress = textures
        .iter()
        .filter(|texture| matches!(texture, AdvancementControlTexture::ProgressBar(_)))
        .collect::<Vec<_>>();
    assert_eq!(
        progress,
        vec![
            &AdvancementControlTexture::ProgressBar(2),
            &AdvancementControlTexture::ProgressBar(0),
            &AdvancementControlTexture::ProgressBar(3),
            &AdvancementControlTexture::ProgressBar(5),
        ]
    );
    assert!(
        !textures
            .iter()
            .any(|texture| { matches!(texture, AdvancementControlTexture::ResourceLabel(_)) })
    );
}

#[test]
fn advancement_clan_box_uses_authored_clan_icon() {
    let frame = AdvancementOverlayFrame {
        clan_icon: Some("brujahIcon".to_owned()),
        ..AdvancementOverlayFrame::default()
    };
    let (vertices, textures) = build_advancement_control_vertices(640, 480, &frame);
    assert_eq!(
        textures.first(),
        Some(&AdvancementControlTexture::ClanIcon(
            "brujahIcon".to_owned()
        ))
    );
    assert_eq!(vertices.len(), textures.len() * 6);
}

#[test]
fn advancement_special_experience_and_generation_buttons_stay_grey() {
    let frame = AdvancementOverlayFrame::default();
    let (_, textures) = build_advancement_control_vertices(640, 480, &frame);
    assert_eq!(textures[10], AdvancementControlTexture::AddStatGrey);
    assert_eq!(textures[11], AdvancementControlTexture::AddStatGrey);
}

#[test]
fn advancement_pressed_controls_follow_ui_enable_state_not_purchase_cost() {
    let frame = AdvancementOverlayFrame {
        stats: vec![AdvancementOverlayStatRow {
            label: "Strength".to_owned(),
            base_value: 20.0,
            current_value: 20.0,
            cost: Some(80),
        }],
        discipline_group_count: 8,
        discipline_tab_offset: 2,
        discipline_row_offset: 1,
        discipline_row_count: 8,
        pressed: Some(AdvancementPressedControl::Stat(0)),
        ..AdvancementOverlayFrame::default()
    };
    let (_, textures) = build_advancement_control_vertices(640, 480, &frame);
    assert_eq!(textures[0], AdvancementControlTexture::AddStatDepressed);

    let frame = AdvancementOverlayFrame {
        stats: vec![AdvancementOverlayStatRow {
            label: "Strength".to_owned(),
            base_value: 100.0,
            current_value: 100.0,
            cost: None,
        }],
        discipline_group_count: 3,
        discipline_tab_offset: 0,
        pressed: Some(AdvancementPressedControl::TabScrollLeft),
        ..AdvancementOverlayFrame::default()
    };
    let (_, textures) = build_advancement_control_vertices(640, 480, &frame);
    assert_eq!(textures[0], AdvancementControlTexture::AddStat);
    assert!(textures.contains(&AdvancementControlTexture::TabScrollLeftGrey));
    assert!(!textures.contains(&AdvancementControlTexture::TabScrollLeftDepressed));

    let frame = AdvancementOverlayFrame {
        uses_mana_and_faith: false,
        stats: (0..7)
            .map(|_| AdvancementOverlayStatRow {
                label: String::new(),
                base_value: 100.0,
                current_value: 100.0,
                cost: None,
            })
            .collect(),
        disciplines: vec![AdvancementOverlayDisciplineRow {
            label: "mastered".to_owned(),
            icon: String::new(),
            level: 4,
            cost: None,
        }],
        ..AdvancementOverlayFrame::default()
    };
    let (_, textures) = build_advancement_control_vertices(640, 480, &frame);
    assert_eq!(textures[0], AdvancementControlTexture::AddStat);
    assert_eq!(textures[6], AdvancementControlTexture::AddStatGrey);
    assert!(textures.contains(&AdvancementControlTexture::Learn));
}

#[test]
fn advancement_overlay_keeps_generic_rollover_text_visible() {
    let base = ConsoleOverlayFrame {
        advancement: Some(AdvancementOverlayFrame::default()),
        ..ConsoleOverlayFrame::default()
    };
    let base_vertices = build_console_overlay_vertices(640, 480, &base);
    let with_hint = ConsoleOverlayFrame {
        rollover: Some(RolloverOverlayFrame {
            text: "DONE".to_owned(),
            color: [1.0; 4],
        }),
        ..base
    };
    let hinted_vertices = build_console_overlay_vertices(640, 480, &with_hint);

    assert!(hinted_vertices.len() > base_vertices.len());
}

#[test]
fn inventory_pane_keeps_rollover_text_visible() {
    let base = ConsoleOverlayFrame {
        inventory: Some(re_ui::InventoryOverlayFrame::default()),
        ..ConsoleOverlayFrame::default()
    };
    let base_vertices = build_console_overlay_vertices(640, 480, &base);
    let with_hint = ConsoleOverlayFrame {
        rollover: Some(RolloverOverlayFrame {
            text: "SWORD".to_owned(),
            color: [1.0; 4],
        }),
        ..base
    };
    let hinted_vertices = build_console_overlay_vertices(640, 480, &with_hint);

    assert!(hinted_vertices.len() > base_vertices.len());
}

#[test]
fn the_answer_box_hides_the_subtitles_under_it() {
    let mut glyphs = [RolloverBitmapGlyph::default(); 256];
    glyphs[b'A' as usize] = RolloverBitmapGlyph {
        advance: 1,
        bitmap_offset: 0,
        bearing_x: 0,
        bearing_y: 0,
        width: 1,
        height: 1,
    };
    let font = UiFont::new(RolloverBitmapFont {
        nominal_height: 10,
        bitmap_width: 1,
        bitmap_height: 1,
        glyphs,
        bitmap: vec![128],
    });
    let line = |baseline: f32| MessageLogLine {
        text: "A".to_owned(),
        color: [1.0, 1.0, 1.0, 1.0],
        x: 0.0,
        baseline,
    };
    let layout = ConversationLayout::default();
    // One line at the foot of the subtitle box, under the answer box, and one well above it.
    let mut frame = ConversationOverlayFrame {
        subtitle_lines: vec![line(3.0), line(80.0)],
        choices_shown: false,
        choice_lines: vec![line(40.0)],
        subtitle_rise: 0.0,
    };
    let mut vertices = Vec::new();
    push_conversation_overlay_vertices(&mut vertices, 640.0, 480.0, &frame, &layout, &font, true);
    assert_eq!(vertices.len(), 12, "both subtitle lines, no answers");

    frame.choices_shown = true;
    let mut vertices = Vec::new();
    push_conversation_overlay_vertices(&mut vertices, 640.0, 480.0, &frame, &layout, &font, true);
    assert_eq!(vertices.len(), 12, "the upper subtitle line and the answer");

    // Without the box's art a black box stands in for each of its pieces.
    let mut vertices = Vec::new();
    push_conversation_overlay_vertices(&mut vertices, 640.0, 480.0, &frame, &layout, &font, false);
    assert_eq!(vertices.len(), 24);
}

#[test]
fn glyphs_sit_on_the_baseline_above_the_deepest_descent() {
    let mut glyphs = [RolloverBitmapGlyph::default(); 256];
    // A full-height letter and a dot, and a letter hanging two pixels below the line.
    glyphs[b'A' as usize] = RolloverBitmapGlyph {
        advance: 1,
        bitmap_offset: 0,
        bearing_x: 0,
        bearing_y: 0,
        width: 1,
        height: 8,
    };
    glyphs[b'.' as usize] = RolloverBitmapGlyph {
        advance: 1,
        bitmap_offset: 0,
        bearing_x: 0,
        bearing_y: 0,
        width: 1,
        height: 1,
    };
    glyphs[b'y' as usize] = RolloverBitmapGlyph {
        advance: 1,
        bitmap_offset: 0,
        bearing_x: 0,
        bearing_y: -2,
        width: 1,
        height: 4,
    };
    let font = UiFont::new(RolloverBitmapFont {
        nominal_height: 10,
        bitmap_width: 1,
        bitmap_height: 8,
        glyphs,
        bitmap: vec![255; 8],
    });
    assert_eq!(font_descent(&font), 2);
    let top_of = |text: &str| {
        let mut vertices = Vec::new();
        let frame = RolloverOverlayFrame {
            text: text.to_owned(),
            color: [1.0; 4],
        };
        push_rollover_text(
            &mut vertices,
            100.0,
            100.0,
            0.0,
            0.0,
            100.0,
            10.0,
            &frame,
            &font,
            1.0,
            1.0,
        );
        vertices
            .iter()
            .map(|vertex| vertex.position[1])
            .fold(f32::NEG_INFINITY, f32::max)
    };
    // The dot's top sits seven rows lower than the letter's: both rest on the baseline.
    let letter_top = top_of("A");
    let dot_top = top_of(".");
    assert!(letter_top > dot_top);
    let row = 2.0 / 100.0;
    assert!((letter_top - dot_top - 7.0 * row).abs() < 1e-4);
}

#[test]
fn overlay_draws_text_from_the_glyph_atlas_on_a_gpu() {
    let renderer = pollster::block_on(crate::HeadlessRenderer::new(
        crate::OffscreenRenderConfig::default(),
    ))
    .expect("headless renderer");
    let (device, queue) = (renderer.device(), renderer.queue());
    for format in [
        wgpu::TextureFormat::Rgba8Unorm,
        wgpu::TextureFormat::Rgba8UnormSrgb,
    ] {
        overlay_text_frame(device, queue, format);
    }
}

fn overlay_text_frame(
    device: &wgpu::Device,
    queue: &crate::FrameQueue,
    format: wgpu::TextureFormat,
) {
    let mut overlay = UiOverlayPipeline::new(device, format);
    let mut glyphs = [RolloverBitmapGlyph::default(); 256];
    glyphs[b'A' as usize] = RolloverBitmapGlyph {
        advance: 3,
        bitmap_offset: 0,
        bearing_x: 0,
        bearing_y: 0,
        width: 2,
        height: 2,
    };
    overlay.set_rollover_font(Some(RolloverBitmapFont {
        nominal_height: 2,
        bitmap_width: 2,
        bitmap_height: 2,
        glyphs,
        bitmap: vec![255, 128, 64, 255],
    }));
    let frame = ConsoleOverlayFrame {
        performance: Default::default(),
        skin: None,
        active: true,
        rollover: Some(RolloverOverlayFrame {
            text: "AA".to_owned(),
            color: [1.0; 4],
        }),
        ..ConsoleOverlayFrame::default()
    };
    overlay.update_frame(device, queue, 640, 480, &frame);
    assert!(overlay.pending_glyph_atlas.is_none());
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("overlay test target"),
        size: wgpu::Extent3d {
            width: 640,
            height: 480,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = target.create_view(&wgpu::TextureViewDescriptor::default());
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    overlay.encode_overlay_pass(&mut encoder, &view);
    queue.submit([encoder.finish()]);
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("overlay frame finishes");
}

/// The status bar as its layout file lays it out: seven art pieces and the usual controls.
fn test_status_bar_layout() -> StatusBarLayout {
    let rect = |rect: [f32; 4]| re_ui::UiLayoutQuad {
        material: "StatusBarSP".to_owned(),
        rect,
    };
    StatusBarLayout {
        pane: vec![
            rect([0.0, 0.0, 256.0, 128.0]),
            rect([256.0, 0.0, 256.0, 128.0]),
            rect([512.0, 0.0, 128.0, 128.0]),
            rect([144.0, 128.0, 128.0, 11.0]),
            rect([272.0, 128.0, 128.0, 11.0]),
            rect([400.0, 128.0, 64.0, 11.0]),
            rect([464.0, 128.0, 32.0, 11.0]),
        ],
        ..StatusBarLayout::default()
    }
}

#[test]
fn message_box_glyphs_are_cut_to_the_box() {
    let font = UiFont::new(RolloverBitmapFont {
        nominal_height: 10,
        bitmap_width: 8,
        bitmap_height: 10,
        glyphs: std::array::from_fn(|code| RolloverBitmapGlyph {
            advance: 8,
            bitmap_offset: if code == b'A' as usize { 0 } else { -1 },
            bearing_x: 0,
            bearing_y: 0,
            width: 8,
            height: 10,
        }),
        bitmap: vec![255; 80],
    });
    let line = |baseline| MessageLogLine {
        text: "A".into(),
        color: [1.0; 4],
        x: 0.0,
        baseline,
    };
    // On a 640x480 screen the box [100, 100, 50, 20] spans rows 360..380.
    let mut inside = Vec::new();
    push_status_bar_message_vertices(
        &mut inside,
        640.0,
        480.0,
        [100.0, 100.0, 50.0, 20.0],
        &[line(5.0)],
        &font,
        1.0,
    );
    assert_eq!(inside.len(), 6);
    let mut cut = Vec::new();
    push_status_bar_message_vertices(
        &mut cut,
        640.0,
        480.0,
        [100.0, 100.0, 50.0, 20.0],
        &[line(15.0)],
        &font,
        1.0,
    );
    assert_eq!(cut.len(), 6);
    let top = cut
        .iter()
        .map(|vertex| vertex.position[1])
        .fold(f32::MIN, f32::max);
    // NDC y of row 360, the box's top edge.
    assert!((top - (1.0 - 360.0 / 480.0 * 2.0)).abs() < 1e-5);
    let mut outside = Vec::new();
    push_status_bar_message_vertices(
        &mut outside,
        640.0,
        480.0,
        [100.0, 100.0, 50.0, 20.0],
        &[line(40.0)],
        &font,
        1.0,
    );
    assert!(outside.is_empty());
}

#[test]
fn inventory_icons_draw_one_texel_per_unit_cut_to_their_cells() {
    // A 2x3 sword over a 64x128 image shows its bottom-left 54x96 corner; the padding is
    // along the top.
    assert_eq!(
        inventory_icon_extent([54.0, 96.0], Some([64.0, 128.0])),
        ([54.0, 96.0], [0.0, 0.25, 54.0 / 64.0, 1.0])
    );
    // A small image over larger cells keeps its own size.
    assert_eq!(
        inventory_icon_extent([27.0, 64.0], Some([32.0, 32.0])),
        ([27.0, 32.0], [0.0, 0.0, 27.0 / 32.0, 1.0])
    );
    assert_eq!(
        inventory_icon_extent([27.0, 32.0], None),
        ([27.0, 32.0], [0.0, 0.0, 1.0, 1.0])
    );
}

#[test]
fn the_performance_display_stays_in_its_corner() {
    let cells = |row: &[&str]| row.iter().map(|cell| (*cell).to_owned()).collect();
    let mut frame = ConsoleOverlayFrame {
        performance: PerformanceOverlayFrame {
            below: 0.0,
            left: false,
            rows: vec![
                cells(&["FPS 60", "0.1% 41", "AVG 58"]),
                cells(&["CPU 5.8%", "RAM 640 MB"]),
            ],
            widest: &["CPU 00.0%"],
            letter_size: 13.,
        },
        ..Default::default()
    };
    let mut vertices = Vec::new();
    push_performance(&mut vertices, 1280., 720., &frame.performance, None);
    assert!(vertices.len() > 6);
    for vertex in &vertices {
        let [x, y] = vertex.position;
        assert!((0.5..1.).contains(&x) && (0.8..1.).contains(&y), "{x} {y}");
    }
    frame.performance.left = true;
    vertices.clear();
    push_performance(&mut vertices, 1280., 720., &frame.performance, None);
    for vertex in &vertices {
        assert!((-1. ..-0.5).contains(&vertex.position[0]));
    }
    vertices.clear();
    push_performance(&mut vertices, 1280., 720., &Default::default(), None);
    assert!(vertices.is_empty());
}

#[test]
fn bigger_panes_hang_from_the_top_of_the_screen() {
    let frame = ConsoleOverlayFrame {
        pane_zoom: 1.25,
        ..Default::default()
    };
    let (width, height) = (2400.0, 1080.0);
    let tall = frame.pane_height(1080) as f32;
    assert_eq!(tall, 1350.0);
    // The upper left corner of the canvas' right half stays, its foot goes down.
    for (point, there) in [
        ([320.0, 480.0], [1200.0, 0.0]),
        ([320.0, 160.0], [1200.0, 900.0]),
    ] {
        let [x, y, ..] = ui_screen_rect(width, tall, [point[0], point[1], 0.0, 0.0]);
        let laid_out = [x / width * 2.0 - 1.0, 1.0 - y / tall * 2.0];
        let [x, y] = from_pane_height(laid_out, tall, height);
        let shown = [(x + 1.0) * 0.5 * width, (1.0 - y) * 0.5 * height];
        assert!((shown[0] - there[0]).abs() < 0.01 && (shown[1] - there[1]).abs() < 0.01);
    }
    assert_eq!(ConsoleOverlayFrame::default().pane_height(1080), 1080);
}
