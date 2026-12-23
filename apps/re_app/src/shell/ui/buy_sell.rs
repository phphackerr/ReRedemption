//! The shop: a store's goods in a pane beside the inventory, and buying and selling there.

use super::*;
use re_ui::{BuySellButtonLook, BuySellControl};

/// The gap between two goods in the list when they are picked with a finger.
const FINGER_SPACING: i32 = 10;

/// A shop while its pane is open.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct WindowBuySellState {
    pub(crate) source_session_index: usize,
    shopper_guid: i32,
    name: String,
    pub(crate) rows: Vec<WindowShopRow>,
    scroll: i32,
    /// The row last picked in the list.
    pub(crate) selected: Option<usize>,
    /// What lies in the box to be bought or sold.
    pub(crate) shown: Option<WindowShopItem>,
    pressed: Option<BuySellControl>,
    slider_grip: f32,
}

/// One of the goods on sale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WindowShopRow {
    row_index: usize,
    pub(crate) template_name: String,
    /// Its description and price, as the list shows it.
    pub(crate) label: String,
    pub(crate) price: i32,
    pub(crate) affordable: bool,
    icon: Option<String>,
    cells: [u32; 2],
}

/// The thing in the shop's box.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum WindowShopItem {
    /// The goods of this row, to be bought.
    Goods(usize),
    /// A thing of the player's, to be sold.
    Offer {
        item_guid: i32,
        price: i32,
        icon: String,
        cells: [u32; 2],
    },
}

impl WindowShell {
    fn buy_sell_layout(&self) -> &re_ui::BuySellLayout {
        match self.buy_sell_skin.as_ref() {
            Some(skin) => &skin.layout,
            None => re_ui::BuySellLayout::fallback(),
        }
    }

    /// Opens the store a script runs beside the inventory, closing the other panes.
    pub(crate) fn open_buy_sell(&mut self, source_session_index: usize) {
        let open = self
            .script_runtime
            .as_ref()
            .is_some_and(|runtime| runtime.active_buy_sell_view(source_session_index).is_some());
        if self.buy_sell.is_some() || !open {
            return;
        }
        self.close_status_bar_panes();
        self.discipline_pane.pressed_control = None;
        self.discipline_pane.drag_discipline_name = None;
        self.map = None;
        self.map_button_pressed = false;
        self.inventory_open = true;
        self.buy_sell = Some(WindowBuySellState {
            source_session_index,
            ..WindowBuySellState::default()
        });
        self.refill_buy_sell();
        self.desktop_input.keys.clear();
        self.desktop_input.pointer.looking = false;
        self.release_touches();
    }

    /// Puts the shop's pane away with the inventory opened for it.
    pub(crate) fn hide_buy_sell(&mut self) -> bool {
        if self.buy_sell.take().is_none() {
            return false;
        }
        self.inventory_open = false;
        self.inventory_drag_item_guid = None;
        self.inventory_drag_cell_offset = None;
        true
    }

    /// Ends the shopping: the store's script hears of it when it asked to.
    pub(crate) fn close_buy_sell(&mut self, aborted: bool) {
        if !self.hide_buy_sell() {
            return;
        }
        if let Some(runtime) = self.script_runtime.as_mut()
            && let Some((outcome, invocations, effects)) = runtime.close_active_buy_sell(aborted)
        {
            self.console.runtime.print(format!(
                "buysell_close script={} aborted={} feedback={} invocations={}",
                outcome.script_guid, outcome.aborted, outcome.feedback_requested, invocations,
            ));
            self.apply_window_script_effects("buysell_close", effects);
        }
        self.desktop_input.keys.clear();
        self.desktop_input.pointer.looking = false;
        self.release_touches();
    }

    /// Lists the goods the store has left, priced for whoever shops, and picks the first.
    fn refill_buy_sell(&mut self) {
        let Some(session) = self.buy_sell.as_ref().map(|shop| shop.source_session_index) else {
            return;
        };
        let Some(view) = self
            .script_runtime
            .as_ref()
            .and_then(|runtime| runtime.active_buy_sell_view(session))
        else {
            return;
        };
        let rows = view
            .rows
            .into_iter()
            .map(|row| {
                let name = self.template_item_name(&row.template_name);
                WindowShopRow {
                    label: format!("{name} ({})", row.price),
                    row_index: row.row_index,
                    template_name: row.template_name,
                    affordable: row.price <= view.gold,
                    price: row.price,
                    icon: row.icon,
                    cells: row.cells,
                }
            })
            .collect();
        let name = view
            .description
            .map(|key| self.localized_rollover_string(&key))
            .unwrap_or_default();
        if let Some(shop) = &mut self.buy_sell {
            shop.shopper_guid = view.shopper_guid;
            shop.name = name;
            shop.rows = rows;
            shop.scroll = 0;
        }
        self.pick_shop_row(0);
    }

    /// When another of the party takes over, the store deals with them.
    pub(crate) fn sync_buy_sell_shopper(&mut self) {
        let Some(shop) = &self.buy_sell else {
            return;
        };
        let (session, shopper_guid) = (shop.source_session_index, shop.shopper_guid);
        let Some(runtime) = self.script_runtime.as_mut() else {
            return;
        };
        let player_guid = runtime.current_player_guid();
        if player_guid != 0 && player_guid != shopper_guid {
            runtime.set_active_buy_sell_shopper(session, player_guid);
            self.refill_buy_sell();
        }
    }

    /// The name a thing of the template goes by in a store.
    fn template_item_name(&mut self, template_name: &str) -> String {
        self.render_build_cache
            .thing_template_metadata(&self.provider, template_name)
            .ok()
            .flatten()
            .and_then(|metadata| {
                game_fixed_string(&metadata.item_custom_name_key)
                    .or_else(|| game_fixed_string(&metadata.display_name_key))
            })
            .map_or_else(
                || template_name.to_owned(),
                |key| self.localized_rollover_string(&key),
            )
    }

    /// Puts the goods of row `row` in the box and brings the row to the top of the list, as far
    /// as the goods go.
    fn pick_shop_row(&mut self, row: usize) {
        let page = self.buy_sell_page().unwrap_or_default();
        let scroll = page.scroll_to_row(row, self.buy_sell_layout().list[3]);
        if let Some(shop) = &mut self.buy_sell {
            let there = row < shop.rows.len();
            shop.selected = there.then_some(row);
            shop.shown = there.then_some(WindowShopItem::Goods(row));
            shop.scroll = scroll;
        }
    }

    /// The goods laid out in the list; none without the list's font.
    fn buy_sell_page(&self) -> Option<re_ui::BuySellPage> {
        let shop = self.buy_sell.as_ref()?;
        let goods = shop
            .rows
            .iter()
            .map(|row| (row.label.clone(), row.affordable))
            .collect::<Vec<_>>();
        let mut layout = self.buy_sell_layout().clone();
        if self.hands.led_by == LedBy::Fingers {
            layout.list_spacing = layout.list_spacing.max(FINGER_SPACING);
        }
        Some(re_ui::BuySellPage::new(
            &goods,
            &layout,
            self.status_bar_font.as_ref()?,
        ))
    }

    /// Whether canvas point `point` is over the list of the goods.
    pub(crate) fn goods_at(&self, point: [f32; 2]) -> bool {
        point_in_rect(point, self.buy_sell_layout().list)
    }

    /// What the shop's pane shows this frame.
    pub(crate) fn buy_sell_overlay_frame(&self) -> Option<re_ui::BuySellOverlayFrame> {
        let shop = self.buy_sell.as_ref()?;
        let layout = self.buy_sell_layout();
        let page = self.buy_sell_page().unwrap_or_default();
        let pointed = self.buy_sell_control_under_cursor();
        let look = |control| {
            if !shop.can_press(control) {
                BuySellButtonLook::Greyed
            } else if shop.pressed == Some(control) && pointed == Some(control) {
                BuySellButtonLook::Pressed
            } else {
                BuySellButtonLook::Ready
            }
        };
        let (shown_icon, price) = match &shop.shown {
            Some(WindowShopItem::Goods(row)) => {
                let row = &shop.rows[*row];
                let icon = row.icon.clone().map(|icon| (icon, row.cells));
                (icon, Some((row.price, row.affordable)))
            }
            Some(WindowShopItem::Offer {
                price, icon, cells, ..
            }) => (Some((icon.clone(), *cells)), Some((*price, true))),
            None => (None, None),
        };
        let pointed_row = match pointed {
            Some(BuySellControl::Row(row)) => Some(row),
            _ => None,
        };
        let mut frame = re_ui::BuySellOverlayFrame {
            slider: layout.slider_rect(&page, shop.scroll),
            shown_icon,
            buy_button: look(BuySellControl::Buy),
            sell_button: look(BuySellControl::Sell),
            done_pressed: look(BuySellControl::Done) == BuySellButtonLook::Pressed,
            ..re_ui::BuySellOverlayFrame::default()
        };
        if let Some(font) = self.status_bar_font.as_ref() {
            frame.name_lines = re_ui::buy_sell_name_lines(&shop.name, layout, font);
            frame.price_lines = price.map_or_else(Vec::new, |(price, affordable)| {
                re_ui::buy_sell_price_lines(price, affordable, layout, font)
            });
            frame.lines = page.visible_lines(
                shop.scroll,
                layout.list[3],
                shop.selected,
                pointed_row,
                font,
            );
        }
        Some(frame)
    }

    fn buy_sell_control_at(&self, point: [f32; 2]) -> Option<BuySellControl> {
        let scroll = self.buy_sell.as_ref()?.scroll;
        let page = self.buy_sell_page().unwrap_or_default();
        self.buy_sell_layout().control_at(&page, scroll, point)
    }

    /// Tells the button or the row of goods at a point of the canvas. The goods are laid out
    /// once for all the points.
    pub(crate) fn shop_places(&self) -> impl Fn([f32; 2]) -> Option<BuySellControl> + '_ {
        let page = self.buy_sell_page().unwrap_or_default();
        let scroll = self.buy_sell.as_ref().map_or(0, |shop| shop.scroll);
        move |point| {
            let control = self.buy_sell_layout().control_at(&page, scroll, point)?;
            matches!(
                control,
                BuySellControl::Buy
                    | BuySellControl::Sell
                    | BuySellControl::Done
                    | BuySellControl::Row(_)
            )
            .then_some(control)
        }
    }

    fn buy_sell_control_under_cursor(&self) -> Option<BuySellControl> {
        self.buy_sell_control_at(self.cursor_on_pane_canvas()?)
    }

    /// Pushes the goods up by `by` more, as far as they go.
    pub(crate) fn scroll_buy_sell(&mut self, by: i32) {
        let max_scroll = self.buy_sell_page().map_or(0, |page| page.max_scroll);
        if let Some(shop) = &mut self.buy_sell {
            shop.scroll = (shop.scroll + by).clamp(0, max_scroll);
        }
    }

    /// Presses what lies at canvas point `point` of the shop's pane: a row is picked and the
    /// scroll bar turns a page at once, the buttons act when they are let go.
    pub(crate) fn press_buy_sell(&mut self, point: [f32; 2]) {
        let control = self.buy_sell_control_at(point);
        let page_height = self.buy_sell_layout().list[3] as i32;
        let Some(shop) = &mut self.buy_sell else {
            return;
        };
        shop.pressed = control.filter(|control| shop.can_press(*control));
        match shop.pressed {
            Some(BuySellControl::Buy | BuySellControl::Sell | BuySellControl::Done) => {
                let _ = self.consume_ui_foley_rng("buttondepress");
            }
            Some(BuySellControl::Row(row)) => {
                shop.selected = Some(row);
                shop.shown = Some(WindowShopItem::Goods(row));
                let _ = self.consume_ui_foley_rng("listselectchanged");
            }
            Some(BuySellControl::Slider) => {
                let scroll = shop.scroll;
                let page = self.buy_sell_page().unwrap_or_default();
                let slider = self.buy_sell_layout().slider_rect(&page, scroll);
                if let Some(shop) = &mut self.buy_sell {
                    shop.slider_grip = point[1] - slider[1];
                }
            }
            Some(BuySellControl::PageUp) => self.scroll_buy_sell(-page_height),
            Some(BuySellControl::PageDown) => self.scroll_buy_sell(page_height),
            Some(BuySellControl::DisplayBox) | None => {}
        }
    }

    /// Lets go of what was pressed in the shop's pane at canvas point `point`. Returns `false`
    /// when nothing was.
    pub(crate) fn release_buy_sell(&mut self, point: Option<[f32; 2]>) -> bool {
        let Some(pressed) = self.buy_sell.as_mut().and_then(|shop| shop.pressed.take()) else {
            return false;
        };
        if point.and_then(|point| self.buy_sell_control_at(point)) == Some(pressed) {
            if matches!(
                pressed,
                BuySellControl::Buy | BuySellControl::Sell | BuySellControl::Done
            ) {
                let _ = self.consume_ui_foley_rng("buttonrelease");
            }
            match pressed {
                BuySellControl::Buy => self.buy_shown_goods(),
                BuySellControl::Sell => self.sell_shown_item(),
                BuySellControl::Done => self.close_buy_sell(false),
                _ => {}
            }
        }
        if let Some(window) = &self.window {
            window.request_redraw();
        }
        true
    }

    /// The goods follow the slider while the cursor holds it.
    pub(crate) fn drag_buy_sell_slider(&mut self) {
        let Some(grip) = self
            .buy_sell
            .as_ref()
            .filter(|shop| shop.pressed == Some(BuySellControl::Slider))
            .map(|shop| shop.slider_grip)
        else {
            return;
        };
        let (Some(point), Some(page)) = (self.cursor_on_pane_canvas(), self.buy_sell_page()) else {
            return;
        };
        let scroll = self
            .buy_sell_layout()
            .scroll_at_slider(&page, point[1] - grip);
        if let Some(shop) = &mut self.buy_sell {
            shop.scroll = scroll;
        }
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    /// Puts the player's `item_guid` in the box to be sold, if the store deals in such things.
    pub(crate) fn offer_item_for_sale(&mut self, item_guid: i32) {
        let Some(session) = self.buy_sell.as_ref().map(|shop| shop.source_session_index) else {
            return;
        };
        let price = self
            .script_runtime
            .as_ref()
            .and_then(|runtime| runtime.active_buy_sell_offer(session, item_guid));
        let item = self
            .shown_inventory_items()
            .into_iter()
            .find(|item| item.item_guid == item_guid);
        let (Some(price), Some(item)) = (price, item) else {
            self.refuse_order();
            return;
        };
        if let Some(shop) = &mut self.buy_sell {
            shop.shown = Some(WindowShopItem::Offer {
                item_guid,
                price,
                icon: item.icon,
                cells: [item.grid_width.max(1), item.grid_height.max(1)],
            });
        }
    }

    /// The player's thing under `point` on the screen.
    fn inventory_item_at(&self, point: [f32; 2]) -> Option<i32> {
        let (width, height) = self.pane_surface_size()?;
        self.shown_inventory_items()
            .into_iter()
            .rev()
            .find(|item| {
                re_ui::inventory_overlay_item_rect(width, height, item)
                    .is_some_and(|rect| point_in_rect(point, rect))
            })
            .map(|item| item.item_guid)
    }

    /// A press at `point` on the screen while a shop is open. Returns `false` when it is not
    /// the shop's: it may put the thing in the player's hand down.
    pub(crate) fn press_shop_at(&mut self, point: [f32; 2]) -> bool {
        let (true, Some((width, height))) = (self.buy_sell.is_some(), self.pane_surface_size())
        else {
            return false;
        };
        let canvas_point = re_ui::ui_canvas_point(width as f32, height as f32, point);
        if self.current_player_holds_item() && !self.point_over_left_pane(point) {
            return false;
        }
        if let Some(item_guid) = self.inventory_item_at(point) {
            self.offer_item_for_sale(item_guid);
        } else {
            self.press_buy_sell(canvas_point);
        }
        if let Some(window) = &self.window {
            window.request_redraw();
        }
        true
    }

    /// Buys the goods in the box. What is left of them stays picked; when they are gone the box
    /// is empty.
    fn buy_shown_goods(&mut self) {
        let Some(shop) = &self.buy_sell else {
            return;
        };
        let Some(WindowShopItem::Goods(row)) = shop.shown else {
            return;
        };
        let row_index = shop.rows[row].row_index;
        if self.buy_shop_row(row_index) {
            self.refill_buy_sell_in_place();
        }
    }

    /// Lists the goods anew after a deal, leaving the list where the player scrolled it and the
    /// same goods picked, if any of them are left.
    pub(crate) fn refill_buy_sell_in_place(&mut self) {
        let Some(shop) = &self.buy_sell else {
            return;
        };
        let scroll = shop.scroll;
        let picked = shop.selected.map(|row| shop.rows[row].row_index);
        self.refill_buy_sell();
        if let Some(shop) = &mut self.buy_sell {
            shop.selected =
                picked.and_then(|picked| shop.rows.iter().position(|row| row.row_index == picked));
            shop.shown = shop.selected.map(WindowShopItem::Goods);
            shop.scroll = 0;
        }
        self.scroll_buy_sell(scroll);
    }

    fn buy_shop_row(&mut self, row_index: usize) -> bool {
        let Some((session, shopper_guid)) = self
            .buy_sell
            .as_ref()
            .map(|shop| (shop.source_session_index, shop.shopper_guid))
        else {
            return false;
        };
        let Some(runtime) = self.script_runtime.as_mut() else {
            return false;
        };
        let chronicle_info_flags = runtime.buy_sell_chronicle_info_flags(session);
        match runtime.buy_active_buy_sell_row(session, row_index) {
            Ok((outcome, effects)) => {
                let _ = self.consume_ui_foley_rng(ui_foley_mode_name(11).unwrap());
                self.console.runtime.print(format!(
                    "buysell_buy item={} price={} remaining_stock={}",
                    outcome.item_guid, outcome.price, outcome.remaining_stock,
                ));
                self.apply_window_script_effects("buysell_buy", effects);
                return true;
            }
            Err(re_game::RuntimePurchaseFailure::InsufficientGold) => {
                self.console.runtime.print("buysell_buy insufficient_gold");
                let _ = self.consume_thing_foley_rng(shopper_guid, CANNOT_AFFORD_FOLEY_MODE);
                let _ = self.consume_ui_foley_rng(buy_sell_insufficient_gold_ui_foley_mode(
                    chronicle_info_flags,
                ));
            }
            Err(re_game::RuntimePurchaseFailure::InventoryFull) => {
                self.console.runtime.print("buysell_buy inventory_full");
                let _ = self.consume_ui_foley_rng(ui_foley_mode_name(11).unwrap());
                let _ = self.consume_thing_foley_rng(shopper_guid, INVENTORY_FULL_FOLEY_MODE);
            }
            Err(re_game::RuntimePurchaseFailure::Invalid) => {
                self.console.runtime.print("buysell_buy rejected");
            }
        }
        false
    }

    /// Sells the player's thing in the box.
    fn sell_shown_item(&mut self) {
        let Some(shop) = &self.buy_sell else {
            return;
        };
        let Some(WindowShopItem::Offer { item_guid, .. }) = shop.shown else {
            return;
        };
        let session = shop.source_session_index;
        let Some(runtime) = self.script_runtime.as_mut() else {
            return;
        };
        let chronicle_info_flags = runtime.buy_sell_chronicle_info_flags(session);
        let Some((outcome, effects)) = runtime.sell_active_buy_sell_item(session, item_guid) else {
            self.console.runtime.print("buysell_sell rejected");
            return;
        };
        let _ = self.consume_ui_foley_rng(buy_sell_success_ui_foley_mode(chronicle_info_flags));
        self.console.runtime.print(format!(
            "buysell_sell item={} price={}",
            outcome.item_guid, outcome.price,
        ));
        self.apply_window_script_effects("buysell_sell", effects);
        self.refill_buy_sell_in_place();
    }

    /// The player's thing in the box, while the pointer is over it.
    pub(crate) fn pointed_shop_offer(&self) -> Option<i32> {
        match self.buy_sell.as_ref()?.shown {
            Some(WindowShopItem::Offer { item_guid, .. })
                if self.buy_sell_control_under_cursor() == Some(BuySellControl::DisplayBox) =>
            {
                Some(item_guid)
            }
            _ => None,
        }
    }

    /// Describes the goods under the pointer, in the list or in the box, and the buttons.
    pub(crate) fn shop_rollover(&mut self) -> Option<WindowRolloverDescription> {
        let shop = self.buy_sell.as_ref()?;
        let row = match self.buy_sell_control_under_cursor()? {
            BuySellControl::Row(row) => row,
            BuySellControl::DisplayBox => match shop.shown {
                Some(WindowShopItem::Goods(row)) => row,
                _ => return None,
            },
            control @ (BuySellControl::Buy | BuySellControl::Sell) => {
                let key = if control == BuySellControl::Buy {
                    "UI_BUYSELL_BUYHINT"
                } else {
                    "UI_BUYSELL_SELLHINT"
                };
                return Some(WindowRolloverDescription {
                    text: self.localized_rollover_string(key),
                    argb: 0xffff_ffff,
                    large_lines: Vec::new(),
                });
            }
            _ => return None,
        };
        let template_name = shop.rows.get(row)?.template_name.clone();
        self.template_rollover(&template_name)
    }
}

impl WindowBuySellState {
    /// Whether a press on `control` does anything now.
    fn can_press(&self, control: BuySellControl) -> bool {
        match control {
            BuySellControl::Buy => matches!(
                self.shown,
                Some(WindowShopItem::Goods(row)) if self.rows[row].affordable
            ),
            BuySellControl::Sell => matches!(self.shown, Some(WindowShopItem::Offer { .. })),
            BuySellControl::DisplayBox => false,
            _ => true,
        }
    }
}
