//! The shop: a left-hand pane with the store's goods, a box showing what is being bought or
//! sold with its price, and the buttons that settle it, shown beside the inventory.
//!
//! Everything sits on the 640x480 UI canvas, positions counted up from the bottom.

use crate::*;

/// A row of the store the player picked.
const SELECTED_ROW_COLOR: [f32; 4] = [1.0, 0.0, 0.0, 1.0];
/// The row under the pointer.
const POINTED_ROW_COLOR: [f32; 4] = [1.0, 1.0, 0.0, 1.0];
const AFFORDABLE_ROW_COLOR: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
/// A row that costs more than the player has.
const DEAR_ROW_COLOR: [f32; 4] = [148.0 / 255.0, 148.0 / 255.0, 148.0 / 255.0, 1.0];
/// The price of a thing the player cannot pay for.
const DEAR_PRICE_COLOR: [f32; 4] = [1.0, 0.0, 0.0, 1.0];

/// How a button of the shop looks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum BuySellButtonLook {
    /// It does nothing now.
    #[default]
    Greyed,
    /// It can be pressed: the pane's own art shows it.
    Ready,
    Pressed,
}

/// What the shop's pane shows this frame.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BuySellOverlayFrame {
    /// The store's name, in its box's own units.
    pub name_lines: Vec<MessageLogLine>,
    /// The price of the thing in the box, in its box's own units.
    pub price_lines: Vec<MessageLogLine>,
    /// The goods as scrolled, in the list's own units.
    pub lines: Vec<MessageLogLine>,
    /// The scroll bar's slider on the canvas.
    pub slider: [f32; 4],
    /// The icon of the thing in the box and the inventory cells it takes.
    pub shown_icon: Option<(String, [u32; 2])>,
    pub buy_button: BuySellButtonLook,
    pub sell_button: BuySellButtonLook,
    pub done_pressed: bool,
}

/// Where the shop's art and controls sit, read from its layout file.
#[derive(Debug, Clone, PartialEq)]
pub struct BuySellLayout {
    /// Art pieces of the pane in drawing order.
    pub pane: Vec<UiLayoutQuad>,
    pub list: [f32; 4],
    /// Gap between two goods.
    pub list_spacing: i32,
    pub scroll_bar: [f32; 4],
    pub slider_size: [f32; 2],
    pub slider: String,
    pub display_box: [f32; 4],
    pub price_box: [f32; 4],
    pub name_box: [f32; 4],
    pub buy_button: BuySellButtonArt,
    pub sell_button: BuySellButtonArt,
    pub done_button: BuySellButtonArt,
}

/// A button's place and the art for its looks; it has none of its own while it is ready.
#[derive(Debug, Clone, PartialEq)]
pub struct BuySellButtonArt {
    pub rect: [f32; 4],
    pub depressed: String,
    pub greyed: String,
}

impl BuySellButtonArt {
    fn new(rect: [f32; 4], depressed: &str, greyed: &str) -> Self {
        Self {
            rect,
            depressed: depressed.to_owned(),
            greyed: greyed.to_owned(),
        }
    }

    fn read(&mut self, file: &UiLayout, name: &str) {
        let Some(element) = file.element(name) else {
            return;
        };
        self.rect = element.rect;
        for (attribute, material) in [
            ("depressed", &mut self.depressed),
            ("greyed", &mut self.greyed),
        ] {
            if let Some(value) = element.attributes.get(attribute) {
                *material = value.clone();
            }
        }
    }
}

impl Default for BuySellLayout {
    fn default() -> Self {
        let piece = |material: &str, rect: [f32; 4]| UiLayoutQuad {
            material: material.to_owned(),
            rect,
        };
        Self {
            pane: vec![
                piece("buySellPane01", [0.0, 224.0, 256.0, 256.0]),
                piece("buySellPane02", [256.0, 224.0, 64.0, 256.0]),
                piece("buySellPane03", [0.0, 160.0, 256.0, 64.0]),
                piece("buySellPane04", [256.0, 160.0, 64.0, 64.0]),
                piece("buySellPane05", [0.0, 128.0, 256.0, 32.0]),
                piece("buySellPane06", [256.0, 128.0, 64.0, 32.0]),
                piece("CharacterPane07", [131.0, 120.0, 16.0, 8.0]),
            ],
            list: [39.0, 177.0, 162.0, 255.0],
            list_spacing: 1,
            scroll_bar: [203.0, 176.0, 8.0, 257.0],
            slider_size: [8.0, 8.0],
            slider: "StatusBarSlider".to_owned(),
            display_box: [224.0, 336.0, 54.0, 96.0],
            price_box: [224.0, 317.0, 53.0, 15.0],
            name_box: [82.0, 439.0, 151.0, 15.0],
            buy_button: BuySellButtonArt::new(
                [225.0, 251.0, 51.0, 29.0],
                "BuyButtonDep",
                "BuyButtonGrey",
            ),
            sell_button: BuySellButtonArt::new(
                [225.0, 213.0, 51.0, 24.0],
                "SellButtonDep",
                "SellButtonGrey",
            ),
            done_button: BuySellButtonArt::new([251.0, 155.0, 26.0, 15.0], "OKbuttonDep", ""),
        }
    }
}

impl BuySellLayout {
    /// The layout used before the layout file is read, or when it cannot be.
    pub fn fallback() -> &'static Self {
        static FALLBACK: std::sync::LazyLock<BuySellLayout> =
            std::sync::LazyLock::new(BuySellLayout::default);
        &FALLBACK
    }

    /// Reads the pane from its layout file; whatever the file lacks keeps its usual place.
    pub fn from_layout(file: &UiLayout) -> Self {
        let mut layout = Self::default();
        if !file.quads.is_empty() {
            layout.pane = file.quads.clone();
        }
        if let Some(element) = file.element("bsStoreList") {
            layout.list = element.rect;
            layout.list_spacing = item_spacing(element).unwrap_or(0);
        }
        if let Some(element) = file.element("bsScrollSlider") {
            layout.slider_size = [element.rect[2], element.rect[3]];
            if let Some(material) = element.attributes.get("bitmap") {
                layout.slider = material.clone();
            }
        }
        for (name, rect) in [
            ("bsScrollBar", &mut layout.scroll_bar),
            ("bsDisplayBox", &mut layout.display_box),
            ("bsValue", &mut layout.price_box),
            ("bsStoreName", &mut layout.name_box),
        ] {
            if let Some(element) = file.element(name) {
                *rect = element.rect;
            }
        }
        layout.buy_button.read(file, "bsBuyButton");
        layout.sell_button.read(file, "bsSellButton");
        layout.done_button.read(file, "bsDoneButton");
        layout
    }

    /// The slider with the goods pushed up by `scroll`.
    pub fn slider_rect(&self, page: &BuySellPage, scroll: i32) -> [f32; 4] {
        scroll_slider_rect(self.scroll_bar, self.slider_size, page.max_scroll, scroll)
    }

    /// The scroll that goes with the slider's foot at canvas height `slider_y`.
    pub fn scroll_at_slider(&self, page: &BuySellPage, slider_y: f32) -> i32 {
        scroll_at_slider_foot(self.scroll_bar, self.slider_size, page.max_scroll, slider_y)
    }

    /// What the point `[x, y]` on the canvas is over, with the goods pushed up by `scroll`.
    pub fn control_at(
        &self,
        page: &BuySellPage,
        scroll: i32,
        point: [f32; 2],
    ) -> Option<BuySellControl> {
        let over = |[x, y, width, height]: [f32; 4]| {
            point[0] >= x && point[0] < x + width && point[1] >= y && point[1] < y + height
        };
        let slider = self.slider_rect(page, scroll);
        for (rect, control) in [
            (self.buy_button.rect, BuySellControl::Buy),
            (self.sell_button.rect, BuySellControl::Sell),
            (self.done_button.rect, BuySellControl::Done),
            (self.display_box, BuySellControl::DisplayBox),
            (slider, BuySellControl::Slider),
        ] {
            if over(rect) {
                return Some(control);
            }
        }
        if over(self.scroll_bar) {
            return Some(if point[1] > slider[1] {
                BuySellControl::PageUp
            } else {
                BuySellControl::PageDown
            });
        }
        if over(self.list) {
            let height = (point[1] - self.list[1]) as i32 - scroll;
            return page
                .rows
                .iter()
                .position(|[bottom, top]| (*bottom..*top).contains(&height))
                .map(BuySellControl::Row);
        }
        None
    }
}

/// A part of the shop's pane the player can press or point at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BuySellControl {
    Buy,
    Sell,
    Done,
    /// The box showing what is being bought or sold.
    DisplayBox,
    /// One of the goods, counted from the top of the list.
    Row(usize),
    Slider,
    /// The scroll bar above the slider.
    PageUp,
    /// The scroll bar under the slider.
    PageDown,
}

/// The store's goods laid out down the list, before any scrolling.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BuySellPage {
    lines: Vec<(usize, MessageLogLine)>,
    /// Foot and top of every row above the list's foot.
    rows: Vec<[i32; 2]>,
    /// How far the goods can be pushed up.
    pub max_scroll: i32,
}

impl BuySellPage {
    /// Lays out the `goods`, each a description with its price and whether the player can pay
    /// for it.
    pub fn new(
        goods: &[(String, bool)],
        layout: &BuySellLayout,
        font: &RolloverBitmapFont,
    ) -> Self {
        let paragraphs = goods
            .iter()
            .map(|(text, affordable)| {
                let color = if *affordable {
                    AFFORDABLE_ROW_COLOR
                } else {
                    DEAR_ROW_COLOR
                };
                (text.clone(), color)
            })
            .collect::<Vec<_>>();
        let (lines, max_scroll) =
            lay_out_text_box(&paragraphs, layout.list, layout.list_spacing, font);
        let line_height = font.nominal_height as i32;
        let mut top = layout.list[3] as i32;
        let mut rows = Vec::with_capacity(goods.len());
        let mut row_lines = Vec::with_capacity(lines.len());
        let mut lines = lines.into_iter();
        for (row, (text, _)) in goods.iter().enumerate() {
            let count = message_log_wrap(text, layout.list[2] as i32, font).len();
            row_lines.extend(lines.by_ref().take(count).map(|line| (row, line)));
            let bottom = top - line_height * count as i32;
            rows.push([bottom, top]);
            top = bottom - layout.list_spacing;
        }
        Self {
            lines: row_lines,
            rows,
            max_scroll,
        }
    }

    /// The scroll that brings row `row` to the top of the list, as far as the goods go.
    pub fn scroll_to_row(&self, row: usize, list_height: f32) -> i32 {
        self.rows.get(row).map_or(0, |[_, top]| {
            (list_height as i32 - top).clamp(0, self.max_scroll)
        })
    }

    /// The lines pushed up by `scroll` that show in a list `list_height` tall, the picked and
    /// the pointed-at row in their own colours.
    pub fn visible_lines(
        &self,
        scroll: i32,
        list_height: f32,
        selected: Option<usize>,
        pointed: Option<usize>,
        font: &RolloverBitmapFont,
    ) -> Vec<MessageLogLine> {
        let scroll = scroll.clamp(0, self.max_scroll) as f32;
        self.lines
            .iter()
            .map(|(row, line)| MessageLogLine {
                baseline: line.baseline + scroll,
                color: if Some(*row) == selected {
                    SELECTED_ROW_COLOR
                } else if Some(*row) == pointed {
                    POINTED_ROW_COLOR
                } else {
                    line.color
                },
                ..line.clone()
            })
            .filter(|line| {
                line.baseline < list_height && line.baseline + font.nominal_height as f32 >= 0.0
            })
            .collect()
    }
}

/// The store's name centred in its box.
pub fn buy_sell_name_lines(
    name: &str,
    layout: &BuySellLayout,
    font: &RolloverBitmapFont,
) -> Vec<MessageLogLine> {
    centred_text_box(name, CONVERSATION_CHOICE_COLOR, layout.name_box, font)
}

/// A price centred in its box, in red when the player cannot pay it.
pub fn buy_sell_price_lines(
    price: i32,
    affordable: bool,
    layout: &BuySellLayout,
    font: &RolloverBitmapFont,
) -> Vec<MessageLogLine> {
    let color = if affordable {
        CONVERSATION_CHOICE_COLOR
    } else {
        DEAR_PRICE_COLOR
    };
    centred_text_box(&price.to_string(), color, layout.price_box, font)
}

/// The shop's art; `pane` holds an image for every art piece of the layout.
#[derive(Debug, Clone, PartialEq)]
pub struct BuySellSkinAssets {
    pub layout: BuySellLayout,
    pub pane: Vec<RolloverTextureAsset>,
    pub slider: RolloverTextureAsset,
    pub buy_depressed: RolloverTextureAsset,
    pub buy_greyed: RolloverTextureAsset,
    pub sell_depressed: RolloverTextureAsset,
    pub sell_greyed: RolloverTextureAsset,
    pub done_depressed: RolloverTextureAsset,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A font 12 high whose every glyph is 6 wide.
    fn font() -> RolloverBitmapFont {
        RolloverBitmapFont {
            nominal_height: 12,
            bitmap_width: 1,
            bitmap_height: 1,
            glyphs: [RolloverBitmapGlyph {
                advance: 6,
                ..RolloverBitmapGlyph::default()
            }; 256],
            bitmap: vec![0],
        }
    }

    fn goods(count: usize) -> Vec<(String, bool)> {
        (0..count)
            .map(|index| (format!("Sword {index} (10)"), index != 1))
            .collect()
    }

    #[test]
    fn goods_run_down_the_list_and_are_found_under_the_pointer() {
        let (font, layout) = (font(), BuySellLayout::default());
        let page = BuySellPage::new(&goods(3), &layout, &font);
        assert_eq!(page.rows, vec![[243, 255], [230, 242], [217, 229]]);
        let at = |point| layout.control_at(&page, 0, point);
        // The list starts 177 above the canvas's foot.
        assert_eq!(at([50.0, 425.0]), Some(BuySellControl::Row(0)));
        assert_eq!(at([50.0, 410.0]), Some(BuySellControl::Row(1)));
        assert_eq!(at([50.0, 200.0]), None);
        assert_eq!(at([230.0, 255.0]), Some(BuySellControl::Buy));
        assert_eq!(at([230.0, 220.0]), Some(BuySellControl::Sell));
        assert_eq!(at([255.0, 160.0]), Some(BuySellControl::Done));
        assert_eq!(at([250.0, 400.0]), Some(BuySellControl::DisplayBox));
    }

    #[test]
    fn rows_show_what_is_picked_pointed_at_and_too_dear() {
        let (font, layout) = (font(), BuySellLayout::default());
        let page = BuySellPage::new(&goods(4), &layout, &font);
        let colors = page
            .visible_lines(0, layout.list[3], Some(0), Some(2), &font)
            .iter()
            .map(|line| line.color)
            .collect::<Vec<_>>();
        assert_eq!(
            colors,
            vec![
                SELECTED_ROW_COLOR,
                DEAR_ROW_COLOR,
                POINTED_ROW_COLOR,
                AFFORDABLE_ROW_COLOR
            ]
        );
    }

    #[test]
    fn a_long_list_scrolls_to_a_row() {
        let (font, layout) = (font(), BuySellLayout::default());
        let page = BuySellPage::new(&goods(40), &layout, &font);
        assert_eq!(page.scroll_to_row(0, layout.list[3]), 0);
        assert_eq!(page.scroll_to_row(2, layout.list[3]), 26);
        assert_eq!(page.scroll_to_row(39, layout.list[3]), page.max_scroll);
        let at = layout.control_at(&page, 26, [50.0, 425.0]);
        assert_eq!(at, Some(BuySellControl::Row(2)));
        assert_eq!(layout.slider_rect(&page, 0)[1], 425.0);
        assert_eq!(layout.slider_rect(&page, page.max_scroll)[1], 176.0);
    }
}
