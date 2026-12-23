//! Bottom status bar: party, disciplines, quick-use belt and pane buttons.

use crate::read_text::{scroll_at_slider_foot, scroll_slider_rect};
use crate::*;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct StatusBarOverlayFrame {
    pub inventory_checked: bool,
    pub character_checked: bool,
    pub discipline_checked: bool,
    pub quest_checked: bool,
    pub quest_flash_visible: bool,
    pub map_pressed: bool,
    pub party_mode: Option<i32>,
    pub regroup_pressed: bool,
    pub party_rows: Vec<StatusBarPartyOverlayRow>,
    pub discipline_slots: Vec<StatusBarDisciplineOverlaySlot>,
    pub current_discipline: Option<StatusBarDisciplineOverlaySlot>,
    pub quick_use_items: Vec<InventoryOverlayItem>,
    /// The party's heads are drawn in the strip along the bottom of the bar.
    pub heads_visible: bool,
    /// Lines of the message box, placed inside its rectangle.
    pub messages: Vec<MessageLogLine>,
    /// The message box's scroll slider on the canvas.
    pub message_slider: [f32; 4],
}

/// The name among the discipline icons of the bigger one of `icon`.
pub fn big_discipline_icon(icon: &str) -> String {
    format!("{icon}_L")
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StatusBarDisciplineOverlaySlot {
    pub slot: i32,
    pub name: String,
    pub level: i32,
    pub icon: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StatusBarPartyOverlayRow {
    pub selected: bool,
    pub party_active: bool,
    pub uses_mana_and_faith: bool,
    pub health: i32,
    pub max_health: i32,
    pub resource: i32,
    pub max_resource: i32,
    pub secondary: i32,
    pub max_secondary: i32,
}

/// The bar's layout and art; `pane` holds an image for every art piece of the layout.
#[derive(Debug, Clone, PartialEq)]
pub struct StatusBarSkinAssets {
    pub layout: StatusBarLayout,
    pub pane: Vec<RolloverTextureAsset>,
    pub inventory_checked: RolloverTextureAsset,
    pub character_checked: RolloverTextureAsset,
    pub discipline_checked: RolloverTextureAsset,
    pub quest_checked: RolloverTextureAsset,
    pub quest_flash: RolloverTextureAsset,
    pub map_depressed: RolloverTextureAsset,
    pub attack_checked: RolloverTextureAsset,
    pub neutral_checked: RolloverTextureAsset,
    pub defense_checked: RolloverTextureAsset,
    pub regroup_depressed: RolloverTextureAsset,
    pub message_slider: RolloverTextureAsset,
    pub party_textures: Vec<(String, RolloverTextureAsset)>,
    pub discipline_icons: Vec<(String, RolloverTextureAsset)>,
}

/// Where the status bar's art and controls sit on the 640x480 UI canvas, read from its layout
/// file. Party indicators are laid out for the first party member; the others follow 80 units
/// apart, centred under the screen.
#[derive(Debug, Clone, PartialEq)]
pub struct StatusBarLayout {
    /// Art pieces of the bar in drawing order.
    pub pane: Vec<UiLayoutQuad>,
    pub inventory_button: [f32; 4],
    pub character_button: [f32; 4],
    pub quest_button: [f32; 4],
    pub discipline_button: [f32; 4],
    pub map_button: [f32; 4],
    /// Attack, neutral and defense party mode buttons.
    pub party_modes: [[f32; 4]; 3],
    pub regroup_button: [f32; 4],
    /// The quick-use belt and its number of columns.
    pub quick_use: [f32; 4],
    pub quick_use_columns: u32,
    pub discipline_slots: [[f32; 4]; 6],
    pub current_discipline: [f32; 4],
    pub party_indicator: [f32; 4],
    pub party_hotspot: [f32; 4],
    pub party_checkbox: [f32; 4],
    /// Health, then blood or mana, then frenzy or faith bars.
    pub party_bars: [[f32; 4]; 3],
    /// The message box and how many messages it keeps.
    pub message_box: [f32; 4],
    pub message_limit: usize,
    /// The bar that scrolls the message box, and the size of its slider.
    pub message_scroll_bar: [f32; 4],
    pub message_slider_size: [f32; 2],
}

/// A part of the message box's scroll bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusBarScrollControl {
    Slider,
    /// The bar above the slider.
    PageUp,
    /// The bar under the slider.
    PageDown,
}

impl Default for StatusBarLayout {
    fn default() -> Self {
        Self {
            pane: Vec::new(),
            inventory_button: [129.0, 84.0, 26.0, 32.0],
            character_button: [99.0, 84.0, 26.0, 32.0],
            quest_button: [99.0, 47.0, 26.0, 32.0],
            discipline_button: [129.0, 47.0, 26.0, 32.0],
            map_button: [114.0, 10.0, 26.0, 32.0],
            party_modes: [
                [65.0, 82.0, 26.0, 32.0],
                [36.0, 81.0, 26.0, 32.0],
                [7.0, 82.0, 26.0, 32.0],
            ],
            regroup_button: [29.0, 19.0, 40.0, 48.0],
            quick_use: [496.0, 84.0, 135.0, 32.0],
            quick_use_columns: 5,
            discipline_slots: [
                [547.0, 42.0, 27.0, 32.0],
                [577.0, 42.0, 27.0, 32.0],
                [607.0, 42.0, 27.0, 32.0],
                [547.0, 7.0, 27.0, 32.0],
                [577.0, 7.0, 27.0, 32.0],
                [607.0, 7.0, 27.0, 32.0],
            ],
            current_discipline: [495.0, 19.0, 40.0, 48.0],
            party_indicator: [164.0, 2.0, 66.0, 11.0],
            party_hotspot: [164.0, 4.0, 64.0, 70.0],
            party_checkbox: [223.0, 4.0, 5.0, 7.0],
            party_bars: [
                [169.0, 9.0, 52.0, 3.0],
                [169.0, 6.0, 52.0, 3.0],
                [169.0, 3.0, 52.0, 3.0],
            ],
            message_box: [164.0, 94.0, 308.0, 41.0],
            message_limit: MESSAGE_LOG_DEFAULT_LIMIT,
            message_scroll_bar: [474.0, 93.0, 8.0, 42.0],
            message_slider_size: [8.0, 8.0],
        }
    }
}

/// The strip along the bottom of the bar the party's heads are drawn in, on the canvas.
pub const STATUS_BAR_HEADS_RECT: [f32; 4] = [160.0, 2.0, 320.0, 88.0];

/// The heads strip on a `width` x `height` screen, in whole pixels.
pub fn status_bar_heads_screen_rect(width: u32, height: u32) -> [f32; 4] {
    let [x, y, w, h] = ui_screen_rect(width as f32, height as f32, STATUS_BAR_HEADS_RECT);
    [x.round(), y.round(), w.round(), h.round()]
}

/// Spacing between party members' indicators.
const PARTY_SLOT_SPACING: f32 = 80.0;

fn rect_contains(rect: [f32; 4], point: [f32; 2]) -> bool {
    point[0] >= rect[0]
        && point[1] >= rect[1]
        && point[0] < rect[0] + rect[2]
        && point[1] < rect[1] + rect[3]
}

impl StatusBarLayout {
    /// The layout used before the layout file is read, or when it cannot be.
    pub fn fallback() -> &'static Self {
        static FALLBACK: std::sync::LazyLock<StatusBarLayout> =
            std::sync::LazyLock::new(StatusBarLayout::default);
        &FALLBACK
    }

    /// Reads the bar from its layout file; controls the file lacks keep their usual place.
    pub fn from_layout(layout: &UiLayout) -> Self {
        let mut bar = Self {
            pane: layout.quads.clone(),
            ..Self::default()
        };
        let take = |target: &mut [f32; 4], name: &str| {
            if let Some(rect) = layout.element_rect(name) {
                *target = rect;
            }
        };
        take(&mut bar.inventory_button, "sbInventoryButton");
        take(&mut bar.character_button, "sbCharacterButton");
        take(&mut bar.quest_button, "sbQuestButton");
        take(&mut bar.discipline_button, "sbDisciplineButton");
        take(&mut bar.map_button, "sbMapButton");
        take(&mut bar.party_modes[0], "sbAttackRadio");
        take(&mut bar.party_modes[1], "sbNeutralRadio");
        take(&mut bar.party_modes[2], "sbDefenseRadio");
        take(&mut bar.regroup_button, "sbRegroupButton");
        take(&mut bar.quick_use, "sbQuickuse");
        for (slot, rect) in bar.discipline_slots.iter_mut().enumerate() {
            take(rect, &format!("sbDiscipline{slot}"));
        }
        take(&mut bar.current_discipline, "sbCurrentDiscipline");
        take(&mut bar.party_indicator, "statusIndicators0");
        take(&mut bar.party_hotspot, "statusHotspot0");
        take(&mut bar.party_checkbox, "statusParty0");
        take(&mut bar.party_bars[0], "statusHealth0");
        take(&mut bar.party_bars[1], "statusBlood0");
        take(&mut bar.party_bars[2], "statusFrenzy0");
        take(&mut bar.message_box, "sbTextbox");
        take(&mut bar.message_scroll_bar, "sbScrollBar");
        if let Some([_, _, width, height]) = layout.element_rect("sbScrollSlider") {
            bar.message_slider_size = [width, height];
        }
        if let Some(limit) = layout
            .element("sbTextbox")
            .and_then(|element| element.attributes.get("maxitems"))
            .and_then(|limit| limit.trim().parse().ok())
            .filter(|limit| *limit > 0)
        {
            bar.message_limit = limit;
        }
        if let Some(columns) = layout
            .element("sbQuickuse")
            .and_then(|element| element.attributes.get("gridsize"))
            .and_then(|size| size.split(',').next())
            .and_then(|columns| columns.trim().parse().ok())
            .filter(|columns| *columns > 0)
        {
            bar.quick_use_columns = columns;
        }
        bar
    }

    /// The message box's slider on the canvas with the messages pushed up by `scroll` of
    /// `max_scroll`; at the bar's foot at the newest or when all of them fit.
    pub fn message_slider_rect(&self, max_scroll: i32, scroll: i32) -> [f32; 4] {
        scroll_slider_rect(
            self.message_scroll_bar,
            self.message_slider_size,
            max_scroll,
            scroll,
        )
    }

    /// The scroll that goes with the slider's foot at canvas height `slider_y`.
    pub fn message_scroll_at_slider(&self, max_scroll: i32, slider_y: f32) -> i32 {
        scroll_at_slider_foot(
            self.message_scroll_bar,
            self.message_slider_size,
            max_scroll,
            slider_y,
        )
    }

    /// The part of the message box's scroll bar at canvas point `point`.
    pub fn message_scroll_control_at(
        &self,
        max_scroll: i32,
        scroll: i32,
        point: [f32; 2],
    ) -> Option<StatusBarScrollControl> {
        let slider = self.message_slider_rect(max_scroll, scroll);
        if rect_contains(slider, point) {
            Some(StatusBarScrollControl::Slider)
        } else if rect_contains(self.message_scroll_bar, point) {
            Some(if point[1] > slider[1] {
                StatusBarScrollControl::PageUp
            } else {
                StatusBarScrollControl::PageDown
            })
        } else {
            None
        }
    }

    fn screen(width: u32, height: u32, rect: [f32; 4]) -> [f32; 4] {
        ui_screen_rect(width as f32, height as f32, rect)
    }

    pub fn inventory_button_rect(&self, width: u32, height: u32) -> [f32; 4] {
        Self::screen(width, height, self.inventory_button)
    }

    pub fn character_button_rect(&self, width: u32, height: u32) -> [f32; 4] {
        Self::screen(width, height, self.character_button)
    }

    pub fn quest_button_rect(&self, width: u32, height: u32) -> [f32; 4] {
        Self::screen(width, height, self.quest_button)
    }

    pub fn discipline_button_rect(&self, width: u32, height: u32) -> [f32; 4] {
        Self::screen(width, height, self.discipline_button)
    }

    pub fn map_button_rect(&self, width: u32, height: u32) -> [f32; 4] {
        Self::screen(width, height, self.map_button)
    }

    pub fn regroup_button_rect(&self, width: u32, height: u32) -> [f32; 4] {
        Self::screen(width, height, self.regroup_button)
    }

    pub fn current_discipline_rect(&self, width: u32, height: u32) -> [f32; 4] {
        Self::screen(width, height, self.current_discipline)
    }

    /// Party mode 0 attacks, 1 is neutral and 2 defends.
    pub fn party_mode_button_rect(&self, width: u32, height: u32, mode: i32) -> Option<[f32; 4]> {
        let rect = *self.party_modes.get(usize::try_from(mode).ok()?)?;
        Some(Self::screen(width, height, rect))
    }

    pub fn party_mode_button_at(&self, width: u32, height: u32, point: [f32; 2]) -> Option<i32> {
        (0..=2).find(|&mode| {
            self.party_mode_button_rect(width, height, mode)
                .is_some_and(|rect| rect_contains(rect, point))
        })
    }

    pub fn discipline_slot_rect(&self, width: u32, height: u32, slot: i32) -> Option<[f32; 4]> {
        let rect = *self.discipline_slots.get(usize::try_from(slot).ok()?)?;
        Some(Self::screen(width, height, rect))
    }

    pub fn discipline_slot_at(&self, width: u32, height: u32, point: [f32; 2]) -> Option<i32> {
        (0..self.discipline_slots.len() as i32).find(|&slot| {
            self.discipline_slot_rect(width, height, slot)
                .is_some_and(|rect| rect_contains(rect, point))
        })
    }

    /// Whether `point` is on the bar's art, the heads strip included; the bar takes clicks
    /// there instead of the world under it.
    pub fn covers(&self, width: u32, height: u32, point: [f32; 2]) -> bool {
        self.pane
            .iter()
            .any(|quad| rect_contains(Self::screen(width, height, quad.rect), point))
    }

    /// One cell of the quick-use belt.
    pub fn quick_use_slot_rect(&self, width: u32, height: u32, slot: u32) -> Option<[f32; 4]> {
        if slot >= self.quick_use_columns {
            return None;
        }
        let [x, y, w, h] = self.quick_use;
        let cell = (w / self.quick_use_columns as f32).floor();
        Some(Self::screen(
            width,
            height,
            [x + slot as f32 * cell, y, cell, h],
        ))
    }

    pub fn quick_use_slot_at(&self, width: u32, height: u32, point: [f32; 2]) -> Option<u32> {
        (0..self.quick_use_columns).find(|&slot| {
            self.quick_use_slot_rect(width, height, slot)
                .is_some_and(|rect| rect_contains(rect, point))
        })
    }

    /// How far a party member's indicator sits from where the layout file puts the first one.
    pub fn party_slot_offset(&self, party_count: usize, slot: usize) -> Option<f32> {
        let party_count = party_count.min(4);
        if party_count == 0 || slot >= party_count {
            return None;
        }
        let first_x = 320.0
            - self.party_indicator[2] * 0.5
            - party_count.saturating_sub(1) as f32 * PARTY_SLOT_SPACING * 0.5;
        Some(first_x + slot as f32 * PARTY_SLOT_SPACING - self.party_indicator[0])
    }

    /// A layout rectangle of the first party member moved to member `slot`, on the canvas.
    pub fn party_canvas_rect(
        &self,
        rect: [f32; 4],
        party_count: usize,
        slot: usize,
    ) -> Option<[f32; 4]> {
        let offset = self.party_slot_offset(party_count, slot)?;
        Some([rect[0] + offset, rect[1], rect[2], rect[3]])
    }

    pub fn party_checkbox_rect(
        &self,
        width: u32,
        height: u32,
        party_count: usize,
        slot: usize,
    ) -> Option<[f32; 4]> {
        let rect = self.party_canvas_rect(self.party_checkbox, party_count, slot)?;
        Some(Self::screen(width, height, rect))
    }

    pub fn party_checkbox_slot_at(
        &self,
        width: u32,
        height: u32,
        party_count: usize,
        point: [f32; 2],
    ) -> Option<usize> {
        (0..party_count.min(4)).find(|&slot| {
            self.party_checkbox_rect(width, height, party_count, slot)
                .is_some_and(|rect| rect_contains(rect, point))
        })
    }

    pub fn party_hotspot_rect(
        &self,
        width: u32,
        height: u32,
        party_count: usize,
        slot: usize,
    ) -> Option<[f32; 4]> {
        let rect = self.party_canvas_rect(self.party_hotspot, party_count, slot)?;
        Some(Self::screen(width, height, rect))
    }

    pub fn party_hotspot_slot_at(
        &self,
        width: u32,
        height: u32,
        party_count: usize,
        point: [f32; 2],
    ) -> Option<usize> {
        (0..party_count.min(4)).find(|&slot| {
            self.party_hotspot_rect(width, height, party_count, slot)
                .is_some_and(|rect| rect_contains(rect, point))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\
name=statusBarSP
pos=0,0
quad mat=StatusBarSP_01 pos=0,0 size=256,128
quad mat=widescreen_black_256x128 pos=-256,0 size=256,128
element checkbox name=sbInventoryButton flags=0x02 pos=130,84 size=26,32
element icongrid name=sbQuickuse pos=496,84 size=120,32 gridsize=4,1 flags=0x02
element disciplineslot name=sbDiscipline5 pos=600,7 size=27,32 flags=0x02
element imagearray name=statusIndicators0 flags=0x08 size=66,11 pos=170,2
element static name=statusParty0 flags=0x08 size=5,7 pos=229,4
";

    #[test]
    fn layout_file_moves_the_controls_it_names() {
        let bar = StatusBarLayout::from_layout(&UiLayout::from_nui(&re_formats::parse_nui(
            SAMPLE.as_bytes(),
        )));
        assert_eq!(bar.pane.len(), 2);
        assert_eq!(bar.pane[1].rect, [-256.0, 0.0, 256.0, 128.0]);
        assert_eq!(bar.inventory_button, [130.0, 84.0, 26.0, 32.0]);
        assert_eq!(bar.quick_use_columns, 4);
        assert_eq!(
            bar.quick_use_slot_rect(640, 480, 3),
            Some([586.0, 364.0, 30.0, 32.0])
        );
        assert_eq!(bar.quick_use_slot_rect(640, 480, 4), None);
        assert_eq!(bar.discipline_slots[5], [600.0, 7.0, 27.0, 32.0]);
        // Controls the file leaves out keep their usual place.
        assert_eq!(bar.map_button, StatusBarLayout::default().map_button);
        // Party members are centred under the screen from where the file puts the first one.
        assert_eq!(bar.party_slot_offset(1, 0), Some(320.0 - 33.0 - 170.0));
        assert_eq!(
            bar.party_checkbox_rect(640, 480, 2, 1),
            Some([229.0 + 320.0 - 33.0 - 40.0 + 80.0 - 170.0, 469.0, 5.0, 7.0])
        );
    }

    #[test]
    fn bar_covers_its_art_and_nothing_above_it() {
        let bar = StatusBarLayout::from_layout(&UiLayout::from_nui(&re_formats::parse_nui(
            SAMPLE.as_bytes(),
        )));
        // The first piece spans canvas 0..256 across and the bottom 128 rows of the screen.
        assert!(bar.covers(640, 480, [10.0, 470.0]));
        assert!(bar.covers(640, 480, [255.0, 353.0]));
        assert!(!bar.covers(640, 480, [10.0, 351.0]));
        assert!(!bar.covers(640, 480, [300.0, 470.0]));
        // The widescreen piece to the left of the canvas shows on a wider screen.
        assert!(bar.covers(1280, 480, [200.0, 470.0]));
    }
}
