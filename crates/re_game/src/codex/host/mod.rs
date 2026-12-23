use crate::{DataError, RuntimeItemTemplateEffectState, ThingTemplateMetadata};
use re_assets::{AssetClass, AssetProvider};
pub use re_codex::abi::*;
use re_core::normalize_asset_path;
use re_core::rng::SharedRandom;
use re_formats::{
    BuyCatalog, BuyCatalogItem, BuyItemSource, DisciplineDefinition, DisciplineDefinitionTable,
    EffectDefinition, EffectDefinitionTable, QuestDefinition, TreasureCatalog,
    find_discipline_definition, find_effect_definition,
};
use re_scene::ThingItemRequirementMetadata;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

mod actors;
mod args;
mod audio;
mod aura;
mod camera;
mod catalog;
pub(crate) mod catalogs;
mod combat;
mod conversation;
mod disciplines;
mod dispatch;
mod effects;
mod flags;
mod floors;
mod inventory;
mod misc;
mod party;
mod quests;
mod search;
mod shop;
mod sides;
mod things;
mod timers;
mod types;

pub(crate) use args::*;
pub(crate) use catalog::*;
pub use flags::{ChronicleFlags, ChronicleMemory, ChronicleState, LocationFlags};
pub(crate) use floors::Floors;
pub use types::*;

const CODEX_GAME_NATIVE_METHOD_COUNT: usize = 447;
const CODEX_GAME_CLASS_COUNT: usize = 17;
const THING_AF_INVUL: i32 = 0x0000_0001;
const THING_AF_INVULTOPHYSICAL: i32 = 0x0000_0002;
const THING_AF_DEAD: i32 = 0x1000_0000;
const PLAYER_EXPERIENCE_MAX: i32 = 100_000_000;

fn player_experience_add(current: i32, delta: i32) -> i32 {
    current.wrapping_add(delta).clamp(0, PLAYER_EXPERIENCE_MAX)
}
pub const THING_FLAG_REMOVE: i32 = 0x0100_0000;
const DAMAGE_TYPE_NORMAL: i32 = 0;
const DAMAGE_TYPE_LETHAL: i32 = 1;
const DAMAGE_TYPE_AGGRAVATED: i32 = 2;
const DEFAULT_ACTOR_MAX_HEALTH: f32 = 100.0;
const DEFAULT_PLAYER_NAME: &str = "Player";
const ERROR_PLAYER_NAME: &str = "***ERR:PlayerName***";

/// A piece that plays on and on, unnamed when none does.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Track {
    pub name: String,
    pub volume: i32,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Playing {
    pub music: Track,
    pub ambient: Track,
}

/// The guid the next thing, or the next effect, made in the game takes. One counter of each
/// serves every scene layer and every scene, as one serves the whole game, and a save keeps it.
#[derive(Debug, Clone)]
pub struct GuidCounter(std::sync::Arc<std::sync::atomic::AtomicU32>);

impl Default for GuidCounter {
    fn default() -> Self {
        Self(std::sync::Arc::new(std::sync::atomic::AtomicU32::new(1)))
    }
}

impl GuidCounter {
    /// Takes the next guid. The counter never gives 0.
    pub fn take(&self) -> u32 {
        use std::sync::atomic::Ordering;
        let mut guid = self.0.fetch_add(1, Ordering::Relaxed);
        if guid == 0 {
            guid = self.0.fetch_add(1, Ordering::Relaxed);
        }
        guid
    }

    /// The guid the next thing will take.
    pub fn next(&self) -> u32 {
        self.0.load(std::sync::atomic::Ordering::Relaxed).max(1)
    }

    pub fn set(&self, next: u32) {
        self.0
            .store(next.max(1), std::sync::atomic::Ordering::Relaxed);
    }

    /// Gives the things of a freshly loaded scene their guids, in the order the scene lists
    /// them. A weapon an actor's template gives it is made with the actor and takes the guid
    /// just before the actor's. Once all the things of a scene layer are made, its actors take
    /// up their weapons in turn, and a weapon with an overlay, such as a trail, makes it then.
    /// `layer_offsets` gives where each scene layer's things begin.
    pub fn number_scene(
        &self,
        instances: &[re_scene::RenderSceneInstance],
        layer_offsets: &[usize],
    ) -> re_scene::templates::ThingGuids {
        let mut things: Vec<_> = instances.iter().collect();
        things.sort_by_key(|instance| instance.thing_index);
        let mut guids = re_scene::templates::ThingGuids::default();
        let mut start = 0;
        while start < things.len() {
            let layer = layer_offsets
                .iter()
                .rposition(|&offset| offset <= things[start].thing_index);
            let end = layer_offsets
                .get(layer.map_or(0, |layer| layer + 1))
                .map_or(things.len(), |&next| {
                    things.partition_point(|instance| instance.thing_index < next)
                })
                .max(start + 1);
            let layer = &things[start..end];
            for instance in layer {
                // What the thing's template makes takes guids while the thing is being made.
                let made = instance
                    .made_first
                    .iter()
                    .map(|&made| (made, self.take()))
                    .collect();
                guids.set_made(instance.thing_index, made);
                guids.insert(instance.thing_index, self.take());
            }
            for instance in layer.iter().filter(|instance| instance.weapon_overlay) {
                guids.set_overlay(instance.thing_index, self.take());
            }
            start = end;
        }
        guids
    }
}

/// What scripts asked of the game, one line for each call. See `RuntimeCodexHost::listen`.
pub type ScriptCallLog = std::sync::Arc<std::sync::Mutex<Vec<String>>>;

#[derive(Debug, Clone, Default)]
pub struct RuntimeCodexHost {
    stub: StubCodexHost,
    game_random: SharedRandom,
    /// What scripts draw from when they roll dice of their own.
    script_random: re_core::rng::SharedFastRandom,
    /// What scripts ask and are told, if anyone listens.
    listener: Option<ScriptCallLog>,
    quest_log: QuestLog,
    quest_definitions: BTreeMap<String, QuestDefinition>,
    timers: BTreeMap<(i32, i32), RuntimeTimerState>,
    captures_by_thing: BTreeMap<i32, BTreeMap<i32, i32>>,
    class_things_by_script: BTreeMap<i32, i32>,
    script_class_names_by_guid: BTreeMap<i32, String>,
    script_callbacks_by_guid: BTreeMap<i32, BTreeSet<String>>,
    direct_script_callbacks_by_thing: BTreeMap<(i32, String), Vec<i32>>,
    cast_ids_by_name: BTreeMap<String, i32>,
    thing_kinds_by_guid: BTreeMap<i32, RuntimeThingKind>,
    thing_template_names_by_guid: BTreeMap<i32, Option<u32>>,
    thing_owner_by_guid: BTreeMap<i32, i32>,
    /// The weapon each actor's template made for it to fight with when it holds none.
    actor_unarmed_weapon_by_guid: BTreeMap<i32, i32>,
    /// The overlay, such as a trail, each actor's weapon made when it became its weapon.
    actor_weapon_overlay_by_guid: BTreeMap<i32, i32>,
    /// The weapon a shape made for each actor that took it.
    actor_shape_weapon_by_guid: BTreeMap<i32, i32>,
    thing_flags_by_guid: BTreeMap<i32, i32>,
    thing_render_flags_by_guid: BTreeMap<i32, i32>,
    thing_attachment_by_child: BTreeMap<i32, (i32, i32)>,
    thing_attachment_children_by_parent: BTreeMap<i32, Vec<i32>>,
    thing_motion_tags_by_guid: BTreeMap<(i32, i32), (i32, [u32; 3])>,
    thing_physics_flags_by_guid: BTreeMap<i32, i32>,
    thing_expire_time_by_guid: BTreeMap<i32, i32>,
    thing_move_type_by_guid: BTreeMap<i32, i32>,
    thing_collide_type_by_guid: BTreeMap<i32, i32>,
    thing_collide_radius_bits_by_guid: BTreeMap<i32, u32>,
    thing_collide_height_bits_by_guid: BTreeMap<i32, u32>,
    projectile_flags_by_guid: BTreeMap<i32, i32>,
    projectile_damage_by_guid: BTreeMap<i32, i32>,
    projectile_damage_type_by_guid: BTreeMap<i32, i32>,
    projectile_template_defaults: BTreeMap<String, (i32, i32, i32)>,
    thing_template_defaults: BTreeMap<String, ThingTemplateMetadata>,
    projectile_owner_by_guid: BTreeMap<i32, i32>,
    thing_description_ids_by_guid: BTreeMap<i32, Option<u32>>,
    /// Where things are now, which is not where their frames are.
    thing_positions_by_guid: BTreeMap<i32, [u32; 3]>,
    thing_orientations_by_guid: BTreeMap<i32, [u32; 3]>,
    thing_frame_positions_by_guid: BTreeMap<i32, Vec<[u32; 3]>>,
    thing_frame_aux_vectors_by_guid: BTreeMap<i32, Vec<[u32; 3]>>,
    thing_velocity_bits_by_guid: BTreeMap<i32, [u32; 3]>,
    thing_rot_velocity_bits_by_guid: BTreeMap<i32, [u32; 3]>,
    thing_current_frames_by_guid: BTreeMap<i32, i32>,
    thing_goal_frames_by_guid: BTreeMap<i32, i32>,
    thing_animations_frozen_by_guid: BTreeMap<i32, bool>,
    item_flags_by_guid: BTreeMap<i32, i32>,
    item_charges_by_guid: BTreeMap<i32, i32>,
    item_value_by_guid: BTreeMap<i32, i32>,
    item_sell_mask_by_guid: BTreeMap<i32, u32>,
    item_template_effects_by_guid: BTreeMap<i32, Vec<RuntimeItemTemplateEffectState>>,
    item_inventory_owner_by_guid: BTreeMap<i32, i32>,
    item_inventory_slot_by_guid: BTreeMap<i32, u32>,
    item_equip_slot_mask_by_guid: BTreeMap<i32, u32>,
    item_inventory_allowed_grid_mask_by_guid: BTreeMap<i32, u32>,
    item_inventory_grid_width_by_guid: BTreeMap<i32, u32>,
    item_inventory_grid_height_by_guid: BTreeMap<i32, u32>,
    item_inventory_grid_x_by_guid: BTreeMap<i32, u32>,
    item_inventory_grid_y_by_guid: BTreeMap<i32, u32>,
    weapon_active_attack_mode_by_guid: BTreeMap<i32, u8>,
    weapon_attack_flags_by_guid: BTreeMap<i32, [u32; 2]>,
    item_category_by_guid: BTreeMap<i32, u32>,
    item_subtype_by_guid: BTreeMap<i32, u32>,
    item_requirements_by_guid: BTreeMap<i32, ([Option<ThingItemRequirementMetadata>; 10], u8)>,
    item_use_effect_names_by_guid: BTreeMap<i32, [u8; 32]>,
    item_use_effect_levels_by_guid: BTreeMap<i32, i32>,
    item_read_text_names_by_guid: BTreeMap<i32, [u8; 32]>,
    item_prev_inventory_item_by_guid: BTreeMap<i32, i32>,
    item_next_inventory_item_by_guid: BTreeMap<i32, i32>,
    actor_flags_by_guid: BTreeMap<i32, i32>,
    actor_flags2_by_guid: BTreeMap<i32, i32>,
    actor_health_by_guid: BTreeMap<i32, u32>,
    actor_max_health_by_guid: BTreeMap<i32, u32>,
    actor_gold_by_guid: BTreeMap<i32, i32>,
    actor_base_soak_bits_by_guid: BTreeMap<i32, [u32; 10]>,
    actor_soak_bits_by_guid: BTreeMap<i32, [u32; 10]>,
    actor_stats_by_guid: BTreeMap<(i32, i32), u32>,
    actor_base_stats_by_guid: BTreeMap<(i32, i32), u32>,
    aura_names: Vec<String>,
    /// The auras scripts gave, by number and text: [`re_save::traits::AURA_OWN_TEXT`] for a text
    /// that is none of the game's.
    actor_auras: BTreeMap<i32, (u8, String)>,
    actor_archetypes_by_guid: BTreeMap<i32, u8>,
    /// The teams of those who no longer have their template's.
    actor_teams: BTreeMap<i32, ActorTeams>,
    clans: std::sync::Arc<Vec<Clan>>,
    catalogs: GameCatalogs,
    /// The sectors of the scene and the searches scripts have going there.
    sectors: std::sync::Arc<Vec<re_scene::RenderLevelSectorTopologyPlan>>,
    searches: Vec<Option<search::Search>>,
    floors: std::sync::Arc<Floors>,
    /// How the actors scripts make behave, by template.
    template_ai: std::sync::Arc<Vec<re_scene::RenderSceneActorAiPlan>>,
    actor_first_inventory_item_by_guid: BTreeMap<i32, i32>,
    actor_held_item_by_guid: BTreeMap<i32, i32>,
    actor_override_saved_inventory_by_guid: BTreeMap<i32, (i32, i32)>,
    actor_no_item_armor_by_guid: BTreeMap<i32, Option<u32>>,
    /// The disciplines each actor has or may learn next; the one it came by last is first.
    actor_disciplines: BTreeMap<i32, Vec<ActorDiscipline>>,
    actor_selected_discipline_by_guid: BTreeMap<i32, Option<u32>>,
    discipline_definitions: DisciplineDefinitionTable,
    actor_ai_possessed_guids: BTreeSet<i32>,
    actor_frenzied_by_guid: BTreeMap<i32, bool>,
    actor_restrained_by_guid: BTreeMap<i32, bool>,
    actor_still_by_guid: BTreeMap<i32, bool>,
    actor_effects_by_guid: BTreeMap<i32, RuntimeActorEffectHostState>,
    actor_effect_guids_by_actor: BTreeMap<i32, Vec<i32>>,
    item_effect_guid_by_node: BTreeMap<(i32, usize), (i32, i32)>,
    actor_consumed_instant_effect_guids: BTreeSet<i32>,
    actor_hidden_effect_guids: BTreeSet<i32>,
    effect_definitions: EffectDefinitionTable,
    removed_thing_guids: BTreeSet<i32>,
    preloaded_models: BTreeSet<Option<u32>>,
    chronicle_flags: ChronicleFlags,
    open_exits: BTreeSet<(Option<u32>, i32)>,
    closed_exits: BTreeSet<(Option<u32>, i32)>,
    changed_exits: BTreeMap<(Option<u32>, i32), (Option<u32>, i32)>,
    location_flags: LocationFlags,
    saved_booleans: VecDeque<bool>,
    pub(crate) free_casting: bool,
    pub(crate) restore_stream: Option<re_save::nsw::ScriptInput>,
    pub(crate) save_stream: Option<Vec<u8>>,
    saved_ints: VecDeque<i32>,
    saved_floats: VecDeque<u32>,
    saved_strings: VecDeque<Option<u32>>,
    sequence_location_names_by_num: BTreeMap<i32, Option<u32>>,
    sequence_exit_defaults: BTreeMap<(String, i32), RuntimeSequenceExitDefault>,
    sequence_seeded_changed_exits: BTreeSet<(String, i32)>,
    sequence_seeded_open_exits: BTreeSet<(String, i32)>,
    sequence_seeded_closed_exits: BTreeSet<(String, i32)>,
    teleporters_by_endpoint: BTreeMap<i32, RuntimeTeleporterHostState>,
    conversation_names_by_file: BTreeMap<String, BTreeSet<String>>,
    conversation_events: Vec<RuntimeConversationEvent>,
    buy_catalogs_by_name: BTreeMap<String, BuyCatalog>,
    treasure_catalog: TreasureCatalog,
    treasure_random_state: u32,
    buy_sell_places: Vec<RuntimeBuySellPlace>,
    active_buy_sell_place_id: Option<u64>,
    next_buy_sell_place_id: u64,
    buy_sell_events: Vec<RuntimeBuySellEvent>,
    text_events: Vec<RuntimeTextEvent>,
    console_print_events: Vec<RuntimeConsolePrintEvent>,
    video_events: Vec<RuntimeVideoEvent>,
    world_commands: Vec<RuntimeWorldCommand>,
    unhandled_native_calls: Vec<RuntimeEvent>,
    strings_by_handle: BTreeMap<u32, String>,
    current_player_guid: i32,
    current_location: i32,
    sequence_location_seeded: bool,
    nss_index: i32,
    chronicle_info_flags: i32,
    actor_targets_by_guid: BTreeMap<i32, i32>,
    actor_ai_modes_by_guid: BTreeMap<i32, i32>,
    actor_ai_mode_locked_by_guid: BTreeMap<i32, bool>,
    actor_mind_flags_by_guid: BTreeMap<i32, i32>,
    actor_pet_slots_by_master: BTreeMap<i32, [i32; 4]>,
    actor_shape_shift_templates_by_guid: BTreeMap<i32, Option<u32>>,
    actor_shape_shift_original_templates_by_guid: BTreeMap<i32, Option<u32>>,
    player_head_models_by_guid: BTreeMap<i32, Option<u32>>,
    player_names_by_guid: BTreeMap<i32, Option<u32>>,
    player_experience_by_guid: BTreeMap<i32, i32>,
    player_group_levels_by_guid: BTreeMap<(i32, Option<u32>), i32>,
    player_discipline_states_by_guid: BTreeMap<(i32, Option<u32>), bool>,
    party_player_guids: Vec<i32>,
    party_roster_explicit: bool,
    chronicle: ChronicleMemory,
    next_sound_guid: i32,
    next_camera_effect_guid: i32,
    /// The counter effects take their guids from.
    effect_guids: GuidCounter,
    /// The counter strings made by the host take their handles from, so a handle means the same
    /// string in every scene layer that knows it.
    string_handles: GuidCounter,
    ai_main_flags: i32,
    /// The music and the ambience playing now, the same for every layer of a scene.
    playing: std::sync::Arc<std::sync::Mutex<Playing>>,
    voice_timing: crate::VoiceTimingCatalog,
    thing_guids: GuidCounter,
    pub(crate) calls: usize,
    pub(crate) real_calls: usize,
    pub(crate) fallback_calls: usize,
    pub(crate) fault_calls: usize,
}

fn runtime_thing_kind_from_type(game_type: u32) -> RuntimeThingKind {
    match game_type {
        0 => RuntimeThingKind::Actor,
        1 => RuntimeThingKind::Item,
        2 => RuntimeThingKind::Prop,
        4 => RuntimeThingKind::Projectile,
        5 => RuntimeThingKind::Weapon,
        6 => RuntimeThingKind::Armor,
        7 => RuntimeThingKind::Player,
        _ => RuntimeThingKind::Thing,
    }
}

impl CodexHost for RuntimeCodexHost {
    fn call_native(&mut self, call: CodexNativeCall<'_>) -> CodexNativeOutcome {
        self.calls += 1;
        let Some(method) =
            self.stub
                .catalog()
                .lookup(call.class_name, call.method_name, call.descriptor)
        else {
            self.fallback_calls += 1;
            return self.stub.call_native(call);
        };
        if method.static_method != call.static_method {
            self.fault_calls += 1;
            return CodexNativeOutcome::Fault;
        }
        let outcome = self.call_real(call);
        self.tell_listener(call, outcome);
        if let Some(outcome) = outcome {
            if outcome == CodexNativeOutcome::Fault {
                self.fault_calls += 1;
            } else {
                self.real_calls += 1;
            }
            return outcome;
        }
        self.record_unhandled_native_call(call);
        self.fallback_calls += 1;
        self.stub.call_native(call)
    }

    fn script_callback_targets_for_thing(
        &self,
        thing_guid: i32,
        callback_name: &str,
    ) -> Vec<ScriptCallbackTarget> {
        RuntimeCodexHost::script_callback_targets_for_thing(self, thing_guid, callback_name)
    }

    fn item_inventory_removal_context(&self, item_guid: i32) -> Option<(i32, bool, bool)> {
        if !matches!(
            self.thing_kinds_by_guid.get(&item_guid),
            Some(RuntimeThingKind::Item | RuntimeThingKind::Weapon | RuntimeThingKind::Armor)
        ) {
            return None;
        }
        let actor_guid = self
            .item_inventory_owner_by_guid
            .get(&item_guid)
            .copied()
            .or_else(|| {
                self.actor_held_item_by_guid
                    .iter()
                    .find_map(|(&actor_guid, &held_item_guid)| {
                        (held_item_guid == item_guid).then_some(actor_guid)
                    })
            })?;
        let worn = self
            .item_flags_by_guid
            .get(&item_guid)
            .copied()
            .unwrap_or(0)
            & 0x0020_0000
            != 0;
        let blocked_before_callbacks = self
            .actor_shape_shift_templates_by_guid
            .contains_key(&actor_guid)
            || (worn
                && self
                    .actor_override_saved_inventory_by_guid
                    .get(&actor_guid)
                    .is_some_and(|&(saved_weapon, saved_secondary_armor)| {
                        item_guid == saved_weapon || item_guid == saved_secondary_armor
                    }));
        Some((actor_guid, worn, blocked_before_callbacks))
    }

    fn actor_damage_blocked(&self, actor_guid: i32, damage_type: i32) -> Option<bool> {
        if actor_guid == 0 {
            return Some(true);
        }
        let health = f32::from_bits(self.actor_health_bits(actor_guid));
        let flags = flags_value(&self.actor_flags_by_guid, actor_guid);
        let physical = matches!(
            damage_type,
            DAMAGE_TYPE_NORMAL | DAMAGE_TYPE_LETHAL | DAMAGE_TYPE_AGGRAVATED
        );
        let archetype = self.actor_archetype(actor_guid).unwrap_or(0);
        Some(
            !(health >= 1.0)
                || flags & THING_AF_INVUL != 0
                || (physical && flags & THING_AF_INVULTOPHYSICAL != 0)
                || (matches!(archetype, 1 | 2) && matches!(damage_type, 5 | 6)),
        )
    }

    fn actor_damage_soak_roll(&mut self, actor_guid: i32, damage_type: i32) -> Option<Option<f32>> {
        let inputs = self.actor_damage_soak_inputs(actor_guid)?;
        roll_actor_damage_soak(&inputs, damage_type, || self.random_unit())
    }

    fn register_string(&mut self, handle: u32, value: String) {
        RuntimeCodexHost::register_string(self, handle, value);
    }

    fn string_text(&self, handle: u32) -> Option<String> {
        self.string_value(handle).map(str::to_owned)
    }

    fn intern_string(&mut self, value: String) -> Option<u32> {
        Some(self.intern_host_string(value))
    }

    fn script_broke_off(&mut self, method: &str, how: &str) {
        if let Some(log) = &self.listener {
            log.lock().unwrap().push(format!("B\t{method}\t{how}"));
        }
    }

    fn next_script_random(&mut self) -> f64 {
        f64::from(self.script_random.next_u32()) / 4_294_967_296.0
    }

    fn detached_clone(&self) -> Self {
        RuntimeCodexHost::detached_clone(self)
    }
}

impl RuntimeCodexHost {
    pub(crate) fn actor_damage_soak_inputs(
        &self,
        actor_guid: i32,
    ) -> Option<RuntimeActorDamageSoakInputs> {
        if actor_guid == 0 {
            return None;
        }
        Some(RuntimeActorDamageSoakInputs {
            soak_bits: self.actor_soak_bits(actor_guid),
            stamina_bits: self.actor_stat_bits(actor_guid, 2),
            fortitude: self
                .actor_additive_effect_type_value(actor_guid, 16, 0)
                .filter(|value| value.is_finite())
                .unwrap_or(0.0),
            xsoak: self
                .actor_additive_effect_type_value(actor_guid, 14, 0)
                .filter(|value| value.is_finite())
                .unwrap_or(0.0),
            archetype: self.actor_archetype(actor_guid).unwrap_or(0),
        })
    }

    pub(crate) fn random_unit(&mut self) -> Option<f32> {
        Some(self.game_random.next_unit())
    }
}

/// Rolls one hit's soak from the actor's soak inputs.
///
/// Returns `Some(None)` without drawing when the actor has no soak for
/// `damage_type`; otherwise draws the primary and Fortitude rolls in that order.
pub(crate) fn roll_actor_damage_soak(
    inputs: &RuntimeActorDamageSoakInputs,
    damage_type: i32,
    mut random_unit: impl FnMut() -> Option<f32>,
) -> Option<Option<f32>> {
    let soak = inputs.soak_bits.map(f32::from_bits);
    let stamina = f32::from_bits(inputs.stamina_bits);
    let has_soak = usize::try_from(damage_type)
        .ok()
        .and_then(|index| soak.get(index))
        .is_some_and(|typed_soak| {
            let (primary, secondary) = match damage_type {
                0 => (*typed_soak + stamina + inputs.xsoak, inputs.fortitude),
                1 => (
                    *typed_soak + if inputs.archetype == 2 { 0.0 } else { stamina } + inputs.xsoak,
                    inputs.fortitude,
                ),
                2 => (*typed_soak + inputs.xsoak, inputs.fortitude),
                3..=7 => (*typed_soak * 0.5 + inputs.xsoak, inputs.fortitude * 0.5),
                8..=9 => (*typed_soak + inputs.xsoak, 0.0),
                _ => (0.0, 0.0),
            };
            primary != 0.0 || secondary != 0.0
        });
    if !has_soak {
        return Some(None);
    }
    let primary_roll = random_unit()?;
    let fortitude_roll = random_unit()?;
    Some(Some(crate::sim::actor_soak_roll(
        damage_type,
        soak,
        stamina,
        inputs.fortitude,
        inputs.xsoak,
        inputs.archetype,
        primary_roll,
        fortitude_roll,
    )))
}

#[cfg(test)]
mod tests;
#[allow(unused_imports)]
pub(crate) use actors::*;
#[allow(unused_imports)]
pub(crate) use audio::*;
#[allow(unused_imports)]
pub(crate) use camera::*;
pub use catalogs::GameCatalogs;
#[allow(unused_imports)]
pub(crate) use combat::*;
#[allow(unused_imports)]
pub(crate) use conversation::*;
#[allow(unused_imports)]
pub(crate) use disciplines::*;
#[allow(unused_imports)]
pub(crate) use dispatch::*;
#[allow(unused_imports)]
pub(crate) use effects::*;
#[allow(unused_imports)]
pub(crate) use inventory::*;
#[allow(unused_imports)]
pub(crate) use misc::*;
#[allow(unused_imports)]
pub(crate) use party::*;
#[allow(unused_imports)]
pub(crate) use quests::*;
#[allow(unused_imports)]
pub(crate) use shop::*;
#[allow(unused_imports)]
pub(crate) use things::*;
#[allow(unused_imports)]
pub(crate) use timers::*;

fn load_clans(provider: &AssetProvider) -> Vec<Clan> {
    let Ok(clans) = provider.open("game.ncd", AssetClass::Misc) else {
        return Vec::new();
    };
    let texts = provider.open("system.nls", AssetClass::StringTable).ok();
    let texts = texts.map(|table| re_formats::parse_nls("system.nls", &table.bytes).entries);
    re_formats::parse_ncd(&clans.bytes)
        .definitions
        .into_iter()
        .map(|clan| Clan {
            title: texts
                .iter()
                .flatten()
                .find(|text| text.key.eq_ignore_ascii_case(&clan.name))
                .map_or_else(|| clan.name.clone(), |text| text.text.clone()),
            name: clan.name,
            beckons: clan.beckoning_template,
            shape: clan.shape_template,
        })
        .collect()
}

/// Loads the game's scripts with a fully seeded game host: effect, discipline,
/// treasure and quest definitions, and what there is to read, say and buy.
pub fn load_game_script_runtime(
    provider: &AssetProvider,
) -> Result<crate::CodexScriptRuntime, DataError> {
    let catalogs = GameCatalogs::load(provider)?;
    crate::CodexScriptRuntime::load_with_host(provider, |catalog| {
        let mut host = RuntimeCodexHost::new(catalog);
        if let Ok(table) = provider.open("system.nls", AssetClass::StringTable) {
            host.aura_names = re_formats::parse_nls("system.nls", &table.bytes)
                .entries
                .into_iter()
                .filter(|e| e.key.starts_with("actor_aura_"))
                .map(|e| e.text)
                .collect();
        }
        host.clans = load_clans(provider).into();
        host.catalogs = catalogs;
        if let Ok(effect_definitions) = provider.open("effects.ned", AssetClass::Misc) {
            host.seed_effect_definitions(re_formats::parse_ned(&effect_definitions.bytes));
        }
        if let Ok(discipline_definitions) = provider.open("game.ndd", AssetClass::Misc) {
            host.seed_discipline_definitions(re_formats::parse_ndd(&discipline_definitions.bytes));
        }
        if let Ok(treasure_definitions) = provider.open("game.ntt", AssetClass::MiscAlt) {
            host.seed_treasure_catalog(re_formats::parse_ntt(&treasure_definitions.bytes));
            // The treasure RNG is seeded at startup from milliseconds since the start
            // of the local hour. SystemTime modulo one hour has the same value for
            // whole-hour timezone offsets and preserves the millisecond-scale
            // non-deterministic startup seed here.
            let treasure_seed = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis()
                % 3_600_000;
            host.seed_treasure_random_state(treasure_seed as u32);
            host.script_random = re_core::rng::SharedFastRandom::from_seed(treasure_seed as u32);
        }
        for entry in provider.enumerate("Quests") {
            if entry.directory || !entry.relative_path.to_ascii_lowercase().ends_with(".nqd") {
                continue;
            }
            let Some(file_name) = entry.relative_path.rsplit(['\\', '/']).next() else {
                continue;
            };
            let quest_name = file_name
                .strip_suffix(".nqd")
                .or_else(|| file_name.strip_suffix(".NQD"))
                .unwrap_or(file_name);
            let Ok(blob) = provider.open(file_name, AssetClass::Quest) else {
                continue;
            };
            if let Some(definition) = re_formats::parse_nqd(&blob.bytes) {
                host.seed_quest_definition(quest_name, definition);
            }
        }
        host
    })
}

/// A runtime over hand-built classes with an empty game host, for tests.
#[cfg(test)]
pub(crate) fn test_script_runtime(
    classes: Vec<re_formats::JavaClassFile>,
) -> crate::CodexScriptRuntime {
    crate::CodexScriptRuntime::from_classes(classes, RuntimeCodexHost::new(Default::default()))
}

impl RuntimeCodexHost {
    /// The texts, conversations and shops of the game.
    pub fn catalogs(&self) -> &GameCatalogs {
        &self.catalogs
    }

    /// Writes every call scripts make from now on into `log`, with the texts they pass and what
    /// they are told. Copies of this host write to the same log.
    pub fn listen(&mut self, log: ScriptCallLog) {
        self.listener = Some(log);
    }

    fn tell_listener(&self, call: CodexNativeCall<'_>, outcome: Option<CodexNativeOutcome>) {
        let Some(log) = &self.listener else {
            return;
        };
        let text = |value: CodexHostValue| match value {
            CodexHostValue::Object(handle) => self
                .string_value(handle)
                .map_or_else(|| "object".to_owned(), |text| format!("{text:?}")),
            CodexHostValue::Int(value) => value.to_string(),
            CodexHostValue::Boolean(value) => value.to_string(),
            CodexHostValue::FloatBits(bits) => format!("{:?}", f32::from_bits(bits)),
            CodexHostValue::FloatArray3(bits) | CodexHostValue::FloatArray3Handle(_, bits) => {
                format!("{:?}", bits.map(f32::from_bits))
            }
            value => format!("{value:?}"),
        };
        let args = call.args.iter().map(|&arg| text(arg)).collect::<Vec<_>>();
        let told = match outcome {
            Some(CodexNativeOutcome::Returned(value)) => text(value),
            Some(outcome) => format!("{outcome:?}"),
            None => "not known to the game".to_owned(),
        };
        log.lock().unwrap().push(format!(
            "C\t{}.{}{}\t{}\t{told}",
            call.class_name,
            call.method_name,
            call.descriptor,
            args.join("\t")
        ));
    }

    pub(crate) fn replace_script_events(
        &mut self,
        script: i32,
        timers: impl Iterator<Item = (i32, u32, [u32; 4])>,
        captures: impl Iterator<Item = (i32, i32)>,
    ) {
        self.timers.retain(|(owner, _), _| *owner != script);
        self.captures_by_thing.retain(|_, map| {
            map.remove(&script);
            !map.is_empty()
        });
        for (id, delay, params) in timers {
            self.timers.insert(
                (script, id),
                RuntimeTimerState {
                    delay_ms: delay.min(i32::MAX as u32) as i32,
                    params,
                },
            );
        }
        for (target, id) in captures {
            self.captures_by_thing
                .entry(target)
                .or_default()
                .insert(script, id);
        }
    }
}
