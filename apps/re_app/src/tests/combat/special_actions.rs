//! Throws, staking and other special actions.

use super::*;

#[test]
pub(crate) fn click_target_prefers_unstake_over_attack_for_same_actor() {
    let unstake = test_attack_target(24.0);
    let attack = unstake.clone();
    let target = best_click_target(None, None, None, Some(unstake), Some(attack)).expect("target");
    assert!(matches!(target, ClickTarget::Unstake(_)));
}

#[test]
pub(crate) fn melee_special_action_uses_throw_and_thrown_motion_ranges() {
    assert_eq!(special_action_motion_modes(0), (237, 242));
    assert_eq!(special_action_motion_modes(3), (240, 245));
    assert_eq!(special_action_motion_modes(99), (240, 245));
}

#[test]
pub(crate) fn melee_special_action_moves_victim_along_attacker_forward() {
    assert_eq!(
        special_action_destination([10.0, 20.0, 30.0], glam::Vec2::new(0.0, 1.0), 200.0),
        [10.0, 220.0, 30.0]
    );
}
