pub fn normalize_asset_path(path: impl AsRef<str>) -> String {
    let mut normalized = String::with_capacity(path.as_ref().len());
    let mut previous_separator = false;

    for ch in path.as_ref().chars() {
        let mut out = if ch == '/' { '\\' } else { ch };
        if out == '\\' {
            if normalized.is_empty() || previous_separator {
                previous_separator = true;
                continue;
            }
            previous_separator = true;
            normalized.push('\\');
            continue;
        }

        previous_separator = false;
        if out.is_ascii_uppercase() {
            out = out.to_ascii_lowercase();
        }
        normalized.push(out);
    }

    while normalized.ends_with('\\') {
        normalized.pop();
    }
    normalized
}

pub fn join_asset_path(directory: impl AsRef<str>, file: impl AsRef<str>) -> String {
    let directory = directory.as_ref();
    let file = file.as_ref();
    if directory.is_empty() {
        return file.to_owned();
    }
    if file.is_empty() {
        return directory.to_owned();
    }
    format!("{directory}\\{file}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_like_asset_paths() {
        assert_eq!(
            normalize_asset_path(r"Materials/Prague\\Wall.NAM\"),
            r"materials\prague\wall.nam"
        );
    }
}

pub fn with_extension(path: &str, extension: &str) -> String {
    if has_extension(path) {
        path.to_owned()
    } else {
        format!("{path}{extension}")
    }
}

pub fn without_extension(path: &str) -> String {
    let slash = path.rfind(['\\', '/']);
    let dot = path.rfind('.');
    if dot.is_none() || slash.is_some_and(|slash| dot.unwrap() < slash) {
        return path.to_owned();
    }
    path[..dot.unwrap()].to_owned()
}

/// The name of the file at `path` without its folder and extension.
pub fn asset_stem(path: &str) -> &str {
    let file = path.trim().rsplit(['/', '\\']).next().unwrap_or_default();
    file.rfind('.').map_or(file, |dot| &file[..dot])
}

pub fn has_extension(path: &str) -> bool {
    let slash = path.rfind(['\\', '/']);
    let dot = path.rfind('.');
    dot.is_some_and(|dot| slash.is_none_or(|slash| dot > slash))
}
