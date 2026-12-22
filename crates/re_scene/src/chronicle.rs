use re_assets::DataError;
use re_assets::{AssetClass, AssetProvider};

pub const CHRONICLE_EXIT_FLAG_CLOSED: u32 = 0x1;
pub const CHRONICLE_EXIT_FLAG_ONEWAY: u32 = 0x100;
pub const CHRONICLE_LOCATION_FLAG_MAP_VISIBLE: u32 = 0x0000_0008;
pub const CHRONICLE_LOCATION_FLAG_HAVEN: u32 = 0x0000_0010;
pub const CHRONICLE_LOCATION_FLAG_ABYSS: u32 = 0x0040_0000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChronicleMapIndicatorStyle {
    Normal,
    Current,
    Haven,
    Abyss,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChronicleInfo {
    pub name: String,
    pub resolved_path: String,
    pub locations: Vec<ChronicleLocation>,
    pub exits: Vec<ChronicleExit>,
    pub script_class: Option<String>,
    /// The place Walk the Abyss leads to, and which of its entrances.
    pub portal: Option<(String, i32)>,
    /// The place the fallen come back at, and which of its entrances.
    pub revive: Option<(String, i32)>,
    pub metafile_name: Option<String>,
    pub player_template: Option<String>,
    /// The chronicle's own tables of texts, whose words come before any other table's.
    pub string_tables: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct ChronicleMetafileInfo {
    player_template: Option<String>,
    string_tables: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChronicleLocation {
    pub chronicle_name: String,
    pub name: String,
    pub level_name: String,
    pub initial_scene_name: String,
    pub map_nui_name: String,
    pub map_location_name: String,
    pub flags: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChronicleExit {
    pub chronicle_name: String,
    pub from_location: String,
    pub exit_num: i32,
    pub to_location: String,
    pub entrance_num: i32,
    pub flags: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChronicleSceneResolution {
    pub requested_name: String,
    pub chronicle_name: String,
    pub location_name: String,
    pub level_name: String,
    pub scene_name: String,
    pub reason: ChronicleSceneResolutionReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChronicleSceneResolutionReason {
    LocationName,
    LevelName,
    InitialSceneName,
}

pub fn chronicle_map_indicator_style(
    location_flags: u32,
    location_map_name: &str,
    current_map_name: &str,
) -> Option<ChronicleMapIndicatorStyle> {
    if location_flags & CHRONICLE_LOCATION_FLAG_MAP_VISIBLE == 0 {
        return None;
    }
    if location_map_name.eq_ignore_ascii_case(current_map_name) {
        return Some(ChronicleMapIndicatorStyle::Current);
    }
    if location_flags & CHRONICLE_LOCATION_FLAG_HAVEN != 0 {
        return Some(ChronicleMapIndicatorStyle::Haven);
    }
    if location_flags & CHRONICLE_LOCATION_FLAG_ABYSS != 0 {
        return Some(ChronicleMapIndicatorStyle::Abyss);
    }
    Some(ChronicleMapIndicatorStyle::Normal)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ChronicleSceneCandidateScore {
    source_rank: u32,
    reason_rank: u32,
    chronicle_index: usize,
    location_index: usize,
}

pub fn load_chronicle(
    provider: &AssetProvider,
    chronicle_name: &str,
) -> Result<ChronicleInfo, DataError> {
    let path = with_extension(chronicle_name, ".nsc");
    let blob = provider.open(path, AssetClass::Chronicle)?;
    let mut chronicle = parse_chronicle_info(
        chronicle_stem(&blob.resolved_path),
        blob.resolved_path,
        &blob.bytes,
    );
    hydrate_chronicle_metafile(provider, &mut chronicle)?;
    Ok(chronicle)
}

pub fn load_chronicles(provider: &AssetProvider) -> Result<Vec<ChronicleInfo>, DataError> {
    let mut entries = provider
        .enumerate("Chronicles")
        .into_iter()
        .filter(|entry| {
            !entry.directory && entry.relative_path.to_ascii_lowercase().ends_with(".nsc")
        })
        .collect::<Vec<_>>();
    entries.sort_by_key(|entry| entry.relative_path.to_ascii_lowercase());

    let mut chronicles = Vec::with_capacity(entries.len());
    for entry in entries {
        let blob = provider.open(entry.relative_path, AssetClass::Chronicle)?;
        let mut chronicle = parse_chronicle_info(
            chronicle_stem(&blob.resolved_path),
            blob.resolved_path,
            &blob.bytes,
        );
        hydrate_chronicle_metafile(provider, &mut chronicle)?;
        chronicles.push(chronicle);
    }
    Ok(chronicles)
}

pub fn resolve_chronicle_scene(
    provider: &AssetProvider,
    requested_name: &str,
) -> Result<Option<ChronicleSceneResolution>, DataError> {
    let requested_key = asset_stem_key(requested_name);
    if requested_key.is_empty() {
        return Ok(None);
    }

    let chronicles = load_chronicles(provider)?;
    let mut best: Option<(ChronicleSceneCandidateScore, ChronicleSceneResolution)> = None;
    for (chronicle_index, chronicle) in chronicles.iter().enumerate() {
        for (location_index, location) in chronicle.locations.iter().enumerate() {
            if is_null_scene_name(&location.initial_scene_name) {
                continue;
            }
            let Some(reason) = location_resolution_reason(location, &requested_key) else {
                continue;
            };
            let score = ChronicleSceneCandidateScore {
                source_rank: chronicle_source_rank(&chronicle.name),
                reason_rank: resolution_reason_rank(reason),
                chronicle_index,
                location_index,
            };
            let resolution = ChronicleSceneResolution {
                requested_name: requested_name.to_owned(),
                chronicle_name: chronicle.name.clone(),
                location_name: location.name.clone(),
                level_name: location.level_name.clone(),
                scene_name: scene_with_extension(&location.initial_scene_name),
                reason,
            };
            if best
                .as_ref()
                .is_none_or(|(best_score, _)| score_tuple(score) < score_tuple(*best_score))
            {
                best = Some((score, resolution));
            }
        }
    }
    Ok(best.map(|(_, resolution)| resolution))
}

pub fn resolve_chronicle_exit_target(
    chronicle: &ChronicleInfo,
    current_location: &str,
    exit_num: i32,
) -> Option<(String, i32)> {
    let current_key = asset_stem_key(current_location);
    chronicle
        .exits
        .iter()
        .find(|exit| {
            asset_stem_key(&exit.from_location) == current_key
                && exit.exit_num == exit_num
                && exit.flags & CHRONICLE_EXIT_FLAG_CLOSED == 0
        })
        .map(|exit| (exit.to_location.clone(), exit.entrance_num))
        .or_else(|| {
            chronicle
                .exits
                .iter()
                .find(|exit| {
                    exit.flags & CHRONICLE_EXIT_FLAG_ONEWAY == 0
                        && exit.flags & CHRONICLE_EXIT_FLAG_CLOSED == 0
                        && asset_stem_key(&exit.to_location) == current_key
                        && exit.entrance_num == exit_num
                })
                .map(|exit| (exit.from_location.clone(), exit.exit_num))
        })
}

impl ChronicleInfo {
    /// A place and its entrance as the game numbers them.
    pub fn numbered(&self, place: Option<&(String, i32)>) -> Option<(i32, i32)> {
        let (name, entrance) = place?;
        let mut names = self.locations.iter().map(|location| &location.name);
        let index = names.position(|other| other.eq_ignore_ascii_case(name))?;
        Some((i32::try_from(index).ok()?, *entrance))
    }
}

/// The place a line names after its first word, and the entrance after that.
fn place(tokens: &[String]) -> (String, i32) {
    let entrance = tokens.get(2).and_then(|token| token.parse().ok());
    (tokens[1].clone(), entrance.unwrap_or(0))
}

fn parse_chronicle_info(name: String, resolved_path: String, bytes: &[u8]) -> ChronicleInfo {
    let text = String::from_utf8_lossy(bytes);
    let mut chronicle = ChronicleInfo {
        name,
        resolved_path,
        ..ChronicleInfo::default()
    };

    for line in text.lines() {
        let stripped = strip_comment(line).trim();
        if stripped.is_empty() {
            continue;
        }
        let tokens = split_tokens(stripped);
        if tokens.is_empty() {
            continue;
        }
        match tokens[0].to_ascii_lowercase().as_str() {
            "location" if tokens.len() == 7 => {
                if let Some(flags) = parse_u32_base0(&tokens[6]) {
                    chronicle.locations.push(ChronicleLocation {
                        chronicle_name: chronicle.name.clone(),
                        name: tokens[1].clone(),
                        level_name: tokens[2].clone(),
                        initial_scene_name: tokens[3].clone(),
                        map_nui_name: tokens[4].clone(),
                        map_location_name: tokens[5].clone(),
                        flags,
                    });
                }
            }
            "exit" if tokens.len() == 5 || tokens.len() == 6 => {
                let exit_num = tokens[2].parse::<i32>().ok();
                let entrance_num = tokens[4].parse::<i32>().ok();
                let flags = tokens
                    .get(5)
                    .and_then(|token| parse_u32_base0(token))
                    .unwrap_or(0);
                if let (Some(exit_num), Some(entrance_num)) = (exit_num, entrance_num) {
                    chronicle.exits.push(ChronicleExit {
                        chronicle_name: chronicle.name.clone(),
                        from_location: tokens[1].clone(),
                        exit_num,
                        to_location: tokens[3].clone(),
                        entrance_num,
                        flags,
                    });
                }
            }
            "script" if tokens.len() == 2 => {
                chronicle.script_class = Some(tokens[1].clone());
            }
            // The entrance may be left out.
            "portal" if tokens.len() >= 2 => chronicle.portal = Some(place(&tokens)),
            "reviveloc" if tokens.len() >= 2 => chronicle.revive = Some(place(&tokens)),
            "metafile" if tokens.len() == 2 => {
                chronicle.metafile_name = Some(tokens[1].clone());
            }
            _ => {}
        }
    }

    chronicle
}

fn hydrate_chronicle_metafile(
    provider: &AssetProvider,
    chronicle: &mut ChronicleInfo,
) -> Result<(), DataError> {
    let Some(metafile_name) = chronicle.metafile_name.as_deref() else {
        return Ok(());
    };
    let path = with_extension(metafile_name, ".nmf");
    let blob = provider.open(path, AssetClass::Chronicle)?;
    let metafile = parse_chronicle_metafile(&blob.bytes);
    chronicle.player_template = metafile.player_template;
    chronicle.string_tables = metafile.string_tables;
    Ok(())
}

fn parse_chronicle_metafile(bytes: &[u8]) -> ChronicleMetafileInfo {
    let text = String::from_utf8_lossy(bytes);
    let mut info = ChronicleMetafileInfo::default();
    for line in text.lines() {
        let stripped = strip_comment(line).trim();
        if stripped.is_empty() {
            continue;
        }
        let tokens = split_tokens(stripped);
        if tokens.len() >= 2 && tokens[0].eq_ignore_ascii_case("player") {
            info.player_template = Some(tokens[1].clone());
        }
        if tokens.len() >= 2 && tokens[0].eq_ignore_ascii_case("nls") {
            info.string_tables.push(tokens[1].clone());
        }
    }
    info
}

fn strip_comment(line: &str) -> &str {
    let hash = line.find('#');
    let slash = line.find("//");
    let cut = match (hash, slash) {
        (Some(left), Some(right)) => Some(left.min(right)),
        (Some(index), None) | (None, Some(index)) => Some(index),
        (None, None) => None,
    };
    cut.map_or(line, |index| &line[..index])
}

fn split_tokens(line: &str) -> Vec<String> {
    line.replace(',', " ")
        .split_whitespace()
        .map(str::to_owned)
        .collect()
}

fn parse_u32_base0(token: &str) -> Option<u32> {
    let token = token.trim();
    if let Some(hex) = token
        .strip_prefix("0x")
        .or_else(|| token.strip_prefix("0X"))
    {
        u32::from_str_radix(hex, 16).ok()
    } else {
        token.parse::<u32>().ok()
    }
}

fn location_resolution_reason(
    location: &ChronicleLocation,
    requested_key: &str,
) -> Option<ChronicleSceneResolutionReason> {
    if asset_stem_key(&location.name) == requested_key {
        return Some(ChronicleSceneResolutionReason::LocationName);
    }
    if asset_stem_key(&location.level_name) == requested_key {
        return Some(ChronicleSceneResolutionReason::LevelName);
    }
    if asset_stem_key(&location.initial_scene_name) == requested_key {
        return Some(ChronicleSceneResolutionReason::InitialSceneName);
    }
    None
}

fn chronicle_source_rank(name: &str) -> u32 {
    let lower = name.to_ascii_lowercase();
    if lower.starts_with("mp_") { 1 } else { 0 }
}

fn resolution_reason_rank(reason: ChronicleSceneResolutionReason) -> u32 {
    match reason {
        ChronicleSceneResolutionReason::LocationName => 0,
        ChronicleSceneResolutionReason::LevelName => 1,
        ChronicleSceneResolutionReason::InitialSceneName => 2,
    }
}

fn score_tuple(score: ChronicleSceneCandidateScore) -> (u32, u32, usize, usize) {
    (
        score.source_rank,
        score.reason_rank,
        score.chronicle_index,
        score.location_index,
    )
}

fn scene_with_extension(scene_name: &str) -> String {
    with_extension(scene_name, ".nsd")
}

fn with_extension(path: &str, extension: &str) -> String {
    if has_extension(path) {
        path.to_owned()
    } else {
        format!("{path}{extension}")
    }
}

fn has_extension(path: &str) -> bool {
    let slash = path.rfind(['\\', '/']);
    let dot = path.rfind('.');
    dot.is_some_and(|dot| slash.is_none_or(|slash| dot > slash))
}

fn chronicle_stem(path: &str) -> String {
    let file = path.rsplit(['\\', '/']).next().unwrap_or(path);
    without_extension(file).to_owned()
}

fn asset_stem_key(path: &str) -> String {
    let path = path.trim();
    let file = path.rsplit(['\\', '/']).next().unwrap_or(path);
    without_extension(file).to_ascii_lowercase()
}

fn without_extension(path: &str) -> &str {
    let slash = path.rfind(['\\', '/']);
    let dot = path.rfind('.');
    match dot {
        Some(dot) if slash.is_none_or(|slash| dot > slash) => &path[..dot],
        _ => path,
    }
}

fn is_null_scene_name(scene_name: &str) -> bool {
    let trimmed = scene_name.trim();
    trimmed.is_empty() || trimmed.eq_ignore_ascii_case("null")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metafile_parser_reads_player_template() {
        let info = parse_chronicle_metafile(
            br#"
                // Chronicle metadata
                player player
                # ignored
            "#,
        );
        assert_eq!(info.player_template.as_deref(), Some("player"));
    }

    #[test]
    fn parser_reads_location_and_metafile_lines() {
        let info = parse_chronicle_info(
            "Prague".to_owned(),
            "Chronicles\\Prague.nsc".to_owned(),
            br#"
                # comment
                location PragueCastle P1_CAST.nil CAST_15_1.nsd mapPragueOT.nui mapPragueCastle 0x0020
                exit PragueCastle,1 PrinceBrandl,0 0x1
                script PragueChronicle
                metafile prague.nmf
            "#,
        );

        assert_eq!(info.locations.len(), 1);
        assert_eq!(info.locations[0].name, "PragueCastle");
        assert_eq!(info.locations[0].level_name, "P1_CAST.nil");
        assert_eq!(info.locations[0].initial_scene_name, "CAST_15_1.nsd");
        assert_eq!(info.locations[0].flags, 0x20);
        assert_eq!(info.exits.len(), 1);
        assert_eq!(info.exits[0].from_location, "PragueCastle");
        assert_eq!(info.exits[0].exit_num, 1);
        assert_eq!(info.exits[0].to_location, "PrinceBrandl");
        assert_eq!(info.exits[0].entrance_num, 0);
        assert_eq!(info.exits[0].flags, 0x1);
        assert_eq!(info.script_class.as_deref(), Some("PragueChronicle"));
        assert_eq!(info.metafile_name.as_deref(), Some("prague.nmf"));
    }

    #[test]
    fn metafile_names_the_player_and_the_chronicles_texts() {
        let info = parse_chronicle_metafile(b"PLAYER\tChristof\nNLS   prague.nls\nNVO game.nvo\n");
        assert_eq!(info.player_template.as_deref(), Some("Christof"));
        assert_eq!(info.string_tables, ["prague.nls"]);
    }

    #[test]
    fn location_matching_accepts_level_scene_and_location_names() {
        let location = ChronicleLocation {
            name: "PragueCastle".to_owned(),
            level_name: "P1_CAST.nil".to_owned(),
            initial_scene_name: "CAST_15_1.nsd".to_owned(),
            ..ChronicleLocation::default()
        };

        assert_eq!(
            location_resolution_reason(&location, "praguecastle"),
            Some(ChronicleSceneResolutionReason::LocationName)
        );
        assert_eq!(
            location_resolution_reason(&location, "p1_cast"),
            Some(ChronicleSceneResolutionReason::LevelName)
        );
        assert_eq!(
            location_resolution_reason(&location, "cast_15_1"),
            Some(ChronicleSceneResolutionReason::InitialSceneName)
        );
    }

    #[test]
    fn map_indicator_style_matches_vui_map_priority() {
        assert_eq!(
            chronicle_map_indicator_style(0, "mapOldTownCenter", "mapPragueCastle"),
            None
        );
        assert_eq!(
            chronicle_map_indicator_style(
                CHRONICLE_LOCATION_FLAG_MAP_VISIBLE,
                "mapOldTownCenter",
                "mapPragueCastle",
            ),
            Some(ChronicleMapIndicatorStyle::Normal)
        );
        assert_eq!(
            chronicle_map_indicator_style(
                CHRONICLE_LOCATION_FLAG_MAP_VISIBLE | CHRONICLE_LOCATION_FLAG_HAVEN,
                "mapOldTownCenter",
                "MAPOLDTOWNCENTER",
            ),
            Some(ChronicleMapIndicatorStyle::Current)
        );
        assert_eq!(
            chronicle_map_indicator_style(
                CHRONICLE_LOCATION_FLAG_MAP_VISIBLE
                    | CHRONICLE_LOCATION_FLAG_HAVEN
                    | CHRONICLE_LOCATION_FLAG_ABYSS,
                "mapUniversityHaven",
                "mapOldTownCenter",
            ),
            Some(ChronicleMapIndicatorStyle::Haven)
        );
        assert_eq!(
            chronicle_map_indicator_style(
                CHRONICLE_LOCATION_FLAG_MAP_VISIBLE | CHRONICLE_LOCATION_FLAG_ABYSS,
                "mapJosefsTunnels",
                "mapOldTownCenter",
            ),
            Some(ChronicleMapIndicatorStyle::Abyss)
        );
    }

    #[test]
    fn exit_resolution_uses_reverse_pair_when_not_oneway() {
        let info = parse_chronicle_info(
            "Prague".to_owned(),
            "Chronicles\\Prague.nsc".to_owned(),
            br#"
                location OldTown P1_OLDT.nil OLDT_7_1.nsd mapPragueOT.nui mapOldTownCenter 0x0060
                location Inn4Stags P1_INN4.nil INN4_7_1.nsd mapPragueOT.nui mapFourStagsInn 0x0020
                exit OldTown,10 Inn4Stags,0
            "#,
        );

        assert_eq!(
            resolve_chronicle_exit_target(&info, "OldTown", 10),
            Some(("Inn4Stags".to_owned(), 0))
        );
        assert_eq!(
            resolve_chronicle_exit_target(&info, "Inn4Stags", 0),
            Some(("OldTown".to_owned(), 10))
        );
    }

    #[test]
    fn exit_resolution_does_not_reverse_oneway_exit() {
        let info = parse_chronicle_info(
            "Prague".to_owned(),
            "Chronicles\\Prague.nsc".to_owned(),
            br#"
                location JosefTunnels3 p1_jos3.nil JOS3_15_1.nsd mapPragueNQ.nui mapJosefsTunnels 0x0
                location JosefTunnels2 p1_jos2.nil JOS2_15_1.nsd mapPragueNQ.nui mapJosefsTunnels 0x0
                exit JosefTunnels3,0 JosefTunnels2,1 0x100
            "#,
        );

        assert_eq!(
            resolve_chronicle_exit_target(&info, "JosefTunnels3", 0),
            Some(("JosefTunnels2".to_owned(), 1))
        );
        assert_eq!(
            resolve_chronicle_exit_target(&info, "JosefTunnels2", 1),
            None
        );
    }

    #[test]
    fn exit_resolution_ignores_closed_exits_without_runtime_override() {
        let info = parse_chronicle_info(
            "Prague".to_owned(),
            "Chronicles\\Prague.nsc".to_owned(),
            br#"
                location OldTownDay P1_OTDY.nil OTDY_4_1.nsd mapPragueOT.nui mapOldTownCenter 0x0060
                location OldTown P1_OLDT.nil OLDT_7_1.nsd mapPragueOT.nui mapOldTownCenter 0x0060
                location NQuarter p1_nqtr.nil NQTR_11_1.nsd mapPragueNQ.nui mapNorthQuarterMain 0x0020
                exit OldTownDay,11 NQuarter,0 0x1
                exit OldTown,11 NQuarter,0
            "#,
        );

        assert_eq!(resolve_chronicle_exit_target(&info, "OldTownDay", 11), None);
        assert_eq!(
            resolve_chronicle_exit_target(&info, "NQuarter", 0),
            Some(("OldTown".to_owned(), 11))
        );
    }
}
