//! Developer console overlay: lines, layout and text fitting.

use crate::*;

pub const FONT_COLUMNS: usize = 5;

pub const FONT_ROWS: usize = 7;

pub const GLYPH_ADVANCE: f32 = 6.0;

pub const CONSOLE_FONT_SCALE: f32 = 2.0;

pub const CONSOLE_MARGIN: f32 = 12.0;

pub const CONSOLE_LINE_HEIGHT: f32 = 18.0;

pub const CONSOLE_INPUT_EXTRA_HEIGHT: f32 = 7.0;

pub const MAX_VISIBLE_OUTPUT_LINES: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsoleOverlayLineKind {
    Normal,
    Debug,
    Error,
    Exception,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsoleOverlayLine {
    pub kind: ConsoleOverlayLineKind,
    pub text: String,
}

/// How the game runs, told in an upper corner of the screen.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PerformanceOverlayFrame {
    pub rows: Vec<Vec<String>>,
    /// The longest texts that the columns usually have.
    pub widest: &'static [&'static str],
    /// In the left corner instead of the right one.
    pub left: bool,
    /// How much of the top of the screen something else takes, in pixels.
    pub below: f32,
    /// The size of the letters in pixels.
    pub letter_size: f32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ConsoleOverlayFrame {
    pub performance: PerformanceOverlayFrame,
    pub skin: Option<std::sync::Arc<ConsoleSkin>>,
    pub active: bool,
    pub input: String,
    pub output: Vec<ConsoleOverlayLine>,
    /// The console as it is for the fingers, in the letters of the phone. It takes the place
    /// of the usual one.
    pub finger_console: Vec<TouchShape>,
    pub touch: TouchOverlayFrame,
    pub rollover: Option<RolloverOverlayFrame>,
    pub rollover_large: Option<RolloverLargeOverlayFrame>,
    /// How far the hovered thing's description (and its box) has faded out, from 0, fully
    /// shown, to 1, gone. It covers the status bar's messages as much as it shows.
    pub rollover_faded: f32,
    /// The same for the large description.
    pub rollover_large_faded: f32,
    /// How far right and up the two descriptions lie from their place over the status bar, on
    /// the UI canvas, when the bar is not there to be a ground for them.
    pub rollover_shift: Option<[f32; 2]>,
    pub advancement: Option<AdvancementOverlayFrame>,
    pub character: Option<CharacterOverlayFrame>,
    pub discipline: Option<DisciplineOverlayFrame>,
    pub read_text: Option<ReadTextOverlayFrame>,
    pub buy_sell: Option<BuySellOverlayFrame>,
    pub conversation: Option<ConversationOverlayFrame>,
    pub quest: Option<QuestOverlayFrame>,
    pub inventory: Option<InventoryOverlayFrame>,
    pub held_inventory_item: Option<InventoryHeldOverlayItem>,
    pub map: Option<MapOverlayFrame>,
    pub status_bar: Option<StatusBarOverlayFrame>,
    pub frontend_menu: Option<FrontendMenuOverlayFrame>,
    pub scene_title: Option<SceneTitleOverlayFrame>,
    pub game_over: Option<GameOverOverlayFrame>,
    pub escape_menu: Option<EscapeMenuOverlayFrame>,
    /// Panels over everything else, the last on top.
    pub panels: Vec<UiPanelFrame>,
    pub ui_scale: Option<f32>,
    /// How much bigger than usual the panes beside the world are; they grow down and to the
    /// sides from the middle of the screen's top. Anything under 1 leaves them as they are.
    pub pane_zoom: f32,
}

impl ConsoleOverlayFrame {
    /// The height of the screen the panes are laid out for.
    pub fn pane_height(&self, height: u32) -> u32 {
        pane_height(height, self.pane_zoom)
    }
}

/// The height of the screen that panes `zoom` times bigger than usual are laid out for: a
/// canvas that hangs from the top of the screen grows with its height.
pub fn pane_height(height: u32, zoom: f32) -> u32 {
    if zoom > 1.0 {
        (height as f32 * zoom).round() as u32
    } else {
        height
    }
}

/// The words a lost game ends with.
#[derive(Debug, Clone, PartialEq)]
pub struct GameOverOverlayFrame {
    /// The lines from the top down, all starting at the left edge.
    pub lines: Vec<String>,
    /// The lower left corner of their box, from that of the 640x480 canvas.
    pub place: [f32; 2],
    /// How many lines the box has room for; the first is at its top.
    pub room: usize,
    /// Opacity from 0 to 1 while the words appear.
    pub alpha: f32,
}

/// The title a scene shows at the top of the screen as it starts.
#[derive(Debug, Clone, PartialEq)]
pub struct SceneTitleOverlayFrame {
    pub text: String,
    /// Opacity from 0 to 1 while the title fades in and out.
    pub alpha: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct ConsoleOverlayLayout {
    pub margin: f32,
    pub font_scale: f32,
    pub line_height: f32,
    pub input_rect: [f32; 4],
    pub panel_height: f32,
    pub visible_lines: usize,
    pub max_chars: usize,
}

pub fn console_line_color(kind: ConsoleOverlayLineKind) -> [f32; 4] {
    match kind {
        ConsoleOverlayLineKind::Normal => [0.92, 0.94, 0.92, 1.0],
        ConsoleOverlayLineKind::Debug => [0.58, 0.78, 1.0, 1.0],
        ConsoleOverlayLineKind::Error => [1.0, 0.45, 0.33, 1.0],
        ConsoleOverlayLineKind::Exception => [1.0, 0.36, 0.82, 1.0],
    }
}

pub fn wrap_overlay_line(line: &str, max_chars: usize) -> Vec<String> {
    if line.is_empty() {
        return vec![String::new()];
    }
    let max_chars = max_chars.max(1);
    let mut out = Vec::new();
    let mut current = String::new();
    for word in line.split_whitespace() {
        let extra = usize::from(!current.is_empty());
        if !current.is_empty() && current.chars().count() + extra + word.chars().count() > max_chars
        {
            out.push(std::mem::take(&mut current));
        }
        if !current.is_empty() {
            current.push(' ');
        }
        if word.chars().count() <= max_chars {
            current.push_str(word);
            continue;
        }
        for ch in word.chars() {
            if current.chars().count() >= max_chars {
                out.push(std::mem::take(&mut current));
            }
            current.push(ch);
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

pub fn console_overlay_input_rect(
    width: u32,
    height: u32,
    output_len: usize,
    ui_scale: Option<f32>,
) -> [f32; 4] {
    let width = width.max(1) as f32;
    let height = height.max(1) as f32;
    console_overlay_layout(width, height, output_len, ui_scale).input_rect
}

pub fn console_overlay_layout(
    width: f32,
    height: f32,
    output_len: usize,
    ui_scale: Option<f32>,
) -> ConsoleOverlayLayout {
    let scale = ui_scale.unwrap_or(1.0).clamp(1.0, 3.0);
    let margin = CONSOLE_MARGIN * scale;
    let font_scale = CONSOLE_FONT_SCALE * scale;
    let line_height = CONSOLE_LINE_HEIGHT * scale;
    let input_height = (CONSOLE_LINE_HEIGHT + CONSOLE_INPUT_EXTRA_HEIGHT) * scale;
    let max_panel_ratio = if scale > 1.05 { 0.62 } else { 0.48 };
    let max_panel_height = (height * max_panel_ratio).max(input_height + line_height);
    let max_visible_lines = ((max_panel_height - margin - input_height) / line_height)
        .floor()
        .clamp(2.0, MAX_VISIBLE_OUTPUT_LINES as f32) as usize;
    let visible_lines = output_len.min(max_visible_lines);
    let panel_height = (margin + line_height * visible_lines as f32 + input_height)
        .min(max_panel_height)
        .max(input_height + line_height);
    let input_rect = [0.0, panel_height - input_height, width, input_height];
    ConsoleOverlayLayout {
        margin,
        font_scale,
        line_height,
        input_rect,
        panel_height,
        visible_lines,
        max_chars: max_console_chars(width, margin, font_scale),
    }
}

pub fn max_console_chars(width: f32, margin: f32, font_scale: f32) -> usize {
    ((width - margin * 2.0) / (GLYPH_ADVANCE * font_scale))
        .floor()
        .max(8.0) as usize
}

pub fn truncate_console_line(text: &str, max_chars: usize) -> String {
    let count = text.chars().count();
    if count <= max_chars {
        return text.to_owned();
    }
    text.chars()
        .take(max_chars.saturating_sub(3))
        .chain("...".chars())
        .collect()
}

#[derive(Clone, Debug, PartialEq)]
pub struct ConsoleSkin {
    pub edit: [f32; 4],
    pub background: Vec<([f32; 4], [f32; 4])>,
}
