//! Behaviour tests for the game simulation.

use super::*;
use crate::{
    CodexSceneCallback, CodexSceneScriptBinding, CodexSceneScriptPlan, CodexSceneScriptSource,
};

mod advancement;
mod ai;
mod bodies;
mod combat;
mod condition;
mod conversation;
mod disciplines;
mod effects;
mod feeding;
mod inventory;
mod lasting_effects;
mod loot;
mod misc;
mod party;
mod paths;
mod quests;
mod scripts;
mod world;

#[allow(unused_imports)]
pub(crate) use advancement::*;
pub(crate) use ai::*;
#[allow(unused_imports)]
pub(crate) use combat::*;
#[allow(unused_imports)]
pub(crate) use conversation::*;
#[allow(unused_imports)]
pub(crate) use disciplines::*;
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
pub(crate) use scripts::*;
#[allow(unused_imports)]
pub(crate) use world::*;
