//! Animated model updates and skinning.

use super::*;
use crate::gpu_upload::carry_model_animations;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SceneAnimationUpdateTiming {
    pub total_ms: f32,
    pub light_styles_ms: f32,
    pub visible_model_drawables_ms: f32,
    pub model_animation_ms: f32,
    pub model_light_styles_ms: f32,
    pub material_animation_ms: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SceneModelAnimationSnapshot {
    pub drawable_index: usize,
    pub thing_guid: u32,
    pub animation: crate::ModelAnimationUpload,
    pub animation_start_time_ms: u64,
    pub animation_speed: f32,
    pub looping: bool,
}

impl SceneRenderPipeline {
    pub fn animation_time_ms(&self) -> u64 {
        self.animation_time_ms
    }

    pub fn model_bone_world_matrix_for_thing_guid(
        &mut self,
        thing_guid: u32,
        bone_index: usize,
    ) -> Option<[f32; 12]> {
        self.resources.model_bone_world_matrix_for_thing_guid(
            thing_guid,
            bone_index,
            self.animation_time_ms,
        )
    }

    pub fn model_animation_snapshots(&self) -> Vec<SceneModelAnimationSnapshot> {
        self.resources
            .model_animation_drawables
            .iter()
            .filter_map(|animation| {
                let drawable_index = animation.drawable_index?;
                let drawable = self
                    .resources
                    .model_drawables
                    .iter()
                    .find(|drawable| drawable.drawable_index == drawable_index)?;
                Some(SceneModelAnimationSnapshot {
                    drawable_index,
                    thing_guid: drawable.thing_guid,
                    animation: animation.animation.clone(),
                    animation_start_time_ms: animation.animation_start_time_ms,
                    animation_speed: animation.animation_speed,
                    looping: animation.looping,
                })
            })
            .collect()
    }

    /// Shows the models as `previous` left them. The clips that things play once when they come
    /// into being start now; the models in `changed` start theirs afresh.
    pub(crate) fn carry_animations_from(
        &mut self,
        queue: &wgpu::Queue,
        previous: &Self,
        changed: &[usize],
    ) {
        let now = previous.animation_time_ms;
        for drawable in &mut self.resources.model_animation_drawables {
            if !drawable.looping {
                drawable.animation_start_time_ms = now;
            }
        }
        carry_model_animations(
            &mut self.resources.model_animation_drawables,
            &previous.resources.model_animation_drawables,
            &self.resources.model_drawables,
            changed,
        );
        self.animation_time_ms = now;
        self.animation_last_time_ms = previous.animation_last_time_ms;
        self.write_animated_materials(queue);
    }

    /// The models in view, or none if everything is. A model that casts a shadow counts as
    /// well until it has been posed for the first time, for the shadow may be in view.
    fn model_drawables_to_pose(&self) -> Option<BTreeSet<usize>> {
        let mut drawables = self.visible_model_drawable_indices()?;
        let shadows = &self.resources.silhouette_shadows;
        drawables.extend(self.unposed_model_drawables.iter().filter(|&&index| {
            let drawable = self.resources.model_drawables.get(index);
            drawable.is_some_and(|drawable| {
                let casts = |shadow: &SilhouetteShadowUpload| {
                    shadow.alpha > 0.0 && shadow.thing_index == drawable.thing_index
                };
                shadows.iter().any(casts)
            })
        }));
        Some(drawables)
    }

    /// Poses for the first time those of `drawables` that stand still for now: a model that
    /// was never posed at all has nothing to stand in.
    fn pose_frozen_models_once(
        &mut self,
        queue: &wgpu::Queue,
        drawables: Option<&BTreeSet<usize>>,
    ) {
        let is_due = |index: &usize| drawables.is_none_or(|drawables| drawables.contains(index));
        if let Some(frozen) = &self.frozen_model_thing_guids {
            let due = self
                .unposed_model_drawables
                .iter()
                .filter(|index| is_due(index))
                .filter(|&&index| {
                    let drawable = self.resources.model_drawables.get(index);
                    drawable.is_some_and(|drawable| frozen.contains(&drawable.thing_guid))
                })
                .copied()
                .collect::<BTreeSet<_>>();
            if !due.is_empty() {
                self.resources.update_model_animations(
                    queue,
                    self.animation_time_ms,
                    Some(&due),
                    None,
                );
            }
        }
        self.unposed_model_drawables.retain(|index| !is_due(index));
    }

    /// Puts back at `animation_time_ms` what a drawable showed in `snapshot`, which was paused
    /// for `paused_ms`: the clip picks up where it stopped, fading in from the pose shown now.
    pub fn resume_model_animation_snapshot(
        &mut self,
        queue: &wgpu::Queue,
        snapshot: &SceneModelAnimationSnapshot,
        animation_time_ms: u64,
        paused_ms: u64,
    ) -> bool {
        self.resources.resume_model_animation_for_drawable_index(
            queue,
            snapshot.drawable_index,
            snapshot.animation.clone(),
            animation_time_ms,
            snapshot.animation_start_time_ms.saturating_add(paused_ms),
            snapshot.animation_speed,
            snapshot.looping,
        )
    }

    /// Takes the clip a thing plays to `frame`, from where it carries on. Returns whether it
    /// plays any.
    pub fn move_model_animation_to_frame(
        &mut self,
        thing_guid: u32,
        frame: f32,
        animation_time_ms: u64,
    ) -> bool {
        self.resources
            .move_model_animation_to_frame(thing_guid, frame, animation_time_ms)
    }

    pub fn set_model_animation_for_thing_guid(
        &mut self,
        queue: &wgpu::Queue,
        thing_guid: u32,
        animation: crate::ModelAnimationUpload,
        animation_time_ms: u64,
        speed: f32,
    ) -> bool {
        self.resources.set_model_animation_for_thing_guid(
            queue,
            thing_guid,
            animation,
            animation_time_ms,
            speed,
        )
    }

    pub fn set_model_animation_for_thing_guid_with_looping(
        &mut self,
        queue: &wgpu::Queue,
        thing_guid: u32,
        animation: crate::ModelAnimationUpload,
        animation_time_ms: u64,
        speed: f32,
        looping: bool,
    ) -> bool {
        self.resources
            .set_model_animation_for_thing_guid_with_looping(
                queue,
                thing_guid,
                animation,
                animation_time_ms,
                speed,
                looping,
            )
    }

    pub fn set_model_lipsync_for_thing_guid(
        &mut self,
        thing_guid: u32,
        sample: Option<crate::ModelLipsyncSample>,
    ) {
        self.resources
            .set_model_lipsync_for_thing_guid(thing_guid, sample);
    }

    pub fn set_model_animation_for_drawable_index(
        &mut self,
        queue: &wgpu::Queue,
        drawable_index: usize,
        animation: crate::ModelAnimationUpload,
        animation_time_ms: u64,
        speed: f32,
    ) -> bool {
        self.resources.set_model_animation_for_drawable_index(
            queue,
            drawable_index,
            animation,
            animation_time_ms,
            speed,
        )
    }

    pub fn set_model_animation_for_drawable_index_with_looping(
        &mut self,
        queue: &wgpu::Queue,
        drawable_index: usize,
        animation: crate::ModelAnimationUpload,
        animation_time_ms: u64,
        speed: f32,
        looping: bool,
    ) -> bool {
        self.resources
            .set_model_animation_for_drawable_index_with_looping(
                queue,
                drawable_index,
                animation,
                animation_time_ms,
                speed,
                looping,
            )
    }

    pub fn last_animation_update_timing(&self) -> SceneAnimationUpdateTiming {
        self.last_animation_update_timing
    }

    pub fn has_material_animation(&self) -> bool {
        if self.resources.blueprint.sky_animation.is_some() {
            return true;
        }
        if !self.resources.model_light_style_vertices.is_empty() {
            return true;
        }
        if !self.resources.blueprint.world_dynamic_lights.is_empty() {
            return true;
        }
        if !self.resources.model_animation_drawables.is_empty() {
            return true;
        }
        !self.animated_material_bind_group_indices.is_empty()
    }

    pub fn set_animation_time_ms(
        &mut self,
        queue: &wgpu::Queue,
        animation_time_ms: u64,
        frozen_model_thing_guids: Option<&BTreeSet<u32>>,
    ) -> Vec<(u32, u32)> {
        let total_start = Instant::now();
        let previous_animation_time_ms = self.animation_last_time_ms.replace(animation_time_ms);
        let delta_ms = previous_animation_time_ms.map_or(animation_time_ms as f32, |last| {
            animation_time_ms.saturating_sub(last) as f32
        });
        self.animation_time_ms = animation_time_ms;

        let crossed_animation_events = previous_animation_time_ms.map_or_else(Vec::new, |last| {
            self.resources.model_animation_events_crossed(
                last,
                animation_time_ms,
                frozen_model_thing_guids,
            )
        });

        let light_styles_start = Instant::now();
        let previous_light_style_values =
            std::array::from_fn::<_, 10, _>(|index| self.light_styles.value(index as u32));
        self.light_styles.update_ms(delta_ms.min(50.0));
        let light_styles_changed = (1..10).any(|index| {
            (self.light_styles.value(index as u32) - previous_light_style_values[index]).abs()
                > 1.0e-6
        });
        if light_styles_changed || std::mem::take(&mut self.thing_lights_changed) {
            let (changed_rough_casters, changed_silhouette_slots) = self
                .resources
                .update_rough_shadow_light_styles(queue, &self.light_styles);
            if changed_rough_casters != 0 {
                self.update_world_shadowblob_bind_groups(queue);
            }
            if !changed_silhouette_slots.is_empty() {
                self.update_silhouette_shadow_receiver_bind_groups_for_indices(
                    queue,
                    &changed_silhouette_slots,
                );
            }
        }
        let light_styles_ms = elapsed_ms(light_styles_start);

        let visible_model_drawables_start = Instant::now();
        let visible_model_drawables = self.model_drawables_to_pose();
        let visible_model_drawables_ms = elapsed_ms(visible_model_drawables_start);

        let model_animation_start = Instant::now();
        self.frozen_model_thing_guids = frozen_model_thing_guids.cloned();
        self.pose_frozen_models_once(queue, visible_model_drawables.as_ref());
        self.resources.update_model_animations(
            queue,
            animation_time_ms,
            visible_model_drawables.as_ref(),
            frozen_model_thing_guids,
        );
        let model_animation_ms = elapsed_ms(model_animation_start);

        let model_light_styles_start = Instant::now();
        self.resources.update_model_light_styles(
            queue,
            &self.light_styles,
            visible_model_drawables.as_ref(),
        );
        self.resources.relight_models_near_thing_lights(
            queue,
            &self.light_styles,
            visible_model_drawables.as_ref(),
        );
        let model_light_styles_ms = elapsed_ms(model_light_styles_start);
        self.posed_model_drawables = visible_model_drawables;

        let material_animation_start = Instant::now();
        self.write_animated_materials(queue);
        let material_animation_ms = elapsed_ms(material_animation_start);

        self.last_animation_update_timing = SceneAnimationUpdateTiming {
            total_ms: elapsed_ms(total_start),
            light_styles_ms,
            visible_model_drawables_ms,
            model_animation_ms,
            model_light_styles_ms,
            material_animation_ms,
        };
        crossed_animation_events
    }

    /// Moves on the materials that slide, flip, glow or flicker.
    fn write_animated_materials(&self, queue: &wgpu::Queue) {
        for index in &self.animated_material_bind_group_indices {
            let Some(uniform) = self.material_params_uniform_for_draw_bind_group(*index) else {
                continue;
            };
            let set = &self.draw_bind_groups[*index];
            set.params.write(queue, &uniform);
        }
        for material in self.shell_material_bind_groups.values() {
            if !material.draw.has_animation() {
                continue;
            }
            let seconds = self.animation_time_ms as f32 / 1000.0;
            let glow_scale = if material.draw.glow_ramp_style == 0 {
                1.0
            } else {
                f32::from(self.light_styles.byte_value(material.draw.glow_ramp_style)) / 255.0
            };
            let uniform = MaterialParamsUniform {
                base_uv_offset: [
                    uv_scroll_fraction(material.draw.slide_uv_per_second[0] * seconds),
                    uv_scroll_fraction(material.draw.slide_uv_per_second[1] * seconds),
                ],
                model_light_scale: material.draw.model_light_scale,
                lightblob_color_scale: [glow_scale, glow_scale, glow_scale, 1.0],
                ..default_material_params_uniform()
            };
            material.draw.params.write(queue, &uniform);
        }
    }

    /// Poses the models that came into view since the scene was animated. Only models in view
    /// are posed each frame, so after the camera cuts elsewhere the ones it finds there would
    /// otherwise show the pose they were last seen in, or none at all.
    pub(crate) fn pose_models_coming_into_view(&mut self, queue: &wgpu::Queue) {
        let Some(posed) = &self.posed_model_drawables else {
            return;
        };
        let Some(visible) = self.model_drawables_to_pose() else {
            return;
        };
        let coming = visible.difference(posed).copied().collect::<BTreeSet<_>>();
        if coming.is_empty() {
            return;
        }
        self.pose_frozen_models_once(queue, Some(&coming));
        self.resources.update_model_animations(
            queue,
            self.animation_time_ms,
            Some(&coming),
            self.frozen_model_thing_guids.as_ref(),
        );
        self.resources
            .update_model_light_styles(queue, &self.light_styles, Some(&coming));
        if let Some(posed) = &mut self.posed_model_drawables {
            posed.extend(coming);
        }
    }
}
