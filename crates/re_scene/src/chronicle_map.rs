use crate::{ChronicleInfo, ChronicleMapIndicatorStyle, DataError, chronicle_map_indicator_style};
use re_assets::{AssetClass, AssetError, AssetProvider};
use std::collections::BTreeMap;

pub const CHRONICLE_MAP_RETURN_TO_GAME_KEY: &str = "UI_MAP_RETURNTOGAME";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChronicleMapIndicatorBitmaps {
    pub normal: &'static str,
    pub over: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChronicleMapHit {
    Marker(usize),
    CloseButton,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChronicleMapBackground {
    pub material: String,
    pub position: [i32; 2],
    pub size: [i32; 2],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChronicleMapMarker {
    pub name: String,
    pub position: [i32; 2],
    pub size: [i32; 2],
    pub style: ChronicleMapIndicatorStyle,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChronicleMapPlan {
    pub nui_name: String,
    pub backgrounds: Vec<ChronicleMapBackground>,
    pub markers: Vec<ChronicleMapMarker>,
    pub locations_text_rect: Option<[i32; 4]>,
    pub close_button_rect: Option<[i32; 4]>,
    pub close_button_bitmap: Option<String>,
    pub close_button_depressed_bitmap: Option<String>,
}

pub fn chronicle_map_indicator_bitmaps(
    style: ChronicleMapIndicatorStyle,
) -> ChronicleMapIndicatorBitmaps {
    match style {
        ChronicleMapIndicatorStyle::Normal => ChronicleMapIndicatorBitmaps {
            normal: "locationIndicator.tga",
            over: "locationIndicatorOver.tga",
        },
        ChronicleMapIndicatorStyle::Current => ChronicleMapIndicatorBitmaps {
            normal: "locationIndicatorURhere.tga",
            over: "locationIndicatorURhereOver.tga",
        },
        ChronicleMapIndicatorStyle::Haven => ChronicleMapIndicatorBitmaps {
            normal: "locationIndicatorHaven.tga",
            over: "locationIndicatorHavenOver.tga",
        },
        ChronicleMapIndicatorStyle::Abyss => ChronicleMapIndicatorBitmaps {
            normal: "locationIndicatorAbyss.tga",
            over: "locationIndicatorAbyssOver.tga",
        },
    }
}

pub fn chronicle_map_hit_test(
    plan: &ChronicleMapPlan,
    authored_point: [i32; 2],
) -> Option<ChronicleMapHit> {
    if plan
        .close_button_rect
        .is_some_and(|rect| point_in_rect(authored_point, rect))
    {
        return Some(ChronicleMapHit::CloseButton);
    }
    plan.markers
        .iter()
        .enumerate()
        .rev()
        .find(|(_, marker)| point_in_rect(authored_point, rect(marker.position, marker.size)))
        .map(|(index, _)| ChronicleMapHit::Marker(index))
}

pub fn chronicle_map_hover_key<'a>(
    plan: &'a ChronicleMapPlan,
    hit: ChronicleMapHit,
) -> Option<&'a str> {
    match hit {
        ChronicleMapHit::Marker(index) => {
            plan.markers.get(index).map(|marker| marker.name.as_str())
        }
        ChronicleMapHit::CloseButton => Some(CHRONICLE_MAP_RETURN_TO_GAME_KEY),
    }
}

/// The map of the current location. `location_flags` gives what play has made of a location's
/// flags, `None` while they are as the chronicle has them.
pub fn build_chronicle_map_plan(
    provider: &AssetProvider,
    chronicle: &ChronicleInfo,
    current_location_name: &str,
    location_flags: impl Fn(&str) -> Option<u32>,
) -> Result<Option<ChronicleMapPlan>, DataError> {
    let Some(current_location) = chronicle
        .locations
        .iter()
        .find(|location| location.name.eq_ignore_ascii_case(current_location_name))
    else {
        return Ok(None);
    };
    if current_location.map_nui_name.is_empty() || current_location.map_nui_name == "-" {
        return Ok(None);
    }

    let requested_path = format!("ui\\{}", current_location.map_nui_name);
    let blob = match provider.open(&requested_path, AssetClass::UiLookup) {
        Ok(blob) => blob,
        Err(AssetError::NotFound { .. }) => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    let layout = re_formats::parse_nui(&blob.bytes);

    let backgrounds = layout
        .quads
        .into_iter()
        .filter_map(|quad| {
            Some(ChronicleMapBackground {
                material: quad.material?,
                position: quad.position,
                size: quad.size,
            })
        })
        .collect();

    let locations_text_rect = layout
        .elements
        .iter()
        .find(|element| {
            element.kind == "textbox"
                && element
                    .name
                    .as_deref()
                    .is_some_and(|name| name.eq_ignore_ascii_case("mapLocations"))
        })
        .map(|element| rect(element.position, element.size));

    let close_button = layout.elements.iter().find(|element| {
        element.kind == "button"
            && element
                .name
                .as_deref()
                .is_some_and(|name| name.eq_ignore_ascii_case("MapCloseButton"))
    });
    let close_button_rect = close_button.map(|element| rect(element.position, element.size));
    let close_button_bitmap = close_button
        .and_then(|element| element.attributes.get("bitmap"))
        .cloned();
    let close_button_depressed_bitmap = close_button
        .and_then(|element| element.attributes.get("depressed"))
        .cloned();

    let mut locations_by_map_name = BTreeMap::<String, u32>::new();
    for location in &chronicle.locations {
        if location.map_location_name.is_empty() || location.map_location_name == "-" {
            continue;
        }
        let flags = location_flags(&location.name).unwrap_or(location.flags);
        // Several locations can share a place on the map: the first one shown speaks for it.
        if flags & crate::CHRONICLE_LOCATION_FLAG_MAP_VISIBLE != 0 {
            let name = location.map_location_name.to_ascii_lowercase();
            locations_by_map_name.entry(name).or_insert(flags);
        }
    }

    let markers = layout
        .elements
        .into_iter()
        .filter(|element| element.kind == "imagearray")
        .filter_map(|element| {
            let name = element.name?;
            let flags = locations_by_map_name.get(&name.to_ascii_lowercase())?;
            let style =
                chronicle_map_indicator_style(*flags, &name, &current_location.map_location_name)?;
            Some(ChronicleMapMarker {
                name,
                position: element.position,
                size: element.size,
                style,
            })
        })
        .collect();

    Ok(Some(ChronicleMapPlan {
        nui_name: current_location.map_nui_name.clone(),
        backgrounds,
        markers,
        locations_text_rect,
        close_button_rect,
        close_button_bitmap,
        close_button_depressed_bitmap,
    }))
}

fn rect(position: [i32; 2], size: [i32; 2]) -> [i32; 4] {
    [position[0], position[1], size[0], size[1]]
}

fn point_in_rect(point: [i32; 2], rect: [i32; 4]) -> bool {
    point[0] >= rect[0]
        && point[1] >= rect[1]
        && point[0] < rect[0].saturating_add(rect[2])
        && point[1] < rect[1].saturating_add(rect[3])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_root(name: &str) -> std::path::PathBuf {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system clock")
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "reredemption_{name}_{}_{}",
            std::process::id(),
            unique
        ));
        std::fs::create_dir_all(&root).expect("test root");
        root
    }

    #[test]
    fn builds_map_plan_from_nui_and_chronicle_flags() {
        let root = test_root("chronicle_map_plan");
        let ui = root.join("ui");
        std::fs::create_dir_all(&ui).expect("ui dir");
        std::fs::write(
            ui.join("mapTest.nui"),
            b"name=mapTest\n\
              quad mat=mapTest01.tga pos=0,224 size=256,256\n\
              element textbox name=mapLocations pos=0,0 size=640,16\n\
              element imagearray name=mapCurrent pos=100,200 size=16,16 flags=0x08\n\
              element imagearray name=mapHaven pos=200,200 size=16,16 flags=0x08\n\
              element imagearray name=mapHidden pos=300,200 size=16,16 flags=0x08\n\
              element button name=MapCloseButton pos=300,16 size=40,34 bitmap=closeButton depressed=closeButtonDep\n",
        )
        .expect("map nui");

        let mut provider = AssetProvider::new();
        assert!(provider.mount_loose_root(&root));
        let chronicle = ChronicleInfo {
            locations: vec![
                crate::ChronicleLocation {
                    name: "Current".to_owned(),
                    map_nui_name: "mapTest.nui".to_owned(),
                    map_location_name: "mapCurrent".to_owned(),
                    flags: crate::CHRONICLE_LOCATION_FLAG_MAP_VISIBLE,
                    ..crate::ChronicleLocation::default()
                },
                crate::ChronicleLocation {
                    name: "Haven".to_owned(),
                    map_nui_name: "mapTest.nui".to_owned(),
                    map_location_name: "mapHaven".to_owned(),
                    flags: crate::CHRONICLE_LOCATION_FLAG_MAP_VISIBLE
                        | crate::CHRONICLE_LOCATION_FLAG_HAVEN,
                    ..crate::ChronicleLocation::default()
                },
                crate::ChronicleLocation {
                    name: "Hidden".to_owned(),
                    map_nui_name: "mapTest.nui".to_owned(),
                    map_location_name: "mapHidden".to_owned(),
                    flags: 0,
                    ..crate::ChronicleLocation::default()
                },
                crate::ChronicleLocation {
                    name: "CurrentAtNight".to_owned(),
                    map_nui_name: "mapTest.nui".to_owned(),
                    map_location_name: "mapCurrent".to_owned(),
                    ..crate::ChronicleLocation::default()
                },
            ],
            ..ChronicleInfo::default()
        };

        let plan = build_chronicle_map_plan(&provider, &chronicle, "Current", |_| None)
            .expect("map plan")
            .expect("available map");

        assert_eq!(plan.backgrounds.len(), 1);
        assert_eq!(plan.backgrounds[0].material, "mapTest01.tga");
        assert_eq!(plan.locations_text_rect, Some([0, 0, 640, 16]));
        assert_eq!(plan.close_button_rect, Some([300, 16, 40, 34]));
        assert_eq!(plan.close_button_bitmap.as_deref(), Some("closeButton"));
        assert_eq!(
            plan.close_button_depressed_bitmap.as_deref(),
            Some("closeButtonDep")
        );
        assert_eq!(plan.markers.len(), 2);
        assert_eq!(plan.markers[0].name, "mapCurrent");
        assert_eq!(plan.markers[0].style, ChronicleMapIndicatorStyle::Current);
        assert_eq!(plan.markers[1].name, "mapHaven");
        assert_eq!(plan.markers[1].style, ChronicleMapIndicatorStyle::Haven);
        std::fs::remove_dir_all(root).expect("remove test root");
    }

    #[test]
    fn runtime_location_flags_override_authored_map_visibility() {
        let root = test_root("chronicle_map_flags");
        let ui = root.join("ui");
        std::fs::create_dir_all(&ui).expect("ui dir");
        std::fs::write(
            ui.join("mapTest.nui"),
            b"element imagearray name=mapHidden pos=1,2 size=16,16 flags=0x08\n",
        )
        .expect("map nui");
        let mut provider = AssetProvider::new();
        assert!(provider.mount_loose_root(&root));
        let chronicle = ChronicleInfo {
            locations: vec![
                crate::ChronicleLocation {
                    name: "Current".to_owned(),
                    map_nui_name: "mapTest.nui".to_owned(),
                    map_location_name: "mapCurrent".to_owned(),
                    flags: crate::CHRONICLE_LOCATION_FLAG_MAP_VISIBLE,
                    ..crate::ChronicleLocation::default()
                },
                crate::ChronicleLocation {
                    name: "Hidden".to_owned(),
                    map_nui_name: "mapTest.nui".to_owned(),
                    map_location_name: "mapHidden".to_owned(),
                    flags: 0,
                    ..crate::ChronicleLocation::default()
                },
            ],
            ..ChronicleInfo::default()
        };
        let flags = BTreeMap::from([(
            "hidden".to_owned(),
            crate::CHRONICLE_LOCATION_FLAG_MAP_VISIBLE | crate::CHRONICLE_LOCATION_FLAG_ABYSS,
        )]);

        let plan = build_chronicle_map_plan(&provider, &chronicle, "Current", |name| {
            flags.get(&name.to_ascii_lowercase()).copied()
        })
        .expect("map plan")
        .expect("available map");
        assert_eq!(plan.markers.len(), 1);
        assert_eq!(plan.markers[0].style, ChronicleMapIndicatorStyle::Abyss);
        std::fs::remove_dir_all(root).expect("remove test root");
    }

    #[test]
    fn runtime_location_flags_decide_how_a_place_is_marked() {
        let root = test_root("chronicle_map_flag_merge");
        let ui = root.join("ui");
        std::fs::create_dir_all(&ui).expect("ui dir");
        std::fs::write(
            ui.join("mapTest.nui"),
            b"element imagearray name=mapHaven pos=1,2 size=16,16 flags=0x08\n",
        )
        .expect("map nui");
        let mut provider = AssetProvider::new();
        assert!(provider.mount_loose_root(&root));
        let chronicle = ChronicleInfo {
            locations: vec![
                crate::ChronicleLocation {
                    name: "Current".to_owned(),
                    map_nui_name: "mapTest.nui".to_owned(),
                    map_location_name: "mapCurrent".to_owned(),
                    flags: crate::CHRONICLE_LOCATION_FLAG_MAP_VISIBLE,
                    ..crate::ChronicleLocation::default()
                },
                crate::ChronicleLocation {
                    name: "Haven".to_owned(),
                    map_nui_name: "mapTest.nui".to_owned(),
                    map_location_name: "mapHaven".to_owned(),
                    flags: crate::CHRONICLE_LOCATION_FLAG_MAP_VISIBLE,
                    ..crate::ChronicleLocation::default()
                },
            ],
            ..ChronicleInfo::default()
        };
        let flags = BTreeMap::from([(
            "haven".to_owned(),
            crate::CHRONICLE_LOCATION_FLAG_MAP_VISIBLE | crate::CHRONICLE_LOCATION_FLAG_HAVEN,
        )]);

        let plan = build_chronicle_map_plan(&provider, &chronicle, "Current", |name| {
            flags.get(&name.to_ascii_lowercase()).copied()
        })
        .expect("map plan")
        .expect("available map");
        assert_eq!(plan.markers.len(), 1);
        assert_eq!(plan.markers[0].style, ChronicleMapIndicatorStyle::Haven);
        std::fs::remove_dir_all(root).expect("remove test root");
    }

    #[test]
    fn missing_authored_map_nui_is_nonfatal_like_map_open() {
        let provider = AssetProvider::new();
        let chronicle = ChronicleInfo {
            locations: vec![crate::ChronicleLocation {
                name: "Current".to_owned(),
                map_nui_name: "mapMissing.nui".to_owned(),
                map_location_name: "mapCurrent".to_owned(),
                flags: crate::CHRONICLE_LOCATION_FLAG_MAP_VISIBLE,
                ..crate::ChronicleLocation::default()
            }],
            ..ChronicleInfo::default()
        };

        assert_eq!(
            build_chronicle_map_plan(&provider, &chronicle, "Current", |_| None)
                .expect("missing map is nonfatal"),
            None
        );
    }

    #[test]
    fn indicator_bitmaps_and_hover_keys_match_vui_map_tables() {
        assert_eq!(
            chronicle_map_indicator_bitmaps(ChronicleMapIndicatorStyle::Current),
            ChronicleMapIndicatorBitmaps {
                normal: "locationIndicatorURhere.tga",
                over: "locationIndicatorURhereOver.tga",
            }
        );
        assert_eq!(
            chronicle_map_indicator_bitmaps(ChronicleMapIndicatorStyle::Haven).normal,
            "locationIndicatorHaven.tga"
        );
        assert_eq!(
            chronicle_map_indicator_bitmaps(ChronicleMapIndicatorStyle::Abyss).over,
            "locationIndicatorAbyssOver.tga"
        );

        let plan = ChronicleMapPlan {
            nui_name: "mapTest.nui".to_owned(),
            backgrounds: Vec::new(),
            markers: vec![ChronicleMapMarker {
                name: "mapOldTownCenter".to_owned(),
                position: [364, 216],
                size: [16, 16],
                style: ChronicleMapIndicatorStyle::Current,
            }],
            locations_text_rect: Some([0, 0, 640, 16]),
            close_button_rect: Some([300, 16, 40, 34]),
            close_button_bitmap: Some("closeButton".to_owned()),
            close_button_depressed_bitmap: Some("closeButtonDep".to_owned()),
        };
        let marker_hit = chronicle_map_hit_test(&plan, [364, 216]).expect("marker hit");
        assert_eq!(marker_hit, ChronicleMapHit::Marker(0));
        assert_eq!(
            chronicle_map_hover_key(&plan, marker_hit),
            Some("mapOldTownCenter")
        );
        let close_hit = chronicle_map_hit_test(&plan, [300, 16]).expect("close hit");
        assert_eq!(close_hit, ChronicleMapHit::CloseButton);
        assert_eq!(
            chronicle_map_hover_key(&plan, close_hit),
            Some(CHRONICLE_MAP_RETURN_TO_GAME_KEY)
        );
        assert_eq!(chronicle_map_hit_test(&plan, [640, 480]), None);
    }
}
