//! Levels of picture detail and the settings that stand behind each of them.

use crate::{RENDER, Settings};

/// The settings a level of picture detail stands for.
pub const DETAIL_KEYS: [&str; 10] = [
    "detailFlags",
    "modelLODIndex",
    "shadowDetailIndex",
    "maxThingLights",
    "maxThingShadows",
    "maxDecals",
    "maxMips",
    "maxMipSize",
    "particleLOD",
    "uiHeadLOD",
];

/// The level whose settings the player has chosen one by one.
pub const CUSTOM_DETAIL: usize = 4;

/// The level of detail among the player's settings, or else in the game's own.
pub fn detail_level(user: &Settings, base: &Settings) -> usize {
    let level = user.u32(RENDER, "curDetailLevel");
    let level = level.or_else(|| base.u32(RENDER, "curDetailLevel"));
    level.map_or(CUSTOM_DETAIL, |level| (level as usize).min(CUSTOM_DETAIL))
}

/// Chooses a level of detail for the player.
pub fn change_detail_level(user: &mut Settings, base: &Settings, level: usize) {
    let old = detail_level(user, base);
    let level = level.min(CUSTOM_DETAIL);
    if level == old {
        return;
    }
    // Switching away from Custom must leave the player's own profile intact.
    for key in DETAIL_KEYS {
        let (from, to) = if old == CUSTOM_DETAIL {
            (RENDER, "renderCustom")
        } else if level == CUSTOM_DETAIL {
            ("renderCustom", RENDER)
        } else {
            break;
        };
        let value = user.value(from, key).or_else(|| base.value(from, key));
        if let Some(value) = value.map(str::to_owned) {
            user.set(to, key, value);
        }
    }
    user.set(RENDER, "curDetailLevel", level);
    if level == CUSTOM_DETAIL {
        return;
    }
    // Built-in detail profiles.
    for (key, values) in [
        ("detailFlags", [0x39d, 0x210, 0, 0]),
        ("modelLODIndex", [1, 3, 6, 8]),
        ("shadowDetailIndex", [0, 2, 5, 7]),
        ("maxThingLights", [1, 2, 4, 4]),
        ("maxThingShadows", [0, 1, 1, 1]),
        ("maxDecals", [0, 250, 500, 500]),
        ("maxMips", [4; 4]),
        ("maxMipSize", [256; 4]),
    ] {
        user.set(RENDER, key, values[level]);
    }
    for key in ["particleLOD", "uiHeadLOD"] {
        user.set_float(RENDER, key, [0.2, 0.5, 1., 1.][level]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_players_own_detail_comes_back() {
        let base = Settings::parse("[render]\nmaxDecals=100\nmaxMips=5\n");
        let mut user = Settings::parse("[render]\nmaxDecals=350\n");
        change_detail_level(&mut user, &base, 0);
        assert_eq!(detail_level(&user, &base), 0);
        assert_eq!(user.u32(RENDER, "maxDecals"), Some(0));
        assert_eq!(user.float(RENDER, "particleLOD"), Some(0.2));
        change_detail_level(&mut user, &base, 3);
        change_detail_level(&mut user, &base, CUSTOM_DETAIL);
        assert_eq!(user.u32(RENDER, "maxDecals"), Some(350));
        assert_eq!(user.u32(RENDER, "maxMips"), Some(5));
    }
}
