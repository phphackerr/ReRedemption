//! Thing template (.not) lookups shared by scene planning and gameplay.

use re_assets::{AssetClass, AssetProvider, DataError};
use re_core::path::with_extension;
use re_formats::{not_modifier_payload_f32, not_modifier_payload_u32, parse_nod, parse_not};
use std::collections::BTreeMap;

pub fn load_default_template_files(
    provider: &AssetProvider,
) -> Result<Vec<re_formats::NotTemplateFile>, DataError> {
    let mut files = Vec::new();
    for name in ["global", "darkAges", "modernDay", "Multiplayer"] {
        let path = format!("{name}.not");
        let blob = provider.open(&path, AssetClass::Template)?;
        files.push(parse_not(&path, &blob.bytes)?);
    }
    Ok(files)
}

#[derive(Debug, Clone, Default)]
pub struct RenderDynamicLightTemplate {
    pub material_name: Option<String>,
    pub color_rgb: Option<[f32; 3]>,
    pub bone_index: Option<u32>,
    pub light_type: Option<u32>,
    pub style_id: Option<u32>,
    pub intensity: Option<f32>,
    pub radius: Option<f32>,
    pub offset: Option<[f32; 3]>,
}

#[derive(Debug, Default)]
pub struct RenderTemplateRefs {
    pub has_model_ref: bool,
    pub model_name: String,
    pub has_motion_set_ref: bool,
    pub motion_set_name: String,
    pub has_head_model_ref: bool,
    pub head_model_name: String,
    pub has_head_motion_set_ref: bool,
    pub head_motion_set_name: String,
    pub has_render_flags: bool,
    pub render_flags: Option<u32>,
    pub has_model_flags: bool,
    pub thing_flags: Option<u32>,
    pub dynamic_light: Option<RenderDynamicLightTemplate>,
    pub twinkle: Option<RenderTwinkleTemplate>,
}

#[derive(Debug, Clone, Default)]
pub struct RenderTwinkleTemplate {
    pub material_name: String,
    pub size: f32,
    pub color_argb: u32,
}

pub fn render_refs_from_modifiers(modifiers: &[re_formats::NotModifier]) -> RenderTemplateRefs {
    let mut refs = RenderTemplateRefs::default();
    for modifier in modifiers {
        match modifier.modifier_type {
            0x04 => {
                refs.has_model_ref = !modifier.payload_string.is_empty();
                refs.model_name = modifier.payload_string.clone();
            }
            0x08 => {
                refs.has_render_flags = true;
                refs.render_flags = Some(not_modifier_payload_u32(modifier));
            }
            0x09 => {
                refs.has_motion_set_ref = !modifier.payload_string.is_empty();
                refs.motion_set_name = modifier.payload_string.clone();
            }
            0x39 => {
                refs.has_head_model_ref = !modifier.payload_string.is_empty();
                refs.head_model_name = modifier.payload_string.clone();
            }
            0x3a => {
                refs.has_head_motion_set_ref = !modifier.payload_string.is_empty();
                refs.head_motion_set_name = modifier.payload_string.clone();
            }
            0x0a => refs.has_model_flags = true,
            0x07 => refs.thing_flags = Some(not_modifier_payload_u32(modifier)),
            0x60 => {
                refs.twinkle
                    .get_or_insert_with(RenderTwinkleTemplate::default)
                    .material_name = modifier.payload_string.clone();
            }
            0x61 => {
                refs.twinkle
                    .get_or_insert_with(RenderTwinkleTemplate::default)
                    .size = not_modifier_payload_f32(modifier);
            }
            0x62 => {
                let r = not_modifier_payload_f32_at(modifier, 0)
                    .round()
                    .clamp(0.0, 255.0) as u32;
                let g = not_modifier_payload_f32_at(modifier, 4)
                    .round()
                    .clamp(0.0, 255.0) as u32;
                let b = not_modifier_payload_f32_at(modifier, 8)
                    .round()
                    .clamp(0.0, 255.0) as u32;
                let a = not_modifier_payload_f32_at(modifier, 12)
                    .round()
                    .clamp(0.0, 255.0) as u32;
                refs.twinkle
                    .get_or_insert_with(RenderTwinkleTemplate::default)
                    .color_argb = a << 24 | r << 16 | g << 8 | b;
            }
            0x79 => {
                refs.dynamic_light
                    .get_or_insert_with(RenderDynamicLightTemplate::default)
                    .intensity = Some(not_modifier_payload_f32(modifier));
            }
            0x7a => {
                if !modifier.payload_string.is_empty() {
                    refs.dynamic_light
                        .get_or_insert_with(RenderDynamicLightTemplate::default)
                        .material_name = Some(modifier.payload_string.clone());
                }
            }
            0x7b => {
                refs.dynamic_light
                    .get_or_insert_with(RenderDynamicLightTemplate::default)
                    .color_rgb = Some(not_modifier_payload_vec3(modifier));
            }
            0x7c => {
                refs.dynamic_light
                    .get_or_insert_with(RenderDynamicLightTemplate::default)
                    .bone_index = Some(not_modifier_payload_u32(modifier));
            }
            0x7d => {
                refs.dynamic_light
                    .get_or_insert_with(RenderDynamicLightTemplate::default)
                    .light_type = Some(not_modifier_payload_u32(modifier));
            }
            0x7e => {
                refs.dynamic_light
                    .get_or_insert_with(RenderDynamicLightTemplate::default)
                    .style_id = Some(not_modifier_payload_u32(modifier));
            }
            0x7f => {
                refs.dynamic_light
                    .get_or_insert_with(RenderDynamicLightTemplate::default)
                    .radius = Some(not_modifier_payload_f32(modifier));
            }
            0x87 => {
                refs.dynamic_light
                    .get_or_insert_with(RenderDynamicLightTemplate::default)
                    .offset = Some(not_modifier_payload_vec3(modifier));
            }
            _ => {}
        }
    }
    refs
}

pub fn not_modifier_payload_vec3(modifier: &re_formats::NotModifier) -> [f32; 3] {
    [
        not_modifier_payload_f32_at(modifier, 0),
        not_modifier_payload_f32_at(modifier, 4),
        not_modifier_payload_f32_at(modifier, 8),
    ]
}

pub fn not_modifier_payload_f32_at(modifier: &re_formats::NotModifier, offset: usize) -> f32 {
    f32::from_le_bytes(
        modifier.payload[offset..offset + 4]
            .try_into()
            .expect("valid NOT f32 payload"),
    )
}

#[derive(Debug, Clone)]
pub struct RenderModelInfo {
    pub materials: Vec<String>,
    pub material_count: usize,
    pub group_count: usize,
    pub group_vertex_count: usize,
    pub vertex_count: u32,
    pub face_count: u32,
    pub groups: Vec<RenderModelGroupInfo>,
}

#[derive(Debug, Clone)]
pub struct RenderModelGroupInfo {
    pub material_id: i32,
    pub first_face: u32,
    pub num_faces: u16,
}

pub fn load_render_model_info(
    provider: &AssetProvider,
    model_name: &str,
    cache: &mut BTreeMap<String, Option<RenderModelInfo>>,
) -> Option<RenderModelInfo> {
    let key = model_name.to_ascii_lowercase();
    if !cache.contains_key(&key) {
        let path = with_extension(model_name, ".nod");
        let loaded = provider
            .open(&path, AssetClass::Model)
            .ok()
            .and_then(|blob| parse_nod(&blob.resolved_path, &blob.bytes).ok())
            .map(|model| RenderModelInfo {
                material_count: model.materials.len(),
                group_count: model.groups.len(),
                group_vertex_count: model
                    .groups
                    .iter()
                    .map(|group| usize::from(group.num_vertices))
                    .sum(),
                vertex_count: model.num_vertices,
                face_count: model.num_faces,
                groups: model
                    .groups
                    .iter()
                    .map(|group| RenderModelGroupInfo {
                        material_id: group.material_id,
                        first_face: group.first_face,
                        num_faces: group.num_faces,
                    })
                    .collect(),
                materials: model.materials,
            });
        cache.insert(key.clone(), loaded);
    }
    cache.get(&key).cloned().flatten()
}

pub fn find_modifier_string(
    modifiers: &[re_formats::NotModifier],
    modifier_type: u32,
) -> Option<String> {
    modifiers
        .iter()
        .find(|modifier| {
            modifier.modifier_type == modifier_type && !modifier.payload_string.is_empty()
        })
        .map(|modifier| modifier.payload_string.clone())
}

pub fn template_candidates_for_thing(thing: &re_formats::NsdThing) -> Vec<String> {
    let mut candidates = Vec::new();
    for record in &thing.template_records {
        let value = trim_zero_string(&record.payload_string);
        if is_useful_string(&value) && !candidates.iter().any(|item| item == &value) {
            candidates.push(value);
        }
    }
    candidates
}

pub fn find_template_thing_type(modifiers: &[re_formats::NotModifier]) -> Option<u32> {
    modifiers
        .iter()
        .find(|modifier| modifier.modifier_type == 0x10)
        .map(not_modifier_payload_u32)
}

pub fn trim_zero_string(value: &str) -> String {
    value.trim_end_matches('\0').to_owned()
}

pub fn is_useful_string(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|byte| (0x20..=0x7e).contains(&byte))
}

pub fn thing_handle_from_index(index: usize) -> u32 {
    u32::try_from(index)
        .ok()
        .and_then(|value| value.checked_add(1))
        .unwrap_or(u32::MAX)
}

/// The guid each thing of a scene goes by, by its index in the scene's things. A thing the table
/// does not list goes by its index plus one, as things of a scene are numbered before any guid
/// is given to them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ThingGuids {
    guids: std::collections::BTreeMap<usize, u32>,
    indices: std::collections::BTreeMap<u32, usize>,
    made: std::collections::BTreeMap<usize, Vec<(MadeFirst, u32)>>,
    overlays: std::collections::BTreeMap<usize, u32>,
}

/// A thing a template makes while its thing is being made, so before the thing takes its own
/// guid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MadeFirst {
    /// An item of a player's profile: its place among the player's starting items, or none
    /// when it found no slot and was dropped.
    Item(Option<usize>),
    /// The overlay, such as a trail, of a weapon put on that has one.
    Overlay,
    /// The weapon the actor fights with when it holds none.
    UnarmedWeapon,
}

impl ThingGuids {
    /// A table giving the `index`-th thing the `index`-th guid.
    pub fn new(guids: Vec<u32>) -> Self {
        let mut table = Self::default();
        for (index, guid) in guids.into_iter().enumerate() {
            table.insert(index, guid);
        }
        table
    }

    /// Lists the `index`-th thing as going by `guid`.
    pub fn insert(&mut self, index: usize, guid: u32) {
        if let Some(old) = self.guids.insert(index, guid) {
            self.indices.remove(&old);
        }
        self.indices.insert(guid, index);
    }

    pub fn len(&self) -> usize {
        self.guids.len()
    }

    /// Whether the table lists the `index`-th thing.
    pub fn contains(&self, index: usize) -> bool {
        self.guids.contains_key(&index)
    }

    /// Each listed thing's index and guid, by index.
    pub fn entries(&self) -> impl Iterator<Item = (usize, u32)> + '_ {
        self.guids.iter().map(|(&index, &guid)| (index, guid))
    }

    pub fn is_empty(&self) -> bool {
        self.guids.is_empty()
    }

    /// The guid of the `index`-th thing.
    pub fn guid(&self, index: usize) -> u32 {
        self.guids
            .get(&index)
            .copied()
            .unwrap_or_else(|| thing_handle_from_index(index))
    }

    /// The index of the thing that goes by `guid`. A guid the table does not list stands for
    /// the thing at its index plus one, unless the table gives that thing another guid.
    pub fn index(&self, guid: u32) -> Option<usize> {
        if let Some(&index) = self.indices.get(&guid) {
            return Some(index);
        }
        let index = usize::try_from(guid).ok()?.checked_sub(1)?;
        (!self.guids.contains_key(&index)).then_some(index)
    }

    /// Records the guids the things made before the `index`-th thing took.
    pub fn set_made(&mut self, index: usize, made: Vec<(MadeFirst, u32)>) {
        if made.is_empty() {
            self.made.remove(&index);
        } else {
            self.made.insert(index, made);
        }
    }

    /// What was made before the `index`-th thing, with the guids it took.
    pub fn made(&self, index: usize) -> &[(MadeFirst, u32)] {
        self.made.get(&index).map_or(&[], Vec::as_slice)
    }

    /// The guid of the unarmed weapon of the `index`-th thing.
    pub fn unarmed_weapon(&self, index: usize) -> Option<u32> {
        self.made(index)
            .iter()
            .find(|(made, _)| *made == MadeFirst::UnarmedWeapon)
            .map(|&(_, guid)| guid)
    }

    /// Records the guid of the overlay the `index`-th thing's weapon made as it entered.
    pub fn set_overlay(&mut self, index: usize, guid: u32) {
        self.overlays.insert(index, guid);
    }

    pub fn overlay(&self, index: usize) -> Option<u32> {
        self.overlays.get(&index).copied()
    }

    /// The guid of the thing numbered `handle` before guids were given: its index plus one.
    pub fn renumber(&self, handle: u32) -> u32 {
        match usize::try_from(handle).ok().and_then(|h| h.checked_sub(1)) {
            Some(index) => self.guid(index),
            None => handle,
        }
    }
}
