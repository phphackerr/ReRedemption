//! Values, records, events and world commands exchanged between scripts and the game.

use super::*;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct CodexHostAbiScan {
    pub ready: bool,
    pub(crate) catalog_ready: bool,
    pub(crate) stub_dispatch_ready: bool,
    pub(crate) runtime_dispatch_ready: bool,
    pub(crate) class_count: usize,
    pub(crate) native_method_count: usize,
    pub(crate) unique_method_count: usize,
    pub(crate) duplicate_method_count: usize,
    pub(crate) stub_dispatch_returnable_methods: usize,
    pub(crate) stub_dispatch_unreturnable_methods: usize,
    pub(crate) descriptor_ok_count: usize,
    pub(crate) descriptor_failed_count: usize,
    pub(crate) static_method_count: usize,
    pub(crate) instance_method_count: usize,
    pub(crate) private_method_count: usize,
    pub(crate) void_return_count: usize,
    pub(crate) int_return_count: usize,
    pub(crate) float_return_count: usize,
    pub(crate) boolean_return_count: usize,
    pub(crate) object_return_count: usize,
    pub(crate) array_return_count: usize,
    pub(crate) methods_with_int_params: usize,
    pub(crate) methods_with_float_params: usize,
    pub(crate) methods_with_string_params: usize,
    pub(crate) methods_with_array_params: usize,
    pub(crate) total_parameter_slots: u32,
    pub(crate) max_parameter_slots: u32,
    pub(crate) max_parameter_count: usize,
    pub(crate) sample_camera_set_shot_ok: bool,
    pub(crate) sample_quest_load_ok: bool,
    pub(crate) sample_collision_things_in_sphere_ok: bool,
    pub(crate) sample_stub_dispatch_ok: bool,
    pub(crate) sample_runtime_quest_ok: bool,
    pub(crate) sample_runtime_timer_ok: bool,
    pub(crate) sample_runtime_world_state_ok: bool,
    pub(crate) sample_ok: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct RuntimeSequenceExitDefault {
    pub(crate) closed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RuntimeTeleporterHostState {
    pub(crate) creator_guid: i32,
    pub(crate) paired_guid: i32,
    pub(crate) destination_location: i32,
    pub(crate) direction: bool,
    // gameTime + expireTime is stored in the slot and serialized, but nothing
    // in gameplay reads it. Preserve it as inert persistent metadata; do not
    // synthesize expiry.
    pub(crate) expire_time: i32,
    pub(crate) flags: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RuntimeActorEffectHostState {
    pub(crate) actor_guid: i32,
    pub(crate) effect_name: Option<u32>,
    pub(crate) level: i32,
    pub(crate) by_value: bool,
    pub(crate) value_bits: u32,
    pub(crate) int_param: i32,
    pub(crate) float_param_bits: u32,
    pub(crate) flags: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RuntimeQuestState {
    pub flags: i32,
    pub items: BTreeMap<i32, RuntimeQuestItemState>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RuntimeQuestItemState {
    pub flags: i32,
    pub(crate) num_steps: i32,
    pub(crate) cur_step: i32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct RuntimeTimerState {
    pub delay_ms: i32,
    pub params: [u32; 4],
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct RuntimeTimerEntry {
    pub script_guid: i32,
    pub timer_id: i32,
    pub delay_ms: i32,
    pub params: [u32; 4],
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct RuntimeCaptureEntry {
    pub script_guid: i32,
    pub thing_guid: i32,
    pub(crate) capture_id: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeConversationEvent {
    Execute {
        script_guid: i32,
        conversation_name: Option<u32>,
        conversation_file: Option<u32>,
        flags: i32,
        starter_guid: i32,
        npc_guid: i32,
    },
    Begin {
        script_guid: i32,
        flags: i32,
        starter_guid: i32,
    },
    End {
        script_guid: i32,
        flags: i32,
        starter_guid: i32,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RuntimeBuySellStockItem {
    pub source: BuyItemSource,
    pub stock: i32,
    pub(crate) original_stock: i32,
    pub(crate) resolved: bool,
    pub(crate) resolved_template_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RuntimeBuySellPlace {
    pub(crate) place_id: u64,
    pub filename: String,
    pub(crate) keeper_guid: i32,
    pub description_id: u32,
    pub flags: i32,
    pub buy_rate_bits: u32,
    pub sell_rate_bits: u32,
    pub sell_flags: i32,
    pub shopper_guid: i32,
    pub(crate) execute_script_guid: i32,
    pub items: Vec<RuntimeBuySellStockItem>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeBuySellEvent {
    Execute {
        script_guid: i32,
        thing_guid: i32,
        shopper_guid: i32,
        flags: i32,
    },
    Add {
        script_guid: i32,
        filename: Option<u32>,
        thing_guid: i32,
        description_id: Option<u32>,
        flags: i32,
        buy_rate_bits: u32,
        sell_rate_bits: u32,
        sell_flags: i32,
    },
    Begin {
        script_guid: i32,
        flags: i32,
    },
    End {
        script_guid: i32,
        flags: i32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuntimeBuySellCloseOutcome {
    pub script_guid: i32,
    pub feedback_requested: bool,
    pub aborted: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RuntimeTextEvent {
    pub script_guid: i32,
    pub owner_guid: i32,
    pub thing_guid: i32,
    pub text_name: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuntimeActorDisciplineCastMetadata {
    pub discipline_name: u32,
    pub level: i32,
    pub flags: u32,
    pub motion_mode: i32,
    pub max_distance_bits: u32,
    pub resource_stat: i32,
    pub resource_cost_bits: u32,
    pub resource_sufficient: Option<bool>,
    pub recast_time_ms: i32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct RuntimeConsolePrintEvent {
    pub operation: crate::ConsoleOperation,
    pub client_guid: i32,
    pub flags: i32,
    pub message: Option<u32>,
    pub color: i32,
    pub localized: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RuntimeVideoEvent {
    pub script_guid: i32,
    pub bink_name: Option<u32>,
    pub id: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeEvent {
    pub class_name: String,
    pub method_name: String,
    pub descriptor: String,
    pub args: Vec<CodexHostValue>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct RuntimeActorDamageSoakInputs {
    pub soak_bits: [u32; 10],
    pub(crate) stamina_bits: u32,
    pub(crate) fortitude: f32,
    pub(crate) xsoak: f32,
    pub archetype: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeThingKind {
    Thing,
    Actor,
    Player,
    Item,
    Armor,
    Weapon,
    Region,
    Prop,
    Projectile,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RuntimeInventoryPlacement {
    pub slot_code: u32,
    pub grid_x: Option<u32>,
    pub grid_y: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RuntimeItemAcceptance {
    Inventory(RuntimeInventoryPlacement),
    Held,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuntimePurchaseOutcome {
    pub item_guid: i32,
    pub price: i32,
    pub remaining_stock: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimePurchaseFailure {
    Invalid,
    InsufficientGold,
    InventoryFull,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuntimeSellOutcome {
    pub item_guid: i32,
    pub price: i32,
}

impl RuntimeThingKind {
    pub(crate) fn from_codex_class_name(class_name: &str) -> Self {
        match class_name.rsplit('/').next().unwrap_or(class_name) {
            "CodexPlayer" => RuntimeThingKind::Player,
            "CodexActor" => RuntimeThingKind::Actor,
            "CodexArmor" => RuntimeThingKind::Armor,
            "CodexWeapon" => RuntimeThingKind::Weapon,
            "CodexItem" => RuntimeThingKind::Item,
            "CodexRegion" => RuntimeThingKind::Region,
            "CodexProp" => RuntimeThingKind::Prop,
            "CodexProjectile" => RuntimeThingKind::Projectile,
            _ => RuntimeThingKind::Thing,
        }
    }

    pub(crate) fn matches_query(self, queried: RuntimeThingKind) -> bool {
        match queried {
            RuntimeThingKind::Thing => true,
            RuntimeThingKind::Actor => {
                matches!(self, RuntimeThingKind::Actor | RuntimeThingKind::Player)
            }
            RuntimeThingKind::Item => matches!(
                self,
                RuntimeThingKind::Item | RuntimeThingKind::Armor | RuntimeThingKind::Weapon
            ),
            RuntimeThingKind::Player
            | RuntimeThingKind::Armor
            | RuntimeThingKind::Weapon
            | RuntimeThingKind::Region
            | RuntimeThingKind::Prop
            | RuntimeThingKind::Projectile => self == queried,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeWorldCommand {
    ModelPreload {
        model_name: Option<u32>,
    },
    TeleportPartyToConversation {
        actor_guid: i32,
        entrance_num: i32,
    },
    TeleportPartyToEntrance {
        actor_guid: i32,
        entrance_num: i32,
    },
    SoundCreateAtThing {
        sound_guid: i32,
        script_guid: i32,
        name: Option<u32>,
        min_dist_bits: u32,
        max_dist_bits: u32,
        volume: i32,
        pan: i32,
        flags: i32,
        thing_guid: i32,
    },
    SoundCreateLocal {
        sound_guid: i32,
        script_guid: i32,
        name: Option<u32>,
        volume: i32,
        pan: i32,
        flags: i32,
        client_guid: i32,
    },
    SoundCreateAtPos {
        sound_guid: i32,
        script_guid: i32,
        name: Option<u32>,
        min_dist_bits: u32,
        max_dist_bits: u32,
        volume: i32,
        pan: i32,
        flags: i32,
        position_bits: [u32; 3],
    },
    SoundPlayVoice {
        source_guid: i32,
        voice_id: Option<u32>,
        volume: i32,
    },
    SoundStop {
        sound_guid: i32,
    },
    SoundStartMusic {
        name: Option<u32>,
        volume: i32,
    },
    SoundStopMusic,
    SoundSetMusicVolume {
        volume: i32,
    },
    SoundStartAmbient {
        name: Option<u32>,
        volume: i32,
    },
    SoundStopAmbient,
    SoundSetAmbientVolume {
        volume: i32,
    },
    MaterialSetFrame {
        material: Option<u32>,
        frame: i32,
    },
    LightStyleSetEnabled {
        light_style: i32,
        enabled: bool,
    },
    ThingLookAtThing {
        thing_guid: i32,
        target_guid: i32,
    },
    ThingLookAtPos {
        thing_guid: i32,
        position_array: Option<u32>,
        position_bits: Option<[u32; 3]>,
    },
    ThingPlayMotionSetMode {
        thing_guid: i32,
        motion_set_mode: i32,
        motion: bool,
        speed_bits: u32,
    },
    ThingRotatePivot {
        thing_guid: i32,
        frame_num: i32,
        duration_bits: u32,
    },
    ThingMoveToFrame {
        thing_guid: i32,
        frame_num: i32,
        speed_bits: u32,
    },
    ThingAllocateFrames {
        thing_guid: i32,
        old_frame_count: i32,
        new_frame_count: i32,
    },
    ThingClearFrames {
        thing_guid: i32,
        old_frame_count: i32,
    },
    ThingSetFramePosition {
        thing_guid: i32,
        frame_num: i32,
        position_array: Option<u32>,
        position_bits: Option<[u32; 3]>,
    },
    ThingSetFrameOrientation {
        thing_guid: i32,
        frame_num: i32,
        orientation_array: Option<u32>,
        orientation_bits: Option<[u32; 3]>,
    },
    ThingStop {
        thing_guid: i32,
    },
    ThingStopMotion {
        thing_guid: i32,
    },
    ThingStopAction {
        thing_guid: i32,
    },
    ThingSetAnimationsFrozen {
        thing_guid: i32,
        old_state: bool,
        new_state: bool,
    },
    ThingSetEmitterEnabled {
        thing_guid: i32,
        enabled: bool,
    },
    ThingTrigger {
        thing_guid: i32,
        triggerer_guid: i32,
        trigger_id: i32,
        params: [u32; 4],
    },
    ThingAttach {
        thing_guid: i32,
        attach_guid: i32,
        attach_bone: i32,
        offset_array: Option<u32>,
        offset_bits: Option<[u32; 3]>,
        flags: i32,
    },
    ThingDetach {
        thing_guid: i32,
        detach_guid: i32,
        autoremove: bool,
    },
    ThingFireProjectileAtThing {
        owner_guid: i32,
        projectile_guid: i32,
        template_name: Option<u32>,
        target_guid: i32,
        fire_offset_array: Option<u32>,
        fire_offset_bits: Option<[u32; 3]>,
    },
    ThingFireProjectileAtPos {
        owner_guid: i32,
        projectile_guid: i32,
        template_name: Option<u32>,
        target_position_array: Option<u32>,
        target_position_bits: Option<[u32; 3]>,
        fire_offset_array: Option<u32>,
        fire_offset_bits: Option<[u32; 3]>,
    },
    ProjectileSetFlags {
        projectile_guid: i32,
        old_flags: i32,
        new_flags: i32,
        changed_flags: i32,
    },
    ProjectileSetDamage {
        projectile_guid: i32,
        old_damage: i32,
        new_damage: i32,
    },
    ProjectileSetDamageType {
        projectile_guid: i32,
        old_damage_type: i32,
        new_damage_type: i32,
    },
    ProjectileSetOwner {
        projectile_guid: i32,
        old_owner_guid: i32,
        new_owner_guid: i32,
    },
    ActorOverrideWeapon {
        actor_guid: i32,
        /// The guid the override weapon took when it was made.
        weapon_guid: i32,
        weapon_template: Option<u32>,
        remove_shield: bool,
        remove_hands: bool,
    },
    ThingSpawn {
        owner_guid: i32,
        spawned_guid: i32,
        template_name: Option<u32>,
        near_distance_bits: Option<u32>,
        near_flags: Option<i32>,
    },
    ThingSetFlags {
        thing_guid: i32,
        old_flags: i32,
        new_flags: i32,
        changed_flags: i32,
    },
    ThingClearFlags {
        thing_guid: i32,
        old_flags: i32,
        new_flags: i32,
        changed_flags: i32,
    },
    ThingSetRenderFlags {
        thing_guid: i32,
        old_flags: i32,
        new_flags: i32,
        changed_flags: i32,
    },
    ThingClearRenderFlags {
        thing_guid: i32,
        old_flags: i32,
        new_flags: i32,
        changed_flags: i32,
    },
    ThingSetPhysicsFlags {
        thing_guid: i32,
        old_flags: i32,
        new_flags: i32,
        changed_flags: i32,
    },
    ThingClearPhysicsFlags {
        thing_guid: i32,
        old_flags: i32,
        new_flags: i32,
        changed_flags: i32,
    },
    ThingSetExpireTime {
        thing_guid: i32,
        old_expire_time: i32,
        new_expire_time: i32,
    },
    ThingSetMoveType {
        thing_guid: i32,
        old_move_type: i32,
        new_move_type: i32,
    },
    ThingSetCollideType {
        thing_guid: i32,
        old_collide_type: i32,
        new_collide_type: i32,
    },
    ThingSetCollideRadius {
        thing_guid: i32,
        old_radius_bits: u32,
        new_radius_bits: u32,
    },
    ThingSetCollideHeight {
        thing_guid: i32,
        old_height_bits: u32,
        new_height_bits: u32,
    },
    ThingSetVelocity {
        thing_guid: i32,
        velocity_array: Option<u32>,
        velocity_bits: Option<[u32; 3]>,
        rotational: bool,
    },
    ThingSetDescriptionId {
        thing_guid: i32,
        old_description_id: Option<u32>,
        new_description_id: Option<u32>,
    },
    ItemSetFlags {
        item_guid: i32,
        old_flags: i32,
        new_flags: i32,
        changed_flags: i32,
    },
    ItemClearFlags {
        item_guid: i32,
        old_flags: i32,
        new_flags: i32,
        changed_flags: i32,
    },
    ActorSetFlags {
        actor_guid: i32,
        old_flags: i32,
        new_flags: i32,
        changed_flags: i32,
        flags2: bool,
    },
    ActorClearFlags {
        actor_guid: i32,
        old_flags: i32,
        new_flags: i32,
        changed_flags: i32,
        flags2: bool,
    },
    ActorSendToPos {
        actor_guid: i32,
        position_array: Option<u32>,
        position_bits: Option<[u32; 3]>,
        speed_bits: u32,
    },
    ActorStopAction {
        actor_guid: i32,
    },
    ActorFeed {
        actor_guid: i32,
        target_guid: i32,
    },
    ActorStopFeeding {
        actor_guid: i32,
    },
    /// An actor goes to a thing and uses it.
    ActorUse {
        actor_guid: i32,
        target_guid: i32,
    },
    ActorEnableWeapon {
        actor_guid: i32,
        enable: bool,
    },
    ActorEnableShield {
        actor_guid: i32,
        enable: bool,
    },
    ActorEnableArmor {
        actor_guid: i32,
        enable: bool,
    },
    ActorSetNoItemArmor {
        actor_guid: i32,
        armor_template: Option<u32>,
    },
    ActorCancelOverrideWeapon {
        actor_guid: i32,
    },
    ActorAddToInventory {
        actor_guid: i32,
        item_guid: i32,
    },
    ActorHoldItem {
        actor_guid: i32,
        item_guid: i32,
    },
    ActorAddGold {
        actor_guid: i32,
        delta: i32,
        /// The money lay in a bag the actor took up.
        picked_up: bool,
    },
    ActorRemoveFromInventory {
        actor_guid: i32,
        item_guid: i32,
    },
    ThingFoley {
        thing_guid: i32,
        mode: u32,
    },
    ThingReturnToWorld {
        thing_guid: i32,
    },
    ActorSetHealth {
        actor_guid: i32,
        old_health_bits: u32,
        new_health_bits: u32,
    },
    ActorSetMaxHealth {
        actor_guid: i32,
        old_max_health_bits: u32,
        new_max_health_bits: u32,
    },
    ActorSetBaseSoak {
        actor_guid: i32,
        soak_index: i32,
        old_soak_bits: u32,
        new_soak_bits: u32,
    },
    ActorSetStat {
        actor_guid: i32,
        stat: i32,
        old_stat_bits: u32,
        new_stat_bits: u32,
    },
    ActorSetBaseStat {
        actor_guid: i32,
        stat: i32,
        old_stat_bits: u32,
        new_stat_bits: u32,
    },
    ActorDamage {
        actor_guid: i32,
        old_health_bits: u32,
        new_health_bits: u32,
        damage_bits: u32,
        damage_type: i32,
        damager_guid: i32,
    },
    ActorSetDisciplineLevel {
        actor_guid: i32,
        discipline_name: Option<u32>,
        level: i32,
    },
    ActorSetDisciplineSlot {
        actor_guid: i32,
        discipline_name: Option<u32>,
        slot: i32,
    },
    ActorSetFrenzyState {
        actor_guid: i32,
        old_state: bool,
        new_state: bool,
    },
    ActorSetRestrained {
        actor_guid: i32,
        old_state: bool,
        new_state: bool,
    },
    ActorSetStill {
        actor_guid: i32,
        old_state: bool,
        new_state: bool,
    },
    ActorSetTarget {
        actor_guid: i32,
        target_guid: i32,
    },
    ActorSetAiMode {
        actor_guid: i32,
        old_mode: Option<i32>,
        new_mode: i32,
    },
    ActorSetAiModeLocked {
        actor_guid: i32,
        old_state: bool,
        new_state: bool,
    },
    ActorActionAttack {
        actor_guid: i32,
        target_guid: i32,
        attack_mode: i32,
        control_mod: i32,
    },
    ActorActionCast {
        actor_guid: i32,
        target_guid: i32,
        source_item_guid: i32,
        discipline_name: Option<u32>,
        level: i32,
        flags: u32,
        cast_motion_mode: i32,
        max_distance_bits: u32,
        resource_stat: i32,
        resource_cost_bits: u32,
        resource_sufficient: Option<bool>,
        recast_time_ms: i32,
    },
    ActorActionCastPos {
        actor_guid: i32,
        position_array: Option<u32>,
        position_bits: Option<[u32; 3]>,
        discipline_name: Option<u32>,
        level: i32,
        flags: u32,
        cast_motion_mode: i32,
        max_distance_bits: u32,
        resource_stat: i32,
        resource_cost_bits: u32,
        resource_sufficient: Option<bool>,
        recast_time_ms: i32,
    },
    AiSetMainFlags {
        old_flags: i32,
        new_flags: i32,
        changed_flags: i32,
    },
    AiClearMainFlags {
        old_flags: i32,
        new_flags: i32,
        changed_flags: i32,
    },
    ActorSetTeam {
        actor_guid: i32,
        teams: ActorTeams,
    },
    ActorSetType {
        actor_guid: i32,
        old_type: i32,
        new_type: i32,
    },
    ActorShapeShift {
        actor_guid: i32,
        template_name: Option<u32>,
        flags: i32,
        original_template_name: Option<u32>,
    },
    ActorEndShapeShift {
        actor_guid: i32,
        old_template_name: Option<u32>,
        restored_template_name: Option<u32>,
    },
    ActorAddEffect {
        actor_guid: i32,
        effect_guid: i32,
        effect_name: Option<u32>,
        duration: i32,
        level: i32,
        creator_guid: i32,
        flags: i32,
        weapon_guid: i32,
        weapon_value_bits: u32,
    },
    ActorAddEffectValue {
        actor_guid: i32,
        effect_guid: i32,
        effect_name: Option<u32>,
        duration: i32,
        value_bits: u32,
        creator_guid: i32,
        flags: i32,
        int_param: i32,
        float_param_bits: u32,
    },
    ActorRemoveEffect {
        actor_guid: i32,
        effect_guid: i32,
        effect_name: Option<u32>,
    },
    ActorExpandEffect {
        actor_guid: i32,
        effect_guid: i32,
        duration: i32,
        append_duration: bool,
    },
    ThingRemove {
        thing_guid: i32,
    },
    ThingSetPosition {
        thing_guid: i32,
        position_array: Option<u32>,
        position_bits: Option<[u32; 3]>,
    },
    ThingSetOrientation {
        thing_guid: i32,
        orientation_array: Option<u32>,
        orientation_bits: Option<[u32; 3]>,
    },
    ThingSetModel {
        thing_guid: i32,
        model_name: Option<u32>,
    },
    ThingSetFoley {
        thing_guid: i32,
        foley_name: Option<u32>,
    },
    ThingSetAlpha {
        thing_guid: i32,
        alpha_bits: u32,
        ramp_time_bits: u32,
    },
    ThingSetShell {
        thing_guid: i32,
        material_name: Option<u32>,
        flags: i32,
        start_alpha_bits: u32,
        end_alpha_bits: u32,
        ramp_time_bits: u32,
        scale_bits: u32,
    },
    ThingEndShell {
        thing_guid: i32,
    },
    ThingSetScale {
        thing_guid: i32,
        scale_bits: Option<u32>,
        scale_array: Option<u32>,
        scale_vector_bits: Option<[u32; 3]>,
        ramp_time_bits: u32,
    },
    PlayerSetCurrent {
        player_guid: i32,
    },
    PlayerSetPartyMode {
        player_guid: i32,
        old_mode: i32,
        new_mode: i32,
    },
    PlayerSetHeadModel {
        player_guid: i32,
        head_model_name: Option<u32>,
    },
    PlayerSetName {
        player_guid: i32,
        name: Option<u32>,
    },
    PlayerAwardExperience {
        player_guid: i32,
        xp: i32,
    },
    PlayerAwardPartyExperience {
        xp: i32,
    },
    PlayerSetGroupLevel {
        player_guid: i32,
        group_name: Option<u32>,
        old_level: i32,
        new_level: i32,
    },
    PlayerSetDisciplineState {
        player_guid: i32,
        discipline_name: Option<u32>,
        old_state: bool,
        new_state: bool,
    },
    PlayerAddToParty {
        player_guid: i32,
    },
    PlayerRemoveFromParty {
        player_guid: i32,
    },
    SequenceChangeChronicle {
        chronicle_name: Option<u32>,
    },
    SequenceChangeScene {
        location: Option<u32>,
        scene: Option<u32>,
    },
    SequenceChangeExit {
        location: Option<u32>,
        exit_num: i32,
        to_location: Option<u32>,
        entrance_num: i32,
    },
    SequenceCloseExit {
        location: Option<u32>,
        exit_num: i32,
    },
    SequenceOpenExit {
        location: Option<u32>,
        exit_num: i32,
    },
    SequenceJump {
        location: Option<u32>,
        entrance_num: i32,
    },
    SequenceTakeExit {
        exit_num: i32,
        actor_guid: i32,
    },
    SequenceEndGame,
    SequenceSetupAdvance {
        location: Option<u32>,
        scene: Option<u32>,
        entrance_num: i32,
    },
    WeatherChanged,
    SequenceSetReviveLocation {
        location: i32,
        entrance: i32,
    },
    SequenceSetPortalLocation {
        location: i32,
        entrance: i32,
    },
    SequenceSetNssIndex {
        old_index: i32,
        new_index: i32,
    },
    SequenceAdvance {
        player_guid: i32,
    },
    /// Opens the vault (item storage) screen for the client `client_guid`.
    SequenceVault {
        client_guid: i32,
    },
    /// Opens the screen a game is saved from.
    SequenceSaveGame,
    SequenceCreateTeleporter {
        creator_guid: i32,
        in_guid: i32,
        out_guid: i32,
        in_location: i32,
        out_location: i32,
        portal_entrance: i32,
        expire_time: i32,
        flags: i32,
    },
    SequenceActivateTeleporter {
        teleporter_guid: i32,
        paired_guid: i32,
        destination_location: i32,
        direction: bool,
        player_guid: i32,
    },
    SequenceClearTeleporter {
        endpoint_guid: i32,
        paired_guid: i32,
    },
    MessageRemoveBySystemId {
        system_id: i32,
    },
    ChronicleSetFlag {
        flag_num: i32,
        old_value: bool,
    },
    ChronicleClearFlag {
        flag_num: i32,
        old_value: bool,
    },
    ChronicleToggleFlag {
        flag_num: i32,
        old_value: bool,
        new_value: bool,
    },
    ChronicleClearAllFlags,
    CameraFade {
        fade_guid: i32,
        client_guid: i32,
        initial_bits: u32,
        target_bits: u32,
        fade_time_bits: u32,
        bounce: bool,
    },
    CameraFlash {
        flash_guid: i32,
        client_guid: i32,
        initial_bits: u32,
        target_bits: u32,
        fade_time_bits: u32,
        color: i32,
        bounce: bool,
    },
    CameraFilter {
        filter_guid: i32,
        client_guid: i32,
        filter_time_bits: u32,
        color: i32,
    },
    CameraSetupCutscene {
        client_guid: i32,
        target0_guid: i32,
        target1_guid: i32,
    },
    CameraSetShot {
        client_guid: i32,
        shot: i32,
        angle: i32,
        distance: i32,
        side: i32,
        lerp_time_bits: u32,
    },
    CameraRelease {
        client_guid: i32,
    },
    /// A script takes the camera and leaves it where it is.
    CameraHold {
        client_guid: i32,
    },
    CameraPlayPath {
        client_guid: i32,
        script_guid: i32,
        path_name: Option<u32>,
        speed_bits: u32,
    },
    CameraClearAllEffects {
        client_guid: i32,
    },
}

/// The side an actor is on, and the one it goes back to when what turned it wears off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActorTeams {
    pub now: u8,
    pub own: u8,
}

/// A clan of vampires, as scripts ask of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Clan {
    pub(crate) name: String,
    /// The name players read.
    pub(crate) title: String,
    pub(crate) beckons: Option<String>,
    pub(crate) shape: Option<String>,
}

impl Clan {
    /// The number scripts know the clan by.
    pub(crate) fn number(&self) -> i32 {
        const NUMBERED: [&str; 15] = [
            "brujah",
            "cappadocian",
            "gangrel",
            "nosferatu",
            "toreador",
            "assamite",
            "giovanni",
            "lasombra",
            "malkavian",
            "ravnos",
            "setite",
            "tremere",
            "tzimisce",
            "ventrue",
            "caitiff",
        ];
        NUMBERED
            .iter()
            .position(|name| self.name.eq_ignore_ascii_case(name))
            .unwrap_or(NUMBERED.len()) as i32
            + 1
    }
}
