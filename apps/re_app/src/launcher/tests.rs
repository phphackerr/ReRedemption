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
    let place = |ui: &Ui| {
        find(ui.root(), text)
            .unwrap_or_else(|| panic!("no {text}"))
            .bounds()
    };
    let below = place(ui).y - SIZE.1 as f32 * 0.8;
    if below > 0. {
        ui.pointer(PointerEvent::Move(SIZE.0 as f32 / 2., SIZE.1 as f32 / 2.));
        ui.scroll(0., below);
        settle(ui);
    }
    let bounds = place(ui);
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
    let english = Language::english();
    let game = tempfile::tempdir().unwrap();
    let mut ui = window::app();
    settle(&mut ui);
    assert!(find(ui.root(), &missing("", english)).is_some());
    assert!(find(ui.root(), "PLAY").is_none());
    take(&mut ui, "missing");

    std::fs::create_dir(game.path().join("Chronicles")).unwrap();
    std::fs::write(game.path().join("Resource.nob"), "").unwrap();
    let typed = game.path().to_string_lossy().into_owned();
    remember(&typed, false, "").unwrap();
    let mut ui = window::app();
    settle(&mut ui);
    let place = find_game(&typed);
    assert!(find(ui.root(), "PLAY").is_some());
    assert!(find(ui.root(), &short(&place)).is_some());
    take(&mut ui, "home");

    click(&mut ui, "Settings");
    for page in Page::ALL {
        click(&mut ui, page.title(english));
        take(&mut ui, page.title(english));
        let own = page == Page::Launcher;
        assert_eq!(rows(page, &Choices::default(), english).is_empty(), own);
        assert_eq!(find(ui.root(), &found(&place, english)).is_some(), own);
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
    // One option of a short list.
    click(&mut ui, "Display");
    click(&mut ui, "Window");
    let display = rows(Page::Display, &Choices::read(Some(game.path())), english);
    let window = display.iter().find(|row| row.id == "display").unwrap();
    assert_eq!(window.options()[window.value as usize], "Window");

    click(&mut ui, "Launcher");
    click(&mut ui, "Start the game at once");
    assert!(starts_at_once());
    assert_eq!(typed_folder(), typed);
    click(&mut ui, "Licences");
    for (part, name) in parts(english) {
        click(&mut ui, name);
        take(&mut ui, name);
        let texts = paragraphs(part);
        assert!(find(ui.root(), &texts[0].1).is_some());
        assert!(find(ui.root(), &texts[texts.len() - 1].1).is_some());
    }
    // The way back.
    click(&mut ui, "Licences");
    // Another language is there at once, and the next time.
    click(&mut ui, "Русский");
    assert_eq!(chosen_language(), "ru");
    let russian = Language::of(["ru"]);
    for page in Page::ALL {
        click(&mut ui, page.title(russian));
        take(&mut ui, &format!("ru-{page:?}"));
    }
    click(&mut ui, "Настройки");
    assert!(find(ui.root(), "ИГРАТЬ").is_some());
    take(&mut ui, "ru-home");
    let mut ui = window::app();
    settle(&mut ui);
    assert!(find(ui.root(), "ИГРАТЬ").is_some());
    std::fs::remove_dir_all(own_folder().unwrap()).unwrap();
}

/// Writes the pixels of the window to the folder in `LAUNCHER_PICTURES`, for a look at it.
fn take(ui: &mut Ui, name: &str) {
    let Some(folder) = std::env::var_os("LAUNCHER_PICTURES") else {
        return;
    };
    look::load();
    let picture = fused::prelude::snapshot(ui, SIZE, 1.).unwrap();
    let Some(picture) = picture else { return };
    let path = std::path::Path::new(&folder).join(format!("{name}.rgba"));
    std::fs::write(path, picture.pixels).unwrap();
}
