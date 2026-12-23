//! Runtime state records, per-frame reports and UI-facing views of the simulation.

use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelSurfaceWeaponKey {
    Inventory(i32),
    Template(String),
}

#[derive(Debug, Clone, Default)]
pub struct SequenceExitState {
    pub changed_scenes: BTreeMap<String, String>,
    pub changed_exits: BTreeMap<(String, i32), (String, i32)>,
    pub open_exits: BTreeSet<(String, i32)>,
    pub closed_exits: BTreeSet<(String, i32)>,
    pub teleporter_endpoints: BTreeMap<i32, PersistentTeleporterEndpoint>,
    pub chronicle_flags: crate::ChronicleFlags,
    pub location_flags: crate::LocationFlags,
    pub chronicle: crate::ChronicleMemory,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PersistentRpgState {
    /// The guid the party's leader goes by, which they keep from scene to scene.
    pub leader_guid: Option<u32>,
    /// The guid of the leader's unarmed weapon.
    pub leader_unarmed_guid: Option<u32>,
    pub saved_companions: Vec<super::save::SavedCompanion>,
    pub saved_inventory: Option<Vec<re_scene::RenderSceneStartingItemPlan>>,
    pub saved_template: Option<String>,
    pub players: BTreeMap<i32, PersistentPlayerRpgState>,
    /// How the players of a loaded campaign looked when it was saved.
    pub saved_looks: BTreeMap<i32, PersistentPlayerLook>,
    /// What play made of the items the players carry, which they keep from scene to scene.
    pub item_states: BTreeMap<i32, re_save::nsg::ItemState>,
    /// What each player has in hand, on the cursor.
    pub held_items: BTreeMap<i32, i32>,
    /// The campaign's game time so far.
    pub game_time_ms: u32,
    pub(crate) quests: Vec<crate::LoggedQuest>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PersistentPlayerRpgState {
    pub stat_bits: BTreeMap<i32, u32>,
    pub base_stat_bits: BTreeMap<i32, u32>,
    pub unspent_experience: i32,
    pub total_experience: i32,
    /// The player's kind (vampire, ghoul, human), which scripts may change mid-chronicle.
    pub archetype: Option<u8>,
    pub look: PersistentPlayerLook,
    /// The player's name, which scripts may change.
    pub name: Option<String>,
    /// What the player is past their stats, their disciplines' quick slots among it.
    pub traits: Option<re_save::traits::ActorTraits>,
    /// The player's money. It goes with them, instead of the cash their profile starts them with.
    pub gold: i32,
    /// Lasting effects, such as a discipline still running.
    pub effects: Vec<re_save::nsg::EffectState>,
    /// The effects the player's items gave them, by item; see
    /// [`re_save::nsg::ItemUpdate::given`].
    pub item_effects: BTreeMap<i32, Vec<u32>>,
}

/// What scripts have made of how a thing looks. A player goes from scene to scene as they
/// are, so it holds until a script changes it again; `None` is the thing's own.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PersistentPlayerLook {
    pub model_name: Option<String>,
    pub head_model_name: Option<String>,
    pub foley_name: Option<String>,
}

impl PersistentRpgState {
    pub fn capture_from_runtime(&mut self, runtime: &GameRuntime) {
        // Every script of the scene has the same quest log.
        if let Some(session) = runtime.sessions.first() {
            self.quests = session.session.script_runtime.host().logged_quests();
        }
        self.game_time_ms = runtime.current_game_time_ms(re_core::clock::now());

        let leader = runtime.current_player_guid();
        if runtime.world_state.players.contains_key(&leader) {
            self.leader_guid = u32::try_from(leader).ok();
            self.leader_unarmed_guid = runtime
                .world_state
                .actor(leader)
                .and_then(|actor| actor.unarmed_guid)
                .and_then(|guid| u32::try_from(guid).ok());
        }
        self.item_states = runtime
            .world_state
            .players
            .keys()
            .flat_map(|&player_guid| runtime.carried_items(player_guid))
            .map(|item| (item.guid as i32, runtime.item_state(item.guid as i32)))
            .collect();
        let players = runtime.world_state.players.keys();
        self.held_items = players
            .filter_map(|&guid| Some((guid, runtime.world_state.actor(guid)?.held_item_guid?)))
            .collect();
        for (&player_guid, player) in &runtime.world_state.players {
            let Some(actor) = runtime.world_state.actors.get(&player_guid) else {
                continue;
            };
            self.players.insert(
                player_guid,
                PersistentPlayerRpgState {
                    stat_bits: actor.stat_bits.clone(),
                    base_stat_bits: actor.base_stat_bits.clone(),
                    unspent_experience: player.unspent_experience,
                    total_experience: player.total_experience_awarded,
                    archetype: runtime.sessions.iter().find_map(|session| {
                        session
                            .session
                            .script_runtime
                            .host()
                            .actor_archetype(player_guid)
                    }),
                    look: runtime.thing_look(player_guid),
                    name: runtime.player_name(player_guid),
                    traits: Some(runtime.actor_traits(player_guid)),
                    gold: runtime.actor_gold(player_guid),
                    effects: runtime.carried_effects(player_guid),
                    item_effects: actor
                        .inventory
                        .iter()
                        .map(|&item| (item, runtime.item_effect_links(item)))
                        .filter(|(_, links)| !links.is_empty())
                        .collect(),
                },
            );
        }
    }

    pub(crate) fn carried_looks(&self) -> BTreeMap<i32, PersistentPlayerLook> {
        let mut looks = self.saved_looks.clone();
        for (&player_guid, progress) in &self.players {
            looks.insert(player_guid, progress.look.clone());
        }
        looks
    }

    /// How a player who comes into a scene looks.
    pub fn player_look(&self, player_guid: i32) -> Option<&PersistentPlayerLook> {
        match self.players.get(&player_guid) {
            Some(progress) => Some(&progress.look),
            None => self.saved_looks.get(&player_guid),
        }
    }

    /// A chronicle begins with an empty journal.
    pub fn forget_quests(&mut self) {
        self.quests.clear();
    }

    /// The quest log the scripts of a scene begin with.
    pub(crate) fn quest_log(&self) -> crate::QuestLog {
        let log = crate::QuestLog::default();
        for quest in &self.quests {
            log.put(&quest.name, quest.state.clone());
        }
        log
    }

    pub(crate) fn seed_host_for_present_players(
        &self,
        host: &mut crate::RuntimeCodexHost,
        thing_game_types: &BTreeMap<i32, u32>,
    ) {
        for (&player_guid, progress) in &self.players {
            if thing_game_types.get(&player_guid) != Some(&THING_TYPE_PLAYER) {
                continue;
            }
            for (&stat, &value_bits) in &progress.base_stat_bits {
                host.seed_actor_base_stat_bits(player_guid, stat, value_bits);
            }
            for (&stat, &value_bits) in &progress.stat_bits {
                host.seed_actor_stat_bits(player_guid, stat, value_bits);
            }
            if let Some(traits) = &progress.traits {
                host.carry_actor_disciplines(
                    player_guid,
                    &traits.disciplines,
                    traits.selected_discipline.as_deref(),
                );
            }
            if let Some(archetype) = progress.archetype {
                host.seed_actor_archetype(player_guid, archetype);
            }
            host.seed_actor_gold(player_guid, progress.gold);
        }
    }

    pub(crate) fn seed_world_for_present_players(
        &self,
        world_state: &mut crate::RuntimeWorldState,
        thing_game_types: &BTreeMap<i32, u32>,
    ) {
        for (&player_guid, progress) in &self.players {
            if thing_game_types.get(&player_guid) != Some(&THING_TYPE_PLAYER) {
                continue;
            }
            let Some(actor) = world_state.actors.get_mut(&player_guid) else {
                continue;
            };
            actor.stat_bits = progress.stat_bits.clone();
            actor.base_stat_bits = progress.base_stat_bits.clone();
            actor.gold = progress.gold;
            let Some(player) = world_state.players.get_mut(&player_guid) else {
                continue;
            };
            player.unspent_experience = progress.unspent_experience;
            player.total_experience_awarded = progress.total_experience;
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersistentTeleporterEndpoint {
    pub creator_guid: i32,
    pub paired_guid: i32,
    pub location: i32,
    pub destination_location: i32,
    pub direction: bool,
    pub portal_entrance: i32,
    pub template_name: Option<String>,
    pub position_bits: Option<[u32; 3]>,
    pub orientation_bits: Option<[u32; 3]>,
    pub collide_type: i32,
    pub collide_radius_bits: u32,
    pub collide_height_bits: u32,
    pub expire_time: i32,
    pub flags: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CameraPathRequest {
    pub source_session_index: usize,
    pub client_guid: i32,
    pub script_guid: i32,
    pub path_name: String,
    pub speed: f32,
}

#[derive(Debug, Clone, Default)]
pub struct ScriptSequenceContext {
    pub player_template: Option<String>,
    pub current_location_index: i32,
    pub location_names: Vec<(i32, String)>,
    /// The flags the chronicle gives its locations, by name.
    pub location_flags: Vec<(String, u32)>,
    pub exit_defaults: Vec<ScriptSequenceExitDefault>,
    pub chronicle: crate::ChronicleState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
/// Stats and experience captured when the advancement screen opens, so the
/// player's spending can be reverted.
pub struct AdvancementSnapshot {
    pub player_guid: i32,
    pub original_base_stat_bits: BTreeMap<i32, u32>,
    pub(crate) original_stat_bits: BTreeMap<i32, u32>,
    pub(crate) traits_before: re_save::traits::ActorTraits,
    pub(crate) original_unspent_experience: i32,
    pub(crate) original_total_experience: i32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TeleporterArrivalTarget {
    pub destination_guid: i32,
    pub position: [f32; 3],
    pub orientation: [f32; 3],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptSequenceExitDefault {
    pub location: String,
    pub exit_num: i32,
    pub closed: bool,
}

impl SequenceExitState {
    pub(crate) fn seed_runtime_world(&self, world_state: &mut crate::RuntimeWorldState) {
        for (&endpoint_guid, endpoint) in &self.teleporter_endpoints {
            world_state
                .sequence
                .teleporter_destinations
                .insert(endpoint_guid, endpoint.paired_guid);
            world_state
                .sequence
                .teleporter_destination_locations
                .insert(endpoint_guid, endpoint.destination_location);
            world_state
                .sequence
                .teleporter_directions
                .insert(endpoint_guid, endpoint.direction);
            world_state
                .sequence
                .teleporter_portal_entrances
                .insert(endpoint_guid, endpoint.portal_entrance);
            world_state
                .sequence
                .teleporter_creator_guids
                .insert(endpoint_guid, endpoint.creator_guid);
            world_state
                .sequence
                .teleporter_flags
                .insert(endpoint_guid, endpoint.flags);
            world_state
                .sequence
                .teleporter_expire_times
                .insert(endpoint_guid, endpoint.expire_time);
        }
    }

    pub fn apply_script_runtime(&mut self, script_runtime: &GameRuntime) {
        for (location, scene) in &script_runtime.world_state.sequence.changed_scenes {
            let Some(location_name) = script_runtime.resolve_optional_string_handle(*location)
            else {
                continue;
            };
            let Some(scene_name) = script_runtime.resolve_optional_string_handle(*scene) else {
                continue;
            };
            self.changed_scenes
                .insert(asset_stem_key(&location_name), scene_name);
        }

        for ((location, exit_num), (to_location, entrance_num)) in
            &script_runtime.world_state.sequence.changed_exits
        {
            let Some(location_name) = script_runtime.resolve_optional_string_handle(*location)
            else {
                continue;
            };
            let Some(to_location_name) =
                script_runtime.resolve_optional_string_handle(*to_location)
            else {
                continue;
            };
            self.changed_exits.insert(
                (asset_stem_key(&location_name), *exit_num),
                (to_location_name, *entrance_num),
            );
        }

        for &(location, exit_num) in &script_runtime.world_state.sequence.open_exits {
            let Some(location_name) = script_runtime.resolve_optional_string_handle(location)
            else {
                continue;
            };
            let key = (asset_stem_key(&location_name), exit_num);
            self.closed_exits.remove(&key);
            self.open_exits.insert(key);
        }

        for &(location, exit_num) in &script_runtime.world_state.sequence.closed_exits {
            let Some(location_name) = script_runtime.resolve_optional_string_handle(location)
            else {
                continue;
            };
            let key = (asset_stem_key(&location_name), exit_num);
            self.open_exits.remove(&key);
            self.closed_exits.insert(key);
        }

        let sequence = &script_runtime.world_state.sequence;
        self.teleporter_endpoints
            .retain(|guid, _| sequence.teleporter_destinations.contains_key(guid));
        for (&endpoint_guid, &paired_guid) in &sequence.teleporter_destinations {
            let Some(&destination_location) = sequence
                .teleporter_destination_locations
                .get(&endpoint_guid)
            else {
                continue;
            };
            let Some(&direction) = sequence.teleporter_directions.get(&endpoint_guid) else {
                continue;
            };
            let Some(&location) = sequence.teleporter_destination_locations.get(&paired_guid)
            else {
                continue;
            };
            let endpoint_thing = script_runtime.world_state.thing(endpoint_guid);
            if endpoint_thing.is_some_and(|thing| thing.removed || !thing.in_world) {
                self.teleporter_endpoints.remove(&endpoint_guid);
                continue;
            }
            let previous = self.teleporter_endpoints.get(&endpoint_guid).cloned();
            self.teleporter_endpoints.insert(
                endpoint_guid,
                PersistentTeleporterEndpoint {
                    creator_guid: sequence
                        .teleporter_creator_guids
                        .get(&endpoint_guid)
                        .copied()
                        .unwrap_or_default(),
                    paired_guid,
                    location,
                    destination_location,
                    direction,
                    portal_entrance: sequence
                        .teleporter_portal_entrances
                        .get(&endpoint_guid)
                        .copied()
                        .unwrap_or_default(),
                    template_name: endpoint_thing
                        .and_then(|thing| thing.template_name)
                        .and_then(|handle| {
                            script_runtime.resolve_optional_string_handle(Some(handle))
                        })
                        .or_else(|| {
                            previous
                                .as_ref()
                                .and_then(|endpoint| endpoint.template_name.clone())
                        }),
                    position_bits: endpoint_thing
                        .and_then(|thing| thing.position_bits)
                        .or_else(|| {
                            previous
                                .as_ref()
                                .and_then(|endpoint| endpoint.position_bits)
                        }),
                    orientation_bits: endpoint_thing
                        .and_then(|thing| thing.orientation_bits)
                        .or_else(|| {
                            previous
                                .as_ref()
                                .and_then(|endpoint| endpoint.orientation_bits)
                        }),
                    collide_type: endpoint_thing
                        .map(|thing| thing.collide_type)
                        .or_else(|| previous.as_ref().map(|endpoint| endpoint.collide_type))
                        .unwrap_or_default(),
                    collide_radius_bits: endpoint_thing
                        .map(|thing| thing.collide_radius_bits)
                        .or_else(|| {
                            previous
                                .as_ref()
                                .map(|endpoint| endpoint.collide_radius_bits)
                        })
                        .unwrap_or_default(),
                    collide_height_bits: endpoint_thing
                        .map(|thing| thing.collide_height_bits)
                        .or_else(|| {
                            previous
                                .as_ref()
                                .map(|endpoint| endpoint.collide_height_bits)
                        })
                        .unwrap_or_default(),
                    expire_time: sequence
                        .teleporter_expire_times
                        .get(&endpoint_guid)
                        .copied()
                        .unwrap_or_default(),
                    flags: sequence
                        .teleporter_flags
                        .get(&endpoint_guid)
                        .copied()
                        .unwrap_or_default(),
                },
            );
        }
    }

    pub fn changed_exit_target(&self, location: &str, exit_num: i32) -> Option<(String, i32)> {
        self.changed_exits
            .get(&(asset_stem_key(location), exit_num))
            .cloned()
    }

    pub fn changed_scene(&self, location: &str) -> Option<String> {
        self.changed_scenes.get(&asset_stem_key(location)).cloned()
    }

    pub fn is_open(&self, location: &str, exit_num: i32) -> bool {
        self.open_exits
            .contains(&(asset_stem_key(location), exit_num))
    }

    pub fn is_closed(&self, location: &str, exit_num: i32) -> bool {
        self.closed_exits
            .contains(&(asset_stem_key(location), exit_num))
    }

    pub(crate) fn seed_codex_host(&self, host: &mut crate::RuntimeCodexHost) {
        for ((location, exit_num), _) in &self.changed_exits {
            host.seed_sequence_changed_exit(location, *exit_num);
        }
        for (location, exit_num) in &self.open_exits {
            host.seed_sequence_open_exit(location, *exit_num);
        }
        for (location, exit_num) in &self.closed_exits {
            host.seed_sequence_closed_exit(location, *exit_num);
        }
        for (&endpoint_guid, endpoint) in &self.teleporter_endpoints {
            host.seed_sequence_teleporter_endpoint(
                endpoint_guid,
                endpoint.creator_guid,
                endpoint.paired_guid,
                endpoint.destination_location,
                endpoint.direction,
                endpoint.expire_time,
                endpoint.flags,
            );
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct ActorEffectRuntimeState {
    pub(crate) expiry_game_time_ms: u32,
    pub(crate) next_tick_game_time_ms: u32,
}

#[derive(Debug, Clone)]
pub(crate) struct ActorEffectScriptInstanceRef {
    pub session_index: usize,
    pub instance_index: usize,
    pub class_name: String,
    pub effect_name: Option<String>,
    pub actor_guid: i32,
    pub creator_guid: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PendingInteract {
    pub session_index: usize,
    pub thing_handle: u32,
}

#[derive(Debug)]
pub struct GameRuntime {
    pub sessions: Vec<ScriptSession>,
    pub world_state: crate::RuntimeWorldState,
    pub read_text_catalog: BTreeMap<String, re_formats::ChronicleText>,
    pub(crate) conversation_catalog: BTreeMap<String, re_formats::ConversationFile>,
    pub conversation_voice_duration_ms: BTreeMap<String, u32>,
    pub conversation_voice_subtitles: BTreeMap<String, String>,
    pub(crate) conversation_actor_cast_names: BTreeMap<String, String>,
    pub(crate) live_conversations: Vec<LiveConversation>,
    /// Actors whose held weapon a conversation put away or gave back, still to be redrawn.
    pub(crate) conversation_weapon_redraws: Vec<i32>,
    pub(crate) world_move_stop_pending: bool,
    pub started_at: Instant,
    /// The campaign's game time when the scene started.
    pub(crate) time_before_scene_ms: u32,
    pub(crate) console_switches: BTreeSet<String>,
    pub(crate) dynamic_things: BTreeSet<i32>,
    pub(crate) unresolved_scripts: BTreeSet<u32>,
    pub(crate) saved_spawns: BTreeMap<u32, i32>,
    pub initial_render_updates: Vec<ScriptRenderUpdate>,
    /// The clips that things of a loaded game stay at the end of, still to be shown.
    pub saved_poses: Vec<(i32, String)>,
    /// The clips those things stay at the end of until they move, and the flags of each.
    pub(crate) held_poses: BTreeMap<i32, (String, u32)>,
    /// How each player looked when they came into the scene.
    pub(crate) carried_looks: BTreeMap<i32, PersistentPlayerLook>,
    /// What the scene's opening scripts asked for, in order.
    pub initial_events: Vec<ScriptSequenceEvent>,
    pub render_positions: BTreeMap<(usize, u32), [f32; 3]>,
    pub(crate) render_orientations: BTreeMap<(usize, u32), [f32; 3]>,
    pub(crate) pending_move_near: BTreeMap<i32, PendingMoveNear>,
    /// The treasure classes the scene gives its things in place of their templates'.
    pub scene_treasure_classes: BTreeMap<i32, u32>,
    pub actor_render_bounds: BTreeMap<i32, TriggerBounds>,
    pub thing_render_bounds: BTreeMap<i32, TriggerBounds>,
    pub(crate) thing_proximity_radius_bits: BTreeMap<i32, u32>,
    pub thing_game_types: BTreeMap<i32, u32>,
    pub player_clan_definitions: BTreeMap<i32, re_formats::ClanDefinition>,
    pub(crate) discipline_group_order: Vec<String>,
    pub(crate) discipline_group_definitions:
        BTreeMap<String, re_formats::DisciplineGroupDefinition>,
    pub item_rollover_refresh_generation: BTreeMap<i32, u64>,
    pub actor_weapon_templates: BTreeMap<i32, String>,
    pub actor_shape_shift_weapon_templates: BTreeMap<i32, Option<String>>,
    /// A throwable taken from the cursor to serve as the actor's weapon for one throw.
    pub(crate) thrown_weapon_items: BTreeMap<i32, i32>,
    pub actor_ai_profiles: BTreeMap<i32, ActorAiProfile>,
    pub(crate) actor_staked_at: BTreeMap<i32, Instant>,
    pub actor_action_recovery_deadlines: BTreeMap<i32, Instant>,
    pub(crate) actor_effect_action_disabled: BTreeSet<i32>,
    /// Who drinks from whom, by the one who drinks.
    pub(crate) feed_bites: BTreeMap<i32, FeedBite>,
    /// Those no one steers who walk up to a victim to drink from it.
    pub(crate) feed_chasers: BTreeSet<i32>,
    pub(crate) feed_chase_locomotion: BTreeSet<i32>,
    /// The vampires that lost some of their humanity and have yet to hear of it.
    pub(crate) humanity_losses: Vec<i32>,
    /// What befell actors and has yet to be shown and heard.
    pub(crate) actor_moments: Vec<(i32, ActorMoment)>,
    /// Wounds and healing whose consequences have yet to come.
    pub(crate) unsettled_hurts: Vec<ActorHurt>,
    pub(crate) actor_healings: Vec<ActorHealing>,
    /// The frenzy and the blood of actors as they last were.
    pub(crate) watched_stats: BTreeMap<i32, [f32; 2]>,
    pub(crate) actor_awakened: BTreeSet<i32>,
    /// Whoever came to this place in a form that does not travel has taken its own again.
    pub(crate) arrivals_settled: bool,
    pub interest_points: Vec<re_scene::RenderSceneInterestPointPlan>,
    pub weapon_combat_stats: BTreeMap<String, re_scene::WeaponTemplateCombatStats>,
    pub weapon_attack_ammo_current: BTreeMap<(i32, u32), u32>,
    pub(crate) weapon_active_attack_modes: BTreeMap<i32, u32>,
    pub(crate) pivot_animations: BTreeMap<(usize, u32), ScriptPivotAnimation>,
    pub(crate) frame_animations: BTreeMap<(usize, u32), ScriptFrameAnimation>,
    /// How things stood when they were first put in a scene, for those made or loaded since
    /// this one began.
    pub(crate) first_places: BTreeMap<i32, [f32; 12]>,
    /// Where the scene put its actors, and how it turned them.
    pub(crate) scene_places: BTreeMap<i32, ([f32; 3], [f32; 3])>,
    /// Those on their way back to their place for want of a target.
    pub(crate) homeward: BTreeSet<i32>,
    /// The things actors are on their way to use.
    pub(crate) errands: BTreeMap<i32, crate::sim::runtime::Errand>,
    /// Where the things that have moved between their frames stand on their way.
    pub(crate) paths: BTreeMap<i32, re_save::PathState>,
    pub(crate) actor_move_animations: BTreeMap<(usize, u32), ScriptActorWalk>,
    pub actor_nav_paths: BTreeMap<i32, ActorNavPath>,
    /// What those walking of their own accord do about someone or something in their way.
    pub(crate) actor_walk_hindrances: BTreeMap<i32, WalkHindrance>,
    /// Which way the walkers look, and for which stop of their walk.
    pub(crate) actor_walk_facings: BTreeMap<i32, WalkFacing>,
    pub actor_next_search_at: BTreeMap<i32, Instant>,
    pub(crate) actor_next_frenzied_at: BTreeMap<i32, Instant>,
    pub(crate) actor_next_mesmerized_at: BTreeMap<i32, Instant>,
    pub(crate) actor_mesmerized_destinations: BTreeMap<i32, [f32; 3]>,
    pub(crate) mesmerized_locomotion: BTreeSet<i32>,
    pub(crate) actor_dazed_destinations: BTreeMap<i32, [f32; 3]>,
    pub(crate) actor_next_dazed_at: BTreeMap<i32, Instant>,
    pub(crate) actor_next_majesty_at: BTreeMap<i32, Instant>,
    pub(crate) actor_majesty_effects: BTreeMap<i32, MajestyEffectState>,
    pub(crate) actor_possessing_effects: BTreeMap<i32, PossessingEffectState>,
    pub(crate) actor_pet_effects: BTreeMap<i32, PetEffectState>,
    pub(crate) actor_pet_master_guids: BTreeMap<i32, i32>,
    pub(crate) actor_pet_master_slots: BTreeMap<i32, [i32; 4]>,
    pub(crate) actor_pet_linked_flags: BTreeSet<i32>,
    pub(crate) actor_pet_destinations: BTreeMap<i32, [f32; 3]>,
    pub(crate) actor_next_pet_at: BTreeMap<i32, Instant>,
    pub(crate) actor_party_follow_destinations: BTreeMap<i32, [f32; 3]>,
    pub(crate) actor_next_party_follow_at: BTreeMap<i32, Instant>,
    pub(crate) actor_party_avoid_guid: BTreeMap<i32, i32>,
    pub(crate) actor_party_skip_follow_once: BTreeSet<i32>,
    pub(crate) actor_next_ai_support_at: BTreeMap<i32, Instant>,
    pub(crate) actor_next_item_blood_at: BTreeMap<i32, Instant>,
    /// What the player lets companions do of their own accord.
    pub companion_orders: CompanionOrders,
    /// When companions in a fight next think of what to do, and against whom they fight.
    pub(crate) companion_next_thought_at: BTreeMap<i32, (i32, Instant)>,
    /// Companions with nothing to shoot, and when they next say so.
    pub(crate) companions_out_of_ammo: BTreeMap<i32, Instant>,
    /// Where companions and pets step for a clear shot, and at whom.
    pub(crate) shot_side_steps: BTreeMap<i32, (i32, [f32; 3])>,
    /// When an actor may next use its disciplines of each kind.
    pub(crate) actor_next_discipline_at: BTreeMap<(i32, DisciplineUse), Instant>,
    /// Actors that heard of a wound, each with whoever dealt it.
    pub(crate) heard_attackers: Vec<(i32, i32)>,
    pub(crate) actor_wanted_until: BTreeMap<i32, Instant>,
    pub(crate) actor_enemy_move_destinations: BTreeMap<i32, [f32; 3]>,
    pub(crate) actor_next_enemy_move_at: BTreeMap<i32, Instant>,
    pub(crate) actor_guard_return_mode: BTreeMap<i32, i32>,
    pub(crate) actor_guard_until: BTreeMap<i32, Instant>,
    pub(crate) actor_next_guard_update_at: BTreeMap<i32, Instant>,
    pub(crate) actor_guard_move_destinations: BTreeMap<i32, [f32; 3]>,
    pub(crate) actor_next_guard_move_at: BTreeMap<i32, Instant>,
    pub(crate) actor_guard_move_running: BTreeSet<i32>,
    pub(crate) actor_afraid_previous_mode: BTreeMap<i32, i32>,
    pub(crate) actor_afraid_destinations: BTreeMap<i32, [f32; 3]>,
    pub(crate) actor_next_afraid_at: BTreeMap<i32, Instant>,
    pub(crate) actor_next_afraid_alert_at: BTreeMap<i32, Instant>,
    pub(crate) actor_next_afraid_foley_at: BTreeMap<i32, Instant>,
    pub(crate) actor_next_possessing_at: BTreeMap<i32, Instant>,
    pub(crate) actor_pedwander_destinations: BTreeMap<i32, [f32; 3]>,
    pub(crate) actor_next_pedwander_at: BTreeMap<i32, Instant>,
    pub(crate) actor_pedfly_destinations: BTreeMap<i32, [f32; 3]>,
    pub(crate) actor_next_pedfly_at: BTreeMap<i32, Instant>,
    /// When the bodies of the dead fade from sight, in game time.
    pub(crate) body_fade_times: BTreeMap<i32, u32>,
    /// Things to begin fading from sight, with how many milliseconds that takes them.
    pub(crate) fading_things: Vec<(i32, f32)>,
    pub(crate) actor_attack_approach_running: BTreeMap<i32, (i32, bool)>,
    pub npc_chase_locomotion: BTreeSet<i32>,
    pub party_chase_locomotion: BTreeSet<i32>,
    pub(crate) party_follow_locomotion: BTreeSet<i32>,
    pub(crate) pet_locomotion: BTreeSet<i32>,
    pub(crate) afraid_locomotion: BTreeSet<i32>,
    pub(crate) dazed_locomotion: BTreeSet<i32>,
    pub(crate) pedwander_locomotion: BTreeSet<i32>,
    pub(crate) pedfly_locomotion: BTreeSet<i32>,
    /// Actors walking to a point a script sent them to.
    pub(crate) send_to_pos_locomotion: BTreeSet<i32>,
    pub game_random: re_core::rng::SharedRandom,
    /// Wounds taken since they were last sounded.
    pub(crate) actor_hurts: Vec<ActorHurt>,
    pub(crate) actor_effect_runtimes: BTreeMap<i32, ActorEffectRuntimeState>,
    pub(crate) actor_effect_script_instances: BTreeMap<i32, ActorEffectScriptInstanceRef>,
    pub(crate) discipline_script_instances: BTreeMap<(usize, i32, u32, i32), (String, u32)>,
    pub(crate) region_triggers_inside: BTreeMap<i32, BTreeSet<(usize, u32)>>,
    pub(crate) region_trigger_sectors: BTreeMap<i32, u32>,
    pub(crate) region_trigger_dirty_things: BTreeSet<i32>,
    pub(crate) game_touch_frame_token: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PendingMoveNear {
    pub target_guid: i32,
    pub distance: f32,
    pub flags: i32,
}

/// One of a store's goods.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuySellStockRow {
    /// The row among all the store's goods, sold out ones included.
    pub row_index: usize,
    pub template_name: String,
    pub stock: i32,
    pub price: i32,
    pub icon: Option<String>,
    /// How many inventory cells it takes.
    pub cells: [u32; 2],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuySellView {
    pub shopper_guid: i32,
    pub description: Option<String>,
    pub gold: i32,
    pub rows: Vec<BuySellStockRow>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActorActionPermission {
    Allowed,
    Unstill,
    Blocked,
}

#[derive(Debug)]
pub(crate) struct LiveConversation {
    pub session_index: usize,
    pub script_guid: i32,
    pub starter_guid: i32,
    pub flags: i32,
    pub(crate) talking_actor_guid: Option<i32>,
    pub(crate) weapon_enabled_before: Vec<(i32, Option<bool>)>,
    pub(crate) playback: crate::ConversationPlayback,
    pub(crate) next_advance_at: Instant,
}

#[derive(Debug)]
pub struct ScriptSession {
    pub scene_path: String,
    pub thing_index_offset: usize,
    /// The guid of each thing of the scene, by its index over all layers.
    pub thing_guids: re_scene::templates::ThingGuids,
    /// The player the Chronicle brought into the scene, who is drawn without an instance of
    /// the scene's own.
    pub player_visual_guid: Option<u32>,
    pub alternate_starts: Vec<re_scene::RenderSceneCameraStartPlan>,
    pub session: crate::CodexSceneSession,
    pub(crate) frame_positions: BTreeMap<u32, Vec<[f32; 3]>>,
    pub(crate) frame_aux_vectors: BTreeMap<u32, Vec<[f32; 3]>>,
    pub interactables: Vec<Interactable>,
    /// Trigger regions this layer's scripts do not own. A crossing of one still reaches any
    /// script here that has captured it.
    pub(crate) capturable_regions: Vec<Interactable>,
    pub(crate) applied_world_command_count: usize,
    pub(crate) applied_conversation_event_count: usize,
    pub(crate) applied_conversation_feedback_count: usize,
    pub(crate) applied_buy_sell_event_count: usize,
    pub(crate) applied_text_event_count: usize,
    pub(crate) applied_console_print_event_count: usize,
    pub(crate) last_timer_tick: Instant,
}

#[derive(Debug, Clone)]
pub struct ScriptSceneLayer {
    pub scene_path: String,
    pub thing_index_offset: usize,
    pub alternate_starts: Vec<re_scene::RenderSceneCameraStartPlan>,
}

#[derive(Debug, Clone)]
pub struct Interactable {
    pub session_index: usize,
    pub scene_path: String,
    pub thing_handle: u32,
    pub thing_index: usize,
    pub class_names: Vec<String>,
    pub callbacks: BTreeSet<String>,
    pub position: [f32; 3],
    pub trigger_bounds: Option<TriggerBounds>,
    pub region_volume: Option<RegionVolume>,
}

impl Interactable {
    pub(crate) fn is_exit_like(&self) -> bool {
        self.class_names.iter().any(|name| {
            let lower = name.to_ascii_lowercase();
            lower.contains("exit")
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TriggerBounds {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

#[derive(Debug, Clone, PartialEq)]
pub struct RegionVolume {
    pub thing_guid: i32,
    pub origin: [f32; 3],
    pub rotation_degrees: [f32; 3],
    pub sector_links: Vec<u32>,
    pub planes: Vec<RegionPlane>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RegionPlane {
    pub normal: [f32; 3],
    pub distance: f32,
}

impl RegionVolume {
    pub fn contains_world_point(&self, point: [f32; 3]) -> bool {
        self.contains_world_point_at(point, self.origin, self.rotation_degrees)
    }

    pub fn contains_world_point_at(
        &self,
        point: [f32; 3],
        origin: [f32; 3],
        rotation_degrees: [f32; 3],
    ) -> bool {
        let relative = [
            point[0] - origin[0],
            point[1] - origin[1],
            point[2] - origin[2],
        ];
        let Some(local) =
            re_scene::thing_inverse_transform_vector_for_orientation(rotation_degrees, relative)
        else {
            return false;
        };
        self.planes.iter().all(|plane| {
            plane.normal[0] * local[0] + plane.normal[1] * local[1] + plane.normal[2] * local[2]
                <= plane.distance
        })
    }
}

impl TriggerBounds {
    pub fn center(self) -> [f32; 3] {
        [
            (self.min[0] + self.max[0]) * 0.5,
            (self.min[1] + self.max[1]) * 0.5,
            (self.min[2] + self.max[2]) * 0.5,
        ]
    }

    pub fn include(&mut self, other: Self) {
        for axis in 0..3 {
            self.min[axis] = self.min[axis].min(other.min[axis]);
            self.max[axis] = self.max[axis].max(other.max[axis]);
        }
    }
}

#[derive(Debug, Clone)]
pub struct InteractionHit {
    pub interactable: Interactable,
    pub distance: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct InteractionQuery {
    pub player_position: [f32; 3],
    pub camera_eye: [f32; 3],
    pub camera_forward: [f32; 3],
}

#[derive(Debug, Clone)]
pub struct InteractionReport {
    pub callback_name: String,
    pub invocations: usize,
    pub new_world_commands: usize,
    pub render_updates: Vec<ScriptRenderUpdate>,
    pub sequence_events: Vec<ScriptSequenceEvent>,
}

#[derive(Debug, Clone)]
pub struct CombatTarget {
    pub actor_guid: i32,
    pub thing_handle: u32,
    pub thing_index: usize,
    pub position: [f32; 3],
    pub distance: f32,
    pub health: f32,
    pub flags: i32,
}

#[derive(Debug, Clone)]
pub struct ItemTarget {
    pub item_guid: i32,
    pub position: [f32; 3],
    pub distance: f32,
    pub template_name: Option<String>,
}

#[derive(Debug, Clone)]
pub enum ClickTarget {
    Interactable(InteractionHit),
    Teleporter(TeleporterTarget),
    Item(ItemTarget),
    Unstake(CombatTarget),
    Attack(CombatTarget),
}

impl ClickTarget {
    pub fn distance(&self) -> f32 {
        match self {
            Self::Interactable(hit) => hit.distance,
            Self::Teleporter(target) => target.distance,
            Self::Item(target) => target.distance,
            Self::Unstake(target) => target.distance,
            Self::Attack(target) => target.distance,
        }
    }

    /// The thing the click acts on.
    pub fn thing_guid(&self) -> i32 {
        match self {
            Self::Interactable(hit) => hit.interactable.thing_handle as i32,
            Self::Teleporter(target) => target.teleporter_guid,
            Self::Item(target) => target.item_guid,
            Self::Unstake(target) | Self::Attack(target) => target.actor_guid,
        }
    }

    pub fn priority(&self) -> u8 {
        match self {
            Self::Interactable(_) => 0,
            Self::Teleporter(_) => 1,
            Self::Unstake(_) => 2,
            Self::Item(_) => 3,
            Self::Attack(_) => 4,
        }
    }
}

#[derive(Debug, Clone)]
pub struct TeleporterTarget {
    pub teleporter_guid: i32,
    pub position: [f32; 3],
    pub distance: f32,
}

#[derive(Debug, Clone)]
pub struct NpcCombatSource {
    pub actor_guid: i32,
    pub target_guid: i32,
    pub attack_mode: u32,
    pub distance: f32,
    pub damage: f32,
    pub damage_type: i32,
    pub min_range: Option<f32>,
    pub range: f32,
    pub range_far: Option<f32>,
    pub projectile_template_name: Option<String>,
    pub muzzle_flash_template_name: Option<String>,
    pub projectile_speed: Option<f32>,
    pub projectile_velocity: Option<[f32; 3]>,
    pub projectile_flags: u32,
    pub projectile_damage: Option<f32>,
    pub projectile_damage_type: Option<i32>,
    pub projectile_explosion_template: Option<String>,
    pub projectile_lifetime_ms: Option<i32>,
    pub projectile_max_distance: Option<f32>,
    pub projectile_physics_flags: u32,
    pub projectile_restitution: f32,
    pub projectile_gravity: f32,
    pub projectile_world_effect: Option<String>,
    pub weapon_accuracy: f32,
    pub weapon_attack_flags: u32,
    pub weapon_special_action_type: u32,
    pub weapon_special_action_value: f32,
    pub weapon_special_action_probability: f32,
    pub cooldown: Duration,
    pub decision_cooldown: Duration,
    pub ai_class_name: Option<String>,
    pub ai_attack_type: Option<u32>,
    pub ai_attack_flags: Option<u32>,
    pub ai_attack_alt_probability: Option<f32>,
    pub ai_chase_distance: Option<f32>,
    pub ai_break_distance: Option<f32>,
    pub weapon_template_name: Option<String>,
    pub weapon_script_class_name: Option<String>,
    /// The motion the attack plays, the weapon's for its attack mode.
    pub motion_mode: i32,
    pub player_target: bool,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct NpcTargetCandidate {
    pub position: [f32; 3],
    pub distance: f32,
    pub(crate) current_player: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActorTargetClearReport {
    pub actor_guid: i32,
    pub target_guid: i32,
    pub reason: &'static str,
    pub distance: Option<f32>,
    pub break_distance: Option<f32>,
}

#[derive(Debug, Clone)]
pub struct PlayerCombatSource {
    pub player_guid: i32,
    pub target: CombatTarget,
    pub distance: f32,
    pub damage: f32,
    pub damage_type: i32,
    pub min_range: Option<f32>,
    pub range: f32,
    pub range_far: Option<f32>,
    pub projectile_template_name: Option<String>,
    pub muzzle_flash_template_name: Option<String>,
    pub projectile_speed: Option<f32>,
    pub projectile_velocity: Option<[f32; 3]>,
    pub projectile_flags: u32,
    pub projectile_damage: Option<f32>,
    pub projectile_damage_type: Option<i32>,
    pub projectile_explosion_template: Option<String>,
    pub projectile_lifetime_ms: Option<i32>,
    pub projectile_max_distance: Option<f32>,
    pub projectile_physics_flags: u32,
    pub projectile_restitution: f32,
    pub projectile_gravity: f32,
    pub projectile_world_effect: Option<String>,
    pub weapon_accuracy: f32,
    pub weapon_attack_flags: u32,
    pub weapon_special_action_type: u32,
    pub weapon_special_action_value: f32,
    pub weapon_special_action_probability: f32,
    pub cooldown: Duration,
    pub weapon_template_name: Option<String>,
    pub weapon_script_class_name: Option<String>,
    /// Which of the weapon's two attack modes the attack uses.
    pub weapon_attack_mode: u32,
    pub attack_mode: i32,
    /// The motion the attack plays: the one a script asked for, else the weapon's.
    pub motion_mode: i32,
    pub control_mod: i32,
}

#[derive(Debug, Clone)]
pub(crate) struct ActorAttackProfile {
    pub attack_mode: u32,
    pub damage: f32,
    pub damage_type: i32,
    pub min_range: Option<f32>,
    pub range: f32,
    pub range_far: Option<f32>,
    pub projectile_template_name: Option<String>,
    pub muzzle_flash_template_name: Option<String>,
    pub projectile_speed: Option<f32>,
    pub projectile_velocity: Option<[f32; 3]>,
    pub projectile_flags: u32,
    pub projectile_damage: Option<f32>,
    pub projectile_damage_type: Option<i32>,
    pub projectile_explosion_template: Option<String>,
    pub projectile_lifetime_ms: Option<i32>,
    pub projectile_max_distance: Option<f32>,
    pub projectile_physics_flags: u32,
    pub projectile_restitution: f32,
    pub projectile_gravity: f32,
    pub projectile_world_effect: Option<String>,
    pub weapon_accuracy: f32,
    pub weapon_attack_flags: u32,
    pub weapon_special_action_type: u32,
    pub weapon_special_action_value: f32,
    pub weapon_special_action_probability: f32,
    pub cooldown: Duration,
    pub weapon_template_name: Option<String>,
    pub weapon_script_class_name: Option<String>,
    /// The motion the weapon's attack mode plays.
    pub motion_mode: i32,
}

#[derive(Debug, Clone)]
pub struct ActorNavPath {
    pub target: [f32; 3],
    pub waypoints: Vec<[f32; 3]>,
    pub next_waypoint: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ActorMotionUpdate {
    pub actor_guid: i32,
    pub motion_mode: i32,
    pub speed: f32,
}

#[derive(Debug, Default)]
pub struct ChaseTick {
    pub render_updates: Vec<ScriptRenderUpdate>,
    pub motion_updates: Vec<ActorMotionUpdate>,
}

/// A step of the actors that run in fear.
#[derive(Debug, Default)]
pub struct AfraidTick {
    pub render_updates: Vec<ScriptRenderUpdate>,
    pub motion_updates: Vec<ActorMotionUpdate>,
    /// The actors that cry out in fear.
    pub cries: Vec<i32>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct MajestyEffectState {
    pub(crate) recipient_guid: i32,
    pub source_guid: i32,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct PossessingEffectState {
    pub(crate) possessor_guid: i32,
    pub target_guid: i32,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct PetEffectState {
    pub(crate) master_guid: i32,
    pub(crate) pet_guid: i32,
}

#[derive(Debug, Clone)]
pub struct ActorAiProfile {
    pub class_name: String,
    pub team: Option<i32>,
    pub behavior_class: u32,
    pub interest_num: i32,
    pub wander_radius: f32,
    pub walk_speed: f32,
    pub run_speed: f32,
    pub move_flags: u32,
    pub move_rate_ms: i32,
    pub move_distance: f32,
    pub mind_flags: u32,
    pub initial_mode_raw: i32,
    pub attack_type: u32,
    pub attack_flags: u32,
    pub attack_rate_ms: i32,
    pub attack_alt_probability: f32,
    pub chase_distance: f32,
    pub search_style: u32,
    pub search_distance: f32,
    pub break_distance: f32,
    pub very_low_health_percent: f32,
    pub low_health_percent: f32,
    /// The share of its health an actor must lose to one wound to turn on whoever dealt it.
    pub high_damage_percent: f32,
    pub low_blood_percent: f32,
    pub discipline_heal_rate_ms: i32,
    /// How often the actor strengthens itself, and how likely it is to when it may.
    pub discipline_buff_rate_ms: i32,
    pub discipline_buff_percent: f32,
    /// How often the actor harms its target by disciplines, and how likely it is to.
    pub discipline_damage_rate_ms: i32,
    pub discipline_damage_percent: f32,
    /// How often the actor feeds on its target, and how likely it is to.
    pub discipline_feed_rate_ms: i32,
    pub discipline_feed_percent: f32,
    pub item_heal_rate_ms: i32,
    pub item_blood_rate_ms: i32,
    /// How long at most the actor drinks from one victim beyond the shortest while.
    pub feed_duration_ms: i32,
    /// How long at least the actor takes to come to itself when woken.
    pub wakeup_delay_ms: i32,
    pub disciplines: Vec<(String, u32)>,
}

/// The team of an actor whose template names none.
pub(crate) const ACTOR_TEAM_NONE: i32 = 8;

/// What an actor of the behaviour does when nothing is asked of it.
pub fn initial_ai_mode(thing_type: Option<u32>, behavior_class: u32) -> i32 {
    if thing_type == Some(7) {
        return AI_MODE_RAW_PARTY;
    }
    match behavior_class {
        1 => AI_MODE_RAW_PEDWANDER,
        3 => AI_MODE_RAW_PEDFLY,
        4 => AI_MODE_RAW_STATIC,
        _ => AI_MODE_RAW_ENEMYSEARCH,
    }
}

impl ActorAiProfile {
    /// Tells scripts what the actor does and which disciplines it has.
    pub(crate) fn seed(&self, host: &mut crate::RuntimeCodexHost, actor_guid: i32) {
        host.seed_actor_ai_mode(actor_guid, Some(self.initial_mode_raw));
        for (name, level) in &self.disciplines {
            let level = i32::try_from(*level).unwrap_or(i32::MAX);
            host.seed_actor_discipline_name(actor_guid, name, level, None);
        }
    }

    pub fn from_plan(ai: &re_scene::RenderSceneActorAiPlan) -> Self {
        Self {
            class_name: ai.ai_class_name.clone(),
            // Who has no side of its own is on the one that has no enemies.
            team: Some(ai.team.unwrap_or(ACTOR_TEAM_NONE)),
            behavior_class: ai.behavior_class,
            interest_num: ai.interest_num,
            wander_radius: f32::from_bits(ai.wander_radius_bits),
            walk_speed: ai
                .walk_speed_bits
                .map(f32::from_bits)
                .filter(|speed| speed.is_finite() && *speed > 0.0)
                .unwrap_or(NPC_CHASE_SPEED),
            run_speed: ai
                .run_speed_bits
                .map(f32::from_bits)
                .filter(|speed| speed.is_finite() && *speed > 0.0)
                .unwrap_or(NPC_CHASE_SPEED),
            move_flags: ai.move_flags,
            move_rate_ms: ai.move_rate_ms,
            move_distance: f32::from_bits(ai.move_distance_bits),
            mind_flags: ai.mind_flags,
            initial_mode_raw: initial_ai_mode(ai.thing_type, ai.behavior_class),
            attack_type: ai.attack_type,
            attack_flags: ai.attack_flags,
            attack_rate_ms: ai.attack_rate_ms,
            attack_alt_probability: f32::from_bits(ai.attack_alt_probability_bits),
            chase_distance: f32::from_bits(ai.chase_distance_bits),
            search_style: ai.search_style,
            search_distance: f32::from_bits(ai.search_distance_bits),
            break_distance: f32::from_bits(ai.break_distance_bits),
            very_low_health_percent: f32::from_bits(ai.very_low_health_percent_bits),
            low_health_percent: f32::from_bits(ai.low_health_percent_bits),
            high_damage_percent: f32::from_bits(ai.high_damage_percent_bits),
            low_blood_percent: f32::from_bits(ai.low_blood_percent_bits),
            discipline_heal_rate_ms: ai.discipline_heal_rate_ms,
            discipline_buff_rate_ms: ai.discipline_buff_rate_ms,
            discipline_buff_percent: f32::from_bits(ai.discipline_buff_percent_bits),
            discipline_damage_rate_ms: ai.discipline_damage_rate_ms,
            discipline_damage_percent: f32::from_bits(ai.discipline_damage_percent_bits),
            discipline_feed_rate_ms: ai.discipline_feed_rate_ms,
            discipline_feed_percent: f32::from_bits(ai.discipline_feed_percent_bits),
            item_heal_rate_ms: ai.item_heal_rate_ms,
            item_blood_rate_ms: ai.item_blood_rate_ms,
            feed_duration_ms: ai.feed_duration_ms,
            wakeup_delay_ms: ai.wakeup_delay_ms,
            disciplines: ai.disciplines.clone(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ActorTargetAcquireReport {
    pub actor_guid: i32,
    pub target_guid: i32,
    pub distance: f32,
    pub search_distance: f32,
    pub search_style: u32,
}

#[derive(Debug, Clone, Copy)]
pub struct TargetedDisciplineRequest {
    pub source_session_index: usize,
    pub actor_guid: i32,
    pub target_guid: i32,
    pub metadata: crate::RuntimeActorDisciplineCastMetadata,
}

#[derive(Debug, Default)]
pub struct FrenziedTick {
    pub effects: ScriptEffects,
    pub discipline_requests: Vec<TargetedDisciplineRequest>,
}

#[derive(Debug, Clone)]
pub struct PartyDisciplineRequest {
    pub source_session_index: usize,
    pub actor_guid: i32,
    pub metadata: crate::RuntimeActorDisciplineCastMetadata,
}

#[derive(Debug, Default)]
pub struct PartySelfPreservationTick {
    pub effects: ScriptEffects,
    pub discipline_requests: Vec<PartyDisciplineRequest>,
}

/// What dealt a wound.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum HurtBy {
    /// An effect, a script or anything else.
    #[default]
    Other,
    /// A blow with a weapon of these attack flags.
    Blow { weapon_flags: u32 },
    /// A shot that struck here.
    Shot { at: [f32; 3] },
    /// An explosion.
    Blast,
    /// One who drank it dry.
    Drinking,
}

/// A wound an actor took, for how it sounds and looks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ActorHurt {
    pub actor_guid: i32,
    pub damage: f32,
    pub damage_type: i32,
    pub killed: bool,
    /// Who dealt it, or zero.
    pub attacker_guid: i32,
    pub by: HurtBy,
}

#[derive(Debug, Clone)]
pub struct CombatReport {
    pub target: CombatTarget,
    pub old_health: f32,
    pub new_health: f32,
    pub damage: f32,
    pub killed: bool,
    pub new_world_commands: usize,
    pub render_updates: Vec<ScriptRenderUpdate>,
    pub sequence_events: Vec<ScriptSequenceEvent>,
}

#[derive(Debug, Clone, Default)]
pub struct ProjectileFireReport {
    pub projectile_guid: Option<i32>,
    pub new_world_commands: usize,
    pub render_updates: Vec<ScriptRenderUpdate>,
}

#[derive(Debug, Clone)]
pub struct ActorEffectReport {
    pub actor_guid: i32,
    pub effect_guid: i32,
    pub effect_name: String,
    pub damage: f32,
    pub combat_report: CombatReport,
}

#[derive(Debug, Clone, Default)]
pub struct ActorEffectAdvanceReport {
    pub ticks: Vec<ActorEffectReport>,
    pub script_effects: ScriptEffects,
}

#[derive(Debug, Clone)]
pub(crate) struct ActorEffectSnapshot {
    pub actor_guid: i32,
    pub effect_guid: i32,
    pub effect_name: Option<String>,
    pub flags: i32,
    pub duration: i32,
    pub creator_guid: i32,
    pub effect_type: Option<u32>,
    pub(crate) effect_subtype: Option<u32>,
    pub(crate) resolved_value: Option<f32>,
    pub tick_ms: i32,
}

#[derive(Debug, Clone, Default)]
pub struct ScriptEffects {
    pub new_world_commands: usize,
    pub render_updates: Vec<ScriptRenderUpdate>,
    pub sequence_events: Vec<ScriptSequenceEvent>,
}

impl ScriptEffects {
    /// Adds what came after.
    pub(crate) fn extend(&mut self, later: Self) {
        self.new_world_commands += later.new_world_commands;
        self.render_updates.extend(later.render_updates);
        self.sequence_events.extend(later.sequence_events);
    }
}

pub fn resolved_read_text(
    catalog: &BTreeMap<String, re_formats::ChronicleText>,
    name: &str,
) -> Option<re_formats::ChronicleText> {
    catalog.get(&name.to_ascii_lowercase()).cloned()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScriptSequenceEvent {
    ConversationExecute {
        script_guid: i32,
        conversation_name: Option<String>,
        conversation_file: Option<String>,
        flags: i32,
        starter_guid: i32,
        npc_guid: i32,
    },
    ConversationChoices {
        script_guid: i32,
        starter_guid: i32,
        voice_keys: Vec<String>,
    },
    ConversationVoice {
        voice_key: String,
        volume_percent: i32,
        speaker_guid: i32,
        /// The name the line is shown under in the subtitles.
        speaker_name: String,
    },
    ConversationUiOpen,
    ConversationUiClose,
    ConversationActorMotion {
        actor_guid: i32,
        motion_mode: i32,
    },
    ConversationClear,
    ConversationAutoEnd {
        script_guid: i32,
        starter_guid: i32,
        invocations: usize,
    },
    ActorKilled {
        actor_guid: i32,
        killer_guid: i32,
        invocations: usize,
    },
    ActorDamaged {
        actor_guid: i32,
        damager_guid: i32,
        damage_bits: u32,
        damage_type: i32,
        invocations: usize,
    },
    ActorSoaked {
        actor_guid: i32,
        cause_guid: i32,
        damage_bits: u32,
        damage_type: i32,
        soak_bits: u32,
        invocations: usize,
    },
    ActorHit {
        damager_guid: i32,
        damaged_guid: i32,
        damage_bits: u32,
        invocations: usize,
    },
    ActorUnstill {
        actor_guid: i32,
        invocations: usize,
    },
    ActorStill {
        actor_guid: i32,
        invocations: usize,
    },
    ActorAwakened {
        actor_guid: i32,
        awakener_guid: i32,
        invocations: usize,
    },
    ExitStateChanged {
        invocations: usize,
    },
    ThingCreated {
        thing_guid: i32,
        invocations: usize,
    },
    ThingDestroyed {
        thing_guid: i32,
        destroyer_guid: i32,
        invocations: usize,
    },
    ItemPickedUp {
        item_guid: i32,
        picker_guid: i32,
        accepted: bool,
        invocations: usize,
    },
    ItemWorn {
        item_guid: i32,
        wearer_guid: i32,
        invocations: usize,
    },
    ItemUnworn {
        item_guid: i32,
        wearer_guid: i32,
        accepted: bool,
        invocations: usize,
    },
    ItemUsed {
        item_guid: i32,
        user_guid: i32,
        accepted: bool,
        invocations: usize,
    },
    ItemCanUse {
        item_guid: i32,
        user_guid: i32,
        accepted: bool,
        invocations: usize,
    },
    ActorItemWorn {
        actor_guid: i32,
        item_guid: i32,
        invocations: usize,
    },
    ActorItemUnworn {
        actor_guid: i32,
        item_guid: i32,
        accepted: bool,
        invocations: usize,
    },
    ActorItemCanUse {
        actor_guid: i32,
        item_guid: i32,
        accepted: bool,
        invocations: usize,
    },
    ThingTriggered {
        thing_guid: i32,
        triggerer_guid: i32,
        trigger_id: i32,
        params: [u32; 4],
        invocations: usize,
    },
    WeaponHit {
        class_name: String,
        damager_guid: i32,
        damaged_guid: i32,
        damage_bits: u32,
        invocations: usize,
    },
    ActorEffectStarted {
        class_name: String,
        actor_guid: i32,
        effect_guid: i32,
        creator_guid: i32,
        duration: i32,
    },
    ActorEffectEnded {
        class_name: String,
        actor_guid: i32,
        effect_guid: i32,
        creator_guid: i32,
        reason: i32,
    },
    CameraPathStarted {
        source_session_index: usize,
        client_guid: i32,
        script_guid: i32,
        path_name: Option<String>,
        speed_bits: u32,
    },
    CameraPathEnded {
        script_guid: i32,
        client_guid: i32,
        invocations: usize,
    },
    CameraReleased {
        client_guid: i32,
    },
    /// A script takes the camera and leaves it where it is.
    CameraHeld,
    /// A script takes the camera for a cutscene framed on one or two actors.
    CameraCutsceneSetup {
        client_guid: i32,
        target0_guid: i32,
        target1_guid: i32,
    },
    /// A script asks the cutscene camera for a shot, reached over `lerp_ms`.
    CameraShotSet {
        client_guid: i32,
        shot: i32,
        angle: i32,
        distance: i32,
        side: i32,
        lerp_ms: i32,
    },
    Text {
        script_guid: i32,
        owner_guid: i32,
        thing_guid: i32,
        text_name: Option<String>,
    },
    BuySellExecute {
        source_session_index: usize,
        script_guid: i32,
        thing_guid: i32,
        shopper_guid: i32,
        flags: i32,
    },
    BuySellAdd {
        script_guid: i32,
        filename: Option<String>,
        thing_guid: i32,
        description_id: Option<String>,
        flags: i32,
        buy_rate_bits: u32,
        sell_rate_bits: u32,
        sell_flags: i32,
    },
    BuySellBegin {
        script_guid: i32,
        flags: i32,
    },
    BuySellEnd {
        script_guid: i32,
        flags: i32,
    },
    BuySellClosed {
        script_guid: i32,
        aborted: bool,
        feedback_requested: bool,
        invocations: usize,
    },
    ReadText {
        owner_guid: i32,
        thing_guid: i32,
        text: re_formats::ChronicleText,
    },
    /// The sound an item makes in the hands of an actor.
    ItemFoley {
        item_guid: i32,
        actor_guid: i32,
        mode: u32,
    },
    ThingFoley {
        thing_guid: i32,
        mode: u32,
    },
    SoundCreateAtThing {
        sound_guid: i32,
        name: Option<String>,
        min_dist_bits: u32,
        max_dist_bits: u32,
        volume: i32,
        flags: i32,
        thing_guid: i32,
    },
    SoundCreateLocal {
        sound_guid: i32,
        name: Option<String>,
        volume: i32,
        pan: i32,
        flags: i32,
        client_guid: i32,
    },
    SoundCreateAtPos {
        sound_guid: i32,
        name: Option<String>,
        min_dist_bits: u32,
        max_dist_bits: u32,
        volume: i32,
        pan: i32,
        flags: i32,
        position_bits: [u32; 3],
    },
    SoundPlayVoice {
        source_guid: i32,
        voice_id: Option<String>,
        volume: i32,
    },
    SoundStop {
        sound_guid: i32,
    },
    SoundStartMusic {
        name: Option<String>,
        volume: i32,
    },
    SoundStopMusic,
    SoundSetMusicVolume {
        volume: i32,
    },
    SoundStartAmbient {
        name: Option<String>,
        volume: i32,
    },
    SoundStopAmbient,
    SoundSetAmbientVolume {
        volume: i32,
    },
    ConsolePrint {
        operation: crate::ConsoleOperation,
        argument: Option<String>,
        localized: bool,
        client_guid: i32,
        flags: i32,
        message: Option<String>,
        color: i32,
    },
    PartyTeleport {
        kind: crate::RuntimePartyTeleportKind,
        actor_guid: i32,
        entrance_num: i32,
    },
    /// A script had someone stand still or drop what it was about to do.
    ActorOrdersDropped {
        actor_guid: i32,
    },
    TeleporterActivate {
        teleporter_guid: i32,
        destination_guid: i32,
        destination_location: i32,
        direction: bool,
        player_guid: i32,
    },
    ChangeChronicle {
        chronicle: Option<String>,
    },
    ChangeScene {
        location: Option<String>,
        scene: Option<String>,
    },
    TakeExit {
        exit_num: i32,
        actor_guid: i32,
    },
    Jump {
        location: Option<String>,
        entrance_num: i32,
    },
    Advance {
        player_guid: i32,
    },
    /// The vault screen opens for `client_guid`.
    Vault {
        client_guid: i32,
    },
    /// The screen a game is saved from opens.
    SaveGame,
}

#[derive(Debug, Clone, Default)]
pub struct ScriptAdvanceReport {
    pub invocations: usize,
    pub new_world_commands: usize,
    pub render_updates: Vec<ScriptRenderUpdate>,
    pub sequence_events: Vec<ScriptSequenceEvent>,
    pub actor_motion_updates: Vec<ActorMotionUpdate>,
    pub world_move_stopped: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ScriptRenderUpdate {
    Translate {
        thing_index: usize,
        thing_handle: u32,
        from: [f32; 3],
        to: [f32; 3],
    },
    MoveToFrame {
        thing_index: usize,
        thing_handle: u32,
        from: [f32; 3],
        to: [f32; 3],
        rotation_degrees: [f32; 3],
    },
    RotatePivot {
        thing_index: usize,
        thing_handle: u32,
        pivot: [f32; 3],
        rotation_degrees: [f32; 3],
    },
    SetHidden {
        thing_index: usize,
        thing_handle: u32,
        hidden: bool,
    },
    DynamicModelSetPosition {
        thing_guid: i32,
        to: [f32; 3],
    },
    DynamicModelSetOrientation {
        thing_guid: i32,
        to: [f32; 3],
    },
    /// A thing that has no model yet gets one from its template (named by a handle in that
    /// session's strings): an item put down in the world that never lay in the scene.
    DynamicModelSpawn {
        source_session_index: usize,
        thing_guid: i32,
        template_name: u32,
    },
    DynamicModelSetHidden {
        thing_guid: i32,
        hidden: bool,
    },
    ModelMotionSetMode {
        thing_guid: i32,
        motion_set_mode: i32,
        motion: bool,
        speed_bits: u32,
    },
    ModelSet {
        source_session_index: usize,
        thing_guid: i32,
        model_name: Option<u32>,
        /// The model a loaded thing was saved with, which it most often has already.
        loaded: bool,
    },
    PlayerHeadModelSet {
        source_session_index: usize,
        player_guid: i32,
        model_name: Option<u32>,
    },
    ActorNoItemArmorSet {
        source_session_index: usize,
        actor_guid: i32,
        armor_name: Option<u32>,
    },
    ActorArmorVariantSet {
        actor_guid: i32,
        armor_name: [u8; 32],
    },
    ActorArmorVisibilitySet {
        actor_guid: i32,
    },
    ActorWeaponVariantSet {
        actor_guid: i32,
    },
    ActorWeaponVisibilitySet {
        actor_guid: i32,
    },
    ActorShieldVariantSet {
        actor_guid: i32,
    },
    ActorShieldVisibilitySet {
        actor_guid: i32,
    },
    ActorShapeShiftSet {
        source_session_index: usize,
        actor_guid: i32,
        template_name: Option<u32>,
        flags: i32,
    },
    ActorShapeShiftClear {
        actor_guid: i32,
    },
    ParticleThingSpawned {
        source_session_index: usize,
        thing_guid: i32,
        owner_guid: i32,
        template_name: Option<u32>,
    },
    ScriptProjectileFired {
        source_session_index: usize,
        projectile_guid: i32,
        owner_guid: i32,
        template_name: Option<u32>,
        target_guid: Option<i32>,
        target_position_bits: Option<[u32; 3]>,
        fire_offset_bits: Option<[u32; 3]>,
    },
    ParticleEmitterEnabled {
        thing_guid: i32,
        enabled: bool,
    },
    ParticleAttached {
        child_guid: i32,
        parent_guid: i32,
        attach_bone: i32,
        offset_bits: Option<[u32; 3]>,
        flags: i32,
    },
    ParticleDetached {
        child_guid: i32,
        parent_guid: i32,
    },
    ParticleThingRemoved {
        thing_guid: i32,
    },
    ActorActionStopped {
        actor_guid: i32,
    },
    /// An actor is told to drink from another.
    ActorFeed {
        actor_guid: i32,
        target_guid: i32,
    },
    ActorStopFeeding {
        actor_guid: i32,
    },
    /// A script took the action off a thing's model, so its motion shows again.
    ModelActionStopped {
        thing_guid: i32,
    },
    /// A script stopped a thing's motion: unless an action plays on it, its model drops to
    /// its rest pose.
    ModelMotionStopped {
        thing_guid: i32,
    },
    ActorCast {
        source_session_index: usize,
        actor_guid: i32,
        target_guid: i32,
        source_item_guid: i32,
        target_position_bits: Option<[u32; 3]>,
        discipline_name: Option<u32>,
        level: i32,
        flags: u32,
        motion_mode: i32,
        max_distance_bits: u32,
        resource_stat: i32,
        resource_cost_bits: u32,
        resource_sufficient: Option<bool>,
        recast_time_ms: i32,
    },
    CameraScreenEffect {
        start_time_ms: u32,
        command: re_scene::CameraScreenEffectCommand,
    },
    ModelAlpha {
        thing_guid: i32,
        alpha_bits: u32,
        ramp_time_bits: u32,
    },
    ModelScale {
        thing_guid: i32,
        command: crate::RuntimeScaleState,
    },
    ModelShellSet {
        source_session_index: usize,
        thing_guid: i32,
        material_name: Option<u32>,
        flags: u32,
        start_alpha_bits: u32,
        end_alpha_bits: u32,
        ramp_time_bits: u32,
    },
    ModelShellClear {
        thing_guid: i32,
    },
}

impl ScriptRenderUpdate {
    pub fn delta(self) -> [f32; 3] {
        match self {
            Self::Translate { from, to, .. } | Self::MoveToFrame { from, to, .. } => {
                [to[0] - from[0], to[1] - from[1], to[2] - from[2]]
            }
            Self::RotatePivot { .. } => [0.0; 3],
            Self::SetHidden { .. }
            | Self::DynamicModelSetPosition { .. }
            | Self::DynamicModelSetOrientation { .. }
            | Self::DynamicModelSetHidden { .. }
            | Self::DynamicModelSpawn { .. }
            | Self::ModelMotionSetMode { .. }
            | Self::ModelSet { .. }
            | Self::PlayerHeadModelSet { .. }
            | Self::ActorNoItemArmorSet { .. }
            | Self::ActorArmorVariantSet { .. }
            | Self::ActorArmorVisibilitySet { .. }
            | Self::ActorWeaponVariantSet { .. }
            | Self::ActorWeaponVisibilitySet { .. }
            | Self::ActorShieldVariantSet { .. }
            | Self::ActorShieldVisibilitySet { .. }
            | Self::ActorShapeShiftSet { .. }
            | Self::ActorShapeShiftClear { .. }
            | Self::ParticleThingSpawned { .. }
            | Self::ScriptProjectileFired { .. }
            | Self::ParticleEmitterEnabled { .. }
            | Self::ParticleAttached { .. }
            | Self::ParticleDetached { .. }
            | Self::ParticleThingRemoved { .. }
            | Self::ActorActionStopped { .. }
            | Self::ActorFeed { .. }
            | Self::ActorStopFeeding { .. }
            | Self::ModelActionStopped { .. }
            | Self::ModelMotionStopped { .. }
            | Self::ActorCast { .. }
            | Self::CameraScreenEffect { .. }
            | Self::ModelAlpha { .. }
            | Self::ModelScale { .. }
            | Self::ModelShellSet { .. }
            | Self::ModelShellClear { .. } => [0.0; 3],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ScriptPivotAnimation {
    pub thing_index: Option<usize>,
    pub thing_handle: u32,
    pub frame_num: i32,
    pub pivot: [f32; 3],
    pub rotation_degrees: [f32; 3],
    pub duration_ms: f32,
    pub started_at: Instant,
    pub(crate) last_progress: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ScriptFrameAnimation {
    pub thing_index: Option<usize>,
    pub thing_handle: u32,
    pub frame_num: i32,
    pub from: [f32; 3],
    pub to: [f32; 3],
    pub(crate) from_orientation: [f32; 3],
    pub rotation_degrees: [f32; 3],
    pub duration_ms: f32,
    pub started_at: Instant,
    pub(crate) last_progress: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ScriptFrameArrival {
    pub session_index: usize,
    pub thing_handle: u32,
    pub frame_num: i32,
}

/// An actor walking where a script sent it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ScriptActorWalk {
    pub thing_index: usize,
    pub thing_handle: u32,
    pub actor_guid: i32,
    pub to: [f32; 3],
    /// Units a second.
    pub speed: f32,
    pub last_step_at: Instant,
    /// The stops still ahead, the last of them being where the walk leads. `None` until the
    /// way is found.
    pub stops: Option<VecDeque<[f32; 3]>>,
    /// Whether the way follows the level's floors, or is a straight line for want of any.
    pub over_floors: bool,
    /// The stop the actor has turned to.
    pub faced: Option<[f32; 3]>,
    /// The spot beside the way the actor is stepping to, around something it got stuck behind.
    pub aside: Option<[f32; 3]>,
    /// The actor stands until then, letting someone out of the way.
    pub held_until: Option<Instant>,
    /// Whether it has already stood for the one in its way.
    pub waited: bool,
}

/// What a walk is held up by, on the way to `goal`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct WalkHindrance {
    pub goal: [f32; 3],
    /// The spot beside the way the actor is stepping to.
    pub aside: Option<[f32; 3]>,
    /// The actor stands until then.
    pub held_until: Option<Instant>,
    /// Whether it has already stood for the one in its way.
    pub waited: bool,
}

/// Which way a walker looks while it goes to `stop`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct WalkFacing {
    pub stop: [f32; 3],
    pub orientation: [f32; 3],
}

/// How a step of such a walk left it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ScriptWalkStep {
    Walking,
    /// The actor is where it was sent.
    Arrived,
    /// There is no way there, or someone stands on the spot. Nobody is told.
    GivenUp,
}

impl ScriptActorWalk {
    pub(crate) fn new(
        thing_index: usize,
        thing_handle: u32,
        actor_guid: i32,
        to: [f32; 3],
        speed: f32,
        now: Instant,
    ) -> Self {
        Self {
            thing_index,
            thing_handle,
            actor_guid,
            to,
            speed,
            last_step_at: now,
            stops: None,
            over_floors: false,
            faced: None,
            aside: None,
            held_until: None,
            waited: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ScriptActorArrival {
    pub session_index: usize,
    pub thing_handle: u32,
}

pub fn elapsed_ms(start: Instant) -> f32 {
    start.elapsed().as_secs_f32() * 1000.0
}

impl PendingInteract {
    pub fn from_interactable(interactable: &Interactable) -> Self {
        Self {
            session_index: interactable.session_index,
            thing_handle: interactable.thing_handle,
        }
    }
}

/// An item a player carries, as it goes with them to the next scene.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CarriedItem {
    pub guid: u32,
    pub template_name: String,
    pub flags: u32,
    pub charges: i32,
    pub slot_code: u32,
    pub grid_cell: Option<[u32; 2]>,
}

/// An item in the current player's inventory, as the UI needs to place it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InventoryItemView {
    pub item_guid: i32,
    pub icon: String,
    pub slot_code: u32,
    pub grid_x: u32,
    pub grid_y: u32,
    pub grid_width: u32,
    pub grid_height: u32,
}

/// The item currently held on the cursor.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HeldItemView {
    pub item_guid: i32,
    pub icon: String,
    pub grid_width: u32,
    pub grid_height: u32,
    pub cursor: [i32; 2],
}

/// A discipline shown on the status bar (`slot == -1` for the selected one).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DisciplineSlotView {
    pub slot: i32,
    pub name: String,
    pub level: i32,
    pub icon: String,
}

/// Voice line timings measured from the audio files.
#[derive(Debug, Clone, Default)]
pub struct VoiceTimingCatalog {
    /// Seconds per voice resource name.
    pub voice_duration: BTreeMap<String, u32>,
    /// Milliseconds per conversation voice line.
    pub conversation_voice_duration_ms: BTreeMap<String, u32>,
    /// Subtitle text per conversation voice line.
    pub conversation_voice_subtitles: BTreeMap<String, String>,
}

impl GameRuntime {
    /// A runtime over `world_state` with no script sessions loaded.
    pub fn from_world_state(world_state: crate::RuntimeWorldState) -> Self {
        GameRuntime {
            sessions: Vec::new(),
            world_state,
            read_text_catalog: BTreeMap::new(),
            conversation_catalog: BTreeMap::new(),
            conversation_voice_duration_ms: BTreeMap::new(),
            conversation_voice_subtitles: BTreeMap::new(),
            conversation_actor_cast_names: BTreeMap::new(),
            live_conversations: Vec::new(),
            conversation_weapon_redraws: Vec::new(),
            world_move_stop_pending: false,
            started_at: re_core::clock::now(),
            time_before_scene_ms: 0,
            console_switches: Default::default(),
            dynamic_things: Default::default(),
            unresolved_scripts: Default::default(),
            saved_spawns: Default::default(),
            initial_render_updates: Vec::new(),
            saved_poses: Vec::new(),
            held_poses: BTreeMap::new(),
            first_places: BTreeMap::new(),
            scene_places: BTreeMap::new(),
            homeward: BTreeSet::new(),
            errands: BTreeMap::new(),
            carried_looks: BTreeMap::new(),
            initial_events: Vec::new(),
            render_positions: BTreeMap::new(),
            render_orientations: BTreeMap::new(),
            pending_move_near: BTreeMap::new(),
            scene_treasure_classes: BTreeMap::new(),
            actor_render_bounds: BTreeMap::new(),
            thing_render_bounds: BTreeMap::new(),
            thing_proximity_radius_bits: BTreeMap::new(),
            thing_game_types: BTreeMap::new(),
            player_clan_definitions: BTreeMap::new(),
            discipline_group_order: Vec::new(),
            discipline_group_definitions: BTreeMap::new(),
            item_rollover_refresh_generation: BTreeMap::new(),
            actor_weapon_templates: BTreeMap::new(),
            actor_shape_shift_weapon_templates: BTreeMap::new(),
            thrown_weapon_items: BTreeMap::new(),
            actor_ai_profiles: BTreeMap::new(),
            actor_staked_at: BTreeMap::new(),
            actor_action_recovery_deadlines: BTreeMap::new(),
            actor_effect_action_disabled: BTreeSet::new(),
            feed_bites: BTreeMap::new(),
            feed_chasers: BTreeSet::new(),
            feed_chase_locomotion: BTreeSet::new(),
            humanity_losses: Vec::new(),
            actor_moments: Vec::new(),
            unsettled_hurts: Vec::new(),
            actor_healings: Vec::new(),
            watched_stats: BTreeMap::new(),
            actor_awakened: BTreeSet::new(),
            arrivals_settled: false,
            interest_points: Vec::new(),
            weapon_combat_stats: BTreeMap::new(),
            weapon_attack_ammo_current: BTreeMap::new(),
            weapon_active_attack_modes: BTreeMap::new(),
            pivot_animations: BTreeMap::new(),
            frame_animations: BTreeMap::new(),
            paths: BTreeMap::new(),
            actor_move_animations: BTreeMap::new(),
            actor_nav_paths: BTreeMap::new(),
            actor_walk_hindrances: BTreeMap::new(),
            actor_walk_facings: BTreeMap::new(),
            actor_next_search_at: BTreeMap::new(),
            actor_next_frenzied_at: BTreeMap::new(),
            actor_next_mesmerized_at: BTreeMap::new(),
            actor_mesmerized_destinations: BTreeMap::new(),
            mesmerized_locomotion: BTreeSet::new(),
            actor_dazed_destinations: BTreeMap::new(),
            actor_next_dazed_at: BTreeMap::new(),
            actor_next_majesty_at: BTreeMap::new(),
            actor_majesty_effects: BTreeMap::new(),
            actor_possessing_effects: BTreeMap::new(),
            actor_pet_effects: BTreeMap::new(),
            actor_pet_master_guids: BTreeMap::new(),
            actor_pet_master_slots: BTreeMap::new(),
            actor_pet_linked_flags: BTreeSet::new(),
            actor_pet_destinations: BTreeMap::new(),
            actor_next_pet_at: BTreeMap::new(),
            actor_party_follow_destinations: BTreeMap::new(),
            actor_next_party_follow_at: BTreeMap::new(),
            actor_party_avoid_guid: BTreeMap::new(),
            actor_party_skip_follow_once: BTreeSet::new(),
            actor_next_ai_support_at: BTreeMap::new(),
            actor_next_item_blood_at: BTreeMap::new(),
            companion_orders: CompanionOrders::default(),
            companion_next_thought_at: BTreeMap::new(),
            companions_out_of_ammo: BTreeMap::new(),
            shot_side_steps: BTreeMap::new(),
            actor_next_discipline_at: BTreeMap::new(),
            heard_attackers: Vec::new(),
            actor_wanted_until: BTreeMap::new(),
            actor_enemy_move_destinations: BTreeMap::new(),
            actor_next_enemy_move_at: BTreeMap::new(),
            actor_guard_return_mode: BTreeMap::new(),
            actor_guard_until: BTreeMap::new(),
            actor_next_guard_update_at: BTreeMap::new(),
            actor_guard_move_destinations: BTreeMap::new(),
            actor_next_guard_move_at: BTreeMap::new(),
            actor_guard_move_running: BTreeSet::new(),
            actor_afraid_previous_mode: BTreeMap::new(),
            actor_afraid_destinations: BTreeMap::new(),
            actor_next_afraid_at: BTreeMap::new(),
            actor_next_afraid_alert_at: BTreeMap::new(),
            actor_next_afraid_foley_at: BTreeMap::new(),
            actor_next_possessing_at: BTreeMap::new(),
            actor_pedwander_destinations: BTreeMap::new(),
            actor_next_pedwander_at: BTreeMap::new(),
            actor_pedfly_destinations: BTreeMap::new(),
            actor_next_pedfly_at: BTreeMap::new(),
            body_fade_times: BTreeMap::new(),
            fading_things: Vec::new(),
            actor_attack_approach_running: BTreeMap::new(),
            npc_chase_locomotion: BTreeSet::new(),
            party_chase_locomotion: BTreeSet::new(),
            party_follow_locomotion: BTreeSet::new(),
            pet_locomotion: BTreeSet::new(),
            afraid_locomotion: BTreeSet::new(),
            dazed_locomotion: BTreeSet::new(),
            pedwander_locomotion: BTreeSet::new(),
            pedfly_locomotion: BTreeSet::new(),
            send_to_pos_locomotion: BTreeSet::new(),
            game_random: re_core::rng::SharedRandom::default(),
            actor_hurts: Vec::new(),
            actor_effect_runtimes: BTreeMap::new(),
            actor_effect_script_instances: BTreeMap::new(),
            discipline_script_instances: BTreeMap::new(),
            region_triggers_inside: BTreeMap::new(),
            region_trigger_sectors: BTreeMap::new(),
            region_trigger_dirty_things: BTreeSet::new(),
            game_touch_frame_token: 0,
        }
    }
}
