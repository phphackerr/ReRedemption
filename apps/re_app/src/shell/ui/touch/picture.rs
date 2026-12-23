//! How the things for the fingers look.

use super::buttons::TouchRow;
use super::*;
use re_input::TouchArea;
use re_ui::{TouchArt, TouchOverlayFrame, TouchPicture, TouchPictureSource, TouchShape};

/// How wide the rim of a button is, in units.
const RIM_WIDTH: f32 = 1.6;
const GROUND: [f32; 4] = [0.03, 0.02, 0.02, 0.44];
const GROUND_PRESSED: [f32; 4] = [0.34, 0.05, 0.03, 0.62];
/// What lies under a list, which has to be read.
const GROUND_LIST: [f32; 4] = [0.05, 0.035, 0.03, 0.86];
const RIM: [f32; 4] = [0.74, 0.64, 0.46, 0.55];
const RIM_BRIGHT: [f32; 4] = [0.98, 0.86, 0.6, 0.95];
const RIM_WARNS: [f32; 4] = [0.9, 0.12, 0.08, 0.95];
const LETTERS: [f32; 4] = [0.93, 0.87, 0.74, 1.0];
/// How long messages stay over the belt, and how long they take to go, in seconds.
const TOLD_FOR: f32 = 7.0;
const TOLD_FADES: f32 = 1.5;
const TOLD_LINES: usize = 3;

/// The drawing of one frame.
struct Picture {
    frame: TouchOverlayFrame,
    opacity: f32,
    unit: f32,
}

impl Picture {
    fn faded(&self, [r, g, b, a]: [f32; 4], part: f32) -> [f32; 4] {
        [r, g, b, (a * self.opacity * part).clamp(0.0, 1.0)]
    }

    /// The ground and the rim of a button.
    fn ground(&mut self, area: TouchArea, fill: [f32; 4], rim: [f32; 4], part: f32) {
        let fill = self.faded(fill, part);
        let rim = self.faded(rim, part);
        let line = self.unit * RIM_WIDTH;
        match area {
            TouchArea::Round(middle, radius) => self.frame.under.extend([
                TouchShape::Ring {
                    middle,
                    inner: 0.0,
                    outer: radius - line,
                    color: fill,
                },
                TouchShape::Ring {
                    middle,
                    inner: radius - line,
                    outer: radius,
                    color: rim,
                },
            ]),
            TouchArea::Square([x, y, width, height]) => {
                let gap = self.unit * 1.0;
                let rect = [x + gap, y + gap, width - gap * 2.0, height - gap * 2.0];
                let inside = [
                    rect[0] + line,
                    rect[1] + line,
                    rect[2] - line * 2.0,
                    rect[3] - line * 2.0,
                ];
                let corner = self.unit * 6.0;
                self.frame.under.extend([
                    TouchShape::Plate {
                        rect,
                        corner,
                        color: [rim[0] * 0.5, rim[1] * 0.5, rim[2] * 0.5, rim[3]],
                    },
                    TouchShape::Plate {
                        rect: inside,
                        corner: corner - line,
                        color: fill,
                    },
                ]);
            }
        }
    }

    /// A picture `size` units big in the middle of `area`.
    fn picture(&mut self, area: TouchArea, size: [f32; 2], source: TouchPictureSource, part: f32) {
        let [x, y] = area.middle();
        let [width, height] = size.map(|side| side * self.unit);
        self.frame.pictures.push(TouchPicture {
            rect: [x - width * 0.5, y - height * 0.5, width, height],
            source,
            // The pictures themselves stay readable on a faint button.
            opacity: (self.opacity.sqrt() * part).clamp(0.0, 1.0),
        });
    }

    /// The icon of a discipline: it fills a round button up to its rim.
    fn discipline(&mut self, area: TouchArea, icon: String) {
        let size = match area {
            TouchArea::Round(_, radius) => [(radius / self.unit - RIM_WIDTH) * 2.0; 2],
            TouchArea::Square(_) => [30.0, 36.0],
        };
        self.picture(area, size, TouchPictureSource::Discipline(icon), 1.0);
    }

    /// Four lines along the edges of a rectangle.
    fn edges(&mut self, [x, y, width, height]: [f32; 4], line: f32) {
        let edge = |rect: [f32; 4]| TouchShape::Plate {
            rect,
            corner: 0.0,
            color: RIM_BRIGHT,
        };
        self.frame.under.extend([
            edge([x, y, width, line]),
            edge([x, y + height - line, width, line]),
            edge([x, y, line, height]),
            edge([x + width - line, y, line, height]),
        ]);
    }

    fn text(&mut self, rect: [f32; 4], text: String, color: [f32; 4], centered: bool) {
        self.frame.over.push(TouchShape::Text {
            rect,
            text,
            color,
            centered,
        });
    }

    fn bar(&mut self, [x, y, width, height]: [f32; 4], part: f32, color: [f32; 4]) {
        let part = if part.is_finite() {
            part.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let back = self.faded([0.0, 0.0, 0.0, 0.7], 1.0);
        let color = self.faded(color, 1.6);
        self.frame.over.push(TouchShape::Plate {
            rect: [x, y, width, height],
            corner: 0.0,
            color: back,
        });
        if part > 0.0 {
            self.frame.over.push(TouchShape::Plate {
                rect: [x, y, width * part, height],
                corner: 0.0,
                color,
            });
        }
    }
}

impl WindowShell {
    /// What stands on the screen for the fingers now.
    pub(crate) fn touch_overlay_frame(&self) -> TouchOverlayFrame {
        let Some(layout) = self.touch_layout() else {
            return TouchOverlayFrame::default();
        };
        let buttons = self.shown_buttons(&layout);
        let mut picture = Picture {
            frame: TouchOverlayFrame::default(),
            opacity: self.hands.settings.opacity,
            unit: layout.unit,
        };
        if self.buttons_replace_bar() && self.play_shown() && !self.window_takes_touches() {
            self.picture_messages(&layout, &mut picture);
        }
        if self.hands.led_by == LedBy::Pad {
            self.picture_pad(&layout, &mut picture);
        }
        if self.answers_wait_for_finger() {
            self.picture_answers(&mut picture);
        }
        if let Some(area) = self.considered_area() {
            picture.edges(area, (layout.unit * RIM_WIDTH * 0.6).max(1.0));
        }
        if buttons.is_empty() {
            return picture.frame;
        }
        if !self.stick_covered(&layout) {
            self.picture_stick(&layout, &mut picture);
        }
        let choosing = self.hands.wheel.is_some() || self.hands.list == Some(TouchList::Menu);
        for (button, area) in buttons {
            let strikes = matches!(
                button,
                TouchButton::Act | TouchButton::SecondStrike | TouchButton::Feed
            );
            // What is open lies over these.
            if choosing
                && (strikes || self.hands.wheel.is_none() && button == TouchButton::Discipline)
            {
                continue;
            }
            self.picture_button(button, area, &mut picture);
        }
        if self.buttons_replace_bar() {
            self.picture_belt(&layout, &mut picture);
        }
        self.picture_choices(&layout, &mut picture);
        picture.frame
    }

    /// The console, when it is there for the fingers.
    pub(crate) fn finger_console_shapes(&self) -> Vec<TouchShape> {
        let (Some(layout), Some(places)) = (self.touch_layout(), self.console_places()) else {
            return Vec::new();
        };
        let Some(row_height) = self.console_row_height() else {
            return Vec::new();
        };
        let unit = layout.unit;
        let mut picture = Picture {
            frame: TouchOverlayFrame::default(),
            opacity: 1.0,
            unit,
        };
        let plate = |rect, color| TouchShape::Plate {
            rect,
            corner: 0.0,
            color,
        };
        let [x, y, width, height] = places.ground;
        picture.frame.under.extend([
            plate(places.ground, [0.02, 0.014, 0.014, 0.88]),
            plate([x, y + height - unit * 1.2, width, unit * 1.2], RIM),
        ]);
        let [x, y, width, height] = places.lines;
        for (row, (kind, text)) in self.shown_console_rows(&places).into_iter().enumerate() {
            let top = y + height - (row + 1) as f32 * row_height;
            let color = re_ui::console_line_color(kind);
            picture.text([x, top, width, row_height], text, color, false);
        }
        picture.ground(
            TouchArea::Square(places.input),
            [0.09, 0.06, 0.05, 1.0],
            RIM,
            1.0,
        );
        let [x, y, width, height] = places.input;
        let inset = unit * 9.0;
        let line = [
            x + inset,
            y + (height - row_height) * 0.5,
            width - inset * 2.0,
            row_height,
        ];
        let (text, color) = if self.console.input.is_empty() && !places.typing {
            let color = [LETTERS[0], LETTERS[1], LETTERS[2], 0.5];
            ("Tap here to type a command".to_owned(), color)
        } else {
            (self.shown_console_input(&places, inset), LETTERS)
        };
        picture.text(line, text, color, false);
        // A cross, and arrows up and down.
        let signs: [([f32; 4], [[[f32; 2]; 2]; 2]); 3] = [
            (
                places.close,
                [[[-9.0, -9.0], [9.0, 9.0]], [[-9.0, 9.0], [9.0, -9.0]]],
            ),
            (
                places.older,
                [[[-9.0, 4.5], [0.6, -5.1]], [[-0.6, -5.1], [9.0, 4.5]]],
            ),
            (
                places.newer,
                [[[-9.0, -4.5], [0.6, 5.1]], [[-0.6, 5.1], [9.0, -4.5]]],
            ),
        ];
        for (rect, strokes) in signs {
            let area = TouchArea::Square(rect);
            picture.ground(area, GROUND_PRESSED, RIM, 1.0);
            let [x, y] = area.middle();
            for ends in strokes {
                picture.frame.over.push(TouchShape::Stroke {
                    ends: ends.map(|[right, down]| [x + right * unit, y + down * unit]),
                    width: unit * 2.6,
                    color: LETTERS,
                });
            }
        }
        let mut shapes = picture.frame.under;
        shapes.append(&mut picture.frame.over);
        shapes
    }

    /// What a gamepad needs on the screen: the chosen cell of the belt, the open wheel and the
    /// pointer.
    fn picture_pad(&self, layout: &TouchLayout, picture: &mut Picture) {
        let size = [layout.width as u32, layout.height as u32];
        if self.status_bar_shown()
            && let Some(cell) = self.chosen_belt_cell()
            && let Some(rect) = self
                .status_bar_layout()
                .quick_use_slot_rect(size[0], size[1], cell)
        {
            let line = (layout.height / 480.0 * 1.4).max(1.0);
            picture.edges(rect, line);
        }
        self.picture_choices(layout, picture);
        // What is held or pulled goes about by itself.
        let pulls =
            self.current_player_holds_item() || self.discipline_pane.drag_discipline_name.is_some();
        if let Some([x, y]) = self.pad_pointer().filter(|_| !pulls) {
            let side = 32.0 * layout.height / 480.0;
            picture.frame.pictures.push(TouchPicture {
                rect: [x, y, side, side],
                source: TouchPictureSource::Art(TouchArt::Pointer),
                opacity: 1.0,
            });
        }
    }

    fn picture_stick(&self, layout: &TouchLayout, picture: &mut Picture) {
        let reach = layout.stick_reach();
        let led = self.touch_input.stick_spots();
        let (middle, knob, part) = match led {
            Some((from, at)) => {
                let way = [at[0] - from[0], at[1] - from[1]];
                let out = way[0].hypot(way[1]).max(0.001);
                let shown = out.min(reach) / out;
                let knob = [from[0] + way[0] * shown, from[1] + way[1] * shown];
                (from, knob, 1.0)
            }
            None => (layout.stick_rest(), layout.stick_rest(), 0.5),
        };
        let line = picture.unit * 1.6;
        let rim = if led.is_some() && self.stick_runs {
            RIM_BRIGHT
        } else {
            RIM
        };
        let ground = picture.faded(GROUND, part * 0.7);
        let rim_color = picture.faded(rim, part);
        let knob_color = picture.faded(rim, part * 0.8);
        picture.frame.under.extend([
            TouchShape::Ring {
                middle,
                inner: 0.0,
                outer: reach,
                color: ground,
            },
            TouchShape::Ring {
                middle,
                inner: reach - line,
                outer: reach,
                color: rim_color,
            },
            TouchShape::Ring {
                middle: knob,
                inner: 0.0,
                outer: picture.unit * 21.0,
                color: knob_color,
            },
        ]);
    }

    fn picture_button(&self, button: TouchButton, area: TouchArea, picture: &mut Picture) {
        let pressed = self.touch_input.button_down(button);
        let fill = if pressed { GROUND_PRESSED } else { GROUND };
        let rim = if pressed { RIM_BRIGHT } else { RIM };
        match button {
            TouchButton::Act => {
                let meaning = self.hands.aim.map(|aim| {
                    self.script_runtime
                        .as_ref()
                        .and_then(|runtime| runtime.pointer_meaning(aim))
                });
                let (art, part) = match meaning {
                    None => (TouchArt::Strike, 0.4),
                    Some(Some(PointerMeaning::Attack)) => (TouchArt::Strike, 1.0),
                    Some(Some(PointerMeaning::Talk)) => (TouchArt::Talk, 1.0),
                    Some(_) => (TouchArt::Take, 1.0),
                };
                let rim = if meaning.is_some() { RIM_BRIGHT } else { rim };
                picture.ground(area, fill, rim, 1.0);
                picture.picture(area, [52.0, 52.0], TouchPictureSource::Art(art), part);
            }
            TouchButton::SecondStrike => {
                picture.ground(area, fill, rim, 1.0);
                picture.picture(
                    area,
                    [33.0, 33.0],
                    TouchPictureSource::Art(TouchArt::Strike),
                    0.75,
                );
                let [x, y] = area.middle();
                let unit = picture.unit;
                let color = picture.faded(LETTERS, 1.0);
                picture.text(
                    [x - unit * 17.0, y + unit * 1.0, unit * 16.0, unit * 15.0],
                    "2".to_owned(),
                    color,
                    true,
                );
            }
            TouchButton::Discipline => {
                let open = self.hands.wheel.is_some();
                let rim = if open { RIM_BRIGHT } else { rim };
                picture.ground(area, fill, rim, 1.0);
                if let Some(icon) = self.shown_discipline_icon() {
                    picture.discipline(area, icon);
                }
            }
            TouchButton::Feed => {
                picture.ground(area, fill, rim, 1.0);
                if let Some(icon) = self.discipline_icon("Feed") {
                    picture.discipline(area, icon);
                }
            }
            TouchButton::Belt(_) => picture.ground(area, fill, rim, 0.8),
            TouchButton::Items => {
                picture.ground(area, fill, rim, 1.0);
                let art = TouchPictureSource::Art(TouchArt::Items);
                picture.picture(area, [30.0, 36.0], art, 1.0);
            }
            TouchButton::Map => {
                picture.ground(area, fill, rim, 1.0);
                let art = TouchPictureSource::Art(TouchArt::Map);
                picture.picture(area, [30.0, 36.0], art, 1.0);
            }
            TouchButton::Menu => {
                let closes = self.side_pane_open();
                let rim = if self.quest_flash_visible {
                    RIM_WARNS
                } else if closes || self.hands.list == Some(TouchList::Menu) {
                    RIM_BRIGHT
                } else {
                    rim
                };
                picture.ground(area, fill, rim, 1.0);
                let [x, y] = area.middle();
                let unit = picture.unit;
                let color = picture.faded(LETTERS, 1.0);
                let stroke = |ends: [[f32; 2]; 2]| TouchShape::Stroke {
                    ends: ends.map(|[right, down]| [x + right * unit, y + down * unit]),
                    width: unit * 2.6,
                    color,
                };
                if closes {
                    picture.frame.over.extend([
                        stroke([[-9.0, -9.0], [9.0, 9.0]]),
                        stroke([[-9.0, 9.0], [9.0, -9.0]]),
                    ]);
                } else {
                    picture
                        .frame
                        .over
                        .extend([-8.0, 0.0, 8.0].map(|down| stroke([[-10.0, down], [10.0, down]])));
                }
            }
            TouchButton::Member(place) => self.picture_member(place, area, picture),
            TouchButton::Row(_) | TouchButton::Wheel(_) => {}
        }
    }

    fn picture_member(&self, place: usize, area: TouchArea, picture: &mut Picture) {
        let rows = self.status_bar_party_rows();
        let (Some(row), TouchArea::Square([x, y, width, height])) = (rows.get(place), area) else {
            return;
        };
        let unit = picture.unit;
        let pressed = self.touch_input.button_down(TouchButton::Member(place));
        let fill = if pressed { GROUND_PRESSED } else { GROUND };
        let rim = if row.selected { RIM_BRIGHT } else { RIM };
        picture.ground(area, fill, rim, 1.0);
        let heads = self.drawn_heads();
        let head = self
            .status_bar_party_guids()
            .get(place)
            .and_then(|&member| heads.iter().position(|&head| head == member));
        if let Some(head) = head {
            let tall = width * 88.0 / 80.0;
            let strip = [width * re_ui::TOUCH_HEADS_IN_STRIP as f32, tall];
            picture.frame.heads = Some(re_ui::TouchHeads {
                size: strip.map(|side| side.round().max(1.0) as u32),
                party: rows.len(),
                drawn: heads.len(),
            });
            let inset = unit * 3.0;
            picture.frame.pictures.push(TouchPicture {
                rect: [
                    x + inset,
                    y + inset * 0.5,
                    width - inset * 2.0,
                    tall - inset * 2.2,
                ],
                source: TouchPictureSource::Head(head, rows.len()),
                opacity: if row.party_active || row.selected {
                    1.0
                } else {
                    0.55
                },
            });
        }
        let part = |value: i32, of: i32| value as f32 / of.max(1) as f32;
        // The colours of the game's own bar.
        let (resource, secondary) = if row.uses_mana_and_faith {
            ([0.56, 0.1, 0.74, 0.95], [0.81, 0.81, 0.81, 0.95])
        } else {
            ([0.7, 0.07, 0.07, 0.95], [0.96, 0.4, 0.0, 0.95])
        };
        let bars = [
            (part(row.health, row.max_health), [0.1, 0.32, 0.72, 0.95]),
            (part(row.resource, row.max_resource), resource),
            (part(row.secondary, row.max_secondary), secondary),
        ];
        let inset = unit * 4.0;
        let thick = unit * 3.0;
        for (index, (part, color)) in bars.into_iter().enumerate() {
            let up = inset + (3 - index) as f32 * (thick + unit);
            picture.bar(
                [x + inset, y + height - up, width - inset * 2.0, thick],
                part,
                color,
            );
        }
    }

    /// What lies in the cells of the strip at the foot of the screen.
    fn picture_belt(&self, layout: &TouchLayout, picture: &mut Picture) {
        let cell_area = |cell: u32| self.button_area(layout, TouchButton::Belt(cell));
        let Some(runtime) = self.script_runtime.as_ref() else {
            return;
        };
        if self.discipline_open {
            for slot in status_bar_discipline_slots(runtime).0 {
                if let Some(area) = u32::try_from(slot.slot).ok().and_then(cell_area) {
                    picture.discipline(area, slot.icon);
                }
            }
            return;
        }
        for item in inventory_overlay_items(runtime) {
            if item.slot_code != 0x200 {
                continue;
            }
            let Some(TouchArea::Square([x, y, width, height])) = cell_area(item.grid_x) else {
                continue;
            };
            let across = width * item.grid_width.max(1) as f32;
            let inset = picture.unit * 3.0;
            picture.frame.pictures.push(TouchPicture {
                rect: [
                    x + inset,
                    y + inset,
                    across - inset * 2.0,
                    height - inset * 2.0,
                ],
                source: TouchPictureSource::BeltItem(item),
                opacity: 1.0,
            });
        }
    }

    /// The answers of a conversation, the one under the finger picked out.
    fn picture_answers(&self, picture: &mut Picture) {
        let under_finger = self
            .desktop_input
            .pointer
            .last_cursor
            .and_then(|cursor| self.conversation_choice_at([cursor.x as f32, cursor.y as f32]))
            .filter(|&answer| self.hands.answer == Some(answer));
        let cards = self.conversation_answer_cards().unwrap_or_default();
        for (index, card) in cards.into_iter().enumerate() {
            let (fill, rim, letters) = if under_finger == Some(index) {
                (
                    GROUND_PRESSED,
                    RIM_BRIGHT,
                    re_ui::CONVERSATION_CHOICE_HOVER_COLOR,
                )
            } else {
                (GROUND_LIST, RIM, re_ui::CONVERSATION_CHOICE_COLOR)
            };
            picture.ground(TouchArea::Square(card.rect), fill, rim, 1.0);
            for (rect, text) in card.lines {
                picture.frame.over.push(TouchShape::Speech {
                    rect,
                    text,
                    color: letters,
                });
            }
        }
    }

    fn picture_choices(&self, layout: &TouchLayout, picture: &mut Picture) {
        let choices = self.open_choices(layout);
        let slots = self
            .script_runtime
            .as_ref()
            .map(|runtime| status_bar_discipline_slots(runtime).0)
            .unwrap_or_default();
        let rows = self
            .hands
            .list
            .map(|list| self.list_rows(list))
            .unwrap_or_default();
        for (button, area) in choices {
            match button {
                TouchButton::Wheel(place) => {
                    let pointed = self.hands.wheel == Some(Some(place))
                        || self.touch_input.button_down(button);
                    let slot = slots.iter().find(|slot| slot.slot == place as i32);
                    let (fill, rim) = if pointed {
                        (GROUND_PRESSED, RIM_BRIGHT)
                    } else {
                        (GROUND_LIST, RIM)
                    };
                    picture.ground(area, fill, rim, if slot.is_some() { 1.0 } else { 0.6 });
                    if let Some(slot) = slot {
                        picture.discipline(area, slot.icon.clone());
                        if pointed {
                            self.picture_wheel_name(layout, &slot.name, picture);
                        }
                    }
                }
                TouchButton::Row(row) => {
                    let Some(&row) = rows.get(row) else {
                        continue;
                    };
                    let fill = if self.touch_input.button_down(button) {
                        GROUND_PRESSED
                    } else {
                        GROUND_LIST
                    };
                    picture.ground(area, fill, RIM, 1.0);
                    self.picture_row(row, area, picture);
                }
                _ => {}
            }
        }
    }

    fn picture_wheel_name(&self, layout: &TouchLayout, name: &str, picture: &mut Picture) {
        let TouchArea::Round([x, y], radius) = self.wheel_area(layout, 0) else {
            return;
        };
        let unit = picture.unit;
        let width = unit * 170.0;
        let rect = [
            (x - width * 0.5).clamp(0.0, (layout.width - width).max(0.0)),
            y - radius - unit * 26.0,
            width,
            unit * 20.0,
        ];
        let color = picture.faded(LETTERS, 1.0);
        picture.text(rect, self.localized_rollover_string(name), color, true);
    }

    fn picture_row(&self, row: TouchRow, area: TouchArea, picture: &mut Picture) {
        let TouchArea::Square([x, y, width, height]) = area else {
            return;
        };
        let (label, source) = match row {
            TouchRow::Quests => ("UI_HINT_QUESTBUTTON", Some(TouchArt::Quests)),
            TouchRow::Character => ("UI_HINT_CHARACTERBUTTON", Some(TouchArt::Character)),
            TouchRow::Disciplines => ("UI_HINT_DISCIPLINEBUTTON", Some(TouchArt::Disciplines)),
            TouchRow::GameMenu => ("Menu", None),
            TouchRow::Console => ("Console", None),
            TouchRow::PartyMode(0) => ("UI_HINT_OFFENSIVE", Some(TouchArt::Offense)),
            TouchRow::PartyMode(1) => ("UI_HINT_NEUTRAL", Some(TouchArt::Neutral)),
            TouchRow::PartyMode(_) => ("UI_HINT_DEFENSIVE", Some(TouchArt::Defense)),
            TouchRow::Follow(_) => ("UI_STATUSIND_HINT", None),
            TouchRow::Regroup => ("UI_HINT_REGROUP", Some(TouchArt::Regroup)),
            TouchRow::CastOn(_) => ("", None),
        };
        let mut source = source.map(TouchPictureSource::Art);
        let mut label = self.localized_rollover_string(label);
        if let TouchRow::CastOn(_) = row
            && let Some(runtime) = self.script_runtime.as_ref()
            && let Some(current) = status_bar_discipline_slots(runtime).1
        {
            label = self.localized_rollover_string(&current.name);
            source = Some(TouchPictureSource::Discipline(current.icon));
        }
        let unit = picture.unit;
        let chosen = match row {
            TouchRow::PartyMode(mode) => {
                self.script_runtime
                    .as_ref()
                    .and_then(GameRuntime::current_player_party_mode)
                    == Some(mode)
            }
            TouchRow::Follow(member) => self
                .status_bar_party_guids()
                .iter()
                .position(|&guid| guid == member)
                .and_then(|place| self.status_bar_party_rows().get(place).cloned())
                .is_some_and(|row| row.party_active),
            TouchRow::Quests => self.quest_flash_visible,
            _ => false,
        };
        if let Some(source) = source {
            let side = unit * 27.0;
            let across = match source {
                TouchPictureSource::Discipline(_) => side * 5.0 / 6.0,
                _ => side,
            };
            picture.frame.pictures.push(TouchPicture {
                rect: [
                    x + unit * 8.0 + (side - across) * 0.5,
                    y + (height - side) * 0.5,
                    across,
                    side,
                ],
                source,
                opacity: 1.0,
            });
        }
        let left = unit * 44.0;
        let tall = unit * 18.0;
        picture.text(
            [
                x + left,
                y + (height - tall) * 0.5,
                width - left - unit * if chosen { 24.0 } else { 6.0 },
                tall,
            ],
            label,
            if chosen { RIM_BRIGHT } else { LETTERS },
            false,
        );
        if chosen {
            picture.frame.over.push(TouchShape::Ring {
                middle: [x + width - unit * 14.0, y + height * 0.5],
                inner: 0.0,
                outer: unit * 3.5,
                color: RIM_BRIGHT,
            });
        }
    }

    /// The last messages, over the belt for a while.
    fn picture_messages(&self, layout: &TouchLayout, picture: &mut Picture) {
        let Some(age) = self.hands.told_at.map(|at| at.elapsed().as_secs_f32()) else {
            return;
        };
        let shows = ((TOLD_FOR - age) / TOLD_FADES).clamp(0.0, 1.0);
        if shows <= 0.0 {
            return;
        }
        let [_, belt, _, _] = layout.belt();
        let unit = picture.unit;
        let tall = unit * 16.0;
        let width = unit * 340.0;
        let lines = self.message_log.last_lines(TOLD_LINES);
        let count = lines.len();
        for (index, (line, [r, g, b, a])) in lines.into_iter().enumerate() {
            let rect = [
                (layout.width - width) * 0.5,
                belt - unit * 4.0 - (count - index) as f32 * tall,
                width,
                tall * 0.92,
            ];
            // Read over a bright floor as well.
            let shade = unit * 0.8;
            let below = [rect[0] + shade, rect[1] + shade, rect[2], rect[3]];
            picture.text(below, line.to_owned(), [0.0, 0.0, 0.0, 0.8 * shows], true);
            picture.text(rect, line.to_owned(), [r, g, b, a * shows], true);
        }
    }

    /// The icon of the player's discipline `name`, if they have it.
    pub(super) fn discipline_icon(&self, name: &str) -> Option<String> {
        let runtime = self.script_runtime.as_ref()?;
        runtime.actor_discipline_icon(runtime.current_player_guid(), name)
    }

    /// The icon of the discipline the button casts.
    fn shown_discipline_icon(&self) -> Option<String> {
        let current = status_bar_discipline_slots(self.script_runtime.as_ref()?).1?;
        if current.name.eq_ignore_ascii_case("Feed")
            && let Some(before) = &self.hands.before_feeding
            && let Some(icon) = self.discipline_icon(before)
        {
            return Some(icon);
        }
        Some(current.icon)
    }
}
