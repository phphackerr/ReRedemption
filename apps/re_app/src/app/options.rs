//! NUI option dialogs and control bindings.
use crate::*;
use Page::{
    Advanced, Controls, Credits, Display, Gameplay, Main, Options as OptionsPage, SinglePlayer,
    Sound,
};
use re_config::{GAME_OPTIONS as GAME, RENDER, Settings};
use re_ui::{FrontendMenuPage as Page, MenuControl, UiLayout, UiLayoutElement as Element};

const MIX: &str = "mixer";
const ROW: f32 = 14.;

#[derive(Default)]
pub(crate) struct Options {
    base: Settings,
    pub(crate) user: Settings,
    // Advanced is nested inside Display. Its OK only commits to the parent.
    snapshots: Vec<Settings>,
    pub(crate) drag: Option<String>,
    pub(crate) pressed: Option<String>,
    modes: Vec<(u32, u32)>,
    first_mode: usize,
    adapter: String,
    driver: String,
}

fn game_key(name: &str) -> Option<(&'static str, bool)> {
    Some(match name {
        "opgpbloodon" => ("NoBlood", false),
        "opgpsubtitling" => ("ForceSubtitles", true),
        "opconmousepitch" => ("MousePitch", true),
        "opconcameraslew" => ("AutoSlew", false),
        "opconrepeatattack" => ("RepeatAttack", true),
        "opconautoquickslot" => ("BackpackAutoLoad", true),
        "opconquickdisc" => ("UseQuickDisc", false),
        "opconquickitems" => ("UseQuickItems", false),
        "opconhealing" => ("CastHealing", true),
        "opconbuff" => ("CastBuff", true),
        "opcondamage" => ("CastDamage", true),
        "opconspecial" => ("CastSpecial", true),
        _ => return None,
    })
}

// Advanced display settings.
fn detail_bit(name: &str) -> Option<(u32, bool)> {
    Some(match name {
        "opdaslvertex" => (1, true),
        "opdasllightmap" => (1, false),
        "opdastyledlights" => (256, false),
        "opdalightblobs" => (4, false),
        "opdabilinear" => (32, false),
        "opdatrilinear" => (32, true),
        "opdareflections" => (16, false),
        "opdahwtrans" => (8, false),
        "opda3dheads" => (512, false),
        _ => return None,
    })
}
fn speaker(name: &str) -> Option<u32> {
    [
        "opso2speakers",
        "opsoheadphones",
        "opsosurround",
        "opso4speakers",
    ]
    .iter()
    .position(|s| *s == name)
    .map(|i| i as u32)
}

impl Options {
    pub(crate) fn new(provider: &re_assets::AssetProvider) -> Self {
        Self {
            base: Settings::load(provider, re_config::GAME_SETTINGS_FILE),
            user: re_config::start_choices()
                .over(Settings::load(provider, re_config::USER_SETTINGS_FILE)),
            ..Default::default()
        }
    }
    /// How many marks the walls may bear at once.
    pub(crate) fn most_marks(&self) -> usize {
        self.number(RENDER, "maxDecals", 450) as usize
    }
    fn number(&self, section: &str, key: &str, default: u32) -> u32 {
        self.user
            .u32(section, key)
            .or_else(|| self.base.u32(section, key))
            .unwrap_or(default)
    }
    fn float(&self, section: &str, key: &str, default: f32) -> f32 {
        self.user
            .float(section, key)
            .or_else(|| self.base.float(section, key))
            .filter(|v| v.is_finite())
            .unwrap_or(default)
    }
    pub(crate) fn console_display(&mut self, cmd: &str, arg: Option<&str>) -> Result<u32> {
        let (key, default, max) = match cmd {
            "numshadows" => ("maxThingShadows", 4, 10),
            _ => ("detailFlags", 32, 1),
        };
        let current = self.number(RENDER, key, default);
        let Some(arg) = arg else {
            return Ok(if cmd == "vertexlight" {
                current & 1
            } else {
                current
            });
        };
        let v = match arg {
            "on" => 1,
            "off" => 0,
            _ => arg.parse::<u32>()?,
        };
        let v = v.min(max);
        self.user.set(
            RENDER,
            key,
            if cmd == "vertexlight" {
                (current & !1) | v
            } else {
                v
            },
        );
        Ok(v)
    }
    pub(crate) fn checked(&self, name: &str) -> bool {
        if let Some((key, default)) = game_key(name) {
            return self.number(GAME, key, default as u32) != 0;
        }
        if let Some((bit, positive)) = detail_bit(name) {
            return (self.number(RENDER, "detailFlags", 32) & bit != 0) == positive;
        }
        if let Some(index) = speaker(name) {
            return self.number(MIX, "speakerType", 0) == index;
        }
        match name {
            "opdabit16" => self.number(RENDER, "screenDepth", 32) == 16,
            "opdabit32" => self.number(RENDER, "screenDepth", 32) != 16,
            _ => false,
        }
    }
    /// What the controls page lets companions do of their own accord.
    pub(crate) fn companion_orders(&self) -> re_game::sim::CompanionOrders {
        re_game::sim::CompanionOrders {
            only_quick_disciplines: self.checked("opconquickdisc"),
            only_quick_items: self.checked("opconquickitems"),
            heal: self.checked("opconhealing"),
            strengthen: self.checked("opconbuff"),
            harm: self.checked("opcondamage"),
            other: self.checked("opconspecial"),
        }
    }
    fn toggle(&mut self, element: &Element) {
        let name = element.name.to_ascii_lowercase();
        let checked = element.attributes.contains_key("radiogroup") || !self.checked(&name);
        if let Some((key, _)) = game_key(&name) {
            self.user.set(GAME, key, checked as u32);
        } else if let Some((bit, positive)) = detail_bit(&name) {
            let flags = self.number(RENDER, "detailFlags", 32);
            self.user.set(
                RENDER,
                "detailFlags",
                if checked == positive {
                    flags | bit
                } else {
                    flags & !bit
                },
            );
            self.user.set(RENDER, "curDetailLevel", 4);
        } else if let Some(index) = speaker(&name) {
            self.user.set(MIX, "speakerType", index);
        } else if matches!(name.as_str(), "opdabit16" | "opdabit32") {
            self.user.set(
                RENDER,
                "screenDepth",
                if name == "opdabit16" { 16 } else { 32 },
            );
        }
    }
    /// Whether the picture's detail is other than `previous` settings had it.
    fn detail_changed(&self, previous: &Settings) -> bool {
        re_config::DETAIL_KEYS.iter().any(|key| {
            let value = |user: &Settings| {
                let value = user.u32(RENDER, key);
                value.or_else(|| self.base.u32(RENDER, key))
            };
            value(&self.user) != value(previous)
        })
    }
    fn level(&self) -> usize {
        re_config::detail_level(&self.user, &self.base)
    }
    fn change_level(&mut self, delta: i32) {
        let level = self.level().saturating_add_signed(delta as isize);
        re_config::change_detail_level(&mut self.user, &self.base, level);
    }
    /// How dense the particles are.
    pub(crate) fn particle_density(&self) -> f32 {
        self.float(RENDER, "particleLOD", 1.)
    }
    /// How much of their finer shape the heads in the status bar keep.
    pub(crate) fn head_detail(&self) -> f32 {
        self.float(RENDER, "uiHeadLOD", 1.)
    }
    pub(crate) fn apply_audio(&self, audio: &mut AudioRuntime) {
        audio.set_output_levels(
            self.float(MIX, "musicVolume", 0.75),
            self.float(MIX, "effectsVolume", 0.75),
        );
    }
    pub(super) fn window_size(&self) -> PhysicalSize<u32> {
        let w = self
            .user
            .u32(RENDER, "screenWidth")
            .unwrap_or(1280)
            .clamp(320, 16384);
        let h = self
            .user
            .u32(RENDER, "screenHeight")
            .unwrap_or(720)
            .clamp(240, 16384);
        PhysicalSize::new(w, h)
    }
    fn mode(&self) -> (u32, u32) {
        let size = self.window_size();
        (size.width, size.height)
    }
    fn mode_limit(&self, layout: &UiLayout) -> usize {
        let rows = layout
            .element_rect("opdisVideoModeList")
            .map_or(1, |r| (r[3] / ROW) as usize);
        self.modes.len().saturating_sub(rows.max(1))
    }
    fn fraction(&self, name: &str, layout: &UiLayout) -> f32 {
        let n = |key, default| self.number(RENDER, key, default) as f32;
        let fraction = match name {
            "opdisgammascroll" => (self.float(RENDER, "gamma", 1.4) - 0.5) / 1.5,
            "opsomusicscroll" => self.float(MIX, "musicVolume", 0.75),
            "opsosoundscroll" => self.float(MIX, "effectsVolume", 0.75),
            "opdamodellodscroll" => n("modelLODIndex", 9) / 9.,
            "opdaheadlodscroll" => self.float(RENDER, "uiHeadLOD", 1.),
            "opdaparticledetailscroll" => self.float(RENDER, "particleLOD", 1.),
            "opdadecalsscroll" => n("maxDecals", 450) / 450.,
            "opdanummipsscroll" => (n("maxMips", 6) - 1.) / 5.,
            "opdamipselectionscroll" => (n("maxMipSize", 256) / 32.).log2() / 4.,
            "opdanumdlscroll" => (n("maxThingLights", 8) - 1.) / 7.,
            "opdanumshadowsscroll" => n("maxThingShadows", 4) / 4.,
            "opdashaddetscroll" => n("shadowDetailIndex", 9) / 9.,
            "opdismodescrollbar" => self.first_mode as f32 / self.mode_limit(layout).max(1) as f32,
            _ => 0.,
        };
        fraction.clamp(0., 1.)
    }
    fn set_fraction(&mut self, name: &str, value: f32, layout: &UiLayout) {
        let steps = |max: f32| (value * max).round() as u32;
        match name {
            "opdisgammascroll" => self.user.set_float(RENDER, "gamma", 0.5 + 1.5 * value),
            "opsomusicscroll" => self.user.set_float(MIX, "musicVolume", value),
            "opsosoundscroll" => self.user.set_float(MIX, "effectsVolume", value),
            "opdamodellodscroll" => self.user.set(RENDER, "modelLODIndex", steps(9.)),
            "opdaheadlodscroll" => self.user.set_float(RENDER, "uiHeadLOD", value),
            "opdaparticledetailscroll" => self.user.set_float(RENDER, "particleLOD", value),
            "opdadecalsscroll" => self.user.set(RENDER, "maxDecals", steps(9.) * 50),
            "opdanummipsscroll" => self.user.set(RENDER, "maxMips", 1 + steps(5.)),
            "opdamipselectionscroll" => self.user.set(RENDER, "maxMipSize", 32u32 << steps(4.)),
            "opdanumdlscroll" => self.user.set(RENDER, "maxThingLights", 1 + steps(7.)),
            "opdanumshadowsscroll" => self.user.set(RENDER, "maxThingShadows", steps(4.)),
            "opdashaddetscroll" => self.user.set(RENDER, "shadowDetailIndex", steps(9.)),
            "opdismodescrollbar" => {
                self.first_mode = steps(self.mode_limit(layout) as f32) as usize
            }
            _ => return,
        }
        if name.starts_with("opda") {
            self.user.set(RENDER, "curDetailLevel", 4);
        }
    }
}

/// The resolutions to choose from on a monitor with this size and these modes. In full screen
/// its size is only the resolution of the moment, and its modes are all it can change to.
fn offered_modes(
    monitor: Option<((u32, u32), Vec<(u32, u32)>)>,
    chosen: (u32, u32),
    full_screen: bool,
) -> Vec<(u32, u32)> {
    let usual = [
        (640, 480),
        (800, 600),
        (1024, 768),
        (1280, 720),
        (1600, 900),
        (1920, 1080),
    ];
    let mut modes = match monitor {
        Some((_, modes)) if full_screen && !modes.is_empty() => modes,
        Some((size, mut modes)) => {
            modes.extend(usual);
            modes.retain(|&(w, h)| w <= size.0 && h <= size.1);
            modes
        }
        None => usual.to_vec(),
    };
    if chosen.0 > 0 && chosen.1 > 0 {
        modes.push(chosen);
    }
    modes.sort_unstable();
    modes.dedup();
    modes
}

fn vertical(e: &Element) -> bool {
    e.attributes.get("vertical").is_some_and(|s| s == "1")
}
fn thumb<'a>(layout: &'a UiLayout, e: &Element) -> Option<&'a Element> {
    layout.element(e.attributes.get("slider")?)
}
fn thumb_rect(e: &Element, t: &Element, f: f32) -> [f32; 4] {
    let [x, y, w, h] = e.rect;
    let [_, _, tw, th] = t.rect;
    if vertical(e) {
        [x, y + (h - th) * (1. - f), tw, th]
    } else {
        [x + (w - tw) * f, y, tw, th]
    }
}
fn slider_value(e: &Element, t: &Element, [px, py]: [f32; 2]) -> f32 {
    let [x, y, w, h] = e.rect;
    let [_, _, tw, th] = t.rect;
    let f = if vertical(e) {
        1. - (py - y - th / 2.) / (h - th).max(1.)
    } else {
        (px - x - tw / 2.) / (w - tw).max(1.)
    };
    let count = quanta(e);
    (f.clamp(0., 1.) * count).round() / count
}
/// How many steps a slider has.
fn quanta(e: &Element) -> f32 {
    e.attributes
        .get("quanta")
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(if e.name.eq_ignore_ascii_case("opdisGammaScroll") {
            15
        } else {
            100
        })
        .max(1) as f32
}

impl WindowShell {
    fn option_point(&self) -> Option<[f32; 2]> {
        let p = self.desktop_input.pointer.last_cursor?;
        let (w, h) = self.surface_size()?;
        Some(re_ui::ui_canvas_point(
            w as f32,
            h as f32,
            [p.x as f32, p.y as f32],
        ))
    }
    fn option_under_cursor(&self, page: Page) -> Option<&Element> {
        let point = self.option_point()?;
        self.frontend_menu_skin
            .as_ref()?
            .layout(page)
            .elements
            .iter()
            .find(|e| {
                matches!(e.kind.as_str(), "checkbox" | "scrollbar" | "textlistbox")
                    && point_in_rect(point, e.rect)
            })
    }
    pub(crate) fn frontend_controls(&self, page: Page) -> Vec<MenuControl> {
        if page == Credits {
            return self.credits.visible_lines();
        }
        let mut out = vec![];
        let Some(skin) = &self.frontend_menu_skin else {
            return out;
        };
        let layout = skin.layout(page);
        let opt = &self.options;
        for e in &layout.elements {
            let name = e.name.to_ascii_lowercase();
            let [x, y, w, h] = e.rect;
            match e.kind.as_str() {
                "checkbox" => {
                    let key = if opt.checked(&name) {
                        "checkedbitmap"
                    } else {
                        "bitmap"
                    };
                    if let Some(image) = e.attributes.get(key) {
                        out.push(MenuControl::Image(e.rect, image.clone()));
                    }
                }
                "scrollbar" => {
                    if let Some(t) = thumb(layout, e)
                        && let Some(image) = t.attributes.get("bitmap")
                    {
                        out.push(MenuControl::Image(
                            thumb_rect(
                                e,
                                t,
                                if matches!(page, Page::Load | Page::Save) {
                                    self.saves.fraction()
                                } else {
                                    opt.fraction(&name, layout)
                                },
                            ),
                            image.clone(),
                        ));
                    }
                }
                "textbox" | "textlistbox" => {
                    if matches!(page, Page::Load | Page::Save) && e.kind == "textlistbox" {
                        self.saves.draw(e, &mut out);
                        continue;
                    }
                    let mut row = |i: usize, s: &str, selected| {
                        let text = s.chars().take(((w - 4.) / 6.) as usize).collect();
                        out.push(MenuControl::Text(
                            [x + 2., y + h - (i + 1) as f32 * ROW, w, ROW],
                            text,
                            selected,
                        ));
                    };
                    match name.as_str() {
                        "opdisdetailstring" | "opdadetailstring" => {
                            let level = opt.level();
                            let label = ["VERY LOW", "LOW", "NORMAL", "HIGH", "CUSTOM"][level];
                            let key = [
                                "ui_detail_verylow",
                                "ui_detail_low",
                                "ui_detail_normal",
                                "ui_detail_high",
                                "ui_detail_custom",
                            ][level];
                            row(
                                0,
                                self.localized_strings
                                    .get(key)
                                    .map(String::as_str)
                                    .unwrap_or(label),
                                true,
                            );
                        }
                        "opdisdevicelist" => row(0, &opt.adapter, true),
                        "opdadriverinfo" => {
                            row(0, &opt.adapter, false);
                            row(1, &opt.driver, false);
                        }
                        "opso3dproviderlist" => row(
                            0,
                            if self.audio.is_some() {
                                "System default (Rodio)"
                            } else {
                                "Audio unavailable"
                            },
                            true,
                        ),
                        "opdisvideomodelist" => {
                            for (i, &(mw, mh)) in opt
                                .modes
                                .iter()
                                .skip(opt.first_mode)
                                .take((h / ROW) as usize)
                                .enumerate()
                            {
                                row(i, &format!("{mw} x {mh}"), opt.mode() == (mw, mh));
                            }
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        out
    }
    pub(super) fn press_option(&mut self, page: Page) {
        let Some(e) = self.option_under_cursor(page) else {
            return;
        };
        let name = e.name.clone();
        match e.kind.as_str() {
            "scrollbar" => {
                self.options.drag = Some(name);
                self.drag_option(page);
            }
            "checkbox" => {
                self.options.pressed = Some(name);
                self.consume_ui_foley_rng("buttondepress");
            }
            "textlistbox" if matches!(page, Page::Load | Page::Save) => {
                let y = self.option_point().unwrap()[1];
                let row = ((e.rect[1] + e.rect[3] - y) / self.saves.height) as usize;
                if row < self.saves.visible && self.saves.select(self.saves.first + row) {
                    self.consume_ui_foley_rng("listselectchanged");
                }
            }
            "textlistbox" if name.eq_ignore_ascii_case("opdisVideoModeList") => {
                let y = self.option_point().unwrap()[1];
                let index = self.options.first_mode + ((e.rect[1] + e.rect[3] - y) / ROW) as usize;
                if let Some(&(w, h)) = self.options.modes.get(index) {
                    self.options.user.set(RENDER, "screenWidth", w);
                    self.options.user.set(RENDER, "screenHeight", h);
                    self.consume_ui_foley_rng("listselectchanged");
                }
            }
            _ => {}
        }
    }
    /// What can be pressed on a page of the menus, on the screen.
    pub(crate) fn frontend_places(&self, page: Page, width: u32, height: u32) -> Vec<[f32; 4]> {
        let Some(skin) = &self.frontend_menu_skin else {
            return Vec::new();
        };
        let layout = skin.layout(page);
        let mut places: Vec<_> = (0..layout.buttons.len())
            .filter(|&button| self.frontend_button_works(page, &layout.buttons[button]))
            .filter_map(|button| layout.button_screen_rect(width, height, button))
            .collect();
        for element in &layout.elements {
            let [x, y, w, h] = element.rect;
            let rows = |count: usize, tall: f32| {
                (0..count).map(move |row| [x, y + h - (row + 1) as f32 * tall, w, tall])
            };
            let mut on_canvas = Vec::new();
            match element.kind.as_str() {
                "checkbox" => on_canvas.push(element.rect),
                "scrollbar" if !vertical(element) => on_canvas.push(element.rect),
                "textlistbox" if matches!(page, Page::Load | Page::Save) => {
                    let left = self.saves.rows.len().saturating_sub(self.saves.first);
                    on_canvas.extend(rows(left.min(self.saves.visible), self.saves.height));
                }
                "textlistbox" if element.name.eq_ignore_ascii_case("opdisVideoModeList") => {
                    let left = self.options.modes.len() - self.options.first_mode;
                    on_canvas.extend(rows(left.min((h / ROW) as usize), ROW));
                }
                _ => {}
            }
            places.extend(
                on_canvas
                    .into_iter()
                    .map(|rect| re_ui::ui_screen_rect(width as f32, height as f32, rect)),
            );
        }
        places
    }

    /// Whether a finger at canvas point `point` pushes the list on a page of the menus along.
    pub(crate) fn frontend_list_at(&self, page: Page, point: [f32; 2]) -> bool {
        self.frontend_menu_skin.as_ref().is_some_and(|skin| {
            skin.layout(page).elements.iter().any(|element| {
                element.kind == "textlistbox"
                    && (matches!(page, Page::Load | Page::Save)
                        || element.name.eq_ignore_ascii_case("opdisVideoModeList"))
                    && point_in_rect(point, element.rect)
            })
        })
    }

    /// How tall a row of the list on a page of the menus is on the canvas.
    pub(crate) fn frontend_list_row_height(&self, page: Page) -> f32 {
        match page {
            Page::Load | Page::Save => self.saves.height,
            _ => ROW,
        }
    }

    /// The boxes to check on a page of the menus, on the screen, each after the area that it
    /// takes with the words before it.
    pub(crate) fn frontend_check_boxes(&self, page: Page) -> Vec<([f32; 4], [f32; 4])> {
        /// The most that the words take.
        const WORDS: f32 = 230.0;
        let (Some(skin), Some((width, height))) = (&self.frontend_menu_skin, self.surface_size())
        else {
            return Vec::new();
        };
        let elements = skin.layout(page).elements.iter();
        let boxes = elements
            .filter(|element| element.kind == "checkbox")
            .map(|element| element.rect)
            .collect::<Vec<_>>();
        let on_screen = |rect| re_ui::ui_screen_rect(width as f32, height as f32, rect);
        boxes
            .iter()
            .map(|&[x, y, w, h]| {
                // The words of the box before it end there.
                let left = boxes
                    .iter()
                    .filter(|other| other[0] < x && (other[1] - y).abs() < h)
                    .map(|other| other[0] + other[2])
                    .fold(x - WORDS, f32::max);
                (
                    on_screen([left, y, x + w - left, h]),
                    on_screen([x, y, w, h]),
                )
            })
            .collect()
    }

    /// Moves the slider under the cursor a step to the right or to the left. Returns whether
    /// there is one.
    pub(crate) fn nudge_option(&mut self, page: Page, way: f32) -> bool {
        const STEP: f32 = 0.1;
        let Some(slider) = self
            .option_under_cursor(page)
            .filter(|e| e.kind == "scrollbar" && !vertical(e))
            .cloned()
        else {
            return false;
        };
        let Some(skin) = &self.frontend_menu_skin else {
            return false;
        };
        let layout = skin.layout(page);
        let Some(thumb) = thumb(layout, &slider) else {
            return false;
        };
        let name = slider.name.to_ascii_lowercase();
        let step = STEP.max(1. / quanta(&slider)) * way.signum();
        let part = (self.options.fraction(&name, layout) + step).clamp(0., 1.);
        let [x, y, w, h] = thumb_rect(&slider, thumb, part);
        let value = slider_value(&slider, thumb, [x + w / 2., y + h / 2.]);
        self.options.set_fraction(&name, value, layout);
        if page == Sound
            && let Some(audio) = &mut self.audio
        {
            self.options.apply_audio(audio);
        }
        if name == "opsosoundscroll" {
            self.consume_ui_foley_rng("volumetest");
        }
        true
    }

    pub(super) fn release_option(&mut self, page: Page) {
        if let Some(name) = self.options.drag.take()
            && name.eq_ignore_ascii_case("opsoSoundScroll")
        {
            self.consume_ui_foley_rng("volumetest");
        }
        if let Some(name) = self.options.pressed.take() {
            if let Some(e) = self
                .option_under_cursor(page)
                .filter(|e| e.name == name)
                .cloned()
            {
                self.options.toggle(&e);
            }
            self.consume_ui_foley_rng("buttonrelease");
        }
    }
    pub(super) fn drag_option(&mut self, page: Page) {
        let Some(p) = self.option_point() else { return };
        let Some(skin) = &self.frontend_menu_skin else {
            return;
        };
        let layout = skin.layout(page);
        let Some(e) = self.options.drag.as_ref().and_then(|s| layout.element(s)) else {
            return;
        };
        if let Some(t) = thumb(layout, e) {
            if matches!(page, Page::Load | Page::Save) {
                self.saves.first =
                    (self.saves.limit() as f32 * slider_value(e, t, p)).round() as usize;
                return;
            }
            self.options
                .set_fraction(&e.name.to_ascii_lowercase(), slider_value(e, t, p), layout);
            if page == Sound
                && let Some(audio) = &mut self.audio
            {
                self.options.apply_audio(audio);
            }
        }
    }
    pub(crate) fn scroll_options(&mut self, page: Page, lines: f32) {
        if matches!(page, Page::Load | Page::Save) {
            self.saves.first = self
                .saves
                .first
                .saturating_add_signed(-lines.round() as isize)
                .min(self.saves.limit());
            if let Some(window) = &self.window {
                window.request_redraw();
            }
        }
        if page == Display
            && let Some(skin) = &self.frontend_menu_skin
        {
            let max = self.options.mode_limit(skin.layout(page));
            self.options.first_mode = self
                .options
                .first_mode
                .saturating_add_signed(-lines.round() as isize)
                .min(max);
            if let Some(window) = &self.window {
                window.request_redraw();
            }
        }
    }
    pub(crate) fn open_frontend(&mut self, page: Page) {
        let Some(layout) = self
            .frontend_menu_skin
            .as_ref()
            .and_then(|s| s.pages.get(&page))
        else {
            return;
        };
        if matches!(page, Page::Load | Page::Save) {
            self.saves
                .refresh(&self.game_data, page, layout, &self.localized_strings);
            if self.hands.led_by == LedBy::Fingers {
                self.saves.widen_rows(layout);
            }
        }
        if matches!(page, Gameplay | Controls | Display | Advanced | Sound) {
            self.options.snapshots.push(self.options.user.clone());
        }
        if page == Display {
            if let Some(renderer) = &self.renderer {
                let info = renderer.adapter_info();
                self.options.adapter = info.name;
                self.options.driver = format!("{:?} {}", info.backend, info.driver);
            }
            let mode = self.options.mode();
            let monitor = self.window.as_ref().and_then(|w| w.current_monitor());
            let modes = offered_modes(
                monitor.map(|monitor| {
                    let modes = monitor.video_modes().map(|mode| mode.size().into());
                    (monitor.size().into(), modes.collect())
                }),
                mode,
                self.engine.display == re_config::DisplayMode::FullScreen,
            );
            self.options.modes = modes;
            self.options.first_mode = self
                .options
                .modes
                .iter()
                .position(|m| *m == mode)
                .unwrap_or(0)
                .min(self.options.mode_limit(layout));
        }
        if page == Credits {
            self.credits = super::credits::CreditsRoll::load(&self.provider);
            self.play_menu_music(page);
        } else if self.frontend_menu == Some(Credits) {
            self.credits = Default::default();
            self.play_menu_music(page);
        }
        self.frontend_menu = Some(page);
        self.frontend_menu_pressed_button = None;
        self.options.pressed = None;
        self.options.drag = None;
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
    fn close_option(&mut self, page: Page, accept: bool) {
        let Some(previous) = self.options.snapshots.pop() else {
            return;
        };
        if !accept {
            self.options.user = previous.clone();
        }
        if page == Advanced {
            self.frontend_menu = Some(Display);
        } else {
            if accept {
                if let Err(err) = self.options.user.save_user(&self.game_data) {
                    self.console
                        .runtime
                        .print(format!("Saving settings failed: {err}"));
                    eprintln!("Saving settings failed: {err}");
                } else {
                    re_config::end_start_choices(self.options.detail_changed(&previous));
                }
                if page == Controls {
                    self.player_camera.mouse_pitch = self.options.checked("opconmousepitch");
                    self.player_camera_auto_slew = self
                        .options
                        .checked("opconcameraslew")
                        .then(re_input::AutoSlew::default);
                    self.repeat_attack = self.options.checked("opconrepeatattack");
                    self.companion_orders = self.options.companion_orders();
                }
                if page == Display && self.options.detail_changed(&previous) {
                    self.warn_about_restart();
                }
                if page == Display
                    && let Some(window) = &self.window
                {
                    let size = self.options.window_size();
                    let (w, h) = (size.width, size.height);
                    if self.engine.display == re_config::DisplayMode::FullScreen {
                        window.set_fullscreen(super::full_screen(
                            self.engine.display,
                            size,
                            window.current_monitor(),
                        ));
                    } else if self.engine.display == re_config::DisplayMode::Window
                        && self.options.user.u32(RENDER, "screenWidth").is_some()
                        && self.options.modes.contains(&(w, h))
                    {
                        super::placement::place(window, size);
                    }
                }
            }
            self.frontend_menu = Some(OptionsPage);
        }
        self.frontend_menu_pressed_button = None;
        self.options.pressed = None;
        self.options.drag = None;
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
    fn close_frontend(&mut self) {
        self.frontend_menu = None;
        self.frontend_menu_pressed_button = None;
        self.options.pressed = None;
        self.options.drag = None;
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
    pub(crate) fn back_option(&mut self, page: Page) {
        match page {
            Main => {}
            // The pause menu stays alive underneath its dialogs to keep the game clock paused.
            Page::Load | OptionsPage if self.escape_menu.is_some() => self.close_frontend(),
            // A game is only saved in play: from the pause menu or at a haven's cross.
            Page::Save => self.close_frontend(),
            Page::Load => self.open_frontend(SinglePlayer),
            SinglePlayer | OptionsPage | Credits => self.open_frontend(Main),
            _ => self.close_option(page, page == Sound),
        }
    }
    pub(super) fn option_button(&mut self, page: Page, name: &str) {
        match name {
            "sploadloadbutton" | "spsavesavebutton" => self.activate_slot(page),
            "sploadbutton" => self.open_frontend(Page::Load),
            "sploadcancelbutton" | "spsavecancelbutton" => self.back_option(page),
            "mmcreditsbutton" => self.open_frontend(Credits),
            "closebutton" if page == Credits => self.open_frontend(Main),
            "mmoptionsbutton" => self.open_frontend(OptionsPage),
            "opgameplaybutton" => self.open_frontend(Gameplay),
            "opcontrolsbutton" => self.open_frontend(Controls),
            "opdisplaybutton" => self.open_frontend(Display),
            "opsoundbutton" => self.open_frontend(Sound),
            "opdisadvancedoptionsbutton" => self.open_frontend(Advanced),
            "opdonebutton" => self.back_option(page),
            "opdisdetailmore" | "opdadetailmore" => self.options.change_level(1),
            "opdisdetailless" | "opdadetailless" => self.options.change_level(-1),
            "opsoexitbutton" | "opconokbutton" | "opgpokbutton" | "opdisokbutton"
            | "opdaokbutton" => self.close_option(page, true),
            "opconcancelbutton" | "opgpcancelbutton" | "opdiscancelbutton" | "opdacancelbutton" => {
                self.close_option(page, false)
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_smaller_full_screen_still_offers_the_larger_ones() {
        let modes = vec![(1920, 1080), (1280, 720), (1920, 1080), (640, 480)];
        let monitor = Some(((1280, 720), modes));
        assert_eq!(
            offered_modes(monitor.clone(), (1280, 720), true),
            [(640, 480), (1280, 720), (1920, 1080)]
        );
        // A window larger than the desktop is of no use.
        assert!(!offered_modes(monitor, (1280, 720), false).contains(&(1920, 1080)));
    }

    #[test]
    fn pause_menus_clear_visible_tooltips_immediately() {
        let mut shell = WindowShell::default();
        shell.escape_menu = Some(WindowEscapeMenu::default());
        for page in [None, Some(OptionsPage), Some(Page::Save), Some(Page::Load)] {
            shell.frontend_menu = page;
            let hint = WindowRolloverDescription {
                text: "item".into(),
                argb: u32::MAX,
                large_lines: vec!["description".into()],
            };
            let now = Instant::now();
            shell
                .rollover_fade
                .update(Some(&hint), false, now - Duration::from_secs(1));
            shell.rollover_fade.update(Some(&hint), false, now);
            assert!(shell.rollover_fade.small().is_some());
            let frame = shell.console_overlay_frame(640, 480);
            assert!(frame.rollover.is_none() && frame.rollover_large.is_none());
        }
    }

    #[test]
    fn pause_dialogs_return_to_pause() {
        let mut shell = WindowShell::default();
        shell.escape_menu = Some(WindowEscapeMenu::default());
        shell.frontend_menu_skin = Some(re_ui::FrontendMenuSkinAssets {
            pages: [Page::Save, Page::Load, OptionsPage, Controls]
                .into_iter()
                .map(|p| (p, UiLayout::default()))
                .collect(),
            materials: Default::default(),
        });
        for (page, button) in [
            (Page::Save, "spsavecancelbutton"),
            (Page::Load, "sploadcancelbutton"),
            (OptionsPage, "opdonebutton"),
        ] {
            for escape in [false, true] {
                shell.open_frontend(page);
                if page == OptionsPage {
                    shell.open_frontend(Controls);
                    shell.back_option(Controls);
                }
                assert_eq!(shell.frontend_menu, Some(page));
                assert!(shell.escape_menu.is_some());
                if escape {
                    shell.back_option(page);
                } else {
                    shell.option_button(page, button);
                }
                assert_eq!(shell.frontend_menu, None);
                assert!(shell.escape_menu.is_some());
            }
        }
    }

    #[test]
    fn a_havens_cross_opens_the_save_screen_and_play_goes_on_after_it() {
        for escape in [false, true] {
            let mut shell = WindowShell::default();
            shell.frontend_menu_skin = Some(re_ui::FrontendMenuSkinAssets {
                pages: [(Page::Save, UiLayout::default())].into_iter().collect(),
                materials: Default::default(),
            });
            shell.apply_script_sequence_events(&[ScriptSequenceEvent::SaveGame]);
            assert_eq!(shell.frontend_menu, Some(Page::Save));
            assert!(shell.escape_menu.is_none());
            shell.sync_game_pause();
            assert!(shell.pausing_screen_open, "the game stands still meanwhile");
            if escape {
                shell.back_option(Page::Save);
            } else {
                shell.option_button(Page::Save, "spsavecancelbutton");
            }
            assert_eq!(shell.frontend_menu, None);
            shell.sync_game_pause();
            assert!(!shell.pausing_screen_open);
        }
    }

    #[test]
    fn empty_load_menu_returns_to_single_player() {
        let mut shell = WindowShell::default();
        shell.frontend_menu_skin = Some(re_ui::FrontendMenuSkinAssets {
            pages: [SinglePlayer, Page::Load]
                .into_iter()
                .map(|p| (p, UiLayout::default()))
                .collect(),
            materials: Default::default(),
        });
        for escape in [false, true] {
            shell.option_button(SinglePlayer, "sploadbutton");
            assert_eq!(shell.frontend_menu, Some(Page::Load));
            if escape {
                shell.back_option(Page::Load);
            } else {
                shell.option_button(Page::Load, "sploadcancelbutton");
            }
            assert_eq!(shell.frontend_menu, Some(SinglePlayer));
        }
    }

    #[test]
    fn options_nested_cancel_restores_display() {
        let mut shell = WindowShell::default();
        shell.frontend_menu_skin = Some(re_ui::FrontendMenuSkinAssets {
            pages: [OptionsPage, Display, Advanced, Controls, Main]
                .into_iter()
                .map(|p| (p, UiLayout::default()))
                .collect(),
            materials: Default::default(),
        });
        shell.option_button(Main, "mmoptionsbutton");
        shell.option_button(OptionsPage, "opdisplaybutton");
        shell.option_button(Display, "opdisdetailless");
        assert_eq!(shell.options.level(), 3);
        shell.option_button(Display, "opdisadvancedoptionsbutton");
        shell.option_button(Advanced, "opdadetailless");
        assert_eq!(shell.options.level(), 2);
        shell.back_option(Advanced);
        assert_eq!(shell.frontend_menu, Some(Display));
        assert_eq!(shell.options.level(), 3);
        shell.option_button(Display, "opdisadvancedoptionsbutton");
        shell.option_button(Advanced, "opdadetailless");
        shell.option_button(Advanced, "opdaokbutton");
        assert_eq!(shell.options.level(), 2);
        assert!(shell.dialog.is_none());
        shell.back_option(Display);
        assert_eq!(shell.options.level(), 4);
        assert_eq!(shell.frontend_menu, Some(OptionsPage));
        assert!(shell.options.snapshots.is_empty());
    }

    #[test]
    fn only_a_change_of_detail_warns_about_a_restart() {
        let mut options = Options::default();
        let before = options.user.clone();
        options.user.set(RENDER, "screenWidth", 800);
        options.user.set(RENDER, "modelLODIndex", 1);
        let after = options.user.clone();
        assert!(options.detail_changed(&before) && !options.detail_changed(&after));
    }

    #[test]
    fn options_restore_custom_profile_and_game_speaker_order() {
        let mut opts = Options::default();
        opts.user.set(RENDER, "modelLODIndex", 9);
        opts.change_level(-1);
        assert_eq!(opts.number(RENDER, "modelLODIndex", 0), 8);
        opts.change_level(1);
        assert_eq!(opts.number(RENDER, "modelLODIndex", 0), 9);
        assert_eq!(speaker("opsoheadphones"), Some(1));
        assert_eq!(speaker("opso4speakers"), Some(3));
    }

    #[test]
    fn options_nui_slider_and_radio() {
        let layout = UiLayout::from_nui(&re_formats::parse_nui(
            br"
element checkbox name=opdaBilinear pos=0,0 size=10,10 radiogroup=6
element scrollslider name=cursor pos=0,0 size=10,10
element scrollbar name=opdaModelLODScroll pos=0,0 size=100,10 slider=cursor quanta=9
",
        ));
        let mut opts = Options::default();
        opts.toggle(&layout.elements[0]);
        assert!(opts.checked("opdabilinear"));
        assert!(!opts.checked("opdatrilinear"));
        assert_eq!(opts.companion_orders(), Default::default());
        let e = &layout.elements[2];
        let t = thumb(&layout, e).unwrap();
        let f = slider_value(e, t, [37., 5.]);
        opts.set_fraction("opdamodellodscroll", f, &layout);
        assert_eq!(opts.user.u32(RENDER, "modelLODIndex"), Some(3));
        assert_eq!(thumb_rect(e, t, f)[0], 30.);
    }
}
