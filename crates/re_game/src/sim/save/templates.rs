//! Records of things new to a save, as their templates make them.
use re_formats::{NotModifier, NotTemplateFile};
use re_save::Name;
use re_save::thing::{Item, ItemExtra, ItemModifier, Movement, Render, Script, Thing, ThingData};

/// The words of what a falling or flying thing keeps of its motion.
const FALL_WORDS: usize = 18;

/// Makes the record of a thing the way its template makes the thing.
pub(super) fn make_thing(files: &[NotTemplateFile], kind: u32, guid: u32, template: &str) -> Thing {
    let template = template.to_ascii_lowercase();
    let mut thing = Thing::new(kind, guid, &template);
    let Some(modifiers) = re_formats::find_not_template(files, &template)
        .and_then(|found| re_formats::flatten_not_template_modifiers(files, found).ok())
    else {
        return thing;
    };
    thing.description = Name::default();
    // It has not been placed anywhere yet.
    thing.flags = 0;
    thing.previous_transform = [0.0; 12];
    thing.physics_flags = 0;
    thing.shape = [0; 40];
    thing.movement = Movement::Still;
    let mut fall = [0u32; FALL_WORDS];
    fall[8] = 1f32.to_bits();
    fall[14] = 200f32.to_bits();
    for modifier in &modifiers {
        apply_to_thing(&mut thing, &mut fall, modifier);
    }
    if let Movement::Fall(bytes) = &mut thing.movement {
        for (bytes, word) in bytes.chunks_exact_mut(4).zip(fall) {
            bytes.copy_from_slice(&word.to_le_bytes());
        }
    }
    if let ThingData::Trigger { treasure_class, .. } = &mut thing.data {
        let given = modifiers.iter().rev().find(|m| m.modifier_type == 0x5c);
        *treasure_class = given.map_or(0, |modifier| words(modifier)[0]);
    }
    if let ThingData::Item(item) = &mut thing.data {
        // An item lies nowhere until it is put in an inventory.
        item.grid = [u32::MAX; 2];
        for modifier in &modifiers {
            apply_to_item(item, modifier);
        }
        // The scripts of items are constructed with nothing. They are numbered when saved.
        let script = modifiers.iter().rev().find(|m| m.modifier_type == 0x0b);
        thing.script = script
            .map(name)
            .filter(|class| !class.is_empty())
            .map(|class_name| Script {
                class_name,
                guid: 0,
                flags: 0,
                variables: Vec::new(),
                data: Vec::new(),
            });
    }
    thing
}

fn words(modifier: &NotModifier) -> [u32; 3] {
    std::array::from_fn(|n| {
        let bytes = &modifier.payload[n * 4..n * 4 + 4];
        u32::from_le_bytes(bytes.try_into().expect("four bytes"))
    })
}

fn name(modifier: &NotModifier) -> Name {
    Name::new(modifier.payload_string.trim_end_matches('\0'))
}

fn apply_to_thing(thing: &mut Thing, fall: &mut [u32; FALL_WORDS], modifier: &NotModifier) {
    let vector = words(modifier);
    let value = vector[0];
    let not_negative = f32::from_bits(value) >= 0.;
    let mut shape = |word: usize, value: u32| {
        thing.shape[word * 4..word * 4 + 4].copy_from_slice(&value.to_le_bytes());
    };
    match modifier.modifier_type {
        0x04 => {
            thing.render = Render::Model {
                flags: 0,
                skin: None,
                model: name(modifier),
                animation: None,
            }
        }
        0x06 => {
            let motion = modifier.payload_string.to_ascii_lowercase();
            thing.motion = Some(Name::new(motion.trim_end_matches('\0')));
        }
        0x07 => thing.flags = value,
        0x08 => thing.physics_flags = value,
        0x0a => {
            if let Render::Model { flags, .. } = &mut thing.render {
                *flags = value;
            }
        }
        0x0c if value < 4 => shape(0, value),
        0x0d if not_negative => shape(1, value),
        0x0e if not_negative => shape(3, value),
        0xea => shape(2, if not_negative { value } else { 0 }),
        0x4e => {
            thing.movement = match value {
                1 => Movement::Reset,
                2 => Movement::Path(Box::new([0; 144])),
                3 => Movement::Fall(Box::new([0; 72])),
                _ => Movement::Still,
            }
        }
        0x52 => thing.description = name(modifier),
        0x57 => fall[0] = value,
        0x58 => fall[1..4].copy_from_slice(&vector),
        0x59 => fall[4..7].copy_from_slice(&vector),
        0xe8 => fall[8] = value,
        0xf3 => fall[14] = value,
        _ => {}
    }
}

fn apply_to_item(item: &mut Item, modifier: &NotModifier) {
    let value = words(modifier)[0];
    match modifier.modifier_type {
        0x15 => item.flags = value,
        0x16 => item.charges = value as i32,
        0x17 => item.field_21c = value,
        0x5a => item.value = value,
        0x78 => item.sell_mask = value,
        // The last thing the template gives comes first.
        id @ 0xa6..=0xcd => match (id - 0xa6) % 4 {
            0 => item.modifiers.insert(
                0,
                ItemModifier {
                    name: name(modifier),
                    values: [u32::MAX, 0, 0, 0],
                },
            ),
            field => {
                if let Some(effect) = item.modifiers.first_mut() {
                    effect.values[field as usize - 1] = value;
                }
            }
        },
        id @ 0xce..=0xe1 if id % 2 == 0 => item.effects.insert(0, [value, 0]),
        0xcf..=0xe1 => {
            if let Some(needed) = item.effects.first_mut() {
                needed[1] = value;
            }
        }
        id => match &mut item.extra {
            ItemExtra::Weapon { attacks, .. } => apply_to_weapon(attacks, id, value),
            ItemExtra::Ammo(words) if id == 0x50 => words[1] = value,
            _ => {}
        },
    }
}

/// What each way to attack with the weapon has loaded. A weapon has a second way once its
/// template says anything of it.
fn apply_to_weapon(attacks: &mut Vec<u32>, id: u32, value: u32) {
    const LOADED: u32 = 20;
    if attacks.is_empty() {
        attacks.push(LOADED);
    }
    let of_second = matches!(
        id,
        0x2c | 0x2e | 0x84 | 0x86 | 0x9f | 0xa1..=0xa5 | 0xe2 | 0xe4 | 0xed | 0xef
    );
    if of_second && attacks.len() == 1 {
        attacks.push(LOADED);
    }
    match id {
        0xa0 => attacks[0] = value,
        0xa1 => attacks[1] = value,
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saved_things(saves: &std::path::Path) -> Vec<Thing> {
        let mut things = Vec::new();
        for slot in std::fs::read_dir(saves).unwrap() {
            for file in std::fs::read_dir(slot.unwrap().path()).unwrap() {
                let path = file.unwrap().path();
                let bytes = std::fs::read(&path).unwrap();
                match path.extension().and_then(|e| e.to_str()) {
                    Some("nsg") => {
                        let campaign = re_save::parse_nsg(&bytes).unwrap();
                        things.extend(campaign.campaign().party.clone());
                    }
                    Some("nsw") => {
                        things.extend(re_save::World::parse(&bytes).unwrap().things);
                    }
                    _ => {}
                }
            }
        }
        things
    }

    /// Puts into the record a template made what play changes of an item.
    fn played(mut made: Thing, theirs: &Thing) -> Thing {
        made.guid = theirs.guid;
        made.location = theirs.location;
        made.layer = theirs.layer;
        made.sector = theirs.sector;
        made.scene_index = theirs.scene_index;
        made.transform = theirs.transform;
        made.previous_transform = theirs.previous_transform;
        made.flags = theirs.flags;
        made.physics_flags = theirs.physics_flags;
        // Words the game leaves as they were in memory.
        made.shape[16..].copy_from_slice(&theirs.shape[16..]);
        if let (Render::Model { flags, .. }, Render::Model { flags: now, .. }) =
            (&mut made.render, &theirs.render)
        {
            const HIDDEN: u32 = 0x20;
            *flags |= now & HIDDEN;
        }
        let (ThingData::Item(item), Some(now)) = (&mut made.data, theirs.item()) else {
            panic!("{} is not an item", theirs.template.text());
        };
        const PLAYED_FLAGS: u32 = 0x20_0002;
        item.flags = item.flags & !PLAYED_FLAGS | now.flags & PLAYED_FLAGS;
        item.charges = now.charges;
        item.slot = now.slot;
        item.grid = now.grid;
        for (effect, now) in item.modifiers.iter_mut().zip(&now.modifiers) {
            effect.values[3] = now.values[3];
        }
        if let (
            ItemExtra::Weapon { attacks, selected },
            ItemExtra::Weapon {
                attacks: now,
                selected: chosen,
            },
        ) = (&mut item.extra, &now.extra)
        {
            *selected = *chosen;
            if attacks.len() == now.len() {
                attacks.clone_from(now);
            }
        }
        made
    }

    #[test]
    #[ignore = "GAME_DATA with the game's own SP saves"]
    fn items_come_out_as_the_game_saves_them() {
        let root = std::path::PathBuf::from(std::env::var("GAME_DATA").unwrap());
        let mut provider = crate::AssetProvider::default();
        re_assets::mount_default_game_data(&mut provider, &root).unwrap();
        let files = re_scene::templates::load_default_template_files(&provider).unwrap();
        let things = saved_things(&root.join("SaveGames"));
        let items: Vec<&Thing> = things
            .iter()
            .filter(|thing| thing.layer == -1 || thing.actor().is_some())
            .flat_map(|thing| {
                let held = thing.actor().into_iter().flat_map(|actor| {
                    actor
                        .inventory
                        .iter()
                        .chain(&actor.unarmed)
                        .chain(&actor.worn)
                });
                held.chain([thing])
            })
            .filter(|thing| thing.item().is_some() && thing.script.is_none())
            .collect();
        assert!(!items.is_empty());
        for theirs in items {
            let made = make_thing(&files, theirs.kind, theirs.guid, &theirs.template.text());
            // As text, for what was left in memory may be no number.
            assert_eq!(format!("{:?}", played(made, theirs)), format!("{theirs:?}"));
        }
    }
}
