#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisciplineStatCheck {
    pub stat: i32,
    pub value: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DisciplineDefinition {
    pub name: String,
    pub group: String,
    pub icon: String,
    pub script: String,
    pub sound: Option<String>,
    pub flags: u32,
    pub discipline_type: u32,
    pub min_distance: f32,
    pub max_distance: f32,
    pub float_data: f32,
    pub cast_animation: u32,
    pub initial_xp_cost: i32,
    pub blood_costs: [i32; 5],
    pub recast_times_ms: [i32; 5],
    pub stat_checks: [Option<DisciplineStatCheck>; 3],
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct DisciplineDefinitionTable {
    pub definitions: Vec<DisciplineDefinition>,
}

pub fn parse_ndd(bytes: &[u8]) -> DisciplineDefinitionTable {
    let source = re_core::decode_game_text(bytes);
    let definitions = source
        .lines()
        .filter_map(parse_discipline_definition_line)
        .collect();
    DisciplineDefinitionTable { definitions }
}

pub fn find_discipline_definition<'a>(
    table: &'a DisciplineDefinitionTable,
    discipline_name: &str,
) -> Option<&'a DisciplineDefinition> {
    let discipline_name = discipline_name.to_ascii_lowercase();
    table
        .definitions
        .iter()
        .rev()
        .find(|definition| definition.name == discipline_name)
}

fn parse_discipline_definition_line(raw_line: &str) -> Option<DisciplineDefinition> {
    let line = strip_comment(raw_line).trim();
    if line.is_empty() {
        return None;
    }
    let tokens = line.split_whitespace().collect::<Vec<_>>();
    if tokens.len() != 28 {
        return None;
    }

    let mut blood_costs = [0; 5];
    for (index, cost) in blood_costs.iter_mut().enumerate() {
        *cost = parse_i32_base0(tokens[12 + index])?;
    }
    let mut recast_times_ms = [0; 5];
    for (index, reload) in recast_times_ms.iter_mut().enumerate() {
        *reload = parse_i32_base0(tokens[17 + index])?;
    }
    let mut stat_checks = [None; 3];
    for (index, check) in stat_checks.iter_mut().enumerate() {
        let stat = tokens[22 + index * 2];
        let value = tokens[23 + index * 2];
        *check = match (optional_i32(stat), optional_i32(value)) {
            (None, None) => None,
            (Some(stat), Some(value)) => Some(DisciplineStatCheck { stat, value }),
            _ => return None,
        };
    }

    Some(DisciplineDefinition {
        name: tokens[0].to_ascii_lowercase(),
        group: tokens[1].to_owned(),
        icon: tokens[2].to_owned(),
        // game.ndd explicitly documents Java script names as case-sensitive.
        script: tokens[3].to_owned(),
        sound: optional_string(tokens[4]),
        flags: parse_u32_base0(tokens[5])?,
        discipline_type: parse_u32_base0(tokens[6])?,
        min_distance: parse_f32(tokens[7])?,
        max_distance: parse_f32(tokens[8])?,
        float_data: parse_f32(tokens[9])?,
        cast_animation: parse_u32_base0(tokens[10])?,
        initial_xp_cost: parse_i32_base0(tokens[11])?,
        blood_costs,
        recast_times_ms,
        stat_checks,
    })
}

fn optional_string(value: &str) -> Option<String> {
    (value != "-" && !value.eq_ignore_ascii_case("none")).then(|| value.to_owned())
}

fn optional_i32(value: &str) -> Option<i32> {
    (value != "-").then(|| parse_i32_base0(value)).flatten()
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

fn parse_f32(value: &str) -> Option<f32> {
    value.trim().parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_targeted_and_self_disciplines() {
        let table = parse_ndd(
            b"CloakOfShadows DGRP_Obfuscate cloakIcon DisciplineCloakOfShadows action.wav 0x01 4 0.0 9999.0 0.0 0 750 10 10 10 10 10 1000 1000 1000 1000 1000 5 25 - - - -\n\
              Fireball DGRP_Fire fireIcon DisciplineFireball - 0x4028 10 0.0 1000.0 32.0 2 500 10 10 10 5 5 1000 900 800 700 600 4 35 5 40 - -\n",
        );
        assert_eq!(table.definitions.len(), 2);

        let cloak = find_discipline_definition(&table, "CLOAKOFSHADOWS").expect("cloak");
        assert_eq!(cloak.script, "DisciplineCloakOfShadows");
        assert_eq!(cloak.flags, 0x01);
        assert_eq!(cloak.discipline_type, 4);
        assert_eq!(cloak.cast_animation, 0);
        assert_eq!(cloak.blood_costs, [10, 10, 10, 10, 10]);
        assert_eq!(cloak.recast_times_ms, [1000; 5]);
        assert_eq!(
            cloak.stat_checks[0],
            Some(DisciplineStatCheck { stat: 5, value: 25 })
        );
        assert_eq!(cloak.stat_checks[1], None);

        let fireball = find_discipline_definition(&table, "fireball").expect("fireball");
        assert_eq!(fireball.sound, None);
        assert_eq!(fireball.flags, 0x4028);
        assert_eq!(fireball.max_distance, 1000.0);
        assert_eq!(fireball.float_data, 32.0);
        assert_eq!(fireball.cast_animation, 2);
        assert_eq!(fireball.recast_times_ms, [1000, 900, 800, 700, 600]);
        assert_eq!(
            fireball.stat_checks[1],
            Some(DisciplineStatCheck { stat: 5, value: 40 })
        );
    }

    #[test]
    fn skips_headers_and_malformed_rows() {
        let table = parse_ndd(
            b"# name group icon script sound flags type ...\n\
              broken row\n\
              Feed DGRP_Common feedingIcon DisciplineFeed - 0x20018 6 0.0 9999.0 0.0 4 750 0 0 0 0 0 1000 1000 1000 1000 1000 - - - - - - # feed\n",
        );
        assert_eq!(table.definitions.len(), 1);
        assert_eq!(table.definitions[0].name, "feed");
        assert_eq!(table.definitions[0].sound, None);
        assert_eq!(table.definitions[0].stat_checks, [None; 3]);
    }
}
