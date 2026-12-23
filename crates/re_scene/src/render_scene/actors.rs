//! Thing templates: actors, players, weapons and items.

use super::*;

pub(crate) const THING_TYPE_ACTOR: u32 = 0;

pub(crate) const THING_TYPE_PLAYER: u32 = 7;

pub(crate) const THING_TYPE_WEAPON: u32 = 5;
/// What the drawable of an actor's open hands is known by.
const OPEN_HANDS_TEMPLATE_NAME: &str = "hands:open";

pub(crate) const MOD_ACTOR_DEFAULT_WEAPON: u32 = 0x5d;

/// A worn weapon with this flag makes a thing of its overlay template when it is put on.
const WEAPON_FLAG_MAKES_OVERLAY: u32 = 0x200;

pub(crate) const MOD_ACTOR_NPC_REFERENCE: u32 = 0x0b;

pub(crate) const MOD_PLAYER_PROFILE: u32 = 0x3b;

pub(crate) const MOD_ACTOR_AI_CLASS: u32 = 0x38;

pub(crate) const MOD_ACTOR_WALK_SPEED: u32 = 0x36;

pub(crate) const MOD_ACTOR_RUN_SPEED: u32 = 0x37;

pub(crate) const MOD_ACTOR_TEAM: u32 = 0xf9;

pub(crate) const MOD_ACTOR_HEALTH: u32 = 0x34;
/// The actor flags a template starts its actor with (invulnerable, paused, talkable...).
pub(crate) const MOD_ACTOR_FLAGS: u32 = 0x72;
const MOD_ACTOR_CLAN: u32 = 0x1a;
const MOD_ACTOR_AURA: u32 = 0x1b;
const MOD_PLAYER_HEAD_MODEL: u32 = 0x39;
pub(crate) const MOD_TREASURE_CLASS: u32 = 0x5c;
const MOD_DROP_TEMPLATE: u32 = 0x73;
const MOD_REMAINS_TEMPLATE: u32 = 0x75;
/// The experience the party gets for killing the actor.
pub(crate) const MOD_ACTOR_EXPERIENCE: u32 = 0x35;

pub(crate) const MOD_ACTOR_MAX_HEALTH: u32 = 0x3c;

pub(crate) const MOD_ACTOR_BASE_STAT_START: u32 = 0x63;

pub(crate) const MOD_ACTOR_SOAK_START: u32 = 0x94;

pub(crate) const MOD_ACTOR_ARCHETYPE: u32 = 0x8a;

pub(crate) const MOD_TEMPLATE_SCRIPT_CLASS: u32 = 0x0b;

pub(crate) const MOD_ITEM_ICON_SIZE: u32 = 0x11;

pub(crate) const MOD_ITEM_CATEGORY: u32 = 0x14;

pub(crate) const MOD_ITEM_FLAGS: u32 = 0x15;

pub(crate) const MOD_ITEM_CHARGES: u32 = 0x16;

pub(crate) const MOD_ITEM_SUBTYPE: u32 = 0x18;

pub(crate) const MOD_ITEM_USE_EFFECT: u32 = 0x1c;

// Modifier 0x1D stores the zero-based discipline level, clamped to 0..4.
pub(crate) const MOD_ITEM_USE_EFFECT_LEVEL: u32 = 0x1d;

pub(crate) const MOD_ITEM_READ_TEXT: u32 = 0x1e;

pub(crate) const MOD_ITEM_DESCRIPTION: u32 = 0x22;

// Item template modifier 0x5A stores the integer base value.
pub(crate) const MOD_ITEM_VALUE: u32 = 0x5a;

// Live item modifier 0x78 stores the shop sell-class mask.
pub(crate) const MOD_ITEM_SELL_MASK: u32 = 0x78;

pub(crate) const MOD_ITEM_REQUIREMENT_FIRST: u32 = 0xce;

pub(crate) const MOD_ITEM_REQUIREMENT_LAST: u32 = 0xe1;

pub(crate) const ITEM_REQUIREMENT_SLOT_COUNT: usize = 10;

pub const ITEM_EFFECT_SLOT_COUNT: usize = 10;

pub(crate) const MOD_WEAPON_FLAGS: u32 = 0x27;

pub(crate) const MOD_WEAPON_DAMAGE_MIN: u32 = 0x2b;
/// Which of an actor's motion groups the weapon is carried with (0 bare hands, 1 one hand,
/// 2 two-handed axe, ...): added to the walk / run / stand / limp motion modes.
pub(crate) const MOD_WEAPON_MOTION_CLASS: u32 = 0x28;

pub(crate) const MOD_WEAPON_DAMAGE_MAX: u32 = 0x2c;

/// Which attack motion the first attack mode plays, counted from the claw motion.
pub(crate) const MOD_WEAPON_ATTACK0_MOTION: u32 = 0x29;

/// Which attack motion the second attack mode plays, counted from the claw motion.
pub(crate) const MOD_WEAPON_ATTACK1_MOTION: u32 = 0xe2;

pub(crate) const MOD_WEAPON_ATTACK0_RECOVERY_TIME: u32 = 0x2f;

/// The closest reach of the first attack mode, used to judge a blow at a moving target.
pub(crate) const MOD_WEAPON_ATTACK0_RANGE_NEAR: u32 = 0x30;

/// How far the first attack mode reaches.
pub(crate) const MOD_WEAPON_ATTACK0_RANGE_FAR: u32 = 0x31;

pub(crate) const MOD_WEAPON_ATTACK0_PROJECTILE_TEMPLATE: u32 = 0x32;

pub(crate) const MOD_WEAPON_ATTACK0_DAMAGE_TYPE: u32 = 0x83;

pub(crate) const MOD_WEAPON_ATTACK1_DAMAGE_TYPE: u32 = 0x84;

pub(crate) const MOD_WEAPON_ATTACK0_MUZZLE_FLASH_TEMPLATE: u32 = 0x85;

pub(crate) const MOD_WEAPON_ATTACK1_MUZZLE_FLASH_TEMPLATE: u32 = 0x86;

pub(crate) const MOD_WEAPON_ATTACK1_RECOVERY_TIME: u32 = 0xa2;

pub(crate) const MOD_WEAPON_ATTACK1_PROJECTILE_TEMPLATE: u32 = 0xa3;

/// The closest reach of the second attack mode.
pub(crate) const MOD_WEAPON_ATTACK1_RANGE_NEAR: u32 = 0xa4;

/// How far the second attack mode reaches.
pub(crate) const MOD_WEAPON_ATTACK1_RANGE_FAR: u32 = 0xa5;

/// The reach every attack mode has until its template sets one.
const WEAPON_DEFAULT_RANGE_FAR: f32 = 50.0;

/// The closest reach every attack mode has until its template sets one.
const WEAPON_DEFAULT_RANGE_NEAR: f32 = 20.0;

pub(crate) const MOD_WEAPON_ATTACK0_AMMO_TYPE: u32 = 0x9e;

pub(crate) const MOD_WEAPON_ATTACK1_AMMO_TYPE: u32 = 0x9f;

pub(crate) const MOD_WEAPON_ATTACK0_AMMO: u32 = 0xa0;

pub(crate) const MOD_WEAPON_ATTACK1_AMMO: u32 = 0xa1;

pub(crate) const MOD_WEAPON_ATTACK0_AMMO_COST: u32 = 0xe3;

pub(crate) const MOD_WEAPON_ATTACK1_AMMO_COST: u32 = 0xe4;

pub(crate) const MOD_WEAPON_ATTACK0_ACCURACY: u32 = 0xec;

pub(crate) const MOD_WEAPON_ATTACK1_ACCURACY: u32 = 0xed;

pub(crate) const MOD_WEAPON_ATTACK0_FLAGS: u32 = 0xee;

pub(crate) const MOD_WEAPON_ATTACK1_FLAGS: u32 = 0xef;

pub(crate) const MOD_WEAPON_TRAIL_START: u32 = 0xf0;

pub(crate) const MOD_WEAPON_TRAIL_END: u32 = 0xf1;

pub(crate) const MOD_WEAPON_OVERLAY_TEMPLATE: u32 = 0xf2;

pub(crate) const MOD_WEAPON_SPECIAL_ACTION_TYPE: u32 = 0xf5;

pub(crate) const MOD_WEAPON_SPECIAL_ACTION_VALUE: u32 = 0xf7;

pub(crate) const MOD_WEAPON_SPECIAL_ACTION_PROBABILITY: u32 = 0xf8;

pub(crate) const MOD_PROJECTILE_EXPLOSION_TEMPLATE: u32 = 0x80;

pub(crate) const WEAPON_ATTACK_FLAG_ATTACH_OVERLAY: u32 = 0x0200;

pub(crate) const WEAPON_OVERLAY_ATTACHMENT_FLAGS: u32 = 0xc001;

pub(crate) const ITEM_CATEGORY_SECONDARY_ARMOR: u32 = 3;

pub(crate) const ITEM_CATEGORY_VISIBLE_ARMOR: u32 = 8;

pub(crate) const ITEM_CATEGORY_UTILITY: u32 = 10;

pub(crate) const INVENTORY_ITEM_FLAG_TWO_HANDED_OR_BLOCKING: u32 = 0x0000_8000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderSceneStartingItemPlan {
    pub actor_guid: u32,
    /// The guid the item already goes by in the game, when it was carried in from another
    /// scene or loaded from a save.
    pub guid: Option<u32>,
    pub template_name: String,
    pub slot_name: String,
    pub slot_code: u32,
    pub equip_slot_mask: u32,
    pub icon_size_code: Option<u32>,
    pub weapon_attack_flags: [u32; 2],
    pub thing_type: Option<u32>,
    pub item_category: u32,
    pub item_subtype: u32,
    pub item_flags: u32,
    pub charges: i32,
    pub item_value: i32,
    pub item_sell_mask: u32,
    pub use_effect_name: Option<String>,
    pub use_effect_level: i32,
    pub read_text_name: Option<String>,
    pub requirements: [Option<ThingItemRequirementMetadata>; ITEM_REQUIREMENT_SLOT_COUNT],
    pub requirement_count: u8,
    pub effects: Vec<RenderSceneStartingItemEffectPlan>,
    /// The cell of the slot's grid the item lies in; `None` puts it in the first free one.
    pub grid_cell: Option<[u32; 2]>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderSceneStartingItemEffectPlan {
    pub name: String,
    pub level: i32,
    pub value_bits: u32,
    pub duration_ms: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RenderSceneWeaponFxPlan {
    pub thing_index: usize,
    pub thing_guid: u32,
    pub actor_template_name: Option<String>,
    pub weapon_template_name: String,
    pub overlay_template_name: String,
    pub overlay_thing_type: Option<u32>,
    pub emitter_name: Option<String>,
    pub attack_mode: u32,
    pub attack_flags: u32,
    pub attach_enabled: bool,
    pub motion_tag: u32,
    pub attachment_flags: u32,
    /// The two ends of the line that draws the trail, along the blade.
    pub trail_line: [[f32; 3]; 2],
}

/// The weapon an actor of the scene holds from the start, as its template names it: a
/// sword, or a creature's own claws or fists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderSceneActorWeaponPlan {
    pub thing_guid: u32,
    pub weapon_template_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderSceneActorAiPlan {
    pub thing_index: usize,
    pub thing_guid: u32,
    pub actor_template_name: Option<String>,
    pub thing_type: Option<u32>,
    pub ai_class_name: String,
    pub behavior_class: u32,
    pub interest_num: i32,
    pub wander_radius_bits: u32,
    pub walk_speed_bits: Option<u32>,
    pub run_speed_bits: Option<u32>,
    pub team: Option<i32>,
    pub attack_type: u32,
    pub attack_flags: u32,
    pub attack_rate_ms: i32,
    pub attack_alt_probability_bits: u32,
    pub move_type: u32,
    pub move_flags: u32,
    pub move_rate_ms: i32,
    pub move_distance_bits: u32,
    pub chase_rate_ms: i32,
    pub chase_distance_bits: u32,
    pub search_style: u32,
    pub search_distance_bits: u32,
    pub search_rate_ms: i32,
    pub break_distance_bits: u32,
    pub very_low_health_percent_bits: u32,
    pub low_health_percent_bits: u32,
    pub high_damage_percent_bits: u32,
    pub low_blood_percent_bits: u32,
    pub discipline_heal_rate_ms: i32,
    pub item_heal_rate_ms: i32,
    pub item_blood_rate_ms: i32,
    pub feed_duration_ms: i32,
    pub wakeup_delay_ms: i32,
    pub discipline_buff_rate_ms: i32,
    pub discipline_buff_percent_bits: u32,
    pub discipline_damage_rate_ms: i32,
    pub discipline_damage_percent_bits: u32,
    pub discipline_feed_rate_ms: i32,
    pub discipline_feed_percent_bits: u32,
    pub disciplines: Vec<(String, u32)>,
    pub mind_flags: u32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct WeaponTemplateCombatStats {
    pub template_name: String,
    pub script_class_name: Option<String>,
    pub min_damage: Option<f32>,
    pub max_damage: Option<f32>,
    pub average_damage: Option<f32>,
    pub attack_modes: [WeaponAttackModeCombatStats; 2],
    /// Whether the template gives the weapon a second attack at all.
    pub has_second_attack: bool,
    pub selected_damage: Option<f32>,
    pub selected_damage_type: Option<i32>,
    pub selected_projectile_template_name: Option<String>,
    pub selected_muzzle_flash_template_name: Option<String>,
    pub selected_projectile_speed: Option<f32>,
    pub selected_projectile_velocity: Option<[f32; 3]>,
    pub selected_projectile_flags: Option<u32>,
    pub selected_projectile_damage: Option<i32>,
    pub selected_projectile_damage_type: Option<i32>,
    pub selected_projectile_explosion_template: Option<String>,
    pub selected_projectile_lifetime_ms: Option<i32>,
    pub selected_projectile_max_distance: Option<f32>,
    pub selected_projectile_physics_flags: Option<u32>,
    pub selected_projectile_restitution: Option<f32>,
    pub selected_projectile_gravity: Option<f32>,
    pub selected_projectile_world_effect: Option<String>,
    pub recovery_time_ms: Option<i32>,
    pub range_near: Option<f32>,
    pub range_far: Option<f32>,
    pub selected_range: Option<f32>,
    pub selected_accuracy: Option<f32>,
    pub attack_mode: u32,
    pub attack_flags: u32,
    pub special_action_type: u32,
    pub special_action_value: f32,
    pub special_action_probability: f32,
    /// Offset of the weapon's motion group from the bare-handed motion modes.
    pub motion_class: i32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct WeaponAttackModeCombatStats {
    pub damage: Option<f32>,
    pub damage_type: Option<i32>,
    pub projectile_template_name: Option<String>,
    pub muzzle_flash_template_name: Option<String>,
    pub ammo_current: Option<u32>,
    pub ammo_max: Option<u32>,
    pub ammo_type: Option<u32>,
    pub ammo_cost: Option<u32>,
    pub projectile_speed: Option<f32>,
    pub projectile_velocity: Option<[f32; 3]>,
    pub projectile_flags: Option<u32>,
    pub projectile_damage: Option<i32>,
    pub projectile_damage_type: Option<i32>,
    pub projectile_explosion_template: Option<String>,
    pub projectile_lifetime_ms: Option<i32>,
    pub projectile_max_distance: Option<f32>,
    pub projectile_physics_flags: Option<u32>,
    pub projectile_restitution: Option<f32>,
    pub projectile_gravity: Option<f32>,
    pub projectile_world_effect: Option<String>,
    pub recovery_time_ms: Option<i32>,
    pub range_near: Option<f32>,
    pub range_far: Option<f32>,
    pub selected_range: Option<f32>,
    pub accuracy: Option<f32>,
    pub attack_flags: u32,
    /// The attack motion the mode plays, counted from the claw motion.
    pub motion_index: Option<u32>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ThingItemRequirementMetadata {
    pub slot: u8,
    pub stat_id: u32,
    /// The least the stat has to be, or for a negative one the most, as the bits of a float.
    pub value_bits: Option<u32>,
}

impl ThingItemRequirementMetadata {
    pub fn value(&self) -> f32 {
        f32::from_bits(self.value_bits.unwrap_or(0))
    }
}

/// How many stats an actor has.
pub const ACTOR_STAT_COUNT: usize = 19;

/// What an actor starts with, as its template gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActorStart {
    pub health_bits: u32,
    pub max_health_bits: u32,
    pub stat_bits: [u32; ACTOR_STAT_COUNT],
    pub soak_bits: [u32; 10],
    pub archetype: u8,
    pub flags: i32,
    pub experience: i32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ThingTemplateMetadata {
    /// What an actor of the template starts with.
    pub actor_start: Option<ActorStart>,
    pub actor_aura: u8,
    /// The team of an actor of the template, when it gives one.
    pub actor_team: Option<i32>,
    pub actor_clan: [u8; 32],
    pub actor_walk_speed_bits: u32,
    pub actor_run_speed_bits: u32,
    /// The experience the party gets for killing an actor of the template.
    pub actor_experience: i32,
    pub actor_head_model: [u8; 32],
    pub treasure_class: u32,
    pub drop_template: [u8; 32],
    /// What a container of the template leaves in its place once opened.
    pub remains_template: [u8; 32],
    pub thing_type: Option<u32>,
    pub thing_flags: Option<u32>,
    pub script_class_name: [u8; 32],
    pub actor_cast_name: [u8; 32],
    pub display_name_key: [u8; 32],
    pub item_custom_name_key: [u8; 32],
    pub item_description_key: [u8; 32],
    pub item_equip_slot_mask: u32,
    pub item_icon_size_code: Option<u32>,
    pub item_icon_name: [u8; 32],
    pub item_category: u32,
    pub item_subtype: u32,
    pub item_flags: u32,
    pub item_charges: i32,
    pub item_value: i32,
    pub item_sell_mask: u32,
    pub armor_mesh_name: [u8; 32],
    pub item_effects: [Option<ThingItemEffectMetadata>; ITEM_EFFECT_SLOT_COUNT],
    pub item_effect_count: u8,
    pub item_use_effect_name: [u8; 32],
    pub item_use_effect_level: i32,
    pub item_read_text_name: [u8; 32],
    pub item_requirements: [Option<ThingItemRequirementMetadata>; ITEM_REQUIREMENT_SLOT_COUNT],
    pub item_requirement_count: u8,
    pub weapon_attack_flags: [u32; 2],
    /// The weapon an actor of the template fights with when it holds none.
    pub actor_unarmed_weapon: [u8; 32],
    /// Whether the weapon makes a thing of its overlay template, such as a trail, when it
    /// becomes its wearer's weapon.
    pub weapon_makes_overlay: bool,
    /// Whether an actor of the template moves with a weapon tag, where an overlay of its weapon,
    /// such as a trail, is made.
    pub actor_weapon_tag: bool,
    pub move_type: i32,
    pub collide_type: i32,
    pub collide_radius_bits: u32,
    pub collide_height_bits: u32,
    pub proximity_radius_bits: u32,
    pub container_flags: i32,
    pub container_health_bits: u32,
    pub hit_sound_class: i32,
    /// How long a thing of the template stays in the world, or zero for good.
    pub lifetime_ms: u32,
    /// Which skin of its model a thing of the template wears.
    pub appearance: u32,
    /// Which pieces an actor of the template breaks into, or zero for none.
    pub gib_kind: u8,
    pub linear_velocity_bits: [u32; 3],
    pub rotational_velocity_bits: [u32; 3],
    pub projectile_flags: u32,
    pub projectile_damage: i32,
    pub projectile_damage_type: i32,
    pub projectile_max_distance_bits: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ActorTemplateOverlayRenderProfile {
    pub model_name: Option<String>,
    pub motion_set_name: Option<String>,
    pub foley_name: Option<String>,
    pub head_model_name: Option<String>,
    pub head_motion_set_name: Option<String>,
    pub default_weapon_template: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlayerTemplateRuntimePlan {
    pub actor_guid: u32,
    pub template_name: String,
    pub profile_name: Option<String>,
    pub profile: re_formats::PlayerProfile,
    pub thing_type: Option<u32>,
    pub thing_flags: i32,
    /// The actor flags the template starts the player with.
    pub actor_flags: i32,
    pub collide_type: i32,
    pub collide_radius_bits: u32,
    pub collide_height_bits: u32,
    pub health_bits: u32,
    pub max_health_bits: u32,
    pub base_stat_bits: Vec<(i32, u32)>,
    pub soak_bits: [u32; 10],
    pub archetype: Option<u8>,
    pub default_weapon_template: Option<String>,
    pub starting_items: Vec<RenderSceneStartingItemPlan>,
    /// The things the template makes before the player, in the order they take guids: each
    /// item of the profile, the overlay of a worn weapon that has one, then the unarmed
    /// weapon.
    pub made_first: Vec<crate::templates::MadeFirst>,
    /// The guid of the player's unarmed weapon, once it has one.
    pub unarmed_guid: Option<u32>,
    /// The guid of the overlay, such as a trail, the weapon a new leader put on made.
    pub overlay_guid: Option<u32>,
    pub head_model_name: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThingItemEffectMetadata {
    pub name: [u8; 32],
    pub level: i32,
    pub value_bits: u32,
    pub duration_ms: i32,
}

pub(crate) fn item_requirements_from_modifiers(
    modifiers: &[NotModifier],
) -> (
    [Option<ThingItemRequirementMetadata>; ITEM_REQUIREMENT_SLOT_COUNT],
    u8,
) {
    let mut requirements = [None; ITEM_REQUIREMENT_SLOT_COUNT];
    let mut count = 0usize;
    for modifier in modifiers {
        if !(MOD_ITEM_REQUIREMENT_FIRST..=MOD_ITEM_REQUIREMENT_LAST)
            .contains(&modifier.modifier_type)
        {
            continue;
        }
        let offset = modifier.modifier_type - MOD_ITEM_REQUIREMENT_FIRST;
        let slot = (offset / 2) as u8;
        let field = offset % 2;
        if field == 0 {
            let requirement = ThingItemRequirementMetadata {
                slot,
                stat_id: not_modifier_payload_u32(modifier),
                value_bits: None,
            };
            if count < ITEM_REQUIREMENT_SLOT_COUNT {
                for index in (1..=count).rev() {
                    requirements[index] = requirements[index - 1];
                }
                count += 1;
            } else {
                for index in (1..ITEM_REQUIREMENT_SLOT_COUNT).rev() {
                    requirements[index] = requirements[index - 1];
                }
            }
            requirements[0] = Some(requirement);
        } else if let Some(requirement) = requirements[0].as_mut() {
            requirement.value_bits = Some(not_modifier_payload_u32(modifier));
        }
    }
    (requirements, count as u8)
}

pub(crate) fn item_effect_metadata_from_modifiers(
    modifiers: &[NotModifier],
) -> (
    [Option<ThingItemEffectMetadata>; ITEM_EFFECT_SLOT_COUNT],
    u8,
) {
    let mut effects = [None; ITEM_EFFECT_SLOT_COUNT];
    let mut count = 0usize;
    for modifier in modifiers {
        let modifier_type = modifier.modifier_type;
        if is_item_effect_name_modifier(modifier_type) {
            if count >= ITEM_EFFECT_SLOT_COUNT {
                continue;
            }
            let mut name = [0u8; 32];
            for (dst, src) in name
                .iter_mut()
                .take(31)
                .zip(modifier.payload_string.as_bytes().iter().copied())
            {
                *dst = src;
            }
            if name[0] != 0 {
                // An item holds, gives and saves first what its template lists last.
                effects.copy_within(..count, 1);
                effects[0] = Some(ThingItemEffectMetadata {
                    name,
                    level: -1,
                    value_bits: 0,
                    duration_ms: 0,
                });
                count += 1;
            }
            continue;
        }
        if !(0xa7..=0xcd).contains(&modifier_type) || count == 0 {
            continue;
        }
        let Some(effect) = effects[0].as_mut() else {
            continue;
        };
        match (modifier_type - 0xa6) % 4 {
            1 => effect.level = not_modifier_payload_u32(modifier) as i32,
            2 => effect.value_bits = not_modifier_payload_u32(modifier),
            3 => effect.duration_ms = not_modifier_payload_u32(modifier) as i32,
            _ => {}
        }
    }
    (effects, count as u8)
}

pub(crate) fn thing_template_metadata_from_templates(
    template_files: &[NotTemplateFile],
    template_name: &str,
) -> Result<Option<ThingTemplateMetadata>, DataError> {
    let Some(template) = find_not_template(template_files, template_name) else {
        return Ok(None);
    };
    let flattened = flatten_not_template_modifiers(template_files, template)?;
    let render_refs = crate::templates::render_refs_from_modifiers(&flattened);
    let thing_type = crate::templates::find_template_thing_type(&flattened);
    let (item_requirements, item_requirement_count) = item_requirements_from_modifiers(&flattened);
    let (item_effects, item_effect_count) = item_effect_metadata_from_modifiers(&flattened);
    let container_health = (thing_type == Some(8))
        .then(|| modifier_payload_i32_value(&flattened, MOD_CONTAINER_HEALTH).unwrap_or(0) as f32)
        .unwrap_or(0.0);
    let item_category = modifier_payload_u32_value(&flattened, MOD_ITEM_CATEGORY).unwrap_or(0);
    Ok(Some(ThingTemplateMetadata {
        actor_start: actor_start(thing_type, &flattened),
        actor_aura: modifier_payload_u32_value(&flattened, MOD_ACTOR_AURA).unwrap_or_default()
            as u8,
        actor_team: modifier_payload_i32_value(&flattened, MOD_ACTOR_TEAM)
            .map(|team| team.clamp(0, 19)),
        actor_clan: item_modifier_name(&flattened, MOD_ACTOR_CLAN),
        actor_walk_speed_bits: modifier_payload_u32_value(&flattened, MOD_ACTOR_WALK_SPEED)
            .unwrap_or_default(),
        actor_run_speed_bits: modifier_payload_u32_value(&flattened, MOD_ACTOR_RUN_SPEED)
            .unwrap_or_default(),
        actor_experience: modifier_payload_i32_value(&flattened, MOD_ACTOR_EXPERIENCE)
            .unwrap_or_default(),
        actor_head_model: item_modifier_name(&flattened, MOD_PLAYER_HEAD_MODEL),
        treasure_class: modifier_payload_u32_value(&flattened, MOD_TREASURE_CLASS)
            .unwrap_or_default(),
        drop_template: item_modifier_name(&flattened, MOD_DROP_TEMPLATE),
        remains_template: item_modifier_name(&flattened, MOD_REMAINS_TEMPLATE),
        thing_type,
        thing_flags: render_refs.thing_flags,
        script_class_name: item_modifier_name(&flattened, MOD_TEMPLATE_SCRIPT_CLASS),
        actor_cast_name: item_modifier_name(&flattened, MOD_ACTOR_CAST_NAME),
        display_name_key: item_modifier_name(&flattened, MOD_THING_DISPLAY_NAME),
        item_custom_name_key: item_modifier_name(&flattened, MOD_ITEM_CUSTOM_NAME),
        item_description_key: item_modifier_name(&flattened, MOD_ITEM_DESCRIPTION),
        item_equip_slot_mask: game_item_equip_slot_mask(item_category),
        item_icon_size_code: modifier_payload_u32_value(&flattened, MOD_ITEM_ICON_SIZE),
        item_icon_name: item_modifier_name(&flattened, MOD_ITEM_ICON_BITMAP),
        item_category,
        item_subtype: modifier_payload_u32_value(&flattened, MOD_ITEM_SUBTYPE).unwrap_or(0),
        item_flags: modifier_payload_u32_value(&flattened, MOD_ITEM_FLAGS).unwrap_or(0),
        item_charges: modifier_payload_u32_value(&flattened, MOD_ITEM_CHARGES).unwrap_or(0) as i32,
        item_value: modifier_payload_u32_value(&flattened, MOD_ITEM_VALUE).unwrap_or(0) as i32,
        item_sell_mask: modifier_payload_u32_value(&flattened, MOD_ITEM_SELL_MASK).unwrap_or(0),
        armor_mesh_name: item_modifier_name(&flattened, MOD_ARMOR_MESH_NAME),
        item_effects,
        item_effect_count,
        item_use_effect_name: item_modifier_name(&flattened, MOD_ITEM_USE_EFFECT),
        item_use_effect_level: modifier_payload_i32_value(&flattened, MOD_ITEM_USE_EFFECT_LEVEL)
            .unwrap_or(0)
            .clamp(0, 4),
        item_read_text_name: item_modifier_name(&flattened, MOD_ITEM_READ_TEXT),
        item_requirements,
        item_requirement_count,
        weapon_attack_flags: [
            modifier_payload_u32_value(&flattened, MOD_WEAPON_ATTACK0_FLAGS).unwrap_or(0),
            modifier_payload_u32_value(&flattened, MOD_WEAPON_ATTACK1_FLAGS).unwrap_or(0),
        ],
        actor_unarmed_weapon: if is_actor_render_thing_type(thing_type) {
            item_modifier_name(&flattened, MOD_ACTOR_DEFAULT_WEAPON)
        } else {
            [0; 32]
        },
        weapon_makes_overlay: weapon_makes_overlay(&flattened),
        actor_weapon_tag: false,
        move_type: modifier_payload_u32_value(&flattened, MOD_THING_MOVE_TYPE)
            .and_then(|value| i32::try_from(value).ok())
            .filter(|value| (0..=3).contains(value))
            .unwrap_or(0),
        collide_type: modifier_payload_u32_value(&flattened, MOD_THING_COLLIDE_TYPE)
            .and_then(|value| i32::try_from(value).ok())
            .filter(|value| (0..4).contains(value))
            .unwrap_or(0),
        collide_radius_bits: modifier_payload_u32_value(&flattened, MOD_THING_COLLIDE_RADIUS)
            .filter(|bits| f32::from_bits(*bits).is_finite() && f32::from_bits(*bits) >= 0.0)
            .unwrap_or(0),
        collide_height_bits: modifier_payload_u32_value(&flattened, MOD_THING_COLLIDE_HEIGHT)
            .filter(|bits| f32::from_bits(*bits).is_finite() && f32::from_bits(*bits) >= 0.0)
            .unwrap_or(0),
        proximity_radius_bits: modifier_payload_u32_value(&flattened, MOD_THING_PROXIMITY_RADIUS)
            .filter(|bits| f32::from_bits(*bits).is_finite() && f32::from_bits(*bits) >= 0.0)
            .unwrap_or(0),
        container_flags: i32::from(container_health > 0.0) << 1,
        container_health_bits: container_health.to_bits(),
        hit_sound_class: modifier_payload_i32_value(&flattened, MOD_THING_HIT_SOUND_CLASS)
            .unwrap_or(0),
        lifetime_ms: modifier_payload_u32_value(&flattened, MOD_THING_LIFETIME_MS).unwrap_or(0),
        appearance: modifier_payload_u32_value(&flattened, MOD_THING_APPEARANCE_INDEX).unwrap_or(0),
        gib_kind: modifier_payload_u32_value(&flattened, MOD_ACTOR_GIB_KIND).unwrap_or(0) as u8,
        linear_velocity_bits: modifier_payload_vec3_value(&flattened, MOD_THING_VELOCITY)
            .filter(|values| values.iter().all(|value| value.is_finite()))
            .unwrap_or([0.0; 3])
            .map(f32::to_bits),
        rotational_velocity_bits: modifier_payload_vec3_value(&flattened, 0x59)
            .filter(|values| values.iter().all(|value| value.is_finite()))
            .unwrap_or([0.0; 3])
            .map(f32::to_bits),
        projectile_flags: if thing_type == Some(THING_TYPE_PROJECTILE) {
            modifier_payload_u32_value(&flattened, MOD_PROJECTILE_FLAGS).unwrap_or(0)
        } else {
            0
        },
        projectile_damage: if thing_type == Some(THING_TYPE_PROJECTILE) {
            modifier_payload_i32_value(&flattened, MOD_PROJECTILE_DAMAGE).unwrap_or(10)
        } else {
            0
        },
        projectile_damage_type: if thing_type == Some(THING_TYPE_PROJECTILE) {
            modifier_payload_i32_value(&flattened, MOD_PROJECTILE_DAMAGE_TYPE).unwrap_or(0)
        } else {
            -1
        },
        projectile_max_distance_bits: if thing_type == Some(THING_TYPE_PROJECTILE) {
            modifier_payload_u32_value(&flattened, MOD_PROJECTILE_MAX_DISTANCE)
                .filter(|bits| f32::from_bits(*bits).is_finite() && f32::from_bits(*bits) >= 0.0)
                .unwrap_or(100.0f32.to_bits())
        } else {
            0
        },
    }))
}

pub fn replace_player_head_drawable_in_render_scene_plan_with_cache(
    provider: &AssetProvider,
    plan: &mut RenderScenePlan,
    cache: &mut RenderSceneBuildCache,
    player_guid: u32,
    model_name: &str,
) -> Result<bool, DataError> {
    let Some(instance_index) = plan
        .instances
        .iter()
        .position(|instance| instance.thing_guid == player_guid && instance.thing_type == Some(7))
    else {
        return Ok(false);
    };
    let instance = plan.instances[instance_index].clone();
    let Some(drawable_index) = instance
        .head_drawable_index
        .and_then(|index| usize::try_from(index).ok())
    else {
        return Ok(false);
    };
    let Some(previous) = plan.drawables.get(drawable_index).cloned() else {
        return Ok(false);
    };
    let Some(model) = load_nod_model(provider, model_name, &mut cache.nod_models) else {
        return Ok(false);
    };
    let replacement = build_scene_drawable(
        provider,
        cache,
        plan.level.as_ref(),
        previous.thing_index,
        previous.thing_guid,
        previous.template_name.clone(),
        previous.thing_type,
        previous.thing_flags,
        model_name,
        instance.head_motion_set_name.as_deref(),
        &model,
        previous.frame_position,
        previous.frame_aux_vector,
        &instance.sector_links,
        &[],
        previous.render_flags,
        None,
    )?;
    plan.drawables[drawable_index] = replacement;
    plan.instances[instance_index].head_model_name = Some(model_name.to_owned());
    Ok(true)
}

pub fn set_actor_no_item_armor_variant_in_render_scene_plan_with_cache(
    provider: &AssetProvider,
    plan: &mut RenderScenePlan,
    cache: &mut RenderSceneBuildCache,
    actor_guid: u32,
    armor_name: &str,
) -> Result<Vec<usize>, DataError> {
    let Some(instance_index) = plan.instances.iter().position(|instance| {
        instance.thing_guid == actor_guid && matches!(instance.thing_type, Some(0 | 7))
    }) else {
        return Ok(Vec::new());
    };
    let instance = plan.instances[instance_index].clone();
    let Some(base_model_name) = instance.model_name.clone() else {
        return Ok(Vec::new());
    };
    let Some(body_drawable_index) = instance
        .drawable_index
        .and_then(|index| usize::try_from(index).ok())
    else {
        return Ok(Vec::new());
    };

    let armor_name = armor_name.trim();
    let body_variant = if armor_name.is_empty() {
        None
    } else {
        Some(format!(
            "{}_{}",
            normalized_model_stem(&base_model_name),
            armor_name
        ))
    };
    let body_model_name = body_variant
        .as_deref()
        .filter(|candidate| {
            provider.exists(
                re_core::path::with_extension(candidate, ".nod"),
                AssetClass::Model,
            )
        })
        .unwrap_or(base_model_name.as_str());

    let Some(previous_body) = plan.drawables.get(body_drawable_index).cloned() else {
        return Ok(Vec::new());
    };
    let Some(body_model) = load_nod_model(provider, body_model_name, &mut cache.nod_models) else {
        return Ok(Vec::new());
    };
    let body_replacement = build_scene_drawable(
        provider,
        cache,
        plan.level.as_ref(),
        previous_body.thing_index,
        previous_body.thing_guid,
        previous_body.template_name.clone(),
        previous_body.thing_type,
        previous_body.thing_flags,
        body_model_name,
        instance.motion_set_name.as_deref(),
        &body_model,
        previous_body.frame_position,
        previous_body.frame_aux_vector,
        &instance.sector_links,
        &instance.surface_values,
        previous_body.render_flags,
        None,
    )?;
    plan.drawables[body_drawable_index] = body_replacement;

    let mut replaced_drawables = vec![body_drawable_index];
    if instance.thing_type == Some(7)
        && let Some(head_drawable_index) = instance
            .head_drawable_index
            .and_then(|index| usize::try_from(index).ok())
        && let Some(previous_head) = plan.drawables.get(head_drawable_index).cloned()
    {
        let base_head_model_name = instance.head_model_name.clone();
        let head_variant = (!armor_name.is_empty()).then(|| {
            format!(
                "{}_{}H",
                normalized_model_stem(&base_model_name),
                armor_name
            )
        });
        let head_model_name = head_variant
            .as_deref()
            .filter(|candidate| {
                provider.exists(
                    re_core::path::with_extension(candidate, ".nod"),
                    AssetClass::Model,
                )
            })
            .or(base_head_model_name.as_deref());
        if let Some(head_model_name) = head_model_name
            && let Some(head_model) =
                load_nod_model(provider, head_model_name, &mut cache.nod_models)
        {
            let head_replacement = build_scene_drawable(
                provider,
                cache,
                plan.level.as_ref(),
                previous_head.thing_index,
                previous_head.thing_guid,
                previous_head.template_name.clone(),
                previous_head.thing_type,
                previous_head.thing_flags,
                head_model_name,
                instance.head_motion_set_name.as_deref(),
                &head_model,
                previous_head.frame_position,
                previous_head.frame_aux_vector,
                &instance.sector_links,
                &[],
                previous_head.render_flags,
                None,
            )?;
            plan.drawables[head_drawable_index] = head_replacement;
            replaced_drawables.push(head_drawable_index);
        }
    }

    Ok(replaced_drawables)
}

pub fn append_template_instance_to_render_scene_plan_with_cache(
    provider: &AssetProvider,
    plan: &mut RenderScenePlan,
    cache: &mut RenderSceneBuildCache,
    thing_index: usize,
    thing_guid: u32,
    template_name: &str,
    frame_position: [f32; 3],
    frame_aux_vector: [f32; 3],
) -> Result<bool, DataError> {
    let template_files = cache.template_files(provider)?;
    let Some(template) = find_not_template(&template_files, template_name) else {
        return Ok(false);
    };
    let flattened = flatten_not_template_modifiers(&template_files, template)?;
    let render_refs = crate::templates::render_refs_from_modifiers(&flattened);
    let thing_type = crate::templates::find_template_thing_type(&flattened);
    let metadata =
        thing_template_metadata_from_templates(&template_files, template_name)?.unwrap_or_default();
    let model_name = render_refs
        .has_model_ref
        .then(|| render_refs.model_name.clone());
    let motion_set_name = render_refs
        .has_motion_set_ref
        .then(|| render_refs.motion_set_name.clone());
    // A thing spawned at runtime has no authored sector links; place it by position so it
    // takes its sector's light, and give it the local lights a scene thing there would get.
    let sector_links = plan
        .level
        .as_ref()
        .and_then(|level| {
            crate::containing_sector_index(&level.sector_topology, frame_position, None)
        })
        .into_iter()
        .collect::<Vec<_>>();
    let drawable_index = if let Some(model_name) = model_name.as_deref() {
        let Some(model) = load_nod_model(provider, model_name, &mut cache.nod_models) else {
            return Ok(false);
        };
        let drawable = build_scene_drawable(
            provider,
            cache,
            plan.level.as_ref(),
            thing_index,
            thing_guid,
            Some(template.name.clone()),
            thing_type,
            metadata.thing_flags,
            model_name,
            motion_set_name.as_deref(),
            &model,
            Some(frame_position),
            Some(frame_aux_vector),
            &sector_links,
            &[],
            render_refs.render_flags,
            None,
        )?;
        let next = checked_u32(plan.drawables.len(), "drawable index")?;
        plan.drawables.push(drawable);
        let first_new = plan.drawables.len() - 1;
        crate::render_scene::lighting::apply_local_lights_to_drawables(
            &mut plan.drawables[first_new..],
            &plan.local_lights,
        );
        Some(next)
    } else {
        None
    };
    // A player's head is a model of its own, for the bar to show.
    let head_model_name = (thing_type == Some(7) && render_refs.has_head_model_ref)
        .then(|| render_refs.head_model_name.clone());
    let head_motion_set_name = render_refs
        .has_head_motion_set_ref
        .then(|| render_refs.head_motion_set_name.clone());
    let head_model = head_model_name
        .as_deref()
        .filter(|_| drawable_index.is_some())
        .and_then(|name| Some((name, load_nod_model(provider, name, &mut cache.nod_models)?)));
    let head_drawable_index = if let Some((name, model)) = head_model {
        let head = build_scene_drawable(
            provider,
            cache,
            plan.level.as_ref(),
            thing_index,
            thing_guid,
            Some(format!(
                "{}{}",
                template.name,
                crate::render_scene::HEAD_TEMPLATE_SUFFIX
            )),
            thing_type,
            metadata.thing_flags,
            name,
            head_motion_set_name.as_deref(),
            &model,
            Some(frame_position),
            Some(frame_aux_vector),
            &sector_links,
            &[],
            render_refs.render_flags,
            None,
        )?;
        let next = checked_u32(plan.drawables.len(), "head drawable index")?;
        plan.drawables.push(head);
        Some(next)
    } else {
        None
    };
    let model_materials = model_name
        .as_deref()
        .and_then(|name| {
            crate::templates::load_render_model_info(provider, name, &mut cache.model_infos)
        })
        .map(|model| model.materials)
        .unwrap_or_default();
    plan.instances.push(RenderSceneInstance {
        made_first: actor_made_first(&template_files, thing_type, Some(&flattened)),
        weapon_overlay: actor_weapon_makes_overlay(
            provider,
            cache,
            &template_files,
            thing_type,
            Some(&flattened),
        ),
        thing_index,
        thing_guid,
        template_name: Some(template.name.clone()),
        actor_npc_reference: modifier_payload_string(&flattened, MOD_ACTOR_NPC_REFERENCE),
        display_name_key: modifier_payload_string(&flattened, MOD_THING_DISPLAY_NAME),
        thing_type,
        thing_flags: metadata.thing_flags,
        collide_type: metadata.collide_type,
        collide_radius_bits: metadata.collide_radius_bits,
        collide_height_bits: metadata.collide_height_bits,
        proximity_radius_bits: metadata.proximity_radius_bits,
        container_flags: metadata.container_flags,
        container_health_bits: metadata.container_health_bits,
        treasure_class: None,
        actor_health_bits: None,
        actor_max_health_bits: None,
        actor_walk_speed_bits: None,
        actor_run_speed_bits: None,
        actor_base_stat_bits: Vec::new(),
        actor_soak_bits: [0; 10],
        actor_archetype: None,
        actor_flags: None,
        actor_experience: None,
        model_name,
        model_loaded: drawable_index.is_some(),
        model_materials,
        head_model_name,
        head_motion_set_name,
        head_drawable_index,
        embedded_static_materials: Vec::new(),
        motion_set_name,
        drawable_index,
        render_flags_defined: render_refs.has_render_flags,
        model_flags_defined: render_refs.has_model_flags,
        frame_count: 1,
        first_frame_position: Some(frame_position),
        first_frame_aux_vector: Some(frame_aux_vector),
        sector_links,
        surface_values: Vec::new(),
    });
    Ok(true)
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ActorEquipmentSelection {
    pub(crate) current_weapon_template: Option<String>,
    pub(crate) visible_armor_suffix: Option<String>,
    pub(crate) secondary_armor_template: Option<String>,
    pub(crate) utility_item_template: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct NpcStartingItem {
    pub(crate) template_name: String,
    pub(crate) slot_name: String,
}

pub(crate) fn build_actor_equipment_selection(
    template_files: &[NotTemplateFile],
    thing_type: Option<u32>,
    actor_modifiers: Option<&[NotModifier]>,
    npc_items: &[NpcStartingItem],
) -> Result<ActorEquipmentSelection, DataError> {
    if !is_actor_render_thing_type(thing_type) {
        return Ok(ActorEquipmentSelection::default());
    }
    let Some(actor_modifiers) = actor_modifiers else {
        return Ok(ActorEquipmentSelection::default());
    };

    let mut selection = ActorEquipmentSelection {
        current_weapon_template: modifier_payload_string(actor_modifiers, MOD_ACTOR_DEFAULT_WEAPON),
        ..ActorEquipmentSelection::default()
    };

    let mut current_weapon_blocks_offhand = false;
    for npc_item in npc_items {
        apply_npc_starting_item_to_equipment(
            template_files,
            &npc_item,
            &mut selection,
            &mut current_weapon_blocks_offhand,
        )?;
    }
    Ok(selection)
}

/// Whether a weapon makes a thing of its overlay template, such as a trail, when it becomes its
/// wearer's weapon: its first attack mode says so and it names the template.
pub(crate) fn weapon_makes_overlay(modifiers: &[NotModifier]) -> bool {
    crate::templates::find_template_thing_type(modifiers) == Some(THING_TYPE_WEAPON)
        && weapon_attack_flags_for_mode(modifiers, 0) & WEAPON_FLAG_MAKES_OVERLAY != 0
        && modifier_payload_string(modifiers, MOD_WEAPON_OVERLAY_TEMPLATE).is_some()
}

/// What an actor's template makes before the actor: the weapon it fights with unarmed.
pub(crate) fn actor_made_first(
    template_files: &[NotTemplateFile],
    thing_type: Option<u32>,
    actor_modifiers: Option<&[NotModifier]>,
) -> Vec<crate::templates::MadeFirst> {
    let unarmed = is_actor_render_thing_type(thing_type)
        && actor_modifiers
            .and_then(|modifiers| modifier_payload_string(modifiers, MOD_ACTOR_DEFAULT_WEAPON))
            .is_some_and(|name| find_not_template(template_files, &name).is_some());
    if unarmed {
        vec![crate::templates::MadeFirst::UnarmedWeapon]
    } else {
        Vec::new()
    }
}

/// Whether an actor of the template moves with a weapon tag: an overlay of its weapon, such as
/// a trail, is made only there.
pub(crate) fn actor_has_weapon_tag(
    provider: &AssetProvider,
    cache: &mut RenderSceneBuildCache,
    actor_modifiers: &[NotModifier],
) -> bool {
    let refs = crate::templates::render_refs_from_modifiers(actor_modifiers);
    refs.has_motion_set_ref
        && crate::render_scene::animation::load_motion_set(provider, &refs.motion_set_name, cache)
            .is_some_and(|motion_set| {
                motion_set.tags.iter().any(|tag| {
                    crate::render_scene::animation::motion_tag_id(&tag.name)
                        == Some(crate::render_scene::animation::WEAPON_OVERLAY_MOTION_TAG)
                })
            })
}

/// Whether the weapon an actor's template gives it to fight with when it holds none makes an
/// overlay thing, such as a trail, when the actor takes it up: the weapon names one and the
/// actor moves with a weapon tag.
pub(crate) fn actor_weapon_makes_overlay(
    provider: &AssetProvider,
    cache: &mut RenderSceneBuildCache,
    template_files: &[NotTemplateFile],
    thing_type: Option<u32>,
    actor_modifiers: Option<&[NotModifier]>,
) -> bool {
    is_actor_render_thing_type(thing_type)
        && actor_modifiers.is_some_and(|modifiers| actor_has_weapon_tag(provider, cache, modifiers))
        && actor_modifiers
            .and_then(|modifiers| modifier_payload_string(modifiers, MOD_ACTOR_DEFAULT_WEAPON))
            .and_then(|name| find_not_template(template_files, &name))
            .and_then(|template| flatten_not_template_modifiers(template_files, template).ok())
            .is_some_and(|modifiers| weapon_makes_overlay(&modifiers))
}

pub(crate) fn load_actor_starting_items(
    provider: &AssetProvider,
    thing_type: Option<u32>,
    actor_modifiers: Option<&[NotModifier]>,
) -> Vec<NpcStartingItem> {
    // Only a player reads the items it starts with, from its profile.
    if thing_type != Some(THING_TYPE_PLAYER) {
        return Vec::new();
    }
    let Some(profile_name) = actor_modifiers
        .and_then(|modifiers| modifier_payload_string(modifiers, MOD_PLAYER_PROFILE))
    else {
        return Vec::new();
    };
    provider
        .open(
            re_core::path::with_extension(&profile_name, ".npc"),
            AssetClass::Misc,
        )
        .ok()
        .map(|blob| re_formats::parse_npc(&blob.bytes))
        .unwrap_or_default()
        .items
        .iter()
        .map(|item| NpcStartingItem {
            template_name: item.template_name.clone(),
            slot_name: item.slot_name.clone(),
        })
        .collect()
}

/// Makes the plans of the items an actor's profile lists, in order, and says what each line
/// made: every line makes its item at once, and a weapon put on with an overlay, such as a
/// trail, makes it as it is put on, when the actor moves with a weapon tag. An item's index is
/// where its plan went in `out`.
pub(crate) fn append_profile_starting_items(
    template_files: &[NotTemplateFile],
    actor_guid: u32,
    actor_weapon_tag: bool,
    npc_items: &[NpcStartingItem],
    out: &mut Vec<RenderSceneStartingItemPlan>,
) -> Result<Vec<crate::templates::MadeFirst>, DataError> {
    let mut made_first = Vec::new();
    for npc_item in npc_items {
        let Some(item_template) = find_not_template(template_files, &npc_item.template_name) else {
            continue;
        };
        let kept = out.len();
        append_actor_starting_item_plans(
            template_files,
            actor_guid,
            std::slice::from_ref(npc_item),
            out,
        )?;
        let made = out.len() > kept;
        made_first.push(crate::templates::MadeFirst::Item(made.then_some(kept)));
        if made && actor_weapon_tag && npc_item.slot_name.eq_ignore_ascii_case("equip") {
            let modifiers = flatten_not_template_modifiers(template_files, item_template)?;
            if weapon_makes_overlay(&modifiers) {
                made_first.push(crate::templates::MadeFirst::Overlay);
            }
        }
    }
    Ok(made_first)
}

pub(crate) fn append_actor_starting_item_plans(
    template_files: &[NotTemplateFile],
    actor_guid: u32,
    npc_items: &[NpcStartingItem],
    out: &mut Vec<RenderSceneStartingItemPlan>,
) -> Result<(), DataError> {
    for npc_item in npc_items {
        let Some(template) = find_not_template(template_files, &npc_item.template_name) else {
            continue;
        };
        let modifiers = flatten_not_template_modifiers(template_files, template)?;
        let (requirements, requirement_count) = item_requirements_from_modifiers(&modifiers);
        let item_category = modifier_payload_u32_value(&modifiers, MOD_ITEM_CATEGORY).unwrap_or(0);
        let equip_slot_mask = game_item_equip_slot_mask(item_category);
        let slot_code = starting_item_slot_code(&npc_item.slot_name, equip_slot_mask);
        if npc_item.slot_name.eq_ignore_ascii_case("equip") && slot_code == 0 {
            continue;
        }
        let item_flags = starting_item_flags(
            &npc_item.slot_name,
            modifier_payload_u32_value(&modifiers, MOD_ITEM_FLAGS).unwrap_or(0),
        );
        out.push(RenderSceneStartingItemPlan {
            actor_guid,
            guid: None,
            template_name: template.name.clone(),
            slot_name: npc_item.slot_name.clone(),
            slot_code,
            equip_slot_mask,
            icon_size_code: modifier_payload_u32_value(&modifiers, MOD_ITEM_ICON_SIZE),
            weapon_attack_flags: [
                weapon_attack_flags_for_mode(&modifiers, 0),
                weapon_attack_flags_for_mode(&modifiers, 1),
            ],
            thing_type: modifier_payload_u32_value(&modifiers, MOD_THING_TYPE),
            item_category,
            item_subtype: modifier_payload_u32_value(&modifiers, MOD_ITEM_SUBTYPE).unwrap_or(0),
            item_flags,
            charges: modifier_payload_u32_value(&modifiers, MOD_ITEM_CHARGES).unwrap_or(0) as i32,
            item_value: modifier_payload_u32_value(&modifiers, MOD_ITEM_VALUE).unwrap_or(0) as i32,
            item_sell_mask: modifier_payload_u32_value(&modifiers, MOD_ITEM_SELL_MASK).unwrap_or(0),
            use_effect_name: modifier_payload_string(&modifiers, MOD_ITEM_USE_EFFECT),
            use_effect_level: modifier_payload_i32_value(&modifiers, MOD_ITEM_USE_EFFECT_LEVEL)
                .unwrap_or(0)
                .clamp(0, 4),
            read_text_name: modifier_payload_string(&modifiers, MOD_ITEM_READ_TEXT),
            requirements,
            requirement_count,
            effects: item_effects_from_modifiers(&modifiers),
            grid_cell: None,
        });
    }
    Ok(())
}

pub(crate) fn starting_item_slot_code(slot_name: &str, equip_slot_mask: u32) -> u32 {
    if slot_name.eq_ignore_ascii_case("main") {
        return 0x400;
    }
    if slot_name.eq_ignore_ascii_case("belt") {
        return 0x200;
    }
    if slot_name.eq_ignore_ascii_case("equip") {
        for bit in 0..9 {
            let slot = 1u32 << bit;
            if equip_slot_mask & slot != 0 {
                return slot;
            }
        }
    }
    0
}

pub(crate) fn game_item_equip_slot_mask(item_type: u32) -> u32 {
    // ITEM_TYPE (modifier 0x14) seeds the inventory compatibility mask. The
    // player profile parser then scans the low nine bits for `equip`.
    match item_type {
        0 | 9 | 11 | 12 | 13 => 0x4400,
        1 => 0x4408,
        2 => 0x4401,
        3 | 10 => 0x4410,
        4 => 0x4580,
        5 => 0x4402,
        6 => 0x4460,
        7 => 0x4c00,
        8 => 0x4404,
        _ => 0,
    }
}

pub(crate) fn starting_item_flags(slot_name: &str, item_flags: u32) -> u32 {
    if slot_name.eq_ignore_ascii_case("equip") {
        item_flags | 0x0020_0000
    } else {
        item_flags
    }
}

pub(crate) fn item_effects_from_modifiers(
    modifiers: &[NotModifier],
) -> Vec<RenderSceneStartingItemEffectPlan> {
    let mut effects = Vec::new();
    for modifier in modifiers {
        let modifier_type = modifier.modifier_type;
        if is_item_effect_name_modifier(modifier_type) {
            let name = modifier.payload_string.trim_end_matches('\0').trim();
            if !name.is_empty() {
                // As for [`item_effect_metadata_from_modifiers`].
                let effect = RenderSceneStartingItemEffectPlan {
                    name: name.to_owned(),
                    level: -1,
                    value_bits: 0,
                    duration_ms: 0,
                };
                effects.insert(0, effect);
            }
            continue;
        }
        if !(0xa7..=0xcd).contains(&modifier_type) {
            continue;
        }
        let Some(effect) = effects.first_mut() else {
            continue;
        };
        match (modifier_type - 0xa6) % 4 {
            1 => effect.level = not_modifier_payload_u32(modifier) as i32,
            2 => effect.value_bits = not_modifier_payload_u32(modifier),
            3 => effect.duration_ms = not_modifier_payload_u32(modifier) as i32,
            _ => {}
        }
    }
    effects
}

pub(crate) fn apply_npc_starting_item_to_equipment(
    template_files: &[NotTemplateFile],
    npc_item: &NpcStartingItem,
    selection: &mut ActorEquipmentSelection,
    current_weapon_blocks_offhand: &mut bool,
) -> Result<(), DataError> {
    let Some(template) = find_not_template(template_files, &npc_item.template_name) else {
        return Ok(());
    };
    let modifiers = flatten_not_template_modifiers(template_files, template)?;
    let thing_type = modifier_payload_u32_value(&modifiers, MOD_THING_TYPE);
    let item_category = modifier_payload_u32_value(&modifiers, MOD_ITEM_CATEGORY);
    let item_flags = modifier_payload_u32_value(&modifiers, MOD_ITEM_FLAGS).unwrap_or(0);

    match thing_type {
        Some(THING_TYPE_WEAPON) => {
            selection.current_weapon_template = Some(template.name.clone());
            *current_weapon_blocks_offhand =
                (item_flags & INVENTORY_ITEM_FLAG_TWO_HANDED_OR_BLOCKING) != 0;
        }
        Some(6) => {
            if item_category == Some(ITEM_CATEGORY_SECONDARY_ARMOR) {
                selection.secondary_armor_template = Some(template.name.clone());
            } else if item_category == Some(ITEM_CATEGORY_VISIBLE_ARMOR)
                && let Some(suffix) = modifier_payload_string(&modifiers, MOD_ARMOR_MESH_NAME)
            {
                selection.visible_armor_suffix = Some(suffix);
            }
        }
        _ if item_category == Some(ITEM_CATEGORY_UTILITY) && !*current_weapon_blocks_offhand => {
            selection.utility_item_template = Some(template.name.clone());
        }
        _ => {}
    }
    Ok(())
}

/// How the AI class an actor's template names has it behave.
pub(crate) fn actor_ai_plan(
    provider: &AssetProvider,
    cache: &mut RenderSceneBuildCache,
    thing_index: usize,
    thing_guid: u32,
    actor_template_name: Option<String>,
    thing_type: Option<u32>,
    actor_modifiers: Option<&[NotModifier]>,
) -> Option<RenderSceneActorAiPlan> {
    if !is_actor_render_thing_type(thing_type) {
        return None;
    }
    let actor_modifiers = actor_modifiers?;
    let ai_class_name = modifier_payload_string(actor_modifiers, MOD_ACTOR_AI_CLASS)?;
    let ai_class = cache.ai_class(provider, &ai_class_name)?;
    Some(RenderSceneActorAiPlan {
        thing_index,
        thing_guid,
        actor_template_name,
        thing_type,
        ai_class_name: ai_class.name,
        behavior_class: ai_class.behavior_class,
        interest_num: ai_class.interest_num,
        wander_radius_bits: ai_class.wander_radius.to_bits(),
        walk_speed_bits: modifier_payload_u32_value(actor_modifiers, MOD_ACTOR_WALK_SPEED),
        run_speed_bits: modifier_payload_u32_value(actor_modifiers, MOD_ACTOR_RUN_SPEED),
        team: modifier_payload_u32_value(actor_modifiers, MOD_ACTOR_TEAM).map(|value| value as i32),
        attack_type: ai_class.attack_type,
        attack_flags: ai_class.attack_flags,
        attack_rate_ms: ai_class.attack_rate_ms,
        attack_alt_probability_bits: ai_class.attack_alt_probability.to_bits(),
        move_type: ai_class.move_type,
        move_flags: ai_class.move_flags,
        move_rate_ms: ai_class.move_rate_ms,
        move_distance_bits: ai_class.move_distance.to_bits(),
        chase_rate_ms: ai_class.chase_rate_ms,
        chase_distance_bits: ai_class.chase_distance.to_bits(),
        search_style: ai_class.search_style,
        search_distance_bits: ai_class.search_distance.to_bits(),
        search_rate_ms: ai_class.search_rate_ms,
        break_distance_bits: ai_class.break_distance.to_bits(),
        very_low_health_percent_bits: ai_class.very_low_health_percent.to_bits(),
        low_health_percent_bits: ai_class.low_health_percent.to_bits(),
        high_damage_percent_bits: ai_class.high_damage_percent.to_bits(),
        low_blood_percent_bits: ai_class.low_blood_percent.to_bits(),
        discipline_heal_rate_ms: ai_class.discipline_heal_rate_ms,
        item_heal_rate_ms: ai_class.item_heal_rate_ms,
        item_blood_rate_ms: ai_class.item_blood_rate_ms,
        feed_duration_ms: ai_class.feed_duration_ms,
        wakeup_delay_ms: ai_class.wakeup_delay_ms,
        discipline_buff_rate_ms: ai_class.discipline_buff_rate_ms,
        discipline_buff_percent_bits: ai_class.discipline_buff_percent.to_bits(),
        discipline_damage_rate_ms: ai_class.discipline_damage_rate_ms,
        discipline_damage_percent_bits: ai_class.discipline_damage_percent.to_bits(),
        discipline_feed_rate_ms: ai_class.discipline_feed_rate_ms,
        discipline_feed_percent_bits: ai_class.discipline_feed_percent.to_bits(),
        disciplines: ai_class
            .disciplines
            .iter()
            .map(|discipline| (discipline.discipline_name.clone(), discipline.level))
            .collect(),
        mind_flags: ai_class.mind_flags,
    })
}

/// The health, and the most of it, an actor has when its template does not say.
const ACTOR_DEFAULT_HEALTH: f32 = 100.0;
/// Every stat an actor has when its template does not say.
const ACTOR_DEFAULT_STAT: f32 = 20.0;
/// The experience for killing an actor whose template does not say.
pub const ACTOR_DEFAULT_EXPERIENCE: i32 = 100;

/// What an actor of the template starts with, for actors and players only.
pub(crate) fn actor_start(
    thing_type: Option<u32>,
    modifiers: &[NotModifier],
) -> Option<ActorStart> {
    if !is_actor_render_thing_type(thing_type) {
        return None;
    }
    let modifiers = Some(modifiers);
    let health = |modifier| {
        actor_stat_bits(thing_type, modifiers, modifier)
            .unwrap_or_else(|| ACTOR_DEFAULT_HEALTH.to_bits())
    };
    let mut stat_bits = [ACTOR_DEFAULT_STAT.to_bits(); ACTOR_STAT_COUNT];
    for (stat, bits) in actor_base_stat_bits(thing_type, modifiers) {
        stat_bits[stat as usize] = bits;
    }
    Some(ActorStart {
        health_bits: health(MOD_ACTOR_HEALTH),
        max_health_bits: health(MOD_ACTOR_MAX_HEALTH),
        stat_bits,
        soak_bits: actor_soak_bits(thing_type, modifiers),
        archetype: actor_archetype(thing_type, modifiers).unwrap_or(0),
        flags: actor_start_flags(thing_type, modifiers).unwrap_or(0),
        experience: actor_experience_value(thing_type, modifiers)
            .unwrap_or(ACTOR_DEFAULT_EXPERIENCE),
    })
}

pub(crate) fn actor_stat_bits(
    thing_type: Option<u32>,
    actor_modifiers: Option<&[NotModifier]>,
    modifier_type: u32,
) -> Option<u32> {
    if !is_actor_render_thing_type(thing_type) {
        return None;
    }
    let value = modifier_payload_u32_value(actor_modifiers?, modifier_type)? as f32;
    (value.is_finite() && value > 0.0).then_some(value.to_bits())
}

/// Lays a player profile's stat and soak lines over the template's: each stat is held between
/// the line's min and max, except blood and mana, which only keep to their min and to the pool
/// read before them.
pub(crate) fn apply_player_profile_stats(
    profile: &re_formats::PlayerProfile,
    base_stat_bits: &mut Vec<(i32, u32)>,
    soak_bits: &mut [u32; 10],
) {
    let mut stats = base_stat_bits
        .iter()
        .map(|&(stat, bits)| (stat, f32::from_bits(bits)))
        .collect::<BTreeMap<_, _>>();
    for line in &profile.stats {
        let value = match line.stat {
            6 | 17 => {
                let pool_stat = if line.stat == 6 { 16 } else { 18 };
                let pool = stats.get(&pool_stat).copied().unwrap_or(0.0);
                if line.current < line.min {
                    line.min
                } else {
                    line.current.min(pool)
                }
            }
            _ if line.current < line.min => line.min,
            _ if line.max < line.current => line.max,
            _ => line.current,
        };
        stats.insert(line.stat, value);
    }
    *base_stat_bits = stats
        .into_iter()
        .map(|(stat, value)| (stat, value.to_bits()))
        .collect();
    for &(index, value) in &profile.soaks {
        if let Some(slot) = soak_bits.get_mut(index) {
            *slot = value.to_bits();
        }
    }
}

/// The flags an actor starts with, for actors and players only.
pub(crate) fn actor_start_flags(
    thing_type: Option<u32>,
    actor_modifiers: Option<&[NotModifier]>,
) -> Option<i32> {
    if !is_actor_render_thing_type(thing_type) {
        return None;
    }
    modifier_payload_u32_value(actor_modifiers?, MOD_ACTOR_FLAGS).map(|flags| flags as i32)
}

/// The experience killing the actor is worth, for actors and players only.
pub(crate) fn actor_experience_value(
    thing_type: Option<u32>,
    actor_modifiers: Option<&[NotModifier]>,
) -> Option<i32> {
    if !is_actor_render_thing_type(thing_type) {
        return None;
    }
    modifier_payload_u32_value(actor_modifiers?, MOD_ACTOR_EXPERIENCE).map(|value| value as i32)
}

pub(crate) fn actor_archetype(
    thing_type: Option<u32>,
    actor_modifiers: Option<&[NotModifier]>,
) -> Option<u8> {
    if !is_actor_render_thing_type(thing_type) {
        return None;
    }
    // An actor is a vampire unless its template says otherwise.
    let value = modifier_payload_u32_value(actor_modifiers?, MOD_ACTOR_ARCHETYPE).unwrap_or(0);
    Some((value & 0xff) as u8)
}

/// The actor's `modifier` speed, for actors and players only.
pub(crate) fn actor_move_speed_bits(
    thing_type: Option<u32>,
    modifiers: Option<&[NotModifier]>,
    modifier: u32,
) -> Option<u32> {
    if !is_actor_render_thing_type(thing_type) {
        return None;
    }
    modifier_payload_u32_value(modifiers?, modifier)
        .filter(|bits| f32::from_bits(*bits).is_finite() && f32::from_bits(*bits) > 0.0)
}

pub(crate) fn actor_max_health_bits(
    thing_type: Option<u32>,
    actor_modifiers: Option<&[NotModifier]>,
) -> Option<u32> {
    actor_stat_bits(thing_type, actor_modifiers, MOD_ACTOR_MAX_HEALTH)
}

pub(crate) fn actor_base_stat_bits(
    thing_type: Option<u32>,
    actor_modifiers: Option<&[NotModifier]>,
) -> Vec<(i32, u32)> {
    if !is_actor_render_thing_type(thing_type) {
        return Vec::new();
    }
    let Some(actor_modifiers) = actor_modifiers else {
        return Vec::new();
    };
    (0..ACTOR_STAT_COUNT as i32)
        .map(|stat| {
            let modifier_type = match stat {
                0..=10 => MOD_ACTOR_BASE_STAT_START + stat as u32,
                11..=15 => 0x8e + stat as u32 - 11,
                16 => 0x93,
                17 => 0x1f,
                _ => 0x20,
            };
            let bits = modifier_payload_u32_value(actor_modifiers, modifier_type)
                .filter(|&bits| f32::from_bits(bits).is_finite())
                .unwrap_or_else(|| ACTOR_DEFAULT_STAT.to_bits());
            (stat, bits)
        })
        .collect()
}

pub(crate) fn actor_soak_bits(
    thing_type: Option<u32>,
    actor_modifiers: Option<&[NotModifier]>,
) -> [u32; 10] {
    if !matches!(thing_type, Some(THING_TYPE_ACTOR | THING_TYPE_PLAYER)) {
        return [0; 10];
    }
    let Some(modifiers) = actor_modifiers else {
        return [0; 10];
    };
    std::array::from_fn(|index| {
        modifier_payload_u32_value(modifiers, MOD_ACTOR_SOAK_START + index as u32).unwrap_or(0)
    })
}

pub(crate) fn append_actor_weapon_fx_plan(
    template_files: &[NotTemplateFile],
    thing_index: usize,
    thing_guid: u32,
    actor_template_name: Option<String>,
    thing_type: Option<u32>,
    frame_position: Option<[f32; 3]>,
    actor_equipment: &ActorEquipmentSelection,
    weapon_fx: &mut Vec<RenderSceneWeaponFxPlan>,
) -> Result<(), DataError> {
    if !is_actor_render_thing_type(thing_type) || frame_position.is_none() {
        return Ok(());
    }
    let Some(weapon_template_name) = actor_equipment.current_weapon_template.as_deref() else {
        return Ok(());
    };
    let Some(plan) = build_weapon_fx_plan_for_actor(
        template_files,
        thing_index,
        thing_guid,
        actor_template_name,
        weapon_template_name,
    )?
    else {
        return Ok(());
    };
    weapon_fx.push(plan);
    Ok(())
}

pub(crate) fn build_weapon_fx_plan_for_actor(
    template_files: &[NotTemplateFile],
    thing_index: usize,
    thing_guid: u32,
    actor_template_name: Option<String>,
    weapon_template_name: &str,
) -> Result<Option<RenderSceneWeaponFxPlan>, DataError> {
    let Some(weapon_template) = find_not_template(template_files, weapon_template_name) else {
        return Ok(None);
    };
    let weapon_modifiers = flatten_not_template_modifiers(template_files, weapon_template)?;
    if modifier_payload_u32_value(&weapon_modifiers, MOD_THING_TYPE) != Some(THING_TYPE_WEAPON) {
        return Ok(None);
    }
    let Some(overlay_template_name) =
        modifier_payload_string(&weapon_modifiers, MOD_WEAPON_OVERLAY_TEMPLATE)
    else {
        return Ok(None);
    };
    let (overlay_thing_type, emitter_name) =
        weapon_fx_overlay_template_info(template_files, &overlay_template_name)?;

    let attack_mode = weapon_attack_mode_from_modifiers(&weapon_modifiers);
    let attack_flags = weapon_attack_flags_for_mode(&weapon_modifiers, attack_mode);
    Ok(Some(RenderSceneWeaponFxPlan {
        thing_index,
        thing_guid,
        actor_template_name,
        weapon_template_name: weapon_template.name.clone(),
        overlay_template_name,
        overlay_thing_type,
        emitter_name,
        attack_mode,
        attack_flags,
        attach_enabled: (attack_flags & WEAPON_ATTACK_FLAG_ATTACH_OVERLAY) != 0,
        motion_tag: WEAPON_OVERLAY_MOTION_TAG,
        attachment_flags: WEAPON_OVERLAY_ATTACHMENT_FLAGS,
        trail_line: weapon_trail_line(&weapon_modifiers),
    }))
}

/// The two ends of the line that draws a weapon's trail, in the frame of the hand's bone.
fn weapon_trail_line(modifiers: &[NotModifier]) -> [[f32; 3]; 2] {
    [MOD_WEAPON_TRAIL_START, MOD_WEAPON_TRAIL_END]
        .map(|modifier| modifier_payload_vec3_value(modifiers, modifier).unwrap_or([0.0; 3]))
}

/// The trail a weapon draws in the air as it is swung.
#[derive(Debug, Clone, PartialEq)]
pub struct WeaponTrail {
    pub overlay_template_name: String,
    /// The two ends of the line along the blade, in the frame of the hand's bone.
    pub line: [[f32; 3]; 2],
}

pub(crate) fn weapon_trail(
    template_files: &[NotTemplateFile],
    weapon_template_name: &str,
) -> Result<Option<WeaponTrail>, DataError> {
    let Some(plan) =
        build_weapon_fx_plan_for_actor(template_files, 0, 0, None, weapon_template_name)?
    else {
        return Ok(None);
    };
    Ok(plan.attach_enabled.then_some(WeaponTrail {
        overlay_template_name: plan.overlay_template_name,
        line: plan.trail_line,
    }))
}

pub(crate) fn weapon_fx_overlay_template_info(
    template_files: &[NotTemplateFile],
    overlay_template_name: &str,
) -> Result<(Option<u32>, Option<String>), DataError> {
    let Some(template) = find_not_template(template_files, overlay_template_name) else {
        return Ok((None, None));
    };
    let modifiers = flatten_not_template_modifiers(template_files, template)?;
    Ok((
        modifier_payload_u32_value(&modifiers, MOD_THING_TYPE),
        modifier_payload_string(&modifiers, MOD_PARTICLE_EMITTER_NAME),
    ))
}

pub(crate) fn append_actor_equipment_drawables(
    provider: &AssetProvider,
    cache: &mut RenderSceneBuildCache,
    template_files: &[NotTemplateFile],
    level: Option<&RenderLevelPlan>,
    thing_index: usize,
    thing_guid: u32,
    actor_template_name: Option<String>,
    thing_type: Option<u32>,
    actor_modifiers: Option<&[NotModifier]>,
    actor_equipment: &ActorEquipmentSelection,
    actor_refs: &crate::templates::RenderTemplateRefs,
    frame_position: Option<[f32; 3]>,
    frame_aux_vector: Option<[f32; 3]>,
    sector_links: &[u32],
    material_refs: &mut BTreeMap<String, RenderMaterialBinding>,
    unique_models: &mut BTreeSet<String>,
    drawables: &mut Vec<RenderSceneDrawable>,
) -> Result<usize, DataError> {
    if !is_actor_render_thing_type(thing_type)
        || !actor_refs.has_model_ref
        || frame_position.is_none()
    {
        return Ok(0);
    }

    if actor_modifiers.is_none() {
        return Ok(0);
    }
    let motion_set_name = actor_refs
        .has_motion_set_ref
        .then(|| actor_refs.motion_set_name.as_str());
    let mut failures = 0usize;

    if let Some(current_weapon_template) = actor_equipment.current_weapon_template.as_deref()
        && let Some((weapon_model_name, weapon_model)) = resolve_actor_weapon_model(
            provider,
            cache,
            template_files,
            &actor_refs.model_name,
            current_weapon_template,
            actor_modifiers
                .and_then(|modifiers| {
                    modifier_payload_u32_value(modifiers, MOD_THING_APPEARANCE_INDEX)
                })
                .unwrap_or(0),
        )?
    {
        unique_models.insert(weapon_model_name.to_ascii_lowercase());
        for material in &weapon_model.materials {
            append_material_binding(material_refs, material, true, false, false);
        }
        let equipment_template_name = Some(match actor_template_name.as_deref() {
            Some(actor_template_name) => {
                format!("{actor_template_name}:weapon:{current_weapon_template}")
            }
            None => format!("weapon:{current_weapon_template}"),
        });
        match build_scene_drawable(
            provider,
            cache,
            level,
            thing_index,
            thing_guid,
            equipment_template_name,
            Some(THING_TYPE_WEAPON),
            None,
            &weapon_model_name,
            motion_set_name,
            &weapon_model,
            frame_position,
            frame_aux_vector,
            sector_links,
            &[],
            actor_refs.render_flags,
            None,
        ) {
            Ok(drawable) => drawables.push(drawable),
            Err(_) => failures = failures.saturating_add(1),
        }
    }

    if let Some(secondary_armor_template) = actor_equipment.secondary_armor_template.as_deref()
        && let Some((armor_model_name, armor_model)) = resolve_actor_secondary_armor_model(
            provider,
            cache,
            template_files,
            secondary_armor_template,
            actor_modifiers
                .and_then(|modifiers| {
                    modifier_payload_u32_value(modifiers, MOD_THING_APPEARANCE_INDEX)
                })
                .unwrap_or(0),
        )?
    {
        unique_models.insert(armor_model_name.to_ascii_lowercase());
        for material in &armor_model.materials {
            append_material_binding(material_refs, material, true, false, false);
        }
        let equipment_template_name = Some(match actor_template_name.as_deref() {
            Some(actor_template_name) => {
                format!("{actor_template_name}:shield:{secondary_armor_template}")
            }
            None => format!("shield:{secondary_armor_template}"),
        });
        match build_scene_drawable(
            provider,
            cache,
            level,
            thing_index,
            thing_guid,
            equipment_template_name,
            Some(THING_TYPE_ARMOR),
            None,
            &armor_model_name,
            motion_set_name,
            &armor_model,
            frame_position,
            frame_aux_vector,
            sector_links,
            &[],
            actor_refs.render_flags,
            None,
        ) {
            Ok(drawable) => drawables.push(drawable),
            Err(_) => failures = failures.saturating_add(1),
        }
    }

    Ok(failures)
}

pub fn actor_weapon_drawable_index(plan: &RenderScenePlan, actor_guid: u32) -> Option<usize> {
    plan.drawables.iter().position(|drawable| {
        drawable.thing_guid == actor_guid
            && drawable.thing_type == Some(THING_TYPE_WEAPON)
            && drawable
                .template_name
                .as_deref()
                .is_some_and(|name| name.contains(":weapon:") || name.starts_with("weapon:"))
    })
}

pub fn deactivate_actor_weapon_drawable_in_render_scene_plan(
    plan: &mut RenderScenePlan,
    actor_guid: u32,
) -> Option<usize> {
    let drawable_index = actor_weapon_drawable_index(plan, actor_guid)?;
    let drawable = plan.drawables.get_mut(drawable_index)?;
    drawable.model_bounds = None;
    drawable.has_surface_values = false;
    drawable.has_prelit_colors = false;
    drawable.animation = None;
    drawable.geometry = RenderModelGeometry::default();
    drawable.render_plan = RenderModelRenderPlan::default();
    Some(drawable_index)
}

pub fn set_actor_weapon_drawable_in_render_scene_plan_with_cache(
    provider: &AssetProvider,
    plan: &mut RenderScenePlan,
    cache: &mut RenderSceneBuildCache,
    actor_guid: u32,
    weapon_template_name: &str,
) -> Result<Option<usize>, DataError> {
    set_actor_held_drawable(
        provider,
        plan,
        cache,
        actor_guid,
        HeldKind::Weapon,
        weapon_template_name,
    )
}

/// What an actor has in one hand or the other.
#[derive(Clone, Copy, PartialEq, Eq)]
enum HeldKind {
    Weapon,
    Shield,
}

/// Puts a weapon or a shield into the hands of an actor drawn as a thing of the scene or, like
/// the player, only by its body.
fn set_actor_held_drawable(
    provider: &AssetProvider,
    plan: &mut RenderScenePlan,
    cache: &mut RenderSceneBuildCache,
    actor_guid: u32,
    kind: HeldKind,
    held_template_name: &str,
) -> Result<Option<usize>, DataError> {
    let instance = plan
        .instances
        .iter()
        .find(|instance| {
            instance.thing_guid == actor_guid && is_actor_render_thing_type(instance.thing_type)
        })
        .cloned();
    let body_drawable_index = instance
        .as_ref()
        .and_then(|instance| instance.drawable_index)
        .and_then(|index| usize::try_from(index).ok())
        .or_else(|| {
            plan.drawables.iter().position(|drawable| {
                drawable.thing_guid == actor_guid && is_actor_render_thing_type(drawable.thing_type)
            })
        });
    let Some(body_drawable_index) = body_drawable_index else {
        return Ok(None);
    };
    let Some(body_drawable) = plan.drawables.get(body_drawable_index).cloned() else {
        return Ok(None);
    };
    let template_files = cache.template_files(provider)?;
    let actor_template_name = instance
        .as_ref()
        .and_then(|instance| instance.template_name.as_deref())
        .or(body_drawable.template_name.as_deref());
    let appearance_index = actor_template_name
        .and_then(|template_name| find_not_template(&template_files, template_name))
        .and_then(|template| flatten_not_template_modifiers(&template_files, template).ok())
        .and_then(|modifiers| modifier_payload_u32_value(&modifiers, MOD_THING_APPEARANCE_INDEX))
        .unwrap_or(0);
    let resolved = match kind {
        HeldKind::Weapon => resolve_actor_weapon_model(
            provider,
            cache,
            &template_files,
            &body_drawable.model_name,
            held_template_name,
            appearance_index,
        )?,
        HeldKind::Shield => resolve_actor_secondary_armor_model(
            provider,
            cache,
            &template_files,
            held_template_name,
            appearance_index,
        )?,
    };
    let Some((held_model_name, held_model)) = resolved else {
        return Ok(None);
    };
    let (label, thing_type) = match kind {
        HeldKind::Weapon => ("weapon", THING_TYPE_WEAPON),
        HeldKind::Shield => ("shield", THING_TYPE_ARMOR),
    };
    let equipment_template_name = Some(match actor_template_name {
        Some(actor_template_name) => {
            format!("{actor_template_name}:{label}:{held_template_name}")
        }
        None => format!("{label}:{held_template_name}"),
    });
    let drawable = build_scene_drawable(
        provider,
        cache,
        plan.level.as_ref(),
        body_drawable.thing_index,
        actor_guid,
        equipment_template_name,
        Some(thing_type),
        None,
        &held_model_name,
        instance
            .as_ref()
            .and_then(|instance| instance.motion_set_name.as_deref())
            .or_else(|| {
                body_drawable
                    .motion_set
                    .as_ref()
                    .map(|motion_set| motion_set.motion_set_name.as_str())
            }),
        &held_model,
        body_drawable.frame_position,
        body_drawable.frame_aux_vector,
        instance
            .as_ref()
            .map(|instance| instance.sector_links.as_slice())
            .unwrap_or(&[]),
        &[],
        body_drawable.render_flags,
        None,
    )?;

    let shown = match kind {
        HeldKind::Weapon => actor_weapon_drawable_index(plan, actor_guid),
        HeldKind::Shield => actor_secondary_armor_drawable_index(plan, actor_guid),
    };
    if let Some(drawable_index) = shown {
        plan.drawables[drawable_index] = drawable;
        Ok(Some(drawable_index))
    } else {
        let drawable_index = plan.drawables.len();
        plan.drawables.push(drawable);
        Ok(Some(drawable_index))
    }
}

/// The open hands an actor wears over its body, shown or not.
pub fn actor_open_hands_drawable_index(plan: &RenderScenePlan, actor_guid: u32) -> Option<usize> {
    plan.drawables.iter().position(|drawable| {
        drawable.thing_guid == actor_guid
            && drawable
                .template_name
                .as_deref()
                .is_some_and(|name| name == OPEN_HANDS_TEMPLATE_NAME)
    })
}

/// Gives an actor the open hands of the body it is drawn with, and tells whether they had to
/// be made. A body that has no such model gets none.
pub fn set_actor_open_hands_drawable_in_render_scene_plan_with_cache(
    provider: &AssetProvider,
    plan: &mut RenderScenePlan,
    cache: &mut RenderSceneBuildCache,
    actor_guid: u32,
) -> Result<Option<(usize, bool)>, DataError> {
    let instance = plan
        .instances
        .iter()
        .find(|instance| {
            instance.thing_guid == actor_guid && is_actor_render_thing_type(instance.thing_type)
        })
        .cloned();
    let body = instance
        .as_ref()
        .and_then(|instance| instance.drawable_index)
        .and_then(|index| usize::try_from(index).ok())
        .and_then(|index| plan.drawables.get(index))
        .or_else(|| {
            plan.drawables.iter().find(|drawable| {
                drawable.thing_guid == actor_guid && is_actor_render_thing_type(drawable.thing_type)
            })
        })
        .cloned();
    let Some(body) = body else {
        return Ok(None);
    };
    let model_name = format!("{}_F", normalized_model_stem(&body.model_name));
    let current = actor_open_hands_drawable_index(plan, actor_guid);
    if let Some(index) = current
        && plan.drawables[index]
            .model_name
            .eq_ignore_ascii_case(&model_name)
    {
        return Ok(Some((index, false)));
    }
    let Some(model) = load_nod_model(provider, &model_name, &mut cache.nod_models) else {
        return Ok(None);
    };
    let drawable = build_scene_drawable(
        provider,
        cache,
        plan.level.as_ref(),
        body.thing_index,
        actor_guid,
        Some(OPEN_HANDS_TEMPLATE_NAME.to_owned()),
        None,
        None,
        &model_name,
        instance
            .as_ref()
            .and_then(|instance| instance.motion_set_name.as_deref())
            .or_else(|| {
                body.motion_set
                    .as_ref()
                    .map(|motion_set| motion_set.motion_set_name.as_str())
            }),
        &model,
        body.frame_position,
        body.frame_aux_vector,
        instance
            .as_ref()
            .map_or(&[], |instance| instance.sector_links.as_slice()),
        &[],
        body.render_flags,
        None,
    )?;
    if let Some(index) = current {
        plan.drawables[index] = drawable;
        Ok(Some((index, true)))
    } else {
        plan.drawables.push(drawable);
        Ok(Some((plan.drawables.len() - 1, true)))
    }
}

pub fn actor_secondary_armor_drawable_index(
    plan: &RenderScenePlan,
    actor_guid: u32,
) -> Option<usize> {
    plan.drawables.iter().position(|drawable| {
        drawable.thing_guid == actor_guid
            && drawable.thing_type == Some(THING_TYPE_ARMOR)
            && drawable
                .template_name
                .as_deref()
                .is_some_and(|name| name.contains(":shield:") || name.starts_with("shield:"))
    })
}

pub fn deactivate_actor_secondary_armor_drawable_in_render_scene_plan(
    plan: &mut RenderScenePlan,
    actor_guid: u32,
) -> Option<usize> {
    let drawable_index = actor_secondary_armor_drawable_index(plan, actor_guid)?;
    let drawable = plan.drawables.get_mut(drawable_index)?;
    drawable.model_bounds = None;
    drawable.has_surface_values = false;
    drawable.has_prelit_colors = false;
    drawable.animation = None;
    drawable.geometry = RenderModelGeometry::default();
    drawable.render_plan = RenderModelRenderPlan::default();
    Some(drawable_index)
}

pub fn set_actor_secondary_armor_drawable_in_render_scene_plan_with_cache(
    provider: &AssetProvider,
    plan: &mut RenderScenePlan,
    cache: &mut RenderSceneBuildCache,
    actor_guid: u32,
    armor_template_name: &str,
) -> Result<Option<usize>, DataError> {
    set_actor_held_drawable(
        provider,
        plan,
        cache,
        actor_guid,
        HeldKind::Shield,
        armor_template_name,
    )
}

pub(crate) fn is_actor_render_thing_type(thing_type: Option<u32>) -> bool {
    matches!(thing_type, Some(THING_TYPE_ACTOR | THING_TYPE_PLAYER))
}

pub(crate) fn resolve_actor_weapon_model(
    provider: &AssetProvider,
    cache: &mut RenderSceneBuildCache,
    template_files: &[NotTemplateFile],
    actor_model_name: &str,
    weapon_template_name: &str,
    appearance_index: u32,
) -> Result<Option<(String, NodModel)>, DataError> {
    let Some(weapon_template) = find_not_template(template_files, weapon_template_name) else {
        return Ok(None);
    };
    let weapon_modifiers = flatten_not_template_modifiers(template_files, weapon_template)?;
    if modifier_payload_u32_value(&weapon_modifiers, MOD_THING_TYPE) != Some(THING_TYPE_WEAPON) {
        return Ok(None);
    }

    let attack_mode = weapon_attack_mode_from_modifiers(&weapon_modifiers);
    let attack_flags = weapon_attack_flags_for_mode(&weapon_modifiers, attack_mode);
    let Some(weapon_mesh_name) = modifier_payload_string(&weapon_modifiers, MOD_WEAPON_MESH_NAME)
    else {
        return Ok(None);
    };

    let weapon_mesh_stem = normalized_model_stem(&weapon_mesh_name);
    if weapon_mesh_stem.is_empty() {
        return Ok(None);
    }
    let model_name = actor_weapon_model_name(
        actor_model_name,
        &weapon_mesh_stem,
        attack_flags,
        appearance_index,
    );
    Ok(load_nod_model(provider, &model_name, &mut cache.nod_models)
        .map(|model| (model_name, model)))
}

pub(crate) fn resolve_actor_secondary_armor_model(
    provider: &AssetProvider,
    cache: &mut RenderSceneBuildCache,
    template_files: &[NotTemplateFile],
    armor_template_name: &str,
    appearance_index: u32,
) -> Result<Option<(String, NodModel)>, DataError> {
    let Some(armor_template) = find_not_template(template_files, armor_template_name) else {
        return Ok(None);
    };
    let modifiers = flatten_not_template_modifiers(template_files, armor_template)?;
    if modifier_payload_u32_value(&modifiers, MOD_THING_TYPE) != Some(THING_TYPE_ARMOR)
        || modifier_payload_u32_value(&modifiers, MOD_ITEM_CATEGORY)
            != Some(ITEM_CATEGORY_SECONDARY_ARMOR)
    {
        return Ok(None);
    }
    let Some(mesh_name) = modifier_payload_string(&modifiers, MOD_ARMOR_MESH_NAME) else {
        return Ok(None);
    };
    let mesh_stem = normalized_model_stem(&mesh_name);
    if mesh_stem.is_empty() {
        return Ok(None);
    }
    let model_name = format!("{mesh_stem}_{appearance_index}");
    Ok(load_nod_model(provider, &model_name, &mut cache.nod_models)
        .map(|model| (model_name, model)))
}

pub(crate) fn modifier_payload_string(
    modifiers: &[NotModifier],
    modifier_type: u32,
) -> Option<String> {
    modifiers
        .iter()
        .rev()
        .find(|modifier| modifier.modifier_type == modifier_type)
        .and_then(|modifier| {
            let value = modifier.payload_string.trim_end_matches('\0').trim();
            (!value.is_empty()).then(|| value.to_owned())
        })
}

pub(crate) fn modifier_payload_u32_value(
    modifiers: &[NotModifier],
    modifier_type: u32,
) -> Option<u32> {
    modifiers
        .iter()
        .rev()
        .find(|modifier| modifier.modifier_type == modifier_type)
        .map(not_modifier_payload_u32)
}

/// A modifier holding a float, as weapon ranges and recovery times are.
pub(crate) fn modifier_payload_f32_value(
    modifiers: &[NotModifier],
    modifier_type: u32,
) -> Option<f32> {
    modifier_payload_u32_value(modifiers, modifier_type).map(f32::from_bits)
}

/// A weapon's recovery time, held in seconds, in milliseconds.
fn weapon_recovery_time_ms(modifiers: &[NotModifier], first: u32, second: u32) -> Option<i32> {
    modifier_payload_f32_value(modifiers, first)
        .or_else(|| modifier_payload_f32_value(modifiers, second))
        .filter(|seconds| seconds.is_finite() && *seconds > 0.0)
        .map(|seconds| (seconds * 1000.0).round() as i32)
        .filter(|ms| *ms > 0)
}

pub(crate) fn modifier_payload_i32_value(
    modifiers: &[NotModifier],
    modifier_type: u32,
) -> Option<i32> {
    modifiers
        .iter()
        .rev()
        .find(|modifier| modifier.modifier_type == modifier_type)
        .map(|modifier| {
            i32::from_le_bytes([
                modifier.payload[0],
                modifier.payload[1],
                modifier.payload[2],
                modifier.payload[3],
            ])
        })
}

pub(crate) fn weapon_attack_mode_from_modifiers(modifiers: &[NotModifier]) -> u32 {
    let _ = modifiers;
    // Weapons start with current_attack_index zero. Modifier 0xF5 does not
    // select the attack mode; it writes a separate weapon field instead.
    0
}

pub(crate) fn weapon_special_action_metadata(modifiers: &[NotModifier]) -> (u32, f32, f32) {
    let special_action_type = modifier_payload_i32_value(modifiers, MOD_WEAPON_SPECIAL_ACTION_TYPE)
        .unwrap_or(0)
        .clamp(0, 3) as u32;
    let special_action_value =
        modifier_payload_u32_value(modifiers, MOD_WEAPON_SPECIAL_ACTION_VALUE)
            .map(f32::from_bits)
            .map(|value| {
                if value.is_finite() && value > 0.0 {
                    value
                } else {
                    0.0
                }
            })
            .unwrap_or(200.0);
    let special_action_probability =
        modifier_payload_u32_value(modifiers, MOD_WEAPON_SPECIAL_ACTION_PROBABILITY)
            .map(f32::from_bits)
            .filter(|value| value.is_finite())
            .unwrap_or(0.5)
            .clamp(0.0, 1.0);
    (
        special_action_type,
        special_action_value,
        special_action_probability,
    )
}

pub(crate) fn weapon_attack_flags_for_mode(modifiers: &[NotModifier], attack_mode: u32) -> u32 {
    let selected = match attack_mode {
        1 => modifier_payload_u32_value(modifiers, MOD_WEAPON_ATTACK1_FLAGS),
        _ => modifier_payload_u32_value(modifiers, MOD_WEAPON_ATTACK0_FLAGS),
    };
    selected
        .or_else(|| modifier_payload_u32_value(modifiers, MOD_WEAPON_FLAGS))
        .unwrap_or(0)
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProjectileTemplateCombatStats {
    pub flags: u32,
    pub velocity: Option<[f32; 3]>,
    pub speed: Option<f32>,
    pub damage: i32,
    pub damage_type: i32,
    pub explosion_template: Option<String>,
    pub lifetime_ms: Option<i32>,
    pub max_distance: Option<f32>,
    pub physics_flags: u32,
    pub restitution: f32,
    pub gravity: f32,
    pub world_effect: Option<String>,
}

pub(crate) fn projectile_template_combat_stats(
    template_files: &[NotTemplateFile],
    template_name: &str,
) -> Result<Option<ProjectileTemplateCombatStats>, DataError> {
    let Some(template) = find_not_template(template_files, template_name) else {
        return Ok(None);
    };
    let modifiers = flatten_not_template_modifiers(template_files, template)?;
    if modifier_payload_u32_value(&modifiers, MOD_THING_TYPE) != Some(THING_TYPE_PROJECTILE) {
        return Ok(None);
    }
    let velocity = modifier_payload_vec3_value(&modifiers, MOD_THING_VELOCITY)
        .filter(|velocity| velocity.iter().all(|value| value.is_finite()));
    let speed = velocity.and_then(|velocity| {
        let length =
            (velocity[0] * velocity[0] + velocity[1] * velocity[1] + velocity[2] * velocity[2])
                .sqrt();
        (length > 0.0 && length.is_finite()).then_some(length)
    });
    Ok(Some(ProjectileTemplateCombatStats {
        flags: modifier_payload_u32_value(&modifiers, MOD_PROJECTILE_FLAGS).unwrap_or(0),
        velocity,
        speed,
        damage: modifier_payload_i32_value(&modifiers, MOD_PROJECTILE_DAMAGE).unwrap_or(10),
        damage_type: modifier_payload_i32_value(&modifiers, MOD_PROJECTILE_DAMAGE_TYPE)
            .filter(|value| (0..10).contains(value))
            .unwrap_or(0),
        explosion_template: modifier_payload_string(&modifiers, MOD_PROJECTILE_EXPLOSION_TEMPLATE),
        lifetime_ms: modifier_payload_i32_value(&modifiers, MOD_THING_LIFETIME_MS)
            .filter(|value| *value != 0),
        max_distance: Some(
            modifier_payload_u32_value(&modifiers, MOD_PROJECTILE_MAX_DISTANCE)
                .map(f32::from_bits)
                .filter(|value| value.is_finite() && *value >= 0.0)
                .unwrap_or(100.0),
        ),
        physics_flags: modifier_payload_u32_value(&modifiers, MOD_THING_PHYSICS_FLAGS).unwrap_or(0),
        restitution: modifier_payload_u32_value(&modifiers, MOD_THING_RESTITUTION)
            .map(f32::from_bits)
            .filter(|value| value.is_finite())
            .unwrap_or(1.0),
        gravity: modifier_payload_u32_value(&modifiers, MOD_THING_GRAVITY)
            .map(f32::from_bits)
            .filter(|value| value.is_finite())
            .unwrap_or(200.0),
        // Generic Thing modifier 0xF4 is routed through the base thing handler
        // before the projectile-specific modifier handler.
        world_effect: modifier_payload_string(&modifiers, MOD_THING_WORLD_EFFECT),
    }))
}

pub(crate) fn weapon_attack_mode_stats(
    template_files: &[NotTemplateFile],
    modifiers: &[NotModifier],
    attack_mode: u32,
    min_damage: Option<f32>,
    max_damage: Option<f32>,
) -> WeaponAttackModeCombatStats {
    match attack_mode {
        1 => {
            let damage = max_damage.or(min_damage);
            let damage_type = modifier_payload_u32_value(modifiers, MOD_WEAPON_ATTACK1_DAMAGE_TYPE)
                .or_else(|| modifier_payload_u32_value(modifiers, MOD_WEAPON_ATTACK0_DAMAGE_TYPE))
                .and_then(|value| i32::try_from(value).ok());
            let recovery_time_ms = weapon_recovery_time_ms(
                modifiers,
                MOD_WEAPON_ATTACK1_RECOVERY_TIME,
                MOD_WEAPON_ATTACK0_RECOVERY_TIME,
            );
            let projectile_template_name =
                modifier_payload_string(modifiers, MOD_WEAPON_ATTACK1_PROJECTILE_TEMPLATE).or_else(
                    || modifier_payload_string(modifiers, MOD_WEAPON_ATTACK0_PROJECTILE_TEMPLATE),
                );
            let projectile_stats = projectile_template_name
                .as_deref()
                .and_then(|name| projectile_template_combat_stats(template_files, name).ok())
                .flatten();
            let muzzle_flash_template_name =
                modifier_payload_string(modifiers, MOD_WEAPON_ATTACK1_MUZZLE_FLASH_TEMPLATE);
            let ammo = modifier_payload_u32_value(modifiers, MOD_WEAPON_ATTACK1_AMMO);
            let ammo_type = modifier_payload_u32_value(modifiers, MOD_WEAPON_ATTACK1_AMMO_TYPE);
            let ammo_cost = modifier_payload_u32_value(modifiers, MOD_WEAPON_ATTACK1_AMMO_COST);
            let range_near = weapon_mode_range(modifiers, MOD_WEAPON_ATTACK1_RANGE_NEAR)
                .unwrap_or(WEAPON_DEFAULT_RANGE_NEAR);
            let range_far = weapon_mode_range(modifiers, MOD_WEAPON_ATTACK1_RANGE_FAR)
                .unwrap_or(WEAPON_DEFAULT_RANGE_FAR);
            let accuracy = modifier_payload_u32_value(modifiers, MOD_WEAPON_ATTACK1_ACCURACY)
                .or_else(|| modifier_payload_u32_value(modifiers, MOD_WEAPON_ATTACK0_ACCURACY))
                .map(f32::from_bits)
                .filter(|value| value.is_finite());
            WeaponAttackModeCombatStats {
                damage,
                damage_type,
                projectile_template_name,
                muzzle_flash_template_name,
                ammo_current: ammo,
                ammo_max: ammo,
                ammo_type,
                ammo_cost,
                projectile_speed: projectile_stats.as_ref().and_then(|stats| stats.speed),
                projectile_velocity: projectile_stats.as_ref().and_then(|stats| stats.velocity),
                projectile_flags: projectile_stats.as_ref().map(|stats| stats.flags),
                projectile_damage: projectile_stats.as_ref().map(|stats| stats.damage),
                projectile_damage_type: projectile_stats.as_ref().map(|stats| stats.damage_type),
                projectile_explosion_template: projectile_stats
                    .as_ref()
                    .and_then(|stats| stats.explosion_template.clone()),
                projectile_lifetime_ms: projectile_stats
                    .as_ref()
                    .and_then(|stats| stats.lifetime_ms),
                projectile_max_distance: projectile_stats
                    .as_ref()
                    .and_then(|stats| stats.max_distance),
                projectile_physics_flags: projectile_stats
                    .as_ref()
                    .map(|stats| stats.physics_flags),
                projectile_restitution: projectile_stats.as_ref().map(|stats| stats.restitution),
                projectile_gravity: projectile_stats.as_ref().map(|stats| stats.gravity),
                projectile_world_effect: projectile_stats
                    .as_ref()
                    .and_then(|stats| stats.world_effect.clone()),
                recovery_time_ms,
                range_near: Some(range_near),
                range_far: Some(range_far),
                selected_range: Some(range_far),
                accuracy,
                attack_flags: weapon_attack_flags_for_mode(modifiers, 1),
                motion_index: modifier_payload_u32_value(modifiers, MOD_WEAPON_ATTACK1_MOTION),
            }
        }
        _ => {
            let damage = min_damage.or(max_damage);
            let damage_type = modifier_payload_u32_value(modifiers, MOD_WEAPON_ATTACK0_DAMAGE_TYPE)
                .or_else(|| modifier_payload_u32_value(modifiers, MOD_WEAPON_ATTACK1_DAMAGE_TYPE))
                .and_then(|value| i32::try_from(value).ok());
            let recovery_time_ms = weapon_recovery_time_ms(
                modifiers,
                MOD_WEAPON_ATTACK0_RECOVERY_TIME,
                MOD_WEAPON_ATTACK1_RECOVERY_TIME,
            );
            let projectile_template_name =
                modifier_payload_string(modifiers, MOD_WEAPON_ATTACK0_PROJECTILE_TEMPLATE);
            let projectile_stats = projectile_template_name
                .as_deref()
                .and_then(|name| projectile_template_combat_stats(template_files, name).ok())
                .flatten();
            let muzzle_flash_template_name =
                modifier_payload_string(modifiers, MOD_WEAPON_ATTACK0_MUZZLE_FLASH_TEMPLATE);
            let ammo = modifier_payload_u32_value(modifiers, MOD_WEAPON_ATTACK0_AMMO);
            let ammo_type = modifier_payload_u32_value(modifiers, MOD_WEAPON_ATTACK0_AMMO_TYPE);
            let ammo_cost = modifier_payload_u32_value(modifiers, MOD_WEAPON_ATTACK0_AMMO_COST);
            let range_near = weapon_mode_range(modifiers, MOD_WEAPON_ATTACK0_RANGE_NEAR)
                .unwrap_or(WEAPON_DEFAULT_RANGE_NEAR);
            let range_far = weapon_mode_range(modifiers, MOD_WEAPON_ATTACK0_RANGE_FAR)
                .unwrap_or(WEAPON_DEFAULT_RANGE_FAR);
            let accuracy = modifier_payload_u32_value(modifiers, MOD_WEAPON_ATTACK0_ACCURACY)
                .or_else(|| modifier_payload_u32_value(modifiers, MOD_WEAPON_ATTACK1_ACCURACY))
                .map(f32::from_bits)
                .filter(|value| value.is_finite());
            WeaponAttackModeCombatStats {
                damage,
                damage_type,
                projectile_template_name,
                muzzle_flash_template_name,
                ammo_current: ammo,
                ammo_max: ammo,
                ammo_type,
                ammo_cost,
                projectile_speed: projectile_stats.as_ref().and_then(|stats| stats.speed),
                projectile_velocity: projectile_stats.as_ref().and_then(|stats| stats.velocity),
                projectile_flags: projectile_stats.as_ref().map(|stats| stats.flags),
                projectile_damage: projectile_stats.as_ref().map(|stats| stats.damage),
                projectile_damage_type: projectile_stats.as_ref().map(|stats| stats.damage_type),
                projectile_explosion_template: projectile_stats
                    .as_ref()
                    .and_then(|stats| stats.explosion_template.clone()),
                projectile_lifetime_ms: projectile_stats
                    .as_ref()
                    .and_then(|stats| stats.lifetime_ms),
                projectile_max_distance: projectile_stats
                    .as_ref()
                    .and_then(|stats| stats.max_distance),
                projectile_physics_flags: projectile_stats
                    .as_ref()
                    .map(|stats| stats.physics_flags),
                projectile_restitution: projectile_stats.as_ref().map(|stats| stats.restitution),
                projectile_gravity: projectile_stats.as_ref().map(|stats| stats.gravity),
                projectile_world_effect: projectile_stats
                    .as_ref()
                    .and_then(|stats| stats.world_effect.clone()),
                recovery_time_ms,
                range_near: Some(range_near),
                range_far: Some(range_far),
                selected_range: Some(range_far),
                accuracy,
                attack_flags: weapon_attack_flags_for_mode(modifiers, 0),
                motion_index: modifier_payload_u32_value(modifiers, MOD_WEAPON_ATTACK0_MOTION),
            }
        }
    }
}

/// One attack mode's reach as its template sets it, when it sets a usable one.
fn weapon_mode_range(modifiers: &[NotModifier], modifier_type: u32) -> Option<f32> {
    modifier_payload_f32_value(modifiers, modifier_type)
        .filter(|value| value.is_finite() && *value >= 0.0)
}

/// Whatever a template says of a weapon's second attack gives the weapon one.
const MODS_OF_SECOND_ATTACK: [u32; 14] = [
    0x2c,
    0x2e,
    MOD_WEAPON_ATTACK1_DAMAGE_TYPE,
    MOD_WEAPON_ATTACK1_MUZZLE_FLASH_TEMPLATE,
    MOD_WEAPON_ATTACK1_AMMO_TYPE,
    MOD_WEAPON_ATTACK1_AMMO,
    MOD_WEAPON_ATTACK1_RECOVERY_TIME,
    MOD_WEAPON_ATTACK1_PROJECTILE_TEMPLATE,
    MOD_WEAPON_ATTACK1_RANGE_NEAR,
    MOD_WEAPON_ATTACK1_RANGE_FAR,
    MOD_WEAPON_ATTACK1_MOTION,
    MOD_WEAPON_ATTACK1_AMMO_COST,
    MOD_WEAPON_ATTACK1_ACCURACY,
    MOD_WEAPON_ATTACK1_FLAGS,
];

pub fn weapon_template_combat_stats_from_templates(
    template_files: &[NotTemplateFile],
    template_name: &str,
) -> Result<Option<WeaponTemplateCombatStats>, DataError> {
    let Some(template) = find_not_template(template_files, template_name) else {
        return Ok(None);
    };
    let modifiers = flatten_not_template_modifiers(template_files, template)?;
    if modifier_payload_u32_value(&modifiers, MOD_THING_TYPE) != Some(THING_TYPE_WEAPON) {
        return Ok(None);
    }

    let min_damage = modifier_payload_u32_value(&modifiers, MOD_WEAPON_DAMAGE_MIN)
        .map(|value| value as f32)
        .filter(|value| value.is_finite());
    let max_damage = modifier_payload_u32_value(&modifiers, MOD_WEAPON_DAMAGE_MAX)
        .map(|value| value as f32)
        .filter(|value| value.is_finite())
        .or(min_damage);
    let average_damage = match (min_damage, max_damage) {
        (Some(min), Some(max)) => Some((min + max) * 0.5),
        (Some(min), None) => Some(min),
        (None, Some(max)) => Some(max),
        (None, None) => None,
    };
    let attack_mode = weapon_attack_mode_from_modifiers(&modifiers);
    let (special_action_type, special_action_value, special_action_probability) =
        weapon_special_action_metadata(&modifiers);
    let attack_modes = [
        weapon_attack_mode_stats(template_files, &modifiers, 0, min_damage, max_damage),
        weapon_attack_mode_stats(template_files, &modifiers, 1, min_damage, max_damage),
    ];
    let selected_mode = attack_modes
        .get(usize::try_from(attack_mode).unwrap_or(0).min(1))
        .cloned()
        .unwrap_or_default();
    let attack_flags = weapon_attack_flags_for_mode(&modifiers, attack_mode);
    Ok(Some(WeaponTemplateCombatStats {
        template_name: template.name.clone(),
        script_class_name: modifier_payload_string(&modifiers, MOD_TEMPLATE_SCRIPT_CLASS),
        min_damage,
        max_damage,
        average_damage,
        attack_modes,
        has_second_attack: modifiers
            .iter()
            .any(|modifier| MODS_OF_SECOND_ATTACK.contains(&modifier.modifier_type)),
        selected_damage: selected_mode.damage,
        selected_damage_type: selected_mode.damage_type,
        selected_projectile_template_name: selected_mode.projectile_template_name,
        selected_muzzle_flash_template_name: selected_mode.muzzle_flash_template_name,
        selected_projectile_speed: selected_mode.projectile_speed,
        selected_projectile_velocity: selected_mode.projectile_velocity,
        selected_projectile_flags: selected_mode.projectile_flags,
        selected_projectile_damage: selected_mode.projectile_damage,
        selected_projectile_damage_type: selected_mode.projectile_damage_type,
        selected_projectile_explosion_template: selected_mode.projectile_explosion_template,
        selected_projectile_lifetime_ms: selected_mode.projectile_lifetime_ms,
        selected_projectile_max_distance: selected_mode.projectile_max_distance,
        selected_projectile_physics_flags: selected_mode.projectile_physics_flags,
        selected_projectile_restitution: selected_mode.projectile_restitution,
        selected_projectile_gravity: selected_mode.projectile_gravity,
        selected_projectile_world_effect: selected_mode.projectile_world_effect,
        recovery_time_ms: selected_mode.recovery_time_ms,
        range_near: selected_mode.range_near,
        range_far: selected_mode.range_far,
        selected_range: selected_mode.selected_range,
        selected_accuracy: selected_mode.accuracy,
        attack_mode,
        attack_flags,
        special_action_type,
        special_action_value,
        special_action_probability,
        motion_class: modifier_payload_i32_value(&modifiers, MOD_WEAPON_MOTION_CLASS).unwrap_or(0),
    }))
}

pub(crate) fn template_record_payload_f32(
    record: &re_formats::NsdTemplateRecord,
    index: usize,
) -> Option<f32> {
    let offset = index.checked_mul(4)?;
    let bytes = record.payload.get(offset..offset + 4)?;
    Some(f32::from_le_bytes(bytes.try_into().ok()?))
}

impl RenderSceneBuildCache {
    /// The walk and run speeds an actor or player template sets (running falls back to the
    /// walking speed).
    pub fn actor_template_move_speeds(
        &mut self,
        provider: &AssetProvider,
        template_name: &str,
    ) -> Option<(f32, f32)> {
        let key = template_name.to_ascii_lowercase();
        if let Some(speeds) = self.actor_move_speeds.get(&key) {
            return *speeds;
        }
        let speeds = (|| {
            let template_files = self.template_files(provider).ok()?;
            let template = find_not_template(&template_files, template_name)?;
            let flattened = flatten_not_template_modifiers(&template_files, template).ok()?;
            let thing_type = crate::templates::find_template_thing_type(&flattened);
            let walk = actor_move_speed_bits(thing_type, Some(&flattened), MOD_ACTOR_WALK_SPEED)?;
            let run = actor_move_speed_bits(thing_type, Some(&flattened), MOD_ACTOR_RUN_SPEED)
                .unwrap_or(walk);
            Some((f32::from_bits(walk), f32::from_bits(run)))
        })();
        self.actor_move_speeds.insert(key, speeds);
        speeds
    }

    pub fn template_files(
        &mut self,
        provider: &AssetProvider,
    ) -> Result<Arc<Vec<NotTemplateFile>>, DataError> {
        if let Some(files) = &self.template_files {
            return Ok(files.clone());
        }
        let files = Arc::new(crate::templates::load_default_template_files(provider)?);
        self.template_files = Some(files.clone());
        Ok(files)
    }

    pub fn thing_template_metadata(
        &mut self,
        provider: &AssetProvider,
        template_name: &str,
    ) -> Result<Option<ThingTemplateMetadata>, DataError> {
        let template_files = self.template_files(provider)?;
        thing_template_metadata_from_templates(&template_files, template_name)
    }

    pub fn actor_template_overlay_render_profile(
        &mut self,
        provider: &AssetProvider,
        template_name: &str,
    ) -> Result<Option<ActorTemplateOverlayRenderProfile>, DataError> {
        let template_files = self.template_files(provider)?;
        let Some(template) = find_not_template(&template_files, template_name) else {
            return Ok(None);
        };
        let flattened = flatten_not_template_modifiers(&template_files, template)?;
        let render_refs = crate::templates::render_refs_from_modifiers(&flattened);
        Ok(Some(ActorTemplateOverlayRenderProfile {
            model_name: render_refs.has_model_ref.then_some(render_refs.model_name),
            motion_set_name: render_refs
                .has_motion_set_ref
                .then_some(render_refs.motion_set_name),
            foley_name: modifier_payload_string(&flattened, MOD_THING_FOLEY_CLASS),
            head_model_name: render_refs
                .has_head_model_ref
                .then_some(render_refs.head_model_name),
            head_motion_set_name: render_refs
                .has_head_motion_set_ref
                .then_some(render_refs.head_motion_set_name),
            default_weapon_template: modifier_payload_string(&flattened, MOD_ACTOR_DEFAULT_WEAPON),
        }))
    }

    pub fn saved_inventory_plan(
        &mut self,
        provider: &AssetProvider,
        names: impl IntoIterator<Item = String>,
    ) -> Result<Vec<RenderSceneStartingItemPlan>, DataError> {
        let files = self.template_files(provider)?;
        let items = names
            .into_iter()
            .map(|template_name| NpcStartingItem {
                template_name,
                slot_name: "main".to_owned(),
            })
            .collect::<Vec<_>>();
        let mut out = Vec::new();
        append_actor_starting_item_plans(&files, 0, &items, &mut out)?;
        Ok(out)
    }

    pub fn player_template_runtime_plan(
        &mut self,
        provider: &AssetProvider,
        template_name: &str,
        actor_guid: u32,
    ) -> Result<Option<PlayerTemplateRuntimePlan>, DataError> {
        let template_files = self.template_files(provider)?;
        let Some(template) = find_not_template(&template_files, template_name) else {
            return Ok(None);
        };
        let flattened = flatten_not_template_modifiers(&template_files, template)?;
        let thing_type = crate::templates::find_template_thing_type(&flattened);
        if thing_type != Some(THING_TYPE_PLAYER) {
            return Ok(None);
        }
        let metadata = thing_template_metadata_from_templates(&template_files, template_name)?
            .unwrap_or_default();
        let profile_name = modifier_payload_string(&flattened, MOD_PLAYER_PROFILE);
        let profile = if let Some(profile_name) = profile_name.as_deref() {
            provider
                .open(
                    re_core::path::with_extension(profile_name, ".npc"),
                    AssetClass::Misc,
                )
                .ok()
                .map(|blob| re_formats::parse_npc(&blob.bytes))
                .unwrap_or_default()
        } else {
            re_formats::PlayerProfile::default()
        };
        let npc_items = profile
            .items
            .iter()
            .map(|item| NpcStartingItem {
                template_name: item.template_name.clone(),
                slot_name: item.slot_name.clone(),
            })
            .collect::<Vec<_>>();
        let mut starting_items = Vec::new();
        let weapon_tag = actor_has_weapon_tag(provider, self, &flattened);
        let mut made_first = append_profile_starting_items(
            &template_files,
            actor_guid,
            weapon_tag,
            &npc_items,
            &mut starting_items,
        )?;
        let default_weapon_template = modifier_payload_string(&flattened, MOD_ACTOR_DEFAULT_WEAPON);
        if default_weapon_template
            .as_deref()
            .is_some_and(|name| find_not_template(&template_files, name).is_some())
        {
            made_first.push(crate::templates::MadeFirst::UnarmedWeapon);
        }
        let mut health_bits = actor_stat_bits(thing_type, Some(&flattened), MOD_ACTOR_HEALTH)
            .unwrap_or_else(|| ACTOR_DEFAULT_HEALTH.to_bits());
        let mut max_health_bits = actor_max_health_bits(thing_type, Some(&flattened))
            .unwrap_or_else(|| ACTOR_DEFAULT_HEALTH.to_bits());
        let mut base_stat_bits = actor_base_stat_bits(thing_type, Some(&flattened));
        let mut soak_bits = actor_soak_bits(thing_type, Some(&flattened));
        apply_player_profile_stats(&profile, &mut base_stat_bits, &mut soak_bits);
        if let Some(max_health) = profile.max_health {
            max_health_bits = max_health.to_bits();
        }
        if let Some(health) = profile.health {
            health_bits = health.to_bits();
        }
        let render_refs = crate::templates::render_refs_from_modifiers(&flattened);
        Ok(Some(PlayerTemplateRuntimePlan {
            actor_guid,
            template_name: template.name.clone(),
            profile_name,
            profile,
            thing_type,
            thing_flags: metadata.thing_flags.unwrap_or(0) as i32,
            actor_flags: actor_start_flags(thing_type, Some(&flattened)).unwrap_or(0),
            collide_type: metadata.collide_type,
            collide_radius_bits: metadata.collide_radius_bits,
            collide_height_bits: metadata.collide_height_bits,
            health_bits,
            max_health_bits,
            base_stat_bits,
            soak_bits,
            archetype: actor_archetype(thing_type, Some(&flattened)),
            default_weapon_template,
            starting_items,
            made_first,
            unarmed_guid: None,
            overlay_guid: None,
            head_model_name: render_refs
                .has_head_model_ref
                .then_some(render_refs.head_model_name),
        }))
    }

    pub fn item_template_metadata_catalog(
        &mut self,
        provider: &AssetProvider,
    ) -> Result<Vec<(String, ThingTemplateMetadata)>, DataError> {
        if let Some(catalog) = &self.item_template_metadata_catalog {
            return Ok(catalog.clone());
        }
        let template_files = self.template_files(provider)?;
        let mut seen = BTreeSet::new();
        let mut catalog = Vec::new();
        for template in template_files.iter().flat_map(|file| file.templates.iter()) {
            let key = template.name.to_ascii_lowercase();
            if !seen.insert(key) {
                continue;
            }
            let Some(metadata) =
                thing_template_metadata_from_templates(&template_files, &template.name)?
            else {
                continue;
            };
            if matches!(metadata.thing_type, Some(1 | 5 | 6)) {
                catalog.push((template.name.clone(), metadata));
            }
        }
        self.item_template_metadata_catalog = Some(catalog.clone());
        Ok(catalog)
    }

    pub fn thing_template_metadata_catalog(
        &mut self,
        provider: &AssetProvider,
    ) -> Result<Vec<(String, ThingTemplateMetadata)>, DataError> {
        if let Some(catalog) = &self.thing_template_metadata_catalog {
            return Ok(catalog.clone());
        }
        let template_files = self.template_files(provider)?;
        let mut seen = BTreeSet::new();
        let mut catalog = Vec::new();
        for template in template_files.iter().flat_map(|file| file.templates.iter()) {
            let key = template.name.to_ascii_lowercase();
            if !seen.insert(key) {
                continue;
            }
            let Some(mut metadata) =
                thing_template_metadata_from_templates(&template_files, &template.name)?
            else {
                continue;
            };
            if is_actor_render_thing_type(metadata.thing_type) {
                let flattened = flatten_not_template_modifiers(&template_files, template)?;
                metadata.actor_weapon_tag = actor_has_weapon_tag(provider, self, &flattened);
            }
            catalog.push((template.name.clone(), metadata));
        }
        self.thing_template_metadata_catalog = Some(catalog.clone());
        Ok(catalog)
    }

    /// How an actor of each template behaves when a script makes one.
    pub fn actor_ai_catalog(
        &mut self,
        provider: &AssetProvider,
    ) -> Result<std::sync::Arc<Vec<RenderSceneActorAiPlan>>, DataError> {
        if let Some(catalog) = &self.actor_ai_catalog {
            return Ok(catalog.clone());
        }
        let template_files = self.template_files(provider)?;
        let mut seen = BTreeSet::new();
        let mut catalog = Vec::new();
        for template in template_files.iter().flat_map(|file| file.templates.iter()) {
            if !seen.insert(template.name.to_ascii_lowercase()) {
                continue;
            }
            let flattened = flatten_not_template_modifiers(&template_files, template)?;
            let thing_type = crate::templates::find_template_thing_type(&flattened);
            catalog.extend(actor_ai_plan(
                provider,
                self,
                0,
                0,
                Some(template.name.clone()),
                thing_type,
                Some(&flattened),
            ));
        }
        let catalog = std::sync::Arc::new(catalog);
        self.actor_ai_catalog = Some(catalog.clone());
        Ok(catalog)
    }

    pub fn projectile_template_combat_stats(
        &mut self,
        provider: &AssetProvider,
        template_name: &str,
    ) -> Result<Option<ProjectileTemplateCombatStats>, DataError> {
        let template_files = self.template_files(provider)?;
        projectile_template_combat_stats(&template_files, template_name)
    }

    /// The trail a weapon of the template draws, if it has one.
    pub fn weapon_trail(
        &mut self,
        provider: &AssetProvider,
        template_name: &str,
    ) -> Result<Option<WeaponTrail>, DataError> {
        let key = template_name.to_ascii_lowercase();
        if let Some(trail) = self.weapon_trails.get(&key) {
            return Ok(trail.clone());
        }
        let template_files = self.template_files(provider)?;
        let trail = weapon_trail(&template_files, template_name)?;
        self.weapon_trails.insert(key, trail.clone());
        Ok(trail)
    }

    pub fn weapon_template_combat_stats(
        &mut self,
        provider: &AssetProvider,
        template_name: &str,
    ) -> Result<Option<WeaponTemplateCombatStats>, DataError> {
        let key = template_name.to_ascii_lowercase();
        if let Some(stats) = self.weapon_combat_stats.get(&key) {
            return Ok(stats.clone());
        }
        let template_files = self.template_files(provider)?;
        let stats = weapon_template_combat_stats_from_templates(&template_files, template_name)?;
        self.weapon_combat_stats.insert(key, stats.clone());
        Ok(stats)
    }
}
