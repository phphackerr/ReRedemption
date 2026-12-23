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

    /// Moves the particles on and gives them to the graphics card.
    pub(crate) fn advance_particles(
        &mut self,
        animation_time_ms: u64,
        screen_effect_time_ms: Option<u32>,
        game_now: Instant,
    ) {
        self.sync_runtime_particle_positions();
        let camera_eye = self.camera.as_ref().map(|camera| camera.eye_position());
        let twinkle_collision = self.player.as_ref().map(|player| &player.collision);
        let twinkle_runtime_collision = self.script_runtime.as_ref();
        if let (Some(renderer), Some(particle_runtime)) =
            (&self.renderer, &mut self.particle_runtime)
        {
            particle_runtime.set_view_position(camera_eye);
            particle_runtime.set_density(self.options.particle_density());
            let mut billboards = particle_runtime.advance_and_snapshot(animation_time_ms);
            if let (Some(script_runtime), Some(game_time_ms), Some(particle_plan)) = (
                self.script_runtime.as_ref(),
                screen_effect_time_ms,
                self.particle_fx_plan_cache.as_ref(),
            ) && let Some(flare_texture_index) = particle_plan
                .textures
                .iter()
                .position(|texture| texture.name.eq_ignore_ascii_case("LensFlare_object.tga"))
            {
                billboards.extend(
                    script_runtime.lens_flare_billboards(game_time_ms, flare_texture_index),
                );
            } else if let (None, Some(particle_plan)) = (
                self.script_runtime.as_ref(),
                self.particle_fx_plan_cache.as_ref(),
            ) && let Some(flare_texture_index) = particle_plan
                .textures
                .iter()
                .position(|texture| texture.name.eq_ignore_ascii_case("LensFlare_object.tga"))
            {
                billboards.extend(particle_runtime.authored_lens_flare_billboards(
                    animation_time_ms.min(u32::MAX as u64) as u32,
                    flare_texture_index,
                ));
            }
            if let Some(particle_plan) = self.particle_fx_plan_cache.as_ref()
                && let Some(walk_target_texture_index) = particle_plan
                    .textures
                    .iter()
                    .position(|texture| texture.name.eq_ignore_ascii_case("WalkTarget.tga"))
            {
                billboards.extend(
                    particle_runtime.walk_target_billboards(game_now, walk_target_texture_index),
                );
            }
            billboards.extend(particle_runtime.twinkle_billboards(
                game_now,
                camera_eye,
                twinkle_collision,
                twinkle_runtime_collision,
            ));
            let upload = re_render::build_particle_billboard_upload(&billboards);
            if let Some(particle_renderer) = &mut self.particle_renderer {
                if let Some(particle_plan) = self.particle_fx_plan_cache.as_ref() {
                    // What was not among the scene's particles as it was loaded comes with the
                    // first particle of its kind.
                    let lacking = billboards
                        .iter()
                        .flat_map(|billboard| billboard.texture_indices.iter().copied())
                        .filter(|&index| {
                            !particle_renderer.has_texture(index)
                                && particle_plan.textures.get(index).is_some_and(|texture| {
                                    self.particle_texture_cache.may_have(&texture.name)
                                })
                        })
                        .collect::<BTreeSet<_>>();
                    if !lacking.is_empty() {
                        let report = load_particle_texture_uploads_for_indices(
                            &self.provider,
                            particle_plan,
                            lacking,
                            &mut self.particle_texture_cache,
                        );
                        if let Err(error) = particle_renderer.add_textures(
                            renderer.device(),
                            renderer.queue(),
                            &report.textures,
                        ) {
                            self.console
                                .runtime
                                .print(format!("particle_runtime_pipeline_error {error}"));
                        }
                    }
                }
                particle_renderer.replace_upload(renderer.device(), renderer.queue(), upload);
            } else if !billboards.is_empty()
                && let Some(particle_plan) = self.particle_fx_plan_cache.as_ref()
            {
                // The walk target and lens flare textures are kept ready, as at scene load.
                let engine_textures = ["LensFlare_object.tga", "WalkTarget.tga"]
                    .into_iter()
                    .filter_map(|name| {
                        particle_plan
                            .textures
                            .iter()
                            .position(|texture| texture.name.eq_ignore_ascii_case(name))
                    });
                let texture_indices = billboards
                    .iter()
                    .flat_map(|billboard| billboard.texture_indices.iter().copied())
                    .chain(engine_textures)
                    .chain(particle_runtime.twinkle_texture_indices())
                    .collect::<BTreeSet<_>>();
                let texture_report = load_particle_texture_uploads_for_indices(
                    &self.provider,
                    particle_plan,
                    texture_indices,
                    &mut self.particle_texture_cache,
                );
                match re_render::ParticleRenderPipeline::new(
                    renderer.device(),
                    renderer.queue(),
                    renderer.scene_format(),
                    upload,
                    &texture_report.textures,
                ) {
                    Ok(pipeline) => self.particle_renderer = Some(pipeline),
                    Err(error) => self
                        .console
                        .runtime
                        .print(format!("particle_runtime_pipeline_error {error}")),
                }
            }
        }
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
                .is_some_and(|runtime| runtime.show_runtime_emitter(thing_guid, enabled)),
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
                    .is_some_and(|runtime| runtime.let_go_of_runtime_emitter(thing_guid));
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

    /// Lets the weapon an actor starts to swing draw its trail, if that kind of blow leaves
    /// one.
    pub(crate) fn begin_weapon_trail(
        &mut self,
        actor_guid: i32,
        weapon_template_name: Option<&str>,
        weapon_attack_flags: u32,
        attack_animation: Option<&re_scene::ModelAnimationUpload>,
    ) {
        if weapon_attack_flags & WEAPON_BLOW_LEAVES_TRAIL == 0 {
            return;
        }
        let Some(bone_index) = attack_animation.and_then(|animation| {
            animation
                .motion_tags
                .iter()
                .find(|tag| {
                    tag.tag_id == Some(MOTIONTAG_WEAPON) || tag.name.eq_ignore_ascii_case("weapon")
                })
                .map(|tag| tag.bone_index)
        }) else {
            return;
        };
        let Some(trail) = weapon_template_name.and_then(|template_name| {
            self.render_build_cache
                .weapon_trail(&self.provider, template_name)
                .ok()
                .flatten()
        }) else {
            return;
        };
        let Some(config) = self.runtime_particle_config_for_template(&trail.overlay_template_name)
        else {
            return;
        };
        let game_random = self.script_runtime.as_ref().map(GameRuntime::random_stream);
        self.particle_runtime
            .get_or_insert_with(|| WindowSceneParticleRuntime::empty_with_random(game_random))
            .begin_weapon_trail(
                WindowWeaponTrail {
                    actor_guid,
                    bone_index,
                    line: trail.line,
                },
                config,
            );
    }

    /// Moves the weapon trails along with the hands. An actor draws its trail until it has
    /// recovered from the swing.
    fn sync_weapon_trails(&mut self) {
        let trails = self
            .particle_runtime
            .as_ref()
            .map(WindowSceneParticleRuntime::weapon_trails)
            .unwrap_or_default();
        if trails.is_empty() {
            return;
        }
        let now = re_core::clock::now();
        let mut lines = BTreeMap::new();
        for trail in trails {
            let swings = self
                .combat
                .action_recovery_until
                .get(&trail.actor_guid)
                .is_some_and(|&until| now < until)
                && !self
                    .combat
                    .flinching_actors(now)
                    .any(|actor_guid| actor_guid == trail.actor_guid);
            if swings
                && let Ok(thing_guid) = u32::try_from(trail.actor_guid)
                && let Some(hand) = self.scene_renderer.as_mut().and_then(|renderer| {
                    renderer.model_bone_world_matrix_for_thing_guid(
                        thing_guid,
                        trail.bone_index as usize,
                    )
                })
            {
                let line = trail.line.map(|end| window_mat34_point(hand, end));
                lines.insert(trail.actor_guid, line);
            }
        }
        if let Some(runtime) = self.particle_runtime.as_mut() {
            runtime.place_weapon_trails(&lines);
        }
    }

    pub(crate) fn sync_runtime_particle_positions(&mut self) {
        self.sync_weapon_trails();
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
