//! Decoding host-call arguments and encoding results.

use super::*;

pub(crate) fn receiver_guid(args: &[CodexHostValue]) -> Option<i32> {
    match *args.first()? {
        CodexHostValue::Object(value) | CodexHostValue::Array(value) => i32::try_from(value).ok(),
        CodexHostValue::Int(value) if value >= 0 => Some(value),
        _ => None,
    }
}

pub(crate) fn int_arg(args: &[CodexHostValue], index: usize) -> Option<i32> {
    match *args.get(index)? {
        CodexHostValue::Int(value) => Some(value),
        CodexHostValue::Boolean(value) => Some(i32::from(value)),
        CodexHostValue::Object(value) | CodexHostValue::Array(value) => i32::try_from(value).ok(),
        _ => None,
    }
}

pub(crate) fn bool_arg(args: &[CodexHostValue], index: usize) -> Option<bool> {
    match *args.get(index)? {
        CodexHostValue::Boolean(value) => Some(value),
        CodexHostValue::Int(value) => Some(value != 0),
        _ => None,
    }
}

pub(crate) fn float_bits_arg(args: &[CodexHostValue], index: usize) -> Option<u32> {
    match *args.get(index)? {
        CodexHostValue::FloatBits(value) => Some(value),
        CodexHostValue::Int(value) => Some((value as f32).to_bits()),
        _ => None,
    }
}

pub(crate) fn optional_handle_arg(args: &[CodexHostValue], index: usize) -> Option<u32> {
    match *args.get(index)? {
        CodexHostValue::Object(value) | CodexHostValue::Array(value) => Some(value),
        CodexHostValue::FloatArray3Handle(value, _) => Some(value),
        CodexHostValue::Null => None,
        _ => None,
    }
}

pub(crate) fn nullable_handle_arg(args: &[CodexHostValue], index: usize) -> Option<Option<u32>> {
    match *args.get(index)? {
        CodexHostValue::Object(value) | CodexHostValue::Array(value) => Some(Some(value)),
        CodexHostValue::FloatArray3Handle(value, _) => Some(Some(value)),
        CodexHostValue::Null => Some(None),
        _ => None,
    }
}

pub(crate) fn float_array3_arg(args: &[CodexHostValue], index: usize) -> Option<Option<[u32; 3]>> {
    match *args.get(index)? {
        CodexHostValue::FloatArray3(value) | CodexHostValue::FloatArray3Handle(_, value) => {
            Some(Some(value))
        }
        CodexHostValue::Object(_) | CodexHostValue::Array(_) | CodexHostValue::Null => Some(None),
        _ => None,
    }
}

pub(crate) fn optional_object_value(handle: Option<u32>) -> CodexHostValue {
    handle.map_or(CodexHostValue::Null, CodexHostValue::Object)
}

pub(crate) fn sound_name_and_volume_args(args: &[CodexHostValue]) -> Option<(Option<u32>, i32)> {
    if args.len() != 2 {
        return None;
    }
    Some((nullable_handle_arg(args, 0)?, int_arg(args, 1)?))
}

pub(crate) fn flags_value(flags_by_guid: &BTreeMap<i32, i32>, guid: i32) -> i32 {
    flags_by_guid.get(&guid).copied().unwrap_or(0)
}

pub(crate) fn set_flags_value(
    flags_by_guid: &mut BTreeMap<i32, i32>,
    guid: i32,
    flags: i32,
) -> (i32, i32) {
    let old_flags = flags_value(flags_by_guid, guid);
    let new_flags = old_flags | flags;
    store_flags_value(flags_by_guid, guid, new_flags);
    (old_flags, new_flags)
}

pub(crate) fn clear_flags_value(
    flags_by_guid: &mut BTreeMap<i32, i32>,
    guid: i32,
    flags: i32,
) -> (i32, i32) {
    let old_flags = flags_value(flags_by_guid, guid);
    let new_flags = old_flags & !flags;
    store_flags_value(flags_by_guid, guid, new_flags);
    (old_flags, new_flags)
}

pub(crate) fn store_flags_value(flags_by_guid: &mut BTreeMap<i32, i32>, guid: i32, flags: i32) {
    if guid == 0 || flags == 0 {
        flags_by_guid.remove(&guid);
    } else {
        flags_by_guid.insert(guid, flags);
    }
}

pub(crate) fn health_crossed_death_threshold_bits(
    old_health_bits: u32,
    new_health_bits: u32,
) -> bool {
    let old_health = f32::from_bits(old_health_bits);
    let new_health = f32::from_bits(new_health_bits);
    // An actor dies once its health drops below one, the least it can take damage at.
    old_health >= crate::sim::ACTOR_LEAST_LIVING_HEALTH
        && !(new_health >= crate::sim::ACTOR_LEAST_LIVING_HEALTH)
}

pub(crate) fn actor_max_health_from_bits(max_health_bits: u32) -> f32 {
    let max_health = f32::from_bits(max_health_bits);
    if max_health.is_finite() && max_health > 0.0 {
        max_health
    } else {
        DEFAULT_ACTOR_MAX_HEALTH
    }
}

pub(crate) fn item_icon_grid_dimensions(size_code: u32) -> Option<(u32, u32)> {
    match size_code {
        0 => Some((1, 1)),
        1 => Some((1, 2)),
        2 => Some((1, 3)),
        3 => Some((1, 4)),
        4 => Some((2, 2)),
        5 => Some((2, 3)),
        6 => Some((2, 4)),
        7 => Some((2, 1)),
        _ => None,
    }
}

pub(crate) fn inventory_grid_dimensions(grid_mask: u32) -> Option<(u32, u32)> {
    match grid_mask {
        0x200 => Some((5, 1)),
        0x400 => Some((10, 4)),
        0x4000 => Some((10, 9)),
        _ => None,
    }
}

pub(crate) fn item_icon_allowed_grid_mask(category: u32, grid_width: u32, grid_height: u32) -> u32 {
    let mut mask = match category {
        0 | 9 | 11 | 12 | 13 => 0x4400,
        1 => 0x4408,
        2 => 0x4401,
        3 | 10 => 0x4410,
        4 => 0x4580,
        5 => 0x4402,
        6 => 0x4460,
        7 => 0x4c00,
        8 => 0x4404,
        _ => 0,
    };
    if grid_width == 1 && grid_height == 1 {
        mask |= 0x200;
    }
    mask
}

pub(crate) fn merge_runtime_thing_kind(
    old_kind: Option<RuntimeThingKind>,
    new_kind: RuntimeThingKind,
) -> RuntimeThingKind {
    match (old_kind, new_kind) {
        (Some(RuntimeThingKind::Player), _) | (_, RuntimeThingKind::Player) => {
            RuntimeThingKind::Player
        }
        (Some(RuntimeThingKind::Weapon), _) | (_, RuntimeThingKind::Weapon) => {
            RuntimeThingKind::Weapon
        }
        (Some(RuntimeThingKind::Armor), _) | (_, RuntimeThingKind::Armor) => {
            RuntimeThingKind::Armor
        }
        (Some(RuntimeThingKind::Actor), _) | (_, RuntimeThingKind::Actor) => {
            RuntimeThingKind::Actor
        }
        (Some(RuntimeThingKind::Item), _) | (_, RuntimeThingKind::Item) => RuntimeThingKind::Item,
        (Some(RuntimeThingKind::Region), _) | (_, RuntimeThingKind::Region) => {
            RuntimeThingKind::Region
        }
        (Some(RuntimeThingKind::Prop), _) | (_, RuntimeThingKind::Prop) => RuntimeThingKind::Prop,
        (Some(RuntimeThingKind::Projectile), _) | (_, RuntimeThingKind::Projectile) => {
            RuntimeThingKind::Projectile
        }
        (Some(RuntimeThingKind::Thing), RuntimeThingKind::Thing)
        | (None, RuntimeThingKind::Thing) => RuntimeThingKind::Thing,
    }
}

pub(crate) fn normalize_cast_id(value: &str) -> String {
    value
        .trim_matches(char::from(0))
        .trim()
        .to_ascii_lowercase()
}

pub(crate) fn conversation_file_key(value: &str) -> String {
    value
        .trim_matches(char::from(0))
        .trim()
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
}

pub(crate) fn sequence_location_key(value: &str) -> String {
    let file = value
        .trim_matches(char::from(0))
        .trim()
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(value.trim());
    match file.rfind('.') {
        Some(dot) => file[..dot].to_ascii_lowercase(),
        None => file.to_ascii_lowercase(),
    }
}

pub(crate) fn quest_item_mutation_args(args: &[CodexHostValue]) -> Option<(i32, i32, i32)> {
    Some((receiver_guid(args)?, int_arg(args, 1)?, int_arg(args, 2)?))
}
