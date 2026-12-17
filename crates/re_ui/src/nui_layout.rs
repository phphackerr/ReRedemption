//! Screen layouts read from the game's `.nui` files: the art pieces a screen is built from and
//! where its buttons sit, on the 640x480 UI canvas with positions counted up from the bottom.

use crate::*;

/// A screen laid out by a `.nui` file.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct UiLayout {
    pub music: Option<String>,
    /// Art pieces in drawing order.
    pub quads: Vec<UiLayoutQuad>,
    /// Buttons in the order the file lists them.
    pub buttons: Vec<UiLayoutButton>,
    /// Every control of the file, buttons included, in the order it lists them.
    pub elements: Vec<UiLayoutElement>,
}

/// One control of any kind, with the file's attributes for it.
#[derive(Debug, Clone, PartialEq)]
pub struct UiLayoutElement {
    pub kind: String,
    pub name: String,
    /// `[x, y, width, height]` on the canvas.
    pub rect: [f32; 4],
    pub attributes: std::collections::BTreeMap<String, String>,
}

/// One art piece: a material laid over a canvas rectangle.
#[derive(Debug, Clone, PartialEq)]
pub struct UiLayoutQuad {
    pub material: String,
    /// `[x, y, width, height]` on the canvas.
    pub rect: [f32; 4],
}

/// The part `[u0, v0, u1, v1]` of a `texture_size` image (rows top down) that an art piece
/// `rect` big shows. The image lies one texel per canvas unit from its bottom-left corner, so
/// a piece smaller than its image shows the image's bottom-left part; along a side where the
/// piece is larger, the image is stretched over it.
pub fn ui_layout_quad_uv(rect: [f32; 4], texture_size: [u32; 2]) -> [f32; 4] {
    let fraction = |size: f32, texels: u32| {
        if texels == 0 {
            1.0
        } else {
            (size / texels as f32).clamp(0.0, 1.0)
        }
    };
    let u = fraction(rect[2], texture_size[0]);
    let v = fraction(rect[3], texture_size[1]);
    [0.0, 1.0 - v, u, 1.0]
}

/// One button: its name, canvas rectangle, and the images shown while the cursor is over it
/// (rollover) and while it is held down (depressed).
#[derive(Debug, Clone, PartialEq)]
pub struct UiLayoutButton {
    pub name: String,
    /// `[x, y, width, height]` on the canvas.
    pub rect: [f32; 4],
    pub bitmap: Option<String>,
    pub greyed: Option<String>,
    pub rollover: Option<String>,
    pub depressed: Option<String>,
}

impl UiLayout {
    /// The layout of a parsed `.nui` file. Pieces and controls are placed relative to the
    /// screen's own position.
    pub fn from_nui(document: &re_formats::NuiDocument) -> Self {
        let [origin_x, origin_y] = document.position;
        let rect = |position: [i32; 2], size: [i32; 2]| {
            [
                (origin_x + position[0]) as f32,
                (origin_y + position[1]) as f32,
                size[0] as f32,
                size[1] as f32,
            ]
        };
        Self {
            music: document.attributes.get("music").cloned(),
            quads: document
                .quads
                .iter()
                .filter_map(|quad| {
                    Some(UiLayoutQuad {
                        material: quad.material.clone()?,
                        rect: rect(quad.position, quad.size),
                    })
                })
                .collect(),
            buttons: document
                .elements
                .iter()
                .filter(|element| element.kind == "button")
                .map(|element| UiLayoutButton {
                    name: element.name.clone().unwrap_or_default(),
                    rect: rect(element.position, element.size),
                    greyed: element.attributes.get("greyed").cloned(),
                    bitmap: element.attributes.get("bitmap").cloned(),
                    rollover: element.attributes.get("rollover").cloned(),
                    depressed: element.attributes.get("depressed").cloned(),
                })
                .collect(),
            elements: document
                .elements
                .iter()
                .map(|element| UiLayoutElement {
                    kind: element.kind.clone(),
                    name: element.name.clone().unwrap_or_default(),
                    rect: rect(element.position, element.size),
                    attributes: element.attributes.clone(),
                })
                .collect(),
        }
    }

    /// The control called `name`.
    pub fn element(&self, name: &str) -> Option<&UiLayoutElement> {
        self.elements
            .iter()
            .find(|element| element.name.eq_ignore_ascii_case(name))
    }

    /// The canvas rectangle of the control called `name`.
    pub fn element_rect(&self, name: &str) -> Option<[f32; 4]> {
        self.element(name).map(|element| element.rect)
    }

    /// Index of the button called `name`.
    pub fn button_index(&self, name: &str) -> Option<usize> {
        self.buttons
            .iter()
            .position(|button| button.name.eq_ignore_ascii_case(name))
    }

    /// A button's rectangle in window pixels.
    pub fn button_screen_rect(&self, width: u32, height: u32, button: usize) -> Option<[f32; 4]> {
        let rect = self.buttons.get(button)?.rect;
        Some(ui_screen_rect(width as f32, height as f32, rect))
    }

    /// The button under `point`, in window pixels.
    pub fn button_at(&self, width: u32, height: u32, point: [f32; 2]) -> Option<usize> {
        (0..self.buttons.len()).find(|&button| {
            self.button_screen_rect(width, height, button)
                .is_some_and(|[x, y, w, h]| {
                    point[0] >= x && point[0] <= x + w && point[1] >= y && point[1] <= y + h
                })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\
name=sample
pos=10,20
quad mat=Back01 pos=0,0 size=256,128
element button name=okButton pos=5,6 size=100,20 rollover=okOver depressed=okDep flags=0x02
element textbox name=label pos=0,0 size=50,10
";

    #[test]
    fn layout_places_pieces_and_buttons_from_the_file() {
        let layout = UiLayout::from_nui(&re_formats::parse_nui(SAMPLE.as_bytes()));
        assert_eq!(
            layout.quads,
            vec![UiLayoutQuad {
                material: "Back01".to_owned(),
                rect: [10.0, 20.0, 256.0, 128.0],
            }]
        );
        assert_eq!(
            layout.buttons,
            vec![UiLayoutButton {
                name: "okButton".to_owned(),
                rect: [15.0, 26.0, 100.0, 20.0],
                bitmap: None,
                greyed: None,
                rollover: Some("okOver".to_owned()),
                depressed: Some("okDep".to_owned()),
            }]
        );
        assert_eq!(layout.button_index("OKBUTTON"), Some(0));
        assert_eq!(layout.elements.len(), 2);
        assert_eq!(
            layout.element("label").map(|e| e.kind.as_str()),
            Some("textbox")
        );
        assert_eq!(layout.element_rect("label"), Some([10.0, 20.0, 50.0, 10.0]));
    }

    #[test]
    fn buttons_are_hit_in_window_pixels() {
        let layout = UiLayout::from_nui(&re_formats::parse_nui(SAMPLE.as_bytes()));
        // On a 640x480 window the canvas maps one to one, flipped so y counts down.
        assert_eq!(layout.button_at(640, 480, [20.0, 480.0 - 30.0]), Some(0));
        assert_eq!(layout.button_at(640, 480, [5.0, 480.0 - 30.0]), None);
    }
}
