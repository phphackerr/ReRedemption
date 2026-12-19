//! The mouse cursor: what it looks like over the thing it points at.

use crate::*;
use winit::window::CustomCursor;

/// How long the cursor says that an order was refused.
const REFUSAL_SHOWN: Duration = Duration::from_millis(250);

/// The cursor worn by the window.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum CursorLook {
    #[default]
    Plain,
    Attack,
    PickUp,
    Talk,
    Refused,
    /// See-through, worn while the UI draws its own pointer (a held item, a dragged
    /// discipline). Hiding the pointer instead would pin it to the window's centre while the
    /// window confines it.
    Blank,
}

impl CursorLook {
    const PICTURES: [(Self, &str); 5] = [
        (Self::Plain, "cursorDefault"),
        (Self::Attack, "cursorAttack"),
        (Self::PickUp, "cursorPickup"),
        (Self::Talk, "cursorTalk"),
        (Self::Refused, "cursorNegative"),
    ];

    /// The point of the cursor: its tip, or the middle of those that have none.
    fn hotspot(self, [width, height]: [u16; 2]) -> [u16; 2] {
        match self {
            Self::Talk | Self::Refused => [width / 2, height / 2],
            _ => [0, 0],
        }
    }
}

/// The window's cursors, made for one height of the window.
#[derive(Default)]
pub(crate) struct CursorSet {
    made: BTreeMap<CursorLook, CustomCursor>,
    made_for_height: u32,
    worn: Option<CursorLook>,
    /// What the cursor showed last over the world.
    world: CursorLook,
    refused_at: Option<Instant>,
}

impl CursorSet {
    fn refusing(&self) -> bool {
        self.refused_at
            .is_some_and(|at| at.elapsed() < REFUSAL_SHOWN)
    }
}

/// `rgba` drawn `scale` times as big, blended between its pixels.
fn enlarge(rgba: &[u8], [width, height]: [u32; 2], scale: f32) -> (Vec<u8>, [u16; 2]) {
    let size = [width, height].map(|side| ((side as f32 * scale).round() as u32).clamp(1, 1024));
    let at = |x: i64, y: i64| {
        let x = x.clamp(0, i64::from(width) - 1) as usize;
        let y = y.clamp(0, i64::from(height) - 1) as usize;
        &rgba[(y * width as usize + x) * 4..][..4]
    };
    let mut out = Vec::with_capacity((size[0] * size[1] * 4) as usize);
    for y in 0..size[1] {
        for x in 0..size[0] {
            let source = |pixel: u32, side: u32, from: u32| {
                (pixel as f32 + 0.5) * from as f32 / side as f32 - 0.5
            };
            let (sx, sy) = (source(x, size[0], width), source(y, size[1], height));
            let (left, top) = (sx.floor(), sy.floor());
            let mut sum = [0.0f32; 4];
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let part = |whole: f32, exact: f32, step: i64| {
                    let along = exact - whole;
                    if step == 0 { 1.0 - along } else { along }
                };
                let weight = part(left, sx, dx) * part(top, sy, dy);
                let pixel = at(left as i64 + dx, top as i64 + dy);
                // See-through pixels lend no colour to their neighbours.
                let alpha = f32::from(pixel[3]) * weight;
                for channel in 0..3 {
                    sum[channel] += f32::from(pixel[channel]) * alpha;
                }
                sum[3] += alpha;
            }
            for channel in 0..3 {
                out.push((sum[channel] / sum[3].max(f32::EPSILON)).round() as u8);
            }
            out.push(sum[3].round() as u8);
        }
    }
    (out, size.map(|side| side as u16))
}

impl WindowShell {
    /// Makes the cursors as big as the rest of the UI is drawn in a window `height` tall.
    pub(crate) fn make_cursors(&mut self, event_loop: &ActiveEventLoop, height: u32) {
        if self.cursors.made_for_height == height || height == 0 {
            return;
        }
        self.cursors.made_for_height = height;
        self.cursors.worn = None;
        self.cursors.made.clear();
        if let Ok(blank) = CustomCursor::from_rgba(vec![0; 4], 1, 1, 0, 0) {
            let blank = event_loop.create_custom_cursor(blank);
            self.cursors.made.insert(CursorLook::Blank, blank);
        }
        for (look, name) in CursorLook::PICTURES {
            let Ok(blob) = self.provider.open(
                &format!(r"ui\Materials\{name}.tga"),
                re_assets::AssetClass::UiLookup,
            ) else {
                continue;
            };
            let Ok(image) = re_formats::decode_tga(&blob.bytes) else {
                continue;
            };
            let (rgba, size) = enlarge(
                &image.rgba,
                [u32::from(image.width), u32::from(image.height)],
                height as f32 / 480.0,
            );
            let [x, y] = look.hotspot(size);
            if let Ok(source) = CustomCursor::from_rgba(rgba, size[0], size[1], x, y) {
                let cursor = event_loop.create_custom_cursor(source);
                self.cursors.made.insert(look, cursor);
            }
        }
    }

    /// Says with the cursor and a sound that what was asked for cannot be done.
    pub(crate) fn refuse_order(&mut self) {
        self.cursors.refused_at = Some(Instant::now());
        self.consume_ui_foley_rng("negative");
    }

    /// The cursor still says that an order was refused.
    pub(crate) fn order_refused_lately(&self) -> bool {
        self.cursors.refusing()
    }

    /// What the cursor looks like now.
    pub(crate) fn cursor_look(&mut self, ui_draws_pointer: bool) -> CursorLook {
        if self.cursors.refusing() {
            return CursorLook::Refused;
        }
        if ui_draws_pointer {
            self.cursors.world = CursorLook::Plain;
            return CursorLook::Blank;
        }
        let target = self
            .model_rollover_target
            .filter(|_| !self.menu_blocks_rollover() && !self.conversation_ui_open);
        self.cursors.world = match (target, self.script_runtime.as_ref()) {
            (Some(target), Some(runtime)) => match runtime.pointer_meaning(target) {
                Some(PointerMeaning::Attack) => CursorLook::Attack,
                Some(PointerMeaning::PickUp) => CursorLook::PickUp,
                Some(PointerMeaning::Talk) => CursorLook::Talk,
                Some(PointerMeaning::Nothing) => CursorLook::Plain,
                // Over a friend the cursor stays as it was.
                None => self.cursors.world,
            },
            _ => CursorLook::Plain,
        };
        self.cursors.world
    }

    /// Puts the cursor `look` on the window; without its picture the system's own serves.
    /// Returns whether the window wears the picture.
    pub(crate) fn wear_cursor(&mut self, window: &Window, look: CursorLook) -> bool {
        let made = self.cursors.made.get(&look);
        if self.cursors.worn != Some(look) {
            match made {
                Some(cursor) => window.set_cursor(cursor.clone()),
                None => window.set_cursor(winit::window::CursorIcon::Default),
            }
            self.cursors.worn = Some(look);
        }
        made.is_some()
    }

    /// Puts the item in hand into the player's things at `slot`, or refuses: an item still in
    /// hand afterwards had no room there.
    pub(crate) fn place_held_item(&mut self, label: &str, slot: (u32, u32, u32)) {
        let held = self.held_item_guid();
        let Some(runtime) = self.script_runtime.as_mut() else {
            return;
        };
        let effects = runtime.place_current_player_held_inventory_item(slot.0, slot.1, slot.2);
        self.apply_window_script_effects(label, effects);
        if held.is_some() && self.held_item_guid() == held {
            self.refuse_order();
        }
    }

    pub(crate) fn held_item_guid(&self) -> Option<i32> {
        let runtime = self.script_runtime.as_ref()?;
        runtime
            .world_state
            .actor(runtime.current_player_guid())?
            .held_item_guid
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bigger_cursor_keeps_its_colours_at_the_edges() {
        // One red pixel beside one that is see-through and blue underneath.
        let rgba = [200, 0, 0, 255, 0, 0, 255, 0];
        let (big, size) = enlarge(&rgba, [2, 1], 4.0);
        assert_eq!(size, [8, 4]);
        assert_eq!(&big[..4], &[200, 0, 0, 255]);
        assert!(big.chunks(4).all(|pixel| pixel[2] == 0 || pixel[3] == 0));
        assert_eq!(enlarge(&rgba, [2, 1], 1.0).0[..4], rgba[..4]);
    }

    #[test]
    fn swords_point_with_their_tip() {
        assert_eq!(CursorLook::Plain.hotspot([72, 72]), [0, 0]);
        assert_eq!(CursorLook::Talk.hotspot([72, 72]), [36, 36]);
    }
}
