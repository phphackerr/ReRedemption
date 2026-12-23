//! Game-state to render-state synchronisation.

use super::*;

pub(crate) fn model_drawable_index_for_guid(
    plan: &re_scene::RenderScenePlan,
    thing_guid: u32,
) -> Option<usize> {
    plan.instances
        .iter()
        .find(|instance| instance.thing_guid == thing_guid)
        .and_then(|instance| instance.drawable_index)
        .and_then(|index| usize::try_from(index).ok())
        .or_else(|| {
            plan.drawables
                .iter()
                .position(|drawable| drawable.thing_guid == thing_guid)
        })
}

/// Whether a model is the player's, moved and turned along with the controller rather than
/// on its own.
pub(crate) fn player_model_follows_controller(
    thing_guid: i32,
    current_player_guid: i32,
    player_enabled: bool,
) -> bool {
    player_enabled && current_player_guid != 0 && thing_guid == current_player_guid
}

pub(crate) fn model_thing_index_for_guid(
    plan: &re_scene::RenderScenePlan,
    thing_guid: u32,
) -> Option<usize> {
    plan.instances
        .iter()
        .find(|instance| instance.thing_guid == thing_guid)
        .map(|instance| instance.thing_index)
        .or_else(|| {
            plan.drawables
                .iter()
                .find(|drawable| drawable.thing_guid == thing_guid)
                .map(|drawable| drawable.thing_index)
        })
}

pub(crate) fn window_mat34_from_transform(
    position: [f32; 3],
    orientation_degrees: [f32; 3],
) -> [f32; 12] {
    let rotation = glam::Mat3::from_euler(
        glam::EulerRot::XYZ,
        orientation_degrees[0].to_radians(),
        orientation_degrees[1].to_radians(),
        orientation_degrees[2].to_radians(),
    );
    let cols = rotation.to_cols_array();
    [
        cols[0],
        cols[1],
        cols[2],
        cols[3],
        cols[4],
        cols[5],
        cols[6],
        cols[7],
        cols[8],
        position[0],
        position[1],
        position[2],
    ]
}

pub(crate) fn window_mat34_multiply(left: [f32; 12], right: [f32; 12]) -> [f32; 12] {
    let transform_vector = |v: [f32; 3]| {
        [
            left[0] * v[0] + left[3] * v[1] + left[6] * v[2],
            left[1] * v[0] + left[4] * v[1] + left[7] * v[2],
            left[2] * v[0] + left[5] * v[1] + left[8] * v[2],
        ]
    };
    let transform_point = |v: [f32; 3]| {
        let rotated = transform_vector(v);
        [
            rotated[0] + left[9],
            rotated[1] + left[10],
            rotated[2] + left[11],
        ]
    };
    let x = transform_vector([right[0], right[1], right[2]]);
    let y = transform_vector([right[3], right[4], right[5]]);
    let z = transform_vector([right[6], right[7], right[8]]);
    let t = transform_point([right[9], right[10], right[11]]);
    [
        x[0], x[1], x[2], y[0], y[1], y[2], z[0], z[1], z[2], t[0], t[1], t[2],
    ]
}

pub(crate) fn window_mat34_rigid_inverse(matrix: [f32; 12]) -> [f32; 12] {
    let t = [matrix[9], matrix[10], matrix[11]];
    let inverse_rotation = [
        matrix[0], matrix[3], matrix[6], matrix[1], matrix[4], matrix[7], matrix[2], matrix[5],
        matrix[8],
    ];
    let inverse_t = [
        -(inverse_rotation[0] * t[0] + inverse_rotation[3] * t[1] + inverse_rotation[6] * t[2]),
        -(inverse_rotation[1] * t[0] + inverse_rotation[4] * t[1] + inverse_rotation[7] * t[2]),
        -(inverse_rotation[2] * t[0] + inverse_rotation[5] * t[1] + inverse_rotation[8] * t[2]),
    ];
    [
        inverse_rotation[0],
        inverse_rotation[1],
        inverse_rotation[2],
        inverse_rotation[3],
        inverse_rotation[4],
        inverse_rotation[5],
        inverse_rotation[6],
        inverse_rotation[7],
        inverse_rotation[8],
        inverse_t[0],
        inverse_t[1],
        inverse_t[2],
    ]
}

pub(crate) fn window_mat34_orientation_degrees(matrix: [f32; 12]) -> [f32; 3] {
    let rotation =
        glam::Mat3::from_cols_array(&matrix[..9].try_into().expect("nine rotation values"));
    let (x, y, z) = rotation.to_euler(glam::EulerRot::XYZ);
    [x.to_degrees(), y.to_degrees(), z.to_degrees()]
}

pub(crate) fn window_mat34_translation(matrix: [f32; 12]) -> [f32; 3] {
    [matrix[9], matrix[10], matrix[11]]
}

/// Where a point of the matrix's own frame lies.
pub(crate) fn window_mat34_point(matrix: [f32; 12], point: [f32; 3]) -> [f32; 3] {
    let at = window_mat34_from_transform(point, [0.0; 3]);
    window_mat34_translation(window_mat34_multiply(matrix, at))
}

pub(crate) fn window_mat34_with_rotation(
    mut matrix: [f32; 12],
    orientation_degrees: [f32; 3],
) -> [f32; 12] {
    let replacement = window_mat34_from_transform([0.0; 3], orientation_degrees);
    matrix[..9].copy_from_slice(&replacement[..9]);
    matrix
}

pub(crate) fn window_mat34_with_identity_rotation(mut matrix: [f32; 12]) -> [f32; 12] {
    matrix[..9].copy_from_slice(&[1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
    matrix
}

impl WindowShell {
    pub(crate) fn sync_runtime_thing_collision_bounds_from_scene_plan(
        &mut self,
        thing_guid: i32,
    ) -> bool {
        let bounds = self
            .scene_plan
            .as_ref()
            .and_then(|plan| window_primary_model_bounds_for_thing(plan, thing_guid));
        let Some(runtime) = self.script_runtime.as_mut() else {
            return false;
        };
        match bounds {
            Some(bounds) => {
                runtime.thing_render_bounds.insert(thing_guid, bounds);
            }
            None => {
                runtime.thing_render_bounds.remove(&thing_guid);
            }
        }
        true
    }

    pub(crate) fn sync_runtime_thing_collision_profile_from_scene_plan(&mut self, thing_guid: i32) {
        let profile = self.scene_plan.as_ref().and_then(|plan| {
            plan.instances
                .iter()
                .find(|instance| i32::try_from(instance.thing_guid).ok() == Some(thing_guid))
                .map(|instance| {
                    (
                        instance.collide_type,
                        instance.collide_radius_bits,
                        instance.collide_height_bits,
                    )
                })
        });
        let (Some((collide_type, radius_bits, height_bits)), Some(runtime)) =
            (profile, self.script_runtime.as_mut())
        else {
            return;
        };
        runtime.world_state.seed_thing_collision_profile(
            thing_guid,
            collide_type,
            radius_bits,
            height_bits,
        );
        runtime.seed_thing_collision_profile(thing_guid, collide_type, radius_bits, height_bits);
    }

    pub(crate) fn runtime_thing_object_matrix(&self, thing_guid: i32) -> Option<[f32; 12]> {
        let runtime = self.script_runtime.as_ref()?;
        let position = runtime.thing_position(thing_guid)?;
        let orientation = runtime.thing_orientation(thing_guid).unwrap_or([0.0; 3]);
        Some(window_mat34_from_transform(position, orientation))
    }

    pub(crate) fn apply_dynamic_model_transform_update(
        &mut self,
        update: &ScriptRenderUpdate,
    ) -> bool {
        let (thing_guid, position, orientation) = match *update {
            ScriptRenderUpdate::DynamicModelSetPosition { thing_guid, to } => {
                (thing_guid, Some(to), None)
            }
            ScriptRenderUpdate::DynamicModelSetOrientation { thing_guid, to } => {
                (thing_guid, None, Some(to))
            }
            ScriptRenderUpdate::DynamicModelSetHidden { thing_guid, hidden } => {
                let Some(plan) = self.scene_plan.as_ref() else {
                    return false;
                };
                let Ok(thing_guid_u32) = u32::try_from(thing_guid) else {
                    return false;
                };
                let Some(thing_index) = model_thing_index_for_guid(plan, thing_guid_u32) else {
                    return false;
                };
                return self.scene_renderer.as_mut().is_some_and(|scene_renderer| {
                    scene_renderer.set_model_thing_hidden(thing_index, hidden)
                });
            }
            _ => return false,
        };
        // The player the controller drives is moved and turned with the controller, from
        // where it stands; the scene plan does not follow it there.
        let current_player_guid = self
            .script_runtime
            .as_ref()
            .map(GameRuntime::current_player_guid)
            .unwrap_or(0);
        if player_model_follows_controller(
            thing_guid,
            current_player_guid,
            self.player.as_ref().is_some_and(|player| player.enabled),
        ) {
            return false;
        }
        let Some(plan) = self.scene_plan.as_mut() else {
            return false;
        };
        let Ok(thing_guid_u32) = u32::try_from(thing_guid) else {
            return false;
        };
        let Some(thing_index) = model_thing_index_for_guid(plan, thing_guid_u32) else {
            return false;
        };
        let Some(drawable) = plan
            .drawables
            .iter_mut()
            .find(|drawable| drawable.thing_guid == thing_guid_u32)
        else {
            return false;
        };
        let mut translation = None;
        let mut rotation = None;
        if let Some(to) = position {
            let from = drawable.frame_position.unwrap_or(to);
            drawable.frame_position = Some(to);
            if let Some(instance) = plan
                .instances
                .iter_mut()
                .find(|instance| instance.thing_guid == thing_guid_u32)
            {
                instance.first_frame_position = Some(to);
            }
            translation = Some((
                thing_index,
                [to[0] - from[0], to[1] - from[1], to[2] - from[2]],
            ));
        }
        if let Some(to) = orientation {
            let from = drawable.frame_aux_vector.unwrap_or(to);
            let pivot = drawable.frame_position.unwrap_or([0.0; 3]);
            drawable.frame_aux_vector = Some(to);
            if let Some(instance) = plan
                .instances
                .iter_mut()
                .find(|instance| instance.thing_guid == thing_guid_u32)
            {
                instance.first_frame_aux_vector = Some(to);
            }
            rotation = Some((
                thing_index,
                pivot,
                re_scene::thing_orientation_rotation_between(from, to),
            ));
        }
        let (Some(renderer), Some(scene_renderer)) =
            (self.renderer.as_ref(), self.scene_renderer.as_mut())
        else {
            return false;
        };
        let translated = translation.is_some_and(|update| {
            scene_renderer.translate_model_drawables_by_thing_indices(renderer.queue(), &[update])
                != 0
        });
        let rotated = rotation.is_some_and(|update| {
            scene_renderer
                .rotate_model_drawables_around_pivots_by_thing_indices(renderer.queue(), &[update])
                != 0
        });
        translated || rotated
    }

    pub(crate) fn runtime_template_name(
        &self,
        source_session_index: usize,
        template_name_handle: Option<u32>,
    ) -> Option<String> {
        let runtime = self.script_runtime.as_ref()?;
        let session = runtime.sessions.get(source_session_index)?;
        session
            .session
            .script_runtime
            .host()
            .string_value(template_name_handle?)
            .map(str::to_owned)
    }

    pub(crate) fn rebuild_scene_renderer_from_retained_plan(&mut self) -> bool {
        self.rebuild_scene_renderer_from_retained_plan_skipping_animations(&[])
    }

    pub(crate) fn set_runtime_model(
        &mut self,
        source_session_index: usize,
        thing_guid: i32,
        model_name_handle: Option<u32>,
        loaded: bool,
    ) -> bool {
        let Some(model_name) = self.runtime_template_name(source_session_index, model_name_handle)
        else {
            return false;
        };
        self.set_shown_model(thing_guid, &model_name, loaded)
    }

    /// Shows an actor with another model of the same kind, such as one without its head.
    pub(crate) fn show_model_variant(&mut self, thing_guid: i32, variant: &str) -> bool {
        let Some(shown) = self.scene_plan.as_ref().and_then(|plan| {
            let index = model_drawable_index_for_guid(plan, u32::try_from(thing_guid).ok()?)?;
            Some(plan.drawables.get(index)?.model_name.clone())
        }) else {
            return false;
        };
        let stem = shown
            .rsplit_once('.')
            .map_or(shown.as_str(), |(stem, _)| stem);
        self.set_shown_model(thing_guid, &format!("{stem}_{variant}.nod"), false)
    }

    fn set_shown_model(&mut self, thing_guid: i32, model_name: &str, loaded: bool) -> bool {
        let Ok(thing_guid_u32) = u32::try_from(thing_guid) else {
            return false;
        };
        let Some(plan) = self.scene_plan.as_mut() else {
            return false;
        };
        let skip_animation_drawable_index = model_drawable_index_for_guid(plan, thing_guid_u32);
        let drawn = skip_animation_drawable_index.and_then(|index| plan.drawables.get(index));
        if loaded && drawn.is_none_or(|drawn| drawn.model_name.eq_ignore_ascii_case(model_name)) {
            return false;
        }
        let Ok(replaced) = re_scene::replace_model_drawable_in_render_scene_plan_with_cache(
            &self.provider,
            plan,
            &mut self.render_build_cache,
            thing_guid_u32,
            model_name,
        ) else {
            return false;
        };
        if !replaced {
            return false;
        }
        if !self.show_changed_models(skip_animation_drawable_index.as_slice()) {
            return false;
        }
        let _ = self.sync_runtime_thing_collision_bounds_from_scene_plan(thing_guid);
        self.replay_render_thing_channels(thing_guid, thing_guid_u32);
        let _ = self.sync_runtime_actor_weapon_variant(thing_guid);
        let _ = self.sync_runtime_actor_shield_variant(thing_guid);
        self.console.runtime.print(format!(
            "dynamic_model_set thing={} model={}",
            thing_guid, model_name
        ));
        true
    }

    pub(crate) fn spawn_runtime_model_thing(
        &mut self,
        source_session_index: usize,
        thing_guid: i32,
        owner_guid: i32,
        template_name_handle: Option<u32>,
    ) -> bool {
        match self.add_runtime_model_thing(
            source_session_index,
            thing_guid,
            owner_guid,
            template_name_handle,
        ) {
            Some(true) => {
                let shown = self.show_joined_models();
                self.hide_carried_model_thing(thing_guid);
                shown
            }
            Some(false) => true,
            None => false,
        }
    }

    /// A thing made straight into someone's inventory is not seen in the world.
    fn hide_carried_model_thing(&mut self, thing_guid: i32) {
        let carried = self
            .script_runtime
            .as_ref()
            .and_then(|runtime| runtime.world_state.thing(thing_guid))
            .is_some_and(|thing| !thing.in_world);
        let Some(plan) = self.scene_plan.as_ref().filter(|_| carried) else {
            return;
        };
        let instance = plan
            .instances
            .iter()
            .find(|instance| i32::try_from(instance.thing_guid).ok() == Some(thing_guid));
        if let (Some(instance), Some(scene_renderer)) = (instance, self.scene_renderer.as_mut()) {
            scene_renderer.set_model_thing_hidden(instance.thing_index, true);
        }
    }

    /// Adds the things `updates` make to the scene all at once: a save can bring
    /// dozens of them, and some take the whole scene to the GPU again.
    fn add_spawned_model_things(&mut self, updates: &[ScriptRenderUpdate]) {
        let mut added = Vec::new();
        for update in updates {
            let (source_session_index, thing_guid, owner_guid, template_name) = match *update {
                ScriptRenderUpdate::DynamicModelSpawn {
                    source_session_index,
                    thing_guid,
                    template_name,
                } => (source_session_index, thing_guid, 0, Some(template_name)),
                ScriptRenderUpdate::ParticleThingSpawned {
                    source_session_index,
                    thing_guid,
                    owner_guid,
                    template_name,
                }
                | ScriptRenderUpdate::ScriptProjectileFired {
                    source_session_index,
                    projectile_guid: thing_guid,
                    owner_guid,
                    template_name,
                    ..
                } if self.template_is_drawn_as_model(source_session_index, template_name) => {
                    (source_session_index, thing_guid, owner_guid, template_name)
                }
                _ => continue,
            };
            if self.add_runtime_model_thing(
                source_session_index,
                thing_guid,
                owner_guid,
                template_name,
            ) == Some(true)
            {
                added.push(thing_guid);
            }
        }
        if !added.is_empty() {
            self.show_joined_models();
        }
        for thing_guid in added {
            self.hide_carried_model_thing(thing_guid);
        }
    }

    /// Whether things of a template are drawn as models, not just as particles or an
    /// explosion. Pieces of a body and arrows are models with a trail of particles.
    pub(crate) fn template_is_drawn_as_model(
        &mut self,
        source_session_index: usize,
        template_name: Option<u32>,
    ) -> bool {
        let Some(name) = self.runtime_template_name(source_session_index, template_name) else {
            return false;
        };
        let explodes = self
            .render_build_cache
            .thing_template_metadata(&self.provider, &name)
            .ok()
            .flatten()
            .is_some_and(|metadata| metadata.thing_type == Some(THING_TYPE_EXPLOSION));
        !explodes
            && (self.template_names_a_model(&name)
                || self.runtime_particle_config_for_template(&name).is_none())
    }

    fn template_names_a_model(&mut self, template_name: &str) -> bool {
        const MODEL: u32 = 0x04;
        let Ok(files) = self.render_build_cache.template_files(&self.provider) else {
            return false;
        };
        re_formats::find_not_template(&files, template_name)
            .and_then(|template| re_formats::flatten_not_template_modifiers(&files, template).ok())
            .is_some_and(|modifiers| {
                modifiers.iter().any(|modifier| {
                    modifier.modifier_type == MODEL && !modifier.payload_string.trim().is_empty()
                })
            })
    }

    /// Adds a thing made in play to what is drawn. Says whether the scene has to be taken to
    /// the GPU for it, or `None` when there is nothing to draw.
    fn add_runtime_model_thing(
        &mut self,
        source_session_index: usize,
        thing_guid: i32,
        owner_guid: i32,
        template_name_handle: Option<u32>,
    ) -> Option<bool> {
        if self
            .script_runtime
            .as_ref()
            .is_some_and(|runtime| !runtime.thing_belongs_to_current_location(thing_guid))
        {
            return None;
        }
        let template_name =
            self.runtime_template_name(source_session_index, template_name_handle)?;
        let runtime = self.script_runtime.as_ref()?;
        let position = runtime
            .thing_position(thing_guid)
            .or_else(|| {
                (owner_guid != 0)
                    .then(|| runtime.thing_position(owner_guid))
                    .flatten()
            })
            .unwrap_or([0.0; 3]);
        let orientation = runtime.thing_orientation(thing_guid).unwrap_or([0.0; 3]);
        let plan = self.scene_plan.as_mut()?;
        if plan
            .instances
            .iter()
            .any(|instance| i32::try_from(instance.thing_guid).ok() == Some(thing_guid))
        {
            self.removed_dynamic_model_guids.remove(&thing_guid);
            return Some(false);
        }
        let next_thing_index = plan
            .instances
            .iter()
            .map(|instance| instance.thing_index)
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        let thing_guid_u32 = u32::try_from(thing_guid).ok()?;
        let appended = re_scene::append_template_instance_to_render_scene_plan_with_cache(
            &self.provider,
            plan,
            &mut self.render_build_cache,
            next_thing_index,
            thing_guid_u32,
            &template_name,
            position,
            orientation,
        )
        .ok()?;
        if !appended {
            return None;
        }
        self.removed_dynamic_model_guids.remove(&thing_guid);
        self.console.runtime.print(format!(
            "dynamic_model_spawn thing={} owner={} template={} position=({:.1},{:.1},{:.1})",
            thing_guid, owner_guid, template_name, position[0], position[1], position[2]
        ));
        Some(true)
    }

    pub(crate) fn seed_runtime_thing_template_metadata(
        &mut self,
        source_session_index: usize,
        thing_guid: i32,
        template_name_handle: Option<u32>,
    ) {
        let Some(template_name) =
            self.runtime_template_name(source_session_index, template_name_handle)
        else {
            return;
        };
        let Ok(Some(metadata)) = self
            .render_build_cache
            .thing_template_metadata(&self.provider, &template_name)
        else {
            return;
        };
        if let Some(runtime) = self.script_runtime.as_mut() {
            runtime.seed_thing_template_metadata(thing_guid, metadata);
        }
    }

    pub(crate) fn remove_runtime_model_thing(&mut self, thing_guid: i32) -> bool {
        let Some(plan) = self.scene_plan.as_ref() else {
            return false;
        };
        let Some(instance) = plan
            .instances
            .iter()
            .find(|instance| i32::try_from(instance.thing_guid).ok() == Some(thing_guid))
        else {
            return false;
        };
        self.removed_dynamic_model_guids.insert(thing_guid);
        self.scene_renderer.as_mut().is_some_and(|scene_renderer| {
            scene_renderer.set_model_thing_hidden(instance.thing_index, true)
        })
    }

    pub(crate) fn hide_arrow_mesh(&mut self, actor_guid: i32) -> bool {
        let Some(render_thing_guid) = self.render_thing_guid_for_actor_guid(actor_guid) else {
            return false;
        };
        self.scene_renderer.as_mut().is_some_and(|scene_renderer| {
            scene_renderer.set_model_surface_hidden_for_thing_guid(
                render_thing_guid,
                true,
                "arrowmeshshape",
                true,
            )
        })
    }

    pub(crate) fn sync_runtime_model_rollover(&mut self, dt: f32) -> usize {
        let swinging_actors = self
            .combat
            .pending_attacks
            .keys()
            .copied()
            .collect::<BTreeSet<_>>();
        let discipline_casting_actors = self
            .active_discipline_casts
            .keys()
            .copied()
            .collect::<BTreeSet<_>>();
        // A belt or inventory item under the pointer is described instead of the world, and
        // nothing in the world lights up under the status bar or an open side pane.
        let menu_open = self.menu_blocks_rollover();
        let ui_item = if menu_open {
            None
        } else {
            self.hovered_ui_item_guid()
        };
        let over_status_bar = self
            .desktop_input
            .pointer
            .last_cursor
            .is_some_and(|cursor| {
                let point = [cursor.x as f32, cursor.y as f32];
                self.point_over_status_bar(point) || self.point_over_side_pane(point)
            });
        let target = match (
            self.script_runtime.as_ref(),
            self.camera.as_ref(),
            self.player.as_ref(),
            self.renderer.as_ref(),
            self.desktop_input.pointer.last_cursor,
        ) {
            // Like clicks, hovering only picks world things while the player owns the camera;
            // a script-driven camera (cutscene path or shot) leaves nothing under the cursor.
            (Some(runtime), Some(camera), Some(player), Some(renderer), Some(cursor))
                if !menu_open
                    && ui_item.is_none()
                    && !over_status_bar
                    && !self.script_camera_owned
                    && !self.desktop_input.pointer.looking
                    && !self.console.active
                    && self.buy_sell.is_none()
                    && self.read_text.is_none() =>
            {
                runtime.screen_rollover_world_target(
                    camera,
                    &player.collision,
                    [cursor.x, cursor.y],
                    renderer.config().width,
                    renderer.config().height,
                    &swinging_actors,
                    &discipline_casting_actors,
                )
            }
            _ => None,
        };
        // With no cursor to point with, it is what the player would act on.
        let target = if self.led_without_cursor() {
            self.update_aim()
        } else {
            target
        };
        let described = ui_item.or(target);
        let rollover_refresh_generation = described
            .and_then(|target_guid| {
                self.script_runtime
                    .as_ref()
                    .map(|runtime| runtime.item_rollover_refresh_generation(target_guid))
            })
            .unwrap_or(0);
        let cached_rollover_generation = self
            .model_rollover_item_usable
            .and_then(|(guid, generation, _)| (Some(guid) == described).then_some(generation));
        if described != self.rollover_described_guid
            || cached_rollover_generation != Some(rollover_refresh_generation)
        {
            self.model_rollover_item_usable = described.and_then(|target_guid| {
                let runtime = self.script_runtime.as_ref()?;
                let game_type = runtime.thing_game_types.get(&target_guid).copied()?;
                if !matches!(
                    game_type,
                    THING_TYPE_ITEM | THING_TYPE_WEAPON | THING_TYPE_ARMOR
                ) {
                    return None;
                }
                let player_guid = runtime.current_player_guid();
                let usable = player_guid == 0
                    || (runtime.rollover_item_script_usable(player_guid, target_guid)
                        && runtime.item_can_use_after_callbacks(target_guid, player_guid));
                Some((target_guid, rollover_refresh_generation, usable))
            });
            self.rollover_described_guid = described;
        }
        if target != self.model_rollover_target {
            if let (Some(target_guid), Some(runtime)) = (target, self.script_runtime.as_ref()) {
                self.model_rollover_colors
                    .insert(target_guid, runtime.rollover_highlight_rgb(target_guid));
            }
            self.model_rollover_target = target;
        }

        if let Some(target) = target {
            self.model_rollover_intensities.entry(target).or_insert(0.0);
        }
        let mut gpu_updates = Vec::new();
        let colors = &self.model_rollover_colors;
        self.model_rollover_intensities.retain(|guid, intensity| {
            let next = model_rollover_intensity(*intensity, Some(*guid) == target, dt);
            *intensity = next;
            if let Ok(thing_guid) = u32::try_from(*guid) {
                let color = colors.get(guid).copied().unwrap_or([0; 3]);
                gpu_updates.push((thing_guid, next, color));
            }
            next > f32::EPSILON || Some(*guid) == target
        });
        let intensities = &self.model_rollover_intensities;
        self.model_rollover_colors
            .retain(|guid, _| intensities.contains_key(guid));

        let (Some(renderer), Some(scene_renderer)) = (&self.renderer, &mut self.scene_renderer)
        else {
            return 0;
        };
        gpu_updates
            .into_iter()
            .map(|(guid, intensity, color)| {
                scene_renderer.set_model_rollover_for_thing_guid(
                    renderer.queue(),
                    guid,
                    intensity,
                    color,
                )
            })
            .sum()
    }

    pub(crate) fn sync_runtime_model_surface_visibility(&mut self) -> usize {
        self.sync_runtime_open_hands();
        let visibility = self
            .script_runtime
            .as_ref()
            .map(|runtime| runtime.model_fist_visibility_snapshot())
            .unwrap_or_default();
        let visibility = visibility
            .into_iter()
            .filter_map(|(actor_guid, fists_hidden, weapon)| {
                let fists_hidden =
                    fists_hidden || self.open_hands_shown.get(&actor_guid) == Some(&true);
                let fists_hidden = if self
                    .script_runtime
                    .as_ref()
                    .is_some_and(|g| g.current_player_guid() == actor_guid)
                {
                    self.console.hands.map_or(fists_hidden, |show| !show)
                } else {
                    fists_hidden
                };
                self.render_thing_guid_for_actor_guid(actor_guid)
                    .map(|thing_guid| (actor_guid, thing_guid, fists_hidden, weapon))
            })
            .collect::<Vec<_>>();
        let Some(scene_renderer) = &mut self.scene_renderer else {
            return 0;
        };
        let mut changed = 0usize;
        for (actor_guid, thing_guid, fists_hidden, weapon) in visibility {
            for surface_tag in ["fist_lshape", "fist_rshape"] {
                changed = changed.saturating_add(usize::from(
                    scene_renderer.set_model_surface_hidden_for_thing_guid(
                        thing_guid,
                        false,
                        surface_tag,
                        fists_hidden,
                    ),
                ));
            }
            let weapon_changed = arrow_mesh_weapon_reset_needed(
                self.model_surface_weapon_by_actor.get(&actor_guid).cloned(),
                weapon.clone(),
            );
            if weapon_changed {
                self.model_surface_weapon_by_actor
                    .insert(actor_guid, weapon);
                changed = changed.saturating_add(usize::from(
                    scene_renderer.set_model_surface_hidden_for_thing_guid(
                        thing_guid,
                        true,
                        "arrowmeshshape",
                        true,
                    ),
                ));
            }
        }
        changed
    }

    pub(crate) fn apply_script_render_updates(&mut self, updates: &[ScriptRenderUpdate]) -> usize {
        if updates.is_empty() {
            return 0;
        }
        // A thing made beside another goes to its spot before it is first drawn.
        if let (Some(runtime), Some(player)) = (&mut self.script_runtime, &self.player) {
            runtime.resolve_pending_move_near(Some(&player.collision));
        }
        let told = self
            .script_runtime
            .as_ref()
            .map(|runtime| runtime.told_by_guid(updates));
        let updates = told.as_deref().unwrap_or(updates);
        self.add_spawned_model_things(updates);
        for update in updates {
            self.apply_particle_control_update(update);
            if let ScriptRenderUpdate::DynamicModelSpawn {
                source_session_index,
                thing_guid,
                template_name,
            } = *update
            {
                if self.spawn_runtime_model_thing(
                    source_session_index,
                    thing_guid,
                    0,
                    Some(template_name),
                ) {
                    // The thing came from an inventory, where nothing is picked by the
                    // pointer; in the world it is picked by its template's shape.
                    self.sync_runtime_thing_collision_profile_from_scene_plan(thing_guid);
                    let _ = self.sync_runtime_thing_collision_bounds_from_scene_plan(thing_guid);
                }
            }
            if let ScriptRenderUpdate::ModelSet {
                source_session_index,
                thing_guid,
                model_name,
                loaded,
            } = *update
            {
                let _ =
                    self.set_runtime_model(source_session_index, thing_guid, model_name, loaded);
            }
            if let ScriptRenderUpdate::PlayerHeadModelSet {
                source_session_index,
                player_guid,
                model_name,
            } = *update
            {
                let _ = self.set_runtime_player_head_model(
                    source_session_index,
                    player_guid,
                    model_name,
                );
            }
            if let ScriptRenderUpdate::ActorNoItemArmorSet {
                source_session_index,
                actor_guid,
                armor_name,
            } = *update
            {
                let _ = self.set_runtime_actor_no_item_armor(
                    source_session_index,
                    actor_guid,
                    armor_name,
                );
            }
            if let ScriptRenderUpdate::ActorArmorVariantSet {
                actor_guid,
                armor_name,
            } = *update
            {
                let _ = self.set_runtime_actor_armor_variant_fixed(actor_guid, armor_name);
                let _ = self.sync_runtime_actor_armor_visibility(actor_guid);
            }
            if let ScriptRenderUpdate::ActorArmorVisibilitySet { actor_guid } = *update {
                let _ = self.sync_runtime_actor_armor_visibility(actor_guid);
            }
            if let ScriptRenderUpdate::ActorWeaponVariantSet { actor_guid } = *update {
                let _ = self.sync_runtime_actor_weapon_variant(actor_guid);
                let _ = self.sync_runtime_actor_shield_visibility(actor_guid);
                let _ = self.sync_runtime_model_surface_visibility();
            }
            if let ScriptRenderUpdate::ActorWeaponVisibilitySet { actor_guid } = *update {
                let _ = self.sync_runtime_actor_weapon_visibility(actor_guid);
            }
            if let ScriptRenderUpdate::ActorShieldVariantSet { actor_guid } = *update {
                let _ = self.sync_runtime_actor_shield_variant(actor_guid);
            }
            if let ScriptRenderUpdate::ActorShieldVisibilitySet { actor_guid } = *update {
                let _ = self.sync_runtime_actor_shield_visibility(actor_guid);
            }
            if let ScriptRenderUpdate::ActorShapeShiftSet {
                source_session_index,
                actor_guid,
                template_name,
                flags,
            } = *update
            {
                let _ = self.set_runtime_actor_shape_shift(
                    source_session_index,
                    actor_guid,
                    template_name,
                    flags,
                );
            }
            if let ScriptRenderUpdate::ActorShapeShiftClear { actor_guid } = *update {
                let _ = self.clear_runtime_actor_shape_shift(actor_guid);
            }
            if let ScriptRenderUpdate::ModelMotionSetMode {
                thing_guid,
                motion_set_mode,
                motion,
                speed_bits,
            } = *update
            {
                let speed = script_motion_render_speed(f32::from_bits(speed_bits));
                let _ =
                    self.play_scripted_motion_set_mode(thing_guid, motion_set_mode, motion, speed);
            }
            self.apply_dynamic_model_transform_update(update);
            if let ScriptRenderUpdate::ModelAlpha {
                thing_guid,
                alpha_bits,
                ramp_time_bits,
            } = *update
            {
                self.start_runtime_model_alpha_ramp(
                    thing_guid,
                    re_game::RuntimeAlphaState {
                        alpha_bits,
                        ramp_time_bits,
                    },
                    re_core::clock::now(),
                );
            }
            if let ScriptRenderUpdate::ModelScale {
                thing_guid,
                command,
            } = *update
            {
                self.start_runtime_model_scale_ramp(thing_guid, command, re_core::clock::now());
            }
            if let ScriptRenderUpdate::ModelShellSet {
                source_session_index,
                thing_guid,
                material_name,
                flags,
                start_alpha_bits,
                end_alpha_bits,
                ramp_time_bits,
            } = *update
                && let Some(material_name) = material_name.and_then(|handle| {
                    self.script_runtime.as_ref().and_then(|runtime| {
                        runtime
                            .sessions
                            .get(source_session_index)?
                            .session
                            .script_runtime
                            .host()
                            .string_value(handle)
                            .map(str::to_owned)
                    })
                })
            {
                self.set_runtime_model_shell(
                    thing_guid,
                    material_name,
                    flags,
                    f32::from_bits(start_alpha_bits),
                    f32::from_bits(end_alpha_bits),
                    f32::from_bits(ramp_time_bits),
                    re_core::clock::now(),
                );
            }
            if let ScriptRenderUpdate::ModelShellClear { thing_guid } = *update {
                self.clear_runtime_model_shell(thing_guid);
            }
            if let ScriptRenderUpdate::ScriptProjectileFired {
                source_session_index,
                projectile_guid,
                owner_guid,
                template_name,
                target_guid,
                target_position_bits,
                fire_offset_bits,
            } = *update
            {
                self.activate_script_projectile(
                    source_session_index,
                    projectile_guid,
                    owner_guid,
                    template_name,
                    target_guid,
                    target_position_bits,
                    fire_offset_bits,
                );
            }
            if let ScriptRenderUpdate::ActorActionStopped { actor_guid } = *update {
                self.cancel_actor_discipline_cast(actor_guid, "action_stopped");
                let _ = self.end_shown_action(actor_guid, "actor_action_stopped");
                self.stop_feeding_of(actor_guid, false);
            }
            if let ScriptRenderUpdate::ActorFeed {
                actor_guid,
                target_guid,
            } = *update
            {
                self.order_feed(actor_guid, target_guid);
            }
            if let ScriptRenderUpdate::ActorStopFeeding { actor_guid } = *update {
                self.stop_feeding_of(actor_guid, false);
            }
            if let ScriptRenderUpdate::ModelMotionStopped { thing_guid } = *update {
                let _ = self.show_rest_pose_unless_acting(thing_guid);
            }
            if let ScriptRenderUpdate::ModelActionStopped { thing_guid } = *update {
                // A cast plays as the actor's action, so it goes with it.
                self.cancel_actor_discipline_cast(thing_guid, "action_stopped");
                let _ = self.end_shown_action(thing_guid, "thing_action_stopped");
                self.stop_feeding_of(thing_guid, false);
            }
            if let ScriptRenderUpdate::ActorCast {
                source_session_index,
                actor_guid,
                target_guid,
                source_item_guid,
                target_position_bits,
                discipline_name,
                level,
                flags,
                motion_mode,
                max_distance_bits,
                resource_stat,
                resource_cost_bits,
                resource_sufficient,
                recast_time_ms,
            } = *update
            {
                self.start_actor_discipline_cast(
                    source_session_index,
                    source_item_guid,
                    actor_guid,
                    target_guid,
                    target_position_bits,
                    discipline_name,
                    level,
                    flags,
                    motion_mode,
                    max_distance_bits,
                    resource_stat,
                    resource_cost_bits,
                    resource_sufficient,
                    recast_time_ms,
                );
            }
        }
        let (player_position_changed, player_rotation_changed) =
            self.sync_player_transform_from_script_render_updates(updates);
        // Turning the player does not turn the view.
        if player_position_changed {
            self.follow_player_now();
        }
        let player_visual_updates = if player_position_changed || player_rotation_changed {
            self.sync_and_apply_player_visual_to_controller()
        } else {
            0
        };
        let Some(renderer) = &self.renderer else {
            return player_visual_updates;
        };
        let Some(scene_renderer) = &mut self.scene_renderer else {
            return player_visual_updates;
        };
        for update in updates {
            if let ScriptRenderUpdate::CameraScreenEffect {
                start_time_ms,
                command,
            } = *update
            {
                scene_renderer.apply_camera_screen_effect_command(
                    renderer.queue(),
                    start_time_ms,
                    command,
                );
            }
            if let ScriptRenderUpdate::ModelAlpha { thing_guid, .. } = *update
                && let Ok(thing_guid_u32) = u32::try_from(thing_guid)
                && let Some(alpha) = self
                    .model_alpha_ramps
                    .get(&thing_guid)
                    .map(|entry| entry.current_alpha)
            {
                scene_renderer.set_model_alpha_for_thing_guid(
                    renderer.queue(),
                    thing_guid_u32,
                    alpha,
                );
            }
            if let ScriptRenderUpdate::ModelScale { thing_guid, .. } = *update
                && let Ok(thing_guid_u32) = u32::try_from(thing_guid)
                && let Some(scale) = self
                    .model_scale_ramps
                    .get(&thing_guid)
                    .map(|entry| entry.current_scale)
            {
                scene_renderer.set_model_scale_for_thing_guid(
                    renderer.queue(),
                    thing_guid_u32,
                    scale,
                );
            }
        }
        let runtime = self.script_runtime.as_ref();
        let (deltas, rotations) = model_moves(
            updates,
            |thing_index, thing_handle| {
                let guid = i32::try_from(thing_handle).ok()?;
                let runtime = runtime?;
                let (_, _, index, position) = runtime.thing_render_position(guid)?;
                (index == thing_index).then(|| (position, runtime.thing_orientation(guid)))
            },
            |thing_index| scene_renderer.model_thing_placement(thing_index),
        );
        let visibility = updates
            .iter()
            .filter_map(|update| match *update {
                ScriptRenderUpdate::SetHidden {
                    thing_index,
                    hidden,
                    ..
                } => Some((thing_index, hidden)),
                ScriptRenderUpdate::Translate { .. }
                | ScriptRenderUpdate::MoveToFrame { .. }
                | ScriptRenderUpdate::RotatePivot { .. }
                | ScriptRenderUpdate::DynamicModelSetPosition { .. }
                | ScriptRenderUpdate::DynamicModelSetOrientation { .. }
                | ScriptRenderUpdate::DynamicModelSetHidden { .. }
                | ScriptRenderUpdate::ModelMotionSetMode { .. }
                | ScriptRenderUpdate::ModelSet { .. }
                | ScriptRenderUpdate::PlayerHeadModelSet { .. }
                | ScriptRenderUpdate::ActorNoItemArmorSet { .. }
                | ScriptRenderUpdate::ActorArmorVariantSet { .. }
                | ScriptRenderUpdate::ActorArmorVisibilitySet { .. }
                | ScriptRenderUpdate::ActorWeaponVariantSet { .. }
                | ScriptRenderUpdate::ActorWeaponVisibilitySet { .. }
                | ScriptRenderUpdate::ActorShieldVariantSet { .. }
                | ScriptRenderUpdate::ActorShieldVisibilitySet { .. }
                | ScriptRenderUpdate::ActorShapeShiftSet { .. }
                | ScriptRenderUpdate::ActorShapeShiftClear { .. }
                | ScriptRenderUpdate::ParticleThingSpawned { .. }
                | ScriptRenderUpdate::DynamicModelSpawn { .. }
                | ScriptRenderUpdate::ScriptProjectileFired { .. }
                | ScriptRenderUpdate::ParticleEmitterEnabled { .. }
                | ScriptRenderUpdate::ParticleAttached { .. }
                | ScriptRenderUpdate::ParticleDetached { .. }
                | ScriptRenderUpdate::ParticleThingRemoved { .. }
                | ScriptRenderUpdate::ActorActionStopped { .. }
                | ScriptRenderUpdate::ActorFeed { .. }
                | ScriptRenderUpdate::ActorStopFeeding { .. }
                | ScriptRenderUpdate::ModelActionStopped { .. }
                | ScriptRenderUpdate::ModelMotionStopped { .. }
                | ScriptRenderUpdate::ActorCast { .. }
                | ScriptRenderUpdate::CameraScreenEffect { .. }
                | ScriptRenderUpdate::ModelAlpha { .. }
                | ScriptRenderUpdate::ModelScale { .. }
                | ScriptRenderUpdate::ModelShellSet { .. }
                | ScriptRenderUpdate::ModelShellClear { .. } => None,
            })
            .collect::<Vec<_>>();
        let visibility_changes = visibility
            .iter()
            .filter(|(thing_index, hidden)| {
                scene_renderer.set_model_thing_hidden(*thing_index, *hidden)
            })
            .count();
        scene_renderer.translate_model_drawables_by_thing_indices(renderer.queue(), &deltas)
            + scene_renderer
                .rotate_model_drawables_around_pivots_by_thing_indices(renderer.queue(), &rotations)
            + visibility_changes
            + player_visual_updates
    }
}

/// The moves and turns that bring the models a batch of updates moves to where their things
/// stand. The scene may have been built anew since the updates were made, with everything
/// already in its place, so each goes from where it is drawn. The updates themselves are only
/// gone by for a thing or a model whose place is not known.
#[allow(clippy::type_complexity)]
pub(crate) fn model_moves(
    updates: &[ScriptRenderUpdate],
    standing: impl Fn(usize, u32) -> Option<([f32; 3], Option<[f32; 3]>)>,
    drawn: impl Fn(usize) -> Option<([f32; 3], Option<[f32; 3]>)>,
) -> (Vec<(usize, [f32; 3])>, Vec<(usize, [f32; 3], [f32; 3])>) {
    let mut things = BTreeMap::new();
    for update in updates {
        let (thing_index, thing_handle, turned) = match *update {
            ScriptRenderUpdate::Translate {
                thing_index,
                thing_handle,
                ..
            } => (thing_index, thing_handle, false),
            ScriptRenderUpdate::MoveToFrame {
                thing_index,
                thing_handle,
                ..
            }
            | ScriptRenderUpdate::RotatePivot {
                thing_index,
                thing_handle,
                ..
            } => (thing_index, thing_handle, true),
            _ => continue,
        };
        things.entry(thing_index).or_insert((thing_handle, false)).1 |= turned;
    }
    let mut moves = Vec::new();
    let mut turns = Vec::new();
    let mut by_updates = BTreeSet::new();
    for (thing_index, (thing_handle, turned)) in things {
        let placed = standing(thing_index, thing_handle).zip(drawn(thing_index));
        let Some(((position, faced), (from, drawn_facing))) = placed else {
            by_updates.insert(thing_index);
            continue;
        };
        let turn = match faced.zip(drawn_facing) {
            Some((faced, from)) => re_scene::thing_orientation_rotation_between(from, faced),
            None if turned => {
                by_updates.insert(thing_index);
                continue;
            }
            None => [0.0; 3],
        };
        moves.push((
            thing_index,
            std::array::from_fn(|axis| position[axis] - from[axis]),
        ));
        if turned {
            turns.push((thing_index, position, turn));
        }
    }
    moves.extend(updates.iter().filter_map(|update| match *update {
        ScriptRenderUpdate::Translate { thing_index, .. }
        | ScriptRenderUpdate::MoveToFrame { thing_index, .. }
            if by_updates.contains(&thing_index) =>
        {
            Some((thing_index, update.delta()))
        }
        _ => None,
    }));
    turns.extend(
        rotations_after_translations(updates)
            .into_iter()
            .filter(|(thing_index, ..)| by_updates.contains(thing_index)),
    );
    (moves, turns)
}

/// The turns of a batch of updates, each about the pivot it has once the batch's moves are
/// made. The renderer moves things before it turns them, so a thing turned and then moved
/// in the batch turns about its pivot carried along by the moves that come after the turn,
/// which leaves it just where turning and then moving would.
pub(crate) fn rotations_after_translations(
    updates: &[ScriptRenderUpdate],
) -> Vec<(usize, [f32; 3], [f32; 3])> {
    let mut rotations = Vec::new();
    for (index, update) in updates.iter().enumerate() {
        let (thing_index, pivot, rotation_degrees) = match *update {
            ScriptRenderUpdate::RotatePivot {
                thing_index,
                pivot,
                rotation_degrees,
                ..
            } => (thing_index, pivot, rotation_degrees),
            ScriptRenderUpdate::MoveToFrame {
                thing_index,
                to,
                rotation_degrees,
                ..
            } => (thing_index, to, rotation_degrees),
            _ => continue,
        };
        let mut pivot = pivot;
        for later in &updates[index + 1..] {
            if let ScriptRenderUpdate::Translate {
                thing_index: moved, ..
            }
            | ScriptRenderUpdate::MoveToFrame {
                thing_index: moved, ..
            } = *later
                && moved == thing_index
            {
                let delta = later.delta();
                pivot = [
                    pivot[0] + delta[0],
                    pivot[1] + delta[1],
                    pivot[2] + delta[2],
                ];
            }
        }
        rotations.push((thing_index, pivot, rotation_degrees));
    }
    rotations
}
