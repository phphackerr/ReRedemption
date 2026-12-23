//! What is under a finger in an open window: a list, which goes along with the finger that
//! slides over it, or a thing to press, which need not be hit exactly.

use super::*;

/// How far from a finger something to press is still meant by it, in units.
const MEANT_WITHIN: f32 = 24.0;
/// How fast a list let go of comes to rest: the part of its speed that it loses in a second.
const GLIDE_SLOWS: f32 = 4.0;
/// A list slower than this rests, in units a second.
const GLIDE_ENDS: f32 = 25.0;
/// A finger that has rested so long before it was lifted does not throw the list.
const THROWN_WITHIN: Duration = Duration::from_millis(60);

/// Something longer than the place it is shown in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FingerList {
    Console,
    Dialog,
    Book,
    /// The goods of a shop.
    Goods,
    /// The list on a page of the menus.
    Page(WindowFrontendMenu),
    Messages,
    DisciplineRows,
    DisciplineTabs,
    AdvancementRows,
    AdvancementTabs,
}

impl FingerList {
    /// The part of a finger's way that goes along the list.
    fn along(self, [right, down]: [f32; 2]) -> f32 {
        match self {
            Self::DisciplineTabs | Self::AdvancementTabs => right,
            _ => down,
        }
    }
}

/// A list led by a finger, or gliding on after it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Swipe {
    list: FingerList,
    /// What the list has not followed yet, in pixels.
    rest: f32,
    /// In pixels a second.
    speed: f32,
    at: Instant,
    glides: bool,
    /// The finger came down to stop the list, and chooses nothing in it.
    stopped: bool,
}

/// A thing to press: where a finger means it, and where it is pressed.
struct Meant {
    area: [f32; 4],
    spot: [f32; 2],
}

fn middle([x, y, width, height]: [f32; 4]) -> [f32; 2] {
    [x + width * 0.5, y + height * 0.5]
}

/// The point of a rectangle nearest to `point`, no nearer than `edge` to its edges.
fn nearest_in([x, y, width, height]: [f32; 4], point: [f32; 2], edge: f32) -> [f32; 2] {
    let inside = |at: f32, from: f32, side: f32| {
        let edge = (side * 0.5).min(edge);
        at.clamp(from + edge, from + side - edge)
    };
    [inside(point[0], x, width), inside(point[1], y, height)]
}

fn distance(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// The rectangle around all of `rects`.
fn around(rects: impl Iterator<Item = [f32; 4]>) -> Option<[f32; 4]> {
    rects.reduce(|[ax, ay, aw, ah], [bx, by, bw, bh]| {
        let [x, y] = [ax.min(bx), ay.min(by)];
        [x, y, (ax + aw).max(bx + bw) - x, (ay + ah).max(by + bh) - y]
    })
}

/// What a finger at `at` means among `places`: the one it is on, or else the nearest one within
/// `reach`.
fn meant_spot(places: &[Meant], at: [f32; 2], reach: f32) -> [f32; 2] {
    let away = |place: &Meant| {
        (
            distance(nearest_in(place.area, at, 0.0), at),
            distance(place.spot, at),
        )
    };
    places
        .iter()
        .map(|place| (away(place), place.spot))
        .filter(|((away, _), _)| *away <= reach)
        .min_by(|((a, a_spot), _), ((b, b_spot), _)| a.total_cmp(b).then(a_spot.total_cmp(b_spot)))
        .map_or(at, |(_, spot)| spot)
}

impl WindowShell {
    /// The list under a finger at `at`.
    pub(super) fn list_under(&self, at: [f32; 2]) -> Option<FingerList> {
        let (width, height) = self.surface_size()?;
        let canvas = re_ui::ui_canvas_point(width as f32, height as f32, at);
        if self.console.active {
            let places = self.console_places()?;
            return point_in_rect(at, places.lines).then_some(FingerList::Console);
        }
        if self.dialog.is_some() {
            return self.dialog_slides_at(canvas).then_some(FingerList::Dialog);
        }
        if let Some(page) = self.frontend_menu {
            return self
                .frontend_list_at(page, canvas)
                .then_some(FingerList::Page(page));
        }
        if self.escape_menu.is_some() {
            return None;
        }
        if self.read_text.is_some() {
            return self.read_text_slides_at(canvas).then_some(FingerList::Book);
        }
        if self.conversation_ui_open || self.conversation_choices.is_some() || self.map.is_some() {
            return None;
        }
        let over = |rects: [Option<[f32; 4]>; 5]| {
            around(rects.into_iter().flatten()).is_some_and(|rect| point_in_rect(at, rect))
        };
        const PLACES: [usize; 5] = [0, 1, 2, 3, 4];
        if self.advancement.is_some() {
            let scale = self.console_ui_scale(width, height);
            if over(PLACES.map(|row| self.advancement_discipline_area(row).map(|area| area.0))) {
                return Some(FingerList::AdvancementRows);
            }
            let tab = |slot| re_ui::advancement_overlay_group_tab_rect(width, height, scale, slot);
            return over(PLACES.map(tab)).then_some(FingerList::AdvancementTabs);
        }
        if self.script_camera_holds_input() || self.current_player_holds_item() {
            return None;
        }
        if self.message_log_slides_at(canvas) {
            return Some(FingerList::Messages);
        }
        let (width, height) = self.pane_surface_size()?;
        let canvas = re_ui::ui_canvas_point(width as f32, height as f32, at);
        if self.buy_sell.is_some() {
            return self.goods_at(canvas).then_some(FingerList::Goods);
        }
        if !self.discipline_open {
            return None;
        }
        let tab = |slot| re_ui::discipline_overlay_tab_rect(width, height, slot);
        if over(PLACES.map(tab)) {
            return Some(FingerList::DisciplineTabs);
        }
        // The icons themselves are pulled to their buttons.
        let row = |row| re_ui::discipline_overlay_row_rect(width, height, row);
        let pulled = self.discipline_pane_row_at_point(at, width, height);
        (over(PLACES.map(row)) && pulled.is_none()).then_some(FingerList::DisciplineRows)
    }

    /// How far a finger goes for the next line of `list`, in pixels.
    fn list_step(&self, list: FingerList) -> f32 {
        let (width, height) = self.surface_size().unwrap_or((640, 480));
        let (pane_width, pane_height) = self.pane_surface_size().unwrap_or((width, height));
        let scale = self.console_ui_scale(width, height);
        let apart = |axis: usize, place: &dyn Fn(usize) -> Option<[f32; 4]>| {
            let (first, second) = place(0).zip(place(1))?;
            Some((first[axis] - second[axis]).abs())
        };
        let step = match list {
            FingerList::Console => self.console_row_height(),
            FingerList::Dialog | FingerList::Book | FingerList::Messages => {
                Some(height as f32 / 480.0)
            }
            FingerList::Goods => Some(pane_height as f32 / 480.0),
            FingerList::Page(page) => {
                Some(self.frontend_list_row_height(page) * height as f32 / 480.0)
            }
            FingerList::DisciplineRows => apart(1, &|row| {
                re_ui::discipline_overlay_row_rect(pane_width, pane_height, row)
            }),
            FingerList::DisciplineTabs => apart(0, &|slot| {
                re_ui::discipline_overlay_tab_rect(pane_width, pane_height, slot)
            }),
            FingerList::AdvancementRows => apart(1, &|row| {
                re_ui::advancement_overlay_discipline_row_rect(width, height, scale, row)
            }),
            FingerList::AdvancementTabs => apart(0, &|slot| {
                re_ui::advancement_overlay_group_tab_rect(width, height, scale, slot)
            }),
        };
        step.unwrap_or(1.0).max(0.25)
    }

    /// Shows what comes `lines` further down `list`, or up it.
    fn slide_list(&mut self, list: FingerList, lines: i32) {
        match list {
            FingerList::Console => self.scroll_finger_console(-lines),
            FingerList::Dialog => self.scroll_dialog(lines),
            FingerList::Book => self.scroll_read_text(lines),
            FingerList::Goods => self.scroll_buy_sell(lines),
            FingerList::Page(page) => self.scroll_options(page, -lines as f32),
            FingerList::Messages => self.slide_message_log(lines),
            FingerList::DisciplineRows => self.scroll_discipline_pane_rows(lines),
            FingerList::DisciplineTabs => self.scroll_discipline_pane_tabs(lines),
            FingerList::AdvancementRows => self.scroll_script_advancement_discipline_rows(lines),
            FingerList::AdvancementTabs => self.scroll_script_advancement_discipline_tabs(lines),
        }
    }

    /// A finger comes down on `list`.
    pub(super) fn touch_list(&mut self, list: FingerList) {
        let stopped = self
            .hands
            .swipe
            .is_some_and(|swipe| swipe.glides && swipe.list == list);
        self.hands.swipe = Some(Swipe {
            list,
            rest: 0.0,
            speed: 0.0,
            at: Instant::now(),
            glides: false,
            stopped,
        });
    }

    /// The finger on a list has gone on by so many pixels.
    pub(super) fn swipe_list(&mut self, by: [f32; 2]) {
        let Some(swipe) = &mut self.hands.swipe else {
            return;
        };
        let along = swipe.list.along(by);
        let passed = swipe.at.elapsed().as_secs_f32().max(0.004);
        swipe.at = Instant::now();
        swipe.speed += (along / passed - swipe.speed) * (passed / 0.04).min(1.0);
        self.hands.considered = None;
        // Nothing is pointed to by a finger that slides.
        self.desktop_input.pointer.last_cursor = None;
        self.follow_swipe(along);
    }

    fn follow_swipe(&mut self, along: f32) {
        let Some(list) = self.hands.swipe.map(|swipe| swipe.list) else {
            return;
        };
        let step = self.list_step(list);
        let Some(swipe) = &mut self.hands.swipe else {
            return;
        };
        swipe.rest += along;
        let lines = (swipe.rest / step).trunc();
        swipe.rest -= lines * step;
        if lines != 0.0 {
            self.slide_list(list, -lines as i32);
        }
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    /// The finger is lifted off a list it has slid over.
    pub(super) fn throw_list(&mut self) {
        if let Some(swipe) = &mut self.hands.swipe {
            swipe.glides = swipe.at.elapsed() < THROWN_WITHIN;
            swipe.at = Instant::now();
        }
    }

    /// Whether the finger that taps a list means something in it.
    pub(super) fn tap_chooses(&mut self) -> bool {
        !self.hands.swipe.take().is_some_and(|swipe| swipe.stopped)
    }

    /// Takes a list that was thrown further on.
    pub(super) fn advance_swipe(&mut self, unit: f32) {
        let Some(swipe) = self.hands.swipe.as_mut().filter(|swipe| swipe.glides) else {
            return;
        };
        let passed = swipe.at.elapsed().as_secs_f32().min(0.1);
        swipe.at = Instant::now();
        let along = swipe.speed * passed;
        swipe.speed *= (-GLIDE_SLOWS * passed).exp();
        if swipe.speed.abs() < GLIDE_ENDS * unit {
            self.hands.swipe = None;
            return;
        }
        self.follow_swipe(along);
    }

    /// The part of the screen that stands for a characteristic to raise, and its button.
    fn advancement_stat_area(&self, row: usize) -> Option<([f32; 4], [f32; 2])> {
        /// Where the names begin and the numbers end on the canvas.
        const ROW: [f32; 2] = [2.0, 160.0];
        const STATUS_ROW: [f32; 2] = [32.0, 288.0];
        let (width, height) = self.surface_size()?;
        let scale = self.console_ui_scale(width, height);
        let button = re_ui::advancement_overlay_stat_row_rect(width, height, scale, row)?;
        let [left, right] = if row == 6 { STATUS_ROW } else { ROW };
        let [x, _, w, _] =
            re_ui::ui_screen_rect(width as f32, height as f32, [left, 0.0, right - left, 1.0]);
        Some(([x, button[1], w, button[3]], middle(button)))
    }

    /// The part of the screen that stands for a discipline to raise, and its button.
    fn advancement_discipline_area(&self, row: usize) -> Option<([f32; 4], [f32; 2])> {
        /// Where the dots of its level end on the canvas.
        const RIGHT: f32 = 606.0;
        let (width, height) = self.surface_size()?;
        let scale = self.console_ui_scale(width, height);
        let slot = re_ui::advancement_overlay_discipline_slot_rect(width, height, scale, row)?;
        let button = re_ui::advancement_overlay_discipline_row_rect(width, height, scale, row)?;
        let [right, ..] =
            re_ui::ui_screen_rect(width as f32, height as f32, [RIGHT, 0.0, 1.0, 1.0]);
        let from = slot[0] + slot[2];
        Some(([from, button[1], right - from, button[3]], middle(button)))
    }

    /// The part of the screen of what the finger has chosen to raise.
    pub(super) fn considered_area(&self) -> Option<[f32; 4]> {
        use re_ui::AdvancementPressedControl as Control;
        self.advancement.as_ref()?;
        let area = match self.hands.considered? {
            Control::Stat(row) => self.advancement_stat_area(row),
            Control::Discipline(row) => self.advancement_discipline_area(row),
            _ => None,
        };
        area.map(|(area, _)| area)
    }

    /// Where a finger at `at` presses: a finger is thicker than most of what the windows have.
    pub(super) fn meant_by_finger(&self, layout: &TouchLayout, at: [f32; 2]) -> [f32; 2] {
        if self.console.active
            || self.conversation_ui_open && !self.menu_over_play()
            || self.current_player_holds_item()
            || !self.window_takes_touches() && self.inventory_grid_cell_at(at).is_some()
        {
            return at;
        }
        let places = self.places_to_press();
        // Some of their edges are only known roughly.
        let edge = layout.height / 480.0 * 5.0;
        let mut meant = places
            .iter()
            .map(|&area| Meant {
                area,
                spot: nearest_in(area, at, edge),
            })
            .collect::<Vec<_>>();
        let nothing_over = self.dialog.is_none() && self.frontend_menu.is_none();
        if self.advancement.is_some() && nothing_over {
            const STATS: usize = 10;
            const ROWS: usize = 5;
            let stats = (0..STATS).filter_map(|row| self.advancement_stat_area(row));
            let disciplines = (0..ROWS).filter_map(|row| self.advancement_discipline_area(row));
            meant.extend(
                stats
                    .chain(disciplines)
                    .filter(|(_, spot)| places.iter().any(|&place| point_in_rect(*spot, place)))
                    .map(|(area, spot)| Meant { area, spot }),
            );
        }
        if let Some(page) = self.frontend_menu.filter(|_| self.dialog.is_none()) {
            let boxes = self.frontend_check_boxes(page);
            meant.extend(boxes.into_iter().map(|(area, check_box)| Meant {
                area,
                spot: middle(check_box),
            }));
        }
        meant_spot(&meant, at, layout.unit * MEANT_WITHIN)
    }

    /// Whether a menu lies over the play.
    fn menu_over_play(&self) -> bool {
        self.dialog.is_some() || self.frontend_menu.is_some() || self.escape_menu.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_finger_means_the_nearest_thing_within_its_reach() {
        let button = [100.0, 100.0, 20.0, 20.0];
        let places = [
            Meant {
                area: button,
                spot: [110.0, 110.0],
            },
            // The words before a box to check stand for it.
            Meant {
                area: [0.0, 200.0, 200.0, 20.0],
                spot: [190.0, 210.0],
            },
        ];
        assert_eq!(meant_spot(&places, [105.0, 95.0], 30.0), [110.0, 110.0]);
        assert_eq!(meant_spot(&places, [10.0, 205.0], 30.0), [190.0, 210.0]);
        assert_eq!(meant_spot(&places, [105.0, 160.0], 30.0), [105.0, 160.0]);
        assert_eq!(nearest_in(button, [90.0, 110.0], 1.0), [101.0, 110.0]);
    }
}
