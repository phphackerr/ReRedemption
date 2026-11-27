use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum NamError {
    #[error("pass command needs an index and texture")]
    InvalidPass,
    #[error("slide command needs pass index and vector")]
    InvalidSlide,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NamPassTextureKind {
    Bitmap,
    Lightmap,
    LightAdd,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NamCommand {
    pub keyword: String,
    pub args: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NamPass {
    pub pass_index: u32,
    pub texture_name: String,
    pub texture_kind: NamPassTextureKind,
    pub blend_mode: Option<String>,
    pub no_mip: bool,
    pub options: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NamSlide {
    pub pass_index: u32,
    pub du: f32,
    pub dv: f32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct NamMaterial {
    pub commands: Vec<NamCommand>,
    pub textures: Vec<String>,
    pub glow_maps: Vec<String>,
    pub detail_maps: Vec<String>,
    pub passes: Vec<NamPass>,
    pub slides: Vec<NamSlide>,
    pub num_frames: u32,
    pub page_flip_ms: u32,
    pub glow_ramp: u32,
    pub flicker: u32,
    pub specular: bool,
    pub masked: bool,
    pub fully_lit: bool,
    pub add_blend: bool,
    pub sub_blend: bool,
    pub alpha_test: bool,
    pub two_sided: bool,
}

pub fn parse_nam(text: &str) -> Result<NamMaterial, NamError> {
    let mut material = NamMaterial::default();
    for raw_line in text.lines() {
        let line = strip_comment(raw_line).trim().to_owned();
        if line.is_empty() {
            continue;
        }

        let words = split_words(&line);
        if words.is_empty() {
            continue;
        }

        let keyword = words[0].to_ascii_lowercase();
        let args = words[1..].to_vec();
        let command = NamCommand {
            keyword: keyword.clone(),
            args,
        };
        apply_command(&mut material, &command)?;
        material.commands.push(command);
    }
    Ok(material)
}

fn apply_command(material: &mut NamMaterial, command: &NamCommand) -> Result<(), NamError> {
    match command.keyword.as_str() {
        "texture" => {
            if let Some(texture) = command.args.first() {
                material.textures.push(texture.clone());
            }
        }
        "glow" => {
            if let Some(texture) = command.args.first() {
                material.glow_maps.push(texture.clone());
            }
        }
        "detail" => {
            if let Some(texture) = command.args.first() {
                material.detail_maps.push(texture.clone());
            }
        }
        "numframes" => material.num_frames = parse_u32(command.args.first()),
        "pageflip" => material.page_flip_ms = parse_u32(command.args.first()),
        "glowramp" => material.glow_ramp = parse_u32(command.args.first()),
        "flicker" => material.flicker = parse_u32(command.args.first()),
        "specular" => material.specular = true,
        "masked" => material.masked = true,
        "fullylit" => material.fully_lit = true,
        "addblend" => material.add_blend = true,
        "subblend" => material.sub_blend = true,
        "alphatest" => material.alpha_test = true,
        "twosided" | "two_sided" => material.two_sided = true,
        "pass" => {
            let pass = parse_pass(&command.args)?;
            if pass.texture_kind == NamPassTextureKind::Bitmap && has_extension(&pass.texture_name)
            {
                material.textures.push(pass.texture_name.clone());
            }
            material.passes.push(pass);
        }
        "slide" => material.slides.push(parse_slide(&command.args)?),
        _ => {}
    }
    Ok(())
}

fn parse_pass(args: &[String]) -> Result<NamPass, NamError> {
    if args.len() < 2 {
        return Err(NamError::InvalidPass);
    }

    let pass_index = parse_u32(args.first());
    let mut texture_index = None;
    let mut no_mip = false;
    let mut options = Vec::new();

    let mut index = 1usize;
    while index < args.len() {
        let lower = args[index].to_ascii_lowercase();
        if lower == "nomip" {
            no_mip = true;
            options.push(args[index].clone());
            index += 1;
            continue;
        }
        if lower == "texture" && index + 1 < args.len() {
            options.push(args[index].clone());
            index += 1;
        }
        texture_index = Some(index);
        break;
    }

    let texture_index = texture_index.ok_or(NamError::InvalidPass)?;
    let texture_name = args[texture_index].clone();
    let mut blend_mode = None;
    for option in &args[texture_index + 1..] {
        let lower = option.to_ascii_lowercase();
        options.push(option.clone());
        if lower == "nomip" {
            no_mip = true;
        } else if blend_mode.is_none() {
            blend_mode = Some(option.clone());
        }
    }

    Ok(NamPass {
        pass_index,
        texture_kind: texture_kind_for_name(&texture_name),
        texture_name,
        blend_mode,
        no_mip,
        options,
    })
}

fn parse_slide(args: &[String]) -> Result<NamSlide, NamError> {
    if args.len() < 2 {
        return Err(NamError::InvalidSlide);
    }

    let pass_index = parse_u32(args.first());
    let mut vector_text = args[1..].join(" ");
    for ch in ['(', ')', ','] {
        vector_text = vector_text.replace(ch, " ");
    }
    let mut parts = vector_text.split_whitespace();
    let du = parts
        .next()
        .and_then(|part| part.parse::<f32>().ok())
        .ok_or(NamError::InvalidSlide)?;
    let dv = parts
        .next()
        .and_then(|part| part.parse::<f32>().ok())
        .ok_or(NamError::InvalidSlide)?;
    Ok(NamSlide { pass_index, du, dv })
}

fn texture_kind_for_name(texture: &str) -> NamPassTextureKind {
    match texture.to_ascii_lowercase().as_str() {
        "$lightmap" => NamPassTextureKind::Lightmap,
        "$lightadd" => NamPassTextureKind::LightAdd,
        _ => NamPassTextureKind::Bitmap,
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

fn split_words(line: &str) -> Vec<String> {
    line.split_whitespace().map(ToOwned::to_owned).collect()
}

fn parse_u32(token: Option<&String>) -> u32 {
    token
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(0)
}

fn has_extension(path: &str) -> bool {
    let slash = path.rfind(['\\', '/']);
    let dot = path.rfind('.');
    dot.is_some_and(|dot| slash.is_none_or(|slash| dot > slash))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_lightmap_pass_and_flags() {
        let material = parse_nam(
            r#"
            texture wall01.tga
            masked
            pass 0 texture $lightmap add
            slide 0 (0.25, -0.5)
            numframes 3
            pageflip 50
            "#,
        )
        .unwrap();

        assert!(material.masked);
        assert_eq!(material.textures, vec!["wall01.tga"]);
        assert_eq!(
            material.passes[0].texture_kind,
            NamPassTextureKind::Lightmap
        );
        assert_eq!(material.passes[0].blend_mode.as_deref(), Some("add"));
        assert_eq!(material.slides[0].du, 0.25);
        assert_eq!(material.slides[0].dv, -0.5);
        assert_eq!(material.num_frames, 3);
        assert_eq!(material.page_flip_ms, 50);
    }

    #[test]
    fn parses_material_light_style_controls() {
        let material =
            parse_nam("texture sign.tga\nglow sign_glow.tga\nglowramp 4\nflicker 7\n").unwrap();

        assert_eq!(material.glow_maps, vec!["sign_glow.tga"]);
        assert_eq!(material.glow_ramp, 4);
        assert_eq!(material.flicker, 7);
    }
}
