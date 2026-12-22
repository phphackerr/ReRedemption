//! Actor and player state.

use super::*;

pub(crate) const PLAYER_EXPERIENCE_MAX: i32 = 100_000_000;

pub(crate) fn player_experience_add(current: i32, delta: i32) -> i32 {
    current.wrapping_add(delta).clamp(0, PLAYER_EXPERIENCE_MAX)
}

/// The rank a player has earned with all its experience, from the lowest, zero, to four.
pub(crate) fn player_rank(total_experience: i32) -> usize {
    const RANK_THRESHOLDS: [i32; 4] = [5_000, 10_000, 50_000, 200_000];
    RANK_THRESHOLDS.partition_point(|threshold| total_experience >= *threshold)
}

impl RuntimeWorldState {
    /// Gives a player experience, and notes the rank it reaches with it.
    pub(crate) fn award_player_experience(&mut self, player_guid: i32, xp: i32) {
        let Some(player) = self.player_mut(player_guid) else {
            return;
        };
        let old_rank = player_rank(player.total_experience_awarded);
        player.experience_awards.push(xp);
        player.unspent_experience = player_experience_add(player.unspent_experience, xp);
        player.total_experience_awarded =
            player_experience_add(player.total_experience_awarded, xp);
        let rank = player_rank(player.total_experience_awarded);
        if rank > old_rank {
            self.rank_gains.push((player_guid, rank));
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RuntimeWorldState {
    pub(crate) applied_host_command_count: usize,
    pub applied_command_count: usize,
    pub(crate) ai_main_flags: i32,
    pub preloaded_models: BTreeSet<Option<u32>>,
    pub things: BTreeMap<i32, RuntimeThingState>,
    pub actors: BTreeMap<i32, RuntimeActorState>,
    pub players: BTreeMap<i32, RuntimePlayerState>,
    pub party_player_guids: Vec<i32>,
    pub sounds: BTreeMap<i32, RuntimeSoundState>,
    pub materials: BTreeMap<Option<u32>, RuntimeMaterialState>,
    pub(crate) light_styles: BTreeMap<i32, bool>,
    pub sequence: RuntimeSequenceState,
    pub camera: RuntimeCameraState,
    pub(crate) removed_messages: Vec<i32>,
    pub removed_thing_guids: BTreeSet<i32>,
    pub(crate) party_xp_awards: Vec<i32>,
    /// The players that reached a new rank, with the rank, and have yet to gain from it.
    pub(crate) rank_gains: Vec<(i32, usize)>,
    /// Who came by how much money, and whether it was picked up.
    pub(crate) gold_gains: Vec<(i32, i32, bool)>,
    pub item_flags: BTreeMap<i32, i32>,
}

/// The container has been opened or broken.
const CONTAINER_OPENED: i32 = 0x01;
/// The container is opened by breaking it, not by hand.
const CONTAINER_BREAKABLE: i32 = 0x02;

/// Set on things that go with the moment, such as a burst of sparks, and are never saved.
const THING_FLAG_PASSING: i32 = 1;

/// Set on a thing once it has been put in a scene.
pub(crate) const THING_FLAG_PLACED: i32 = 0x1000_0000;

impl RuntimeThingState {
    pub(crate) fn is_saved(&self) -> bool {
        self.flags & THING_FLAG_PASSING == 0
    }

    pub fn is_opened_container(&self) -> bool {
        self.container_flags & CONTAINER_OPENED != 0
    }

    /// Whether anything can run into the thing: a walker, a blow or the ray under the cursor.
    pub(crate) fn has_collision_shape(&self) -> bool {
        self.flags & crate::sim::THING_FLAG_DISABLECOLLIDE == 0
            && (crate::sim::THING_COLLIDE_SPHERE..=crate::sim::THING_COLLIDE_BBOX)
                .contains(&self.collide_type)
    }

    /// Whether this is a container still closed that has to be broken to get at what it holds.
    pub fn is_breakable_container(&self) -> bool {
        !self.removed
            && self.container_flags & (CONTAINER_OPENED | CONTAINER_BREAKABLE)
                == CONTAINER_BREAKABLE
    }

    pub(crate) fn open_container(&mut self) {
        self.container_flags |= CONTAINER_OPENED;
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeThingState {
    pub guid: i32,
    pub kind: RuntimeThingKind,
    pub in_world: bool,
    pub owner_guid: Option<i32>,
    pub template_name: Option<u32>,
    pub item_template_effects: Vec<RuntimeItemTemplateEffectState>,
    pub(crate) item_inventory_slot_code: u32,
    pub item_category: u32,
    pub item_subtype: u32,
    pub item_charges: i32,
    pub near_distance_bits: Option<u32>,
    pub near_flags: Option<i32>,
    pub flags: i32,
    pub render_flags: i32,
    pub physics_flags: i32,
    pub expire_time_ms: i32,
    pub move_type: i32,
    pub collide_type: i32,
    pub collide_radius_bits: u32,
    pub collide_height_bits: u32,
    pub container_flags: i32,
    pub container_health_bits: u32,
    pub hit_sound_class: i32,
    pub projectile_flags: i32,
    pub projectile_damage: i32,
    pub projectile_damage_type: i32,
    pub frame_count: i32,
    pub(crate) current_frame: i32,
    pub(crate) goal_frame: i32,
    pub(crate) frame_positions: BTreeMap<i32, Option<u32>>,
    pub(crate) frame_position_bits: BTreeMap<i32, [u32; 3]>,
    pub(crate) frame_orientations: BTreeMap<i32, Option<u32>>,
    pub(crate) frame_orientation_bits: BTreeMap<i32, [u32; 3]>,
    pub position_array: Option<u32>,
    pub position_bits: Option<[u32; 3]>,
    pub orientation_array: Option<u32>,
    pub orientation_bits: Option<[u32; 3]>,
    pub model_name: Option<u32>,
    pub foley_name: Option<u32>,
    pub velocity_array: Option<u32>,
    pub velocity_bits: Option<[u32; 3]>,
    pub(crate) rot_velocity_array: Option<u32>,
    pub(crate) rot_velocity_bits: Option<[u32; 3]>,
    pub description_id: Option<u32>,
    pub prop_linked_guid: i32,
    pub alpha: Option<RuntimeAlphaState>,
    pub scale: Option<RuntimeScaleState>,
    pub shell: Option<RuntimeShellState>,
    pub(crate) emitter_enabled: Option<bool>,
    pub(crate) look_at_guid: Option<i32>,
    pub(crate) look_at_position_array: Option<u32>,
    pub(crate) look_at_position_bits: Option<[u32; 3]>,
    /// What plays on the thing's motion channel: walking, standing, talking.
    pub motion: Option<RuntimeMotionState>,
    /// What plays on its action channel. While there is one it is shown instead of the motion,
    /// which carries on underneath and shows again once the action is stopped or ends.
    pub action: Option<RuntimeMotionState>,
    pub(crate) rotate_pivot: Option<RuntimeRotatePivotState>,
    pub(crate) move_to_frame: Option<RuntimeMoveToFrameState>,
    pub attachment: Option<RuntimeAttachmentState>,
    pub(crate) last_trigger: Option<RuntimeTriggerState>,
    pub(crate) trigger_count: u32,
    pub(crate) fired_projectiles: Vec<RuntimeProjectileFireState>,
    pub(crate) stopped: bool,
    pub stopped_motion: bool,
    pub(crate) stopped_action: bool,
    pub animations_frozen: bool,
    pub removed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeItemTemplateEffectState {
    pub name: String,
    pub level: i32,
    pub value_bits: u32,
    pub duration_ms: i32,
}

/// What an item is, as far as its template tells.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeItemTemplateState {
    pub category: u32,
    pub subtype: u32,
    pub flags: i32,
    pub charges: i32,
    pub effects: Vec<RuntimeItemTemplateEffectState>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuntimeAlphaState {
    pub alpha_bits: u32,
    pub ramp_time_bits: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuntimeScaleState {
    pub scale_bits: Option<u32>,
    pub scale_array: Option<u32>,
    pub scale_vector_bits: Option<[u32; 3]>,
    pub ramp_time_bits: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuntimeShellState {
    pub material_name: Option<u32>,
    pub flags: i32,
    pub start_alpha_bits: u32,
    pub end_alpha_bits: u32,
    pub ramp_time_bits: u32,
    pub scale_bits: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuntimeMotionState {
    pub motion_set_mode: i32,
    pub motion: bool,
    pub speed_bits: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RuntimeRotatePivotState {
    pub frame_num: i32,
    pub duration_bits: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RuntimeMoveToFrameState {
    pub frame_num: i32,
    pub speed_bits: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuntimeAttachmentState {
    pub attach_guid: i32,
    pub attach_bone: i32,
    pub offset_array: Option<u32>,
    pub offset_bits: Option<[u32; 3]>,
    pub flags: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RuntimeTriggerState {
    pub triggerer_guid: i32,
    pub trigger_id: i32,
    pub params: [u32; 4],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RuntimeProjectileFireState {
    pub projectile_guid: i32,
    pub template_name: Option<u32>,
    pub target_guid: i32,
    pub target_position_array: Option<u32>,
    pub target_position_bits: Option<[u32; 3]>,
    pub fire_offset_array: Option<u32>,
    pub fire_offset_bits: Option<[u32; 3]>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeActorState {
    pub guid: i32,
    pub flags: i32,
    pub flags2: i32,
    pub health_bits: u32,
    pub max_health_bits: u32,
    pub gold: i32,
    pub sense_override: Option<u8>,
    pub hide_override: Option<u8>,
    pub base_soak_bits: [u32; 10],
    pub stat_bits: BTreeMap<i32, u32>,
    pub base_stat_bits: BTreeMap<i32, u32>,
    pub target_guid: Option<i32>,
    /// When the actor was given its target.
    pub(crate) target_since: Option<std::time::Instant>,
    /// Whether the actor has struck at anyone since then.
    pub(crate) has_struck: bool,
    pub ai_mode_raw: Option<i32>,
    pub(crate) ai_mode_locked: bool,
    pub mind_flags: i32,
    pub(crate) action_attack: Option<RuntimeActorActionAttackState>,
    pub(crate) action_cast: Option<RuntimeActorActionCastState>,
    pub(crate) actor_type: i32,
    /// The experience the party gets for killing the actor.
    pub(crate) experience: i32,
    pub(crate) send_to_pos: Option<RuntimeActorMoveState>,
    pub weapon_enabled: Option<bool>,
    pub(crate) shield_enabled: Option<bool>,
    pub(crate) armor_enabled: Option<bool>,
    pub(crate) no_item_armor: Option<u32>,
    pub(crate) current_weapon_guid: Option<i32>,
    /// The weapon the actor's template made for it to fight with when it holds none.
    pub(crate) unarmed_guid: Option<i32>,
    pub(crate) visible_armor_guid: Option<i32>,
    pub(crate) secondary_armor_guid: Option<i32>,
    pub(crate) utility_item_guid: Option<i32>,
    pub(crate) frenzied: bool,
    pub(crate) restrained: bool,
    pub(crate) still: bool,
    pub(crate) override_weapon: Option<RuntimeActorOverrideWeaponState>,
    pub shape_shift: Option<RuntimeActorShapeShiftState>,
    pub inventory: Vec<i32>,
    pub held_item_guid: Option<i32>,
    pub effects: Vec<RuntimeActorEffectState>,
    pub(crate) stopped_action: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RuntimeActorActionAttackState {
    pub target_guid: i32,
    pub attack_mode: i32,
    pub control_mod: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RuntimeActorActionCastState {
    pub target_guid: i32,
    pub target_position_bits: Option<[u32; 3]>,
    pub discipline_name: Option<u32>,
    pub level: i32,
    pub flags: u32,
    pub cast_motion_mode: i32,
    pub max_distance_bits: u32,
    pub resource_stat: i32,
    pub resource_cost_bits: u32,
    pub resource_sufficient: Option<bool>,
    pub recast_time_ms: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RuntimeActorMoveState {
    pub position_array: Option<u32>,
    pub speed_bits: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RuntimeActorOverrideWeaponState {
    /// The guid the override weapon took when it was made.
    pub weapon_guid: i32,
    pub weapon_template: Option<u32>,
    pub remove_shield: bool,
    pub remove_hands: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuntimeActorShapeShiftState {
    pub template_name: Option<u32>,
    pub flags: i32,
    pub original_template_name: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeActorEffectPayload {
    Level {
        level: i32,
        weapon_guid: i32,
        weapon_value_bits: u32,
    },
    Value {
        value_bits: u32,
        int_param: i32,
        float_param_bits: u32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuntimeActorEffectState {
    pub effect_guid: i32,
    pub effect_name: Option<u32>,
    pub duration: i32,
    pub creator_guid: i32,
    pub flags: i32,
    pub payload: RuntimeActorEffectPayload,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimePlayerState {
    pub guid: i32,
    pub name: Option<u32>,
    pub head_model_name: Option<u32>,
    pub(crate) experience_awards: Vec<i32>,
    pub unspent_experience: i32,
    pub total_experience_awarded: i32,
    pub(crate) group_levels: BTreeMap<Option<u32>, i32>,
    pub(crate) discipline_states: BTreeMap<Option<u32>, bool>,
    pub(crate) in_party: bool,
    pub party_mode: i32,
    pub(crate) discipline_pane_group_index: u8,
    pub(crate) discipline_pane_tab_offset: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuntimeSoundState {
    pub sound_guid: i32,
    pub script_guid: i32,
    pub name: Option<u32>,
    pub min_dist_bits: u32,
    pub max_dist_bits: u32,
    pub volume: i32,
    pub pan: i32,
    pub flags: i32,
    pub thing_guid: i32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RuntimeMaterialState {
    pub frame: i32,
}

impl RuntimeWorldState {
    pub fn seed_actor_ai_mode(&mut self, actor_guid: i32, mode: Option<i32>) {
        if let Some(actor) = self.actor_mut(actor_guid) {
            actor.ai_mode_raw = mode;
            if mode.is_none() {
                actor.ai_mode_locked = false;
            }
        }
    }

    pub(crate) fn seed_actor_armor_slot(
        &mut self,
        actor_guid: i32,
        armor_guid: i32,
        item_type: u32,
        worn: bool,
    ) {
        let Some(actor) = self.actor_mut(actor_guid) else {
            return;
        };
        let slot = match item_type {
            3 => &mut actor.secondary_armor_guid,
            8 => &mut actor.visible_armor_guid,
            _ => return,
        };
        if worn {
            *slot = Some(armor_guid);
        } else if *slot == Some(armor_guid) {
            *slot = None;
        }
    }

    pub(crate) fn seed_actor_weapon_slot(&mut self, actor_guid: i32, item_guid: i32, worn: bool) {
        let Some(actor) = self.actor_mut(actor_guid) else {
            return;
        };
        if worn {
            actor.current_weapon_guid = Some(item_guid);
        } else if actor.current_weapon_guid == Some(item_guid) {
            actor.current_weapon_guid = None;
        }
    }

    pub(crate) fn seed_actor_utility_item_slot(
        &mut self,
        actor_guid: i32,
        item_guid: i32,
        worn: bool,
    ) {
        let Some(actor) = self.actor_mut(actor_guid) else {
            return;
        };
        if worn {
            actor.utility_item_guid = Some(item_guid);
        } else if actor.utility_item_guid == Some(item_guid) {
            actor.utility_item_guid = None;
        }
    }

    /// The experience killing the actor is worth.
    pub(crate) fn seed_actor_experience(&mut self, actor_guid: i32, experience: i32) {
        if let Some(actor) = self.actor_mut(actor_guid) {
            actor.experience = experience;
        }
    }

    /// Starts an actor as its template says.
    pub(crate) fn seed_actor_start(&mut self, actor_guid: i32, start: &re_scene::ActorStart) {
        self.seed_actor_health_profile_bits(actor_guid, start.health_bits, start.max_health_bits);
        self.seed_actor_base_soak_bits(actor_guid, start.soak_bits);
        for (stat, &bits) in (0..).zip(&start.stat_bits) {
            self.seed_actor_base_stat_bits(actor_guid, stat, bits);
        }
        self.seed_actor_start_flags(actor_guid, start.flags);
        self.seed_actor_experience(actor_guid, start.experience);
    }

    /// The flags an actor starts the scene with.
    pub(crate) fn seed_actor_start_flags(&mut self, actor_guid: i32, flags: i32) {
        if let Some(actor) = self.actor_mut(actor_guid) {
            actor.flags = flags;
        }
    }

    pub(crate) fn seed_actor_mind_flags(&mut self, actor_guid: i32, flags: i32) {
        if let Some(actor) = self.actor_mut(actor_guid) {
            actor.mind_flags = flags;
        }
    }

    pub fn seed_actor_health_profile_bits(
        &mut self,
        actor_guid: i32,
        health_bits: u32,
        max_health_bits: u32,
    ) {
        if let Some(actor) = self.actor_mut(actor_guid) {
            actor.health_bits = health_bits;
            actor.max_health_bits = max_health_bits;
        }
    }

    pub(crate) fn seed_actor_base_soak_bits(&mut self, actor_guid: i32, soak_bits: [u32; 10]) {
        if let Some(actor) = self.actor_mut(actor_guid) {
            actor.base_soak_bits = soak_bits;
        }
    }

    pub fn seed_actor_base_stat_bits(&mut self, actor_guid: i32, stat: i32, value_bits: u32) {
        if let Some(actor) = self.actor_mut(actor_guid) {
            actor.base_stat_bits.insert(stat, value_bits);
            actor.stat_bits.entry(stat).or_insert(value_bits);
        }
    }

    pub(crate) fn seed_actor_stat_bits(&mut self, actor_guid: i32, stat: i32, value_bits: u32) {
        if let Some(actor) = self.actor_mut(actor_guid) {
            actor.stat_bits.insert(stat, value_bits);
        }
    }

    pub fn actor(&self, guid: i32) -> Option<&RuntimeActorState> {
        self.actors.get(&guid)
    }

    pub fn player(&self, guid: i32) -> Option<&RuntimePlayerState> {
        self.players.get(&guid)
    }

    pub(crate) fn actor_mut(&mut self, guid: i32) -> Option<&mut RuntimeActorState> {
        if guid == 0 {
            None
        } else {
            self.thing_mut(guid);
            Some(
                self.actors
                    .entry(guid)
                    .or_insert_with(|| RuntimeActorState::new(guid)),
            )
        }
    }

    pub(crate) fn player_mut(&mut self, guid: i32) -> Option<&mut RuntimePlayerState> {
        if guid == 0 {
            None
        } else {
            self.actor_mut(guid);
            Some(self.players.entry(guid).or_insert(RuntimePlayerState {
                guid,
                name: None,
                head_model_name: None,
                experience_awards: Vec::new(),
                unspent_experience: 0,
                total_experience_awarded: 0,
                group_levels: BTreeMap::new(),
                discipline_states: BTreeMap::new(),
                in_party: false,
                party_mode: 1,
                discipline_pane_group_index: 0,
                discipline_pane_tab_offset: 0,
            }))
        }
    }
}
