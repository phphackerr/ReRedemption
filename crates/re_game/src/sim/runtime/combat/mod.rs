//! Attacks, projectiles, damage, staking and death.

use super::*;

mod attacks;
mod condition;
mod damage;
mod feeding;
mod projectiles;
mod staking;
mod weapons;

pub(crate) use attacks::*;
pub use condition::ActorMoment;
pub(crate) use condition::*;
pub(crate) use damage::*;
pub use feeding::*;
#[allow(unused_imports)]
pub(crate) use projectiles::*;
#[allow(unused_imports)]
pub(crate) use staking::*;
#[allow(unused_imports)]
pub(crate) use weapons::*;
