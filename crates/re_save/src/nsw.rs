//! NSW world snapshots.
use crate::io::*;
mod scripts;
pub use scripts::*;
mod writer;
pub use writer::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SceneLayer {
    Dynamic,
    Base,
    Location,
}

struct Fields {
    at: usize,
    render: usize,
    subtype: Option<usize>,
    vitals: Option<usize>,
}

pub struct WorldObject {
    fields: Fields,
    pub kind: u32,
    pub charges: Option<i32>,
    pub actor: Option<ActorState>,
    pub guid: u32,
    pub script: Option<SavedScript>,
    pub name: String,
    pub index: usize,
    pub layer: SceneLayer,
    pub position: [f32; 3],
    pub sector: u32,
    pub basis: [[f32; 3]; 3],
    pub flags: i32,
    pub render_flags: Option<i32>,
    pub container: Option<(i32, u32)>,
    pub health: Option<(u32, u32)>,
}

pub struct NswFile {
    pub objects: Vec<WorldObject>,
    total: usize,
    pub timers: Vec<Timer>,
    pub captures: Vec<Capture>,
    footer: usize,
}
impl NswFile {
    /// Whether every object of the world matched one in the running scene, so that a scene
    /// object the world lacks was taken or destroyed.
    pub fn has_complete_scene(&self, matched: usize) -> bool {
        matched > 0 && matched == self.total
    }
}
pub fn validate_nsw(bytes: &[u8]) -> Result<()> {
    world_start(bytes).map(|_| ())
}
fn world_start(b: &[u8]) -> Result<usize> {
    let mut reader = Reader::new(b);
    reader.expect(18)?;
    reader.expect(21)?;
    loop {
        match reader.number()? {
            22 => {
                reader.number()?; // sector flags
                reader.number()?; // sector and location
                let links = reader.number()? & 0xffff;
                reader.records(links, 4)?;
            }
            20 => break,
            _ => return Err(SaveError("Invalid sector table")),
        }
    }
    for _ in 0..2 {
        let starts = reader.number()?;
        reader.records(starts, 60)?;
    }
    reader.expect(19)?;
    let conversations = reader.number()?;
    reader.records(conversations, 68)?;
    for _ in 0..2 {
        reader.expect(23)?;
        if reader.number()? != 0 {
            reader.expect(27)?;
            reader.records(3, 4)?; // thing count and scene flags
            reader.records(3, 32)?; // scene and lighting resources
            reader.records(9, 4)?; // environment
            reader.records(2, 32)?; // sky and animation
            let dependencies = reader.number()?;
            reader.records(dependencies, 32)?;
            reader.number()?;
            reader.records(2, 36)?; // music and ambient sound
        }
    }
    reader.expect(24)?;
    let count = reader.number()? as usize;
    let start = reader.position;
    ensure!(
        count <= b.len().saturating_sub(start) / 244,
        "Invalid world object count"
    );
    let tail = b
        .len()
        .checked_sub(8)
        .ok_or(SaveError("Missing world footer"))?;
    ensure!(
        (start..=tail)
            .rev()
            .step_by(12)
            .any(|i| word(b, i).ok() == Some(26)
                && word(b, i + 4).ok() == Some(((tail - i) / 12) as u32)),
        "Invalid capture table"
    );
    Ok(start)
}
pub fn parse_nsw(b: &[u8], current: usize) -> Result<NswFile> {
    let start = world_start(b)?;
    let (footer, timers, captures) = scripts::events(b, start)?;
    let b = &b[..footer];
    let mut out = vec![];
    // NSG GUIDs are allocated dynamically. The scene-local index before
    // chunk 31 and the template identify the corresponding authored instance.
    for (rel, w) in b[start..].windows(8).enumerate() {
        if w[4..] != [30, 0, 0, 0] || !matches!(w[0],0..=3|5|6|8..=10) || w[1..4] != [0, 0, 0] {
            continue;
        }
        let at = start + rel;
        if at + 264 > b.len() || word(b, at + 76)? != current as u32 {
            continue;
        }
        let layer = match word(b, at + 80)? as i32 {
            -1 => SceneLayer::Dynamic,
            -2 => SceneLayer::Base,
            0 => SceneLayer::Location,
            _ => continue,
        };
        let name = string(b, at + 12, 32)?;
        // Movement data is followed by a frame count, then an array of
        // 24-byte frames and an optional motion name before the scene index.
        let movement = match word(b, at + 236)? {
            0 | 1 => 0,
            2 => 144,
            3 => 72,
            _ => continue,
        };
        let Some(frames) = word(b, at + 240 + movement).ok() else {
            continue;
        };
        let Some(frame_bytes) = (frames as usize).checked_mul(24) else {
            continue;
        };
        let Some(motion) = (at + 244 + movement)
            .checked_add(frame_bytes)
            .filter(|m| *m <= b.len().saturating_sub(16))
        else {
            continue;
        };
        let render = motion + 8 + if word(b, motion)? != 0 { 32 } else { 0 };
        if word(b, render).ok() != Some(31) || !matches!(word(b, render + 4), Ok(0..=2)) {
            continue;
        }
        let index = word(b, render - 4)? as usize;
        let fields = Fields {
            at,
            render,
            subtype: None,
            vitals: None,
        };
        out.push(WorldObject {
            name,
            index,
            layer,
            fields,
            guid: word(b, at + 8)?,
            script: None,
            position: vector(b, at + 124)?,
            sector: word(b, at + 84)?,
            basis: [
                vector(b, at + 88)?,
                vector(b, at + 100)?,
                vector(b, at + 112)?,
            ],
            flags: word(b, at + 188)? as i32,
            render_flags: if word(b, render + 4)? == 0 {
                None
            } else {
                Some(word(b, render + 8)? as i32)
            },
            container: None,
            health: None,
            kind: w[0] as u32,
            actor: None,
            charges: None,
        });
    }
    let mut limit = footer;
    for obj in out.iter_mut().rev() {
        if obj.fields.render < limit {
            obj.decode_tail(&b[..limit])?;
        }
        limit = obj.fields.at;
    }
    Ok(NswFile {
        objects: out,
        footer,
        timers,
        captures,
        total: word(b, start - 4)? as usize,
    })
}

impl WorldObject {
    fn decode_tail(&mut self, b: &[u8]) -> Result<()> {
        let tag = match self.kind {
            0 => 36,
            1 | 5 | 6 => 44,
            2 => 47,
            3 => 48,
            8 => 49,
            _ => return Ok(()),
        };
        let mut marker = Vec::new();
        append(&mut marker, &[32, 0, tag]);
        let plain = find(b, self.fields.render, &marker).ok();
        let script = scripts::parse(b, self.fields.render, tag).ok();
        let at = match (plain, script) {
            (Some(p), s) if s.as_ref().is_none_or(|script| p < script.range.start) => p + 8,
            (_, Some(script)) => {
                let at = script.range.end + 4;
                self.script = Some(script);
                at
            }
            _ => return Ok(()),
        };
        match tag {
            36 => {
                let hp = at + 32 + if word(b, at + 26)? != 0 { 32 } else { 0 };
                if word(b, hp + 264).ok() != Some(38) || word(b, hp + 268).ok() != Some(39) {
                    return Ok(());
                }
                self.fields.vitals = Some(hp);
                self.health = Some((word(b, hp)?, word(b, hp + 4)?));
                let stats = |base| -> Result<[u32; 19]> {
                    let mut values = [0; 19];
                    for (i, v) in values.iter_mut().enumerate() {
                        *v = word(b, base + 4 * i)?;
                    }
                    Ok(values)
                };
                self.actor = Some(ActorState {
                    flags: word(b, at + 4)? as i32,
                    flags2: word(b, at + 8)? as i32,
                    archetype: Some(b[at + 12]),
                    stats: stats(hp + 28)?,
                    base_stats: stats(hp + 144)?,
                });
            }
            44 => self.charges = Some(word(b, at + 8)? as i32),
            47 | 49 => self.container = Some((word(b, at + 4)? as i32, word(b, at + 8)?)),
            _ => {}
        }
        self.fields.subtype = Some(at);
        Ok(())
    }
}

/// Update supported fields without re-encoding unrelated records.
pub fn update_nsw(
    b: &mut [u8],
    current: usize,
    mut edit: impl FnMut(&mut WorldObject),
) -> Result<()> {
    for mut object in parse_nsw(b, current)?.objects {
        edit(&mut object);
        let Fields {
            at,
            render,
            subtype,
            vitals,
        } = object.fields;
        put(b, at + 84, object.sector);
        for (i, &v) in object.basis.iter().flatten().enumerate() {
            let field = at + 88 + i * 4;
            if (f32::from_bits(word(b, field)?) - v).abs() > 1e-5 {
                put(b, field, v.to_bits());
            }
        }
        for (i, v) in object.position.into_iter().enumerate() {
            put(b, at + 124 + i * 4, v.to_bits());
        }
        put(b, at + 188, object.flags as u32);
        if let Some(flags) = object.render_flags
            && word(b, render + 4)? != 0
        {
            put(b, render + 8, flags as u32);
        }
        if let (Some(at), Some(charges)) = (subtype, object.charges) {
            put(b, at + 8, charges as u32);
        }
        if let (Some(at), Some(hp), Some(actor)) = (subtype, vitals, object.actor) {
            put(b, at + 4, actor.flags as u32);
            put(b, at + 8, actor.flags2 as u32);
            for (base, stats) in [(hp + 28, actor.stats), (hp + 144, actor.base_stats)] {
                for (i, v) in stats.into_iter().enumerate() {
                    put(b, base + i * 4, v);
                }
            }
        }
        if let (Some(at), Some((flags, hp))) = (subtype, object.container) {
            let field = at + 4;
            put(b, field, flags as u32);
            put(b, field + 4, hp);
        }
        if let (Some(field), Some((hp, max))) = (vitals, object.health) {
            put(b, field, hp);
            put(b, field + 4, max);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn empty_world_roundtrips_and_rejects_truncation() {
        let mut bytes = Vec::new();
        append(
            &mut bytes,
            &[
                18, 21, 22, 0, 0, 0, 20, 0, 0, 19, 0, 23, 0, 23, 0, 24, 0, 25, 0, 26, 0,
            ],
        );
        let file = parse_nsw(&bytes, 0).unwrap();
        assert!(file.objects.is_empty());
        let mut result = bytes.clone();
        update_nsw(&mut result, 0, |_| panic!("Unexpected object")).unwrap();
        assert_eq!(result, bytes);
        for end in 0..bytes.len() {
            assert!(validate_nsw(&bytes[..end]).is_err());
        }
    }
    #[test]
    fn rejects_impossible_start_count() {
        let mut bytes = Vec::new();
        append(&mut bytes, &[18, 21, 20, u32::MAX]);
        assert!(validate_nsw(&bytes).is_err());
    }
}
