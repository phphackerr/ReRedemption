#[derive(Debug, Clone, PartialEq)]
pub struct AiProperty {
    pub key: String,
    pub values: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiDisciplinePreference {
    pub discipline_name: String,
    pub level: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AiClass {
    pub name: String,
    pub properties: Vec<AiProperty>,
    pub disciplines: Vec<AiDisciplinePreference>,
    pub behavior_class: u32,
    pub attack_type: u32,
    pub attack_flags: u32,
    pub attack_rate_ms: i32,
    pub attack_alt_probability: f32,
    pub move_type: u32,
    pub move_flags: u32,
    pub move_rate_ms: i32,
    pub move_distance: f32,
    pub chase_rate_ms: i32,
    pub chase_distance: f32,
    pub search_style: u32,
    pub search_distance: f32,
    pub search_rate_ms: i32,
    pub break_distance: f32,
    pub interest_num: i32,
    pub wander_radius: f32,
    pub wakeup_delay_ms: i32,
    pub mind_flags: u32,
    pub discipline_heal_rate_ms: i32,
    pub discipline_buff_rate_ms: i32,
    pub discipline_damage_rate_ms: i32,
    pub discipline_feed_rate_ms: i32,
    pub discipline_buff_percent: f32,
    pub discipline_damage_percent: f32,
    pub discipline_feed_percent: f32,
    pub item_heal_rate_ms: i32,
    pub item_buff_rate_ms: i32,
    pub item_damage_rate_ms: i32,
    pub item_blood_rate_ms: i32,
    pub item_buff_percent: f32,
    pub item_damage_percent: f32,
    pub item_blood_percent: f32,
    pub very_low_health_percent: f32,
    pub low_health_percent: f32,
    pub low_blood_percent: f32,
    pub high_damage_percent: f32,
    pub feed_duration_ms: i32,
}

impl Default for AiClass {
    fn default() -> Self {
        Self {
            name: String::new(),
            properties: Vec::new(),
            disciplines: Vec::new(),
            behavior_class: 0,
            attack_type: 0,
            attack_flags: 0,
            attack_rate_ms: 2000,
            attack_alt_probability: 0.5,
            move_type: 0,
            move_flags: 0,
            move_rate_ms: 2000,
            move_distance: 100.0,
            chase_rate_ms: 2000,
            chase_distance: 200.0,
            search_style: 0,
            search_distance: 1000.0,
            search_rate_ms: 1000,
            break_distance: 500.0,
            interest_num: -1,
            wander_radius: 0.0,
            wakeup_delay_ms: 0,
            mind_flags: 0,
            discipline_heal_rate_ms: 2000,
            discipline_buff_rate_ms: 20000,
            discipline_damage_rate_ms: 4000,
            discipline_feed_rate_ms: 12000,
            discipline_buff_percent: 0.75,
            discipline_damage_percent: 0.5,
            discipline_feed_percent: 0.5,
            item_heal_rate_ms: 2000,
            item_buff_rate_ms: 20000,
            item_damage_rate_ms: 4000,
            item_blood_rate_ms: 2000,
            item_buff_percent: 0.75,
            item_damage_percent: 0.5,
            item_blood_percent: 0.75,
            very_low_health_percent: 0.3,
            low_health_percent: 0.15,
            low_blood_percent: 0.3,
            high_damage_percent: 0.2,
            feed_duration_ms: 5000,
        }
    }
}

pub fn parse_nai(name: impl Into<String>, bytes: &[u8]) -> AiClass {
    let mut class = AiClass {
        name: base_name_without_extension(&name.into()).to_ascii_lowercase(),
        ..AiClass::default()
    };

    let source = re_core::decode_game_text(bytes);
    for raw_line in source.lines() {
        let line = strip_comment(raw_line).trim();
        if line.is_empty() {
            continue;
        }

        let tokens: Vec<String> = line.split_whitespace().map(ToOwned::to_owned).collect();
        if tokens.is_empty() {
            continue;
        }

        class.properties.push(AiProperty {
            key: tokens[0].clone(),
            values: tokens[1..].to_vec(),
        });
        apply_known_property(&tokens, &mut class);
    }

    class
}

fn apply_known_property(tokens: &[String], class: &mut AiClass) {
    if tokens.len() <= 1 {
        return;
    }

    let key = tokens[0].to_ascii_lowercase();
    let value = tokens[1].as_str();
    match key.as_str() {
        "attacktype" => class.attack_type = parse_u32_base0(value).unwrap_or(class.attack_type),
        "attackflags" => class.attack_flags = parse_u32_base0(value).unwrap_or(class.attack_flags),
        "attackrate" => {
            class.attack_rate_ms = parse_seconds_as_ms(value).unwrap_or(class.attack_rate_ms)
        }
        "attackalt" => {
            class.attack_alt_probability = parse_f32(value).unwrap_or(class.attack_alt_probability)
        }
        "movetype" => class.move_type = parse_u32_base0(value).unwrap_or(class.move_type),
        "moveflags" => class.move_flags = parse_u32_base0(value).unwrap_or(class.move_flags),
        "movedist" => class.move_distance = parse_f32(value).unwrap_or(class.move_distance),
        "moverate" => class.move_rate_ms = parse_seconds_as_ms(value).unwrap_or(class.move_rate_ms),
        "chasedist" => class.chase_distance = parse_f32(value).unwrap_or(class.chase_distance),
        "chaserate" => {
            class.chase_rate_ms = parse_seconds_as_ms(value).unwrap_or(class.chase_rate_ms)
        }
        "searchdist" => class.search_distance = parse_f32(value).unwrap_or(class.search_distance),
        "searchrate" => {
            class.search_rate_ms = parse_seconds_as_ms(value).unwrap_or(class.search_rate_ms)
        }
        "breakdist" => class.break_distance = parse_f32(value).unwrap_or(class.break_distance),
        "behaviorclass" => {
            class.behavior_class = parse_u32_base0(value).unwrap_or(class.behavior_class)
        }
        "interestnum" => class.interest_num = parse_i32_base0(value).unwrap_or(class.interest_num),
        "wanderradius" => class.wander_radius = parse_f32(value).unwrap_or(class.wander_radius),
        "wakeupdelay" => {
            class.wakeup_delay_ms = parse_seconds_as_ms(value).unwrap_or(class.wakeup_delay_ms)
        }
        "searchstyle" => class.search_style = parse_u32_base0(value).unwrap_or(class.search_style),
        "verylowhealth" => {
            class.very_low_health_percent =
                parse_unit(value).unwrap_or(class.very_low_health_percent)
        }
        "lowhealth" => {
            class.low_health_percent = parse_unit(value).unwrap_or(class.low_health_percent)
        }
        "lowblood" => {
            class.low_blood_percent = parse_unit(value).unwrap_or(class.low_blood_percent)
        }
        "highdamage" => {
            class.high_damage_percent = parse_unit(value).unwrap_or(class.high_damage_percent)
        }
        "dischealrate" => {
            class.discipline_heal_rate_ms =
                parse_seconds_as_ms(value).unwrap_or(class.discipline_heal_rate_ms);
        }
        "discbuffrate" => {
            class.discipline_buff_rate_ms =
                parse_seconds_as_ms(value).unwrap_or(class.discipline_buff_rate_ms);
        }
        "discdamagerate" => {
            class.discipline_damage_rate_ms =
                parse_seconds_as_ms(value).unwrap_or(class.discipline_damage_rate_ms);
        }
        "discbuffpercent" => {
            class.discipline_buff_percent =
                parse_unit(value).unwrap_or(class.discipline_buff_percent);
        }
        "discdamagepercent" => {
            class.discipline_damage_percent =
                parse_unit(value).unwrap_or(class.discipline_damage_percent);
        }
        "itemhealrate" => {
            class.item_heal_rate_ms = parse_seconds_as_ms(value).unwrap_or(class.item_heal_rate_ms)
        }
        "itembuffrate" => {
            class.item_buff_rate_ms = parse_seconds_as_ms(value).unwrap_or(class.item_buff_rate_ms)
        }
        "itemdamagerate" => {
            class.item_damage_rate_ms =
                parse_seconds_as_ms(value).unwrap_or(class.item_damage_rate_ms)
        }
        "itembuffpercent" => {
            class.item_buff_percent = parse_unit(value).unwrap_or(class.item_buff_percent)
        }
        "itemdamagepercent" => {
            class.item_damage_percent = parse_unit(value).unwrap_or(class.item_damage_percent)
        }
        "itembloodrate" => {
            class.item_blood_rate_ms =
                parse_seconds_as_ms(value).unwrap_or(class.item_blood_rate_ms)
        }
        "itembloodpercent" => {
            class.item_blood_percent = parse_unit(value).unwrap_or(class.item_blood_percent)
        }
        "mindflags" => class.mind_flags = parse_u32_base0(value).unwrap_or(class.mind_flags),
        "discfeedrate" => {
            class.discipline_feed_rate_ms =
                parse_seconds_as_ms(value).unwrap_or(class.discipline_feed_rate_ms);
        }
        "discfeedpercent" => {
            class.discipline_feed_percent =
                parse_unit(value).unwrap_or(class.discipline_feed_percent);
        }
        "feedduration" => {
            class.feed_duration_ms = parse_seconds_as_ms(value).unwrap_or(class.feed_duration_ms)
        }
        "discipline" => {
            let level = tokens
                .get(2)
                .and_then(|token| parse_i32_base0(token))
                .map(clamp_discipline_level)
                .unwrap_or(0);
            class.disciplines.push(AiDisciplinePreference {
                discipline_name: value.to_owned(),
                level,
            });
        }
        _ => {}
    }
}

fn strip_comment(line: &str) -> &str {
    let mut cut = line.len();
    for marker in [";", "#", "//"] {
        if let Some(index) = line.find(marker) {
            cut = cut.min(index);
        }
    }
    &line[..cut]
}

fn parse_u32_base0(token: &str) -> Option<u32> {
    if let Some(hex) = token
        .strip_prefix("0x")
        .or_else(|| token.strip_prefix("0X"))
    {
        u32::from_str_radix(hex, 16).ok()
    } else {
        token.parse::<u32>().ok()
    }
}

fn parse_i32_base0(token: &str) -> Option<i32> {
    if let Some(hex) = token
        .strip_prefix("0x")
        .or_else(|| token.strip_prefix("0X"))
    {
        i32::from_str_radix(hex, 16).ok()
    } else {
        token.parse::<i32>().ok()
    }
}

fn parse_f32(token: &str) -> Option<f32> {
    token.parse::<f32>().ok()
}

/// A rate or delay, written in seconds, kept in whole milliseconds (the fraction of a
/// millisecond is dropped).
fn parse_seconds_as_ms(token: &str) -> Option<i32> {
    parse_f32(token).map(|value| (f64::from(value) * 1000.0) as i32)
}

fn parse_unit(token: &str) -> Option<f32> {
    parse_f32(token).map(|value| value.clamp(0.0, 1.0))
}

fn clamp_discipline_level(value: i32) -> u32 {
    value.clamp(0, 4) as u32
}

fn base_name_without_extension(path: &str) -> String {
    let slash = path.rfind(['\\', '/']);
    let begin = slash.map_or(0, |index| index + 1);
    let dot = path.rfind('.');
    let end = match dot {
        Some(dot) if dot >= begin => dot,
        _ => path.len(),
    };
    path[begin..end].to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_defaults_and_known_fields() {
        let class = parse_nai(
            "Misc/AI/test.nai",
            b"
            attackRate 0.75
            moveRate 1.0
            attackAlt 0.8
            discipline Celerity 5
            lowhealth -1
            ",
        );

        assert_eq!(class.name, "test");
        assert_eq!(class.attack_rate_ms, 750);
        assert_eq!(class.attack_alt_probability, 0.8);
        assert_eq!(class.move_rate_ms, 1000);
        assert_eq!(class.chase_rate_ms, 2000);
        assert_eq!(class.disciplines[0].level, 4);
        assert_eq!(class.low_health_percent, 0.0);
        assert_eq!(class.properties.len(), 5);
    }
}
