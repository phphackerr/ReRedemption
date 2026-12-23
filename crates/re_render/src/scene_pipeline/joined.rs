//! Surfaces of the level that look the same are drawn at once.
//!
//! A level is made of thousands of small surfaces, and what a phone's graphics card spends on one
//! is mostly the draw itself, not its few triangles. So the indices of those with the same
//! textures and settings are laid side by side in a second part of the level's index buffer, and
//! one draw takes all from the first that is in view to the last.

use super::*;
use std::ops::Range;

/// The place of a surface among those it is drawn with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct JoinedPlace {
    pub(crate) group: usize,
    pub(crate) indices: Range<u32>,
}

/// Finds the draws of the level that can be joined. Returns the place of each draw that is, and
/// the indices to put after the level's own.
///
/// Only the lowest layers of solid surfaces are: whichever comes first, the nearest is seen, and
/// the layers above them come later still.
pub(crate) fn join_world_draws(
    items: &[SceneDrawItem],
    world_indices: &[u32],
) -> (Vec<Option<JoinedPlace>>, Vec<u32>) {
    let mut groups = HashMap::<SceneDrawItem, Vec<usize>>::new();
    let mut last_surface = None;
    for (index, item) in items.iter().enumerate() {
        let solid = matches!(
            item.pipeline,
            RenderPipelineKind::World | RenderPipelineKind::WorldFullyLit
        ) && crate::draw_plan::blend_sort_rank(item) == crate::draw_plan::SOLID_RANK;
        if !solid || last_surface.replace(item.draw_index) == Some(item.draw_index) {
            continue;
        }
        let look = SceneDrawItem {
            draw_index: 0,
            batch_index: 0,
            first_index: 0,
            index_count: 0,
            material_bind_index: None,
            ..item.clone()
        };
        groups.entry(look).or_default().push(index);
    }
    let mut groups = groups.into_values().collect::<Vec<_>>();
    groups.retain(|members| members.len() > 1);
    groups.sort_unstable();

    let mut places = vec![None; items.len()];
    let mut joined = Vec::new();
    for (group, members) in groups.into_iter().enumerate() {
        for index in members {
            let item = &items[index];
            let first = item.first_index as usize;
            let Some(indices) = world_indices.get(first..first + item.index_count as usize) else {
                continue;
            };
            let start = (world_indices.len() + joined.len()) as u32;
            joined.extend_from_slice(indices);
            places[index] = Some(JoinedPlace {
                group,
                indices: start..start + item.index_count,
            });
        }
    }
    (places, joined)
}

/// What each group draws in a view: from the first of its surfaces that is shown to the last.
#[derive(Default)]
pub(crate) struct JoinedDraws(Vec<Option<Range<u32>>>);

impl JoinedDraws {
    pub(crate) fn show(&mut self, place: &JoinedPlace) {
        if self.0.len() <= place.group {
            self.0.resize(place.group + 1, None);
        }
        let shown = &mut self.0[place.group];
        *shown = Some(match shown.take() {
            Some(shown) => shown.start.min(place.indices.start)..shown.end.max(place.indices.end),
            None => place.indices.clone(),
        });
    }

    /// The draw of a whole group, for the first of its surfaces that asks.
    pub(crate) fn take(&mut self, place: &JoinedPlace) -> Option<Range<u32>> {
        self.0.get_mut(place.group)?.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn surface(draw_index: usize, texture: usize, first_index: u32) -> SceneDrawItem {
        SceneDrawItem {
            pipeline: RenderPipelineKind::World,
            draw_index,
            batch_index: draw_index as u32,
            first_index,
            index_count: 3,
            base_vertex: 0,
            material_bind_index: Some(draw_index),
            material_pass_slot: Some(0),
            material_pass_index: 0,
            bitmap_texture_index: Some(texture),
            page_flip_texture_indices: Vec::new(),
            page_flip_ms: 0,
            glow_ramp_style: 0,
            flicker_style: 0,
            slide_uv_bits: [0; 2],
            lightmap_texture_index: Some(1),
            lightmap_value: Some(0),
            lightmap_binding_slot: Some(0),
            fully_lit: false,
            add_blend: false,
            sub_blend: false,
            modulate: false,
            mod_plus_dest: false,
            saturate_decal: false,
            alpha_test: false,
            masked: false,
            one_sided: true,
            see_through: false,
        }
    }

    #[test]
    fn surfaces_that_look_the_same_are_drawn_at_once() {
        let indices = (0..12).collect::<Vec<u32>>();
        let items = [
            surface(0, 7, 0),
            surface(1, 8, 3),
            surface(2, 7, 6),
            surface(3, 7, 9),
        ];
        let (places, joined) = join_world_draws(&items, &indices);
        assert_eq!(joined, [0, 1, 2, 6, 7, 8, 9, 10, 11]);
        assert_eq!(places[1], None);
        let place = |index: usize| places[index].as_ref().unwrap();
        assert_eq!(place(2).indices, 15..18);

        let mut draws = JoinedDraws::default();
        draws.show(place(2));
        draws.show(place(3));
        assert_eq!(draws.take(place(2)), Some(15..21));
        assert_eq!(draws.take(place(3)), None);
    }

    #[test]
    fn an_upper_layer_waits_for_the_one_below() {
        let indices = (0..6).collect::<Vec<u32>>();
        let upper = |draw_index, first_index| SceneDrawItem {
            material_pass_index: 1,
            ..surface(draw_index, 9, first_index)
        };
        let items = [surface(0, 7, 0), upper(0, 0), surface(1, 7, 3), upper(1, 3)];
        let (places, _) = join_world_draws(&items, &indices);
        assert!(places[0].is_some() && places[2].is_some());
        assert!(places[1].is_none() && places[3].is_none());
    }
}
