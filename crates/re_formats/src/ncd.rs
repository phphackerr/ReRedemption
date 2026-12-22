#[derive(Debug, Clone, PartialEq)]
pub struct ClanDefinition {
    pub name: String,
    pub icon: String,
    /// The creature a vampire of the clan calls with Beckoning.
    pub beckoning_template: Option<String>,
    /// The beast a vampire of the clan turns into.
    pub shape_template: Option<String>,
    pub flags: u32,
    pub advantage_flags: u32,
    pub weakness_flags: u32,
    pub discipline_groups: [Option<String>; 3],
    pub stat_caps: [Option<f32>; 19],
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ClanDefinitionTable {
    pub definitions: Vec<ClanDefinition>,
}

pub fn parse_ncd(bytes: &[u8]) -> ClanDefinitionTable {
    let source = re_core::decode_game_text(bytes);
    ClanDefinitionTable {
        definitions: source
            .lines()
            .filter_map(parse_clan_definition_line)
            .collect(),
    }
}

pub fn find_clan_definition<'a>(
    table: &'a ClanDefinitionTable,
    clan_name: &str,
) -> Option<&'a ClanDefinition> {
    let clan_name = clan_name.to_ascii_lowercase();
    table
        .definitions
        .iter()
        .rev()
        .find(|definition| definition.name == clan_name)
}

fn parse_clan_definition_line(raw_line: &str) -> Option<ClanDefinition> {
    let line = strip_comment(raw_line).trim();
    if line.is_empty() {
        return None;
    }
    let tokens = line.split_whitespace().collect::<Vec<_>>();
    // Clan line layout:
    // name icon beckon shape flags advant weakns group1 group2 group3 + 19 stat caps.
    if tokens.len() != 29 {
        return None;
    }
    let named = |name: &str| (!name.eq_ignore_ascii_case("none")).then(|| name.to_owned());
    let mut stat_caps = [None; 19];
    for (index, cap) in stat_caps.iter_mut().enumerate() {
        let value = tokens[10 + index].parse::<f32>().ok()?;
        *cap = (value != -1.0).then_some(value);
    }
    Some(ClanDefinition {
        name: tokens[0].to_ascii_lowercase(),
        icon: tokens[1].to_owned(),
        beckoning_template: named(tokens[2]),
        shape_template: named(tokens[3]),
        flags: parse_u32_base0(tokens[4])?,
        advantage_flags: parse_u32_base0(tokens[5])?,
        weakness_flags: parse_u32_base0(tokens[6])?,
        discipline_groups: [
            optional_string(tokens[7]),
            optional_string(tokens[8]),
            optional_string(tokens[9]),
        ],
        stat_caps,
    })
}

fn optional_string(value: &str) -> Option<String> {
    (!value.eq_ignore_ascii_case("none") && value != "-").then(|| value.to_ascii_lowercase())
}

fn strip_comment(line: &str) -> &str {
    let hash = line.find('#');
    let slash = line.find("//");
    let cut = match (hash, slash) {
        (Some(hash), Some(slash)) => hash.min(slash),
        (Some(hash), None) => hash,
        (None, Some(slash)) => slash,
        (None, None) => line.len(),
    };
    &line[..cut]
}

fn parse_u32_base0(value: &str) -> Option<u32> {
    let value = value.trim();
    if let Some(hex) = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
    {
        u32::from_str_radix(hex, 16).ok()
    } else {
        value.parse().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_clan_caps_and_weakness_flags() {
        let table = parse_ncd(
            b"brujah brujahIcon petDemonHound wolf_Grey 0x0 0x0 0x0 DGRP_Presence DGRP_Potence DGRP_Celerity -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1\n\
              cappadocian cappadocianIcon petZombu wolf_Black 0x0 0x0 0x0 DGRP_Auspex DGRP_Fortitude DGRP_Mortis -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 25 -1 -1 -1 -1 -1\n\
              nosferatu nosferatuIcon petRat wolf_Black 0x0 0x0 0x4 DGRP_Animalism DGRP_Obfuscate DGRP_Potence -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 0 -1 -1 -1 -1 -1\n",
        );
        assert_eq!(table.definitions.len(), 3);
        let cappadocian = find_clan_definition(&table, "CAPPADOCIAN").expect("cappadocian");
        assert_eq!(cappadocian.stat_caps[13], Some(25.0));
        let nosferatu = find_clan_definition(&table, "nosferatu").expect("nosferatu");
        assert_eq!(nosferatu.weakness_flags, 0x4);
        assert_eq!(nosferatu.stat_caps[13], Some(0.0));
        let brujah = find_clan_definition(&table, "brujah").unwrap();
        assert_eq!(brujah.icon, "brujahIcon");
        assert_eq!(
            brujah.discipline_groups,
            [
                Some("dgrp_presence".to_owned()),
                Some("dgrp_potence".to_owned()),
                Some("dgrp_celerity".to_owned()),
            ]
        );
        assert_eq!(brujah.stat_caps, [None; 19]);
    }
}
