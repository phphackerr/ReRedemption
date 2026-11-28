#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlayerProfile {
    pub name: Option<String>,
    pub clan: Option<String>,
    pub experience: Option<i32>,
    pub total_experience: Option<i32>,
    pub disciplines: Vec<PlayerProfileDiscipline>,
    pub items: Vec<PlayerProfileItem>,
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
        match key.to_ascii_lowercase().as_str() {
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
}
