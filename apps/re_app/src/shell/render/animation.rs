//! Model animation sync.

use super::*;

pub(crate) fn arrow_mesh_hidden_for_animation_event(tag_type: u32) -> Option<bool> {
    (tag_type == 8).then_some(false)
}

pub(crate) fn keytag_value_for_animation_event(tag_type: u32) -> Option<i32> {
    (13..=15)
        .contains(&tag_type)
        .then(|| i32::try_from(tag_type - 13).expect("keytag range fits i32"))
}

/// The sound a model makes of its own at a tag in its clip: a body hitting the ground, the beat
/// of a wing, or whatever it does in a clip of its own, like drawing a sword.
pub(crate) fn foley_mode_for_animation_event(tag_type: u32) -> Option<&'static str> {
    match tag_type {
        7 => Some("death_bodyfall"),
        9 => Some("flap"),
        11 => Some("anim_idle"),
        12 => Some("anim_idle2"),
        _ => None,
    }
}

pub(crate) fn script_motion_render_speed(speed_fps: f32) -> f32 {
    const NAD_FRAMES_PER_SECOND: f32 = 30.0;

    if speed_fps.is_finite() && speed_fps > 0.0 {
        speed_fps / NAD_FRAMES_PER_SECOND
    } else {
        1.0
    }
}

fn ignore_prelit_colors(drawables: &mut [re_scene::ModelUploadDrawable]) {
    for drawable in drawables {
        drawable.has_prelit_colors = false;
        for batch in &mut drawable.batches {
            batch.has_prelit_colors = false;
        }
    }
}

/// Models that joined the scene and wait to be drawn all at once.
#[derive(Default)]
pub(crate) struct SceneChanges {
    held: bool,
    waiting: bool,
}

impl WindowShell {
    /// Has models that join the scene wait. They show with the first one to join after
    /// `release_scene_changes`, with a model that changes, or when settled.
    pub(crate) fn hold_scene_changes(&mut self) {
        self.scene_changes.held = true;
    }

    pub(crate) fn release_scene_changes(&mut self) {
        self.scene_changes.held = false;
    }

    /// Shows the changes that still wait.
    pub(crate) fn settle_scene_changes(&mut self) {
        self.release_scene_changes();
        if self.scene_changes.waiting {
            self.show_joined_models();
        }
    }

    /// Shows the models that joined the end of the scene's plan. What is drawn already stays
    /// as it is, unless they change more than themselves.
    pub(crate) fn show_joined_models(&mut self) -> bool {
        self.scene_changes.waiting = self.scene_changes.held;
        self.scene_changes.held || self.add_joined_models() || {
            self.rebuild_scene_renderer_from_retained_plan()
        }
    }

    fn add_joined_models(&mut self) -> bool {
        let (Some(renderer), Some(scene_renderer), Some(plan), Some(upload)) = (
            self.renderer.as_ref(),
            self.scene_renderer.as_mut(),
            self.scene_plan.as_ref(),
            self.scene_upload.as_mut(),
        ) else {
            return false;
        };
        let (first, pictures) = (upload.drawables.len(), upload.textures.len());
        if !re_scene::add_joined_models_to_upload(plan, upload) {
            return false;
        }
        if self.console.disable_prelights {
            ignore_prelit_colors(&mut upload.drawables[first..]);
        }
        let textures = &upload.textures[pictures..];
        let bitmaps = load_bitmap_textures(&self.provider, textures, &mut self.bitmap_cache);
        // Building the scene again tells what is wrong with a picture.
        if bitmaps.missing != 0 || bitmaps.decode_errors != 0 {
            return false;
        }
        let (device, queue) = (renderer.device(), renderer.queue());
        if scene_renderer
            .add_joined_models(device, queue, upload, &bitmaps.textures)
            .is_err()
        {
            return false;
        }
        self.scene_bounds =
            re_scene::SceneBounds::with_drawables(self.scene_bounds, &upload.drawables[first..]);
        self.place_models(first);
        let now = re_core::clock::now();
        self.sync_runtime_model_alpha(now);
        self.sync_runtime_model_scale(now);
        self.sync_runtime_model_shells(now);
        true
    }

    pub(crate) fn rebuild_scene_renderer_from_retained_plan_skipping_animation(
        &mut self,
        skip_animation_drawable_index: Option<usize>,
    ) -> bool {
        let skip = skip_animation_drawable_index
            .into_iter()
            .collect::<Vec<_>>();
        self.rebuild_scene_renderer_from_retained_plan_skipping_animations(&skip)
    }

    pub(crate) fn rebuild_scene_renderer_from_retained_plan_skipping_animations(
        &mut self,
        skip_animation_drawable_indices: &[usize],
    ) -> bool {
        self.scene_changes.waiting = false;
        let hidden_thing_indices = self
            .scene_renderer
            .as_ref()
            .map(re_render::SceneRenderPipeline::hidden_model_thing_indices)
            .unwrap_or_default();
        let hidden_drawable_indices = self
            .scene_renderer
            .as_ref()
            .map(re_render::SceneRenderPipeline::hidden_model_drawable_indices)
            .unwrap_or_default();
        let Some(plan) = self.scene_plan.as_ref() else {
            return false;
        };
        let Some(renderer) = self.renderer.as_ref() else {
            return false;
        };
        let mut upload = re_scene::build_scene_upload_after(plan, self.scene_upload.take());
        if self.console.disable_prelights {
            ignore_prelit_colors(&mut upload.drawables);
        }
        let bounds = re_scene::SceneBounds::from_upload(&upload);
        let bitmap_report =
            load_bitmap_textures_for_upload(&self.provider, &upload, &mut self.bitmap_cache);
        if bitmap_report.missing != 0 || bitmap_report.decode_errors != 0 {
            self.console.runtime.print_error(format!(
                "dynamic model rebuild bitmap failure: missing={} decode_errors={}",
                bitmap_report.missing, bitmap_report.decode_errors
            ));
            self.scene_upload = Some(upload);
            return false;
        }
        let Ok(resources) = re_render::upload_changed_scene_static_resources(
            renderer.device(),
            renderer.queue(),
            &upload,
            &bitmap_report.textures,
            self.scene_renderer
                .as_ref()
                .map(re_render::SceneRenderPipeline::resources),
        ) else {
            self.console
                .runtime
                .print_error("dynamic model rebuild GPU upload failed");
            self.scene_upload = Some(upload);
            return false;
        };
        // Shaders and pipelines do not depend on the scene: the previous renderer's are kept so
        // the rebuild does not stall a frame compiling them again.
        let mut scene_renderer = match self.scene_renderer.as_ref() {
            Some(previous) => previous.rebuilt_with_resources(
                renderer.device(),
                renderer.queue(),
                resources,
                bounds,
                skip_animation_drawable_indices,
            ),
            None => re_render::SceneRenderPipeline::new(
                renderer.device(),
                renderer.queue(),
                renderer.scene_format(),
                resources,
                bounds,
            ),
        };
        if let Some(runtime) = self.script_runtime.as_ref() {
            scene_renderer.set_random_stream(runtime.random_stream());
        }
        self.scene_upload = Some(upload);
        self.scene_bounds = bounds;
        self.scene_renderer = Some(scene_renderer);
        // What the scene was drawn with is given back now: the next frame may be many such
        // changes away, and the video memory would not last.
        if let Some(renderer) = self.renderer.as_ref() {
            renderer.queue().submit([]);
            let _ = renderer.device().poll(wgpu::PollType::Poll);
        }
        if let Some(scene_renderer) = self.scene_renderer.as_mut() {
            for thing_index in hidden_thing_indices {
                scene_renderer.set_model_thing_hidden(thing_index, true);
            }
            for drawable_index in hidden_drawable_indices {
                scene_renderer.set_model_drawable_hidden(drawable_index, true);
            }
        }
        self.place_models(0);
        let now = re_core::clock::now();
        self.sync_runtime_model_alpha(now);
        self.sync_runtime_model_scale(now);
        self.sync_runtime_model_shells(now);
        if let Some(scene_renderer) = self.scene_renderer.as_mut()
            && let Some(plan) = self.scene_plan.as_ref()
        {
            for guid in &self.removed_dynamic_model_guids {
                if let Some(instance) = plan
                    .instances
                    .iter()
                    .find(|instance| i32::try_from(instance.thing_guid).ok() == Some(*guid))
                {
                    scene_renderer.set_model_thing_hidden(instance.thing_index, true);
                }
            }
        }
        true
    }

    /// Puts the models from the plan's drawable `first` on where their things are by now.
    fn place_models(&mut self, first: usize) {
        let script_transforms = self
            .script_runtime
            .as_ref()
            .map(GameRuntime::current_render_transforms)
            .unwrap_or_default();
        let player_visual = self.player.as_ref().and_then(|player| player.visual);
        // The player is lit by the sector under their feet; a fresh upload lights them where
        // they first stood.
        let player = self.player.as_ref().filter(|_| first == 0);
        let player_sector = player.and_then(|player| {
            let position = player.visual?.position;
            player
                .collision
                .floor_at_xy_near(position[0], position[1], position[2], 96.0, 512.0)
                .and_then(|hit| hit.sector_index)
        });
        if let (Some(renderer), Some(scene_renderer), Some(plan)) = (
            self.renderer.as_ref(),
            self.scene_renderer.as_mut(),
            self.scene_plan.as_ref(),
        ) {
            let mut translations = Vec::new();
            let mut rotations = Vec::new();
            let drawables = plan.drawables.get(first..).unwrap_or_default();
            for (thing_index, position, orientation) in script_transforms {
                let Some(drawable) = drawables
                    .iter()
                    .find(|drawable| drawable.thing_index == thing_index)
                else {
                    continue;
                };
                let base_position = drawable.frame_position.unwrap_or(position);
                translations.push((
                    thing_index,
                    [
                        position[0] - base_position[0],
                        position[1] - base_position[1],
                        position[2] - base_position[2],
                    ],
                ));
                // A thing whose orientation the runtime does not track keeps the one it was
                // built with.
                if let Some(orientation) = orientation {
                    let base_orientation = drawable.frame_aux_vector.unwrap_or(orientation);
                    rotations.push((
                        thing_index,
                        position,
                        re_scene::thing_orientation_rotation_between(base_orientation, orientation),
                    ));
                }
            }
            if let Some(visual) = player_visual
                && let Some(drawable) = drawables
                    .iter()
                    .find(|drawable| drawable.thing_index == visual.thing_index)
            {
                let base_position = drawable.frame_position.unwrap_or(visual.position);
                let base_orientation = drawable.frame_aux_vector.unwrap_or([0.0; 3]);
                translations.push((
                    visual.thing_index,
                    [
                        visual.position[0] - base_position[0],
                        visual.position[1] - base_position[1],
                        visual.position[2] - base_position[2],
                    ],
                ));
                rotations.push((
                    visual.thing_index,
                    visual.position,
                    [
                        0.0,
                        0.0,
                        normalized_degrees_delta(base_orientation[2], visual.yaw_degrees),
                    ],
                ));
            }
            scene_renderer
                .translate_model_drawables_by_thing_indices(renderer.queue(), &translations);
            scene_renderer.rotate_model_drawables_around_pivots_by_thing_indices(
                renderer.queue(),
                &rotations,
            );
            if let Some(visual) = player_visual
                && first == 0
            {
                scene_renderer.relight_model_drawables_by_thing_sectors(
                    renderer.queue(),
                    &[(visual.thing_index, player_sector)],
                );
            }
        }
    }

    pub(crate) fn consume_footstep_animation_events(&mut self, events: &[(u32, u32)]) {
        for &(render_thing_guid, tag_type) in events {
            let family = match tag_type {
                0..=3 => "walk",
                _ => continue,
            };
            let Some(actor_guid) = self.actor_guid_for_render_thing_guid(render_thing_guid) else {
                continue;
            };
            let Some(material_name) = self.actor_floor_foley_material(actor_guid) else {
                continue;
            };
            let mode_name = format!("{family}_{material_name}");
            let _ = self.consume_thing_foley_rng(actor_guid, &mode_name);
        }
    }

    pub(crate) fn consume_foley_animation_events(&mut self, events: &[(u32, u32)]) {
        for &(render_thing_guid, tag_type) in events {
            let Some(mode_name) = foley_mode_for_animation_event(tag_type) else {
                continue;
            };
            let Some(thing_guid) = self.actor_guid_for_render_thing_guid(render_thing_guid) else {
                continue;
            };
            let _ = self.consume_thing_foley_rng(thing_guid, mode_name);
        }
    }

    pub(crate) fn consume_combat_animation_events(&mut self, events: &[(u32, u32)]) {
        for &(render_thing_guid, tag_type) in events {
            let Some(hidden) = arrow_mesh_hidden_for_animation_event(tag_type) else {
                continue;
            };
            let Some(actor_guid) = self.actor_guid_for_render_thing_guid(render_thing_guid) else {
                continue;
            };
            let weapon = self
                .script_runtime
                .as_ref()
                .and_then(|runtime| runtime.model_surface_weapon_key(actor_guid));
            self.model_surface_weapon_by_actor
                .insert(actor_guid, weapon);
            if let Some(scene_renderer) = &mut self.scene_renderer {
                let _ = scene_renderer.set_model_surface_hidden_for_thing_guid(
                    render_thing_guid,
                    true,
                    "arrowmeshshape",
                    hidden,
                );
            }
        }
    }

    pub(crate) fn consume_keytag_animation_events(&mut self, events: &[(u32, u32)]) {
        for &(render_thing_guid, tag_type) in events {
            let Some(key_tag) = keytag_value_for_animation_event(tag_type) else {
                continue;
            };
            let Some(thing_guid) = self.actor_guid_for_render_thing_guid(render_thing_guid) else {
                continue;
            };
            let effects = self
                .script_runtime
                .as_mut()
                .map(|runtime| runtime.dispatch_thing_keytag(thing_guid, key_tag));
            let Some(effects) = effects else {
                continue;
            };
            self.apply_script_render_updates(&effects.render_updates);
            self.apply_script_sequence_events(&effects.sequence_events);
            if effects.new_world_commands != 0
                && let Some(script_runtime) = &self.script_runtime
            {
                self.sequence_exit_state
                    .apply_script_runtime(script_runtime);
            }
        }
    }
}
