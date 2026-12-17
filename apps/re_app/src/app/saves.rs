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
    confirm: bool,
    notice: String,
    pub(crate) loaded: Option<SaveGame>,
    pub(super) since: Option<Instant>,
}

impl SaveMenu {
    pub(super) fn refresh(
        &mut self,
        root: &Path,
        page: Page,
        layout: &UiLayout,
        strings: &BTreeMap<String, String>,
    ) {
        self.rows.clear();
        self.first = 0;
        self.selected = 0;
        self.confirm = false;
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
        self.confirm = false;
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

impl WindowShell {
    pub(super) fn activate_slot(&mut self, page: Page) {
        let Some(row) = self.saves.rows.get(self.saves.selected) else {
            return;
        };
        let n = row.number;
        if page == Page::Save && row.occupied && !self.saves.confirm {
            self.saves.confirm = true;
            self.saves.notice = self
                .localized_strings
                .get("ui_sploadsave_overwritesave")
                .cloned()
                .unwrap_or_else(|| "Press Save again to overwrite".into());
            return;
        }
        let result = if page == Page::Save {
            self.save_slot(n)
        } else {
            self.load_slot(n)
        };
        self.saves.confirm = false;
        match result {
            Ok(()) => {
                self.frontend_menu = None;
                self.frontend_menu_pressed_button = None;
                self.options.drag = None;
                if page == Page::Load {
                    self.escape_menu = None;
                }
            }
            Err(e) => {
                self.saves.notice = format!("SP{n} - {e}");
                self.console.runtime.print_error(format!("SP{n} {e:#}"));
                eprintln!("SP{n} {e:#}");
            }
        }
    }
}
