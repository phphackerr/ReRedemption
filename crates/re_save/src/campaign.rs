//! The campaign (`!main.nsg`), in the order the game writes it.
use crate::io::{Result, SaveError};
use crate::stream::{Input, Name, Output, read_all};
use crate::thing::{Script, Thing};

pub const TITLE_WIDTH: usize = 120;
pub const MAGIC: [u8; 4] = *b"NSG\0";
pub const VERSION: u32 = 5;
/// The journal has this many quest slots.
pub const QUEST_SLOTS: u32 = 64;

#[derive(Clone, Debug, PartialEq)]
pub struct Exit {
    pub flags: u32,
    pub target: u32,
    pub entrance: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Location {
    pub flags: u32,
    pub name: Box<[u8; 128]>,
    pub level: Name,
    pub scene: Name,
    pub map_nui: Name,
    pub map_location: Name,
    pub field_74: u32,
    pub exits: Vec<Exit>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct QuestStep {
    pub text_key: Name,
    pub detail_key: Name,
    pub flags: i32,
    pub value: u32,
    pub icon_template: Name,
    pub num_steps: i32,
    pub cur_step: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct QuestRecord {
    pub slot: u32,
    pub name: Name,
    pub text_key: Name,
    pub detail_key: Name,
    pub index: u32,
    pub flags: i32,
    pub value: u32,
    pub icon_template: Name,
    pub field_30: u32,
    pub steps: Vec<QuestStep>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Conversation {
    pub fields: [u32; 13],
    pub names: [Name; 4],
    pub speaker: Option<(Name, u32)>,
    pub flags: Vec<[u32; 2]>,
    pub items: Vec<(Name, [u32; 4])>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum TopicValue {
    Text(Name),
    Number(u32),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Topic {
    pub fields: [u32; 2],
    pub kind: u32,
    pub value: TopicValue,
    pub conversation: Option<Conversation>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Speaker {
    pub id: u32,
    pub name: Name,
    pub fields: [u32; 4],
    pub topics: Vec<Topic>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Campaign {
    pub title: Box<[u8; TITLE_WIDTH]>,
    pub field_e4: u32,
    pub field_108: u32,
    pub field_e8: Name,
    pub chronicle: Name,
    pub field_0: u32,
    pub field_4: u32,
    pub current: u32,
    /// Where Walk the Abyss leads: a place's number and one of its entrances.
    pub portal: [u32; 2],
    /// Where the fallen come back, likewise.
    pub revive: [u32; 2],
    pub weather: Name,
    pub locations: Vec<Location>,
    pub metafile: Name,
    /// What scripts remember of the chronicle, a bit each.
    pub chronicle_flags: [u32; 32],
    pub quests: Vec<QuestRecord>,
    pub scripts: Vec<(Name, Script)>,
    pub globals: Vec<[u32; 7]>,
    /// Elapsed time and the counters kept with it.
    pub clock: [u32; 18],
    /// Counters the next guids are taken from.
    pub guid_counters: [u32; 2],
    pub field_14: u32,
    pub speakers: Vec<Speaker>,
    pub next_effect_id: u32,
    pub gold: i32,
    /// Left as the game wrote them; it never fills them in.
    pub scratch: [u8; 16],
    pub party_fields: [u32; 4],
    pub selected: u32,
    pub party: Vec<Thing>,
}

fn title_text(title: &[u8]) -> String {
    re_core::decode_game_text(title.split(|&b| b == 0).next().unwrap_or_default())
}

impl Campaign {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        read_all(bytes, Self::read)
    }
    /// The title of a save, read without the rest of it.
    pub fn read_title(bytes: &[u8]) -> Result<String> {
        let header = bytes
            .get(..TITLE_WIDTH + 8)
            .ok_or(SaveError("Truncated save"))?;
        if header[TITLE_WIDTH..TITLE_WIDTH + 4] != MAGIC {
            return Err(SaveError("Invalid NSG header"));
        }
        if header[TITLE_WIDTH + 4..] != VERSION.to_le_bytes() {
            return Err(SaveError("Unsupported NSG version"));
        }
        Ok(title_text(&header[..TITLE_WIDTH]))
    }
    pub fn title_text(&self) -> String {
        title_text(&self.title[..])
    }
    pub fn set_title(&mut self, text: &str) {
        self.title.fill(0);
        for (dst, ch) in self
            .title
            .iter_mut()
            .take(TITLE_WIDTH - 1)
            .zip(text.chars())
        {
            *dst = u8::try_from(ch).unwrap_or(b'?');
        }
    }

    fn read(input: &mut Input<'_>) -> Result<Self> {
        let title = Box::new(input.array()?);
        if input.array::<4>()? != MAGIC {
            return Err(SaveError("Invalid NSG header"));
        }
        if input.u32()? != VERSION {
            return Err(SaveError("Unsupported NSG version"));
        }
        let field_e4 = input.u32()?;
        let field_108 = input.u32()?;
        let field_e8 = input.name()?;
        input.expect(2)?;
        let chronicle = input.name()?;
        let field_0 = input.u32()?;
        let field_4 = input.u32()?;
        let count = input.u32()? as usize;
        let current = input.u32()?;
        let portal = input.words()?;
        let revive = input.words()?;
        let weather = input.name()?;
        if count > 128 {
            return Err(SaveError("Invalid location count"));
        }
        let locations = (0..count)
            .map(|_| {
                Ok(Location {
                    flags: input.u32()?,
                    name: Box::new(input.array()?),
                    level: input.name()?,
                    scene: input.name()?,
                    map_nui: input.name()?,
                    map_location: input.name()?,
                    field_74: input.u32()?,
                    exits: input.list(12, |input| {
                        Ok(Exit {
                            flags: input.u32()?,
                            target: input.u32()?,
                            entrance: input.i32()?,
                        })
                    })?,
                })
            })
            .collect::<Result<_>>()?;
        let metafile = input.name()?;
        input.expect(3)?;
        let chronicle_flags = input.words()?;
        input.expect(4)?;
        let quests = input.list(156, |input| {
            let slot = input.u32()?;
            input.expect(5)?;
            let name = input.name()?;
            let text_key = input.name()?;
            let detail_key = input.name()?;
            let index = input.u32()?;
            let flags = input.i32()?;
            let value = input.u32()?;
            let icon_template = input.name()?;
            let count = input.u32()? as usize;
            let field_30 = input.u32()?;
            let steps = (0..count)
                .map(|_| {
                    input.expect(6)?;
                    Ok(QuestStep {
                        text_key: input.name()?,
                        detail_key: input.name()?,
                        flags: input.i32()?,
                        value: input.u32()?,
                        icon_template: input.name()?,
                        num_steps: input.i32()?,
                        cur_step: input.i32()?,
                    })
                })
                .collect::<Result<_>>()?;
            Ok(QuestRecord {
                slot,
                name,
                text_key,
                detail_key,
                index,
                flags,
                value,
                icon_template,
                field_30,
                steps,
            })
        })?;
        input.expect(7)?;
        let scripts = input.list(40, |input| {
            let name = input.name()?;
            Ok((name, Script::read_body(input, name, 0)?))
        })?;
        input.expect(8)?;
        let globals = input.list(28, |input| input.words())?;
        input.expect(9)?;
        let clock = input.words()?;
        input.expect(10)?;
        let first_counter = input.u32()?;
        input.expect(11)?;
        let guid_counters = [first_counter, input.u32()?];
        input.expect(14)?;
        let field_14 = input.u32()?;
        input.expect(15)?;
        let speakers = input.list(56, Speaker::read)?;
        input.expect(17)?;
        let next_effect_id = input.u32()?;
        input.expect(12)?;
        let gold = input.i32()?;
        let scratch = input.array()?;
        let party_fields = input.words()?;
        let size = input.u32()? as usize;
        let selected = input.u32()?;
        if size > 4 {
            return Err(SaveError("Invalid party size"));
        }
        let party = (0..size)
            .map(|_| Thing::read(input))
            .collect::<Result<_>>()?;
        Ok(Self {
            title,
            field_e4,
            field_108,
            field_e8,
            chronicle,
            field_0,
            field_4,
            current,
            portal,
            revive,
            weather,
            locations,
            metafile,
            chronicle_flags,
            quests,
            scripts,
            globals,
            clock,
            guid_counters,
            field_14,
            speakers,
            next_effect_id,
            gold,
            scratch,
            party_fields,
            selected,
            party,
        })
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Output::default();
        out.bytes(&self.title[..]);
        out.bytes(&MAGIC);
        out.words(&[VERSION, self.field_e4, self.field_108]);
        out.name(&self.field_e8);
        out.u32(2);
        out.name(&self.chronicle);
        out.words(&[
            self.field_0,
            self.field_4,
            self.locations.len() as u32,
            self.current,
        ]);
        out.words(&self.portal);
        out.words(&self.revive);
        out.name(&self.weather);
        for l in &self.locations {
            out.u32(l.flags);
            out.bytes(&l.name[..]);
            for name in [&l.level, &l.scene, &l.map_nui, &l.map_location] {
                out.name(name);
            }
            out.u32(l.field_74);
            out.count(l.exits.len());
            for e in &l.exits {
                out.words(&[e.flags, e.target, e.entrance as u32]);
            }
        }
        out.name(&self.metafile);
        out.u32(3);
        out.words(&self.chronicle_flags);
        out.u32(4);
        out.count(self.quests.len());
        for q in &self.quests {
            out.words(&[q.slot, 5]);
            for name in [&q.name, &q.text_key, &q.detail_key] {
                out.name(name);
            }
            out.words(&[q.index, q.flags as u32, q.value]);
            out.name(&q.icon_template);
            out.words(&[q.steps.len() as u32, q.field_30]);
            for s in &q.steps {
                out.u32(6);
                out.name(&s.text_key);
                out.name(&s.detail_key);
                out.words(&[s.flags as u32, s.value]);
                out.name(&s.icon_template);
                out.words(&[s.num_steps as u32, s.cur_step as u32]);
            }
        }
        out.u32(7);
        out.count(self.scripts.len());
        for (name, script) in &self.scripts {
            out.name(name);
            script.write_body(&mut out);
        }
        out.u32(8);
        out.count(self.globals.len());
        for v in &self.globals {
            out.words(v);
        }
        out.u32(9);
        out.words(&self.clock);
        out.words(&[
            10,
            self.guid_counters[0],
            11,
            self.guid_counters[1],
            14,
            self.field_14,
            15,
        ]);
        out.count(self.speakers.len());
        for s in &self.speakers {
            s.write(&mut out);
        }
        out.words(&[17, self.next_effect_id, 12, self.gold as u32]);
        out.bytes(&self.scratch);
        out.words(&self.party_fields);
        out.words(&[self.party.len() as u32, self.selected]);
        for thing in &self.party {
            thing.write(&mut out);
        }
        out.0
    }
}

impl Speaker {
    fn read(input: &mut Input<'_>) -> Result<Self> {
        Ok(Self {
            id: input.u32()?,
            name: input.name()?,
            fields: input.words()?,
            topics: input.list(16, |input| {
                let fields = input.words()?;
                let kind = input.u32()?;
                let value = if kind == 1 {
                    TopicValue::Text(input.name()?)
                } else {
                    TopicValue::Number(input.u32()?)
                };
                let conversation = if input.flag()? {
                    Some(Conversation::read(input)?)
                } else {
                    None
                };
                Ok(Topic {
                    fields,
                    kind,
                    value,
                    conversation,
                })
            })?,
        })
    }
    fn write(&self, out: &mut Output) {
        out.u32(self.id);
        out.name(&self.name);
        out.words(&self.fields);
        out.count(self.topics.len());
        for t in &self.topics {
            out.words(&t.fields);
            out.u32(t.kind);
            match &t.value {
                TopicValue::Text(name) => out.name(name),
                TopicValue::Number(v) => out.u32(*v),
            }
            out.flag(t.conversation.is_some());
            if let Some(c) = &t.conversation {
                c.write(out);
            }
        }
    }
}

impl Conversation {
    fn read(input: &mut Input<'_>) -> Result<Self> {
        input.expect(16)?;
        Ok(Self {
            fields: input.words()?,
            names: [input.name()?, input.name()?, input.name()?, input.name()?],
            speaker: if input.flag()? {
                Some((input.name()?, input.u32()?))
            } else {
                None
            },
            flags: input.list(8, |input| input.words())?,
            items: input.list(48, |input| Ok((input.name()?, input.words()?)))?,
        })
    }
    fn write(&self, out: &mut Output) {
        out.u32(16);
        out.words(&self.fields);
        for name in &self.names {
            out.name(name);
        }
        out.flag(self.speaker.is_some());
        if let Some((name, v)) = &self.speaker {
            out.name(name);
            out.u32(*v);
        }
        out.count(self.flags.len());
        for f in &self.flags {
            out.words(f);
        }
        out.count(self.items.len());
        for (name, v) in &self.items {
            out.name(name);
            out.words(v);
        }
    }
}
