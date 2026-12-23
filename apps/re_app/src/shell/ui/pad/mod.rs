//! The gamepad: it leads the player over the world, and a pointer over whatever is open.

use super::*;
use crate::app::hotkeys::StatusBarPane;
use re_input::{PadAct, PadButton, PadChange, PadInputState};

mod places;
mod source;

pub(crate) use source::PadSource;

/// How fast the camera turns and tilts with the stick all the way out, in radians a second.
const TURNS: f32 = 2.7;
const TILTS: f32 = 1.7;
/// What the camera makes of a pixel of a turn.
const LOOK_PER_PIXEL: f32 = 0.006;
/// How fast the stick moves the pointer, in units of the canvas a second, and what part of
/// that is left over something that can be pressed.
const POINTER_SPEED: f32 = 430.0;
const POINTER_LINGERS: f32 = 0.5;
/// How many lines a second the other stick scrolls by.
const SCROLL_SPEED: f32 = 12.0;
/// How often the places to go to are looked for while the pointer moves.
const PLACES_LAST: Duration = Duration::from_millis(250);
/// How long the item chosen on the belt is told of.
const BELT_TOLD_FOR: Duration = Duration::from_secs(3);
/// How close the camera comes with each press of its stick.
const ZOOMS: [f32; 3] = [1.0, 0.6, 0.3];

/// What is open, as far as the pointer is concerned.
#[derive(Debug, Clone, Copy, PartialEq)]
struct OpenWindows {
    page: Option<WindowFrontendMenu>,
    others: [bool; 11],
}

#[derive(Default)]
pub(crate) struct PadControls {
    pub(crate) source: PadSource,
    input: PadInputState,
    /// Where the pointer is, in pixels.
    at: [f32; 2],
    /// The pointer is led now.
    points: bool,
    /// The pointer's button is down.
    presses: bool,
    open: Option<OpenWindows>,
    /// What can be pressed, on the screen.
    places: Vec<[f32; 4]>,
    placed_at: Option<Instant>,
    last_frame: Option<Instant>,
    /// Lines still to be scrolled by.
    scroll: f32,
    /// The cell of the belt whose item is used next.
    belt_cell: u32,
    belt_told_at: Option<Instant>,
}

impl WindowShell {
    /// Acts on what the gamepads did since the last time. `leave` ends the program.
    pub(crate) fn poll_pads(&mut self, leave: &dyn Fn()) {
        let changes = self.pads.source.take();
        if changes.is_empty() {
            return;
        }
        for change in changes {
            self.on_pad(change, leave);
        }
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    /// Whether the picture has to go on for the gamepad's sake.
    pub(crate) fn pad_used(&self) -> bool {
        self.hands.led_by == LedBy::Pad && self.pads.input.is_used()
    }

    pub(crate) fn on_pad(&mut self, change: PadChange, leave: &dyn Fn()) {
        let act = self.pads.input.change(change, Instant::now());
        if self.video.active() {
            if let Some(PadAct::Pressed(PadButton::South | PadButton::East | PadButton::Start)) =
                act
            {
                self.video.skip();
            }
            return;
        }
        let takes_over = matches!(act, Some(PadAct::Pressed(_)))
            || self.pads.input.left_stick() != [0.0; 2]
            || self.pads.input.right_stick() != [0.0; 2];
        if takes_over {
            self.pad_leads();
        }
        if self.hands.led_by != LedBy::Pad {
            return;
        }
        match act {
            Some(PadAct::Pressed(button)) => self.press_pad(button),
            Some(PadAct::Released(button, held)) => self.release_pad(button, held, leave),
            None => {}
        }
    }

    /// The gamepad is used: the buttons for the fingers and the mouse's cursor go away.
    fn pad_leads(&mut self) {
        if self.hands.led_by == LedBy::Pad {
            return;
        }
        let kept = std::mem::take(&mut self.pads.input);
        self.release_touches();
        self.pads.input = kept;
        self.hands.led_by = LedBy::Pad;
        let (width, height) = self.surface_size().unwrap_or((640, 480));
        self.pads.at = self
            .desktop_input
            .pointer
            .last_cursor
            .take()
            .map_or([width as f32 * 0.5, height as f32 * 0.5], |cursor| {
                [cursor.x as f32, cursor.y as f32]
            });
        self.pads.open = None;
    }

    /// Lets go of whatever the gamepad has hold of.
    pub(crate) fn release_pad_controls(&mut self) {
        self.pads.input.let_go();
        self.pads.presses = false;
    }

    /// The window is no longer looked at: nothing on the gamepad counts until it moves again.
    pub(crate) fn forget_pad(&mut self) {
        self.pads.input = PadInputState::default();
        self.pads.presses = false;
        if self.hands.led_by == LedBy::Pad {
            self.release_touches();
        }
    }

    /// Whether the gamepad leads a pointer, and not the player.
    fn pad_points(&self) -> bool {
        self.hands.led_by == LedBy::Pad
            && !self.console.active
            && (self.window_takes_touches()
                || !self.script_camera_holds_input()
                    && (self.side_pane_open() || self.current_player_holds_item()))
    }

    /// Where the pointer is drawn. What is only listened to needs none.
    pub(crate) fn pad_pointer(&self) -> Option<[f32; 2]> {
        let listens = self.dialog.is_none()
            && self.frontend_menu.is_none()
            && self.conversation_ui_open
            && self.conversation_choices.is_none();
        (self.pads.points && self.pad_points() && !listens).then_some(self.pads.at)
    }

    /// The stick that leads the player.
    pub(crate) fn pad_walk_stick(&self) -> [f32; 2] {
        if self.pad_points() || self.hands.wheel.is_some() {
            [0.0; 2]
        } else {
            self.pads.input.left_stick()
        }
    }

    /// Whether a button that strikes is held.
    pub(crate) fn pad_strikes(&self) -> bool {
        self.hands.led_by == LedBy::Pad
            && !self.pad_points()
            && [PadButton::South, PadButton::West, PadButton::RightTrigger]
                .into_iter()
                .any(|button| self.pads.input.button_down(button))
    }

    /// The buttons that strike stand for those of the mouse.
    fn sync_pad_strikes(&mut self) {
        let down = |button| self.pads.input.button_down(button);
        let first = down(PadButton::South) || down(PadButton::RightTrigger);
        let second = down(PadButton::West);
        self.desktop_input.pointer.left_button = first;
        self.desktop_input.pointer.middle_button = second;
    }

    fn press_pad(&mut self, button: PadButton) {
        if self.console.active {
            if button == PadButton::East {
                self.toggle_window_console();
            }
            return;
        }
        if self.pad_points() {
            self.press_pad_over_window(button);
            return;
        }
        if self.script_camera_holds_input() {
            return;
        }
        match button {
            PadButton::South => {
                self.sync_pad_strikes();
                self.order_at_aim(false);
            }
            PadButton::RightTrigger => {
                self.sync_pad_strikes();
                if self.aim_is_struck() {
                    self.order_at_aim(false);
                } else {
                    self.refuse_order();
                }
            }
            PadButton::West => {
                self.sync_pad_strikes();
                self.order_at_aim(true);
            }
            PadButton::East => self.call_off_orders(),
            PadButton::LeftTrigger => self.feed_on_aim(),
            PadButton::LeftShoulder => self.aim_beside(false),
            PadButton::RightShoulder => self.aim_beside(true),
            PadButton::RightStick => {
                let now = self.player_camera.zoom;
                let next = ZOOMS
                    .into_iter()
                    .find(|&zoom| zoom < now - 0.05)
                    .unwrap_or(ZOOMS[0]);
                self.player_camera.add_zoom(next - now);
            }
            PadButton::Start => {
                self.release_touches();
                self.toggle_escape_menu();
            }
            PadButton::Left => self.choose_on_belt(false),
            PadButton::Right => self.choose_on_belt(true),
            PadButton::Up => self.use_chosen_on_belt(),
            PadButton::Down => {
                self.consume_ui_foley_rng("characterchange");
                self.choose_next_party_member();
            }
            // These act when they are let go, for they can be held.
            PadButton::North | PadButton::Select | PadButton::LeftStick => {}
        }
    }

    fn press_pad_over_window(&mut self, button: PadButton) {
        let at = self.pads.at;
        let spot = PhysicalPosition::new(f64::from(at[0]), f64::from(at[1]));
        match button {
            PadButton::South => {
                let beside = !self.window_takes_touches()
                    && !self.current_player_holds_item()
                    && !self.point_over_side_pane(at)
                    && !self.point_over_status_bar(at);
                if beside {
                    // Off the panes it is the world that is pressed.
                    if let Some(layout) = self.touch_layout() {
                        self.tap_world(&layout, at);
                    }
                } else {
                    self.pads.presses = true;
                    self.press_pointer(spot);
                }
            }
            PadButton::West if !self.window_takes_touches() => {
                self.desktop_input.pointer.last_cursor = Some(spot);
                self.on_right_mouse_button(ElementState::Pressed);
                self.on_right_mouse_button(ElementState::Released);
            }
            PadButton::East | PadButton::Start => self.go_back(),
            PadButton::LeftShoulder => self.turn_panes(false),
            PadButton::RightShoulder => self.turn_panes(true),
            PadButton::Up | PadButton::Down | PadButton::Left | PadButton::Right => {
                self.step_pointer(button);
            }
            _ => {}
        }
    }

    fn release_pad(&mut self, button: PadButton, held: bool, leave: &dyn Fn()) {
        match button {
            PadButton::South if std::mem::take(&mut self.pads.presses) => {
                let [x, y] = self.pads.at;
                self.lift_pointer(leave, PhysicalPosition::new(f64::from(x), f64::from(y)));
                self.pads.placed_at = None;
            }
            PadButton::South | PadButton::RightTrigger | PadButton::West => {
                self.sync_pad_strikes();
            }
            PadButton::North => match self.hands.wheel.take() {
                Some(Some(place)) => self.choose_wheel_place(place),
                Some(None) => {}
                None if !held && !self.pad_points() && !self.script_camera_holds_input() => {
                    self.cast_at_aim();
                }
                None => {}
            },
            PadButton::Select if !held => {
                if self.console.active || self.script_camera_holds_input() {
                } else if self.window_takes_touches() {
                    if self.map.is_some() {
                        self.go_back();
                    }
                } else if self.side_pane_open() {
                    self.consume_ui_foley_rng("buttondepress");
                    self.close_side_panes();
                } else {
                    self.press_pane_button(StatusBarPane::Inventory);
                }
            }
            _ => {}
        }
    }

    fn hold_pad(&mut self, button: PadButton) {
        if self.console.active || self.script_camera_holds_input() || self.window_takes_touches() {
            return;
        }
        match button {
            PadButton::North if !self.pad_points() => self.hands.wheel = Some(None),
            PadButton::Select => {
                self.consume_ui_foley_rng("buttondepress");
                self.open_chronicle_map();
            }
            _ => {}
        }
    }

    /// Moves on what the gamepad leads. Called once a frame.
    pub(crate) fn advance_pad(&mut self) {
        let now = Instant::now();
        let last = self.pads.last_frame.replace(now);
        if self.hands.led_by != LedBy::Pad {
            return;
        }
        let step = last.map_or(0.0, |last| (now - last).as_secs_f32().min(0.05));
        for button in self.pads.input.holds(now) {
            self.hold_pad(button);
        }
        if self.pad_points() {
            self.hands.wheel = None;
            self.advance_pointer(step, now);
            return;
        }
        if std::mem::take(&mut self.pads.points) {
            self.desktop_input.pointer.last_cursor = None;
            self.pads.open = None;
        }
        self.advance_pad_wheel();
        let [right, up] = self.pads.input.right_stick();
        if [right, up] != [0.0; 2] {
            // Gently near the middle of the stick.
            let out = right.hypot(up);
            let turn = |way: f32, speed: f32| {
                way * out * speed * step / LOOK_PER_PIXEL * self.hands.settings.look.clamp(0.1, 5.0)
            };
            self.turn_camera([turn(right, TURNS), -turn(up, TILTS)]);
        }
        self.repeat_strikes();
    }

    /// Points to a discipline of the open wheel with either stick.
    fn advance_pad_wheel(&mut self) {
        if self.hands.wheel.is_none() {
            return;
        }
        let Some(layout) = self.touch_layout() else {
            return;
        };
        let pointed = [self.pads.input.left_stick(), self.pads.input.right_stick()]
            .into_iter()
            .find_map(|[right, up]| {
                let reach = layout.unit * 80.0;
                layout.wheel_place([right * reach, -up * reach], WHEEL_PLACES)
            });
        if let Some(place) = pointed {
            self.hands.wheel = Some(Some(place));
        }
    }

    fn open_windows(&self) -> OpenWindows {
        OpenWindows {
            page: self.frontend_menu,
            others: [
                self.dialog.is_some(),
                self.escape_menu.is_some(),
                self.conversation_choices.is_some(),
                self.read_text.is_some(),
                self.map.is_some(),
                self.advancement.is_some(),
                self.buy_sell.is_some(),
                self.vault_open,
                self.inventory_open,
                self.discipline_open,
                self.character_open || self.quest_open,
            ],
        }
    }

    fn advance_pointer(&mut self, step: f32, now: Instant) {
        self.pads.points = true;
        let Some((width, height)) = self.surface_size() else {
            return;
        };
        let scale = height as f32 / 480.0;
        let open = self.open_windows();
        if self.pads.open != Some(open) {
            // A window that has just opened starts at its first button. One that was under
            // another goes on where it was left.
            let opens = self.pads.open.is_none_or(|before| {
                before.page != open.page
                    || before
                        .others
                        .iter()
                        .zip(open.others)
                        .any(|(before, now)| now && !before)
            });
            self.pads.open = Some(open);
            self.find_places(now);
            if !self.pads.presses {
                self.point_at_something(opens);
            }
        }
        for button in self.pads.input.repeats(now) {
            self.step_pointer(button);
        }
        let [right, up] = self.pads.input.left_stick();
        let covers = |at: [f32; 2]| move |&&rect: &&[f32; 4]| point_in_rect(at, rect);
        if [right, up] != [0.0; 2] {
            if self.pads.placed_at.is_none_or(|at| now - at > PLACES_LAST) {
                self.find_places(now);
            }
            let over = self
                .pads
                .places
                .iter()
                .any(|rect| covers(self.pads.at)(&rect));
            let lingers = if over && !self.pads.presses {
                POINTER_LINGERS
            } else {
                1.0
            };
            let way = right.hypot(up) * POINTER_SPEED * lingers * scale * step;
            self.pads.at[0] += right * way;
            self.pads.at[1] -= up * way;
        } else if !self.pads.presses
            && let Some(&[x, y, w, h]) = self
                .pads
                .places
                .iter()
                .find(|rect| covers(self.pads.at)(rect))
        {
            // Let go over something, the pointer comes to rest in the middle of it.
            let part = (step * 14.0).min(1.0);
            self.pads.at[0] += (x + w * 0.5 - self.pads.at[0]) * part;
            self.pads.at[1] += (y + h * 0.5 - self.pads.at[1]) * part;
        }
        self.pads.at[0] = self.pads.at[0].clamp(0.0, width as f32 - 1.0);
        self.pads.at[1] = self.pads.at[1].clamp(0.0, height as f32 - 1.0);
        self.move_pad_pointer();
        self.advance_pad_scroll(step);
    }

    /// Tells the windows where the pointer is, if they do not know.
    fn move_pad_pointer(&mut self) {
        let [x, y] = self.pads.at;
        let at = PhysicalPosition::new(f64::from(x), f64::from(y));
        if self.desktop_input.pointer.last_cursor != Some(at) {
            self.move_pointer(at);
        }
    }

    /// Scrolls what is under the pointer with the right stick; over the world it turns the
    /// camera as ever.
    fn advance_pad_scroll(&mut self, step: f32) {
        let [right, up] = self.pads.input.right_stick();
        if [right, up] == [0.0; 2] {
            self.pads.scroll = 0.0;
            return;
        }
        if !self.window_takes_touches() && !self.point_over_side_pane(self.pads.at) {
            let turn = |way: f32, speed: f32| way * speed * step / LOOK_PER_PIXEL;
            self.turn_camera([turn(right, TURNS), -turn(up, TILTS)]);
            return;
        }
        self.pads.scroll += up * SCROLL_SPEED * step;
        let lines = self.pads.scroll.trunc();
        if lines != 0.0 {
            self.pads.scroll -= lines;
            self.scroll_window(lines);
        }
    }

    /// Scrolls what is open by so many lines, up or down.
    fn scroll_window(&mut self, lines: f32) {
        const LINE: f32 = 12.0;
        if self.dialog.is_some() {
            self.scroll_dialog((-lines * LINE) as i32);
        } else if self.read_text.is_some() && self.frontend_menu.is_none() {
            self.scroll_read_text((-lines * LINE) as i32);
        } else {
            self.on_mouse_wheel(MouseScrollDelta::LineDelta(0.0, lines));
        }
        self.pads.placed_at = None;
    }

    /// Takes the pointer to the next thing the way an arrow points.
    fn step_pointer(&mut self, button: PadButton) {
        let way = match button {
            PadButton::Up => [0.0, -1.0],
            PadButton::Down => [0.0, 1.0],
            PadButton::Left => [-1.0, 0.0],
            _ => [1.0, 0.0],
        };
        self.move_pad_pointer();
        if let Some(page) = self.frontend_menu
            && self.dialog.is_none()
            && way[1] == 0.0
            && self.nudge_option(page, way[0])
        {
            return;
        }
        self.find_places(Instant::now());
        if let Some(next) = re_input::next_place(self.pads.at, way, &self.pads.places) {
            let [x, y, width, height] = self.pads.places[next];
            self.pads.at = [x + width * 0.5, y + height * 0.5];
            self.move_pad_pointer();
        } else if way[1] != 0.0 {
            // The rest of a list is beyond its edge.
            self.scroll_window(-way[1]);
        }
    }

    /// Takes the pointer to something to press, if it is on nothing. In a window that has just
    /// opened (`anew`) that is the first thing, and in a pane the nearest one in it.
    fn point_at_something(&mut self, anew: bool) {
        let at = self.pads.at;
        let whole = self.window_takes_touches();
        let into_pane = anew && !whole;
        let places = &self.pads.places;
        let stays = !anew || into_pane && self.point_over_side_pane(at);
        if stays && places.iter().any(|&rect| point_in_rect(at, rect)) {
            return;
        }
        let middle = |[x, y, w, h]: [f32; 4]| [x + w * 0.5, y + h * 0.5];
        let away = |rect: [f32; 4]| {
            if anew && whole {
                // The rows go before the columns.
                rect[1] * 4.0 + rect[0]
            } else {
                let [x, y] = middle(rect);
                (x - at[0]).hypot(y - at[1])
            }
        };
        let nearest = places
            .iter()
            .copied()
            .filter(|&rect| !into_pane || self.point_over_side_pane(middle(rect)))
            .min_by(|&a, &b| away(a).total_cmp(&away(b)));
        if let Some(rect) = nearest {
            self.pads.at = middle(rect);
        }
    }

    /// Opens the pane after the open one or the one before it.
    fn turn_panes(&mut self, onward: bool) {
        if self.window_takes_touches()
            || !self.side_pane_open()
            || self.vault_open
            || self.buy_sell.is_some()
        {
            return;
        }
        let panes = [
            (StatusBarPane::Inventory, self.inventory_open),
            (StatusBarPane::Character, self.character_open),
            (StatusBarPane::Quests, self.quest_open),
            (StatusBarPane::Disciplines, self.discipline_open),
        ];
        let open = panes.iter().position(|(_, open)| *open).unwrap_or(0);
        let next = (open + if onward { 1 } else { panes.len() - 1 }) % panes.len();
        self.close_status_bar_panes();
        self.press_pane_button(panes[next].0);
    }

    /// Stops the player and whatever they were told to do.
    fn call_off_orders(&mut self) {
        if self.order_ends_player_feeding() {
            return;
        }
        self.hands.locked = None;
        self.game_control = WindowControlState::default();
        self.stop_player_action();
    }

    /// The cells of the belt where an item begins, in their order.
    fn belt_item_cells(&self) -> Vec<u32> {
        let Some(runtime) = self.script_runtime.as_ref() else {
            return Vec::new();
        };
        let mut cells: Vec<u32> = inventory_overlay_items(runtime)
            .into_iter()
            .filter(|item| item.slot_code == 0x200)
            .map(|item| item.grid_x)
            .collect();
        cells.sort_unstable();
        cells
    }

    /// The cell of the belt whose item is used next: the chosen one, or the next with an item
    /// once that is used up.
    pub(crate) fn chosen_belt_cell(&self) -> Option<u32> {
        let cells = self.belt_item_cells();
        let chosen = self.pads.belt_cell;
        cells
            .iter()
            .find(|&&cell| cell >= chosen)
            .or_else(|| cells.last())
            .copied()
    }

    fn choose_on_belt(&mut self, to_right: bool) {
        let cells = self.belt_item_cells();
        let Some(now) = self.chosen_belt_cell() else {
            return;
        };
        let next = if to_right {
            cells.iter().find(|&&cell| cell > now).or(cells.first())
        } else {
            let before = cells.iter().rev().find(|&&cell| cell < now);
            before.or(cells.last())
        };
        self.pads.belt_cell = next.copied().unwrap_or(now);
        self.pads.belt_told_at = Some(Instant::now());
        self.consume_ui_foley_rng("disciplineselect");
    }

    fn use_chosen_on_belt(&mut self) {
        let Some(cell) = self.chosen_belt_cell() else {
            return;
        };
        self.pads.belt_told_at = Some(Instant::now());
        if let Some(runtime) = self.script_runtime.as_mut() {
            let effects = runtime.use_current_player_belt_slot(cell);
            self.apply_window_script_effects("quick_use_pad", effects);
        }
    }

    /// The item on the belt that is told of for a while after it was chosen.
    pub(crate) fn belt_item_just_chosen(&self) -> Option<i32> {
        self.pads
            .belt_told_at
            .filter(|at| {
                self.hands.led_by == LedBy::Pad
                    && at.elapsed() < BELT_TOLD_FOR
                    && !self.pad_points()
            })
            .and_then(|_| self.belt_item_at_slot(self.chosen_belt_cell()?))
            .map(|(item, _)| item)
    }
}
