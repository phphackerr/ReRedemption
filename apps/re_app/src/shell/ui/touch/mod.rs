//! Fingers on the screen: which part of the game each of them has hold of.

use super::*;
use re_config::TouchSettings;
use re_input::{TouchAct, TouchButton, TouchLayout, TouchRole};

mod buttons;
pub(crate) use buttons::WHEEL_PLACES;
mod console;
pub(crate) use console::FingerConsole;
mod lists;
pub(crate) use lists::Swipe;
mod picture;

/// How far a finger's width of the camera's turn goes, in radians for a unit of the layout.
const LOOK_PER_UNIT: f32 = 0.0066;
/// What the camera makes of a pixel of a turn.
const LOOK_PER_PIXEL: f32 = 0.006;
/// How far round a tap something to act on is looked for, in units.
const TAP_FORGIVES: [f32; 3] = [8.0, 16.0, 24.0];
/// Answers just offered are not chosen yet: the finger may have come down to pass over what
/// was being said.
const ANSWERS_SETTLE: Duration = Duration::from_millis(350);
/// How far above the finger a pulled item goes, so that it is not hidden under it, in units.
const ITEM_LIFT: f32 = 30.0;

/// What the game is led with: whatever was used last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LedBy {
    Mouse,
    Fingers,
    Pad,
}

impl Default for LedBy {
    fn default() -> Self {
        // There is no mouse to begin with on a phone.
        if cfg!(target_os = "android") {
            Self::Fingers
        } else {
            Self::Mouse
        }
    }
}

/// A list opened by a button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TouchList {
    Menu,
    /// What can be asked of the party, opened by the member at this place.
    Member(usize),
}

/// The controls that need no cursor.
#[derive(Debug, Clone, Default)]
pub(crate) struct HandControls {
    pub(crate) led_by: LedBy,
    pub(crate) settings: TouchSettings,
    pub(crate) list: Option<TouchList>,
    /// The wheel of disciplines is open, with the place that is pointed to.
    pub(crate) wheel: Option<Option<usize>>,
    /// The thing in front of the player to act on.
    pub(crate) aim: Option<i32>,
    /// Somebody the player was told to strike, who stays aimed at.
    pub(crate) locked: Option<i32>,
    /// A finger came down while something was said that needs no answer.
    pub(crate) passes_speech: bool,
    /// The answer a finger rests on. It is given as the finger lifts off it.
    pub(crate) answer: Option<usize>,
    /// How far from the finger it presses, for the finger did not hit what it meant.
    pub(crate) aside: [f32; 2],
    pub(crate) swipe: Option<Swipe>,
    /// What was tapped to be raised on the screen of the advancement. A second tap raises it.
    pub(crate) considered: Option<re_ui::AdvancementPressedControl>,
    /// Where the stick stood when an order was given that it leaves alone.
    pub(crate) stick_yields: Option<[f32; 2]>,
    /// The discipline chosen before a feeding took its place.
    pub(crate) before_feeding: Option<String>,
    /// The messages were last added to at this time.
    pub(crate) told_at: Option<Instant>,
}

impl WindowShell {
    /// Whether the player is led without a cursor.
    pub(crate) fn led_without_cursor(&self) -> bool {
        self.hands.led_by != LedBy::Mouse
    }

    /// Whether the buttons for the fingers stand on the screen in place of the game's bar.
    pub(crate) fn buttons_replace_bar(&self) -> bool {
        self.hands.led_by == LedBy::Fingers && !self.hands.settings.game_bar
    }

    /// How much of the top of the screen the portraits, on the `left`, or the buttons at the
    /// right take, in pixels.
    pub(crate) fn touch_row_foot(&self, left: bool) -> f32 {
        let first = if left {
            TouchButton::Member(0)
        } else {
            TouchButton::Menu
        };
        let layout = self.touch_layout().filter(|_| self.buttons_replace_bar());
        match layout.and_then(|layout| layout.button(first)) {
            Some(re_input::TouchArea::Square([_, y, _, height])) => y + height,
            _ => 0.0,
        }
    }

    /// How far from their place over the bar the descriptions go without it. They are then at
    /// the top of the screen, clear of the fingers, in the part an open pane leaves free.
    pub(crate) fn rollover_shift(&self) -> Option<[f32; 2]> {
        /// From the foot of the screen to its top.
        const TO_TOP: f32 = 341.0;
        /// From the middle of the screen to that of its free half.
        const TO_SIDE: f32 = 160.0;
        /// Under the left pane, beside the belt, when neither half is free.
        const TO_FOOT: [f32; 2] = [-317.0, -51.0];
        if !self.buttons_replace_bar() {
            return None;
        }
        Some(
            match (
                self.left_pane_open(),
                self.inventory_open || self.discipline_open,
            ) {
                (true, true) => TO_FOOT,
                (true, false) => [TO_SIDE, TO_TOP],
                (false, true) => [-TO_SIDE, TO_TOP],
                (false, false) => [0.0, TO_TOP],
            },
        )
    }

    /// How much bigger than usual the panes beside the world are: without the bar there is
    /// room under them, and fingers are thick.
    pub(crate) fn pane_zoom(&self) -> f32 {
        const ZOOM: f32 = 1.15;
        let Some((width, height)) = self.surface_size().filter(|_| self.buttons_replace_bar())
        else {
            return 1.0;
        };
        // Both panes side by side stay on the screen.
        let room = width as f32 / (height.max(1) as f32 / 480.0 * 640.0);
        ZOOM.min(room).max(1.0)
    }

    /// The screen that the panes beside the world are laid out for, whose top is that of the
    /// real one.
    pub(crate) fn pane_surface_size(&self) -> Option<(u32, u32)> {
        let (width, height) = self.surface_size()?;
        Some((width, re_ui::pane_height(height, self.pane_zoom())))
    }

    /// The point of the panes' canvas under the cursor.
    pub(crate) fn cursor_on_pane_canvas(&self) -> Option<[f32; 2]> {
        let cursor = self.desktop_input.pointer.last_cursor?;
        let (width, height) = self.pane_surface_size()?;
        Some(re_ui::ui_canvas_point(
            width as f32,
            height as f32,
            [cursor.x as f32, cursor.y as f32],
        ))
    }

    pub(crate) fn touch_layout(&self) -> Option<TouchLayout> {
        let (width, height) = self.surface_size()?;
        let density = self
            .window
            .as_ref()
            .map_or(1.0, |window| window.scale_factor() as f32);
        let settings = &self.hands.settings;
        Some(TouchLayout::new(
            [width, height],
            density,
            settings.size,
            settings.left_handed,
            self.status_bar_layout().quick_use_columns,
        ))
    }

    /// The mouse is used: the things for the fingers go away.
    pub(crate) fn mouse_leads(&mut self) {
        if self.hands.led_by != LedBy::Mouse {
            self.hands.led_by = LedBy::Mouse;
            self.release_touches();
        }
    }

    /// Lets go of whatever the fingers have hold of.
    pub(crate) fn release_touches(&mut self) {
        self.touch_input.release_all();
        self.release_pad_controls();
        self.hands.list = None;
        self.hands.wheel = None;
        self.hands.stick_yields = None;
        self.hands.answer = None;
        self.hands.swipe = None;
        self.hands.considered = None;
        if self.led_without_cursor() {
            self.desktop_input.pointer.left_button = false;
            self.desktop_input.pointer.middle_button = false;
        }
    }

    pub(crate) fn on_touch(&mut self, event_loop: &ActiveEventLoop, touch: Touch) {
        if self.hands.led_by == LedBy::Pad {
            self.release_touches();
            self.desktop_input.pointer.last_cursor = None;
        }
        self.hands.led_by = LedBy::Fingers;
        let released = self.handle_touch(touch);
        if let Some(at) = released {
            self.lift_pointer(&|| event_loop.exit(), at);
        }
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    /// Acts on a finger. Returns where the mouse's button is let go, if it is.
    pub(crate) fn handle_touch(&mut self, touch: Touch) -> Option<PhysicalPosition<f64>> {
        let layout = self.touch_layout()?;
        let at = [touch.location.x as f32, touch.location.y as f32];
        let now = Instant::now();
        let act = match touch.phase {
            TouchPhase::Started => {
                let role = self.touch_role(&layout, at);
                self.touch_input.press(touch.id, at, role, now)
            }
            TouchPhase::Moved => {
                self.touch_input
                    .drag(touch.id, at, layout.slop(), layout.stick_reach())
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {
                let lost = touch.phase == TouchPhase::Cancelled;
                self.touch_input.lift(touch.id, lost, layout.slop(), now)
            }
        };
        self.act_on_touch(&layout, act?)
    }

    /// Acts on the fingers that rest for a while.
    pub(crate) fn advance_touches(&mut self) {
        if self.touch_input.is_empty() && self.hands.swipe.is_none() {
            return;
        }
        let Some(layout) = self.touch_layout() else {
            return;
        };
        self.advance_swipe(layout.unit);
        for act in self.touch_input.holds(Instant::now()) {
            self.act_on_touch(&layout, act);
        }
        self.repeat_strikes();
    }

    /// Whether something is open that takes the whole screen, or all of the input.
    pub(crate) fn window_takes_touches(&self) -> bool {
        self.console.active
            || self.dialog.is_some()
            || self.frontend_menu.is_some()
            || self.escape_menu.is_some()
            || self.read_text.is_some()
            || self.conversation_ui_open
            || self.conversation_choices.is_some()
            || self.map.is_some()
            || self.advancement.is_some()
            || self.current_request.is_none()
    }

    /// Whom a finger that comes down at `at` serves.
    fn touch_role(&mut self, layout: &TouchLayout, at: [f32; 2]) -> TouchRole {
        let cursor = PhysicalPosition::new(f64::from(at[0]), f64::from(at[1]));
        if self.window_takes_touches() {
            return match self.list_under(at) {
                Some(list) => {
                    self.touch_list(list);
                    TouchRole::List
                }
                None => TouchRole::Pointer,
            };
        }
        if self.script_camera_holds_input() {
            return TouchRole::Spent;
        }
        // The finger that opened a list may still be choosing from it.
        let choosing = self.touch_input.button_down(TouchButton::Discipline)
            || matches!(self.hands.list, Some(TouchList::Member(place))
                if self.touch_input.button_down(TouchButton::Member(place)));
        if (self.hands.list.is_some() || self.hands.wheel.is_some()) && !choosing {
            let open = self
                .open_choices(layout)
                .into_iter()
                .find(|(_, area)| area.covers(at, 0.0));
            if let Some((button, _)) = open {
                return TouchRole::Button(button);
            }
            self.hands.list = None;
            self.hands.wheel = None;
            return TouchRole::Spent;
        }
        let margin = layout.unit * 5.0;
        let button = self
            .shown_buttons(layout)
            .into_iter()
            .filter(|(_, area)| area.covers(at, margin))
            .min_by(|(_, a), (_, b)| {
                let away = |area: &re_input::TouchArea| {
                    let [x, y] = area.middle();
                    (x - at[0]).hypot(y - at[1])
                };
                away(a).total_cmp(&away(b))
            })
            .map(|(button, _)| button);
        // With the player's things open, what lies on the belt can be pulled about too, and
        // the belt and the party take what is held.
        let holds = self.current_player_holds_item();
        let on_belt = match button {
            Some(TouchButton::Belt(_)) => holds || self.inventory_open || self.buy_sell.is_some(),
            Some(TouchButton::Member(_)) => holds,
            _ => false,
        };
        if let Some(button) = button
            && !on_belt
        {
            return TouchRole::Button(button);
        }
        if !on_belt && let Some(list) = self.list_under(at) {
            self.touch_list(list);
            return TouchRole::List;
        }
        if on_belt || self.point_over_side_pane(at) || self.point_over_status_bar(at) {
            self.desktop_input.pointer.last_cursor = Some(cursor);
            let item = self.buy_sell.is_none() && !holds && self.hovered_ui_item_guid().is_some();
            return if item {
                TouchRole::Item
            } else {
                TouchRole::Pointer
            };
        }
        self.desktop_input.pointer.last_cursor = None;
        if holds {
            return TouchRole::Pointer;
        }
        if layout.in_stick_zone(at) && !self.stick_covered(layout) {
            TouchRole::Stick
        } else {
            TouchRole::World
        }
    }

    /// Whether a pane lies over where the stick stands.
    fn stick_covered(&self, layout: &TouchLayout) -> bool {
        self.point_over_side_pane(layout.stick_rest())
    }

    fn act_on_touch(
        &mut self,
        layout: &TouchLayout,
        act: TouchAct,
    ) -> Option<PhysicalPosition<f64>> {
        let spot = |[x, y]: [f32; 2]| PhysicalPosition::new(f64::from(x), f64::from(y));
        match act {
            TouchAct::Tap(at) => self.tap_world(layout, at),
            TouchAct::Hold(at) => {
                let at = self.forgiven_spot(layout, at);
                if self.player_camera_steerable() {
                    self.stick_yields_to_order();
                    self.handle_right_click(spot(at));
                }
            }
            TouchAct::Look(by) => self.look_by_touch(layout, by),
            TouchAct::Pinch(apart) => self.zoom_by_touch(apart),
            TouchAct::PointerDown(at) => {
                let meant = self.meant_by_finger(layout, at);
                self.hands.aside = [meant[0] - at[0], meant[1] - at[1]];
                self.press_pointer(spot(meant));
            }
            TouchAct::PointerMove(at) => self.move_pointer(spot(self.beside_finger(at))),
            TouchAct::PointerUp(at) => return Some(spot(self.beside_finger(at))),
            TouchAct::ListTapped(at) => {
                if self.tap_chooses() {
                    let meant = spot(self.meant_by_finger(layout, at));
                    self.press_pointer(meant);
                    return Some(meant);
                }
            }
            TouchAct::Swiped(by) => self.swipe_list(by),
            TouchAct::SwipeEnds => self.throw_list(),
            TouchAct::ItemTouched(at) => self.desktop_input.pointer.last_cursor = Some(spot(at)),
            TouchAct::ItemPulled(from, at) => {
                self.press_pointer(spot(from));
                self.move_pointer(spot(lifted(layout, at)));
            }
            TouchAct::ItemMoved(at) => self.move_pointer(spot(lifted(layout, at))),
            TouchAct::ItemDropped(at) => return Some(spot(lifted(layout, at))),
            TouchAct::ItemDoubleTapped(at) => {
                self.desktop_input.pointer.last_cursor = Some(spot(at));
                self.use_touched_item();
            }
            TouchAct::Pressed(button) => self.press_button(button),
            TouchAct::Held(button) => self.hold_button(layout, button),
            TouchAct::Led(button, by) => self.lead_button(layout, button, by),
            TouchAct::Released(button, at, held) => self.release_button(layout, button, at, held),
            TouchAct::Lost(button) => self.lose_button(button),
        }
        None
    }

    fn beside_finger(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        let [right, down] = self.hands.aside;
        [x + right, y + down]
    }

    /// Leaves whatever is open, the last opened first, or opens the game's menu.
    pub(crate) fn go_back(&mut self) {
        if self.dialog.is_some() {
            self.press_dialog_key(Some(KeyCode::Escape), None);
        } else if self.console.active {
            self.toggle_window_console();
        } else if let Some(page) = self.frontend_menu {
            self.back_option(page);
        } else if self.script_camera_holds_input() {
            // There is nothing to leave while a script leads.
        } else if self.conversation_choices.is_some() || self.conversation_ui_open {
            self.abort_current_conversation();
        } else if self.read_text.is_some() {
            self.close_read_text();
        } else if self.map.is_some() {
            self.map = None;
            self.map_button_pressed = false;
        } else if self.advancement.is_some() {
            // The points are spent or kept with its own buttons.
        } else if self.hands.list.is_some() || self.hands.wheel.is_some() {
            self.hands.list = None;
            self.hands.wheel = None;
        } else if self.escape_menu.is_none() && self.side_pane_open() {
            self.close_side_panes();
        } else {
            self.release_touches();
            self.toggle_escape_menu();
        }
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    pub(crate) fn press_pointer(&mut self, at: PhysicalPosition<f64>) {
        if let Some(places) = self.console_places() {
            self.press_finger_console(&places, [at.x as f32, at.y as f32]);
            return;
        }
        if self.console.active {
            if let Some((width, height)) = self.surface_size()
                && point_in_rect(
                    [at.x as f32, at.y as f32],
                    self.console_input_rect(width, height),
                )
            {
                self.request_console_text_input();
            }
            return;
        }
        if self.dialog.is_some() {
            self.desktop_input.pointer.last_cursor = Some(at);
            if let Some(point) = self.cursor_on_canvas() {
                self.press_dialog(point);
            }
            return;
        }
        self.hands.passes_speech = self.conversation_ui_open && self.conversation_choices.is_none();
        self.on_cursor_moved(at);
        if self.answers_wait_for_finger() {
            let settled = self
                .conversation_choices
                .as_ref()
                .is_some_and(|choices| choices.offered_at.elapsed() >= ANSWERS_SETTLE);
            self.hands.answer = self
                .conversation_choice_at([at.x as f32, at.y as f32])
                .filter(|_| settled);
            return;
        }
        self.on_left_mouse_pressed();
    }

    /// Whether the answers of a conversation are laid out for a finger, with nothing over them.
    fn answers_wait_for_finger(&self) -> bool {
        self.hands.led_by == LedBy::Fingers
            && self.conversation_choices.is_some()
            && self.escape_menu.is_none()
            && self.frontend_menu.is_none()
            && self.read_text.is_none()
    }

    pub(crate) fn move_pointer(&mut self, at: PhysicalPosition<f64>) {
        if self.dialog.is_some() {
            self.desktop_input.pointer.last_cursor = Some(at);
            self.drag_dialog_slider();
        } else if !self.console.active {
            self.on_cursor_moved(at);
        }
    }

    pub(crate) fn lift_pointer(&mut self, leave: &dyn Fn(), at: PhysicalPosition<f64>) {
        if self.console.active {
            return;
        }
        if self.dialog.is_some() {
            self.desktop_input.pointer.last_cursor = Some(at);
            if let Some(point) = self.cursor_on_canvas() {
                self.release_dialog(point);
            }
            self.desktop_input.pointer.last_cursor = None;
            return;
        }
        // What is said without a choice of answers is heard to its end or passed over.
        if std::mem::take(&mut self.hands.passes_speech) {
            self.skip_current_conversation();
            return;
        }
        if self.answers_wait_for_finger() {
            let answer = self.hands.answer.take();
            self.desktop_input.pointer.last_cursor = None;
            if let Some(answer) = answer
                && self.conversation_choice_at([at.x as f32, at.y as f32]) == Some(answer)
            {
                self.activate_conversation_choice(answer);
            }
            return;
        }
        if self.hand_item_to_portrait([at.x as f32, at.y as f32]) {
            self.desktop_input.pointer.last_cursor = None;
            return;
        }
        self.on_cursor_moved(at);
        self.consider_advancement();
        self.on_left_mouse_released(leave);
        // What was pointed at in a pane goes on being told of.
        let point = [at.x as f32, at.y as f32];
        let stays = self.point_over_side_pane(point)
            || self.point_over_status_bar(point)
            || self.belt_slot_at(point).is_some()
            || self.advancement.is_some()
            || self.current_player_holds_item();
        if !stays {
            self.desktop_input.pointer.last_cursor = None;
        }
    }

    /// The first tap on something to raise only tells of it: points spent on the wrong thing
    /// are hard to get back.
    fn consider_advancement(&mut self) {
        use re_ui::AdvancementPressedControl as Control;
        let Some(state) = self.advancement.as_mut() else {
            return;
        };
        let pressed = state.pressed_control;
        if self.hands.led_by == LedBy::Fingers
            && matches!(pressed, Some(Control::Stat(_) | Control::Discipline(_)))
            && pressed != self.hands.considered
        {
            state.pressed_control = None;
        }
        self.hands.considered = pressed;
    }

    /// Uses the item under the cursor, on the belt or among the player's things.
    fn use_touched_item(&mut self) {
        let Some(item_guid) = self.hovered_ui_item_guid() else {
            return;
        };
        let Some(runtime) = self.script_runtime.as_mut() else {
            return;
        };
        let user_guid = runtime.current_player_guid();
        let effects = runtime.use_item(item_guid, user_guid);
        self.apply_window_script_effects("touched_item_use", effects);
    }

    /// Clicks on the world where a finger tapped it.
    pub(crate) fn tap_world(&mut self, layout: &TouchLayout, at: [f32; 2]) {
        if !self.player_camera_steerable() {
            return;
        }
        let [x, y] = self.forgiven_spot(layout, at);
        let cursor = PhysicalPosition::new(f64::from(x), f64::from(y));
        self.desktop_input.pointer.last_cursor = Some(cursor);
        self.model_rollover_target = self.world_thing_at([x, y]);
        if let Some(thing) = self.model_rollover_target {
            self.lock_aim(thing);
        }
        self.stick_yields_to_order();
        self.on_left_mouse_pressed();
        self.desktop_input.pointer.last_cursor = None;
    }

    /// Where a tap at `at` goes: to something to act on right by it, when there is nothing
    /// under the finger itself.
    fn forgiven_spot(&self, layout: &TouchLayout, at: [f32; 2]) -> [f32; 2] {
        const WAYS: usize = 10;
        let around = TAP_FORGIVES.into_iter().flat_map(|ring| {
            (0..WAYS).map(move |way| {
                let (sin, cos) = (way as f32 / WAYS as f32 * std::f32::consts::TAU).sin_cos();
                [
                    at[0] + cos * ring * layout.unit,
                    at[1] + sin * ring * layout.unit,
                ]
            })
        });
        std::iter::once(at)
            .chain(around)
            .find(|&spot| {
                self.world_thing_at(spot).is_some_and(|guid| {
                    self.script_runtime
                        .as_ref()
                        .zip(self.player_position_for_interaction())
                        .is_some_and(|(runtime, position)| {
                            runtime.click_target_for_thing(guid, position).is_some()
                        })
                })
            })
            .unwrap_or(at)
    }

    /// The thing of the world the mouse would point at with its cursor at `point`.
    pub(crate) fn world_thing_at(&self, point: [f32; 2]) -> Option<i32> {
        let (width, height) = self.surface_size()?;
        self.script_runtime.as_ref()?.screen_rollover_world_target(
            self.camera.as_ref()?,
            &self.player.as_ref()?.collision,
            point.map(f64::from),
            width,
            height,
            &self.combat.pending_attacks.keys().copied().collect(),
            &self.active_discipline_casts.keys().copied().collect(),
        )
    }

    fn look_by_touch(&mut self, layout: &TouchLayout, by: [f32; 2]) {
        let scale = LOOK_PER_UNIT / layout.unit / LOOK_PER_PIXEL * self.hands.settings.look;
        self.turn_camera(by.map(|way| way * scale));
    }

    /// Turns the camera like a mouse moved by so many pixels does.
    pub(crate) fn turn_camera(&mut self, [right, down]: [f32; 2]) {
        let led = self.player.as_ref().is_some_and(|player| player.enabled);
        if led && !self.player_camera_steerable() {
            return;
        }
        let Some(camera) = &mut self.camera else {
            return;
        };
        if led {
            camera.orbit_pixels(right, down);
            sync_camera_to_player(camera, self.player.as_ref());
        } else {
            camera.look_pixels(right, down);
        }
    }

    fn zoom_by_touch(&mut self, apart: f32) {
        if self.player.as_ref().is_some_and(|player| player.enabled) {
            let zoom = self.player_camera.zoom;
            self.player_camera
                .add_zoom(zoom / apart.clamp(0.5, 2.0) - zoom);
        } else if let Some(camera) = &mut self.camera {
            camera.zoom_lines((apart.clamp(0.5, 2.0) - 1.0) * 10.0);
        }
    }

    /// Where the stick under a finger leads, right and forward.
    pub(crate) fn touch_stick(&self) -> [f32; 2] {
        self.touch_layout().map_or([0.0; 2], |layout| {
            self.touch_input.stick(layout.stick_reach())
        })
    }
}

/// Where an item pulled by a finger at `at` goes: a little above it, except near the foot of
/// the screen, where there is no room to go further down.
fn lifted(layout: &TouchLayout, [x, y]: [f32; 2]) -> [f32; 2] {
    let lift = layout.unit * ITEM_LIFT;
    let below = (layout.height - y).max(0.0);
    [x, y - lift.min(below / 3.0)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pulled_item_goes_above_the_finger_and_still_reaches_the_foot_of_the_screen() {
        let layout = TouchLayout::new([2400, 1080], 2.6, 1.0, false, 5);
        assert_eq!(
            lifted(&layout, [500.0, 300.0]),
            [500.0, 300.0 - 30.0 * layout.unit]
        );
        assert_eq!(lifted(&layout, [500.0, 1080.0]), [500.0, 1080.0]);
        let mut last = 0.0;
        for y in 0..=1080 {
            let [_, now] = lifted(&layout, [0.0, y as f32]);
            assert!(now >= last || y < 100, "back up at {y}");
            last = now;
        }
    }
}
