//! GPU buffers, vertex/index data and draw ranges.

use super::*;

pub(crate) fn page_flip_frame_index(
    frame_count: usize,
    page_flip_ms: u32,
    animation_time_ms: u64,
) -> usize {
    if frame_count == 0 || page_flip_ms == 0 {
        return 0;
    }
    ((animation_time_ms / u64::from(page_flip_ms)) as usize) % frame_count
}

impl SceneRenderPipeline {
    pub fn translate_model_drawables_by_thing_indices(
        &mut self,
        queue: &wgpu::Queue,
        updates: &[(usize, [f32; 3])],
    ) -> usize {
        let (moved, changed_silhouette_slots) = self
            .resources
            .translate_model_drawables_by_thing_indices(queue, updates, &self.light_styles);
        if moved != 0 {
            self.update_world_shadowblob_bind_groups(queue);
            if !changed_silhouette_slots.is_empty() {
                self.update_silhouette_shadow_receiver_bind_groups_for_indices(
                    queue,
                    &changed_silhouette_slots,
                );
            }
        }
        moved
    }

    pub fn rotate_model_drawables_around_pivots_by_thing_indices(
        &mut self,
        queue: &wgpu::Queue,
        updates: &[(usize, [f32; 3], [f32; 3])],
    ) -> usize {
        let (moved, changed_silhouette_slots) = self
            .resources
            .rotate_model_drawables_around_pivots_by_thing_indices(
                queue,
                updates,
                &self.light_styles,
            );
        if moved != 0 {
            self.update_world_shadowblob_bind_groups(queue);
            if !changed_silhouette_slots.is_empty() {
                self.update_silhouette_shadow_receiver_bind_groups_for_indices(
                    queue,
                    &changed_silhouette_slots,
                );
            }
        }
        moved
    }

    pub fn set_model_drawable_hidden(&mut self, drawable_index: usize, hidden: bool) -> bool {
        if hidden {
            self.hidden_model_drawable_indices.insert(drawable_index)
        } else {
            self.hidden_model_drawable_indices.remove(&drawable_index)
        }
    }

    pub fn hidden_model_drawable_indices(&self) -> Vec<usize> {
        self.hidden_model_drawable_indices.iter().copied().collect()
    }

    pub(crate) fn model_thing_index_for_draw_item(&self, item: &SceneDrawItem) -> Option<usize> {
        let draw = self.resources.blueprint.draws.get(item.draw_index)?;
        if draw.kind != crate::DrawResourceKind::Model {
            return None;
        }
        let drawable_index = draw.drawable_index?;
        self.resources
            .model_drawables
            .get(drawable_index)
            .map(|drawable| drawable.thing_index)
    }

    pub(crate) fn model_drawable_index_for_draw_item(&self, item: &SceneDrawItem) -> Option<usize> {
        let draw = self.resources.blueprint.draws.get(item.draw_index)?;
        (draw.kind == crate::DrawResourceKind::Model).then_some(draw.drawable_index?)
    }
}
