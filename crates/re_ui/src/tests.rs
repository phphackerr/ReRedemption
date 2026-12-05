//! Layout and hit-test checks for the UI model.

use crate::*;

#[test]
fn scaled_console_input_rect_is_taller() {
    let base = console_overlay_input_rect(1280, 720, 4, None);
    let scaled = console_overlay_input_rect(2400, 1080, 4, Some(2.0));

    assert!(scaled[3] > base[3]);
}

#[test]
fn truncates_long_lines_with_suffix() {
    assert_eq!(truncate_console_line("abcdef", 4), "a...");
    assert_eq!(truncate_console_line("abc", 4), "abc");
}

#[test]
fn art_piece_shorter_than_its_image_shows_the_image_bottom() {
    // The status bar's top strip: 11 units of a 16 texel tall image.
    assert_eq!(
        ui_layout_quad_uv([272.0, 128.0, 128.0, 11.0], [128, 16]),
        [0.0, 5.0 / 16.0, 1.0, 1.0]
    );
    assert_eq!(
        ui_layout_quad_uv([0.0, 0.0, 256.0, 128.0], [256, 128]),
        [0.0, 0.0, 1.0, 1.0]
    );
}

#[test]
fn a_pointed_at_item_shows_its_outlined_icon_when_there_is_one() {
    assert_eq!(hovered_icon_name("SwordIcon"), "SwordIcon_R");
    assert_eq!(hovered_icon_name("swordicon.tga"), "swordicon_R.tga");
    let item = InventoryOverlayItem {
        icon: "SwordIcon".to_owned(),
        hovered: true,
        ..InventoryOverlayItem::default()
    };
    assert_eq!(
        inventory_item_icon_name(&item, |name| name == "swordicon_r"),
        "swordicon_r"
    );
    assert_eq!(inventory_item_icon_name(&item, |_| false), "swordicon");
    let resting = InventoryOverlayItem {
        hovered: false,
        ..item
    };
    assert_eq!(inventory_item_icon_name(&resting, |_| true), "swordicon");
}
