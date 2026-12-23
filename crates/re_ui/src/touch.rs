//! What stands on the screen for the fingers: buttons, the stick, the belt and the party.

use crate::InventoryOverlayItem;

/// The strip the party's heads are drawn in holds this many members.
pub const TOUCH_HEADS_IN_STRIP: usize = 4;

/// Plain shapes, pictures over them and shapes over those. Everything is in pixels.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TouchOverlayFrame {
    pub under: Vec<TouchShape>,
    pub pictures: Vec<TouchPicture>,
    pub over: Vec<TouchShape>,
    pub heads: Option<TouchHeads>,
}

/// The strip the party's heads are drawn in for their pictures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TouchHeads {
    /// Its size in pixels.
    pub size: [u32; 2],
    /// How many are in the party, and how many of them have a head to draw.
    pub party: usize,
    pub drawn: usize,
}

impl TouchOverlayFrame {
    pub fn is_empty(&self) -> bool {
        self.under.is_empty() && self.pictures.is_empty() && self.over.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum TouchShape {
    /// The part of a disc between two distances from its middle, with soft edges.
    Ring {
        middle: [f32; 2],
        inner: f32,
        outer: f32,
        color: [f32; 4],
    },
    /// A rectangle with its corners rounded.
    Plate {
        rect: [f32; 4],
        corner: f32,
        color: [f32; 4],
    },
    /// A stroke from one spot to another.
    Stroke {
        ends: [[f32; 2]; 2],
        width: f32,
        color: [f32; 4],
    },
    /// A line of text in a rectangle, in its middle or at its left.
    Text {
        rect: [f32; 4],
        text: String,
        color: [f32; 4],
        centered: bool,
    },
    /// A line of what can be said, in the letters of a conversation.
    Speech {
        rect: [f32; 4],
        text: String,
        color: [f32; 4],
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct TouchPicture {
    pub rect: [f32; 4],
    pub source: TouchPictureSource,
    pub opacity: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TouchPictureSource {
    Art(TouchArt),
    /// The icon of a discipline by its name.
    Discipline(String),
    /// The icon of an item on the belt, in its cell.
    BeltItem(InventoryOverlayItem),
    /// The head drawn at this place of the strip for a party of so many.
    Head(usize, usize),
}

/// The game's own pictures the buttons wear.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchArt {
    Strike,
    Take,
    Talk,
    Items,
    Character,
    Disciplines,
    Quests,
    Map,
    Offense,
    Neutral,
    Defense,
    Regroup,
    /// What a gamepad points with.
    Pointer,
}
