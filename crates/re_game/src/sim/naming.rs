//! Asset and effect-name normalisation helpers.

pub fn asset_stem_key(path: &str) -> String {
    let file = path
        .trim()
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(path.trim());
    let slash = file.rfind(['\\', '/']);
    let dot = file.rfind('.');
    match dot {
        Some(dot) if slash.is_none_or(|slash| dot > slash) => file[..dot].to_ascii_lowercase(),
        _ => file.to_ascii_lowercase(),
    }
}

pub(crate) fn normalized_effect_script_suffixes(effect_name: &str) -> Vec<String> {
    let lower = effect_name.trim().trim_matches('"').to_ascii_lowercase();
    let base = lower.strip_prefix("ef_").unwrap_or(&lower);
    let mut candidates = Vec::new();
    push_effect_candidate(&mut candidates, base);
    for prefix in ["disc_", "item_", "weapon_", "dmg_"] {
        if let Some(stripped) = base.strip_prefix(prefix) {
            push_effect_candidate(&mut candidates, stripped);
        }
    }
    candidates
}

pub(crate) fn push_effect_candidate(candidates: &mut Vec<String>, value: &str) {
    let key = normalized_effect_key(value);
    if !key.is_empty() && !candidates.iter().any(|candidate| candidate == &key) {
        candidates.push(key);
    }
    let trimmed = trim_ascii_digits(value);
    if trimmed != value {
        let key = normalized_effect_key(trimmed);
        if !key.is_empty() && !candidates.iter().any(|candidate| candidate == &key) {
            candidates.push(key);
        }
    }
}

pub(crate) fn normalized_effect_class_suffix(class_name: &str) -> String {
    let leaf = class_name
        .rsplit(['/', '.'])
        .next()
        .unwrap_or(class_name)
        .strip_prefix("Effect")
        .unwrap_or(class_name);
    let leaf = leaf
        .strip_prefix("Disc")
        .or_else(|| leaf.strip_prefix("Item"))
        .or_else(|| leaf.strip_prefix("Weapon"))
        .unwrap_or(leaf);
    normalized_effect_key(leaf)
}

pub(crate) fn normalized_effect_key(value: &str) -> String {
    value
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

pub(crate) fn trim_ascii_digits(value: &str) -> &str {
    value.trim_end_matches(|ch: char| ch.is_ascii_digit())
}

pub fn is_null_scene_name(scene_name: &str) -> bool {
    let scene_name = scene_name.trim();
    scene_name.is_empty() || scene_name.eq_ignore_ascii_case("null")
}
