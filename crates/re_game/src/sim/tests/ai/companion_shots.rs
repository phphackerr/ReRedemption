//! Tests: companions seeing to their weapons and their line of fire.

use super::super::lasting_effects::{HUMAN, VAMPIRE};
use super::fight_disciplines::companion;
use super::*;

const LEADER: i32 = 901;
const BOW: i32 = 950;
const SWORD: i32 = 951;
const EMPTY_BOW: i32 = 952;
const ARROWS: i32 = 953;

/// Gives the companion a thing it carries: a bow of one shot and none left, a sword, or arrows.
fn give(runtime: &mut GameRuntime, item_guid: i32, slot_code: u32, grid_x: u32) {
    let (kind, category, subtype) = match item_guid {
        ARROWS => (crate::RuntimeThingKind::Item, 9, 7),
        _ => (crate::RuntimeThingKind::Weapon, 1, 0),
    };
    let (template, flags) = match item_guid {
        SWORD => ("sword", 4),
        ARROWS => ("arrows", 0),
        _ => ("bow", 5),
    };
    let place = crate::RuntimeInventoryPlacement {
        slot_code,
        grid_x: Some(grid_x),
        grid_y: Some(0),
    };
    let host = runtime.sessions[0].session.script_runtime.host_mut();
    let name = host.intern_host_string(template);
    host.register_thing_kind(item_guid, kind);
    host.seed_item_template_profile(item_guid, 8, Some(0), category, subtype, 0, 3, [flags; 2]);
    host.seed_thing_template_name(item_guid, Some(name));
    host.seed_actor_inventory_item_placement(VAMPIRE, item_guid, place);
    runtime.world_state.seed_starting_inventory_item(
        VAMPIRE,
        item_guid,
        Some(name),
        kind,
        0,
        slot_code,
        category,
        subtype,
        3,
        &[],
    );
    let mode = re_scene::WeaponAttackModeCombatStats {
        ammo_max: Some(if flags & 1 != 0 { 1 } else { 0 }),
        ammo_type: Some(7),
        attack_flags: flags,
        ..Default::default()
    };
    let stats = re_scene::WeaponTemplateCombatStats {
        template_name: template.to_owned(),
        attack_modes: [mode.clone(), mode],
        ..Default::default()
    };
    runtime
        .weapon_combat_stats
        .insert(template.to_owned(), stats);
}

/// A companion with an empty bow in hand and the other things among what it carries.
fn archer(carried: &[i32]) -> (GameRuntime, Instant) {
    let (mut runtime, now) = companion(&[], 1);
    give(&mut runtime, BOW, 0x400, 0);
    let mut effects = ScriptEffects::default();
    assert!(runtime.change_actor_weapon(VAMPIRE, BOW, &mut effects));
    for (item_guid, column) in carried.iter().zip([0, 3, 6]) {
        give(&mut runtime, *item_guid, 0x400, column);
    }
    (runtime, now)
}

fn in_hand(runtime: &GameRuntime) -> Option<i32> {
    runtime.world_state.actor(VAMPIRE)?.current_weapon_guid
}

fn place(runtime: &GameRuntime, item_guid: i32) -> Option<u32> {
    let host = runtime.sessions[0].session.script_runtime.host();
    Some(host.item_inventory_placement(item_guid)?.slot_code)
}

#[test]
fn a_companion_loads_its_bow_while_it_has_arrows() {
    let (mut runtime, now) = archer(&[SWORD, ARROWS]);
    let weapon = runtime.ready_companion_weapon(VAMPIRE, now);
    let CompanionWeapon::Ready { ammo_guid } = weapon else {
        panic!("{weapon:?}");
    };
    assert_eq!(ammo_guid, Some(ARROWS));
    assert_eq!(in_hand(&runtime), Some(BOW));
}

#[test]
fn a_companion_out_of_arrows_takes_a_weapon_that_works() {
    let (mut runtime, now) = archer(&[EMPTY_BOW, SWORD]);
    let weapon = runtime.ready_companion_weapon(VAMPIRE, now);
    assert!(matches!(weapon, CompanionWeapon::Changed(_)), "{weapon:?}");
    assert_eq!(in_hand(&runtime), Some(SWORD));
    assert!(runtime.item_is_worn(SWORD) && !runtime.item_is_worn(BOW));
    assert_eq!(place(&runtime, SWORD), Some(8));
    // The bow went among what it carries.
    assert!(matches!(place(&runtime, BOW), Some(0x200 | 0x400)));
    let carried = &runtime.world_state.actor(VAMPIRE).unwrap().inventory;
    let mut carried = carried.clone();
    carried.sort_unstable();
    assert_eq!(carried, [BOW, SWORD, EMPTY_BOW]);
    assert_eq!(runtime.fighting_companions(), [(VAMPIRE, HUMAN)]);
}

#[test]
fn a_companion_with_nothing_to_shoot_says_so_and_follows_until_it_has() {
    let (mut runtime, now) = archer(&[EMPTY_BOW]);
    let mut remarks = |later| {
        let at = now + Duration::from_millis(later);
        match runtime.ready_companion_weapon(VAMPIRE, at) {
            CompanionWeapon::Empty { remarks } => remarks,
            weapon => panic!("{weapon:?}"),
        }
    };
    assert!(remarks(0));
    assert!(!remarks(4999));
    assert!(remarks(5000));
    let actor = runtime.world_state.actor(VAMPIRE).unwrap();
    assert!(actor.action_attack.is_none());
    assert_eq!(actor.target_guid, Some(HUMAN));
    // It still thinks of the fight, and goes on with it once it has arrows.
    assert_eq!(runtime.fighting_companions(), [(VAMPIRE, HUMAN)]);
    give(&mut runtime, ARROWS, 0x400, 6);
    let weapon = runtime.ready_companion_weapon(VAMPIRE, now + Duration::from_secs(6));
    assert!(matches!(weapon, CompanionWeapon::Ready { .. }));
    let actor = runtime.world_state.actor(VAMPIRE).unwrap();
    assert_eq!(actor.action_attack.unwrap().target_guid, HUMAN);
}

#[test]
fn only_someone_between_a_companion_and_its_foe_blocks_its_shot() {
    let (mut runtime, _) = companion(&[], 1);
    for actor in [LEADER, HUMAN] {
        let (radius, height) = (20f32.to_bits(), 90f32.to_bits());
        let world = &mut runtime.world_state;
        world.seed_thing_collision_profile(actor, THING_COLLIDE_CYL, radius, height);
    }
    let blocked = |runtime: &GameRuntime| runtime.shot_is_blocked(VAMPIRE, HUMAN, [0.0; 3]);
    runtime.seed_thing_position(HUMAN, [300.0, 0.0, 0.0]);
    for (leader_at, expected) in [
        ([150.0, 0.0], true),
        ([150.0, 150.0], false),
        ([450.0, 0.0], false),
    ] {
        runtime.seed_thing_position(LEADER, [leader_at[0], leader_at[1], 0.0]);
        assert_eq!(blocked(&runtime), expected, "{leader_at:?}");
    }
}

#[test]
fn a_companion_steps_to_one_side_and_on_for_a_clear_shot() {
    let (mut runtime, now) = companion(&[], 1);
    runtime.seed_thing_position(HUMAN, [300.0, 0.0, 0.0]);
    runtime.seed_thing_position(LEADER, [150.0, 0.0, 0.0]);
    let mut sides = BTreeSet::new();
    for _ in 0..64 {
        let wait = runtime.step_aside_for_shot(VAMPIRE, HUMAN, now, None);
        assert_eq!(wait, Duration::from_millis(500));
        let (against, [x, y, _]) = runtime.shot_side_steps[&VAMPIRE];
        assert_eq!(against, HUMAN);
        let angle = y.abs().atan2(x).to_degrees();
        assert!((39.9..=90.1).contains(&angle), "{angle}");
        assert!((49.9..=80.1).contains(&x.hypot(y)), "{x} {y}");
        sides.insert(y > 0.0);
    }
    assert_eq!(sides.len(), 2);
    runtime.end_side_step(VAMPIRE);
    // It stays where it is when it touches its foe.
    runtime.seed_thing_position(HUMAN, [0.0; 3]);
    runtime.step_aside_for_shot(VAMPIRE, HUMAN, now, None);
    assert!(runtime.shot_side_steps.is_empty());
}
