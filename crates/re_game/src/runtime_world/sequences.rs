//! Sequences, teleports and exits.

use super::*;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RuntimeSequenceState {
    pub chronicle_name: Option<u32>,
    pub current_location: Option<u32>,
    pub current_scene: Option<u32>,
    pub changed_scenes: BTreeMap<Option<u32>, Option<u32>>,
    pub changed_exits: BTreeMap<(Option<u32>, i32), (Option<u32>, i32)>,
    pub open_exits: BTreeSet<(Option<u32>, i32)>,
    pub closed_exits: BTreeSet<(Option<u32>, i32)>,
    pub location_flags: BTreeMap<Option<u32>, i32>,
    pub(crate) last_jump: Option<RuntimeSequenceJumpState>,
    pub(crate) last_take_exit: Option<RuntimeSequenceTakeExitState>,
    pub(crate) setup_advance: Option<RuntimeSequenceSetupAdvanceState>,
    pub(crate) portal_location: Option<(i32, i32)>,
    pub(crate) revive_location: Option<(i32, i32)>,
    pub(crate) nss_index: i32,
    pub current_player_guid: Option<i32>,
    pub(crate) last_party_teleport: Option<RuntimePartyTeleportState>,
    pub(crate) end_game_requested: bool,
    pub(crate) chronicle_flags: BTreeSet<i32>,
    pub(crate) teleporter_destinations: BTreeMap<i32, i32>,
    pub(crate) teleporter_destination_locations: BTreeMap<i32, i32>,
    pub(crate) teleporter_directions: BTreeMap<i32, bool>,
    pub(crate) teleporter_portal_entrances: BTreeMap<i32, i32>,
    pub(crate) teleporter_creator_guids: BTreeMap<i32, i32>,
    pub(crate) teleporter_flags: BTreeMap<i32, i32>,
    pub(crate) teleporter_expire_times: BTreeMap<i32, i32>,
    pub(crate) last_teleporter_activation: Option<(i32, i32, i32, bool, i32)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RuntimeSequenceJumpState {
    pub location: Option<u32>,
    pub entrance_num: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RuntimeSequenceTakeExitState {
    pub exit_num: i32,
    pub actor_guid: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RuntimeSequenceSetupAdvanceState {
    pub location: Option<u32>,
    pub scene: Option<u32>,
    pub entrance_num: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimePartyTeleportKind {
    Entrance,
    Conversation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RuntimePartyTeleportState {
    pub kind: RuntimePartyTeleportKind,
    pub actor_guid: i32,
    pub entrance_num: i32,
}
