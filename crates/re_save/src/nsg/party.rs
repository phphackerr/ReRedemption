use super::*;
use crate::io::records::{base_record, write_item};
#[derive(Clone, Debug)]
pub struct SavedActor {
    pub name: String,
    pub guid: u32,
    pub position: [f32; 3],
    pub yaw: f32,
    pub health: f32,
    pub max_health: f32,
    pub archetype: u8,
    pub stats: [u32; 19],
    pub base_stats: [u32; 19],
    pub xp: i32,
    pub total_xp: i32,
    pub items: Vec<SavedItem>,
    pub unarmed: Option<SavedItem>,
    pub(super) start: usize,
    vitals: usize,
    inventory: usize,
    tail: usize,
}
#[derive(Clone, Debug)]
pub struct SavedItem {
    pub template: String,
    pub kind: u32,
    pub flags: u32,
    pub charges: i32,
    pub slot: u32,
    pub grid: [u32; 2],
    pub(super) start: usize,
    fields: usize,
    end: usize,
}

impl SavedItem {
    pub(super) fn parse(b: &[u8], start: usize) -> Result<Self> {
        let kind = word(b, start)?;
        ensure!(matches!(kind, 1 | 5 | 6), "Unknown inventory type");
        tag(b, start + 4, 30)?;
        let template = string(b, start + 12, 32)?;
        // Render, attachment and optional script records precede the item.
        let marker = find(
            &b[..b.len().min(start + 16384)],
            start + 244,
            &[33, 0, 0, 0, 34, 0, 0, 0, 35, 0, 0, 0],
        )?;
        let codex = marker + 20 + 60 * word(b, marker + 16)? as usize;
        tag(b, codex, 32)?;
        let fields = if word(b, codex + 4)? == 0 {
            codex + 8
        } else {
            find(b, codex + 44, &[29, 0, 0, 0, 44, 0, 0, 0])? + 4
        };
        tag(b, fields, 44)?;
        let effects = fields + 40 + 8 * word(b, fields + 36)? as usize;
        let mut end = effects + 4 + 48 * word(b, effects)? as usize;
        if kind == 5 {
            tag(b, end, 45)?;
            end += 6 + 4 * usize::from(*b.get(end + 4).ok_or(SaveError("Missing attacks"))?);
        } else if kind == 6 {
            tag(b, end, 46)?;
            end += 12;
        }
        ensure!(end <= b.len(), "Truncated item");
        Ok(Self {
            template,
            kind,
            flags: word(b, fields + 4)?,
            charges: word(b, fields + 8)? as i32,
            slot: word(b, fields + 24)?,
            grid: [word(b, fields + 28)?, word(b, fields + 32)?],
            start,
            fields,
            end,
        })
    }
}

impl SavedActor {
    pub(super) fn parse(b: &[u8], start: usize) -> Result<(Self, usize)> {
        tag(b, start, 7)?;
        tag(b, start + 4, 30)?;
        let guid = word(b, start + 8)?;
        let name = string(b, start + 12, 32)?;
        let position = vector(b, start + 124)?;
        let basis = vector(b, start + 88)?;
        let yaw = basis[1].atan2(basis[0]).to_degrees();
        let runtime = find(b, start + 364, &[38, 0, 0, 0, 39, 0, 0, 0])?;
        let vitals = runtime - 264;
        let actor = find(
            &b[..vitals],
            start + 244,
            &[32, 0, 0, 0, 0, 0, 0, 0, 36, 0, 0, 0],
        )
        .ok()
        .filter(|&at| at + 20 < vitals);
        let archetype = actor.map_or(0, |at| b[at + 20]);
        let health = f32::from_bits(word(b, vitals)?);
        let max_health = f32::from_bits(word(b, vitals + 4)?);
        ensure!(
            health.is_finite() && max_health.is_finite() && max_health > 0.,
            "Invalid health"
        );
        let mut stats = [0; 19];
        let mut base_stats = [0; 19];
        for i in 0..19 {
            stats[i] = word(b, vitals + 28 + 4 * i)?;
            base_stats[i] = word(b, vitals + 144 + 4 * i)?;
        }
        let mut inventory = runtime + 12;
        for _ in 0..word(b, runtime + 8)? {
            let scripted = word(b, inventory + 72)?;
            inventory += 76;
            if scripted != 0 {
                inventory = find(b, inventory + 36, &[29, 0, 0, 0, 29, 0, 0, 0])? + 8;
            }
        }
        tag(b, inventory, 41)?;
        let count = word(b, inventory + 4)?;
        ensure!(count <= 4096, "Too many inventory records");
        let mut items = Vec::new();
        let mut cursor = inventory + 8;
        for _ in 0..count {
            let item = SavedItem::parse(b, cursor)?;
            cursor = item.end;
            items.push(item);
        }
        let mut unarmed = None;
        for slot in 0..3 {
            let guid = word(b, cursor)?;
            cursor += 4;
            if guid != 0 {
                let item = SavedItem::parse(b, cursor)?;
                cursor = item.end;
                if slot == 1 {
                    unarmed = Some(item);
                }
            }
        }
        cursor += 24;
        tag(b, cursor, 40)?;
        cursor += 40 + 52 * word(b, cursor + 4)? as usize;
        tag(b, cursor, 41)?;
        let tail = cursor + 8 + if word(b, cursor + 4)? != 0 { 36 } else { 0 };
        tag(b, tail, 43)?;
        let end = tail + 82 + if word(b, tail + 44)? != 0 { 32 } else { 0 };
        ensure!(end <= b.len(), "Truncated player");
        Ok((
            Self {
                guid,
                name,
                position,
                yaw,
                health,
                max_health,
                archetype,
                stats,
                base_stats,
                xp: word(b, tail + 36)? as i32,
                total_xp: word(b, tail + 40)? as i32,
                items,
                unarmed,
                start,
                vitals,
                inventory,
                tail,
            },
            end,
        ))
    }
}

pub struct ItemUpdate {
    pub guid: u32,
    pub template: String,
    pub kind: u32,
    pub category: u32,
    pub subtype: u32,
    pub charges: i32,
    pub flags: Option<u32>,
    pub placement: Option<[u32; 3]>,
}

pub struct ActorUpdate {
    pub position: [f32; 3],
    pub yaw: f32,
    pub sector: Option<u32>,
    pub health: u32,
    pub max_health: u32,
    pub stats: [u32; 19],
    pub base_stats: [u32; 19],
    pub xp: i32,
    pub total_xp: i32,
    pub inventory: Vec<ItemUpdate>,
}

impl SavedActor {
    pub(super) fn write(&self, b: &mut Vec<u8>, current: usize, actor: &ActorUpdate) -> Result<()> {
        put(b, self.start + 76, current as u32);
        if let Some(sector) = actor.sector {
            put(b, self.start + 84, sector);
        }
        transform(b, self.start + 88, actor.position, actor.yaw);
        put(b, self.vitals, actor.health);
        put(b, self.vitals + 4, actor.max_health);
        for (base, stats) in [(28, actor.stats), (144, actor.base_stats)] {
            for (i, bits) in stats.into_iter().enumerate() {
                put(b, self.vitals + base + 4 * i, bits);
            }
        }
        put(b, self.tail + 36, actor.xp as u32);
        put(b, self.tail + 40, actor.total_xp as u32);
        let mut inventory = Vec::new();
        let mut unused = self.items.iter().collect::<Vec<_>>();
        for item in &actor.inventory {
            let (mut bytes, fields) = if let Some(i) = unused
                .iter()
                .position(|saved| saved.template.eq_ignore_ascii_case(&item.template))
            {
                let saved = unused.remove(i);
                (
                    b[saved.start..saved.end].to_vec(),
                    saved.fields - saved.start,
                )
            } else {
                ensure!(matches!(item.kind, 1 | 5 | 6), "Invalid inventory item");
                let mut raw = base_record(item.kind, item.guid, &item.template);
                let fields = raw.len();
                write_item(
                    &mut raw,
                    item.kind,
                    item.category,
                    item.subtype,
                    item.charges,
                );
                (raw, fields)
            };
            if let Some(flags) = item.flags {
                put(&mut bytes, fields + 4, flags);
            }
            put(&mut bytes, fields + 8, item.charges as u32);
            if let Some(cell) = item.placement {
                for (i, value) in cell.into_iter().enumerate() {
                    put(&mut bytes, fields + 24 + i * 4, value);
                }
            }
            inventory.extend(bytes);
        }
        let end = self.items.last().map_or(self.inventory + 8, |i| i.end);
        put(b, self.inventory + 4, actor.inventory.len() as u32);
        b.splice(self.inventory + 8..end, inventory);
        Ok(())
    }
}
