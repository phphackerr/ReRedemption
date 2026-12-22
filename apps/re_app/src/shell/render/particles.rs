//! Scene particle sync.

use super::*;

impl WindowShell {
    pub(crate) fn runtime_particle_config_for_template(
        &mut self,
        template_name: &str,
    ) -> Option<re_scene::ParticleEmitterRuntimeConfig> {
        let template_files = self
            .render_build_cache
            .template_files(&self.provider)
            .ok()?;
        if self.particle_fx_plan_cache.is_none() {
            self.particle_fx_plan_cache =
                re_scene::build_particle_fx_runtime_plan(&self.provider, &template_files).ok();
            self.particle_runtime_config_cache = None;
        }
        let particle_plan = self.particle_fx_plan_cache.as_ref()?;
        let emitter_index = re_scene::resolve_template_particle_emitter_index(
            template_name,
            &template_files,
            particle_plan,
        )
        .ok()??;
        if self.particle_runtime_config_cache.is_none() {
            self.particle_runtime_config_cache =
                Some(re_scene::build_particle_runtime_configs(particle_plan));
        }
        self.particle_runtime_config_cache
            .as_ref()?
            .get(emitter_index)
            .cloned()
    }

    pub(crate) fn spawn_runtime_particle_thing(
        &mut self,
        source_session_index: usize,
        thing_guid: i32,
        owner_guid: i32,
        template_name_handle: Option<u32>,
    ) -> bool {
        if self
            .script_runtime
            .as_ref()
            .is_some_and(|runtime| !runtime.thing_belongs_to_current_location(thing_guid))
        {
            return false;
        }
        let template_name = self.runtime_template_name(source_session_index, template_name_handle);
        let Some(template_name) = template_name else {
            return false;
        };
        let Some(config) = self.runtime_particle_config_for_template(&template_name) else {
            return false;
        };
        let position = self
            .script_runtime
            .as_ref()
            .and_then(|runtime| {
                runtime.thing_position(thing_guid).or_else(|| {
                    (owner_guid != 0)
                        .then(|| runtime.thing_position(owner_guid))
                        .flatten()
                })
            })
            .unwrap_or([0.0; 3]);
        if let Some(runtime) = self.script_runtime.as_mut() {
            runtime.seed_thing_position(thing_guid, position);
        }
        let game_random = self.script_runtime.as_ref().map(GameRuntime::random_stream);
        let particle_runtime = self
            .particle_runtime
            .get_or_insert_with(|| WindowSceneParticleRuntime::empty_with_random(game_random));
        let appended = particle_runtime.append_runtime_emitter(thing_guid, config, position, true);
        if appended {
            self.particle_renderer = None;
            self.console.runtime.print(format!(
                "particle_runtime_spawn thing={} owner={} template={} position=({:.1},{:.1},{:.1})",
                thing_guid, owner_guid, template_name, position[0], position[1], position[2]
            ));
        }
        appended
    }

    /// Shows a thing just made in the world: its particles, its model or both.
    fn spawn_runtime_drawn_thing(
        &mut self,
        source_session_index: usize,
        thing_guid: i32,
        owner_guid: i32,
        template_name: Option<u32>,
    ) -> bool {
        let particles = self.spawn_runtime_particle_thing(
            source_session_index,
            thing_guid,
            owner_guid,
            template_name,
        );
        let model = self.template_is_drawn_as_model(source_session_index, template_name)
            && self.spawn_runtime_model_thing(
                source_session_index,
                thing_guid,
                owner_guid,
                template_name,
            );
        particles || model
    }

    /// Sets off an explosion just made in the world.
    fn start_spawned_explosion(
        &mut self,
        source_session_index: usize,
        thing_guid: i32,
        owner_guid: i32,
        template_name: Option<u32>,
    ) -> bool {
        let Some(position) = self
            .script_runtime
            .as_ref()
            .filter(|runtime| {
                runtime.thing_game_types.get(&thing_guid) == Some(&THING_TYPE_EXPLOSION)
            })
            .and_then(|runtime| runtime.thing_position(thing_guid))
        else {
            return false;
        };
        let Some(template_name) = self.runtime_template_name(source_session_index, template_name)
        else {
            return false;
        };
        self.start_active_explosion(
            thing_guid,
            owner_guid,
            &template_name,
            position,
            re_core::clock::now(),
        );
        true
    }

    pub(crate) fn apply_particle_control_update(&mut self, update: &ScriptRenderUpdate) -> bool {
        match *update {
            ScriptRenderUpdate::ParticleThingSpawned {
                source_session_index,
                thing_guid,
                owner_guid,
                template_name,
            } => {
                self.seed_runtime_thing_template_metadata(
                    source_session_index,
                    thing_guid,
                    template_name,
                );
                if self.start_spawned_explosion(
                    source_session_index,
                    thing_guid,
                    owner_guid,
                    template_name,
                ) {
                    return true;
                }
                let drawn = self.spawn_runtime_drawn_thing(
                    source_session_index,
                    thing_guid,
                    owner_guid,
                    template_name,
                );
                if !drawn {
                    let template = self
                        .runtime_template_name(source_session_index, template_name)
                        .unwrap_or_default();
                    self.console.runtime.print(format!(
                        "runtime_thing_spawn_undrawn thing={thing_guid} owner={owner_guid} template={template}"
                    ));
                }
                drawn
            }
            ScriptRenderUpdate::ScriptProjectileFired {
                source_session_index,
                projectile_guid,
                owner_guid,
                template_name,
                ..
            } => self.spawn_runtime_drawn_thing(
                source_session_index,
                projectile_guid,
                owner_guid,
                template_name,
            ),
            ScriptRenderUpdate::ParticleEmitterEnabled {
                thing_guid,
                enabled,
            } => self
                .particle_runtime
                .as_mut()
                .is_some_and(|runtime| runtime.set_runtime_emitter_enabled(thing_guid, enabled)),
            ScriptRenderUpdate::ParticleAttached {
                child_guid,
                parent_guid,
                attach_bone,
                offset_bits,
                flags,
            } => {
                let offset = offset_bits
                    .map(|bits| frame_position_from_bits(&bits))
                    .unwrap_or([0.0; 3]);
                // The attachment keeps the thing itself on the parent's bone, and its emitter
                // follows the thing. Only when that cannot be set up does the emitter ride along
                // at the parent's origin.
                let model_changed = self.register_model_attachment(
                    child_guid,
                    parent_guid,
                    attach_bone,
                    offset,
                    flags,
                );
                let particle_changed = self.particle_runtime.as_mut().is_some_and(|runtime| {
                    if model_changed {
                        runtime.clear_runtime_emitter_attachment(child_guid, parent_guid)
                    } else {
                        runtime.set_runtime_emitter_attachment(child_guid, parent_guid, offset)
                    }
                });
                particle_changed || model_changed
            }
            ScriptRenderUpdate::ParticleDetached {
                child_guid,
                parent_guid,
            } => {
                let particle_changed = self.particle_runtime.as_mut().is_some_and(|runtime| {
                    runtime.clear_runtime_emitter_attachment(child_guid, parent_guid)
                });
                let model_changed = self
                    .dynamic_model_attachments
                    .get(&child_guid)
                    .is_some_and(|attachment| attachment.parent_guid == parent_guid)
                    && self.dynamic_model_attachments.remove(&child_guid).is_some();
                particle_changed || model_changed
            }
            ScriptRenderUpdate::ParticleThingRemoved { thing_guid } => {
                self.dynamic_model_attachments.remove(&thing_guid);
                self.dynamic_model_attachments
                    .retain(|_, attachment| attachment.parent_guid != thing_guid);
                let removed = self
                    .particle_runtime
                    .as_mut()
                    .is_some_and(|runtime| runtime.remove_runtime_emitter(thing_guid));
                if removed {
                    self.particle_renderer = None;
                }
                self.remove_runtime_model_thing(thing_guid) || removed
            }
            _ => false,
        }
    }

    /// Where its attachment holds a thing fastened to another.
    pub(crate) fn attached_thing_position(&mut self, guid: i32) -> Option<[f32; 3]> {
        let attachment = self.dynamic_model_attachments.get(&guid).copied()?;
        let parent_world =
            self.attachment_parent_world_matrix(attachment.parent_guid, attachment.bone_index)?;
        let child_world = window_mat34_multiply(parent_world, attachment.relative_matrix);
        Some(window_mat34_translation(child_world))
    }

    pub(crate) fn sync_runtime_particle_positions(&mut self) {
        let guids = self
            .particle_runtime
            .as_ref()
            .map(WindowSceneParticleRuntime::runtime_thing_guids)
            .unwrap_or_default();
        if guids.is_empty() {
            return;
        }
        let mut positions = self
            .script_runtime
            .as_ref()
            .map(|runtime| {
                guids
                    .iter()
                    .copied()
                    .filter_map(|guid| {
                        runtime
                            .thing_position(guid)
                            .map(|position| (guid, position))
                    })
                    .collect::<BTreeMap<_, _>>()
            })
            .unwrap_or_default();
        // A thing attached to another burns where the attachment holds it: on the parent's
        // bone, as posed this frame.
        for &guid in &guids {
            if let Some(position) = self.attached_thing_position(guid) {
                positions.insert(guid, position);
            }
        }
        let render_states = self
            .script_runtime
            .as_ref()
            .map(|runtime| {
                guids
                    .iter()
                    .filter_map(|guid| {
                        let thing = runtime.world_state.thing(*guid)?;
                        Some((
                            *guid,
                            (
                                thing.render_flags,
                                thing.in_world
                                    && !thing.removed
                                    && thing.render_flags & THING_RENDERFLAG_DONTRENDER == 0,
                            ),
                        ))
                    })
                    .collect::<BTreeMap<_, _>>()
            })
            .unwrap_or_default();
        let second_frame_positions = self
            .script_runtime
            .as_ref()
            .map(|runtime| {
                positions
                    .keys()
                    .filter_map(|guid| {
                        runtime
                            .thing_frame_position(*guid, 1)
                            .map(|position| (*guid, position))
                    })
                    .collect::<BTreeMap<_, _>>()
            })
            .unwrap_or_default();
        if let Some(runtime) = self.particle_runtime.as_mut() {
            runtime.sync_runtime_positions(&positions, &second_frame_positions, &render_states);
        }
    }
}
