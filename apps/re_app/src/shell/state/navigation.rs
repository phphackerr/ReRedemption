//! Scripted camera paths and teleporter arrivals.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct WindowPendingTeleporterArrival {
    pub(crate) destination_guid: i32,
    pub(crate) destination_location: i32,
    pub(crate) direction: bool,
    pub(crate) player_guid: i32,
}
