//! Things as the game saves them: the record every thing has, then the record of its kind.
use crate::io::{Result, SaveError};
use crate::stream::{Input, Name, Output};

pub const KIND_ACTOR: u32 = 0;
pub const KIND_ITEM: u32 = 1;
pub const KIND_CONTAINER: u32 = 2;
pub const KIND_DOOR: u32 = 3;
pub const KIND_WEAPON: u32 = 5;
pub const KIND_AMMO: u32 = 6;
pub const KIND_PLAYER: u32 = 7;
pub const KIND_TRIGGER: u32 = 8;

/// Layer values: things made in play, and things of the location's base scene.
pub const LAYER_DYNAMIC: i32 = -1;
pub const LAYER_BASE: i32 = -2;

#[derive(Clone, Debug, PartialEq)]
pub enum ScriptVariable {
    /// A string variable, as stored: its bytes and the terminator.
    Text(Vec<u8>),
    Value {
        kind: u32,
        value: [u8; 12],
    },
}

/// A script attached to a thing, an effect or the campaign.
#[derive(Clone, Debug, PartialEq)]
pub struct Script {
    pub class_name: Name,
    pub guid: u32,
    pub flags: u32,
    pub variables: Vec<ScriptVariable>,
    /// What the script's own save callback wrote.
    pub data: Vec<u8>,
}

impl Script {
    pub(crate) fn read_body(input: &mut Input<'_>, class_name: Name, guid: u32) -> Result<Self> {
        input.expect(28)?;
        let flags = input.u32()?;
        let variables = input.list(4, |input| {
            Ok(match input.u32()? {
                7 => {
                    let len = input.u32()? as usize;
                    ScriptVariable::Text(input.take(len)?.to_vec())
                }
                kind => ScriptVariable::Value {
                    kind,
                    value: input.array()?,
                },
            })
        })?;
        input.expect(29)?;
        let data = input.script_stream(29)?;
        input.expect(29)?;
        Ok(Self {
            class_name,
            guid,
            flags,
            variables,
            data,
        })
    }
    /// A script named with its class and owner, as things and effects keep theirs.
    pub(crate) fn read(input: &mut Input<'_>) -> Result<Self> {
        let class_name = input.name()?;
        let guid = input.u32()?;
        Self::read_body(input, class_name, guid)
    }
    pub(crate) fn write_body(&self, out: &mut Output) {
        out.u32(28);
        out.u32(self.flags);
        out.count(self.variables.len());
        for variable in &self.variables {
            match variable {
                ScriptVariable::Text(text) => {
                    out.u32(7);
                    out.count(text.len());
                    out.bytes(text);
                }
                ScriptVariable::Value { kind, value } => {
                    out.u32(*kind);
                    out.bytes(value);
                }
            }
        }
        out.u32(29);
        out.bytes(&self.data);
        out.u32(29);
    }
    pub(crate) fn write(&self, out: &mut Output) {
        out.name(&self.class_name);
        out.u32(self.guid);
        self.write_body(out);
    }
}

fn read_optional_script(input: &mut Input<'_>) -> Result<Option<Script>> {
    Ok(if input.flag()? {
        Some(Script::read(input)?)
    } else {
        None
    })
}
fn write_optional_script(out: &mut Output, script: &Option<Script>) {
    out.flag(script.is_some());
    if let Some(script) = script {
        script.write(out);
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Movement {
    Still,
    Reset,
    Path(Box<[u8; 144]>),
    Fall(Box<[u8; 72]>),
}

/// How a thing is drawn.
#[derive(Clone, Debug, PartialEq)]
pub enum Render {
    None,
    /// A model kept in the thing's scene file, named by where it sits in it.
    Scene {
        flags: u32,
        scene: Name,
        skin: u32,
        skin_offset: u32,
        model_offset: u32,
    },
    Model {
        flags: u32,
        skin: Option<(Name, u32, u32)>,
        model: Name,
        animation: Option<(Name, u32)>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Attachment {
    pub guid: u32,
    pub kind: u32,
    pub flags: u32,
    pub transform: [f32; 12],
}

/// Makes the record of a thing new to a save from its kind, its guid and the template it is
/// made from.
pub type MakeThing<'a> = &'a dyn Fn(u32, u32, &str) -> Thing;

#[derive(Clone, Debug, PartialEq)]
pub struct Thing {
    pub kind: u32,
    pub guid: u32,
    /// The template the thing is made from.
    pub template: Name,
    /// The key of the thing's description.
    pub description: Name,
    /// The index of the location the thing is in, or -1.
    pub location: i32,
    /// [`LAYER_DYNAMIC`], [`LAYER_BASE`], or the id of the scene it came from.
    pub layer: i32,
    pub sector: i32,
    pub transform: [f32; 12],
    pub previous_transform: [f32; 12],
    pub field_90: u32,
    pub flags: u32,
    pub physics_flags: u32,
    /// Collision shape, radius and height.
    pub shape: [u8; 40],
    pub movement: Movement,
    pub frames: Vec<[u8; 24]>,
    pub motion: Option<Name>,
    /// Where the thing sits among its scene's things.
    pub scene_index: i32,
    pub render: Render,
    pub owner: u32,
    pub attachments: Vec<Attachment>,
    pub script: Option<Script>,
    pub data: ThingData,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ThingData {
    Actor(Box<Actor>),
    Player(Box<Actor>, Box<Player>),
    Item(Item),
    Container {
        flags: u32,
        health: u32,
    },
    Door {
        flags: u32,
    },
    Trigger {
        flags: u32,
        health: u32,
        treasure_class: u32,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum ItemExtra {
    None,
    Weapon { attacks: Vec<u32>, selected: u8 },
    Ammo([u32; 2]),
}

#[derive(Clone, Debug, PartialEq)]
pub struct ItemModifier {
    pub name: Name,
    pub values: [u32; 4],
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub flags: u32,
    pub charges: i32,
    /// What the item is worth.
    pub value: u32,
    /// Which merchants take the item.
    pub sell_mask: u32,
    pub field_21c: u32,
    /// The inventory slot the item is in.
    pub slot: u32,
    /// The cell of the slot's grid it lies in.
    pub grid: [u32; 2],
    pub effects: Vec<[u32; 2]>,
    pub modifiers: Vec<ItemModifier>,
    pub extra: ItemExtra,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Effect {
    pub name: Name,
    pub values: [u32; 10],
    pub script: Option<Script>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Discipline {
    pub name: Name,
    /// Flags, level, quick slot, how many times it was used and the guid of its script.
    pub values: [u32; 5],
}

#[derive(Clone, Debug, PartialEq)]
pub struct Actor {
    pub flags: u32,
    pub flags2: u32,
    pub archetype: u8,
    /// The actor's aura: [`crate::traits::ActorTraits::aura`].
    pub field_1fe: u8,
    /// The treasure class.
    pub field_22c: u32,
    pub field_230: u32,
    /// The text of an aura of the actor's own.
    pub description: Vec<u8>,
    /// The actor's clan.
    pub group: Option<Name>,
    /// Kept only while [`ACTOR_HAS_PORTRAIT`] of the second flags is set.
    pub portrait: Option<Box<[u8; 80]>>,
    /// The actor's team, twice.
    pub field_1ff: u8,
    pub field_200: u8,
    /// Health, maximum health, walking and running speed, two factors and the experience
    /// given for a kill.
    pub vitals: [u32; 7],
    /// The stats and soaks of the actor itself.
    pub base_stats: [u32; 19],
    pub base_soaks: [u32; 10],
    /// The stats and soaks with what the effects on the actor add.
    pub stats: [u32; 19],
    pub soaks: [u32; 10],
    /// The game's time at which a dead actor's body fades, or 0.
    pub body_fades_at: u32,
    pub effects: Vec<Effect>,
    pub inventory: Vec<Thing>,
    pub held: Option<Thing>,
    pub unarmed: Option<Thing>,
    /// The weapon a script made the actor fight with in place of its own; kept only while
    /// [`ACTOR_WEAPON_OVERRIDDEN`] of the second flags is set.
    pub worn: Option<Thing>,
    /// The guids of the things equipped in the actor's slots.
    pub equipped: [u32; 6],
    pub disciplines: Vec<Discipline>,
    /// "..." when none is selected. The game never leaves it empty, so an empty one marks a
    /// record that has nothing of its actor's template yet. Such a record keeps the current
    /// stats and soaks before those of the actor itself.
    pub selected_discipline: Name,
    /// The template of the shape the actor took, and the flags it took it with.
    pub shape: Option<(Name, u32)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Player {
    pub display_name: Name,
    pub xp: i32,
    pub total_xp: i32,
    /// The model of the head, which scripts may change.
    pub head_model: Option<Name>,
    pub field_494: Name,
    pub field_4b4: u8,
    pub field_4b5: u8,
}

/// What scripts may change of how a thing looks and moves. `None` says nothing of it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Look {
    pub model: Option<String>,
    /// The file of the motions and sounds the thing has.
    pub motion_set: Option<String>,
}

impl Look {
    pub(crate) fn read(thing: &Thing) -> Self {
        Self {
            model: match &thing.render {
                Render::Model { model, .. } => Some(model.text()),
                _ => None,
            },
            motion_set: thing.motion.as_ref().map(Name::text),
        }
    }

    /// Writes what is known of the look, leaving a name that did not change as it is stored.
    pub(crate) fn write(&self, thing: &mut Thing) {
        let differs =
            |stored: &Name, name: &String| !stored.text().eq_ignore_ascii_case(name.as_str());
        if let (Render::Model { model, .. }, Some(name)) = (&mut thing.render, &self.model)
            && differs(model, name)
        {
            *model = Name::new(name);
        }
        if let Some(name) = &self.motion_set
            && thing
                .motion
                .as_ref()
                .is_none_or(|stored| differs(stored, name))
        {
            thing.motion = Some(Name::new(name));
        }
    }
}

impl Thing {
    pub fn is_actor(&self) -> bool {
        matches!(self.data, ThingData::Actor(_) | ThingData::Player(..))
    }
    pub fn actor(&self) -> Option<&Actor> {
        match &self.data {
            ThingData::Actor(actor) | ThingData::Player(actor, _) => Some(actor),
            _ => None,
        }
    }
    pub fn actor_mut(&mut self) -> Option<&mut Actor> {
        match &mut self.data {
            ThingData::Actor(actor) | ThingData::Player(actor, _) => Some(actor),
            _ => None,
        }
    }
    pub fn item(&self) -> Option<&Item> {
        match &self.data {
            ThingData::Item(item) => Some(item),
            _ => None,
        }
    }
    pub fn item_mut(&mut self) -> Option<&mut Item> {
        match &mut self.data {
            ThingData::Item(item) => Some(item),
            _ => None,
        }
    }
    pub fn position(&self) -> [f32; 3] {
        [self.transform[9], self.transform[10], self.transform[11]]
    }

    pub(crate) fn read(input: &mut Input<'_>) -> Result<Self> {
        let kind = input.u32()?;
        if !matches!(kind, 0..=3 | 5..=8) {
            return Err(SaveError("Unknown thing kind"));
        }
        input.expect(30)?;
        let guid = input.u32()?;
        let template = input.name()?;
        let description = input.name()?;
        let location = input.i32()?;
        let layer = input.i32()?;
        let sector = input.i32()?;
        let transform = input.floats()?;
        let previous_transform = input.floats()?;
        let field_90 = input.u32()?;
        let flags = input.u32()?;
        let physics_flags = input.u32()?;
        let shape = input.array()?;
        let movement = match input.u32()? {
            0 => Movement::Still,
            1 => Movement::Reset,
            2 => Movement::Path(Box::new(input.array()?)),
            3 => Movement::Fall(Box::new(input.array()?)),
            _ => return Err(SaveError("Unknown movement")),
        };
        let frames = input.list(24, |input| input.array())?;
        let motion = if input.flag()? {
            Some(input.name()?)
        } else {
            None
        };
        let scene_index = input.i32()?;
        input.expect(31)?;
        let render = match input.u32()? {
            0 => Render::None,
            1 => Render::Scene {
                flags: input.u32()?,
                scene: input.name()?,
                skin: input.u32()?,
                skin_offset: input.u32()?,
                model_offset: input.u32()?,
            },
            2 => {
                let flags = input.u32()?;
                let skin = if input.flag()? {
                    Some((input.name()?, input.u32()?, input.u32()?))
                } else {
                    None
                };
                let model = input.name()?;
                let animation = if input.flag()? {
                    Some((input.name()?, input.u32()?))
                } else {
                    None
                };
                Render::Model {
                    flags,
                    skin,
                    model,
                    animation,
                }
            }
            _ => return Err(SaveError("Unknown render record")),
        };
        input.expect(33)?;
        input.expect(34)?;
        input.expect(35)?;
        let owner = input.u32()?;
        let attachments = input.list(60, |input| {
            Ok(Attachment {
                guid: input.u32()?,
                kind: input.u32()?,
                flags: input.u32()?,
                transform: input.floats()?,
            })
        })?;
        input.expect(32)?;
        let script = read_optional_script(input)?;
        let data = match kind {
            KIND_ACTOR => ThingData::Actor(Box::new(Actor::read(input)?)),
            KIND_PLAYER => {
                let actor = Actor::read(input)?;
                ThingData::Player(Box::new(actor), Box::new(Player::read(input)?))
            }
            KIND_ITEM | KIND_WEAPON | KIND_AMMO => ThingData::Item(Item::read(input, kind)?),
            KIND_CONTAINER => {
                input.expect(47)?;
                ThingData::Container {
                    flags: input.u32()?,
                    health: input.u32()?,
                }
            }
            KIND_DOOR => {
                input.expect(48)?;
                ThingData::Door {
                    flags: input.u32()?,
                }
            }
            _ => {
                input.expect(49)?;
                ThingData::Trigger {
                    flags: input.u32()?,
                    health: input.u32()?,
                    treasure_class: input.u32()?,
                }
            }
        };
        Ok(Self {
            kind,
            guid,
            template,
            description,
            location,
            layer,
            sector,
            transform,
            previous_transform,
            field_90,
            flags,
            physics_flags,
            shape,
            movement,
            frames,
            motion,
            scene_index,
            render,
            owner,
            attachments,
            script,
            data,
        })
    }

    pub(crate) fn write(&self, out: &mut Output) {
        out.u32(self.kind);
        out.u32(30);
        out.u32(self.guid);
        out.name(&self.template);
        out.name(&self.description);
        out.i32(self.location);
        out.i32(self.layer);
        out.i32(self.sector);
        out.floats(&self.transform);
        out.floats(&self.previous_transform);
        out.u32(self.field_90);
        out.u32(self.flags);
        out.u32(self.physics_flags);
        out.bytes(&self.shape);
        match &self.movement {
            Movement::Still => out.u32(0),
            Movement::Reset => out.u32(1),
            Movement::Path(data) => {
                out.u32(2);
                out.bytes(&data[..]);
            }
            Movement::Fall(data) => {
                out.u32(3);
                out.bytes(&data[..]);
            }
        }
        out.count(self.frames.len());
        for frame in &self.frames {
            out.bytes(frame);
        }
        out.flag(self.motion.is_some());
        if let Some(motion) = &self.motion {
            out.name(motion);
        }
        out.i32(self.scene_index);
        out.u32(31);
        match &self.render {
            Render::None => out.u32(0),
            Render::Scene {
                flags,
                scene,
                skin,
                skin_offset,
                model_offset,
            } => {
                out.u32(1);
                out.u32(*flags);
                out.name(scene);
                out.words(&[*skin, *skin_offset, *model_offset]);
            }
            Render::Model {
                flags,
                skin,
                model,
                animation,
            } => {
                out.u32(2);
                out.u32(*flags);
                out.flag(skin.is_some());
                if let Some((name, a, b)) = skin {
                    out.name(name);
                    out.words(&[*a, *b]);
                }
                out.name(model);
                out.flag(animation.is_some());
                if let Some((name, flags)) = animation {
                    out.name(name);
                    out.u32(*flags);
                }
            }
        }
        out.words(&[33, 34, 35, self.owner]);
        out.count(self.attachments.len());
        for a in &self.attachments {
            out.words(&[a.guid, a.kind, a.flags]);
            out.floats(&a.transform);
        }
        out.u32(32);
        write_optional_script(out, &self.script);
        match &self.data {
            ThingData::Actor(actor) => actor.write(out),
            ThingData::Player(actor, player) => {
                actor.write(out);
                player.write(out);
            }
            ThingData::Item(item) => item.write(out),
            ThingData::Container { flags, health } => out.words(&[47, *flags, *health]),
            ThingData::Door { flags } => out.words(&[48, *flags]),
            ThingData::Trigger {
                flags,
                health,
                treasure_class,
            } => out.words(&[49, *flags, *health, *treasure_class]),
        }
    }
}

impl Item {
    fn read(input: &mut Input<'_>, kind: u32) -> Result<Self> {
        input.expect(44)?;
        let flags = input.u32()?;
        let charges = input.i32()?;
        let value = input.u32()?;
        let sell_mask = input.u32()?;
        let field_21c = input.u32()?;
        let slot = input.u32()?;
        let grid = input.words()?;
        let effects = input.list(8, |input| input.words())?;
        let modifiers = input.list(48, |input| {
            Ok(ItemModifier {
                name: input.name()?,
                values: input.words()?,
            })
        })?;
        let extra = match kind {
            KIND_WEAPON => {
                input.expect(45)?;
                let count = input.u8()?;
                let attacks = (0..count).map(|_| input.u32()).collect::<Result<_>>()?;
                ItemExtra::Weapon {
                    attacks,
                    selected: input.u8()?,
                }
            }
            KIND_AMMO => {
                input.expect(46)?;
                ItemExtra::Ammo(input.words()?)
            }
            _ => ItemExtra::None,
        };
        Ok(Self {
            flags,
            charges,
            value,
            sell_mask,
            field_21c,
            slot,
            grid,
            effects,
            modifiers,
            extra,
        })
    }
    fn write(&self, out: &mut Output) {
        out.u32(44);
        out.u32(self.flags);
        out.i32(self.charges);
        out.words(&[
            self.value,
            self.sell_mask,
            self.field_21c,
            self.slot,
            self.grid[0],
            self.grid[1],
        ]);
        out.count(self.effects.len());
        for e in &self.effects {
            out.words(e);
        }
        out.count(self.modifiers.len());
        for m in &self.modifiers {
            out.name(&m.name);
            out.words(&m.values);
        }
        match &self.extra {
            ItemExtra::None => {}
            ItemExtra::Weapon { attacks, selected } => {
                out.u32(45);
                out.u8(attacks.len() as u8);
                out.words(attacks);
                out.u8(*selected);
            }
            ItemExtra::Ammo(values) => {
                out.u32(46);
                out.words(values);
            }
        }
    }
}

fn read_held(input: &mut Input<'_>) -> Result<Option<Thing>> {
    let guid = input.u32()?;
    if guid == 0 {
        return Ok(None);
    }
    let thing = Thing::read(input)?;
    if thing.guid != guid {
        return Err(SaveError("Mismatched held thing"));
    }
    Ok(Some(thing))
}
fn write_held(out: &mut Output, thing: &Option<Thing>) {
    match thing {
        Some(thing) => {
            out.u32(thing.guid);
            thing.write(out);
        }
        None => out.u32(0),
    }
}

impl Actor {
    fn read(input: &mut Input<'_>) -> Result<Self> {
        input.expect(36)?;
        let flags = input.u32()?;
        let flags2 = input.u32()?;
        let archetype = input.u8()?;
        let field_1fe = input.u8()?;
        let field_22c = input.u32()?;
        let field_230 = input.u32()?;
        let len = input.u32()? as usize;
        let description = input.take(len)?.to_vec();
        let group = if input.flag()? {
            Some(input.name()?)
        } else {
            None
        };
        let portrait = if flags2 & ACTOR_HAS_PORTRAIT != 0 {
            Some(Box::new(input.array()?))
        } else {
            None
        };
        let field_1ff = input.u8()?;
        let field_200 = input.u8()?;
        let vitals = input.words()?;
        let mut base_stats = input.words()?;
        let mut base_soaks = input.words()?;
        let mut stats = input.words()?;
        let mut soaks = input.words()?;
        let body_fades_at = input.u32()?;
        input.expect(38)?;
        input.expect(39)?;
        let effects = input.list(44, |input| {
            Ok(Effect {
                name: input.name()?,
                values: input.words()?,
                script: read_optional_script(input)?,
            })
        })?;
        input.expect(41)?;
        let inventory = input.list(244, Thing::read)?;
        let held = read_held(input)?;
        let unarmed = read_held(input)?;
        let worn = read_held(input)?;
        let equipped = input.words()?;
        input.expect(40)?;
        let disciplines = input.list(52, |input| {
            Ok(Discipline {
                name: input.name()?,
                values: input.words()?,
            })
        })?;
        let selected_discipline = input.name()?;
        if selected_discipline.is_empty() {
            std::mem::swap(&mut base_stats, &mut stats);
            std::mem::swap(&mut base_soaks, &mut soaks);
        }
        input.expect(41)?;
        let shape = if input.flag()? {
            Some((input.name()?, input.u32()?))
        } else {
            None
        };
        Ok(Self {
            flags,
            flags2,
            archetype,
            field_1fe,
            field_22c,
            field_230,
            description,
            group,
            portrait,
            field_1ff,
            field_200,
            vitals,
            base_stats,
            base_soaks,
            stats,
            soaks,
            body_fades_at,
            effects,
            inventory,
            held,
            unarmed,
            worn,
            equipped,
            disciplines,
            selected_discipline,
            shape,
        })
    }
    fn write(&self, out: &mut Output) {
        out.words(&[36, self.flags, self.flags2]);
        out.u8(self.archetype);
        out.u8(self.field_1fe);
        out.words(&[self.field_22c, self.field_230]);
        out.count(self.description.len());
        out.bytes(&self.description);
        out.flag(self.group.is_some());
        if let Some(group) = &self.group {
            out.name(group);
        }
        if self.flags2 & ACTOR_HAS_PORTRAIT != 0 {
            out.bytes(self.portrait.as_deref().unwrap_or(&[0; 80]));
        }
        out.u8(self.field_1ff);
        out.u8(self.field_200);
        out.words(&self.vitals);
        let base = (&self.base_stats, &self.base_soaks);
        let current = (&self.stats, &self.soaks);
        let blocks = if self.selected_discipline.is_empty() {
            [current, base]
        } else {
            [base, current]
        };
        for (stats, soaks) in blocks {
            out.words(stats);
            out.words(soaks);
        }
        out.words(&[self.body_fades_at, 38, 39]);
        out.count(self.effects.len());
        for effect in &self.effects {
            out.name(&effect.name);
            out.words(&effect.values);
            write_optional_script(out, &effect.script);
        }
        out.u32(41);
        out.count(self.inventory.len());
        for thing in &self.inventory {
            thing.write(out);
        }
        write_held(out, &self.held);
        write_held(out, &self.unarmed);
        write_held(out, &self.worn);
        out.words(&self.equipped);
        out.u32(40);
        out.count(self.disciplines.len());
        for d in &self.disciplines {
            out.name(&d.name);
            out.words(&d.values);
        }
        out.name(&self.selected_discipline);
        out.u32(41);
        out.flag(self.shape.is_some());
        if let Some((name, value)) = &self.shape {
            out.name(name);
            out.u32(*value);
        }
    }
    pub fn health(&self) -> (u32, u32) {
        (self.vitals[0], self.vitals[1])
    }
}

impl Player {
    fn read(input: &mut Input<'_>) -> Result<Self> {
        input.expect(43)?;
        Ok(Self {
            display_name: input.name()?,
            xp: input.i32()?,
            total_xp: input.i32()?,
            head_model: if input.flag()? {
                Some(input.name()?)
            } else {
                None
            },
            field_494: input.name()?,
            field_4b4: input.u8()?,
            field_4b5: input.u8()?,
        })
    }
    fn write(&self, out: &mut Output) {
        out.u32(43);
        out.name(&self.display_name);
        out.i32(self.xp);
        out.i32(self.total_xp);
        out.flag(self.head_model.is_some());
        if let Some(head) = &self.head_model {
            out.name(head);
        }
        out.name(&self.field_494);
        out.u8(self.field_4b4);
        out.u8(self.field_4b5);
    }
}

fn words_bytes<const N: usize>(words: &[u32]) -> [u8; N] {
    let mut out = [0; N];
    for (dst, w) in out.chunks_exact_mut(4).zip(words) {
        dst.copy_from_slice(&w.to_le_bytes());
    }
    out
}

/// A transform turned `yaw` degrees about the vertical axis and placed at `position`.
pub fn yaw_transform(position: [f32; 3], yaw: f32) -> [f32; 12] {
    let (s, c) = yaw.to_radians().sin_cos();
    [
        c,
        s,
        0.,
        -s,
        c,
        0.,
        0.,
        0.,
        1.,
        position[0],
        position[1],
        position[2],
    ]
}

/// The turn about the vertical axis of a transform, in degrees.
pub fn transform_yaw(transform: &[f32; 12]) -> f32 {
    transform[1].atan2(transform[0]).to_degrees()
}

/// Set in an actor's second flags when its record holds a portrait.
const ACTOR_HAS_PORTRAIT: u32 = 0x800;

/// Set in an actor's second flags while a script makes it fight with a weapon in place of its
/// own.
pub const ACTOR_WEAPON_OVERRIDDEN: u32 = 0x4;
/// Set in the thing's flags once it has been placed in a world. The game then neither places
/// it again nor gives an actor the effects it starts with.
pub const THING_PLACED: u32 = 0x1000_0000;

/// How a thing that is put nowhere in particular is first placed.
pub(crate) const AT_ORIGIN: [f32; 12] = [1., 0., 0., 0., 1., 0., 0., 0., 1., 0., 0., 0.];

impl Thing {
    /// A thing made in play from a template: nowhere yet, drawn as the template says.
    pub fn new(kind: u32, guid: u32, template: &str) -> Self {
        let transform = yaw_transform([0.; 3], 0.);
        let data = match kind {
            KIND_ACTOR => ThingData::Actor(Box::new(Actor::new(None))),
            KIND_PLAYER => ThingData::Player(
                Box::new(Actor::new(Some(Thing::new(
                    KIND_WEAPON,
                    guid.wrapping_sub(1),
                    "punch",
                )))),
                Box::new(Player::new(template)),
            ),
            KIND_CONTAINER => ThingData::Container {
                flags: 0,
                health: 0,
            },
            KIND_DOOR => ThingData::Door { flags: 0 },
            KIND_TRIGGER => ThingData::Trigger {
                flags: 0,
                health: 0,
                treasure_class: 0,
            },
            _ => ThingData::Item(Item::new(kind)),
        };
        let actor = matches!(kind, KIND_ACTOR | KIND_PLAYER);
        let (radius, height) = if actor { (32f32, 128f32) } else { (14., 6.) };
        Self {
            kind,
            guid,
            template: Name::new(template),
            description: Name::new(&template.to_ascii_uppercase()),
            location: -1,
            layer: LAYER_DYNAMIC,
            sector: -1,
            transform,
            previous_transform: AT_ORIGIN,
            field_90: 0,
            flags: if actor { 0x1600_0000 } else { 0x1000_0000 },
            physics_flags: if actor { 12 } else { 0 },
            shape: words_bytes(&[2, radius.to_bits(), 0, height.to_bits()]),
            movement: if actor {
                Movement::Reset
            } else {
                Movement::Still
            },
            frames: Vec::new(),
            motion: None,
            scene_index: 0,
            render: Render::None,
            owner: 0,
            attachments: Vec::new(),
            script: None,
            data,
        }
    }
}

impl Item {
    fn new(kind: u32) -> Self {
        Self {
            flags: 0,
            charges: 0,
            value: 0,
            sell_mask: 0,
            field_21c: 0,
            slot: 0,
            grid: [0; 2],
            effects: Vec::new(),
            modifiers: Vec::new(),
            extra: match kind {
                KIND_WEAPON => ItemExtra::Weapon {
                    attacks: Vec::new(),
                    selected: 0,
                },
                KIND_AMMO => ItemExtra::Ammo([0; 2]),
                _ => ItemExtra::None,
            },
        }
    }
}

impl Actor {
    /// A fresh actor, before its template says anything of it. Players fight with their fists
    /// when they hold nothing.
    fn new(unarmed: Option<Thing>) -> Self {
        Self {
            flags: 0x2100_8000,
            flags2: 0x1000,
            archetype: 2,
            field_1fe: 0,
            field_22c: 0,
            field_230: 0,
            description: Vec::new(),
            group: None,
            portrait: None,
            field_1ff: 8,
            field_200: 8,
            vitals: [
                100f32.to_bits(),
                100f32.to_bits(),
                0,
                0,
                1f32.to_bits(),
                1f32.to_bits(),
                0,
            ],
            base_stats: [20f32.to_bits(); 19],
            base_soaks: [0; 10],
            stats: [20f32.to_bits(); 19],
            soaks: [0; 10],
            body_fades_at: 0,
            effects: Vec::new(),
            inventory: Vec::new(),
            held: None,
            unarmed,
            worn: None,
            equipped: [0; 6],
            disciplines: Vec::new(),
            selected_discipline: Name::default(),
            shape: None,
        }
    }
}

impl Player {
    fn new(display_name: &str) -> Self {
        Self {
            display_name: Name::new(display_name),
            xp: 0,
            total_xp: 0,
            head_model: None,
            field_494: Name::default(),
            field_4b4: 0,
            field_4b5: 0,
        }
    }
}
