#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlayerProfile {
    pub name: Option<String>,
    pub clan: Option<String>,
    /// Gold added to the party when the player is made.
    pub cash: Option<i32>,
    pub experience: Option<i32>,
    pub total_experience: Option<i32>,
    pub health: Option<f32>,
    pub max_health: Option<f32>,
    /// Stat lines in file order (the order matters: a pool caps the value read after it).
    pub stats: Vec<PlayerProfileStat>,
    /// Base soak by soak index (normal, lethal, aggravated, electric, fire, sun, faith, cold,
    /// poison, disease).
    pub soaks: Vec<(usize, f32)>,
    pub disciplines: Vec<PlayerProfileDiscipline>,
    pub items: Vec<PlayerProfileItem>,
}

/// A `name min max current` stat line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlayerProfileStat {
    pub stat: i32,
    pub min: f32,
    pub max: f32,
    pub current: f32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerProfileDiscipline {
    pub name: String,
    pub level: i32,
    pub quick_slot: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerProfileItem {
    pub template_name: String,
    pub slot_name: String,
}

/// The stat index a profile stat line names.
fn profile_stat_index(key: &str) -> Option<i32> {
    Some(match key {
        "strength" => 0,
        "dexterity" => 1,
        "stamina" => 2,
        "perception" => 3,
        "intelligence" => 4,
        "wits" => 5,
        "blood" => 6,
        "humanity" => 7,
        "frenzy" => 8,
        "generation" => 9,
        "faith" => 10,
        "charisma" => 11,
        "manipulation" => 12,
        "appearance" => 13,
        "frenzyrating" => 14,
        "bloodrating" => 15,
        "bloodpool" => 16,
        "mana" => 17,
        "manapool" => 18,
        _ => return None,
    })
}

const PROFILE_SOAK_KEYS: [&str; 10] = [
    "soak_normal",
    "soak_lethal",
    "soak_aggravated",
    "soak_electric",
    "soak_fire",
    "soak_sun",
    "soak_faith",
    "soak_cold",
    "soak_poison",
    "soak_disease",
];

/// Reads a number the way the profile reader does: a leading float, or 0.
fn parse_profile_float(value: &str) -> f32 {
    let value = value.trim();
    let end = value
        .char_indices()
        .find(|&(index, ch)| {
            !(ch.is_ascii_digit()
                || ch == '.'
                || ((ch == '-' || ch == '+') && index == 0)
                || ch == 'e'
                || ch == 'E')
        })
        .map_or(value.len(), |(index, _)| index);
    let mut prefix = &value[..end];
    while !prefix.is_empty() {
        if let Ok(number) = prefix.parse::<f32>() {
            return number;
        }
        prefix = &prefix[..prefix.len() - 1];
    }
    0.0
}

pub fn parse_npc(bytes: &[u8]) -> PlayerProfile {
    let source = re_core::decode_game_text(bytes);
    let mut profile = PlayerProfile::default();
    for raw_line in source.lines() {
        let line = strip_comment(raw_line).trim();
        if line.is_empty() {
            continue;
        }
        let tokens = line.split_whitespace().collect::<Vec<_>>();
        let Some(&key) = tokens.first() else {
            continue;
        };
        let key = key.to_ascii_lowercase();
        if let Some(stat) = profile_stat_index(&key) {
            if tokens.len() == 4 {
                profile.stats.push(PlayerProfileStat {
                    stat,
                    min: parse_profile_float(tokens[1]),
                    max: parse_profile_float(tokens[2]),
                    current: parse_profile_float(tokens[3]),
                });
            }
            continue;
        }
        if let Some(index) = PROFILE_SOAK_KEYS.iter().position(|soak| *soak == key) {
            if tokens.len() == 2 {
                profile.soaks.push((index, parse_profile_float(tokens[1])));
            }
            continue;
        }
        match key.as_str() {
            "cash" if tokens.len() == 2 => {
                profile.cash = Some(
                    profile
                        .cash
                        .unwrap_or(0)
                        .wrapping_add(parse_i32_base0(tokens[1]).unwrap_or(0)),
                )
            }
            "health" if tokens.len() == 2 => profile.health = Some(parse_profile_float(tokens[1])),
            "maxhealth" if tokens.len() == 2 => {
                profile.max_health = Some(parse_profile_float(tokens[1]))
            }
            "name" => profile.name = tokens.get(1).map(|value| (*value).to_owned()),
            "clan" => profile.clan = tokens.get(1).map(|value| value.to_ascii_lowercase()),
            "experience" => {
                profile.experience = tokens.get(1).and_then(|value| parse_i32_base0(value))
            }
            "totalexperience" => {
                profile.total_experience = tokens.get(1).and_then(|value| parse_i32_base0(value))
            }
            "discipline" if tokens.len() >= 4 => {
                if let (Some(level), Some(quick_slot)) =
                    (parse_i32_base0(tokens[2]), parse_i32_base0(tokens[3]))
                {
                    profile.disciplines.push(PlayerProfileDiscipline {
                        name: tokens[1].to_owned(),
                        level,
                        quick_slot,
                    });
                }
            }
            "item" if tokens.len() >= 3 => profile.items.push(PlayerProfileItem {
                template_name: tokens[1].to_owned(),
                slot_name: tokens[2].to_owned(),
            }),
            _ => {}
        }
    }
    profile
}

fn strip_comment(line: &str) -> &str {
    let slash = line.find("//").unwrap_or(line.len());
    let hash = line.find('#').unwrap_or(line.len());
    let semicolon = line.find(';').unwrap_or(line.len());
    &line[..slash.min(hash).min(semicolon)]
}

fn parse_i32_base0(value: &str) -> Option<i32> {
    let value = value.trim();
    if let Some(hex) = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
    {
        u32::from_str_radix(hex, 16).ok().map(|value| value as i32)
    } else {
        value.parse().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_player_profile_identity_and_experience() {
        let profile = parse_npc(
            b"// GENERAL\nname Christof\nclan Brujah\nexperience 1250\ntotalexperience 9000\n\
              discipline Feed 1 -1\n\
              discipline BloodHealing 2 0\n\
              item CuthbertLetter belt\n\
              item broadsword equip ; starting weapon\n",
        );
        assert_eq!(profile.name.as_deref(), Some("Christof"));
        assert_eq!(profile.clan.as_deref(), Some("brujah"));
        assert_eq!(profile.experience, Some(1_250));
        assert_eq!(profile.total_experience, Some(9_000));
        assert_eq!(
            profile.disciplines,
            vec![
                PlayerProfileDiscipline {
                    name: "Feed".to_owned(),
                    level: 1,
                    quick_slot: -1,
                },
                PlayerProfileDiscipline {
                    name: "BloodHealing".to_owned(),
                    level: 2,
                    quick_slot: 0,
                },
            ]
        );
        assert_eq!(
            profile.items,
            vec![
                PlayerProfileItem {
                    template_name: "CuthbertLetter".to_owned(),
                    slot_name: "belt".to_owned(),
                },
                PlayerProfileItem {
                    template_name: "broadsword".to_owned(),
                    slot_name: "equip".to_owned(),
                },
            ]
        );
    }

    #[test]
    fn parses_player_profile_cash_stats_and_soaks() {
        let profile = parse_npc(
            b"cash 50
health 80
maxhealth 120
              // STATS min max current
              strength 0 100 30
              bloodpool 0 1000 100
              bloodrating 0 100 1.0
              mana 0 100 110
              wits 0 100
              soak_fire 12.5
",
        );
        assert_eq!(profile.cash, Some(50));
        assert_eq!(profile.health, Some(80.0));
        assert_eq!(profile.max_health, Some(120.0));
        assert_eq!(
            profile.stats,
            vec![
                PlayerProfileStat {
                    stat: 0,
                    min: 0.0,
                    max: 100.0,
                    current: 30.0
                },
                PlayerProfileStat {
                    stat: 16,
                    min: 0.0,
                    max: 1000.0,
                    current: 100.0
                },
                PlayerProfileStat {
                    stat: 15,
                    min: 0.0,
                    max: 100.0,
                    current: 1.0
                },
                PlayerProfileStat {
                    stat: 17,
                    min: 0.0,
                    max: 100.0,
                    current: 110.0
                },
            ]
        );
        assert_eq!(profile.soaks, vec![(4, 12.5)]);
    }
}
