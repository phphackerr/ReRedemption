//! What things have from the scene they first stood in.
use super::*;
use crate::AssetClass;
use std::cell::OnceCell;

/// The records of a scene's thing that say how it is turned, where it is and in which sector.
const SCENE_ANGLES: u32 = 0x01;
const SCENE_PLACE: u32 = 0x02;
const SCENE_SECTOR: u32 = 0x03;

/// Where things come from: the scenes running now, read when first asked for, and the saved
/// campaign for what was brought from elsewhere.
pub(super) struct Origins<'a> {
    runtime: &'a GameRuntime,
    provider: &'a crate::AssetProvider,
    campaign: &'a NsgFile,
    scenes: OnceCell<Vec<Option<re_formats::NsdScene>>>,
}

impl<'a> Origins<'a> {
    pub(super) fn new(
        runtime: &'a GameRuntime,
        provider: &'a crate::AssetProvider,
        campaign: &'a NsgFile,
    ) -> Self {
        Self {
            runtime,
            provider,
            campaign,
            scenes: OnceCell::new(),
        }
    }

    fn scenes(&self) -> &[Option<re_formats::NsdScene>] {
        self.scenes.get_or_init(|| {
            let layers = self.runtime.sessions.iter();
            layers
                .map(|layer| {
                    let blob = self.provider.open(&layer.scene_path, AssetClass::Scene);
                    let blob = blob.ok()?;
                    re_formats::parse_nsd(&blob.resolved_path, &blob.bytes).ok()
                })
                .collect()
        })
    }

    /// A thing as the running scene has it, if it is of the scene.
    fn source(&self, id: i32) -> Option<&re_formats::NsdThing> {
        let guid = u32::try_from(id).ok()?;
        let mut layers = self.runtime.sessions.iter().enumerate();
        let (layer, session) = layers.find(|(_, s)| s.frame_positions.contains_key(&guid))?;
        let index = session.thing_guids.index(guid)?;
        let index = index.checked_sub(session.thing_index_offset)?;
        self.scenes().get(layer)?.as_ref()?.things.get(index)
    }

    /// How a thing stood when it was first put in a scene, if that can be told.
    pub(super) fn first_place(&self, id: i32) -> Option<[f32; 12]> {
        if let Some(&place) = self.runtime.first_places.get(&id) {
            return Some(place);
        }
        let mut carried = self.campaign.party.iter().flat_map(|member| &member.items);
        carried
            .find(|item| item.guid as i32 == id)
            .and_then(|item| item.state.first_place)
            .map(|place| place.map(f32::from_bits))
            .or_else(|| self.source(id).and_then(scene_matrix))
    }

    /// The frames a thing has from the running scene.
    pub(super) fn frames(&self, id: i32) -> Vec<[u8; 24]> {
        let frames = self.source(id).into_iter().flat_map(|thing| &thing.frames);
        frames.map(|frame| frame.raw_record).collect()
    }
}

/// What the scene's last record of a kind says of a thing.
fn scene_record(thing: &re_formats::NsdThing, kind: u32) -> Option<&[u8]> {
    let mut records = thing.template_records.iter().rev();
    let record = records.find(|record| record.record_type == kind)?;
    Some(&record.payload)
}

/// How the scene places a thing.
pub(super) fn scene_matrix(thing: &re_formats::NsdThing) -> Option<[f32; 12]> {
    let vector = |kind| {
        let bytes = scene_record(thing, kind)?.first_chunk::<12>()?;
        Some(std::array::from_fn::<_, 3, _>(|i| {
            f32::from_le_bytes(std::array::from_fn(|byte| bytes[i * 4 + byte]))
        }))
    };
    let angles = vector(SCENE_ANGLES).unwrap_or_default();
    Some(thing_matrix(vector(SCENE_PLACE)?, angles))
}

/// The sector the scene puts a thing in.
pub(super) fn scene_sector(thing: &re_formats::NsdThing) -> Option<u32> {
    let bytes = scene_record(thing, SCENE_SECTOR)?.first_chunk()?;
    Some(u32::from_le_bytes(*bytes))
}

/// The matrix of a thing at `position` turned by `angles`.
pub(crate) fn thing_matrix(position: [f32; 3], angles: [f32; 3]) -> [f32; 12] {
    let mut matrix = re_scene::animation::thing_matrix_from_degrees(angles);
    matrix[9..].copy_from_slice(&position);
    matrix
}
