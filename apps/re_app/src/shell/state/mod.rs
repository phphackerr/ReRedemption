use crate::*;

mod combat_state;
mod navigation;
mod panes;
mod player;
mod preload;
mod shell;
mod skins;
mod visuals;

pub(crate) use combat_state::*;
pub(crate) use navigation::*;
pub(crate) use panes::*;
pub(crate) use player::*;
pub(crate) use preload::*;
pub(crate) use shell::*;
pub(crate) use skins::*;
pub(crate) use visuals::*;

impl Drop for WindowStaticScenePreloadWorker {
    fn drop(&mut self) {
        let _ = self
            .command_tx
            .send(WindowStaticScenePreloadWorkerCommand::Stop);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

impl WindowPlayerState {
    pub(crate) fn is_alive(&self) -> bool {
        self.health.is_finite() && self.health > 0.0
    }

    pub(crate) fn can_accept_control(&self) -> bool {
        self.enabled && self.is_alive()
    }
}

impl WindowCombatState {
    pub(crate) fn has_pending_work(&self) -> bool {
        !self.pending_attacks.is_empty()
            || !self.active_projectiles.is_empty()
            || !self.active_explosions.is_empty()
            || !self.active_nex_things.is_empty()
            || !self.pending_motion_restores.is_empty()
    }

    /// The actors whose attack clips still play on past their last blow.
    pub(crate) fn attack_follow_through_actors(
        &self,
        now: Instant,
    ) -> impl Iterator<Item = i32> + '_ {
        self.pending_motion_restores
            .iter()
            .filter(move |restore| restore.attack_follow_through && now < restore.restore_at)
            .map(|restore| restore.actor_guid)
    }

    /// The actors still flinching from a wound.
    pub(crate) fn flinching_actors(&self, now: Instant) -> impl Iterator<Item = i32> + '_ {
        self.flinch_ends_at
            .iter()
            .filter(move |&(_, &ends_at)| now < ends_at)
            .map(|(&actor_guid, _)| actor_guid)
    }

    /// Notes a motion played on an actor whose attack clip still plays, to start once the
    /// clip ends. Returns whether it waits.
    pub(crate) fn defer_motion_after_attack(
        &mut self,
        actor_guid: i32,
        motion_mode: i32,
        speed: f32,
        now: Instant,
    ) -> bool {
        let Some(restore) = self.pending_motion_restores.iter_mut().find(|restore| {
            restore.actor_guid == actor_guid
                && restore.attack_follow_through
                && now < restore.restore_at
        }) else {
            return false;
        };
        restore.pending_motion = Some((motion_mode, speed));
        true
    }

    /// Whoever swings recovers from it as long as the weapon says, counted from the start of
    /// the swing.
    pub(crate) fn begin_recovery(&mut self, actor_guid: i32, recovery: Duration, now: Instant) {
        self.action_recovery_until
            .insert(actor_guid, now + recovery);
    }

    pub(crate) fn stop_automatic_fire(&mut self, actor_guid: i32) {
        self.automatic_fire
            .take_if(|fire| fire.source.player_guid == actor_guid);
    }

    pub(crate) fn clear_pending_attack(&mut self, actor_guid: i32) -> bool {
        self.stop_automatic_fire(actor_guid);
        if self.pending_attacks.remove(&actor_guid).is_some() {
            self.last_actor_attacks.remove(&actor_guid);
            self.action_recovery_until.remove(&actor_guid);
            true
        } else {
            false
        }
    }

    pub(crate) fn clear_pending_attack_if_target_differs(
        &mut self,
        actor_guid: i32,
        target_guid: i32,
    ) -> bool {
        if actor_guid == 0 || target_guid == 0 {
            return false;
        }
        let should_clear = self
            .pending_attacks
            .get(&actor_guid)
            .is_some_and(|attack| attack.source.target_guid() != target_guid);
        if should_clear {
            self.clear_pending_attack(actor_guid);
        }
        should_clear
    }
}

impl WindowMotionModeResolution {
    pub(crate) fn new(motion_set_mode: i32) -> Self {
        Self {
            motion_set_mode,
            mode_name: re_scene::codex_motion_mode_name(motion_set_mode)
                .map(|mode| mode.into_owned())
                .unwrap_or_else(|| "unknown".to_owned()),
            motion_set_name: "none".to_owned(),
            entry_mode: "none".to_owned(),
            animation_name: "none".to_owned(),
            flags: 0,
        }
    }
}

impl WindowPendingCombatSource {
    pub(crate) fn attacker_guid(&self) -> i32 {
        match self {
            Self::Player(source) => source.player_guid,
            Self::Npc(source) => source.actor_guid,
        }
    }

    pub(crate) fn target_guid(&self) -> i32 {
        match self {
            Self::Player(source) => source.target.actor_guid,
            Self::Npc(source) => source.target_guid,
        }
    }

    pub(crate) fn involves_actor(&self, actor_guid: i32) -> bool {
        actor_guid != 0 && (self.attacker_guid() == actor_guid || self.target_guid() == actor_guid)
    }
}

impl From<&PlayerCombatSource> for WindowPlayerProjectileSource {
    fn from(source: &PlayerCombatSource) -> Self {
        Self {
            player_guid: source.player_guid,
            damage: source.projectile_damage.unwrap_or(source.damage),
            damage_type: source.projectile_damage_type.unwrap_or(source.damage_type),
            projectile_template_name: source.projectile_template_name.clone(),
            muzzle_flash_template_name: source.muzzle_flash_template_name.clone(),
            projectile_speed: source.projectile_speed,
            projectile_velocity: source.projectile_velocity,
            projectile_flags: source.projectile_flags,
            projectile_explosion_template: source.projectile_explosion_template.clone(),
            projectile_lifetime_ms: source.projectile_lifetime_ms,
            projectile_max_distance: source.projectile_max_distance,
            projectile_physics_flags: source.projectile_physics_flags,
            projectile_restitution: source.projectile_restitution,
            projectile_gravity: source.projectile_gravity,
            projectile_world_effect: source.projectile_world_effect.clone(),
            weapon_template_name: source.weapon_template_name.clone(),
            weapon_script_class_name: source.weapon_script_class_name.clone(),
            weapon_attack_mode: source.weapon_attack_mode,
        }
    }
}

impl From<&NpcCombatSource> for WindowNpcProjectileSource {
    fn from(source: &NpcCombatSource) -> Self {
        Self {
            actor_guid: source.actor_guid,
            damage: source.projectile_damage.unwrap_or(source.damage),
            damage_type: source.projectile_damage_type.unwrap_or(source.damage_type),
            projectile_template_name: source.projectile_template_name.clone(),
            muzzle_flash_template_name: source.muzzle_flash_template_name.clone(),
            projectile_speed: source.projectile_speed,
            projectile_velocity: source.projectile_velocity,
            projectile_flags: source.projectile_flags,
            projectile_explosion_template: source.projectile_explosion_template.clone(),
            projectile_lifetime_ms: source.projectile_lifetime_ms,
            projectile_max_distance: source.projectile_max_distance,
            projectile_physics_flags: source.projectile_physics_flags,
            projectile_restitution: source.projectile_restitution,
            projectile_gravity: source.projectile_gravity,
            projectile_world_effect: source.projectile_world_effect.clone(),
            weapon_template_name: source.weapon_template_name.clone(),
            weapon_script_class_name: source.weapon_script_class_name.clone(),
            weapon_attack_mode: source.attack_mode.min(1),
        }
    }
}

impl WindowProjectileSource {
    pub(crate) fn projectile_template_name(&self) -> Option<&str> {
        match self {
            Self::Player(source) => source.projectile_template_name.as_deref(),
            Self::Npc(source) => source.projectile_template_name.as_deref(),
            Self::Script(source) => source.projectile_template_name.as_deref(),
        }
    }

    pub(crate) fn muzzle_flash_template_name(&self) -> Option<&str> {
        match self {
            Self::Player(source) => source.muzzle_flash_template_name.as_deref(),
            Self::Npc(source) => source.muzzle_flash_template_name.as_deref(),
            Self::Script(_) => None,
        }
    }

    pub(crate) fn weapon_attack_mode(&self) -> Option<u32> {
        match self {
            Self::Player(source) => Some(source.weapon_attack_mode),
            Self::Npc(source) => Some(source.weapon_attack_mode),
            Self::Script(_) => None,
        }
    }

    pub(crate) fn attacker_guid(&self) -> i32 {
        match self {
            Self::Player(source) => source.player_guid,
            Self::Npc(source) => source.actor_guid,
            Self::Script(source) => source.owner_guid,
        }
    }

    pub(crate) fn projectile_flags(&self) -> u32 {
        match self {
            Self::Player(source) => source.projectile_flags,
            Self::Npc(source) => source.projectile_flags,
            Self::Script(source) => source.projectile_flags,
        }
    }

    pub(crate) fn projectile_damage_rating(&self) -> f32 {
        match self {
            Self::Player(source) => source.damage,
            Self::Npc(source) => source.damage,
            Self::Script(source) => source.damage,
        }
    }

    pub(crate) fn explodes_on_container_contact(&self) -> bool {
        let flags = self.projectile_flags();
        flags & PROJECTILE_FLAG_INSTANT_FIRE == 0 && flags & PROJECTILE_FLAG_EXPLODE_ON_THING != 0
    }

    pub(crate) fn explodes_on_actor_contact(&self) -> bool {
        self.projectile_flags() & PROJECTILE_FLAG_EXPLODE_ON_THING != 0
    }

    pub(crate) fn sync_runtime_projectile_fields(
        &mut self,
        flags: i32,
        damage: i32,
        damage_type: i32,
    ) {
        let flags = flags as u32;
        let damage = damage as f32;
        match self {
            Self::Player(source) => {
                source.projectile_flags = flags;
                source.damage = damage;
                source.damage_type = damage_type;
            }
            Self::Npc(source) => {
                source.projectile_flags = flags;
                source.damage = damage;
                source.damage_type = damage_type;
            }
            Self::Script(source) => {
                source.projectile_flags = flags;
                source.damage = damage;
                source.damage_type = damage_type;
            }
        }
    }

    pub(crate) fn sync_runtime_projectile_owner(&mut self, owner_guid: i32) {
        if self.attacker_guid() == owner_guid {
            if let Self::Script(source) = self {
                source.owner_guid = owner_guid;
            }
            return;
        }
        let replacement = match self {
            Self::Player(source) => WindowScriptProjectileSource {
                owner_guid,
                damage: source.damage,
                damage_type: source.damage_type,
                projectile_template_name: source.projectile_template_name.clone(),
                projectile_speed: source.projectile_speed,
                projectile_velocity: source.projectile_velocity,
                projectile_flags: source.projectile_flags,
                projectile_explosion_template: source.projectile_explosion_template.clone(),
                projectile_lifetime_ms: source.projectile_lifetime_ms,
                projectile_max_distance: source.projectile_max_distance,
                projectile_physics_flags: source.projectile_physics_flags,
                projectile_restitution: source.projectile_restitution,
                projectile_gravity: source.projectile_gravity,
                projectile_world_effect: source.projectile_world_effect.clone(),
            },
            Self::Npc(source) => WindowScriptProjectileSource {
                owner_guid,
                damage: source.damage,
                damage_type: source.damage_type,
                projectile_template_name: source.projectile_template_name.clone(),
                projectile_speed: source.projectile_speed,
                projectile_velocity: source.projectile_velocity,
                projectile_flags: source.projectile_flags,
                projectile_explosion_template: source.projectile_explosion_template.clone(),
                projectile_lifetime_ms: source.projectile_lifetime_ms,
                projectile_max_distance: source.projectile_max_distance,
                projectile_physics_flags: source.projectile_physics_flags,
                projectile_restitution: source.projectile_restitution,
                projectile_gravity: source.projectile_gravity,
                projectile_world_effect: source.projectile_world_effect.clone(),
            },
            Self::Script(source) => {
                source.owner_guid = owner_guid;
                return;
            }
        };
        *self = Self::Script(replacement);
    }

    pub(crate) fn projectile_explosion_template(&self) -> Option<&str> {
        match self {
            Self::Player(source) => source.projectile_explosion_template.as_deref(),
            Self::Npc(source) => source.projectile_explosion_template.as_deref(),
            Self::Script(source) => source.projectile_explosion_template.as_deref(),
        }
    }

    pub(crate) fn projectile_lifetime_ms(&self) -> Option<i32> {
        match self {
            Self::Player(source) => source.projectile_lifetime_ms,
            Self::Npc(source) => source.projectile_lifetime_ms,
            Self::Script(source) => source.projectile_lifetime_ms,
        }
    }

    pub(crate) fn projectile_restitution(&self) -> f32 {
        match self {
            Self::Player(source) => source.projectile_restitution,
            Self::Npc(source) => source.projectile_restitution,
            Self::Script(source) => source.projectile_restitution,
        }
    }

    pub(crate) fn projectile_physics_flags(&self) -> u32 {
        match self {
            Self::Player(source) => source.projectile_physics_flags,
            Self::Npc(source) => source.projectile_physics_flags,
            Self::Script(source) => source.projectile_physics_flags,
        }
    }

    pub(crate) fn projectile_gravity(&self) -> f32 {
        match self {
            Self::Player(source) => source.projectile_gravity,
            Self::Npc(source) => source.projectile_gravity,
            Self::Script(source) => source.projectile_gravity,
        }
    }

    pub(crate) fn projectile_world_effect(&self) -> Option<&str> {
        match self {
            Self::Player(source) => source.projectile_world_effect.as_deref(),
            Self::Npc(source) => source.projectile_world_effect.as_deref(),
            Self::Script(source) => source.projectile_world_effect.as_deref(),
        }
    }
}

impl WindowControlState {
    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }

    /// Points the current walk at `spot`. While the player is stepping aside around a thing,
    /// the walk carries on to the spot beside the way and heads for `spot` from there.
    pub(crate) fn aim_walk_at(&mut self, spot: [f32; 3]) {
        match &mut self.move_detour {
            Some(detour) if self.move_target == Some(detour.aside) => detour.goal = spot,
            _ => self.move_target = Some(spot),
        }
    }

    /// The thing the player is walking up to, if any.
    pub(crate) fn approached_thing_guid(&self) -> Option<i32> {
        self.pending_interactable
            .and_then(|pending| i32::try_from(pending.thing_handle).ok())
            .or(self.pending_teleporter)
            .or(self.pending_pickup_item)
            .or(self.pending_unstake.map(|pending| pending.target_guid))
            .or(self.pending_attack_target)
            .or(self.pending_feed_target)
            .or(self
                .pending_discipline_approach
                .map(|pending| pending.target_guid))
    }

    pub(crate) fn has_pending_action(&self) -> bool {
        self.move_target.is_some()
            || self.pending_interactable.is_some()
            || self.pending_teleporter.is_some()
            || self.pending_pickup_item.is_some()
            || self.pending_drop_item.is_some()
            || self.pending_unstake.is_some()
            || self.pending_attack_target.is_some()
            || self.pending_discipline_approach.is_some()
            || self.pending_feed_target.is_some()
    }

    pub(crate) fn clear_for_actor_death(&mut self, actor_guid: i32, current_player_guid: i32) {
        if actor_guid == 0 {
            return;
        }
        if actor_guid == current_player_guid {
            self.reset();
            return;
        }
        if self.pending_attack_target == Some(actor_guid) {
            self.move_target = None;
            self.pending_attack_target = None;
        }
        if self
            .pending_unstake
            .is_some_and(|pending| pending.target_guid == actor_guid)
        {
            self.move_target = None;
            self.pending_unstake = None;
        }
    }
}

impl WindowPerfDiagnostics {
    pub(crate) fn reset_window(&mut self) {
        self.accumulated = WindowPerfAccumulator::default();
        self.last_report = Some(Instant::now());
    }

    pub(crate) fn record(&mut self, frame: WindowFrameDiagnostics) -> Option<String> {
        self.last = frame;
        self.accumulated.record(frame);
        if !self.enabled {
            return None;
        }
        let now = Instant::now();
        let should_report = self
            .last_report
            .is_none_or(|last| now.duration_since(last) >= Duration::from_secs(1));
        if !should_report {
            return None;
        }
        self.last_report = Some(now);
        let line = self.summary_line();
        self.accumulated = WindowPerfAccumulator::default();
        Some(line)
    }

    pub(crate) fn summary_line(&self) -> String {
        let summary = self.accumulated.summary();
        format!(
            "perf fps={:.1} frame_ms={:.2}/{:.2} render_ms={:.2}/{:.2} particle_ms={:.2}/{:.2} encode_ms={:.2}/{:.2} present_ms={:.2}/{:.2} last=[{}]",
            summary.fps,
            summary.frame_ms_avg,
            summary.frame_ms_max,
            summary.render_ms_avg,
            summary.render_ms_max,
            summary.particle_update_ms_avg,
            summary.particle_update_ms_max,
            summary.surface_encode_ms_avg,
            summary.surface_encode_ms_max,
            summary.surface_submit_present_ms_avg,
            summary.surface_submit_present_ms_max,
            format_frame_diagnostics(self.last)
        )
    }
}

impl WindowPerfAccumulator {
    pub(crate) fn record(&mut self, frame: WindowFrameDiagnostics) {
        self.frames += 1;
        self.frame_ms_sum += frame.frame_ms;
        self.render_ms_sum += frame.render_ms;
        self.particle_update_ms_sum += frame.particle_update_ms;
        self.surface_encode_ms_sum += frame.surface_encode_ms;
        self.surface_submit_present_ms_sum += frame.surface_submit_present_ms;
        self.frame_ms_max = self.frame_ms_max.max(frame.frame_ms);
        self.render_ms_max = self.render_ms_max.max(frame.render_ms);
        self.particle_update_ms_max = self.particle_update_ms_max.max(frame.particle_update_ms);
        self.surface_encode_ms_max = self.surface_encode_ms_max.max(frame.surface_encode_ms);
        self.surface_submit_present_ms_max = self
            .surface_submit_present_ms_max
            .max(frame.surface_submit_present_ms);
    }

    pub(crate) fn summary(&self) -> WindowPerfSummary {
        let frames = self.frames.max(1) as f32;
        let frame_ms_avg = self.frame_ms_sum / frames;
        WindowPerfSummary {
            fps: if frame_ms_avg > 0.0 {
                1000.0 / frame_ms_avg
            } else {
                0.0
            },
            frame_ms_avg,
            frame_ms_max: self.frame_ms_max,
            render_ms_avg: self.render_ms_sum / frames,
            render_ms_max: self.render_ms_max,
            particle_update_ms_avg: self.particle_update_ms_sum / frames,
            particle_update_ms_max: self.particle_update_ms_max,
            surface_encode_ms_avg: self.surface_encode_ms_sum / frames,
            surface_encode_ms_max: self.surface_encode_ms_max,
            surface_submit_present_ms_avg: self.surface_submit_present_ms_sum / frames,
            surface_submit_present_ms_max: self.surface_submit_present_ms_max,
        }
    }
}

impl WindowSceneParticleRuntime {
    pub(crate) fn warmed(
        scene_particle_plan: &re_scene::SceneParticlePlan,
        configs: &[re_scene::ParticleEmitterRuntimeConfig],
        warmup_ms: f32,
    ) -> Self {
        Self::warmed_with_randoms(scene_particle_plan, configs, warmup_ms, None, None)
    }

    pub(crate) fn warmed_with_randoms(
        scene_particle_plan: &re_scene::SceneParticlePlan,
        configs: &[re_scene::ParticleEmitterRuntimeConfig],
        warmup_ms: f32,
        game_random: Option<re_core::rng::SharedRandom>,
        game_fast_random: Option<re_core::rng::SharedFastRandom>,
    ) -> Self {
        let mut emitters = Vec::with_capacity(scene_particle_plan.instances.len());
        for instance in &scene_particle_plan.instances {
            let Some(config) = configs.get(instance.emitter_index).cloned() else {
                continue;
            };
            let mut state =
                Self::new_emitter_state(config, game_random.as_ref(), game_fast_random.as_ref());
            state.set_beam_endpoint(instance.second_frame_position);
            state.tick_with_transform(
                warmup_ms.max(state.initial_warmup_ms()),
                instance.position,
                instance.orientation_degrees,
            );
            emitters.push(WindowSceneParticleEmitter {
                thing_guid: i32::try_from(instance.thing_guid).ok(),
                position: instance.position,
                orientation_degrees: instance.orientation_degrees,
                second_frame_position: instance.second_frame_position,
                enabled: true,
                runtime_attachment: None,
                attachment: None,
                state,
            });
        }
        Self {
            emitters,
            carried_lights: Vec::new(),
            lens_flare_sources: Vec::new(),
            twinkle_sources: Vec::new(),
            walk_target_pulse: None,
            twinkle_last_time: None,
            last_time_ms: None,
            game_random,
            game_fast_random,
        }
    }

    pub(crate) fn new_emitter_state(
        config: re_scene::ParticleEmitterRuntimeConfig,
        game_random: Option<&re_core::rng::SharedRandom>,
        game_fast_random: Option<&re_core::rng::SharedFastRandom>,
    ) -> re_scene::ParticleEmitterState {
        match (game_random, game_fast_random) {
            (Some(random), Some(fast_random)) => {
                re_scene::ParticleEmitterState::new_with_random_streams(
                    config,
                    random.clone(),
                    fast_random.clone(),
                )
            }
            (Some(random), None) => {
                re_scene::ParticleEmitterState::new_with_random(config, random.clone())
            }
            _ => re_scene::ParticleEmitterState::new(config),
        }
    }

    pub(crate) fn append_weapon_fx_emitters(
        &mut self,
        render_plan: &re_scene::RenderScenePlan,
        configs: &[re_scene::ParticleEmitterRuntimeConfig],
        warmup_ms: f32,
    ) -> usize {
        let mut appended = 0usize;
        for fx in &render_plan.weapon_fx {
            if !fx.attach_enabled {
                continue;
            }
            let Some(emitter_name) = fx.emitter_name.as_deref() else {
                continue;
            };
            let Some(config) = configs
                .iter()
                .find(|config| config.name.eq_ignore_ascii_case(emitter_name))
                .cloned()
            else {
                continue;
            };
            let Some(attachment) = weapon_fx_particle_attachment(render_plan, fx) else {
                continue;
            };
            let origin = particle_attachment_position(&attachment, 0).unwrap_or_else(|| {
                attachment.frame_position.unwrap_or([
                    attachment.local_offset[0],
                    attachment.local_offset[1],
                    attachment.local_offset[2],
                ])
            });
            let mut state = Self::new_emitter_state(
                config,
                self.game_random.as_ref(),
                self.game_fast_random.as_ref(),
            );
            state.tick_with_transform(
                warmup_ms.max(state.initial_warmup_ms()),
                origin,
                attachment.frame_aux_vector.unwrap_or([0.0; 3]),
            );
            self.emitters.push(WindowSceneParticleEmitter {
                thing_guid: None,
                position: origin,
                orientation_degrees: attachment.frame_aux_vector.unwrap_or([0.0; 3]),
                second_frame_position: None,
                enabled: true,
                runtime_attachment: None,
                attachment: Some(attachment),
                state,
            });
            appended += 1;
        }
        appended
    }

    /// Hangs each carried torch's light where its flame burns, to swing with it. The flame itself
    /// is the torch script's: a flame thing it spawns and attaches to the bearer's hand.
    pub(crate) fn append_carried_torch_lights(
        &mut self,
        render_plan: &re_scene::RenderScenePlan,
    ) -> usize {
        let before = self.carried_lights.len();
        for drawable in render_plan
            .drawables
            .iter()
            .filter(|drawable| is_torch_weapon_drawable(drawable))
        {
            let Some(attachment) = torch_flame_particle_attachment(drawable) else {
                continue;
            };
            let Some(position) = particle_attachment_position(&attachment, 0) else {
                continue;
            };
            self.carried_lights.push(WindowCarriedLight {
                thing_index: drawable.thing_index,
                attachment,
                position,
            });
        }
        self.carried_lights.len() - before
    }

    pub(crate) fn empty() -> Self {
        Self::empty_with_randoms(None, None)
    }

    pub(crate) fn empty_with_random(game_random: Option<re_core::rng::SharedRandom>) -> Self {
        Self::empty_with_randoms(game_random, None)
    }

    pub(crate) fn empty_with_randoms(
        game_random: Option<re_core::rng::SharedRandom>,
        game_fast_random: Option<re_core::rng::SharedFastRandom>,
    ) -> Self {
        Self {
            emitters: Vec::new(),
            carried_lights: Vec::new(),
            lens_flare_sources: Vec::new(),
            twinkle_sources: Vec::new(),
            walk_target_pulse: None,
            twinkle_last_time: None,
            last_time_ms: None,
            game_random,
            game_fast_random,
        }
    }

    pub(crate) fn append_authored_lens_flare_sources(
        &mut self,
        render_plan: &re_scene::RenderScenePlan,
    ) -> usize {
        let mut seen = BTreeSet::new();
        let before = self.lens_flare_sources.len();
        for drawable in &render_plan.drawables {
            if !drawable
                .render_flags
                .is_some_and(|render_flags| render_flags & 0x20 != 0)
            {
                continue;
            }
            let Some(position) = drawable.frame_position else {
                continue;
            };
            let Ok(thing_guid) = i32::try_from(drawable.thing_guid) else {
                continue;
            };
            if thing_guid == 0 || !seen.insert(thing_guid) {
                continue;
            }
            self.lens_flare_sources
                .push(WindowLensFlareSource { position });
        }
        self.lens_flare_sources.len() - before
    }

    pub(crate) fn authored_lens_flare_billboards(
        &self,
        game_time_ms: u32,
        texture_index: usize,
    ) -> Vec<re_scene::ParticleBillboard> {
        let Some(pulse) = lens_flare_pulse(game_time_ms) else {
            return Vec::new();
        };
        self.lens_flare_sources
            .iter()
            .take(32)
            .enumerate()
            .map(|(index, source)| re_scene::ParticleBillboard {
                emitter_name: "__engine_lens_flare".to_owned(),
                particle_id: 0xf100_0000u32.wrapping_add(index as u32),
                material_index: None,
                material_blend: re_scene::ParticleMaterialBlend::Additive,
                texture_indices: vec![texture_index],
                center: source.position,
                size: pulse * 28.0,
                color_rgba: [pulse, pulse, pulse, pulse],
                age_fraction: 0.0,
                texture_frame: 0,
                atlas_frame_count: 1,
                world_corners: None,
                world_corner_colors: None,
                world_corner_uvs: None,
                streak_end: None,
                streak_offsets: None,
                streak_basis_origin: None,
                streak_twist_degrees: None,
            })
            .collect()
    }

    pub(crate) fn append_twinkle_sources(
        &mut self,
        render_plan: &re_scene::RenderScenePlan,
        particle_plan: &re_scene::ParticleFxRuntimePlan,
    ) -> usize {
        let before = self.twinkle_sources.len();
        for twinkle in &render_plan.twinkles {
            let Ok(thing_guid) = i32::try_from(twinkle.thing_guid) else {
                continue;
            };
            let Some((material_index, material)) = particle_plan
                .materials
                .iter()
                .enumerate()
                .find(|(_, material)| material.name.eq_ignore_ascii_case(&twinkle.material_name))
            else {
                continue;
            };
            if material.texture_indices.is_empty() || !twinkle.size.is_finite() {
                continue;
            }
            self.twinkle_sources.push(WindowTwinkleSource {
                thing_guid,
                position: twinkle.position,
                render_flags: twinkle.render_flags as i32,
                active: true,
                material_index,
                material_blend: material.blend,
                texture_indices: material.texture_indices.clone(),
                size: twinkle.size,
                color_argb: twinkle.color_argb,
                fade: 0.0,
            });
        }
        self.twinkle_sources.len() - before
    }

    pub(crate) fn twinkle_texture_indices(&self) -> BTreeSet<usize> {
        self.twinkle_sources
            .iter()
            .flat_map(|source| source.texture_indices.iter().copied())
            .collect()
    }

    pub(crate) fn twinkle_billboards(
        &mut self,
        now: Instant,
        camera_eye: Option<[f32; 3]>,
        collision: Option<&re_game::WorldCollisionMesh>,
        runtime_collision: Option<&GameRuntime>,
    ) -> Vec<re_scene::ParticleBillboard> {
        let delta_seconds = self.twinkle_last_time.replace(now).map_or(0.0, |last| {
            now.saturating_duration_since(last).as_secs_f32()
        });
        let mut billboards = Vec::new();
        for source in &mut self.twinkle_sources {
            if !source.active || source.render_flags & 1 == 0 {
                continue;
            }
            let visible = camera_eye.is_some_and(|eye| {
                let origin = glam::Vec3::from_array(eye);
                let target = glam::Vec3::from_array(source.position);
                if !origin.is_finite() || !target.is_finite() {
                    return false;
                }
                let delta = target - origin;
                let distance = delta.length();
                if !distance.is_finite() || distance <= 0.0 {
                    return true;
                }
                let Some(direction) = delta.try_normalize() else {
                    return true;
                };
                let world_clear = collision.is_none_or(|collision| {
                    collision
                        .raycast_solid(origin.to_array(), direction.to_array(), distance)
                        .is_none()
                });
                world_clear
                    && runtime_collision.is_none_or(|runtime| {
                        !runtime.twinkle_segment_has_dynamic_collision(
                            eye,
                            source.position,
                            source.thing_guid,
                        )
                    })
            });
            if visible {
                source.fade = (source.fade + delta_seconds * 500.0).min(255.0);
            } else {
                source.fade = (source.fade - delta_seconds * 500.0).max(0.0);
            }
            if billboards.len() >= 32 {
                continue;
            }
            let fade = source.fade * (1.0 / 255.0);
            let a = ((source.color_argb >> 24) & 0xff) as f32 * (1.0 / 255.0) * fade;
            let r = ((source.color_argb >> 16) & 0xff) as f32 * (1.0 / 255.0) * fade;
            let g = ((source.color_argb >> 8) & 0xff) as f32 * (1.0 / 255.0) * fade;
            let b = (source.color_argb & 0xff) as f32 * (1.0 / 255.0) * fade;
            billboards.push(re_scene::ParticleBillboard {
                emitter_name: "__engine_twinkle".to_owned(),
                particle_id: 0xf300_0000u32.wrapping_add(billboards.len() as u32),
                material_index: Some(source.material_index),
                material_blend: source.material_blend,
                texture_indices: source.texture_indices.clone(),
                center: source.position,
                size: source.size,
                color_rgba: [r, g, b, a],
                age_fraction: fade,
                texture_frame: 0,
                atlas_frame_count: source.texture_indices.len().clamp(1, u8::MAX as usize) as u8,
                world_corners: None,
                world_corner_colors: None,
                world_corner_uvs: None,
                streak_end: None,
                streak_offsets: None,
                streak_basis_origin: None,
                streak_twist_degrees: None,
            });
        }
        billboards
    }

    pub(crate) fn begin_walk_target_pulse(&mut self, hit: re_game::WorldRayHit, now: Instant) {
        self.walk_target_pulse = Some(WindowWalkTargetPulse {
            position: hit.position,
            normal: hit.normal,
            started_at: now,
        });
    }

    pub(crate) fn walk_target_billboards(
        &mut self,
        now: Instant,
        texture_index: usize,
    ) -> Vec<re_scene::ParticleBillboard> {
        let Some(pulse) = self.walk_target_pulse else {
            return Vec::new();
        };
        let elapsed_seconds = now
            .saturating_duration_since(pulse.started_at)
            .as_secs_f32();
        let Some((size, alpha)) = game_walk_target_pulse(elapsed_seconds) else {
            self.walk_target_pulse = None;
            return Vec::new();
        };
        let corners = walk_target_world_corners(pulse.position, pulse.normal, size);
        vec![re_scene::ParticleBillboard {
            emitter_name: "__engine_walk_target".to_owned(),
            particle_id: 0xf200_0000,
            material_index: None,
            material_blend: re_scene::ParticleMaterialBlend::Glow,
            texture_indices: vec![texture_index],
            center: pulse.position,
            size: 0.0,
            color_rgba: [alpha, alpha, alpha, 1.0],
            age_fraction: elapsed_seconds.clamp(0.0, 1.0),
            texture_frame: 0,
            atlas_frame_count: 1,
            world_corners: Some(corners),
            world_corner_colors: Some([[alpha, alpha, alpha, 1.0]; 4]),
            world_corner_uvs: None,
            streak_end: None,
            streak_offsets: None,
            streak_basis_origin: None,
            streak_twist_degrees: None,
        }]
    }

    pub(crate) fn append_runtime_emitter(
        &mut self,
        thing_guid: i32,
        config: re_scene::ParticleEmitterRuntimeConfig,
        position: [f32; 3],
        enabled: bool,
    ) -> bool {
        if self
            .emitters
            .iter()
            .any(|emitter| emitter.thing_guid == Some(thing_guid))
        {
            return false;
        }
        self.emitters.push(WindowSceneParticleEmitter {
            thing_guid: Some(thing_guid),
            position,
            orientation_degrees: [0.0; 3],
            second_frame_position: None,
            enabled,
            runtime_attachment: None,
            attachment: None,
            state: Self::new_emitter_state(
                config,
                self.game_random.as_ref(),
                self.game_fast_random.as_ref(),
            ),
        });
        true
    }

    pub(crate) fn set_runtime_emitter_enabled(&mut self, thing_guid: i32, enabled: bool) -> bool {
        let mut changed = false;
        for emitter in &mut self.emitters {
            if emitter.thing_guid == Some(thing_guid) {
                changed |= emitter.enabled != enabled;
                emitter.enabled = enabled;
            }
        }
        changed
    }

    pub(crate) fn set_runtime_emitter_attachment(
        &mut self,
        thing_guid: i32,
        parent_guid: i32,
        offset: [f32; 3],
    ) -> bool {
        let mut changed = false;
        for emitter in &mut self.emitters {
            if emitter.thing_guid == Some(thing_guid) {
                let attachment = WindowRuntimeParticleAttachment {
                    parent_guid,
                    offset,
                };
                changed |= emitter.runtime_attachment != Some(attachment);
                emitter.runtime_attachment = Some(attachment);
            }
        }
        changed
    }

    pub(crate) fn clear_runtime_emitter_attachment(
        &mut self,
        thing_guid: i32,
        parent_guid: i32,
    ) -> bool {
        let mut changed = false;
        for emitter in &mut self.emitters {
            if emitter.thing_guid == Some(thing_guid)
                && emitter
                    .runtime_attachment
                    .is_some_and(|attachment| attachment.parent_guid == parent_guid)
            {
                emitter.runtime_attachment = None;
                changed = true;
            }
        }
        changed
    }

    pub(crate) fn remove_runtime_emitter(&mut self, thing_guid: i32) -> bool {
        let before = self.emitters.len();
        self.emitters
            .retain(|emitter| emitter.thing_guid != Some(thing_guid));
        self.emitters.len() != before
    }

    pub(crate) fn runtime_thing_guids(&self) -> Vec<i32> {
        let mut guids = BTreeSet::new();
        for emitter in &self.emitters {
            if let Some(thing_guid) = emitter.thing_guid {
                guids.insert(thing_guid);
            }
            if let Some(attachment) = emitter.runtime_attachment {
                guids.insert(attachment.parent_guid);
            }
        }
        for source in &self.twinkle_sources {
            guids.insert(source.thing_guid);
        }
        guids.into_iter().collect()
    }

    pub(crate) fn sync_runtime_positions(
        &mut self,
        positions: &BTreeMap<i32, [f32; 3]>,
        second_frame_positions: &BTreeMap<i32, [f32; 3]>,
        render_states: &BTreeMap<i32, (i32, bool)>,
    ) {
        for emitter in &mut self.emitters {
            if let Some(attachment) = emitter.runtime_attachment {
                if let Some(parent) = positions.get(&attachment.parent_guid) {
                    emitter.position = [
                        parent[0] + attachment.offset[0],
                        parent[1] + attachment.offset[1],
                        parent[2] + attachment.offset[2],
                    ];
                }
            } else if let Some(thing_guid) = emitter.thing_guid
                && let Some(position) = positions.get(&thing_guid)
            {
                emitter.position = *position;
            }
            if let Some(thing_guid) = emitter.thing_guid {
                emitter.second_frame_position = second_frame_positions.get(&thing_guid).copied();
                emitter
                    .state
                    .set_beam_endpoint(emitter.second_frame_position);
            }
        }
        for source in &mut self.twinkle_sources {
            if let Some(position) = positions.get(&source.thing_guid) {
                source.position = *position;
            }
            if let Some(&(render_flags, active)) = render_states.get(&source.thing_guid) {
                source.render_flags = render_flags;
                source.active = active;
            }
        }
    }

    /// Where the scene is seen from, for the emitters that follow the view.
    pub(crate) fn set_view_position(&mut self, position: Option<[f32; 3]>) {
        for emitter in &mut self.emitters {
            emitter.state.set_view_position(position);
        }
    }

    pub(crate) fn advance_and_snapshot(
        &mut self,
        animation_time_ms: u64,
    ) -> Vec<re_scene::ParticleBillboard> {
        let delta_ms = self
            .last_time_ms
            .replace(animation_time_ms)
            .map_or(0.0, |last| animation_time_ms.saturating_sub(last) as f32);
        if delta_ms > 0.0 {
            for emitter in &mut self.emitters {
                if let Some(attachment) = &emitter.attachment
                    && let Some(position) =
                        particle_attachment_position(attachment, animation_time_ms)
                {
                    emitter.position = position;
                }
                emitter.state.tick_with_transform_and_emission(
                    delta_ms,
                    emitter.position,
                    emitter.orientation_degrees,
                    emitter.enabled,
                );
            }
        }
        self.emitters
            .iter()
            .flat_map(|emitter| emitter.state.billboard_snapshot())
            .collect()
    }

    /// Carries the torch lights to where their flames are at `animation_time_ms`; returns each
    /// light that moved as its carrying thing, where it was and where it is now.
    pub(crate) fn advance_carried_lights(
        &mut self,
        animation_time_ms: u64,
    ) -> Vec<(usize, [f32; 3], [f32; 3])> {
        let mut moves = Vec::new();
        for light in &mut self.carried_lights {
            let Some(position) = particle_attachment_position(&light.attachment, animation_time_ms)
            else {
                continue;
            };
            if position == light.position {
                continue;
            }
            moves.push((light.thing_index, light.position, position));
            light.position = position;
        }
        moves
    }

    pub(crate) fn drain_object_spawns(&mut self) -> Vec<WindowParticleObjectSpawn> {
        let mut spawns = Vec::new();
        for emitter in &mut self.emitters {
            let Some(owner_guid) = emitter.thing_guid else {
                continue;
            };
            spawns.extend(
                emitter
                    .state
                    .drain_object_spawns()
                    .into_iter()
                    .map(|spawn| WindowParticleObjectSpawn { owner_guid, spawn }),
            );
        }
        spawns
    }
}

impl WindowAdvancementState {
    pub(crate) fn new(snapshot: AdvancementSnapshot) -> Self {
        Self {
            snapshot,
            discipline_group_index: 0,
            discipline_tab_offset: 0,
            discipline_row_offsets: BTreeMap::new(),
            pressed_control: None,
        }
    }
}

impl std::ops::Deref for WindowAdvancementState {
    type Target = AdvancementSnapshot;

    fn deref(&self) -> &AdvancementSnapshot {
        &self.snapshot
    }
}
