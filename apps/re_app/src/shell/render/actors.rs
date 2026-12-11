//! Actor, player and equipment visuals.

use super::*;

/// The move speed at or below which a player limps instead of walking.
const PLAYER_LIMP_MOVE_SPEED: f32 = 0.8;

pub(crate) fn arrow_mesh_weapon_reset_needed(
    previous_weapon: Option<Option<ModelSurfaceWeaponKey>>,
    current_weapon: Option<ModelSurfaceWeaponKey>,
) -> bool {
    previous_weapon != Some(current_weapon)
}

pub(crate) fn attachment_relative_matrix(
    parent_world: [f32; 12],
    current_child_world: [f32; 12],
    original_child_orientation: [f32; 3],
    offset: [f32; 3],
    flags: i32,
) -> [f32; 12] {
    let mut child_world = if flags & 0x1000 == 0 {
        parent_world
    } else {
        current_child_world
    };
    if flags & 0x4000 == 0 {
        let rotated_offset = [
            parent_world[0] * offset[0] + parent_world[3] * offset[1] + parent_world[6] * offset[2],
            parent_world[1] * offset[0] + parent_world[4] * offset[1] + parent_world[7] * offset[2],
            parent_world[2] * offset[0] + parent_world[5] * offset[1] + parent_world[8] * offset[2],
        ];
        child_world[9] += rotated_offset[0];
        child_world[10] += rotated_offset[1];
        child_world[11] += rotated_offset[2];
    }
    let mut relative = window_mat34_multiply(window_mat34_rigid_inverse(parent_world), child_world);
    if flags & 0x2000 == 0 {
        relative = window_mat34_with_identity_rotation(relative);
    }
    if flags & 0x8000 == 0 {
        relative = window_mat34_with_rotation(relative, original_child_orientation);
    }
    relative
}

pub(crate) fn resolve_render_actor_thing_guid(
    actor_guid: i32,
    current_player_guid: Option<i32>,
    player_visual_guid: Option<u32>,
    plan: Option<&re_scene::RenderScenePlan>,
) -> Option<u32> {
    if current_player_guid == Some(actor_guid) {
        // Startup Codex callbacks may target currentPlayer before WindowPlayerState
        // has published its synthetic visual GUID. The drawable is already present
        // in the retained plan, so resolve that known synthetic identity directly.
        // Otherwise EnableActorWeapon(false) misses the sleeping Christof weapon and
        // only starts affecting it after a later motion/rebuild.
        let visual_guid = player_visual_guid.or_else(|| {
            plan.and_then(|plan| {
                plan.drawables
                    .iter()
                    .any(|drawable| drawable.thing_guid == PLAYER_VISUAL_THING_GUID)
                    .then_some(PLAYER_VISUAL_THING_GUID)
            })
        });
        if let Some(visual_guid) = visual_guid
            && plan.is_some_and(|plan| {
                plan.drawables
                    .iter()
                    .any(|drawable| drawable.thing_guid == visual_guid)
            })
        {
            return Some(visual_guid);
        }
    }
    u32::try_from(actor_guid).ok()
}

impl WindowShell {
    pub(crate) fn render_actor_thing_guid(&self, actor_guid: i32) -> Option<u32> {
        let current_player_guid = self
            .script_runtime
            .as_ref()
            .map(|runtime| runtime.current_player_guid());
        let visual_guid = self
            .player
            .as_ref()
            .and_then(|player| player.visual.as_ref())
            .map(|visual| visual.thing_guid);
        resolve_render_actor_thing_guid(
            actor_guid,
            current_player_guid,
            visual_guid,
            self.scene_plan.as_ref(),
        )
    }

    pub(crate) fn attachment_parent_world_matrix(
        &mut self,
        parent_guid: i32,
        bone_index: i32,
    ) -> Option<[f32; 12]> {
        if bone_index >= 0
            && let Ok(parent_guid) = u32::try_from(parent_guid)
            && let Some(matrix) = self.scene_renderer.as_mut().and_then(|renderer| {
                renderer.model_bone_world_matrix_for_thing_guid(parent_guid, bone_index as usize)
            })
        {
            return Some(matrix);
        }
        self.runtime_thing_object_matrix(parent_guid)
    }

    pub(crate) fn register_model_attachment(
        &mut self,
        child_guid: i32,
        parent_guid: i32,
        bone_index: i32,
        offset: [f32; 3],
        flags: i32,
    ) -> bool {
        if child_guid == 0 || parent_guid == 0 || child_guid == parent_guid {
            return false;
        }
        let Some(parent_world) = self.attachment_parent_world_matrix(parent_guid, bone_index)
        else {
            return false;
        };
        let original_child_orientation = self
            .script_runtime
            .as_ref()
            .and_then(|runtime| runtime.thing_orientation(child_guid))
            .unwrap_or([0.0; 3]);
        let current_child_world = self
            .runtime_thing_object_matrix(child_guid)
            .unwrap_or_else(|| window_mat34_from_transform([0.0; 3], original_child_orientation));
        let relative = attachment_relative_matrix(
            parent_world,
            current_child_world,
            original_child_orientation,
            offset,
            flags,
        );
        self.dynamic_model_attachments.insert(
            child_guid,
            WindowDynamicModelAttachment {
                parent_guid,
                bone_index,
                relative_matrix: relative,
                flags,
            },
        );
        true
    }

    pub(crate) fn sync_runtime_model_attachments(&mut self) -> usize {
        if self.dynamic_model_attachments.is_empty() {
            return 0;
        }
        let attachments = self
            .dynamic_model_attachments
            .iter()
            .map(|(&child_guid, &attachment)| (child_guid, attachment))
            .collect::<Vec<_>>();
        let mut changed = 0usize;
        // Attachments can be nested. A bounded parent-first relaxation pass
        // mirrors the recursive parent update without risking malformed cycles.
        for _ in 0..8 {
            let mut pass_changed = false;
            for &(child_guid, attachment) in &attachments {
                let Some(parent_world) = self
                    .attachment_parent_world_matrix(attachment.parent_guid, attachment.bone_index)
                else {
                    continue;
                };
                let child_world = window_mat34_multiply(parent_world, attachment.relative_matrix);
                let position = window_mat34_translation(child_world);
                let orientation = window_mat34_orientation_degrees(child_world);
                let current = self.script_runtime.as_ref().map(|runtime| {
                    (
                        runtime.thing_position(child_guid),
                        runtime.thing_orientation(child_guid),
                    )
                });
                let needs_position = current
                    .as_ref()
                    .and_then(|value| value.0)
                    .is_none_or(|value| interaction_distance(value, position) > 0.0001);
                let needs_orientation =
                    current
                        .as_ref()
                        .and_then(|value| value.1)
                        .is_none_or(|value| {
                            value.iter().zip(orientation).any(|(from, to)| {
                                normalized_degrees_delta(*from, to).abs() > 0.0001
                            })
                        });
                if !needs_position && !needs_orientation {
                    continue;
                }
                if let Some(runtime) = self.script_runtime.as_mut() {
                    if needs_position {
                        runtime.seed_thing_position(child_guid, position);
                    }
                    if needs_orientation {
                        runtime.seed_thing_orientation(child_guid, orientation);
                    }
                }
                let current_player_guid = self
                    .script_runtime
                    .as_ref()
                    .map(GameRuntime::current_player_guid)
                    .unwrap_or(0);
                if child_guid == current_player_guid
                    && let Some(player) = self.player.as_mut()
                {
                    if needs_position {
                        player.controller.position = position;
                    }
                    if needs_orientation {
                        player.controller.yaw_radians =
                            visual_yaw_degrees_to_player_controller_yaw(orientation[2]);
                    }
                    if let Some(camera) = self.camera.as_mut() {
                        sync_camera_to_player(camera, Some(player));
                    }
                }
                if needs_position {
                    changed += usize::from(self.apply_dynamic_model_transform_update(
                        &ScriptRenderUpdate::DynamicModelSetPosition {
                            thing_guid: child_guid,
                            to: position,
                        },
                    ));
                }
                if needs_orientation {
                    changed += usize::from(self.apply_dynamic_model_transform_update(
                        &ScriptRenderUpdate::DynamicModelSetOrientation {
                            thing_guid: child_guid,
                            to: orientation,
                        },
                    ));
                }
                pass_changed = true;
            }
            if !pass_changed {
                break;
            }
        }
        changed
    }

    pub(crate) fn set_runtime_player_head_model(
        &mut self,
        source_session_index: usize,
        player_guid: i32,
        model_name_handle: Option<u32>,
    ) -> bool {
        let Some(model_name) = self.runtime_template_name(source_session_index, model_name_handle)
        else {
            return false;
        };
        let Ok(player_guid_u32) = u32::try_from(player_guid) else {
            return false;
        };
        let Some(plan) = self.scene_plan.as_mut() else {
            return false;
        };
        let skip_animation_drawable_index = plan
            .instances
            .iter()
            .find(|instance| instance.thing_guid == player_guid_u32)
            .and_then(|instance| instance.head_drawable_index)
            .and_then(|index| usize::try_from(index).ok());
        let Ok(replaced) = re_scene::replace_player_head_drawable_in_render_scene_plan_with_cache(
            &self.provider,
            plan,
            &mut self.render_build_cache,
            player_guid_u32,
            &model_name,
        ) else {
            return false;
        };
        if !replaced {
            return false;
        }
        if !self.rebuild_scene_renderer_from_retained_plan_skipping_animation(
            skip_animation_drawable_index,
        ) {
            return false;
        }
        self.replay_render_thing_channels(player_guid, player_guid_u32);
        self.console.runtime.print(format!(
            "dynamic_player_head_model_set player={} model={}",
            player_guid, model_name
        ));
        true
    }

    pub(crate) fn set_runtime_actor_no_item_armor(
        &mut self,
        source_session_index: usize,
        actor_guid: i32,
        armor_name_handle: Option<u32>,
    ) -> bool {
        let Some(armor_name) = self.runtime_template_name(source_session_index, armor_name_handle)
        else {
            return false;
        };
        self.set_runtime_actor_armor_variant(actor_guid, &armor_name)
    }

    pub(crate) fn set_runtime_actor_armor_variant(
        &mut self,
        actor_guid: i32,
        armor_name: &str,
    ) -> bool {
        let Ok(actor_guid_u32) = u32::try_from(actor_guid) else {
            return false;
        };
        let Some(plan) = self.scene_plan.as_mut() else {
            return false;
        };
        let Ok(replaced_drawable_indices) =
            re_scene::set_actor_no_item_armor_variant_in_render_scene_plan_with_cache(
                &self.provider,
                plan,
                &mut self.render_build_cache,
                actor_guid_u32,
                armor_name,
            )
        else {
            return false;
        };
        if replaced_drawable_indices.is_empty() {
            return false;
        }
        if !self.rebuild_scene_renderer_from_retained_plan_skipping_animations(
            &replaced_drawable_indices,
        ) {
            return false;
        }
        let _ = self.sync_runtime_thing_collision_bounds_from_scene_plan(actor_guid);
        self.replay_render_thing_channels(actor_guid, actor_guid_u32);
        let _ = self.sync_runtime_actor_weapon_variant(actor_guid);
        let _ = self.sync_runtime_actor_shield_variant(actor_guid);
        self.console.runtime.print(format!(
            "actor_no_item_armor_set actor={} armor={}",
            actor_guid, armor_name
        ));
        true
    }

    pub(crate) fn set_runtime_actor_armor_variant_fixed(
        &mut self,
        actor_guid: i32,
        armor_name: [u8; 32],
    ) -> bool {
        let end = armor_name
            .iter()
            .position(|&byte| byte == 0)
            .unwrap_or(armor_name.len());
        let Ok(armor_name) = std::str::from_utf8(&armor_name[..end]) else {
            return false;
        };
        self.set_runtime_actor_armor_variant(actor_guid, armor_name)
    }

    pub(crate) fn set_runtime_actor_shape_shift(
        &mut self,
        source_session_index: usize,
        actor_guid: i32,
        template_name_handle: Option<u32>,
        flags: i32,
    ) -> bool {
        let Some(template_name) =
            self.runtime_template_name(source_session_index, template_name_handle)
        else {
            return false;
        };
        let Ok(actor_guid_u32) = u32::try_from(actor_guid) else {
            return false;
        };
        let Ok(Some(profile)) = self
            .render_build_cache
            .actor_template_overlay_render_profile(&self.provider, &template_name)
        else {
            return false;
        };
        let Some(instance) = self
            .scene_plan
            .as_ref()
            .and_then(|plan| {
                plan.instances
                    .iter()
                    .find(|instance| instance.thing_guid == actor_guid_u32)
            })
            .cloned()
        else {
            return false;
        };
        self.actor_shape_shift_render_snapshots
            .entry(actor_guid)
            .or_insert_with(|| WindowActorShapeShiftRenderSnapshot {
                model_name: instance.model_name.clone(),
                motion_set_name: instance.motion_set_name.clone(),
                head_model_name: instance.head_model_name.clone(),
                head_motion_set_name: instance.head_motion_set_name.clone(),
            });

        let body_needs_rebuild = profile.model_name.is_some() || profile.motion_set_name.is_some();
        let head_needs_rebuild = flags & 0x2 == 0
            && (profile.head_model_name.is_some() || profile.head_motion_set_name.is_some());
        let body_model_name = body_needs_rebuild
            .then(|| profile.model_name.clone().or(instance.model_name.clone()))
            .flatten();
        let head_model_name = head_needs_rebuild
            .then(|| {
                profile
                    .head_model_name
                    .clone()
                    .or(instance.head_model_name.clone())
            })
            .flatten();
        if flags & 0x8 != 0 {
            if let Some(runtime) = self.script_runtime.as_mut() {
                runtime
                    .actor_shape_shift_weapon_templates
                    .insert(actor_guid, None);
            }
        } else if flags & 0x1 == 0
            && let Some(default_weapon_template) = profile.default_weapon_template.clone()
        {
            if let Some(runtime) = self.script_runtime.as_mut() {
                runtime
                    .actor_shape_shift_weapon_templates
                    .insert(actor_guid, Some(default_weapon_template));
            }
        }
        if flags & 0x4 == 0
            && let Some(foley_name) = profile.foley_name.clone()
        {
            self.actor_shape_shift_foley_names
                .insert(actor_guid, foley_name);
        }
        let mut replaced_drawables = Vec::new();
        if let Some(plan) = self.scene_plan.as_mut()
            && let Some(instance) = plan
                .instances
                .iter_mut()
                .find(|instance| instance.thing_guid == actor_guid_u32)
        {
            if let Some(motion_set_name) = profile.motion_set_name {
                instance.motion_set_name = Some(motion_set_name);
            }
            if flags & 0x2 == 0
                && let Some(head_motion_set_name) = profile.head_motion_set_name
            {
                instance.head_motion_set_name = Some(head_motion_set_name);
            }
        }
        if let Some(body_model_name) = body_model_name {
            let drawable_index = self
                .scene_plan
                .as_ref()
                .and_then(|plan| {
                    plan.instances
                        .iter()
                        .find(|instance| instance.thing_guid == actor_guid_u32)
                        .and_then(|instance| instance.drawable_index)
                })
                .and_then(|index| usize::try_from(index).ok());
            if let Some(plan) = self.scene_plan.as_mut()
                && re_scene::replace_model_drawable_in_render_scene_plan_with_cache(
                    &self.provider,
                    plan,
                    &mut self.render_build_cache,
                    actor_guid_u32,
                    &body_model_name,
                )
                .unwrap_or(false)
                && let Some(drawable_index) = drawable_index
            {
                replaced_drawables.push(drawable_index);
            }
        }
        if instance.thing_type == Some(7)
            && let Some(head_model_name) = head_model_name
        {
            let drawable_index = self
                .scene_plan
                .as_ref()
                .and_then(|plan| {
                    plan.instances
                        .iter()
                        .find(|instance| instance.thing_guid == actor_guid_u32)
                        .and_then(|instance| instance.head_drawable_index)
                })
                .and_then(|index| usize::try_from(index).ok());
            if let Some(plan) = self.scene_plan.as_mut()
                && re_scene::replace_player_head_drawable_in_render_scene_plan_with_cache(
                    &self.provider,
                    plan,
                    &mut self.render_build_cache,
                    actor_guid_u32,
                    &head_model_name,
                )
                .unwrap_or(false)
                && let Some(drawable_index) = drawable_index
            {
                replaced_drawables.push(drawable_index);
            }
        }
        if !replaced_drawables.is_empty()
            && !self
                .rebuild_scene_renderer_from_retained_plan_skipping_animations(&replaced_drawables)
        {
            return false;
        }
        let _ = self.sync_runtime_thing_collision_bounds_from_scene_plan(actor_guid);
        self.replay_render_thing_channels(actor_guid, actor_guid_u32);
        let _ = self.sync_runtime_actor_weapon_variant(actor_guid);
        let _ = self.sync_runtime_actor_shield_variant(actor_guid);
        let _ = self.sync_runtime_model_surface_visibility();
        true
    }

    pub(crate) fn clear_runtime_actor_shape_shift(&mut self, actor_guid: i32) -> bool {
        let Some(snapshot) = self.actor_shape_shift_render_snapshots.remove(&actor_guid) else {
            return false;
        };
        if let Some(runtime) = self.script_runtime.as_mut() {
            runtime
                .actor_shape_shift_weapon_templates
                .remove(&actor_guid);
        }
        self.actor_shape_shift_foley_names.remove(&actor_guid);
        let Ok(actor_guid_u32) = u32::try_from(actor_guid) else {
            return false;
        };
        if let Some(plan) = self.scene_plan.as_mut()
            && let Some(instance) = plan
                .instances
                .iter_mut()
                .find(|instance| instance.thing_guid == actor_guid_u32)
        {
            instance.motion_set_name = snapshot.motion_set_name.clone();
            instance.head_motion_set_name = snapshot.head_motion_set_name.clone();
        }
        let mut replaced_drawables = Vec::new();
        if let Some(model_name) = snapshot.model_name {
            let drawable_index = self
                .scene_plan
                .as_ref()
                .and_then(|plan| {
                    plan.instances
                        .iter()
                        .find(|instance| instance.thing_guid == actor_guid_u32)
                        .and_then(|instance| instance.drawable_index)
                })
                .and_then(|index| usize::try_from(index).ok());
            if let Some(plan) = self.scene_plan.as_mut()
                && re_scene::replace_model_drawable_in_render_scene_plan_with_cache(
                    &self.provider,
                    plan,
                    &mut self.render_build_cache,
                    actor_guid_u32,
                    &model_name,
                )
                .unwrap_or(false)
                && let Some(drawable_index) = drawable_index
            {
                replaced_drawables.push(drawable_index);
            }
        }
        if let Some(head_model_name) = snapshot.head_model_name {
            let drawable_index = self
                .scene_plan
                .as_ref()
                .and_then(|plan| {
                    plan.instances
                        .iter()
                        .find(|instance| instance.thing_guid == actor_guid_u32)
                        .and_then(|instance| instance.head_drawable_index)
                })
                .and_then(|index| usize::try_from(index).ok());
            if let Some(plan) = self.scene_plan.as_mut()
                && re_scene::replace_player_head_drawable_in_render_scene_plan_with_cache(
                    &self.provider,
                    plan,
                    &mut self.render_build_cache,
                    actor_guid_u32,
                    &head_model_name,
                )
                .unwrap_or(false)
                && let Some(drawable_index) = drawable_index
            {
                replaced_drawables.push(drawable_index);
            }
        }
        if !replaced_drawables.is_empty()
            && !self
                .rebuild_scene_renderer_from_retained_plan_skipping_animations(&replaced_drawables)
        {
            return false;
        }
        let _ = self.sync_runtime_thing_collision_bounds_from_scene_plan(actor_guid);
        self.replay_render_thing_channels(actor_guid, actor_guid_u32);
        let _ = self.sync_runtime_actor_weapon_variant(actor_guid);
        let _ = self.sync_runtime_actor_shield_variant(actor_guid);
        let _ = self.sync_runtime_model_surface_visibility();
        true
    }

    pub(crate) fn sync_runtime_actor_armor_visibility(&mut self, actor_guid: i32) -> bool {
        let Ok(actor_guid_u32) = u32::try_from(actor_guid) else {
            return false;
        };
        let hidden = self
            .script_runtime
            .as_ref()
            .is_some_and(|runtime| runtime.actor_armor_render_hidden(actor_guid));
        let Some(drawable_index) = self.scene_plan.as_ref().and_then(|plan| {
            plan.instances
                .iter()
                .find(|instance| instance.thing_guid == actor_guid_u32)
                .and_then(|instance| instance.drawable_index)
                .and_then(|index| usize::try_from(index).ok())
        }) else {
            return false;
        };
        self.scene_renderer
            .as_mut()
            .is_some_and(|renderer| renderer.set_model_drawable_hidden(drawable_index, hidden))
    }

    pub(crate) fn sync_runtime_actor_weapon_variant(&mut self, actor_guid: i32) -> bool {
        let Some(render_actor_guid) = self.render_actor_thing_guid(actor_guid) else {
            return false;
        };
        let weapon_template_name = self
            .script_runtime
            .as_ref()
            .and_then(|runtime| runtime.actor_equipped_weapon_template_name(actor_guid));
        let Some(weapon_template_name) = weapon_template_name else {
            let drawable_index = self.scene_plan.as_mut().and_then(|plan| {
                re_scene::deactivate_actor_weapon_drawable_in_render_scene_plan(
                    plan,
                    render_actor_guid,
                )
            });
            let Some(drawable_index) = drawable_index else {
                return false;
            };
            if let Some(scene_renderer) = self.scene_renderer.as_mut() {
                scene_renderer.set_model_drawable_hidden(drawable_index, true);
            }
            if !self
                .rebuild_scene_renderer_from_retained_plan_skipping_animations(&[drawable_index])
            {
                return false;
            }
            self.console.runtime.print(format!(
                "actor_weapon_model_cleared actor={} drawable={}",
                actor_guid, drawable_index
            ));
            self.restart_actor_motion_after_weapon_change(actor_guid, render_actor_guid);
            return true;
        };
        let Some(plan) = self.scene_plan.as_mut() else {
            return false;
        };
        let Ok(Some(drawable_index)) =
            re_scene::set_actor_weapon_drawable_in_render_scene_plan_with_cache(
                &self.provider,
                plan,
                &mut self.render_build_cache,
                render_actor_guid,
                &weapon_template_name,
            )
        else {
            return false;
        };
        if !self.rebuild_scene_renderer_from_retained_plan_skipping_animations(&[drawable_index]) {
            return false;
        }
        if let Some(scene_renderer) = self.scene_renderer.as_mut() {
            let hidden = self
                .script_runtime
                .as_ref()
                .and_then(|runtime| runtime.world_state.actor(actor_guid))
                .is_some_and(|actor| actor.weapon_enabled == Some(false));
            scene_renderer.set_model_drawable_hidden(drawable_index, hidden);
        }
        self.restart_actor_motion_after_weapon_change(actor_guid, render_actor_guid);
        self.console.runtime.print(format!(
            "actor_weapon_model_set actor={} template={} drawable={}",
            actor_guid, weapon_template_name, drawable_index
        ));
        true
    }

    /// Plays the actor's current motion again once the weapon it holds has changed: the
    /// motion set follows the weapon, and the renderer was rebuilt under the actor.
    fn restart_actor_motion_after_weapon_change(
        &mut self,
        actor_guid: i32,
        render_actor_guid: u32,
    ) {
        if self.render_thing_shows_action(render_actor_guid) {
            self.defer_motion_after_weapon_change(actor_guid, render_actor_guid);
            return;
        }
        // Only the motion: an action the runtime holds that the window does not show yet is
        // still on its way, and starts over this motion once it arrives.
        let motion = self
            .script_runtime
            .as_ref()
            .and_then(|runtime| runtime.world_state.thing(actor_guid))
            .and_then(|thing| thing.motion);
        let Some(motion) = motion else {
            return;
        };
        // The body keeps the pace it was playing at. The stored speed is not always in script
        // frames per second (the player's own walking stores a plain rate), so reading it back
        // that way could slow the clip to a near stop.
        let weapon_drawable_index = self
            .scene_plan
            .as_ref()
            .and_then(|plan| re_scene::actor_weapon_drawable_index(plan, render_actor_guid));
        let playing_speed = self.scene_renderer.as_ref().and_then(|scene_renderer| {
            scene_renderer
                .model_animation_snapshots()
                .into_iter()
                .find(|snapshot| {
                    snapshot.thing_guid == render_actor_guid
                        && Some(snapshot.drawable_index) != weapon_drawable_index
                })
                .map(|snapshot| snapshot.animation_speed)
        });
        let speed = playing_speed
            .unwrap_or_else(|| script_motion_render_speed(f32::from_bits(motion.speed_bits)));
        let motion_class = self.actor_locomotion_motion_class(actor_guid);
        let resolution = self.resolve_render_thing_locomotion_mode(
            render_actor_guid,
            motion.motion_set_mode,
            motion_class,
        );
        let started = self.apply_render_thing_motion_mode(render_actor_guid, &resolution, speed);
        self.console.runtime.print(format!(
            "actor_weapon_motion_restart actor={} mode={} clip={} speed={:.3} started={}",
            actor_guid, motion.motion_set_mode, resolution.animation_name, speed, started
        ));
    }

    pub(crate) fn sync_runtime_actor_weapon_visibility(&mut self, actor_guid: i32) -> bool {
        let Some(render_actor_guid) = self.render_actor_thing_guid(actor_guid) else {
            return false;
        };
        let hidden = self
            .script_runtime
            .as_ref()
            .and_then(|runtime| runtime.world_state.actor(actor_guid))
            .is_some_and(|actor| actor.weapon_enabled == Some(false));
        let Some(drawable_index) = self
            .scene_plan
            .as_ref()
            .and_then(|plan| re_scene::actor_weapon_drawable_index(plan, render_actor_guid))
        else {
            return false;
        };
        self.scene_renderer
            .as_mut()
            .is_some_and(|renderer| renderer.set_model_drawable_hidden(drawable_index, hidden))
    }

    pub(crate) fn sync_runtime_actor_shield_variant(&mut self, actor_guid: i32) -> bool {
        let Some(render_actor_guid) = self.render_actor_thing_guid(actor_guid) else {
            return false;
        };
        let armor_template_name = self
            .script_runtime
            .as_ref()
            .and_then(|runtime| runtime.actor_equipped_secondary_armor_template_name(actor_guid));
        let Some(armor_template_name) = armor_template_name else {
            let drawable_index = self.scene_plan.as_mut().and_then(|plan| {
                re_scene::deactivate_actor_secondary_armor_drawable_in_render_scene_plan(
                    plan,
                    render_actor_guid,
                )
            });
            let Some(drawable_index) = drawable_index else {
                return false;
            };
            if let Some(scene_renderer) = self.scene_renderer.as_mut() {
                scene_renderer.set_model_drawable_hidden(drawable_index, true);
            }
            if !self
                .rebuild_scene_renderer_from_retained_plan_skipping_animations(&[drawable_index])
            {
                return false;
            }
            self.console.runtime.print(format!(
                "actor_weapon_model_cleared actor={} drawable={}",
                actor_guid, drawable_index
            ));
            self.restart_actor_motion_after_weapon_change(actor_guid, render_actor_guid);
            return true;
        };
        let Some(plan) = self.scene_plan.as_mut() else {
            return false;
        };
        let Ok(Some(drawable_index)) =
            re_scene::set_actor_secondary_armor_drawable_in_render_scene_plan_with_cache(
                &self.provider,
                plan,
                &mut self.render_build_cache,
                render_actor_guid,
                &armor_template_name,
            )
        else {
            return false;
        };
        if !self.rebuild_scene_renderer_from_retained_plan_skipping_animations(&[drawable_index]) {
            return false;
        }
        let hidden = self
            .script_runtime
            .as_ref()
            .is_some_and(|runtime| runtime.actor_secondary_armor_render_hidden(actor_guid));
        if let Some(scene_renderer) = self.scene_renderer.as_mut() {
            scene_renderer.set_model_drawable_hidden(drawable_index, hidden);
        }
        self.replay_render_thing_channels(actor_guid, render_actor_guid);
        self.console.runtime.print(format!(
            "actor_shield_model_set actor={} template={} drawable={}",
            actor_guid, armor_template_name, drawable_index
        ));
        true
    }

    pub(crate) fn sync_runtime_actor_shield_visibility(&mut self, actor_guid: i32) -> bool {
        let Some(render_actor_guid) = self.render_actor_thing_guid(actor_guid) else {
            return false;
        };
        let hidden = self
            .script_runtime
            .as_ref()
            .is_some_and(|runtime| runtime.actor_secondary_armor_render_hidden(actor_guid));
        let Some(drawable_index) = self.scene_plan.as_ref().and_then(|plan| {
            re_scene::actor_secondary_armor_drawable_index(plan, render_actor_guid)
        }) else {
            return false;
        };
        self.scene_renderer
            .as_mut()
            .is_some_and(|renderer| renderer.set_model_drawable_hidden(drawable_index, hidden))
    }

    pub(crate) fn actor_guid_for_render_thing_guid(&self, render_thing_guid: u32) -> Option<i32> {
        let current_player_guid = self
            .script_runtime
            .as_ref()
            .map(GameRuntime::current_player_guid)
            .unwrap_or(0);
        if current_player_guid != 0
            && self
                .player
                .as_ref()
                .and_then(|player| player.visual.as_ref())
                .is_some_and(|visual| visual.thing_guid == render_thing_guid)
        {
            return Some(current_player_guid);
        }
        i32::try_from(render_thing_guid).ok()
    }

    pub(crate) fn render_thing_guid_for_actor_guid(&self, actor_guid: i32) -> Option<u32> {
        let current_player_guid = self
            .script_runtime
            .as_ref()
            .map(GameRuntime::current_player_guid)
            .unwrap_or(0);
        if actor_guid == current_player_guid
            && let Some(render_thing_guid) = self
                .player
                .as_ref()
                .and_then(|player| player.visual.as_ref())
                .map(|visual| visual.thing_guid)
        {
            return Some(render_thing_guid);
        }
        u32::try_from(actor_guid).ok()
    }

    /// Moves the player's model as they move: standing, walking, limping or running.
    pub(crate) fn update_player_visual_locomotion(
        &mut self,
        moved: bool,
        run: bool,
        animation_speed: f32,
    ) -> bool {
        let player_guid = self
            .script_runtime
            .as_ref()
            .map(GameRuntime::current_player_guid)
            .unwrap_or(0);
        if player_guid != 0 && self.combat.pending_attacks.contains_key(&player_guid) {
            return false;
        }
        // A player slowed enough to limp walks with the limp.
        let limping = self.script_runtime.as_ref().is_some_and(|runtime| {
            runtime.actor_move_speed_multiplier(player_guid) <= PLAYER_LIMP_MOVE_SPEED
        });
        let motion_mode = if !moved {
            MOTION_STAND
        } else if run {
            MOTION_RUN
        } else if limping {
            MOTION_LIMP
        } else {
            MOTION_WALK
        };
        // Standing still, the player lets the attack clip play to its end; stepping off
        // cuts it short.
        let now = re_core::clock::now();
        if self
            .combat
            .attack_follow_through_actors(now)
            .any(|actor_guid| actor_guid == player_guid)
        {
            if motion_mode == MOTION_STAND {
                return false;
            }
            self.combat
                .pending_motion_restores
                .retain(|restore| restore.actor_guid != player_guid);
        }
        if self.advance_player_idle(player_guid, motion_mode == MOTION_STAND, now) {
            return true;
        }
        self.set_player_visual_motion_mode(motion_mode, animation_speed)
    }

    /// Now and then a player standing about plays an idle: every few seconds there is a fair
    /// chance of one, and after one plays the next is a good while off. Walking off cuts it
    /// short. Returns whether an idle shows, so the stand waits until it has run through.
    fn advance_player_idle(&mut self, player_guid: i32, standing: bool, now: Instant) -> bool {
        const RETRY: Duration = Duration::from_secs(4);
        const AFTER_IDLE: Duration = Duration::from_secs(30);
        const CHANCE: f32 = 0.2;

        if !standing {
            self.combat.player_idle.ends_at = None;
        }
        if self
            .combat
            .player_idle
            .ends_at
            .is_some_and(|ends_at| now < ends_at)
        {
            return true;
        }
        self.combat.player_idle.ends_at = None;
        if self
            .combat
            .player_idle
            .next_check_at
            .is_some_and(|next_check_at| now < next_check_at)
        {
            return false;
        }
        if !standing || !self.player_free_to_idle(player_guid, now) {
            self.combat.player_idle.next_check_at = Some(now + RETRY);
            return false;
        }
        let roll = self
            .script_runtime
            .as_mut()
            .map_or(1.0, |runtime| runtime.next_game_random_unit());
        if roll >= CHANCE {
            self.combat.player_idle.next_check_at = Some(now + RETRY);
            return false;
        }
        self.combat.player_idle.next_check_at = Some(now + AFTER_IDLE);
        self.play_player_idle(player_guid, now)
    }

    /// Whether nothing keeps the standing player from an idle: no attack or its recovery, no
    /// action a script plays on them, and nothing holding them.
    fn player_free_to_idle(&self, player_guid: i32, now: Instant) -> bool {
        if !self.player.as_ref().is_some_and(|player| player.enabled) {
            return false;
        }
        let Some(visual) = self.player.as_ref().and_then(|player| player.visual) else {
            return false;
        };
        if self.render_thing_shows_action(visual.thing_guid)
            || self.combat.pending_attacks.contains_key(&player_guid)
            || self
                .combat
                .attack_follow_through_actors(now)
                .any(|actor_guid| actor_guid == player_guid)
            || self
                .combat
                .action_recovery_until
                .get(&player_guid)
                .is_some_and(|until| now < *until)
        {
            return false;
        }
        self.script_runtime
            .as_ref()
            .and_then(|runtime| runtime.world_state.actor(player_guid))
            .is_none_or(|actor| {
                actor.flags & THING_AF_DEAD == 0
                    && actor.flags2
                        & (COMBAT_ACTOR_ACTION_LOCKED_FLAG2 | AI_ACTOR_DISPATCH_BLOCKED_FLAG2)
                        == 0
            })
    }

    /// Plays the idle for the weapon the player carries, or the plain one when their set has
    /// none for it.
    fn play_player_idle(&mut self, player_guid: i32, now: Instant) -> bool {
        let Some(render_guid) = self
            .player
            .as_ref()
            .and_then(|player| player.visual)
            .map(|visual| visual.thing_guid)
        else {
            return false;
        };
        let motion_class = self.actor_locomotion_motion_class(player_guid);
        let resolution = [MOTION_IDLE + motion_class, MOTION_IDLE]
            .into_iter()
            .map(|mode| self.resolve_render_thing_motion_mode(render_guid, mode))
            .find(|resolution| resolution.animation_name != "none");
        let Some(resolution) = resolution else {
            return false;
        };
        let Some(duration_ms) = self.play_render_thing_motion_mode(render_guid, &resolution, 1.0)
        else {
            return false;
        };
        self.console.runtime.print(format!(
            "actor_idle actor={} motion_mode={} motion_anim={} duration_ms={:.0}",
            player_guid, resolution.motion_set_mode, resolution.animation_name, duration_ms
        ));
        let seconds = (duration_ms / 1000.0).clamp(0.0, 60.0);
        self.combat.player_idle.ends_at = Some(now + Duration::from_secs_f32(seconds));
        // The stand starts again once the idle has run through.
        if let Some(visual) = self
            .player
            .as_mut()
            .and_then(|player| player.visual.as_mut())
        {
            visual.motion_mode = resolution.motion_set_mode;
        }
        true
    }

    pub(crate) fn apply_actor_motion_updates(&mut self, updates: &[ActorMotionUpdate]) -> usize {
        let mut applied = 0usize;
        for update in updates {
            self.sync_moving_foley(update.actor_guid, update.motion_mode);
            if self.combat.defer_motion_after_attack(
                update.actor_guid,
                update.motion_mode,
                update.speed,
                re_core::clock::now(),
            ) {
                continue;
            }
            if let Some(render_guid) = self.render_motion_thing_guid_for_actor(update.actor_guid)
                && self.render_thing_shows_action(render_guid)
            {
                self.defer_render_thing_motion(render_guid, update.motion_mode, update.speed);
                continue;
            }
            let resolution = self.resolve_actor_motion_mode(update.actor_guid, update.motion_mode);
            if self.apply_actor_motion_animation(update.actor_guid, &resolution, update.speed) {
                applied += 1;
            }
        }
        applied
    }

    pub(crate) fn sync_player_transform_from_script_render_updates(
        &mut self,
        updates: &[ScriptRenderUpdate],
    ) -> (bool, bool) {
        let player_guid = self
            .script_runtime
            .as_ref()
            .map(GameRuntime::current_player_guid)
            .unwrap_or(0);
        if player_guid == 0 {
            return (false, false);
        }
        let Some(player_handle) = u32::try_from(player_guid).ok() else {
            return (false, false);
        };
        let Some(player) = &mut self.player else {
            return (false, false);
        };
        if !player.enabled {
            return (false, false);
        }
        let mut position_changed = false;
        let mut rotation_changed = false;
        for update in updates {
            match *update {
                ScriptRenderUpdate::Translate {
                    thing_handle, to, ..
                }
                | ScriptRenderUpdate::MoveToFrame {
                    thing_handle, to, ..
                } if thing_handle == player_handle => {
                    player.controller.position = to;
                    position_changed = true;
                }
                ScriptRenderUpdate::DynamicModelSetPosition { thing_guid, to }
                    if thing_guid == player_guid =>
                {
                    player.controller.position = to;
                    position_changed = true;
                }
                ScriptRenderUpdate::RotatePivot {
                    thing_handle,
                    rotation_degrees,
                    ..
                } if thing_handle == player_handle => {
                    player.controller.yaw_radians += rotation_degrees[2].to_radians();
                    rotation_changed = true;
                }
                ScriptRenderUpdate::DynamicModelSetOrientation { thing_guid, to }
                    if thing_guid == player_guid =>
                {
                    player.controller.yaw_radians =
                        visual_yaw_degrees_to_player_controller_yaw(to[2]);
                    rotation_changed = true;
                }
                ScriptRenderUpdate::Translate { .. }
                | ScriptRenderUpdate::MoveToFrame { .. }
                | ScriptRenderUpdate::RotatePivot { .. }
                | ScriptRenderUpdate::SetHidden { .. }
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
                | ScriptRenderUpdate::ModelActionStopped { .. }
                | ScriptRenderUpdate::ModelMotionStopped { .. }
                | ScriptRenderUpdate::ActorCast { .. }
                | ScriptRenderUpdate::CameraScreenEffect { .. }
                | ScriptRenderUpdate::ModelAlpha { .. }
                | ScriptRenderUpdate::ModelScale { .. }
                | ScriptRenderUpdate::ModelShellSet { .. }
                | ScriptRenderUpdate::ModelShellClear { .. } => {}
            }
        }
        (position_changed, rotation_changed)
    }

    pub(crate) fn player_position_for_interaction(&self) -> Option<[f32; 3]> {
        self.player
            .as_ref()
            .map(|player| player.controller.position)
            .or_else(|| {
                self.camera
                    .as_ref()
                    .map(re_scene::SceneDebugCamera::eye_position)
            })
    }
}
