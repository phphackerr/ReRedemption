//! Throws, staking and other special actions.

use super::*;

pub(crate) fn special_action_motion_modes(special_action_type: u32) -> (i32, i32) {
    let special_action_type = special_action_type.min(3) as i32;
    (0xED + special_action_type, 0xF2 + special_action_type)
}

pub(crate) fn special_action_destination(
    attacker_position: [f32; 3],
    forward: glam::Vec2,
    distance: f32,
) -> [f32; 3] {
    if !distance.is_finite() || distance <= 0.0 || forward.length_squared() <= 0.0 {
        return attacker_position;
    }
    [
        attacker_position[0] + forward.x * distance,
        attacker_position[1] + forward.y * distance,
        attacker_position[2],
    ]
}

impl WindowShell {
    pub(crate) fn try_start_melee_special_action(
        &mut self,
        attacker_guid: i32,
        victim_guid: i32,
        special_action_type: u32,
        special_action_value: f32,
        now: Instant,
    ) -> bool {
        // Throw special action: attacker uses throw1..throw4 (0xED+type),
        // victim uses thrown1..thrown4 (0xF2+type). Missing either motion means
        // the special action fails and normal melee resolution continues.
        let special_action_type = special_action_type.min(3);
        let (attacker_motion_mode, victim_motion_mode) =
            special_action_motion_modes(special_action_type);
        let attacker_resolution =
            self.resolve_actor_motion_mode(attacker_guid, attacker_motion_mode);
        let victim_resolution = self.resolve_actor_motion_mode(victim_guid, victim_motion_mode);
        let Some(attacker_animation) =
            self.load_actor_motion_animation(attacker_guid, &attacker_resolution)
        else {
            return false;
        };
        let Some(victim_animation) =
            self.load_actor_motion_animation(victim_guid, &victim_resolution)
        else {
            return false;
        };

        let clip_duration = |animation: &re_scene::ModelAnimationUpload| {
            clip_play_duration(animation, COMBAT_MOTION_SPEED)
                .unwrap_or_default()
                .max(Duration::from_nanos(1))
        };
        let attacker_duration = clip_duration(&attacker_animation);
        let victim_duration = clip_duration(&victim_animation);

        let (attacker_position, victim_position) = self
            .script_runtime
            .as_ref()
            .and_then(|runtime| {
                Some((
                    runtime.actor_position(attacker_guid)?,
                    runtime.actor_position(victim_guid)?,
                ))
            })
            .unwrap_or(([0.0; 3], [0.0; 3]));
        let forward = self
            .script_runtime
            .as_ref()
            .and_then(|runtime| runtime.actor_planar_forward(attacker_guid))
            .unwrap_or(glam::Vec2::ZERO);
        let distance = if special_action_value.is_finite() && special_action_value > 0.0 {
            special_action_value
        } else {
            0.0
        };
        let victim_destination = if forward.length_squared() > 0.0 {
            special_action_destination(attacker_position, forward, distance)
        } else {
            victim_position
        };

        self.combat.clear_pending_attack(attacker_guid);
        self.combat.clear_pending_attack(victim_guid);
        self.combat
            .action_recovery_until
            .insert(attacker_guid, now + attacker_duration);
        self.combat
            .action_recovery_until
            .insert(victim_guid, now + victim_duration);
        self.combat
            .throw_ends_at
            .insert(attacker_guid, now + attacker_duration);
        self.combat
            .throw_ends_at
            .insert(victim_guid, now + victim_duration);
        self.replace_shown_action(attacker_guid);
        self.replace_shown_action(victim_guid);
        self.forget_player_walk(attacker_guid);
        self.forget_player_walk(victim_guid);

        let attacker_clip_started = self.apply_render_thing_motion_animation(
            self.render_motion_thing_guid_for_actor(attacker_guid)
                .unwrap_or_default(),
            attacker_animation,
            COMBAT_MOTION_SPEED,
            true,
        );
        let victim_clip_started = self.apply_render_thing_motion_animation(
            self.render_motion_thing_guid_for_actor(victim_guid)
                .unwrap_or_default(),
            victim_animation,
            COMBAT_MOTION_SPEED,
            true,
        );
        let (attacker_motion_started, victim_motion_started) =
            if let Some(runtime) = &mut self.script_runtime {
                runtime.seed_thing_position(victim_guid, victim_destination);
                (
                    runtime.play_actor_motion_set_mode(
                        attacker_guid,
                        attacker_motion_mode,
                        true,
                        COMBAT_MOTION_SPEED,
                    ),
                    runtime.play_actor_motion_set_mode(
                        victim_guid,
                        victim_motion_mode,
                        true,
                        COMBAT_MOTION_SPEED,
                    ),
                )
            } else {
                (false, false)
            };
        self.schedule_actor_motion_restore(attacker_guid, attacker_duration);
        self.schedule_actor_motion_restore(victim_guid, victim_duration);
        self.console.runtime.print(format!(
            "combat_special_throw attacker={} victim={} type={} distance={:.1} attacker_motion={} victim_motion={} attacker_clip={} victim_clip={} attacker_runtime={} victim_runtime={}",
            attacker_guid,
            victim_guid,
            special_action_type,
            distance,
            attacker_motion_mode,
            victim_motion_mode,
            attacker_clip_started,
            victim_clip_started,
            attacker_motion_started,
            victim_motion_started,
        ));
        true
    }
}
