#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisciplineGroupDefinition {
    pub name: String,
    pub icon: String,
    pub initial_xp_cost: i32,
    pub flags: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DisciplineGroupDefinitionTable {
    pub definitions: Vec<DisciplineGroupDefinition>,
}

pub fn parse_ndg(bytes: &[u8]) -> DisciplineGroupDefinitionTable {
    let source = re_core::decode_game_text(bytes);
    DisciplineGroupDefinitionTable {
        definitions: source
            .lines()
            .filter_map(parse_discipline_group_definition_line)
            .collect(),
    }
}

pub fn find_discipline_group_definition<'a>(
    table: &'a DisciplineGroupDefinitionTable,
    group_name: &str,
) -> Option<&'a DisciplineGroupDefinition> {
    let group_name = group_name.to_ascii_lowercase();
    table
        .definitions
        .iter()
        .rev()
        .find(|definition| definition.name == group_name)
}

fn parse_discipline_group_definition_line(raw_line: &str) -> Option<DisciplineGroupDefinition> {
    let line = strip_comment(raw_line).trim();
    if line.is_empty() {
        return None;
    }
    let tokens = line.split_whitespace().collect::<Vec<_>>();
    // Discipline group line layout: name icon xpCost flags.
    if tokens.len() != 4 || !tokens[0].to_ascii_lowercase().starts_with("dgrp_") {
        return None;
    }
    Some(DisciplineGroupDefinition {
        name: tokens[0].to_ascii_lowercase(),
        icon: tokens[1].to_owned(),
        initial_xp_cost: parse_i32_base0(tokens[2])?,
        flags: parse_u32_base0(tokens[3])?,
    })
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_discipline_group_initial_costs() {
        let table = parse_ndg(
            b"DGRP_Common TABcommonIcon.tga 0 0x0\n\
              DGRP_Presence TABpresenceIcon.tga 1000 0x0\n\
              DGRP_Mortis TABmortisIcon.tga 1000 0x1\n",
        );
        assert_eq!(table.definitions.len(), 3);
        let presence = find_discipline_group_definition(&table, "DGRP_PRESENCE").unwrap();
        assert_eq!(presence.initial_xp_cost, 1000);
        assert_eq!(presence.flags, 0);
        assert_eq!(
            find_discipline_group_definition(&table, "dgrp_common")
                .unwrap()
                .initial_xp_cost,
            0
        );
    }
}
