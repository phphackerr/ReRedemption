use std::collections::BTreeMap;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NuiDocument {
    pub name: Option<String>,
    pub position: [i32; 2],
    pub quads: Vec<NuiQuad>,
    pub elements: Vec<NuiElement>,
    pub attributes: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NuiQuad {
    pub material: Option<String>,
    pub position: [i32; 2],
    pub size: [i32; 2],
    pub flags: u32,
    pub attributes: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NuiElement {
    pub kind: String,
    pub name: Option<String>,
    pub position: [i32; 2],
    pub size: [i32; 2],
    pub flags: u32,
    pub attributes: BTreeMap<String, String>,
}

pub fn parse_nui(bytes: &[u8]) -> NuiDocument {
    let source = re_core::decode_game_text(bytes);
    let mut document = NuiDocument::default();

    for raw_line in source.lines() {
        let line = strip_comment(raw_line).trim();
        if line.is_empty() {
            continue;
        }
        let fields = split_fields(line);
        let Some(first) = fields.first() else {
            continue;
        };

        if first.eq_ignore_ascii_case("quad") {
            let attributes = parse_attributes(&fields[1..]);
            document.quads.push(NuiQuad {
                material: attribute(&attributes, "mat").map(str::to_owned),
                position: parse_pair_attribute(&attributes, "pos").unwrap_or([0, 0]),
                size: parse_pair_attribute(&attributes, "size").unwrap_or([0, 0]),
                flags: parse_u32_attribute(&attributes, "flags").unwrap_or(0),
                attributes,
            });
            continue;
        }

        if first.eq_ignore_ascii_case("element") {
            let Some(kind) = fields.get(1) else {
                continue;
            };
            let attributes = parse_attributes(&fields[2..]);
            document.elements.push(NuiElement {
                kind: kind.to_ascii_lowercase(),
                name: attribute(&attributes, "name").map(str::to_owned),
                position: parse_pair_attribute(&attributes, "pos").unwrap_or([0, 0]),
                size: parse_pair_attribute(&attributes, "size").unwrap_or([0, 0]),
                flags: parse_u32_attribute(&attributes, "flags").unwrap_or(0),
                attributes,
            });
            continue;
        }

        let attributes = parse_attributes(&fields);
        for (key, value) in attributes {
            match key.as_str() {
                "name" => document.name = Some(value.clone()),
                "pos" => {
                    if let Some(position) = parse_i32_pair(&value) {
                        document.position = position;
                    }
                }
                _ => {}
            }
            document.attributes.insert(key, value);
        }
    }

    document
}

fn strip_comment(line: &str) -> &str {
    let semicolon = line.find(';');
    let hash = line.find('#');
    let slash = line.find("//");
    let cut = [semicolon, hash, slash]
        .into_iter()
        .flatten()
        .min()
        .unwrap_or(line.len());
    &line[..cut]
}

fn split_fields(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut field = String::new();
    let mut quote = None;
    for ch in line.chars() {
        match quote {
            Some(active) if ch == active => quote = None,
            Some(_) => field.push(ch),
            None if ch == '"' || ch == '\'' => quote = Some(ch),
            None if ch.is_whitespace() => {
                if !field.is_empty() {
                    out.push(std::mem::take(&mut field));
                }
            }
            None => field.push(ch),
        }
    }
    if !field.is_empty() {
        out.push(field);
    }
    out
}

fn parse_attributes(fields: &[String]) -> BTreeMap<String, String> {
    fields
        .iter()
        .filter_map(|field| {
            let (key, value) = field.split_once('=')?;
            let key = key.trim().to_ascii_lowercase();
            (!key.is_empty()).then(|| (key, value.trim().to_owned()))
        })
        .collect()
}

fn attribute<'a>(attributes: &'a BTreeMap<String, String>, name: &str) -> Option<&'a str> {
    attributes.get(name).map(String::as_str)
}

fn parse_pair_attribute(attributes: &BTreeMap<String, String>, name: &str) -> Option<[i32; 2]> {
    parse_i32_pair(attribute(attributes, name)?)
}

fn parse_u32_attribute(attributes: &BTreeMap<String, String>, name: &str) -> Option<u32> {
    parse_u32_base0(attribute(attributes, name)?)
}

fn parse_i32_pair(value: &str) -> Option<[i32; 2]> {
    // Anything after the second number is left alone: some files end a pair with a comma.
    let mut numbers = value.split(',');
    Some([
        parse_i32_base0(numbers.next()?)?,
        parse_i32_base0(numbers.next()?)?,
    ])
}

fn parse_i32_base0(value: &str) -> Option<i32> {
    let value = value.trim();
    if let Some(hex) = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
    {
        i32::from_str_radix(hex, 16).ok()
    } else if let Some(hex) = value
        .strip_prefix("-0x")
        .or_else(|| value.strip_prefix("-0X"))
    {
        i32::from_str_radix(hex, 16).ok()?.checked_neg()
    } else {
        value.parse().ok()
    }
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
    fn parses_map_nui_layout() {
        let document = parse_nui(
            br#"
                ; Prague Old Town Map Pane
                name=mapPragueOT
                pos=0,0
                quad mat=mapPragueOT01.tga pos=0,224 size=256,256
                quad mat=mapPragueOT12.tga pos=512,0 size=128,32
                element textbox maxitems=1 name=mapLocations flags=0x02 textboxflags=0x03 pos=0,0 size=640,16
                element imagearray name=mapOldTownCenter size=16,16 flags=0x08 pos=364,216
                element imagearray name=mapPrinceRudolfsChambers size=16,16 flags=0x08 pos=89,412
                element button name=MapCloseButton pos=300,16 size=40,34 bitmap=closeButton depressed=closeButtonDep
            "#,
        );

        assert_eq!(document.name.as_deref(), Some("mapPragueOT"));
        assert_eq!(document.position, [0, 0]);
        assert_eq!(document.quads.len(), 2);
        assert_eq!(
            document.quads[0].material.as_deref(),
            Some("mapPragueOT01.tga")
        );
        assert_eq!(document.quads[0].position, [0, 224]);
        assert_eq!(document.quads[0].size, [256, 256]);

        let textbox = &document.elements[0];
        assert_eq!(textbox.kind, "textbox");
        assert_eq!(textbox.name.as_deref(), Some("mapLocations"));
        assert_eq!(textbox.size, [640, 16]);
        assert_eq!(textbox.flags, 0x02);
        assert_eq!(
            textbox.attributes.get("textboxflags").map(String::as_str),
            Some("0x03")
        );

        let marker = &document.elements[1];
        assert_eq!(marker.kind, "imagearray");
        assert_eq!(marker.name.as_deref(), Some("mapOldTownCenter"));
        assert_eq!(marker.position, [364, 216]);
        assert_eq!(marker.size, [16, 16]);
        assert_eq!(marker.flags, 0x08);

        let close = &document.elements[3];
        assert_eq!(close.kind, "button");
        assert_eq!(close.name.as_deref(), Some("MapCloseButton"));
        assert_eq!(close.position, [300, 16]);
        assert_eq!(close.size, [40, 34]);
        assert_eq!(
            close.attributes.get("bitmap").map(String::as_str),
            Some("closeButton")
        );
        assert_eq!(
            close.attributes.get("depressed").map(String::as_str),
            Some("closeButtonDep")
        );
    }

    #[test]
    fn preserves_unknown_attributes_and_parses_signed_positions() {
        let document =
            parse_nui(b"element image name='Marker Name' pos=-16,0 size=16,16 custom=0x55\n");
        let element = &document.elements[0];
        assert_eq!(element.name.as_deref(), Some("Marker Name"));
        assert_eq!(element.position, [-16, 0]);
        assert_eq!(
            element.attributes.get("custom").map(String::as_str),
            Some("0x55")
        );
    }

    #[test]
    fn a_comma_after_a_pair_does_no_harm() {
        let document =
            parse_nui(b"element textbox name=bsValue pos=224,317 size=53,15, maxItems=1\n");
        assert_eq!(document.elements[0].size, [53, 15]);
        assert_eq!(document.elements[0].position, [224, 317]);
    }
}
