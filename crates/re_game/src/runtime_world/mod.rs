use crate::codex::host::{
    RuntimeCodexHost, RuntimeThingKind, RuntimeWorldCommand, THING_FLAG_REMOVE,
};
use crate::codex::scene::{CodexSceneConstructorArg, CodexSceneScriptPlan};
use std::collections::{BTreeMap, BTreeSet};

mod actors;
mod camera;
mod commands;
mod sequences;
mod things;

pub use actors::*;
pub use camera::*;
pub use sequences::*;
pub(crate) use things::*;

impl RuntimeThingState {
    /// What the thing's model shows: its action while it has one, else its motion.
    pub fn shown_motion(&self) -> Option<RuntimeMotionState> {
        self.action.or(self.motion)
    }

    pub(crate) fn new(guid: i32) -> Self {
        Self {
            guid,
            kind: RuntimeThingKind::Thing,
            in_world: true,
            owner_guid: None,
            template_name: None,
            item_template_effects: Vec::new(),
            item_inventory_slot_code: 0,
            item_category: 0,
            item_subtype: 0,
            item_charges: 0,
            near_distance_bits: None,
            near_flags: None,
            flags: 0,
            render_flags: 0,
            physics_flags: 0,
            expire_time_ms: 0,
            move_type: 0,
            collide_type: 0,
            collide_radius_bits: 0,
            collide_height_bits: 0,
            container_flags: 0,
            container_health_bits: 0,
            hit_sound_class: 0,
            projectile_flags: 0,
            projectile_damage: 0,
            projectile_damage_type: -1,
            frame_count: 0,
            current_frame: 0,
            goal_frame: 0,
            frame_positions: BTreeMap::new(),
            frame_position_bits: BTreeMap::new(),
            frame_orientations: BTreeMap::new(),
            frame_orientation_bits: BTreeMap::new(),
            position_array: None,
            position_bits: None,
            orientation_array: None,
            orientation_bits: None,
            model_name: None,
            foley_name: None,
            velocity_array: None,
            velocity_bits: None,
            rot_velocity_array: None,
            rot_velocity_bits: None,
            description_id: None,
            prop_linked_guid: 0,
            alpha: None,
            scale: None,
            shell: None,
            emitter_enabled: None,
            look_at_guid: None,
            look_at_position_array: None,
            look_at_position_bits: None,
            motion: None,
            action: None,
            rotate_pivot: None,
            move_to_frame: None,
            attachment: None,
            last_trigger: None,
            trigger_count: 0,
            fired_projectiles: Vec::new(),
            stopped: false,
            stopped_motion: false,
            stopped_action: false,
            animations_frozen: false,
            removed: false,
        }
    }
}

impl RuntimeActorState {
    /// The actor is in frenzy.
    pub fn is_frenzied(&self) -> bool {
        self.frenzied
    }

    pub(crate) fn new(guid: i32) -> Self {
        Self {
            guid,
            flags: 0,
            flags2: 0,
            health_bits: 100.0f32.to_bits(),
            max_health_bits: 100.0f32.to_bits(),
            gold: 0,
            sense_override: None,
            hide_override: None,
            base_soak_bits: [0; 10],
            stat_bits: BTreeMap::new(),
            base_stat_bits: BTreeMap::new(),
            target_guid: None,
            target_since: None,
            has_struck: false,
            ai_mode_raw: None,
            ai_mode_locked: false,
            mind_flags: 0,
            action_attack: None,
            action_cast: None,
            actor_type: 0,
            experience: re_scene::ACTOR_DEFAULT_EXPERIENCE,
            send_to_pos: None,
            weapon_enabled: None,
            shield_enabled: None,
            armor_enabled: None,
            no_item_armor: None,
            current_weapon_guid: None,
            unarmed_guid: None,
            visible_armor_guid: None,
            secondary_armor_guid: None,
            utility_item_guid: None,
            frenzied: false,
            restrained: false,
            still: false,
            override_weapon: None,
            shape_shift: None,
            inventory: Vec::new(),
            held_item_guid: None,
            effects: Vec::new(),
            stopped_action: false,
        }
    }
}

impl RuntimeCameraEffectState {
    pub(crate) fn client_guid(self) -> i32 {
        match self {
            RuntimeCameraEffectState::Fade { client_guid, .. }
            | RuntimeCameraEffectState::Flash { client_guid, .. }
            | RuntimeCameraEffectState::Filter { client_guid, .. } => client_guid,
        }
    }
}

#[cfg(test)]
mod tests;
#[allow(unused_imports)]
pub(crate) use commands::*;
