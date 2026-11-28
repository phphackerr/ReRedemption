use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum NpdError {
    #[error("emitter declaration needs a type and name")]
    InvalidEmitterDeclaration,
    #[error("parameter line needs a keyword and value")]
    InvalidParameter,
    #[error("end without an open emitter")]
    UnexpectedEnd,
    #[error("file ended inside emitter {name}")]
    UnclosedEmitter { name: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u32)]
pub enum ParticleEmitterType {
    None = 0x00,
    Gas = 0x01,
    Fire = 0x02,
    Liquid = 0x03,
    Flame = 0x04,
    Trail = 0x05,
    Rain = 0x06,
    Sparks = 0x07,
    Shock = 0x08,
    Beam = 0x09,
    Magic = 0x0a,
    Ring = 0x0b,
    Pad = 0x0c,
    Spurt = 0x0d,
    Object = 0x0e,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParticleParameter {
    pub keyword: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParticleEmitter {
    pub type_name: String,
    pub emitter_type: ParticleEmitterType,
    pub name: String,
    pub parameters: Vec<ParticleParameter>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParticleDefinitionTable {
    pub name: String,
    pub emitters: Vec<ParticleEmitter>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParticleDefinitionRuntimeTable {
    pub name: String,
    pub emitters: Vec<ParticleEmitterRuntime>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParticleRuntimeParameter {
    pub keyword: String,
    pub raw_value: String,
    pub value: ParticleParameterValue,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ParticleParameterValue {
    Integer(u32),
    Scalar(f32),
    Vector3([f32; 3]),
    Text(String),
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ParticleEmitterRuntime {
    pub emitter_type: ParticleEmitterType,
    pub type_name: String,
    pub name: String,
    pub material_name: String,
    pub template_name: String,
    pub flags: u32,
    pub max_particles: u32,
    pub live_particle_stride: u32,
    pub estimated_live_storage_bytes: u32,
    pub birthrate_ms: f32,
    pub min_birthrate_ms: f32,
    pub max_birthrate_ms: f32,
    pub lifetime_ms: f32,
    pub start_size: f32,
    pub min_start_size: f32,
    pub max_start_size: f32,
    pub end_size: f32,
    pub count: u32,
    pub start_color_argb: u32,
    pub start_color_min_argb: u32,
    pub start_color_max_argb: u32,
    pub end_color_argb: u32,
    pub end_color_max_argb: u32,
    pub max_end_color_argb: u32,
    pub has_material: bool,
    pub has_template: bool,
    pub has_flags: bool,
    pub has_max_particles: bool,
    pub has_birthrate: bool,
    pub has_min_birthrate: bool,
    pub has_max_birthrate: bool,
    pub has_lifetime: bool,
    pub has_start_size: bool,
    pub has_min_start_size: bool,
    pub has_max_start_size: bool,
    pub has_end_size: bool,
    pub has_count: bool,
    pub has_start_color: bool,
    pub has_start_color_min: bool,
    pub has_start_color_max: bool,
    pub has_end_color: bool,
    pub has_end_color_max: bool,
    pub has_max_end_color: bool,
    pub parsed_parameters: Vec<ParticleRuntimeParameter>,
    pub untyped_parameters: Vec<ParticleParameter>,
}

impl Default for ParticleEmitterType {
    fn default() -> Self {
        Self::None
    }
}

pub fn parse_npd(
    name: impl Into<String>,
    bytes: &[u8],
) -> Result<ParticleDefinitionTable, NpdError> {
    let name = without_extension(&name.into());
    let text = re_core::decode_game_text(bytes);
    let mut emitters = Vec::new();
    let mut current: Option<ParticleEmitter> = None;

    for raw_line in text.lines() {
        let line = strip_comment(raw_line);
        if line.is_empty() {
            continue;
        }

        let tokens = split_words(&line);
        if tokens.is_empty() {
            continue;
        }

        let keyword = tokens[0].to_ascii_lowercase();
        if keyword == "end" {
            if tokens.len() != 1 {
                return Err(NpdError::UnexpectedEnd);
            }
            let Some(emitter) = current.take() else {
                return Err(NpdError::UnexpectedEnd);
            };
            emitters.push(emitter);
            continue;
        }

        let emitter_type = particle_emitter_type_for_keyword(&keyword);
        if emitter_type != ParticleEmitterType::None {
            if current.is_some() || tokens.len() != 2 {
                return Err(NpdError::InvalidEmitterDeclaration);
            }
            current = Some(ParticleEmitter {
                type_name: keyword,
                emitter_type,
                name: tokens[1].clone(),
                parameters: Vec::new(),
            });
            continue;
        }

        if tokens.len() != 2 {
            return Err(NpdError::InvalidParameter);
        }
        let Some(emitter) = current.as_mut() else {
            return Err(NpdError::InvalidParameter);
        };
        emitter.parameters.push(ParticleParameter {
            keyword,
            value: tokens[1].clone(),
        });
    }

    if let Some(emitter) = current {
        return Err(NpdError::UnclosedEmitter { name: emitter.name });
    }

    Ok(ParticleDefinitionTable { name, emitters })
}

pub fn build_particle_definition_runtime_table(
    table: &ParticleDefinitionTable,
) -> ParticleDefinitionRuntimeTable {
    ParticleDefinitionRuntimeTable {
        name: table.name.clone(),
        emitters: table
            .emitters
            .iter()
            .map(build_particle_emitter_runtime)
            .collect(),
    }
}

pub fn build_particle_emitter_runtime(emitter: &ParticleEmitter) -> ParticleEmitterRuntime {
    let mut runtime = ParticleEmitterRuntime {
        emitter_type: emitter.emitter_type,
        type_name: emitter.type_name.clone(),
        name: emitter.name.clone(),
        live_particle_stride: particle_live_record_stride(emitter.emitter_type),
        ..ParticleEmitterRuntime::default()
    };

    for parameter in &emitter.parameters {
        runtime
            .parsed_parameters
            .push(decode_particle_runtime_parameter(parameter));
        match parameter.keyword.to_ascii_lowercase().as_str() {
            "material" => {
                runtime.material_name = parameter.value.clone();
                runtime.has_material = true;
            }
            "template" => {
                runtime.template_name = parameter.value.clone();
                runtime.has_template = true;
            }
            "flags" => {
                runtime.flags = parse_u32_base0(&parameter.value);
                runtime.has_flags = true;
            }
            "maxparticles" => {
                runtime.max_particles = parse_u32_base0(&parameter.value);
                runtime.has_max_particles = true;
            }
            "birthrate" => {
                runtime.birthrate_ms = parse_f32_prefix(&parameter.value);
                runtime.has_birthrate = true;
            }
            "minbirthrate" => {
                runtime.min_birthrate_ms = parse_f32_prefix(&parameter.value);
                runtime.has_min_birthrate = true;
            }
            "maxbirthrate" => {
                runtime.max_birthrate_ms = parse_f32_prefix(&parameter.value);
                runtime.has_max_birthrate = true;
            }
            "lifetime" | "lifespan" => {
                runtime.lifetime_ms = parse_f32_prefix(&parameter.value);
                runtime.has_lifetime = true;
            }
            "startsize" => {
                runtime.start_size = parse_f32_prefix(&parameter.value);
                runtime.has_start_size = true;
            }
            "minstartsize" => {
                runtime.min_start_size = parse_f32_prefix(&parameter.value);
                runtime.has_min_start_size = true;
            }
            "maxstartsize" => {
                runtime.max_start_size = parse_f32_prefix(&parameter.value);
                runtime.has_max_start_size = true;
            }
            "endsize" => {
                runtime.end_size = parse_f32_prefix(&parameter.value);
                runtime.has_end_size = true;
            }
            "count" => {
                runtime.count = parse_u32_base0(&parameter.value);
                runtime.has_count = true;
            }
            "startcolor" => {
                runtime.start_color_argb = parse_u32_base0(&parameter.value);
                runtime.has_start_color = true;
            }
            "startcolormin" => {
                runtime.start_color_min_argb = parse_u32_base0(&parameter.value);
                runtime.has_start_color_min = true;
            }
            "startcolormax" => {
                runtime.start_color_max_argb = parse_u32_base0(&parameter.value);
                runtime.has_start_color_max = true;
            }
            "endcolor" => {
                runtime.end_color_argb = parse_u32_base0(&parameter.value);
                runtime.has_end_color = true;
            }
            "endcolormax" => {
                runtime.end_color_max_argb = parse_u32_base0(&parameter.value);
                runtime.has_end_color_max = true;
            }
            "maxendcolor" => {
                runtime.max_end_color_argb = parse_u32_base0(&parameter.value);
                runtime.has_max_end_color = true;
            }
            _ => runtime.untyped_parameters.push(parameter.clone()),
        }
    }

    if runtime.live_particle_stride != 0 && runtime.max_particles != 0 {
        runtime.estimated_live_storage_bytes = runtime
            .live_particle_stride
            .saturating_mul(runtime.max_particles);
    }
    runtime
}

fn decode_particle_runtime_parameter(parameter: &ParticleParameter) -> ParticleRuntimeParameter {
    ParticleRuntimeParameter {
        keyword: parameter.keyword.clone(),
        raw_value: parameter.value.clone(),
        value: parse_vector3(&parameter.value)
            .map(ParticleParameterValue::Vector3)
            .unwrap_or_else(|| {
                if integer_like_parameter(&parameter.keyword) {
                    ParticleParameterValue::Integer(parse_u32_base0(&parameter.value))
                } else if let Some(value) = parse_f32_full(&parameter.value) {
                    ParticleParameterValue::Scalar(value)
                } else {
                    ParticleParameterValue::Text(parameter.value.clone())
                }
            }),
    }
}

pub fn particle_emitter_type_for_keyword(keyword: &str) -> ParticleEmitterType {
    match keyword.to_ascii_lowercase().as_str() {
        "gas" => ParticleEmitterType::Gas,
        "fire" => ParticleEmitterType::Fire,
        "liquid" => ParticleEmitterType::Liquid,
        "flame" => ParticleEmitterType::Flame,
        "trail" => ParticleEmitterType::Trail,
        "rain" => ParticleEmitterType::Rain,
        "sparks" => ParticleEmitterType::Sparks,
        "shock" => ParticleEmitterType::Shock,
        "beam" => ParticleEmitterType::Beam,
        "magic" => ParticleEmitterType::Magic,
        "ring" => ParticleEmitterType::Ring,
        "pad" => ParticleEmitterType::Pad,
        "spurt" => ParticleEmitterType::Spurt,
        "object" => ParticleEmitterType::Object,
        _ => ParticleEmitterType::None,
    }
}

pub fn particle_live_record_stride(emitter_type: ParticleEmitterType) -> u32 {
    match emitter_type {
        ParticleEmitterType::Gas => 0x28,
        ParticleEmitterType::Fire | ParticleEmitterType::Flame => 0x30,
        ParticleEmitterType::Liquid => 0x34,
        ParticleEmitterType::Trail | ParticleEmitterType::Rain | ParticleEmitterType::Magic => 0x44,
        ParticleEmitterType::Sparks => 0x24,
        ParticleEmitterType::Shock | ParticleEmitterType::Pad => 0x3c,
        ParticleEmitterType::Beam => 0x40,
        ParticleEmitterType::Spurt => 0x20,
        ParticleEmitterType::Ring | ParticleEmitterType::Object | ParticleEmitterType::None => 0,
    }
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

fn without_extension(path: &str) -> String {
    let slash = path.rfind(['\\', '/']);
    let dot = path.rfind('.');
    if dot.is_none() || slash.is_some_and(|slash| dot.unwrap() < slash) {
        return path.to_owned();
    }
    path[..dot.unwrap()].to_owned()
}

fn parse_u32_base0(value: &str) -> u32 {
    let value = value.trim();
    if let Some(hex) = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
    {
        u32::from_str_radix(hex, 16).unwrap_or(0)
    } else {
        value
            .parse::<i32>()
            .map(|value| value as u32)
            .or_else(|_| value.parse::<u32>())
            .unwrap_or(0)
    }
}

fn parse_f32_prefix(value: &str) -> f32 {
    let mut end = 0usize;
    for (index, ch) in value.char_indices() {
        let allowed = ch.is_ascii_digit() || matches!(ch, '+' | '-' | '.' | 'e' | 'E');
        if !allowed {
            break;
        }
        end = index + ch.len_utf8();
    }
    value[..end].parse::<f32>().unwrap_or(0.0)
}

fn parse_f32_full(value: &str) -> Option<f32> {
    value.trim().parse::<f32>().ok()
}

fn parse_vector3(value: &str) -> Option<[f32; 3]> {
    let mut text = value.trim().to_owned();
    if !(text.starts_with('(') && text.ends_with(')')) {
        return None;
    }
    text = text
        .trim_start_matches('(')
        .trim_end_matches(')')
        .replace(',', " ");
    let values = text
        .split_whitespace()
        .map(str::parse::<f32>)
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    (values.len() == 3).then_some([values[0], values[1], values[2]])
}

fn integer_like_parameter(keyword: &str) -> bool {
    matches!(
        keyword.to_ascii_lowercase().as_str(),
        "flags"
            | "maxparticles"
            | "count"
            | "startcolor"
            | "startcolormin"
            | "startcolormax"
            | "endcolor"
            | "endcolormax"
            | "maxendcolor"
            | "emitshape"
            | "numsegs"
            | "numgroups"
            | "mingroup"
            | "maxgroup"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_emitters_and_runtime_fields() {
        let table = parse_npd(
            "game.npd",
            b"
            gas smoke
              material smoke01
              maxparticles 0x10
              birthrate 50.0
              lifespan 2500
              minbirthrate 25
              maxbirthrate 75
              startsize 2.5
              maxstartsize 4.5
              endsize 8
              startcolor 0xff112233
              startcolormax 0xff445566
              endcolor 0x00112233
              count 12
              velocity (0.0,400.0,-10.0)
            end
            ",
        )
        .unwrap();
        assert_eq!(table.emitters.len(), 1);
        let runtime = build_particle_emitter_runtime(&table.emitters[0]);
        assert_eq!(runtime.emitter_type, ParticleEmitterType::Gas);
        assert_eq!(runtime.max_particles, 16);
        assert_eq!(runtime.estimated_live_storage_bytes, 16 * 0x28);
        assert_eq!(runtime.birthrate_ms, 50.0);
        assert_eq!(runtime.min_birthrate_ms, 25.0);
        assert_eq!(runtime.max_birthrate_ms, 75.0);
        assert_eq!(runtime.lifetime_ms, 2500.0);
        assert_eq!(runtime.start_size, 2.5);
        assert_eq!(runtime.max_start_size, 4.5);
        assert_eq!(runtime.end_size, 8.0);
        assert_eq!(runtime.start_color_argb, 0xff112233);
        assert_eq!(runtime.start_color_max_argb, 0xff445566);
        assert_eq!(runtime.end_color_argb, 0x00112233);
        assert_eq!(runtime.count, 12);
        assert!(runtime.has_lifetime);
        assert_eq!(
            runtime
                .parsed_parameters
                .iter()
                .find(|parameter| parameter.keyword == "velocity")
                .map(|parameter| &parameter.value),
            Some(&ParticleParameterValue::Vector3([0.0, 400.0, -10.0]))
        );
        let runtime_table = build_particle_definition_runtime_table(&table);
        assert_eq!(runtime_table.name, "game");
        assert_eq!(runtime_table.emitters.len(), 1);
    }

    #[test]
    fn signed_decimal_integer_fields_preserve_twos_complement() {
        let table = parse_npd(
            "game.npd",
            b"
            shock infinite
              count -1
            end
            ",
        )
        .unwrap();
        let runtime = build_particle_emitter_runtime(&table.emitters[0]);

        assert_eq!(runtime.count, u32::MAX);
        assert_eq!(
            runtime
                .parsed_parameters
                .iter()
                .find(|parameter| parameter.keyword == "count")
                .map(|parameter| &parameter.value),
            Some(&ParticleParameterValue::Integer(u32::MAX))
        );
    }
}
