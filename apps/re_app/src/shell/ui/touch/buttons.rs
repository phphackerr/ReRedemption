//! What the buttons on the screen do.

use super::*;
use crate::app::hotkeys::StatusBarPane;
use re_input::TouchArea;

/// Places of the wheel, one for each of the disciplines at hand.
pub(crate) const WHEEL_PLACES: usize = 6;
/// Whom the player was told to strike stays aimed at up to this far away.
const LOCK_REACH: f32 = 900.0;
/// How far ahead a discipline that works on a spot is cast with nobody to cast it at.
const SPOT_AHEAD: f32 = 260.0;
/// The stick leaves an order alone while it is held no further than this from where it was.
const YIELDS_WITHIN: f32 = std::f32::consts::FRAC_PI_4;

/// A row of an open list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TouchRow {
    Quests,
    Character,
    Disciplines,
    GameMenu,
    Console,
    /// How the whole party fights.
    PartyMode(i32),
    Follow(i32),
    Regroup,
    /// Uses the chosen discipline on a member.
    CastOn(i32),
}

impl WindowShell {
    /// Whether the buttons have anything to do now.
    fn buttons_shown(&self) -> bool {
        self.hands.led_by == LedBy::Fingers
            && self.play_shown()
            && !self.window_takes_touches()
            && !self.script_camera_holds_input()
    }

    pub(crate) fn side_pane_open(&self) -> bool {
        self.left_pane_open() || self.inventory_open || self.discipline_open
    }

    /// The buttons on the screen and where they are.
    pub(super) fn shown_buttons(&self, layout: &TouchLayout) -> Vec<(TouchButton, TouchArea)> {
        if !self.buttons_shown() {
            return Vec::new();
        }
        let mut shown = Vec::new();
        if self.buy_sell.is_none() {
            shown.extend([TouchButton::Act, TouchButton::SecondStrike]);
            let named = self
                .script_runtime
                .as_ref()
                .map(|runtime| status_bar_discipline_slots(runtime).1);
            if named.flatten().is_some() {
                shown.push(TouchButton::Discipline);
            }
            if self.player_can_feed() {
                shown.push(TouchButton::Feed);
            }
        }
        if self.buttons_replace_bar() {
            shown.extend((0..self.belt_strip_cells()).map(TouchButton::Belt));
            if !self.left_pane_open() {
                let members = self.status_bar_party_guids().len();
                shown.extend((0..members).map(TouchButton::Member));
            }
            shown.push(TouchButton::Menu);
            if !self.side_pane_open() {
                shown.extend([TouchButton::Items, TouchButton::Map]);
            }
        }
        let mut shown: Vec<_> = shown
            .into_iter()
            .filter_map(|button| Some((button, self.button_area(layout, button)?)))
            .filter(|(button, area)| {
                *button == TouchButton::Menu || !self.point_over_side_pane(area.middle())
            })
            .collect();
        // Those around the large button go with it.
        if !shown.iter().any(|(button, _)| *button == TouchButton::Act) {
            shown.retain(|(button, _)| {
                !matches!(
                    button,
                    TouchButton::SecondStrike | TouchButton::Discipline | TouchButton::Feed
                )
            });
        }
        shown
    }

    /// How many cells the strip at the foot of the screen shows: those of the belt, or the
    /// disciplines at hand while the pane they are dragged from is open.
    pub(super) fn belt_strip_cells(&self) -> u32 {
        if self.discipline_open {
            WHEEL_PLACES as u32
        } else {
            self.status_bar_layout().quick_use_columns.max(1)
        }
    }

    pub(super) fn button_area(
        &self,
        layout: &TouchLayout,
        button: TouchButton,
    ) -> Option<TouchArea> {
        let mut layout = *layout;
        layout.belt_cells = self.belt_strip_cells();
        layout.button(button)
    }

    /// The cell of the strip at the foot of the screen under `point`.
    fn strip_cell_at(&self, point: [f32; 2]) -> Option<u32> {
        if !self.buttons_replace_bar() || !self.play_shown() {
            return None;
        }
        let layout = self.touch_layout()?;
        (0..self.belt_strip_cells()).find(|&cell| {
            self.button_area(&layout, TouchButton::Belt(cell))
                .is_some_and(|area| area.covers(point, 0.0))
        })
    }

    /// The cell of the belt under `point`, when the belt stands among the buttons.
    pub(crate) fn touch_belt_cell_at(&self, point: [f32; 2]) -> Option<u32> {
        self.strip_cell_at(point).filter(|_| !self.discipline_open)
    }

    /// The discipline at hand under `point`, on the bar or among the buttons.
    pub(crate) fn hot_slot_at(&self, point: [f32; 2]) -> Option<i32> {
        if self.buttons_replace_bar() {
            return self
                .strip_cell_at(point)
                .filter(|_| self.discipline_open)
                .and_then(|cell| i32::try_from(cell).ok());
        }
        let (width, height) = self.surface_size()?;
        self.status_bar_layout()
            .discipline_slot_at(width, height, point)
    }

    /// The member whose portrait among the buttons is under `point`.
    fn portrait_at(&self, point: [f32; 2]) -> Option<i32> {
        let layout = self.touch_layout()?;
        let place =
            self.shown_buttons(&layout)
                .into_iter()
                .find_map(|(button, area)| match button {
                    TouchButton::Member(place) if area.covers(point, 0.0) => Some(place),
                    _ => None,
                })?;
        self.status_bar_party_guids().get(place).copied()
    }

    /// A click on the belt, a discipline at hand or a portrait among the buttons, which take
    /// what is held.
    pub(crate) fn click_touch_strip(&mut self) -> bool {
        let Some(cursor) = self.desktop_input.pointer.last_cursor else {
            return false;
        };
        let point = [cursor.x as f32, cursor.y as f32];
        if let Some(slot) = self.touch_belt_cell_at(point) {
            self.click_belt_slot(slot);
        } else if self.buttons_replace_bar()
            && let Some(slot) = self.hot_slot_at(point)
        {
            self.consume_ui_foley_rng("disciplineselect");
            self.select_current_player_discipline_slot(slot);
        } else {
            return false;
        }
        true
    }

    /// Hands the item held to the member whose portrait it is let go over.
    pub(super) fn hand_item_to_portrait(&mut self, point: [f32; 2]) -> bool {
        if !self.current_player_holds_item() {
            return false;
        }
        let Some(member) = self.portrait_at(point) else {
            return false;
        };
        self.inventory_drag_item_guid = None;
        self.inventory_drag_cell_offset = None;
        self.inventory_drag_press_cursor = None;
        self.activate_status_bar_hotspot(member);
        true
    }

    /// The choices of the open wheel or list and where they are.
    pub(super) fn open_choices(&self, layout: &TouchLayout) -> Vec<(TouchButton, TouchArea)> {
        let by_pad = self.hands.led_by == LedBy::Pad && self.play_shown();
        if !self.buttons_shown() && !by_pad {
            return Vec::new();
        }
        if self.hands.wheel.is_some() {
            return (0..WHEEL_PLACES)
                .map(|place| (TouchButton::Wheel(place), self.wheel_area(layout, place)))
                .collect();
        }
        let Some(list) = self.hands.list else {
            return Vec::new();
        };
        let button = match list {
            TouchList::Menu => TouchButton::Menu,
            TouchList::Member(place) => TouchButton::Member(place),
        };
        (0..self.list_rows(list).len())
            .map(|row| (TouchButton::Row(row), layout.list_row(button, row)))
            .collect()
    }

    /// Place `place` of the wheel: round its button, or in the middle of the screen for one
    /// opened with a gamepad.
    pub(super) fn wheel_area(&self, layout: &TouchLayout, place: usize) -> TouchArea {
        if self.hands.led_by == LedBy::Pad {
            let middle = [layout.width * 0.5, layout.height * 0.45];
            layout.wheel_round(middle, place, WHEEL_PLACES)
        } else {
            layout.wheel(place, WHEEL_PLACES)
        }
    }

    pub(super) fn list_rows(&self, list: TouchList) -> Vec<TouchRow> {
        match list {
            TouchList::Menu => vec![
                TouchRow::Quests,
                TouchRow::Character,
                TouchRow::Disciplines,
                TouchRow::GameMenu,
                TouchRow::Console,
            ],
            TouchList::Member(place) => {
                let mut rows = vec![
                    TouchRow::PartyMode(0),
                    TouchRow::PartyMode(1),
                    TouchRow::PartyMode(2),
                    TouchRow::Regroup,
                ];
                if let Some(&member) = self.status_bar_party_guids().get(place) {
                    if member != self.current_player_guid() {
                        rows.push(TouchRow::Follow(member));
                    }
                    if self.discipline_works_on_heads() {
                        rows.push(TouchRow::CastOn(member));
                    }
                }
                rows
            }
        }
    }

    fn discipline_works_on_heads(&self) -> bool {
        self.script_runtime.as_ref().is_some_and(|runtime| {
            runtime
                .selected_discipline_targeting(runtime.current_player_guid())
                .is_some_and(|(flags, _)| flags & DISCIPLINE_TARGET_HEAD != 0)
        })
    }

    fn player_can_feed(&self) -> bool {
        self.discipline_icon("Feed").is_some()
    }

    pub(super) fn press_button(&mut self, button: TouchButton) {
        match button {
            TouchButton::Act => {
                self.desktop_input.pointer.left_button = true;
                self.order_at_aim(false);
            }
            TouchButton::SecondStrike => {
                self.desktop_input.pointer.middle_button = true;
                self.order_at_aim(true);
            }
            _ => {}
        }
    }

    pub(super) fn hold_button(&mut self, _layout: &TouchLayout, button: TouchButton) {
        match button {
            TouchButton::Discipline => self.hands.wheel = Some(None),
            TouchButton::Member(place) => self.hands.list = Some(TouchList::Member(place)),
            _ => {}
        }
    }

    pub(super) fn lead_button(&mut self, layout: &TouchLayout, button: TouchButton, by: [f32; 2]) {
        if button == TouchButton::Discipline
            && let Some(pointed) = &mut self.hands.wheel
        {
            *pointed = layout.wheel_place(by, WHEEL_PLACES);
        }
    }

    pub(super) fn lose_button(&mut self, button: TouchButton) {
        match button {
            TouchButton::Act => self.desktop_input.pointer.left_button = false,
            TouchButton::SecondStrike => self.desktop_input.pointer.middle_button = false,
            TouchButton::Discipline => self.hands.wheel = None,
            _ => {}
        }
    }

    pub(super) fn release_button(
        &mut self,
        layout: &TouchLayout,
        button: TouchButton,
        at: [f32; 2],
        held: bool,
    ) {
        match button {
            TouchButton::Act | TouchButton::SecondStrike => return self.lose_button(button),
            TouchButton::Discipline if held => {
                if let Some(Some(place)) = self.hands.wheel {
                    self.hands.wheel = None;
                    self.choose_wheel_place(place);
                }
                return;
            }
            TouchButton::Member(_) if held => {
                // The finger may have gone on to a row of the list it opened.
                let row = self
                    .open_choices(layout)
                    .into_iter()
                    .find(|(_, area)| area.covers(at, 0.0));
                if let Some((TouchButton::Row(row), _)) = row {
                    self.choose_row(row);
                }
                return;
            }
            _ => {}
        }
        // A finger that has gone off a button has thought better of it.
        let margin = layout.unit * 14.0;
        let area = match button {
            TouchButton::Row(_) | TouchButton::Wheel(_) => self
                .open_choices(layout)
                .into_iter()
                .find_map(|(choice, area)| (choice == button).then_some(area)),
            _ => self.button_area(layout, button),
        };
        if !area.is_some_and(|area| area.covers(at, margin)) {
            return;
        }
        match button {
            TouchButton::Discipline => self.cast_at_aim(),
            TouchButton::Feed => self.feed_on_aim(),
            TouchButton::Belt(cell) if self.discipline_open => {
                self.consume_ui_foley_rng("disciplineselect");
                self.select_current_player_discipline_slot(cell as i32);
            }
            TouchButton::Belt(cell) => {
                if let Some(runtime) = self.script_runtime.as_mut() {
                    let effects = runtime.use_current_player_belt_slot(cell);
                    self.apply_window_script_effects("quick_use_touch", effects);
                }
            }
            TouchButton::Member(place) => {
                if let Some(&member) = self.status_bar_party_guids().get(place) {
                    self.consume_ui_foley_rng("characterchange");
                    self.activate_status_bar_hotspot(member);
                }
            }
            TouchButton::Items => self.press_pane_button(StatusBarPane::Inventory),
            TouchButton::Map => {
                self.consume_ui_foley_rng("buttondepress");
                self.open_chronicle_map();
            }
            TouchButton::Menu if self.side_pane_open() => {
                self.consume_ui_foley_rng("buttondepress");
                self.close_side_panes();
            }
            TouchButton::Menu => {
                self.consume_ui_foley_rng("buttondepress");
                self.hands.list = Some(TouchList::Menu);
            }
            TouchButton::Row(row) => self.choose_row(row),
            TouchButton::Wheel(place) => {
                self.hands.wheel = None;
                self.choose_wheel_place(place);
            }
            TouchButton::Act | TouchButton::SecondStrike => {}
        }
    }

    /// Closes what is open beside the world, each as it is meant to be closed.
    pub(crate) fn close_side_panes(&mut self) {
        if self.buy_sell.is_some() {
            self.close_buy_sell(false);
        } else if self.vault_open {
            self.close_vault();
        } else {
            self.close_status_bar_panes();
        }
    }

    pub(crate) fn choose_wheel_place(&mut self, place: usize) {
        self.consume_ui_foley_rng("disciplineselect");
        if self.select_current_player_discipline_slot(place as i32) {
            self.hands.before_feeding = None;
        }
    }

    fn choose_row(&mut self, row: usize) {
        let Some(list) = self.hands.list.take() else {
            return;
        };
        let Some(&row) = self.list_rows(list).get(row) else {
            return;
        };
        match row {
            TouchRow::Quests => self.press_pane_button(StatusBarPane::Quests),
            TouchRow::Character => self.press_pane_button(StatusBarPane::Character),
            TouchRow::Disciplines => self.press_pane_button(StatusBarPane::Disciplines),
            TouchRow::GameMenu => {
                self.release_touches();
                self.toggle_escape_menu();
            }
            TouchRow::Console => self.toggle_window_console(),
            TouchRow::PartyMode(mode) => {
                self.consume_ui_foley_rng("buttondepress");
                self.activate_party_mode(mode, false);
            }
            TouchRow::Follow(member) => {
                self.consume_ui_foley_rng("buttondepress");
                self.activate_party_active_toggle(member);
            }
            TouchRow::Regroup => {
                self.consume_ui_foley_rng("buttondepress");
                self.activate_party_regroup(true);
            }
            TouchRow::CastOn(member) => {
                self.activate_status_bar_head_target(member);
            }
        }
    }

    /// Whether a button that strikes is held.
    pub(crate) fn strike_button_held(&self) -> bool {
        self.touch_input.button_down(TouchButton::Act)
            || self.touch_input.button_down(TouchButton::SecondStrike)
            || self.pad_strikes()
    }

    /// Goes on striking at whoever is aimed at while the button is held.
    pub(crate) fn repeat_strikes(&mut self) {
        if !self.strike_button_held()
            || self.game_control.has_pending_action()
            || self.combat.swung_player.is_some()
            || self.player_attack_busy()
            || self.player_feeds()
            || !self.aim_is_struck()
        {
            return;
        }
        let alternate = !self.desktop_input.pointer.left_button;
        self.order_at_aim(alternate);
    }

    /// Whether what is aimed at is somebody to strike.
    pub(crate) fn aim_is_struck(&self) -> bool {
        self.hands
            .aim
            .zip(self.player_position_for_interaction())
            .is_some_and(|(aim, position)| self.struck_thing(aim, position))
    }

    fn struck_thing(&self, guid: i32, position: [f32; 3]) -> bool {
        self.script_runtime.as_ref().is_some_and(|runtime| {
            matches!(
                runtime.click_target_for_thing(guid, position),
                Some(ClickTarget::Attack(_))
            )
        })
    }

    /// Acts on what is aimed at as a click on it does, or as one that strikes the other way.
    pub(crate) fn order_at_aim(&mut self, alternate: bool) {
        if !self
            .player
            .as_ref()
            .is_some_and(WindowPlayerState::can_accept_control)
        {
            self.game_control = WindowControlState::default();
            self.stop_player_action();
            return;
        }
        if self.order_ends_player_feeding() {
            return;
        }
        let Some(position) = self.player_position_for_interaction() else {
            return;
        };
        let target = self.hands.aim.and_then(|aim| {
            self.script_runtime
                .as_ref()?
                .click_target_for_thing(aim, position)
        });
        let Some(target) = target else {
            self.refuse_order();
            return;
        };
        self.stick_yields_to_order();
        self.middle_click = alternate;
        self.handle_click_target(target, position);
        self.middle_click = false;
    }

    /// Remembers where the stick is as an order is given, so that it does not undo it.
    pub(crate) fn stick_yields_to_order(&mut self) {
        self.hands.stick_yields = Some(self.walk_stick());
    }

    /// Where the stick leads the player now: nowhere while they strike, or carry out an order
    /// that was given with the stick held where it is.
    pub(crate) fn leading_stick(&mut self) -> [f32; 2] {
        let stick = self.walk_stick();
        if stick == [0.0; 2] {
            return stick;
        }
        if self.player_attack_busy() {
            return [0.0; 2];
        }
        if let Some(given) = self.hands.stick_yields {
            if self.game_control.has_pending_action() && stick_stays(given, stick) {
                return [0.0; 2];
            }
            self.hands.stick_yields = None;
        }
        stick
    }

    /// Which way the player looks for things to act on: where the stick leads, or ahead.
    fn aim_heading(&self) -> Option<[f32; 2]> {
        let stick = self.walk_stick();
        if stick != [0.0; 2] {
            return Some(stick_heading(stick, self.camera.as_ref()?.yaw_radians));
        }
        let (sin, cos) = self.player.as_ref()?.controller.yaw_radians.sin_cos();
        Some([-cos, -sin])
    }

    /// Finds with `find` what is around the player to aim at.
    fn find_aim(
        &self,
        find: impl Fn(&GameRuntime, &AimQuery) -> Option<i32>,
        current: Option<i32>,
    ) -> Option<i32> {
        self.find_aim_towards(self.aim_heading()?, find, current)
    }

    /// Finds with `find` what to aim at for a player who looks along `heading`.
    fn find_aim_towards(
        &self,
        heading: [f32; 2],
        find: impl Fn(&GameRuntime, &AimQuery) -> Option<i32>,
        current: Option<i32>,
    ) -> Option<i32> {
        find(
            self.script_runtime.as_ref()?,
            &AimQuery {
                position: self.player_position_for_interaction()?,
                heading,
                collision: &self.player.as_ref()?.collision,
                swinging_actors: &self.combat.pending_attacks.keys().copied().collect(),
                discipline_casting_actors: &self.active_discipline_casts.keys().copied().collect(),
                current,
            },
        )
    }

    /// Chooses the thing in front of the player to act on. `None` while they are led with a
    /// cursor, or something keeps them from acting.
    pub(crate) fn update_aim(&mut self) -> Option<i32> {
        if !self.led_without_cursor()
            || !self.play_shown()
            || self.window_takes_touches()
            || self.buy_sell.is_some()
            || !self
                .player
                .as_ref()
                .is_some_and(WindowPlayerState::can_accept_control)
        {
            self.hands.aim = None;
            self.hands.locked = None;
            return None;
        }
        // Whom the player was told to strike comes before those who are nearer.
        self.hands.locked = self.hands.locked.filter(|&guid| {
            self.player_position_for_interaction()
                .zip(
                    self.script_runtime
                        .as_ref()
                        .and_then(|runtime| runtime.thing_position(guid)),
                )
                .is_some_and(|(position, spot)| {
                    planar_distance(position, spot) <= LOCK_REACH
                        && self.struck_thing(guid, position)
                })
                || self
                    .find_aim(
                        |runtime, query| runtime.can_be_aimed_at(query, guid).then_some(guid),
                        None,
                    )
                    .is_some()
        });
        self.hands.aim = self
            .hands
            .locked
            .or_else(|| self.find_aim(GameRuntime::aimed_thing, self.hands.aim));
        self.hands.aim
    }

    /// Aims at the next thing to the right or to the left on the screen, and stays with it.
    pub(crate) fn aim_beside(&mut self, to_right: bool) {
        let Some(yaw) = self.camera.as_ref().map(|camera| camera.yaw_radians) else {
            return;
        };
        let next = self.find_aim_towards(
            stick_heading([0.0, 1.0], yaw),
            |runtime, query| runtime.next_aimed_thing(query, to_right),
            self.hands.aim,
        );
        if next.is_some() {
            self.hands.aim = next;
            self.hands.locked = next;
        }
    }

    /// Keeps aiming at `guid` if it is somebody to strike.
    pub(super) fn lock_aim(&mut self, guid: i32) {
        self.hands.aim = Some(guid);
        self.hands.locked = self
            .player_position_for_interaction()
            .is_some_and(|position| self.struck_thing(guid, position))
            .then_some(guid);
    }

    /// Casts the chosen discipline at whoever is in front of the player.
    pub(crate) fn cast_at_aim(&mut self) {
        // The one chosen before a feeding is chosen again.
        if let Some(name) = self.hands.before_feeding.take()
            && self.chosen_discipline().as_deref() == Some("Feed")
        {
            self.select_current_player_named_discipline(&[&name]);
        }
        self.cast_chosen_discipline_at_aim();
    }

    pub(crate) fn feed_on_aim(&mut self) {
        let chosen = self.chosen_discipline();
        if chosen.as_deref() != Some("Feed") {
            self.hands.before_feeding = chosen;
            self.select_current_player_named_discipline(&["Feed"]);
        }
        self.cast_chosen_discipline_at_aim();
    }

    fn chosen_discipline(&self) -> Option<String> {
        let current = status_bar_discipline_slots(self.script_runtime.as_ref()?).1?;
        if current.name.eq_ignore_ascii_case("Feed") {
            return Some("Feed".to_owned());
        }
        Some(current.name)
    }

    fn cast_chosen_discipline_at_aim(&mut self) {
        if !self
            .player
            .as_ref()
            .is_some_and(WindowPlayerState::can_accept_control)
            || self.order_ends_player_feeding()
        {
            return;
        }
        let Some(runtime) = self.script_runtime.as_ref() else {
            return;
        };
        let player_guid = runtime.current_player_guid();
        let Some((flags, _)) = runtime.selected_discipline_targeting(player_guid) else {
            return;
        };
        let target = self.find_aim(GameRuntime::aimed_discipline_target, self.hands.aim);
        let spot = match target.and_then(|guid| runtime.thing_position(guid)) {
            Some(spot) => Some(spot),
            None => self.spot_ahead(),
        };
        let route = discipline_pointer_route(flags);
        let aimless = matches!(
            route,
            DisciplinePointerRoute::Actor
                | DisciplinePointerRoute::ActorOrInventory
                | DisciplinePointerRoute::UnsupportedTarget
        );
        // What works on the party works on the player with nobody else to use it on.
        if aimless && target.is_none() && flags & DISCIPLINE_TARGET_HEAD != 0 {
            self.activate_status_bar_head_target(player_guid);
            return;
        }
        let is_actor = target.is_some_and(|guid| runtime.world_state.actor(guid).is_some());
        let [actor, item] = if is_actor {
            [target.unwrap_or(0), 0]
        } else {
            [0, target.unwrap_or(0)]
        };
        self.stick_yields_to_order();
        self.cast_selected_discipline(route, actor, item, spot);
    }

    /// The floor some way ahead of the player, short of the wall if there is one.
    fn spot_ahead(&self) -> Option<[f32; 3]> {
        const STEPS: usize = 8;
        let from = self.player_position_for_interaction()?;
        let [x, y] = self.aim_heading()?;
        let collision = &self.player.as_ref()?.collision;
        let mut spot = None;
        let mut height = from[2];
        for step in 1..=STEPS {
            let away = SPOT_AHEAD * step as f32 / STEPS as f32;
            let at = [from[0] + x * away, from[1] + y * away];
            let Some(floor) = collision.walk_floor_near(at[0], at[1], height, 40.0, 80.0) else {
                break;
            };
            height = floor.z;
            spot = Some([at[0], at[1], floor.z]);
        }
        spot.or(Some(from))
    }
}

/// Whether a stick held at `now` still points about where it did at `then`.
fn stick_stays(then: [f32; 2], now: [f32; 2]) -> bool {
    if then == [0.0; 2] || now == [0.0; 2] {
        return then == now;
    }
    let turned = then[0].atan2(then[1]) - now[0].atan2(now[1]);
    let turned = turned.sin().atan2(turned.cos()).abs();
    turned <= YIELDS_WITHIN
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stick_held_where_it_was_leaves_an_order_alone() {
        assert!(stick_stays([0.0, 1.0], [0.3, 0.8]));
        assert!(!stick_stays([0.0, 1.0], [1.0, 0.0]));
        assert!(stick_stays([-0.1, -1.0], [0.1, -1.0]));
        // One taken up after the order was given leads at once.
        assert!(!stick_stays([0.0, 0.0], [0.0, 1.0]));
        assert!(stick_stays([0.0, 0.0], [0.0, 0.0]));
    }
}
