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
