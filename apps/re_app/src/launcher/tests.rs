//! The launcher's window without a screen.

use super::*;
use fused::prelude::{Application, Element, PointerEvent, Ui};
use re_config::{RENDER, Settings};

const SIZE: (u32, u32) = (980, 660);

/// The element with this text.
fn find<'a>(element: &'a Element, text: &str) -> Option<&'a Element> {
    if element.text().as_deref() == Some(text) {
        return Some(element);
    }
    element
        .children()
        .iter()
        .find_map(|child| find(child, text))
}

fn click(ui: &mut Ui, text: &str) {
    settle(ui);
    let bounds = find(ui.root(), text)
        .unwrap_or_else(|| panic!("no {text}"))
        .bounds();
    let (x, y) = (bounds.x + bounds.width / 2., bounds.y + bounds.height / 2.);
    ui.pointer(PointerEvent::Move(x, y));
    ui.pointer(PointerEvent::Press);
    ui.pointer(PointerEvent::Release);
    settle(ui);
}

fn settle(ui: &mut Ui) {
    ui.layout((SIZE.0 as f32, SIZE.1 as f32)).unwrap();
    ui.prepare().unwrap();
}

#[test]
fn the_window_finds_the_game_and_keeps_its_settings() {
    let game = tempfile::tempdir().unwrap();
    let mut ui = window::app();
    settle(&mut ui);
    assert!(find(ui.root(), &missing("")).is_some());
    click(&mut ui, "Display");

    std::fs::create_dir(game.path().join("Chronicles")).unwrap();
    std::fs::write(game.path().join("Resource.nob"), "").unwrap();
    let typed = game.path().to_string_lossy().into_owned();
    remember(&typed, false).unwrap();
    let mut ui = window::app();
    settle(&mut ui);
    assert!(find(ui.root(), &found(&find_game(&typed))).is_some());
    for page in Page::ALL {
        click(&mut ui, &page.title());
        assert_eq!(
            rows(page, &Choices::default()).is_empty(),
            page == Page::Game
        );
    }

    let settings = || {
        let file = game.path().join(re_config::USER_SETTINGS_FILE);
        Settings::parse(&std::fs::read_to_string(file).unwrap())
    };
    click(&mut ui, "Gameplay");
    click(&mut ui, "No blood");
    assert_eq!(settings().u32("gameOptions", "NoBlood"), Some(1));
    click(&mut ui, "No blood");
    assert_eq!(settings().u32("gameOptions", "NoBlood"), Some(0));
    click(&mut ui, "Picture detail");
    click(&mut ui, "Reflections");
    assert_eq!(settings().u32(RENDER, "curDetailLevel"), Some(4));

    click(&mut ui, "Game");
    click(&mut ui, "Start the game at once");
    assert!(starts_at_once());
    assert_eq!(typed_folder(), typed);
    std::fs::remove_dir_all(own_folder().unwrap()).unwrap();
}
