//! Campaign header, locations and travel graph.
use super::*;
pub(super) const TITLE_WIDTH: usize = 120;
const NAME_WIDTH: usize = 32;
const MAGIC: &[u8; 4] = b"NSG\0";
const VERSION: u32 = 5;
#[derive(Clone, Debug)]
pub struct Exit {
    pub flags: u32,
    pub target: u32,
    pub entrance: i32,
}

#[derive(Default)]
pub struct Location {
    pub name: String,
    pub flags: u32,
    pub level_name: String,
    pub initial_scene_name: String,
    pub map_nui_name: String,
    pub map_location_name: String,
    pub exits: Vec<Exit>,
}

#[derive(Clone, Debug)]
pub struct SavedLocation {
    pub name: String,
    pub scene: String,
    pub exits: Vec<Exit>,
}

pub(super) fn read_header(reader: &mut Reader<'_>) -> Result<String> {
    let title = reader.text(TITLE_WIDTH)?;
    ensure!(reader.take(MAGIC.len())? == MAGIC, "Invalid NSG header");
    ensure!(reader.number()? == VERSION, "Unsupported NSG version");
    Ok(title)
}

#[derive(Clone, Debug)]
struct LocationFields {
    scene: usize,
    exits: usize,
    count: usize,
}

#[derive(Clone, Debug)]
pub(super) struct Travel {
    selected: usize,
    fields: Vec<LocationFields>,
}

impl Travel {
    pub(super) fn read(
        reader: &mut Reader<'_>,
    ) -> Result<(Self, String, usize, Vec<SavedLocation>)> {
        reader.records(10, 4)?;
        reader.expect(2)?;
        let chronicle = reader.text(NAME_WIDTH)?;
        reader.records(2, 4)?;
        let count = reader.number()? as usize;
        let selected = reader.position;
        let current = reader.number()? as usize;
        ensure!(current < count && count <= 128, "Invalid location index");
        reader.records(12, 4)?;
        let mut locations = Vec::with_capacity(count);
        let mut fields = Vec::with_capacity(count);
        for _ in 0..count {
            reader.number()?;
            let name = reader.text(128)?;
            reader.take(NAME_WIDTH)?;
            let scene_field = reader.position;
            let scene = reader.text(NAME_WIDTH)?;
            reader.records(2, NAME_WIDTH)?;
            reader.number()?;
            let count = reader.number()? as usize;
            ensure!(count <= 64, "Invalid exits");
            fields.push(LocationFields {
                scene: scene_field,
                exits: reader.position,
                count,
            });
            let mut exits = Vec::with_capacity(count);
            for _ in 0..count {
                exits.push(Exit {
                    flags: reader.number()?,
                    target: reader.number()?,
                    entrance: reader.number()? as i32,
                });
            }
            locations.push(SavedLocation { name, scene, exits });
        }
        reader.take(NAME_WIDTH)?;
        reader.expect(3)?;
        reader.records(32, 4)?;
        Ok((Self { selected, fields }, chronicle, current, locations))
    }

    pub(super) fn create(
        chronicle: &str,
        locations: &[Location],
        metafile: &str,
    ) -> Result<Vec<u8>> {
        ensure!((1..=128).contains(&locations.len()), "Invalid chronicle");
        let mut b = vec![0; TITLE_WIDTH];
        b.extend(MAGIC);
        append(&mut b, &[VERSION, u32::MAX, u32::MAX]);
        append(&mut b, &[0; 8]);
        append(&mut b, &[2]);
        write_text(&mut b, NAME_WIDTH, chronicle);
        append(&mut b, &[1, 0x10000, locations.len() as u32, 0]);
        append(&mut b, &[0; 12]);
        for location in locations {
            append(&mut b, &[location.flags]);
            write_text(&mut b, 128, &location.name);
            for text in [
                &location.level_name,
                &location.initial_scene_name,
                &location.map_nui_name,
                &location.map_location_name,
            ] {
                write_text(&mut b, NAME_WIDTH, text);
            }
            ensure!(location.exits.len() <= 64, "Too many exits");
            append(&mut b, &[0, location.exits.len() as u32]);
            for exit in &location.exits {
                append(&mut b, &[exit.flags, exit.target, exit.entrance as u32]);
            }
        }
        write_text(&mut b, NAME_WIDTH, metafile);
        append(&mut b, &[3]);
        append(&mut b, &[0; 32]);
        Ok(b)
    }

    pub(super) fn update(&self, b: &mut [u8], changes: &CampaignUpdate) -> Result<()> {
        ensure!(
            changes.locations.len() == self.fields.len() && changes.current < self.fields.len(),
            "Invalid campaign layout"
        );
        fixed(b, 0, TITLE_WIDTH, &changes.title);
        put(b, self.selected, changes.current as u32);
        for (fields, new) in self.fields.iter().zip(&changes.locations) {
            ensure!(fields.count == new.exits.len(), "Invalid exit count");
            if string(b, fields.scene, NAME_WIDTH)? != new.scene {
                fixed(b, fields.scene, NAME_WIDTH, &new.scene);
            }
            let mut cursor = fields.exits;
            for exit in &new.exits {
                for value in [exit.flags, exit.target, exit.entrance as u32] {
                    put(b, cursor, value);
                    cursor += 4;
                }
            }
        }
        Ok(())
    }
}
