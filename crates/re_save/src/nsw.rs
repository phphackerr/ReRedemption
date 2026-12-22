//! A location's world as the game's state needs it: its things, and the timers and
//! captures of their scripts.
use crate::io::{Result, SaveError, ensure};
use crate::path::PathState;
use crate::stream::Name;
use crate::thing::{
    KIND_ACTOR, KIND_AMMO, KIND_CONTAINER, KIND_DOOR, KIND_ITEM, KIND_PLAYER, KIND_TRIGGER,
    KIND_WEAPON, LAYER_BASE, LAYER_DYNAMIC, Look, MakeThing, Movement, Render, Script,
    ScriptVariable, THING_PLACED, Thing, ThingData,
};
use crate::traits::{ActorTraits, PlayerTraits};
use crate::world::{SceneHeader, Sector, World};
use re_formats::{NilWorld, NsdScene, NsdThing};
mod scripts;
pub use crate::world::{Capture, Timer};
pub use scripts::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SceneLayer {
    Dynamic,
    Base,
    Location,
}

impl SceneLayer {
    fn from_value(layer: i32) -> Option<Self> {
        match layer {
            LAYER_DYNAMIC => Some(Self::Dynamic),
            LAYER_BASE => Some(Self::Base),
            0 => Some(Self::Location),
            _ => None,
        }
    }
    fn value(self) -> i32 {
        match self {
            Self::Dynamic => LAYER_DYNAMIC,
            Self::Base => LAYER_BASE,
            Self::Location => 0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct SavedScript {
    pub class_name: String,
    pub guid: u32,
    pub data: Vec<u8>,
}

#[derive(Clone, Copy, Debug)]
pub struct ActorState {
    pub flags: i32,
    pub flags2: i32,
    pub stats: [u32; 19],
    pub base_stats: [u32; 19],
}

/// A thing of the world, with the fields the game's state reads and changes.
pub struct WorldObject {
    /// Where the thing is among the world's things.
    slot: usize,
    pub kind: u32,
    pub charges: Option<i32>,
    pub actor: Option<ActorState>,
    /// The guid of the weapon an actor fights with when it holds none.
    pub unarmed: Option<u32>,
    /// The guids of what an actor has on: [`crate::thing::Actor::equipped`].
    pub equipped: [u32; 6],
    /// The guid and template of the weapon a script made an actor fight with in place of its
    /// own.
    pub override_weapon: Option<crate::nsg::OverrideWeapon>,
    /// The template of the shape an actor took, and the flags it took it with.
    pub shape: Option<(String, u32)>,
    pub look: Look,
    /// Where a thing that goes between the frames of its scene is on its way.
    pub path: Option<PathState>,
    /// The flags of an item.
    pub item_flags: Option<u32>,
    /// What play made of an item besides.
    pub item: crate::nsg::ItemState,
    /// What an actor carries; editing it changes what the actor is saved with.
    pub inventory: Option<Vec<crate::nsg::ItemUpdate>>,
    /// The effects on an actor; editing them changes what the actor is saved with.
    pub effects: Option<Vec<crate::nsg::EffectState>>,
    /// What an actor is past its stats.
    pub traits: Option<ActorTraits>,
    /// What a player is besides an actor.
    pub player: Option<PlayerTraits>,
    /// The experience a player has to spend and has been given in all.
    pub experience: Option<(i32, i32)>,
    pub guid: u32,
    pub script: Option<SavedScript>,
    pub name: String,
    pub index: usize,
    pub layer: SceneLayer,
    pub position: [f32; 3],
    pub sector: u32,
    pub basis: [[f32; 3]; 3],
    /// How the thing stood when it was first put in the world.
    pub placed: [f32; 12],
    pub flags: i32,
    /// The game time at which the thing is taken from the world, or 0.
    pub expires_at: u32,
    pub render_flags: Option<i32>,
    /// What others run into: the kind of the shape and the bits of its radius and height.
    pub collision: (i32, u32, u32),
    /// The clip a thing stays at the end of, and the flags the clip plays with.
    pub pose: Option<(String, u32)>,
    /// The key of the text that describes the thing.
    pub description: String,
    pub container: Option<(i32, u32)>,
    pub health: Option<(u32, u32)>,
}

pub struct NswFile {
    pub objects: Vec<WorldObject>,
    pub timers: Vec<Timer>,
    pub captures: Vec<Capture>,
    world: World,
    current: usize,
}

impl NswFile {
    /// Whether every object of the world matched one in the running scene, so that a scene
    /// object the world lacks was taken or destroyed.
    pub fn has_complete_scene(&self, matched: usize) -> bool {
        matched > 0 && matched == self.world.things.len()
    }
    pub fn world(&self) -> &World {
        &self.world
    }
}

/// The record of a scene's thing that names the class of what it leaves.
const SCENE_TREASURE_CLASS: u32 = 0x5c;

/// The kind of collision that goes by the corners of a thing's model.
const COLLIDES_AS_BOX: i32 = 3;

fn collision(shape: &[u8; 40]) -> (i32, u32, u32) {
    let word = |n: usize| std::array::from_fn(|byte| shape[n * 4 + byte]);
    (
        i32::from_le_bytes(word(0)),
        u32::from_le_bytes(word(1)),
        u32::from_le_bytes(word(3)),
    )
}

fn set_collision(shape: &mut [u8; 40], (kind, radius, height): (i32, u32, u32)) {
    shape[..4].copy_from_slice(&kind.to_le_bytes());
    shape[4..8].copy_from_slice(&radius.to_le_bytes());
    shape[12..16].copy_from_slice(&height.to_le_bytes());
}

fn render_flags(render: &Render) -> Option<i32> {
    match render {
        Render::None => None,
        Render::Scene { flags, .. } | Render::Model { flags, .. } => Some(*flags as i32),
    }
}

/// Writes the clip a thing stays at the end of. One it was saved in keeps its record.
fn set_pose(record: &mut Option<(Name, u32)>, pose: Option<&(String, u32)>) {
    match (record.as_mut(), pose) {
        (Some((clip, saved)), Some((name, flags))) if clip.text().eq_ignore_ascii_case(name) => {
            *saved = *flags;
        }
        _ => *record = pose.map(|(name, flags)| (Name::new(name), *flags)),
    }
}

impl WorldObject {
    fn new(slot: usize, thing: &Thing, layer: SceneLayer) -> Self {
        let t = &thing.transform;
        let (actor, health) = match (&thing.data, thing.kind) {
            (ThingData::Actor(a), KIND_ACTOR) | (ThingData::Player(a, _), KIND_PLAYER) => (
                Some(ActorState {
                    flags: a.flags as i32,
                    flags2: a.flags2 as i32,
                    stats: a.stats,
                    base_stats: a.base_stats,
                }),
                Some((a.vitals[0], a.vitals[1])),
            ),
            _ => (None, None),
        };
        Self {
            slot,
            kind: thing.kind,
            charges: thing.item().map(|i| i.charges),
            actor,
            unarmed: thing
                .actor()
                .and_then(|actor| actor.unarmed.as_ref())
                .map(|weapon| weapon.guid),
            equipped: thing.actor().map_or([0; 6], |actor| actor.equipped),
            inventory: thing.actor().map(crate::nsg::ItemUpdate::carried),
            effects: thing.actor().map(crate::nsg::effect_states),
            traits: thing.actor().and_then(ActorTraits::read),
            player: match &thing.data {
                ThingData::Player(_, player) => Some(PlayerTraits::read(player)),
                _ => None,
            },
            experience: match &thing.data {
                ThingData::Player(_, player) => Some((player.xp, player.total_xp)),
                _ => None,
            },
            override_weapon: thing.actor().and_then(|actor| {
                actor
                    .worn
                    .as_ref()
                    .filter(|_| actor.flags2 & crate::thing::ACTOR_WEAPON_OVERRIDDEN != 0)
                    .map(crate::nsg::OverrideWeapon::read)
            }),
            shape: thing.actor().and_then(|actor| {
                actor
                    .shape
                    .as_ref()
                    .map(|(name, flags)| (name.text(), *flags))
            }),
            look: Look::read(thing),
            path: match &thing.movement {
                Movement::Path(bytes) => Some(PathState::read(bytes)),
                _ => None,
            },
            item_flags: thing.item().map(|item| item.flags),
            item: crate::nsg::ItemState {
                thing_flags: None,
                ..crate::nsg::ItemState::read(thing)
            },
            guid: thing.guid,
            script: thing.script.as_ref().map(|s| SavedScript {
                class_name: s.class_name.text(),
                guid: s.guid,
                data: s.data.clone(),
            }),
            name: thing.template.text(),
            index: thing.scene_index as usize,
            layer,
            position: thing.position(),
            sector: thing.sector as u32,
            basis: [[t[0], t[1], t[2]], [t[3], t[4], t[5]], [t[6], t[7], t[8]]],
            placed: thing.previous_transform,
            flags: thing.flags as i32,
            expires_at: thing.field_90,
            render_flags: render_flags(&thing.render),
            collision: collision(&thing.shape),
            pose: match &thing.render {
                Render::Model {
                    animation: Some((clip, flags)),
                    ..
                } => Some((clip.text(), *flags)),
                _ => None,
            },
            description: thing.description.text(),
            container: match thing.data {
                ThingData::Container { flags, health }
                | ThingData::Trigger { flags, health, .. } => Some((flags as i32, health)),
                _ => None,
            },
            health,
        }
    }

    /// Writes the fields back, leaving the stored bits of a value that did not change.
    fn apply(&self, thing: &mut Thing, make: MakeThing) {
        thing.sector = self.sector as i32;
        self.look.write(thing);
        self.item.write(thing);
        if let (Movement::Path(bytes), Some(path)) = (&mut thing.movement, &self.path) {
            path.write(bytes);
        }
        for (i, &v) in self.basis.iter().flatten().enumerate() {
            if (thing.transform[i] - v).abs() > 1e-5 {
                thing.transform[i] = v;
            }
        }
        for (i, &v) in self.position.iter().enumerate() {
            if thing.transform[9 + i] != v {
                thing.transform[9 + i] = v;
            }
        }
        set_collision(&mut thing.shape, self.collision);
        thing.flags = self.flags as u32;
        thing.field_90 = self.expires_at;
        if let (Some(value), Render::Scene { flags, .. } | Render::Model { flags, .. }) =
            (self.render_flags, &mut thing.render)
        {
            *flags = value as u32;
        }
        if let Render::Model { animation, .. } = &mut thing.render {
            set_pose(animation, self.pose.as_ref());
        }
        if thing.description.text() != self.description {
            thing.description = Name::new(&self.description);
        }
        if let Some(script) = &self.script
            && let Some(saved) = &mut thing.script
        {
            saved.data.clone_from(&script.data);
        }
        if let (ThingData::Player(_, player), Some((xp, total_xp))) =
            (&mut thing.data, self.experience)
        {
            player.xp = xp;
            player.total_xp = total_xp;
        }
        if let (ThingData::Player(_, player), Some(traits)) = (&mut thing.data, &self.player) {
            traits.write(player);
        }
        match &mut thing.data {
            ThingData::Item(item) => {
                if let Some(charges) = self.charges {
                    item.charges = charges;
                }
                if let Some(flags) = self.item_flags {
                    item.flags = flags;
                }
            }
            ThingData::Container { flags, health } | ThingData::Trigger { flags, health, .. } => {
                if let Some((f, h)) = self.container {
                    *flags = f as u32;
                    *health = h;
                }
            }
            ThingData::Actor(actor) | ThingData::Player(actor, _) => {
                if let Some(state) = &self.actor {
                    actor.flags = state.flags as u32;
                    actor.flags2 = state.flags2 as u32;
                    actor.stats = state.stats;
                    actor.base_stats = state.base_stats;
                }
                if let Some((hp, max)) = self.health {
                    actor.vitals[0] = hp;
                    actor.vitals[1] = max;
                }
                crate::nsg::set_override_and_shape(
                    actor,
                    self.override_weapon.as_ref(),
                    self.shape.as_ref(),
                    make,
                );
                actor.equipped = self.equipped;
                if let Some(traits) = &self.traits {
                    traits.write(actor);
                }
                if let Some(items) = &self.inventory {
                    // What cannot be written leaves the actor with what it was saved with.
                    let _ = crate::nsg::merge_inventory(actor, items, make);
                }
                if let Some(effects) = &self.effects
                    && *effects != crate::nsg::effect_states(actor)
                {
                    actor.effects =
                        crate::nsg::merge_effects(std::mem::take(&mut actor.effects), effects);
                }
            }
            _ => {}
        }
    }
}

pub fn validate_nsw(bytes: &[u8]) -> Result<()> {
    World::parse(bytes).map(|_| ())
}

/// The things of the world that are in the location `current`.
pub fn parse_nsw(bytes: &[u8], current: usize) -> Result<NswFile> {
    let world = World::parse(bytes)?;
    Ok(NswFile {
        objects: objects(&world.things, current).collect(),
        timers: world.timers.clone(),
        captures: world.captures.clone(),
        world,
        current,
    })
}

fn objects(things: &[Thing], current: usize) -> impl Iterator<Item = WorldObject> + '_ {
    things
        .iter()
        .enumerate()
        .filter(move |(_, t)| t.location == current as i32)
        .filter_map(|(i, t)| Some(WorldObject::new(i, t, SceneLayer::from_value(t.layer)?)))
}

fn edit_things(
    things: &mut [Thing],
    current: usize,
    make: MakeThing,
    mut edit: impl FnMut(&mut WorldObject),
) {
    for mut object in objects(things, current).collect::<Vec<_>>() {
        edit(&mut object);
        object.apply(&mut things[object.slot], make);
    }
}

/// Changes the things of a world through their fields, keeping the rest as it was.
pub fn update_nsw(
    bytes: &mut Vec<u8>,
    current: usize,
    mut edit: impl FnMut(&mut WorldObject),
) -> Result<()> {
    let mut world = World::parse(bytes)?;
    edit_things(&mut world.things, current, &Thing::new, &mut edit);
    *bytes = world.to_bytes();
    Ok(())
}

pub enum ScriptArgument {
    Text(String),
    Value { kind: u32, value: u32 },
}
/// A script new to the world.
pub struct ScriptState {
    pub guid: u32,
    pub class_name: String,
    /// What the script was constructed with. The game reads as many as the constructor of the
    /// class takes, whatever the save says of their number.
    pub arguments: Vec<ScriptArgument>,
    pub data: Vec<u8>,
}

pub struct ObjectRecord<'a> {
    pub name: &'a str,
    pub description: Option<&'a str>,
    pub kind: u32,
    pub guid: u32,
    pub layer: SceneLayer,
    /// The name of the scene file the thing is from.
    pub scene_name: &'a str,
    pub source: Option<&'a NsdThing>,
    pub index: usize,
    pub sector: Option<u32>,
    pub matrix: [f32; 12],
    /// How the thing stood when it was first put in the world.
    pub placed: [f32; 12],
    /// Where a thing that goes between the frames of its scene is on its way.
    pub path: PathState,
    pub flags: i32,
    /// The game time at which the thing is taken from the world, or 0.
    pub expires_at: u32,
    /// What a thing that falls has of its fall's flags, if not what its template gives.
    pub fall_flags: Option<i32>,
    pub collision: i32,
    pub radius: u32,
    pub height: u32,
    pub model: Option<&'a str>,
    /// The file of motions and sounds a script gave the thing.
    pub motion_set: Option<&'a str>,
    pub render_flags: i32,
    /// The corners of the thing's model.
    pub bounds: Option<([f32; 3], [f32; 3])>,
    /// [`WorldObject::pose`].
    pub pose: Option<(String, u32)>,
    pub script: Option<ScriptState>,
    pub actor: Option<ActorState>,
    /// The guid and template of the weapon an actor fights with when it holds none.
    pub unarmed: Option<(u32, &'a str)>,
    /// The guids of what an actor has on: [`crate::thing::Actor::equipped`]. With no current
    /// weapon there, the actor fights with its unarmed one.
    pub equipped: [u32; 6],
    /// The guid and template of the weapon a script made an actor fight with in place of its
    /// own.
    pub override_weapon: Option<crate::nsg::OverrideWeapon>,
    /// The template of the shape an actor took, and the flags it took it with.
    pub shape: Option<(String, u32)>,
    /// What an actor carries.
    pub inventory: Vec<crate::nsg::ItemUpdate>,
    /// The effects on an actor.
    pub effects: Vec<crate::nsg::EffectState>,
    /// The experience a player has to spend and has been given in all.
    pub experience: Option<(i32, i32)>,
    /// What an actor is past its stats.
    pub traits: Option<ActorTraits>,
    /// What a player is besides an actor.
    pub player: Option<PlayerTraits>,
    pub container_flags: i32,
    pub container_health: u32,
    pub charges: i32,
    /// The flags of an item, if not what its template gives.
    pub item_flags: Option<u32>,
    /// What play made of an item besides.
    pub item: crate::nsg::ItemState,
}

pub struct WorldWriter<'a> {
    /// Makes the records of what the world does not have yet.
    make: MakeThing<'a>,
    world: World,
    current: usize,
}

/// Whether the scene called `name` is the one the level itself goes by.
pub fn is_base_scene(nil: &NilWorld, name: &str) -> bool {
    re_core::path::asset_stem(name).eq_ignore_ascii_case(re_core::path::asset_stem(&nil.name))
}

fn scene_header(scene: &NsdScene, name: &str) -> SceneHeader {
    let env = &scene.environment;
    SceneHeader {
        thing_count: scene.things.len() as u32,
        flags: [0; 2],
        file_name: Name::new(name),
        primary_scene: Name::new(&scene.primary_scene_name),
        lighting_scene: Name::new(&scene.lighting_scene_name),
        environment: [
            env.field_70,
            env.vector_74.x.to_bits(),
            env.vector_74.y.to_bits(),
            env.vector_74.z.to_bits(),
            env.field_80,
            env.field_84,
            env.field_88,
            env.field_8c,
            env.field_90,
        ],
        material: Name::new(&env.material_name),
        material_animation: Name::new(&env.material_animation_name),
        dependencies: scene.dependencies.iter().map(|d| Name::new(d)).collect(),
        music_flags: env.field_9c,
        music: Name::new(&env.music_name),
        ambient_flags: env.field_c0,
        ambient: Name::new(&env.ambient_sound_name),
        field_e4: env.field_e4,
    }
}

impl<'a> WorldWriter<'a> {
    /// Continues a saved world: things keep their records, scripts take the data `world`
    /// holds for them now, and the dynamic things in `removed` are dropped.
    pub fn resume(
        world: NswFile,
        removed: &std::collections::BTreeSet<u32>,
        make: MakeThing<'a>,
    ) -> Result<Self> {
        let NswFile {
            objects,
            world: mut saved,
            current,
            ..
        } = world;
        for object in &objects {
            if let Some(script) = &object.script
                && let Some(thing_script) = &mut saved.things[object.slot].script
            {
                thing_script.data.clone_from(&script.data);
            }
        }
        for thing in &saved.things {
            ensure!(
                !removed.contains(&thing.guid) || thing.layer == LAYER_DYNAMIC,
                "Only things made in play can be removed"
            );
        }
        saved.things.retain(|t| !removed.contains(&t.guid));
        Ok(Self {
            make,
            world: saved,
            current,
        })
    }

    pub fn new(
        nil: &NilWorld,
        scenes: &[NsdScene],
        names: &[&str],
        current: usize,
        links: &[Vec<u32>],
        make: MakeThing<'a>,
    ) -> Result<Self> {
        ensure!(
            links.len() == nil.sectors.len() && names.len() == scenes.len(),
            "Invalid scene layout"
        );
        ensure!((1..=2).contains(&scenes.len()), "Invalid NSW scene count");
        let mut sectors = Vec::new();
        for (i, sector) in nil.sectors.iter().enumerate() {
            let links = &links[i];
            ensure!(links.len() <= 64 && i <= 65535, "Invalid sector");
            sectors.push(Sector {
                flags: sector.flags,
                id: i as u32 | ((current as u32) << 16),
                link_word: links.len() as u32 | (u32::from(sector.num_surface_planes) << 16),
                links: links.clone(),
            });
        }
        let starts = scenes
            .iter()
            .flat_map(|s| &s.player_starts)
            .map(|s| s.raw_record)
            .collect();
        let alternate_starts = scenes
            .iter()
            .flat_map(|s| &s.alternate_starts)
            .map(|s| s.raw_record)
            .collect();
        let conversations = scenes
            .iter()
            .flat_map(|s| &s.conversation_starts)
            .map(|c| {
                let mut record = [0; 68];
                record[..4].copy_from_slice(&c.raw_record[..4]);
                record[4..].copy_from_slice(&c.raw_record[8..]);
                record
            })
            .collect();
        let mut headers = scenes
            .iter()
            .zip(names)
            .map(|(scene, name)| Some(scene_header(scene, name)));
        let first = headers.next().flatten();
        let scenes = match headers.next() {
            Some(second) => [first, second],
            // A location may have only the scene its level goes by.
            None if is_base_scene(nil, names[0]) => [first, None],
            None => [None, first],
        };
        Ok(Self {
            make,
            world: World {
                sectors,
                starts,
                alternate_starts,
                conversations,
                scenes,
                things: Vec::new(),
                timers: Vec::new(),
                captures: Vec::new(),
            },
            current,
        })
    }

    pub fn push(&mut self, obj: ObjectRecord<'_>) -> Result<()> {
        ensure!(
            matches!(
                obj.kind,
                KIND_ACTOR
                    | KIND_PLAYER
                    | KIND_ITEM
                    | KIND_CONTAINER
                    | KIND_DOOR
                    | KIND_WEAPON
                    | KIND_AMMO
                    | KIND_TRIGGER
            ),
            "Unsupported world object"
        );
        let mut thing = (self.make)(obj.kind, obj.guid, obj.name);
        thing.field_90 = obj.expires_at;
        if let Some(name) = obj.motion_set {
            thing.motion = Some(Name::new(name));
        }
        if let Some(key) = obj.description {
            thing.description = Name::new(key);
        }
        thing.location = self.current as i32;
        thing.layer = obj.layer.value();
        // Doors and the regions of triggers lie in no sector.
        thing.sector = match obj.sector {
            Some(sector) if obj.kind != KIND_DOOR => sector as i32,
            _ => -1,
        };
        thing.transform = obj.matrix;
        thing.previous_transform = obj.placed;
        thing.flags = obj.flags as u32 | THING_PLACED;
        if let (Movement::Fall(bytes), Some(flags)) = (&mut thing.movement, obj.fall_flags) {
            bytes[..4].copy_from_slice(&flags.to_le_bytes());
        }
        if let Movement::Path(bytes) = &mut thing.movement {
            obj.path.write(bytes);
        }
        set_collision(&mut thing.shape, (obj.collision, obj.radius, obj.height));
        thing.frames = obj
            .source
            .map(|s| s.frames.iter().map(|f| f.raw_record).collect())
            .unwrap_or_default();
        thing.scene_index = obj.index as i32;
        if let (COLLIDES_AS_BOX, Some((min, max))) = (obj.collision, obj.bounds) {
            for (bytes, bound) in thing.shape[16..]
                .chunks_exact_mut(4)
                .zip(min.into_iter().chain(max))
            {
                bytes.copy_from_slice(&bound.to_le_bytes());
            }
        }
        // The colours the scene gives the thing's surfaces: how many, and where in its file.
        let skin = obj.source.map_or([0; 2], |s| {
            [s.surface_values.len() as u32, s.surface_offset as u32]
        });
        thing.render = if let Some(model) = obj.source.and_then(|s| s.static_model.as_ref()) {
            Render::Scene {
                flags: obj.render_flags as u32,
                scene: Name::new(obj.scene_name),
                skin: skin[0],
                skin_offset: skin[1],
                model_offset: u32::try_from(model.source_offset)
                    .map_err(|_| SaveError("Model reference too large"))?,
            }
        } else if let Some(model) = obj.model {
            Render::Model {
                flags: obj.render_flags as u32,
                skin: obj
                    .source
                    .map(|_| (Name::new(obj.scene_name), skin[0], skin[1])),
                model: Name::new(model),
                animation: obj
                    .pose
                    .as_ref()
                    .map(|(clip, flags)| (Name::new(clip), *flags)),
            }
        } else {
            Render::None
        };
        thing.script = obj.script.map(|script| Script {
            class_name: Name::new(&script.class_name),
            guid: script.guid,
            flags: 0,
            variables: script
                .arguments
                .into_iter()
                .map(|arg| match arg {
                    ScriptArgument::Text(text) => {
                        let mut bytes = text.into_bytes();
                        bytes.push(0);
                        ScriptVariable::Text(bytes)
                    }
                    ScriptArgument::Value { kind: 7, .. } => ScriptVariable::Text(vec![0]),
                    ScriptArgument::Value { kind, value } => {
                        let mut bytes = [0; 12];
                        bytes[..4].copy_from_slice(&value.to_le_bytes());
                        ScriptVariable::Value { kind, value: bytes }
                    }
                })
                .collect(),
            data: script.data,
        });
        if let (ThingData::Player(_, player), Some((xp, total_xp))) =
            (&mut thing.data, obj.experience)
        {
            player.xp = xp;
            player.total_xp = total_xp;
        }
        if let (ThingData::Player(_, player), Some(traits)) = (&mut thing.data, &obj.player) {
            traits.write(player);
        }
        // A scene may say what its thing leaves in place of what the template does.
        let treasure_class = obj.source.and_then(|source| {
            let mut records = source.template_records.iter().rev();
            let [a, b, c, d, ..] = records
                .find(|record| record.record_type == SCENE_TREASURE_CLASS)?
                .payload;
            Some(u32::from_le_bytes([a, b, c, d]))
        });
        match &mut thing.data {
            ThingData::Actor(actor) | ThingData::Player(actor, _) => {
                crate::nsg::merge_inventory(actor, &obj.inventory, self.make)?;
                actor.effects = crate::nsg::merge_effects(Vec::new(), &obj.effects);
                if let Some(traits) = &obj.traits {
                    traits.write(actor);
                }
                if let Some(class) = treasure_class {
                    actor.field_22c = class;
                }
                if let Some(state) = obj.actor {
                    actor.flags = state.flags as u32;
                    actor.flags2 = state.flags2 as u32;
                    actor.stats = state.stats;
                    actor.base_stats = state.base_stats;
                }
                crate::nsg::set_override_and_shape(
                    actor,
                    obj.override_weapon.as_ref(),
                    obj.shape.as_ref(),
                    self.make,
                );
                actor.equipped = obj.equipped;
                if let Some((guid, template)) = obj.unarmed {
                    actor.unarmed = Some((self.make)(KIND_WEAPON, guid, template));
                    if actor.equipped[0] == 0 {
                        actor.equipped[0] = guid;
                    }
                }
            }
            ThingData::Item(item) => {
                item.charges = obj.charges;
                if let Some(flags) = obj.item_flags {
                    item.flags = flags;
                }
            }
            ThingData::Container { flags, health } => {
                *flags = obj.container_flags as u32;
                *health = obj.container_health;
            }
            ThingData::Trigger {
                flags,
                health,
                treasure_class: class,
            } => {
                *flags = obj.container_flags as u32;
                *health = obj.container_health;
                if let Some(given) = treasure_class {
                    *class = given;
                }
            }
            _ => {}
        }
        obj.item.write(&mut thing);
        self.world.things.push(thing);
        Ok(())
    }

    /// Changes the things written so far through their fields.
    pub fn update(&mut self, edit: impl FnMut(&mut WorldObject)) {
        edit_things(&mut self.world.things, self.current, self.make, edit);
    }

    /// Numbers the scripts of disciplines and effects new to the world from `next`.
    pub fn number_scripts(&mut self, next: &mut u32) {
        crate::nsg::number_scripts(&mut self.world.things, next);
    }

    pub fn finish(mut self, timers: &[Timer], captures: &[Capture]) -> Vec<u8> {
        self.world.timers = timers.to_vec();
        self.world.captures = captures.to_vec();
        self.world.to_bytes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(values: &[u32]) -> Vec<u8> {
        values.iter().flat_map(|v| v.to_le_bytes()).collect()
    }

    #[test]
    fn empty_world_roundtrips_and_rejects_truncation() {
        let bytes = words(&[
            18, 21, 22, 0, 0, 0, 20, 0, 0, 19, 0, 23, 0, 23, 0, 24, 0, 25, 0, 26, 0,
        ]);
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
        assert!(validate_nsw(&words(&[18, 21, 20, u32::MAX])).is_err());
    }

    #[test]
    fn event_records_roundtrip() {
        let bytes = words(&[
            18, 21, 20, 0, 0, 19, 0, 23, 0, 23, 0, 24, 0, 25, 1, 42, 3, 800, 1, 2, 3, 4, 26, 1, 7,
            42, 5,
        ]);
        let world = parse_nsw(&bytes, 0).unwrap();
        assert_eq!(world.timers[0].params, [1, 2, 3, 4]);
        assert_eq!(world.captures[0].target, 7);
        let (timers, captures) = (world.timers.clone(), world.captures.clone());
        let writer = WorldWriter::resume(world, &Default::default(), &Thing::new).unwrap();
        assert_eq!(writer.finish(&timers, &captures), bytes);
    }

    fn record(kind: u32, guid: u32, script: Option<ScriptState>) -> ObjectRecord<'static> {
        ObjectRecord {
            name: "chest",
            description: None,
            kind,
            guid,
            layer: SceneLayer::Dynamic,
            scene_name: "",
            source: None,
            index: 0,
            sector: Some(3),
            matrix: crate::thing::yaw_transform([1., 2., 3.], 0.),
            placed: crate::thing::yaw_transform([1., 2., 4.], 0.),
            path: PathState::default(),
            flags: 0x1000_0000,
            expires_at: 0,
            fall_flags: None,
            collision: 2,
            radius: 14f32.to_bits(),
            height: 6f32.to_bits(),
            model: Some("chest_model"),
            motion_set: Some("chest.nag"),
            render_flags: 4,
            bounds: None,
            pose: None,
            script,
            actor: None,
            unarmed: None,
            equipped: [0; 6],
            override_weapon: None,
            shape: None,
            inventory: Vec::new(),
            effects: Vec::new(),
            experience: None,
            traits: None,
            player: None,
            container_flags: 1,
            container_health: 9,
            charges: 0,
            item_flags: None,
            item: crate::nsg::ItemState::default(),
        }
    }

    #[test]
    fn written_things_read_back_and_update_in_place() {
        let empty = words(&[18, 21, 20, 0, 0, 19, 0, 23, 0, 23, 0, 24, 0, 25, 0, 26, 0]);
        let file = parse_nsw(&empty, 2).unwrap();
        let mut writer = WorldWriter::resume(file, &Default::default(), &Thing::new).unwrap();
        let script = ScriptState {
            guid: 91,
            class_name: "Chest".into(),
            arguments: vec![
                ScriptArgument::Text("key".into()),
                ScriptArgument::Value { kind: 1, value: 5 },
            ],
            // The stream holds the marker that closes it.
            data: words(&[29, 1]),
        };
        writer
            .push(record(KIND_CONTAINER, 40, Some(script)))
            .unwrap();
        writer.push(record(KIND_ITEM, 41, None)).unwrap();
        let mut bytes = writer.finish(&[], &[]);
        let file = parse_nsw(&bytes, 2).unwrap();
        assert_eq!(file.objects.len(), 2);
        let chest = &file.objects[0];
        assert_eq!(chest.container, Some((1, 9)));
        assert_eq!(chest.position, [1., 2., 3.]);
        assert_eq!(chest.script.as_ref().unwrap().data, words(&[29, 1]));
        update_nsw(&mut bytes, 2, |o| {
            o.position[0] = 7.;
            o.charges = o.charges.map(|_| 3);
        })
        .unwrap();
        let mut file = parse_nsw(&bytes, 2).unwrap();
        assert_eq!(file.objects[0].position[0], 7.);
        let look = file.objects[0].look.clone();
        assert_eq!(look.model.as_deref(), Some("chest_model"));
        assert_eq!(look.motion_set.as_deref(), Some("chest.nag"));
        let mut bytes = bytes;
        update_nsw(&mut bytes, 2, |o| o.look.model = Some("broken".into())).unwrap();
        file = parse_nsw(&bytes, 2).unwrap();
        assert_eq!(file.objects[0].look.model.as_deref(), Some("broken"));
        assert_eq!(file.objects[1].charges, Some(3));
        let removed = [41].into();
        let bytes = WorldWriter::resume(file, &removed, &Thing::new)
            .unwrap()
            .finish(&[], &[]);
        assert_eq!(parse_nsw(&bytes, 2).unwrap().objects.len(), 1);
    }

    #[test]
    fn an_actor_is_written_with_its_unarmed_weapon() {
        let empty = words(&[18, 21, 20, 0, 0, 19, 0, 23, 0, 23, 0, 24, 0, 25, 0, 26, 0]);
        let mut writer = WorldWriter::resume(
            parse_nsw(&empty, 0).unwrap(),
            &Default::default(),
            &Thing::new,
        )
        .unwrap();
        writer
            .push(ObjectRecord {
                name: "convknight",
                unarmed: Some((273, "halberd")),
                equipped: [0, 0, 300, 0, 0, 0],
                ..record(KIND_ACTOR, 274, None)
            })
            .unwrap();
        let bytes = writer.finish(&[], &[]);
        let file = parse_nsw(&bytes, 0).unwrap();
        assert_eq!(file.objects[0].unarmed, Some(273));
        let world = World::parse(&bytes).unwrap();
        let actor = world.things[0].actor().unwrap();
        assert_eq!(actor.unarmed.as_ref().unwrap().template.text(), "halberd");
        // With no weapon of its own on, the actor fights with its unarmed one.
        assert_eq!(actor.equipped, [273, 0, 300, 0, 0, 0]);
    }

    fn carried(guid: u32, template: &str, slot: u32) -> crate::nsg::ItemUpdate {
        crate::nsg::ItemUpdate {
            guid,
            template: template.into(),
            kind: crate::thing::KIND_ITEM,
            charges: 2,
            flags: Some(0x10),
            placement: Some([slot, 1, 0]),
            given: Vec::new(),
            held: false,
            state: crate::nsg::ItemState {
                thing_flags: Some(THING_PLACED),
                first_place: Some(crate::thing::yaw_transform([5., 6., 7.], 90.).map(f32::to_bits)),
                ..Default::default()
            },
        }
    }

    #[test]
    fn what_play_made_of_an_item_is_written() {
        let make = |kind, guid, template: &str| {
            let mut thing = Thing::new(kind, guid, template);
            if let Some(item) = thing.item_mut()
                && let crate::thing::ItemExtra::Weapon { attacks, .. } = &mut item.extra
            {
                *attacks = vec![20, 6];
            }
            thing.script = (template == "taser").then(|| Script {
                class_name: Name::new("Shock"),
                guid: 0,
                flags: 0,
                variables: Vec::new(),
                data: Vec::new(),
            });
            thing
        };
        let empty = words(&[18, 21, 20, 0, 0, 19, 0, 23, 0, 23, 0, 24, 0, 25, 0, 26, 0]);
        let world = parse_nsw(&empty, 0).unwrap();
        let mut writer = WorldWriter::resume(world, &Default::default(), &make).unwrap();
        let state = crate::nsg::ItemState {
            thing_flags: Some(THING_PLACED),
            loaded: [None, Some(4)],
            attack_mode: Some(1),
            first_place: Some([3; 12]),
        };
        let mut taser = carried(300, "taser", 3);
        taser.kind = KIND_WEAPON;
        taser.state = state.clone();
        writer
            .push(ObjectRecord {
                inventory: vec![taser],
                ..record(KIND_ACTOR, 274, None)
            })
            .unwrap();
        writer
            .push(ObjectRecord {
                item_flags: Some(0x40),
                item: state.clone(),
                ..record(KIND_WEAPON, 275, None)
            })
            .unwrap();
        writer.number_scripts(&mut 70);
        let file = parse_nsw(&writer.finish(&[], &[]), 0).unwrap();
        let written = crate::nsg::ItemState {
            loaded: [Some(20), Some(4)],
            ..state
        };
        let items = file.objects[0].inventory.as_ref().unwrap();
        assert_eq!(items[0].state, written);
        let carrier = file.world.things[0].actor().unwrap();
        assert_eq!(carrier.inventory[0].script.as_ref().unwrap().guid, 70);
        assert_eq!(file.objects[1].item_flags, Some(0x40));
        assert_eq!(file.objects[1].item.loaded, written.loaded);
        assert_eq!(file.objects[1].item.attack_mode, Some(1));
    }

    #[test]
    fn what_actors_carry_is_kept_and_follows_them() {
        let empty = words(&[18, 21, 20, 0, 0, 19, 0, 23, 0, 23, 0, 24, 0, 25, 0, 26, 0]);
        let mut writer = WorldWriter::resume(
            parse_nsw(&empty, 0).unwrap(),
            &Default::default(),
            &Thing::new,
        )
        .unwrap();
        writer
            .push(ObjectRecord {
                name: "ghoul",
                inventory: vec![carried(300, "potion", 3), carried(301, "key", 3)],
                ..record(KIND_ACTOR, 274, None)
            })
            .unwrap();
        writer
            .push(ObjectRecord {
                name: "wilhem",
                inventory: vec![carried(310, "sword", 1)],
                experience: Some((40, 900)),
                ..record(KIND_PLAYER, 276, None)
            })
            .unwrap();
        let mut bytes = writer.finish(&[], &[]);
        let world = parse_nsw(&bytes, 0).unwrap();
        let ghoul = world.objects.iter().find(|o| o.guid == 274).unwrap();
        assert_eq!(
            ghoul.inventory,
            Some(vec![carried(300, "potion", 3), carried(301, "key", 3)])
        );
        assert_eq!(ghoul.experience, None);
        let wilhem = world.objects.iter().find(|o| o.guid == 276).unwrap();
        assert_eq!(wilhem.kind, KIND_PLAYER);
        assert_eq!(wilhem.experience, Some((40, 900)));
        assert_eq!(wilhem.inventory, Some(vec![carried(310, "sword", 1)]));

        // The key was taken and a coin given; the potion keeps its record.
        update_nsw(&mut bytes, 0, |obj| match obj.guid {
            274 => obj.inventory = Some(vec![carried(320, "coin", 3), carried(300, "potion", 3)]),
            276 => obj.experience = Some((0, 1000)),
            _ => {}
        })
        .unwrap();
        let world = parse_nsw(&bytes, 0).unwrap();
        let ghoul = world.objects.iter().find(|o| o.guid == 274).unwrap();
        assert_eq!(
            ghoul.inventory,
            Some(vec![carried(320, "coin", 3), carried(300, "potion", 3)])
        );
        let wilhem = world.objects.iter().find(|o| o.guid == 276).unwrap();
        assert_eq!(wilhem.experience, Some((0, 1000)));

        // What is in hand is kept apart from the rest, and comes back to it.
        let in_hand = |held| crate::nsg::ItemUpdate {
            held,
            ..carried(300, "potion", 3)
        };
        for held in [true, false] {
            update_nsw(&mut bytes, 0, |obj| {
                if obj.guid == 274 {
                    obj.inventory = Some(vec![carried(320, "coin", 3), in_hand(held)]);
                }
            })
            .unwrap();
            let world = parse_nsw(&bytes, 0).unwrap();
            let ghoul = world.objects.iter().find(|o| o.guid == 274).unwrap();
            let items = Some(vec![carried(320, "coin", 3), in_hand(held)]);
            assert_eq!(ghoul.inventory, items);
            let actor = world.world.things[0].actor().unwrap();
            let guid = actor.held.as_ref().map(|item| item.guid);
            assert_eq!(guid, held.then_some(300));
        }
    }

    #[test]
    fn an_override_and_a_shape_are_kept_as_the_game_keeps_them() {
        let empty = words(&[18, 21, 20, 0, 0, 19, 0, 23, 0, 23, 0, 24, 0, 25, 0, 26, 0]);
        let mut writer = WorldWriter::resume(
            parse_nsw(&empty, 0).unwrap(),
            &Default::default(),
            &Thing::new,
        )
        .unwrap();
        let torch = crate::nsg::OverrideWeapon {
            guid: 280,
            template: "torch_weapon".into(),
            attack_mode: Some(1),
        };
        writer
            .push(ObjectRecord {
                name: "ghoul",
                unarmed: Some((273, "claws")),
                equipped: [280, 273, 0, 0, 301, 0],
                override_weapon: Some(torch.clone()),
                shape: Some(("wolf".into(), 9)),
                ..record(KIND_ACTOR, 274, None)
            })
            .unwrap();
        let bytes = writer.finish(&[], &[]);
        let object = &parse_nsw(&bytes, 0).unwrap().objects[0];
        assert_eq!(object.override_weapon, Some(torch));
        assert_eq!(object.shape, Some(("wolf".into(), 9)));
        assert_eq!(object.equipped, [280, 273, 0, 0, 301, 0]);
        let world = World::parse(&bytes).unwrap();
        let actor = world.things[0].actor().unwrap();
        assert_ne!(actor.flags2 & crate::thing::ACTOR_WEAPON_OVERRIDDEN, 0);
    }

    #[test]
    #[ignore = "needs GAME_DATA with the game's own saves"]
    fn game_worlds_update_without_changes() {
        let root = std::path::PathBuf::from(std::env::var("GAME_DATA").unwrap()).join("SaveGames");
        let mut count = 0;
        for slot in std::fs::read_dir(root).unwrap().flatten() {
            for file in std::fs::read_dir(slot.path()).unwrap().flatten() {
                let name = file.file_name().to_string_lossy().to_ascii_lowercase();
                let Some(index) = name
                    .strip_prefix("location_")
                    .and_then(|n| n.strip_suffix(".nsw"))
                    .and_then(|n| n.parse().ok())
                else {
                    continue;
                };
                let bytes = std::fs::read(file.path()).unwrap();
                let mut same = bytes.clone();
                update_nsw(&mut same, index, |_| {}).unwrap();
                assert!(same == bytes, "{}", file.path().display());
                let world = parse_nsw(&bytes, index).unwrap();
                assert!(!world.objects.is_empty());
                // An actor of the scene keeps the guid of its unarmed weapon, which comes just
                // before its own.
                for object in &world.objects {
                    if let Some(weapon) = object.unarmed {
                        assert_eq!(weapon + 1, object.guid, "{}", object.name);
                    }
                }
                let (timers, captures) = (world.timers.clone(), world.captures.clone());
                let resumed = WorldWriter::resume(world, &Default::default(), &Thing::new)
                    .unwrap()
                    .finish(&timers, &captures);
                assert!(resumed == bytes, "{}", file.path().display());
                count += 1;
            }
        }
        assert!(count > 0);
    }
}
