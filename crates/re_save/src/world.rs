//! The world of one location (`location_N.nsw`), in the order the game writes it.
use crate::io::Result;
use crate::stream::{Input, Name, Output, read_all};
use crate::thing::Thing;

#[derive(Clone, Debug, PartialEq)]
pub struct Sector {
    pub flags: u32,
    /// The sector's index, and the location's in the high half.
    pub id: u32,
    /// The number of links in the low half, and the sector's surface planes in the high half.
    pub link_word: u32,
    pub links: Vec<u32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SceneHeader {
    pub thing_count: u32,
    pub flags: [u32; 2],
    pub file_name: Name,
    pub primary_scene: Name,
    pub lighting_scene: Name,
    pub environment: [u32; 9],
    pub material: Name,
    pub material_animation: Name,
    pub dependencies: Vec<Name>,
    pub music_flags: u32,
    pub music: Name,
    pub ambient_flags: u32,
    pub ambient: Name,
    pub field_e4: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Timer {
    pub script: u32,
    pub id: i32,
    pub delay_ms: u32,
    pub params: [u32; 4],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Capture {
    pub target: u32,
    pub script: u32,
    pub id: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct World {
    pub sectors: Vec<Sector>,
    pub starts: Vec<[u8; 60]>,
    pub alternate_starts: Vec<[u8; 60]>,
    pub conversations: Vec<[u8; 68]>,
    /// The location's base scene and the scene of its current state.
    pub scenes: [Option<SceneHeader>; 2],
    pub things: Vec<Thing>,
    pub timers: Vec<Timer>,
    pub captures: Vec<Capture>,
}

impl SceneHeader {
    fn read(input: &mut Input<'_>) -> Result<Self> {
        input.expect(27)?;
        Ok(Self {
            thing_count: input.u32()?,
            flags: input.words()?,
            file_name: input.name()?,
            primary_scene: input.name()?,
            lighting_scene: input.name()?,
            environment: input.words()?,
            material: input.name()?,
            material_animation: input.name()?,
            dependencies: input.list(32, Input::name)?,
            music_flags: input.u32()?,
            music: input.name()?,
            ambient_flags: input.u32()?,
            ambient: input.name()?,
            field_e4: input.u32()?,
        })
    }
    fn write(&self, out: &mut Output) {
        out.words(&[27, self.thing_count]);
        out.words(&self.flags);
        for name in [&self.file_name, &self.primary_scene, &self.lighting_scene] {
            out.name(name);
        }
        out.words(&self.environment);
        out.name(&self.material);
        out.name(&self.material_animation);
        out.count(self.dependencies.len());
        for name in &self.dependencies {
            out.name(name);
        }
        out.u32(self.music_flags);
        out.name(&self.music);
        out.u32(self.ambient_flags);
        out.name(&self.ambient);
        out.u32(self.field_e4);
    }
}

impl World {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        read_all(bytes, Self::read)
    }

    fn read(input: &mut Input<'_>) -> Result<Self> {
        input.expect(18)?;
        input.expect(21)?;
        let mut sectors = Vec::new();
        loop {
            match input.u32()? {
                22 => {
                    let flags = input.u32()?;
                    let id = input.u32()?;
                    let link_word = input.u32()?;
                    let links = (0..link_word & 0xffff)
                        .map(|_| input.u32())
                        .collect::<Result<_>>()?;
                    sectors.push(Sector {
                        flags,
                        id,
                        link_word,
                        links,
                    });
                }
                20 => break,
                _ => return Err(crate::io::SaveError("Invalid sector table")),
            }
        }
        let starts = input.list(60, |input| input.array())?;
        let alternate_starts = input.list(60, |input| input.array())?;
        input.expect(19)?;
        let conversations = input.list(68, |input| input.array())?;
        let mut scenes = [None, None];
        for scene in &mut scenes {
            input.expect(23)?;
            if input.flag()? {
                *scene = Some(SceneHeader::read(input)?);
            }
        }
        input.expect(24)?;
        let things = input.list(244, Thing::read)?;
        input.expect(25)?;
        let timers = input.list(28, |input| {
            Ok(Timer {
                script: input.u32()?,
                id: input.i32()?,
                delay_ms: input.u32()?,
                params: input.words()?,
            })
        })?;
        input.expect(26)?;
        let captures = input.list(12, |input| {
            Ok(Capture {
                target: input.u32()?,
                script: input.u32()?,
                id: input.i32()?,
            })
        })?;
        Ok(Self {
            sectors,
            starts,
            alternate_starts,
            conversations,
            scenes,
            things,
            timers,
            captures,
        })
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Output::default();
        out.words(&[18, 21]);
        for sector in &self.sectors {
            out.words(&[22, sector.flags, sector.id, sector.link_word]);
            out.words(&sector.links);
        }
        out.u32(20);
        for starts in [&self.starts, &self.alternate_starts] {
            out.count(starts.len());
            for start in starts {
                out.bytes(start);
            }
        }
        out.u32(19);
        out.count(self.conversations.len());
        for c in &self.conversations {
            out.bytes(c);
        }
        for scene in &self.scenes {
            out.u32(23);
            out.flag(scene.is_some());
            if let Some(scene) = scene {
                scene.write(&mut out);
            }
        }
        out.u32(24);
        out.count(self.things.len());
        for thing in &self.things {
            thing.write(&mut out);
        }
        out.u32(25);
        out.count(self.timers.len());
        for t in &self.timers {
            out.words(&[t.script, t.id as u32, t.delay_ms]);
            out.words(&t.params);
        }
        out.u32(26);
        out.count(self.captures.len());
        for c in &self.captures {
            out.words(&[c.target, c.script, c.id as u32]);
        }
        out.0
    }
}
