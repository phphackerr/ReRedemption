#[derive(Debug, Clone, PartialEq)]
pub struct EffectDefinition {
    pub name: String,
    pub icon: Option<String>,
    pub row: i32,
    pub script: Option<String>,
    pub effect_type: u32,
    pub subtype: u32,
    pub compose: u32,
    pub flags: u32,
    pub tick_ms: i32,
    pub permanent_cost: f32,
    pub duration_cost: f32,
    pub level_values: [f32; 6],
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct EffectDefinitionTable {
    pub definitions: Vec<EffectDefinition>,
}

pub fn parse_ned(bytes: &[u8]) -> EffectDefinitionTable {
    let source = re_core::decode_game_text(bytes);
    let definitions = source
        .lines()
        .filter_map(parse_effect_definition_line)
        .collect();
    EffectDefinitionTable { definitions }
}

pub fn find_effect_definition<'a>(
    table: &'a EffectDefinitionTable,
    effect_name: &str,
) -> Option<&'a EffectDefinition> {
    let effect_name = effect_name.to_ascii_lowercase();
    table
        .definitions
        .iter()
        .rev()
        .find(|definition| definition.name == effect_name)
}

fn parse_effect_definition_line(raw_line: &str) -> Option<EffectDefinition> {
    let line = strip_comment(raw_line).trim();
    if line.is_empty() {
        return None;
    }
    let tokens = line.split_whitespace().collect::<Vec<_>>();
    if tokens.len() < 17 {
        return None;
    }

    let mut level_values = [0.0; 6];
    for (index, value) in level_values.iter_mut().enumerate() {
        *value = parse_f32(tokens[11 + index])?;
    }

    Some(EffectDefinition {
        name: tokens[0].to_ascii_lowercase(),
        icon: optional_name(tokens[1]),
        row: parse_i32_base0(tokens[2])?,
        script: optional_name(tokens[3]),
        effect_type: parse_u32_base0(tokens[4])?,
        subtype: parse_u32_base0(tokens[5])?,
        compose: parse_u32_base0(tokens[6])?,
        flags: parse_u32_base0(tokens[7])?,
        tick_ms: parse_i32_base0(tokens[8])?,
        permanent_cost: parse_f32(tokens[9])?,
        duration_cost: parse_f32(tokens[10])?,
        level_values,
    })
}

fn optional_name(value: &str) -> Option<String> {
    (!value.eq_ignore_ascii_case("none")).then(|| value.to_ascii_lowercase())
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
    fn parses_wanted_and_team_friendly_effects() {
        let table = parse_ned(
            b"# name icon row script type subtype compose flags tick pc dc v1 v2 v3 v4 v5 v6\n\
              ef_wanted none 0 none 22 0 6 0x80 0 0 0 1 2 3 4 5 6\n\
              ef_team none 1 EffectTeam 35 0 1 0x0 100 1.5 0.25 10 11 12 13 14 15\n",
        );

        assert_eq!(table.definitions.len(), 2);
        let wanted = find_effect_definition(&table, "EF_WANTED").expect("wanted");
        assert_eq!(wanted.effect_type, 22);
        assert_eq!(wanted.compose, 6);
        assert_eq!(wanted.flags, 0x80);
        assert_eq!(wanted.level_values, [1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
        assert_eq!(wanted.icon, None);
        assert_eq!(wanted.script, None);

        let team = find_effect_definition(&table, "ef_team").expect("team");
        assert_eq!(team.effect_type, 35);
        assert_eq!(team.row, 1);
        assert_eq!(team.script.as_deref(), Some("effectteam"));
        assert_eq!(team.tick_ms, 100);
        assert_eq!(team.permanent_cost, 1.5);
        assert_eq!(team.duration_cost, 0.25);
    }

    #[test]
    fn skips_malformed_and_inline_comment_lines() {
        let table = parse_ned(
            b"broken row\n\
              EF_MESMERIZED none 0 none 23 0 6 0x0 0 0 0 1 2 3 4 5 6 // system effect\n",
        );
        assert_eq!(table.definitions.len(), 1);
        assert_eq!(table.definitions[0].name, "ef_mesmerized");
        assert_eq!(table.definitions[0].effect_type, 23);
    }
}
