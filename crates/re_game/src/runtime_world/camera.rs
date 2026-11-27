//! Camera state and screen effects.

use super::*;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RuntimeCameraState {
    pub effects: BTreeMap<i32, RuntimeCameraEffectState>,
    pub(crate) cutscene: Option<RuntimeCameraCutsceneState>,
    pub shot: Option<RuntimeCameraShotState>,
    pub path: Option<RuntimeCameraPathState>,
    pub(crate) released_clients: BTreeSet<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeCameraEffectState {
    Fade {
        client_guid: i32,
        initial_bits: u32,
        target_bits: u32,
        fade_time_bits: u32,
        bounce: bool,
    },
    Flash {
        client_guid: i32,
        initial_bits: u32,
        target_bits: u32,
        fade_time_bits: u32,
        color: i32,
        bounce: bool,
    },
    Filter {
        client_guid: i32,
        filter_time_bits: u32,
        color: i32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RuntimeCameraCutsceneState {
    pub client_guid: i32,
    pub target0_guid: i32,
    pub target1_guid: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuntimeCameraShotState {
    pub client_guid: i32,
    pub shot: i32,
    pub angle: i32,
    pub distance: i32,
    pub side: i32,
    pub lerp_time_bits: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuntimeCameraPathState {
    pub client_guid: i32,
    pub script_guid: i32,
    pub path_name: Option<u32>,
    pub speed_bits: u32,
}
