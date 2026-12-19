//! Game UI model: what each pane shows and where its controls are.
//!
//! Frames describe pane contents; the `*_rect` / `*_at` functions are the
//! single source of truth for control placement and hit-testing, shared by
//! input handling and by `re_render`, which draws the frames.

mod advancement;
mod buy_sell;
mod character;
mod console;
mod conversation;
mod dialog_box;
mod disciplines;
mod escape_menu;
mod frontend_menu;
mod inventory;
mod layout;
mod map;
mod message_log;
mod nui_layout;
mod quest;
mod read_text;
mod rollover;
mod status_bar;
#[cfg(test)]
mod tests;
mod touch;
mod vault;

pub use advancement::*;
pub use buy_sell::*;
pub use character::*;
pub use console::*;
pub use conversation::*;
pub use dialog_box::*;
pub use disciplines::*;
pub use escape_menu::*;
pub use frontend_menu::*;
pub use inventory::*;
pub use layout::*;
pub use map::*;
pub use message_log::*;
pub use nui_layout::*;
pub use quest::*;
pub use read_text::*;
pub use rollover::*;
pub use status_bar::*;
pub use touch::*;
pub use vault::*;
