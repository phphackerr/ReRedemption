//! Asset name normalisation helpers.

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

pub fn is_null_scene_name(scene_name: &str) -> bool {
    let scene_name = scene_name.trim();
    scene_name.is_empty() || scene_name.eq_ignore_ascii_case("null")
}
