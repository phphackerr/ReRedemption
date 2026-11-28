use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum NexError {
    #[error("explosion line needs time and command")]
    InvalidLine,
    #[error("invalid explosion time token: {token}")]
    InvalidTime { token: String },
    #[error("invalid runtime command {command}")]
    InvalidRuntimeCommand { command: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u32)]
pub enum ExplosionCommandType {
    Unknown = 0,
    Nop = 1,
    Create = 2,
    DynaOn = 3,
    DynaOff = 4,
    DynaIntensity = 5,
    DynaRadius = 6,
    DynaColor = 7,
    DynaStyle = 8,
    DynaMaterial = 9,
    SetDamage = 10,
    ApplyDamage = 11,
    ModelAlpha = 12,
    ModelScale = 13,
    Wallmark = 14,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExplosionTweenMode {
    Unknown,
    Instant,
    Ramp,
    Gauss,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ExplosionScalarToken {
    pub value: f32,
    pub random: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExplosionEvent {
    pub time_ms: u32,
    pub command: String,
    pub arguments: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExplosionDefinition {
    pub name: String,
    pub events: Vec<ExplosionEvent>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExplosionRuntimeEvent {
    pub time_ms: u32,
    pub command_type: ExplosionCommandType,
    pub tween_mode: ExplosionTweenMode,
    pub template_name: String,
    pub material_name: String,
    pub repeat_count: u32,
    pub chance: f32,
    pub timer_ms: u32,
    pub distance: ExplosionScalarToken,
    pub offset: [ExplosionScalarToken; 3],
    pub min_damage: u32,
    pub max_damage: u32,
}

impl Default for ExplosionRuntimeEvent {
    fn default() -> Self {
        Self {
            time_ms: 0,
            command_type: ExplosionCommandType::Unknown,
            tween_mode: ExplosionTweenMode::Unknown,
            template_name: String::new(),
            material_name: String::new(),
            repeat_count: 0,
            chance: 0.0,
            timer_ms: 0,
            distance: ExplosionScalarToken::default(),
            offset: [ExplosionScalarToken::default(); 3],
            min_damage: 0,
            max_damage: 0,
        }
    }
}

pub fn parse_nex(name: impl Into<String>, bytes: &[u8]) -> Result<ExplosionDefinition, NexError> {
    let name = base_name_without_extension(&name.into());
    let text = re_core::decode_game_text(bytes);
    let mut events = Vec::new();
    for raw_line in text.lines() {
        let line = strip_comment(raw_line);
        if line.is_empty() {
            continue;
        }

        let tokens = split_words(&line);
        if tokens.len() < 2 {
            return Err(NexError::InvalidLine);
        }
        let time_ms = parse_u32_base0(&tokens[0]).ok_or_else(|| NexError::InvalidTime {
            token: tokens[0].clone(),
        })?;
        events.push(ExplosionEvent {
            time_ms,
            command: tokens[1].to_ascii_uppercase(),
            arguments: tokens[2..].to_vec(),
        });
    }

    Ok(ExplosionDefinition { name, events })
}

pub fn build_explosion_runtime_event(
    event: &ExplosionEvent,
) -> Result<ExplosionRuntimeEvent, NexError> {
    let mut runtime = ExplosionRuntimeEvent {
        time_ms: event.time_ms,
        command_type: explosion_command_type_for_name(&event.command),
        ..ExplosionRuntimeEvent::default()
    };
    let args = &event.arguments;

    match runtime.command_type {
        ExplosionCommandType::Nop
        | ExplosionCommandType::DynaOn
        | ExplosionCommandType::DynaOff
        | ExplosionCommandType::ApplyDamage => {}
        ExplosionCommandType::Create => {
            if args.len() < 4 {
                return Err(NexError::InvalidRuntimeCommand {
                    command: event.command.clone(),
                });
            }
            runtime.repeat_count = parse_u32_base0(&args[0]).unwrap_or(0);
            if runtime.repeat_count == 0 {
                runtime.repeat_count = 1;
            }
            runtime.chance = parse_f32(&args[1]).unwrap_or(0.0);
            if runtime.chance <= 0.0 {
                runtime.chance = 1.0;
            }
            runtime.timer_ms = parse_u32_base0(&args[2]).unwrap_or(0);
            runtime.template_name = args[3].clone();
            if let Some(distance) = args.get(4) {
                runtime.distance = parse_scalar_token(distance).ok_or_else(|| {
                    NexError::InvalidRuntimeCommand {
                        command: event.command.clone(),
                    }
                })?;
            }
            for index in 0..runtime.offset.len() {
                if let Some(offset) = args.get(5 + index) {
                    runtime.offset[index] = parse_scalar_token(offset).ok_or_else(|| {
                        NexError::InvalidRuntimeCommand {
                            command: event.command.clone(),
                        }
                    })?;
                }
            }
        }
        ExplosionCommandType::DynaIntensity
        | ExplosionCommandType::DynaRadius
        | ExplosionCommandType::ModelAlpha
        | ExplosionCommandType::ModelScale => {
            if args.len() < 2 {
                return Err(NexError::InvalidRuntimeCommand {
                    command: event.command.clone(),
                });
            }
            runtime.tween_mode = explosion_tween_mode_for_name(&args[0]);
            if runtime.tween_mode == ExplosionTweenMode::Unknown {
                return Err(NexError::InvalidRuntimeCommand {
                    command: event.command.clone(),
                });
            }
        }
        ExplosionCommandType::DynaColor => {
            if args.len() < 4
                || explosion_tween_mode_for_name(&args[0]) == ExplosionTweenMode::Unknown
            {
                return Err(NexError::InvalidRuntimeCommand {
                    command: event.command.clone(),
                });
            }
            runtime.tween_mode = explosion_tween_mode_for_name(&args[0]);
        }
        ExplosionCommandType::DynaStyle => {
            if args
                .first()
                .and_then(|value| parse_u32_base0(value))
                .is_none_or(|style| style >= 0x18)
            {
                return Err(NexError::InvalidRuntimeCommand {
                    command: event.command.clone(),
                });
            }
        }
        ExplosionCommandType::DynaMaterial => {
            runtime.material_name =
                args.first()
                    .cloned()
                    .ok_or_else(|| NexError::InvalidRuntimeCommand {
                        command: event.command.clone(),
                    })?;
        }
        ExplosionCommandType::SetDamage => {
            if args.len() < 2 {
                return Err(NexError::InvalidRuntimeCommand {
                    command: event.command.clone(),
                });
            }
            runtime.min_damage = parse_u32_base0(&args[0]).unwrap_or(0);
            runtime.max_damage = parse_u32_base0(&args[1]).unwrap_or(runtime.min_damage);
            if runtime.max_damage < runtime.min_damage {
                runtime.max_damage = runtime.min_damage + 1;
            }
        }
        ExplosionCommandType::Wallmark => {}
        ExplosionCommandType::Unknown => {
            return Err(NexError::InvalidRuntimeCommand {
                command: event.command.clone(),
            });
        }
    }

    Ok(runtime)
}

pub fn explosion_command_type_for_name(command: &str) -> ExplosionCommandType {
    match command.to_ascii_uppercase().as_str() {
        "NOP" => ExplosionCommandType::Nop,
        "CREATE" => ExplosionCommandType::Create,
        "DYNAON" => ExplosionCommandType::DynaOn,
        "DYNAOFF" => ExplosionCommandType::DynaOff,
        "DYNAINTENSITY" => ExplosionCommandType::DynaIntensity,
        "DYNARADIUS" => ExplosionCommandType::DynaRadius,
        "DYNACOLOR" => ExplosionCommandType::DynaColor,
        "DYNASTYLE" => ExplosionCommandType::DynaStyle,
        "DYNAMATERIAL" => ExplosionCommandType::DynaMaterial,
        "SETDAMAGE" => ExplosionCommandType::SetDamage,
        "APPLYDAMAGE" => ExplosionCommandType::ApplyDamage,
        "MODELALPHA" => ExplosionCommandType::ModelAlpha,
        "MODELSCALE" => ExplosionCommandType::ModelScale,
        "WALLMARK" => ExplosionCommandType::Wallmark,
        _ => ExplosionCommandType::Unknown,
    }
}

pub fn explosion_tween_mode_for_name(mode: &str) -> ExplosionTweenMode {
    match mode.to_ascii_uppercase().as_str() {
        "INSTANT" => ExplosionTweenMode::Instant,
        "RAMP" => ExplosionTweenMode::Ramp,
        "GAUSS" => ExplosionTweenMode::Gauss,
        _ => ExplosionTweenMode::Unknown,
    }
}

fn parse_scalar_token(token: &str) -> Option<ExplosionScalarToken> {
    let (random, number) = if token.starts_with(['r', 'R']) {
        (true, &token[1..])
    } else {
        (false, token)
    };
    Some(ExplosionScalarToken {
        value: if number.is_empty() {
            0.0
        } else {
            parse_f32(number)?
        },
        random,
    })
}

fn strip_comment(line: &str) -> String {
    let mut cut = line.len();
    for marker in [";", "#", "//"] {
        if let Some(index) = line.find(marker) {
            cut = cut.min(index);
        }
    }
    line[..cut].trim().to_owned()
}

fn split_words(line: &str) -> Vec<String> {
    line.split_whitespace().map(ToOwned::to_owned).collect()
}

fn parse_u32_base0(value: &str) -> Option<u32> {
    let value = value.trim();
    if let Some(hex) = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
    {
        u32::from_str_radix(hex, 16).ok()
    } else {
        value.parse::<u32>().ok()
    }
}

fn parse_f32(value: &str) -> Option<f32> {
    value.parse::<f32>().ok()
}

fn base_name_without_extension(path: &str) -> String {
    let slash = path.rfind(['\\', '/']);
    let begin = slash.map_or(0, |slash| slash + 1);
    let dot = path.rfind('.');
    let end = dot.filter(|dot| *dot >= begin).unwrap_or(path.len());
    path[begin..end].to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_create_and_damage_events() {
        let definition = parse_nex(
            "boom.nex",
            b"
            0 CREATE 2 0.5 10 smoke r64 1 2 r3
            40 SETDAMAGE 5 3
            ",
        )
        .unwrap();
        let create = build_explosion_runtime_event(&definition.events[0]).unwrap();
        assert_eq!(create.command_type, ExplosionCommandType::Create);
        assert_eq!(create.template_name, "smoke");
        assert!(create.distance.random);
        let damage = build_explosion_runtime_event(&definition.events[1]).unwrap();
        assert_eq!(damage.max_damage, 6);
    }
}
