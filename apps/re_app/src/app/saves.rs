//! Single-player save and load dialogs.
use crate::*;
use re_game::sim::save::SaveGame;
use re_ui::{FrontendMenuPage as Page, MenuControl, UiLayout, UiLayoutElement};
use std::path::Path;
mod session;
mod storage;
#[cfg(test)]
mod tests;
use storage::{directory, read_slot, write_slot};

pub(super) struct Slot {
    number: u8,
    label: String,
    occupied: bool,
}

#[derive(Default)]
pub(crate) struct SaveMenu {
    pub(super) rows: Vec<Slot>,
    pub(super) first: usize,
    pub(super) visible: usize,
    pub(super) height: f32,
    selected: usize,
    notice: String,
    pub(crate) loaded: Option<SaveGame>,
    writing: storage::Writing,
}

impl SaveMenu {
    pub(super) fn refresh(
        &mut self,
        root: &Path,
        page: Page,
        layout: &UiLayout,
        strings: &BTreeMap<String, String>,
    ) {
        self.writing.finish();
        self.rows.clear();
        self.first = 0;
        self.selected = 0;
        self.notice.clear();
        let list = layout.elements.iter().find(|e| e.kind == "textlistbox");
        self.height = 14.
            + list
                .and_then(|e| e.attributes.get("itemspacing"))
                .and_then(|s| s.parse::<f32>().ok())
                .unwrap_or(0.)
                .clamp(0., 16.);
        self.visible = list
            .map_or(1, |e| (e.rect[3] / self.height) as usize)
            .max(1);
        let label = |key: &str, fallback: &str| {
            strings
                .get(key)
                .cloned()
                .unwrap_or_else(|| fallback.to_owned())
        };
        for number in u8::from(page == Page::Save)..30 {
            let title = storage::title(root, number);
            if page == Page::Load && title.is_none() {
                continue;
            }
            let prefix = if number == 0 {
                label("ui_sploadsave_autosave", "Autosave")
            } else {
                label("ui_sploadsave_slot", "Slot %d").replace("%d", &number.to_string())
            };
            let occupied = directory(root, number).exists();
            let title = title.unwrap_or_else(|| {
                if occupied {
                    "[?]".into()
                } else {
                    label("ui_sploadsave_unusedslot", "Empty")
                }
            });
            self.rows.push(Slot {
                number,
                label: format!("{prefix}  {title}"),
                occupied,
            });
        }
    }
    /// Makes the rows tall enough for a finger.
    pub(super) fn widen_rows(&mut self, layout: &UiLayout) {
        const ROW: f32 = 26.0;
        let list = layout.elements.iter().find(|e| e.kind == "textlistbox");
        self.height = self.height.max(ROW);
        self.visible = list
            .map_or(1, |e| (e.rect[3] / self.height) as usize)
            .max(1);
    }
    pub(super) fn limit(&self) -> usize {
        self.rows.len().saturating_sub(self.visible)
    }
    pub(super) fn fraction(&self) -> f32 {
        self.first as f32 / self.limit().max(1) as f32
    }
    pub(super) fn select(&mut self, n: usize) -> bool {
        if n >= self.rows.len() {
            return false;
        }
        self.notice.clear();
        let changed = n != self.selected;
        self.selected = n;
        changed
    }
    pub(super) fn step(&mut self, delta: isize) {
        let i = self.selected.saturating_add_signed(delta);
        if self.select(i) {
            self.first = self.first.min(i).max((i + 1).saturating_sub(self.visible));
        }
    }
    pub(super) fn draw(&self, e: &UiLayoutElement, out: &mut Vec<MenuControl>) {
        let [x, y, w, h] = e.rect;
        for (i, slot) in self
            .rows
            .iter()
            .skip(self.first)
            .take(self.visible)
            .enumerate()
        {
            let rect = [x, y + h - self.height * (i + 1) as f32, w, self.height];
            out.push(MenuControl::Text(
                rect,
                slot.label.chars().take((w / 6.) as usize).collect(),
                self.first + i == self.selected,
            ));
        }
        if !self.notice.is_empty() {
            out.push(MenuControl::Text(
                [x - 64., y - 36., w + 128., 24.],
                self.notice.chars().take(58).collect(),
                true,
            ));
        }
    }
}

/// How long the name of a saved game can be.
const SAVE_NAME_LIMIT: usize = 0x78;

impl WindowShell {
    pub(super) fn activate_slot(&mut self, page: Page) {
        let Some(row) = self.saves.rows.get(self.saves.selected) else {
            return;
        };
        let n = row.number;
        if page == Page::Save {
            if row.occupied {
                let text = self.localized_rollover_string("UI_SPLOADSAVE_OVERWRITESAVE");
                self.show_message_box("UI_WARNING", text, DialogPurpose::OverwriteSave(n));
            } else {
                self.ask_save_name(n);
            }
            return;
        }
        match self.load_slot(n) {
            Ok(()) => {
                self.close_save_page();
                self.escape_menu = None;
            }
            Err(e) => self.report_slot_error(n, &e),
        }
    }

    fn close_save_page(&mut self) {
        self.frontend_menu = None;
        self.frontend_menu_pressed_button = None;
        self.options.drag = None;
    }

    fn report_slot_error(&mut self, n: u8, error: &anyhow::Error) {
        self.saves.notice = format!("SP{n} - {error}");
        self.console.runtime.print_error(format!("SP{n} {error:#}"));
        eprintln!("SP{n} {error:#}");
    }

    /// Whether the slot holds a game.
    pub(super) fn slot_in_use(&mut self, n: u8) -> bool {
        self.saves.writing.finish();
        directory(&self.game_data, n).exists()
    }

    /// Asks for the name of the game to be saved in slot `n`, offering the place and the time
    /// played.
    pub(crate) fn ask_save_name(&mut self, n: u8) {
        let name = self.save_title();
        let typed = TypedLine {
            digits_only: false,
            limit: SAVE_NAME_LIMIT,
        };
        let purpose = DialogPurpose::NameSave(n);
        self.show_input_box("UI_SPLOADSAVE_ENTERNAME", &name, typed, purpose);
    }

    /// Saves the game in slot `n` as `name` and goes back to playing it.
    pub(crate) fn save_under_name(&mut self, n: u8, name: &str) {
        if name.is_empty() {
            let text = self.localized_rollover_string("UI_NET_PLEASEENTERNAME");
            self.show_message_box("UI_GENERAL_ERROR", text, DialogPurpose::Notice);
            return;
        }
        match self.save_slot(n, Some(name)) {
            Ok(()) => {
                let said = self.localized_rollover_string("SPLOADSAVE_GAMESAVED");
                self.push_status_message(&said, GAME_MESSAGE_COLOR);
                self.close_save_page();
                self.escape_menu = None;
            }
            Err(e) => self.report_slot_error(n, &e),
        }
    }

    /// Saves the game as it is when a scene has been entered and nothing in it has happened
    /// yet.
    pub(crate) fn autosave(&mut self) {
        if !self.autosaves || self.script_runtime.is_none() {
            return;
        }
        match self.snapshot_slot(None) {
            Ok(save) => {
                self.saves.writing.start(&self.game_data, 0, &save);
                self.saves.loaded = Some(save);
            }
            Err(error) => tracing::warn!("no autosave: {error:#}"),
        }
    }
}
