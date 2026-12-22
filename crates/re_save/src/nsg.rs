//! The campaign as the game's state needs it: travel, party and journal.

use crate::campaign::{self, Campaign, QUEST_SLOTS, QuestRecord, QuestStep};
use crate::io::{Result, SaveError, ensure};
use crate::stream::Name;
use crate::thing::{
    self, ACTOR_WEAPON_OVERRIDDEN, KIND_AMMO, KIND_ITEM, KIND_PLAYER, KIND_WEAPON, MakeThing,
    Render, THING_PLACED, Thing, ThingData, transform_yaw,
};
use crate::traits::{ActorTraits, PlayerTraits};

pub use campaign::Exit;

/// A location of a chronicle, as a new game starts it.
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
    pub flags: u32,
    pub scene: String,
    pub exits: Vec<Exit>,
}

#[derive(Clone, Debug)]
pub struct SavedItem {
    pub guid: u32,
    pub template: String,
    pub kind: u32,
    pub flags: u32,
    pub charges: i32,
    pub slot: u32,
    pub grid: [u32; 2],
    /// The guids of the effects the item gave its wearer: [`ItemUpdate::given`].
    pub given: Vec<u32>,
    /// Whether the item is in hand, on the cursor, rather than put in the inventory.
    pub held: bool,
    pub state: ItemState,
}

/// What play makes of an item besides its charges and where it is carried. `None` says
/// nothing of it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ItemState {
    /// The flags the item has as a thing, [`THING_PLACED`] once it has lain in a scene.
    pub thing_flags: Option<u32>,
    /// What a weapon has loaded for each way to attack with it.
    pub loaded: [Option<u32>; 2],
    /// The way to attack picked on a weapon.
    pub attack_mode: Option<u8>,
    /// The bits of the matrix the item had when it was first put in a scene.
    pub first_place: Option<[u32; 12]>,
}

impl ItemState {
    pub(crate) fn read(thing: &Thing) -> Self {
        let mut state = Self {
            thing_flags: Some(thing.flags),
            first_place: (thing.flags & THING_PLACED != 0)
                .then(|| thing.previous_transform.map(f32::to_bits)),
            ..Self::default()
        };
        if let Some(thing::ItemExtra::Weapon { attacks, selected }) =
            thing.item().map(|item| &item.extra)
        {
            state.loaded = std::array::from_fn(|mode| attacks.get(mode).copied());
            state.attack_mode = Some(*selected);
        }
        state
    }

    pub(crate) fn write(&self, thing: &mut Thing) {
        if let Some(flags) = self.thing_flags {
            thing.flags = flags;
        }
        if let Some(place) = self.first_place {
            thing.previous_transform = place.map(f32::from_bits);
        }
        if let Some(thing::ItemExtra::Weapon { attacks, selected }) =
            thing.item_mut().map(|item| &mut item.extra)
        {
            for (loaded, now) in attacks.iter_mut().zip(self.loaded) {
                *loaded = now.unwrap_or(*loaded);
            }
            *selected = self.attack_mode.unwrap_or(*selected);
        }
    }
}

/// The weapon a script made an actor fight with in place of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OverrideWeapon {
    pub guid: u32,
    pub template: String,
    /// [`ItemState::attack_mode`].
    pub attack_mode: Option<u8>,
}

impl OverrideWeapon {
    pub(crate) fn read(weapon: &Thing) -> Self {
        Self {
            guid: weapon.guid,
            template: weapon.template.text(),
            attack_mode: ItemState::read(weapon).attack_mode,
        }
    }
}

/// The script running for an effect, with what its save callback wrote.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EffectScript {
    pub class_name: String,
    pub data: Vec<u8>,
}

/// An effect on an actor. Its times are the campaign's game time, in milliseconds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EffectState {
    /// The guid the effect goes by, or 0 to number it when it is saved.
    pub guid: u32,
    pub name: String,
    /// When the effect ends, or 0 for one that lasts until it is removed.
    pub ends_at: u32,
    /// When an effect that acts again and again does so next, or 0 for any other.
    pub acts_at: u32,
    /// The guid of the actor, player or item that gave the effect, or 0.
    pub creator: u32,
    pub flags: u32,
    /// The level of the effect, or -1 for one given by value.
    pub level: i32,
    pub value: u32,
    pub int_param: i32,
    pub float_param: u32,
    /// `None` when the effect has no script, or its script could not say what to keep.
    pub script: Option<EffectScript>,
}

#[derive(Clone, Debug)]
pub struct SavedActor {
    pub name: String,
    pub guid: u32,
    pub position: [f32; 3],
    pub yaw: f32,
    pub health: f32,
    pub max_health: f32,
    /// Both words of the member's flags.
    pub flags: [u32; 2],
    /// `None` for a member whose record was never given any.
    pub traits: Option<ActorTraits>,
    pub player: PlayerTraits,
    pub stats: [u32; 19],
    pub base_stats: [u32; 19],
    pub xp: i32,
    pub total_xp: i32,
    pub items: Vec<SavedItem>,
    pub unarmed: Option<SavedItem>,
    /// The weapon a script made the member fight with in place of their own.
    pub override_weapon: Option<SavedItem>,
    /// The guids of what the member has on: [`crate::thing::Actor::equipped`].
    pub equipped: [u32; 6],
    /// The template of the shape the member took, and the flags they took it with.
    pub shape: Option<(String, u32)>,
    pub look: thing::Look,
    pub effects: Vec<EffectState>,
}

#[derive(Clone, Debug, Default)]
pub struct Quest {
    pub name: String,
    pub flags: i32,
    pub text_key: String,
    pub detail_key: String,
    pub value: u32,
    pub icon_template: String,
    pub items: Vec<QuestItem>,
    slot: Option<u32>,
}

#[derive(Clone, Debug)]
pub struct QuestItem {
    pub flags: i32,
    pub num_steps: i32,
    pub cur_step: i32,
    pub text_key: String,
    pub detail_key: String,
    pub value: u32,
    pub icon_template: String,
}

impl Quest {
    pub fn new(name: String) -> Self {
        Self {
            name,
            ..Self::default()
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemUpdate {
    pub guid: u32,
    pub template: String,
    pub kind: u32,
    pub charges: i32,
    pub flags: Option<u32>,
    pub placement: Option<[u32; 3]>,
    /// For each effect the item's template gives, in order, the guid of the one it gave its
    /// wearer, or 0.
    pub given: Vec<u32>,
    /// [`SavedItem::held`].
    pub held: bool,
    pub state: ItemState,
}

pub struct ActorUpdate {
    /// The template of a member who joined since the campaign was last saved.
    pub template: String,
    /// The guid the member goes by in the game, which the saved member takes; 0 keeps the
    /// saved one.
    pub guid: u32,
    /// The guid of the member's unarmed weapon in the game; 0 keeps the saved one.
    pub unarmed_guid: u32,
    /// The template of the unarmed weapon of a member whose record is new.
    pub unarmed_template: Option<String>,
    /// Both words of the member's flags.
    pub flags: [u32; 2],
    pub traits: ActorTraits,
    pub player: PlayerTraits,
    /// The guids of what the member has on: [`crate::thing::Actor::equipped`].
    pub equipped: [u32; 6],
    /// The guid and template of the weapon a script made the member fight with in place of
    /// their own.
    pub override_weapon: Option<OverrideWeapon>,
    /// The template of the shape the member took, and the flags they took it with.
    pub shape: Option<(String, u32)>,
    /// How the member looks in a shape of their own.
    pub look: thing::Look,
    /// Where the member stands and which way they face, the turn in degrees on its own too.
    pub transform: [f32; 12],
    pub yaw: f32,
    /// How a member whose record is new stood when first put in a scene, and the frames that
    /// scene gave them.
    pub first_place: Option<[f32; 12]>,
    pub frames: Vec<[u8; 24]>,
    pub sector: Option<u32>,
    pub health: u32,
    pub max_health: u32,
    pub stats: [u32; 19],
    pub base_stats: [u32; 19],
    pub xp: i32,
    pub total_xp: i32,
    pub inventory: Vec<ItemUpdate>,
    pub effects: Vec<EffectState>,
}

/// What became of a party member since the campaign was last saved.
pub enum MemberChange {
    /// Kept as saved.
    Keep,
    /// Still in the party, as it is now.
    Update(ActorUpdate),
    /// Gone from the party.
    Left,
}

pub struct CampaignUpdate<'a> {
    /// Makes the records of what the save does not have yet.
    pub make: MakeThing<'a>,
    pub title: String,
    pub current: usize,
    pub gold: i32,
    pub active: usize,
    pub locations: Vec<SavedLocation>,
    /// One entry per member: those past the saved party joined in play. `active` counts
    /// the members who left too.
    pub party: Vec<MemberChange>,
    pub quests: Vec<Quest>,
    pub chronicle_flags: [u32; 32],
    pub state: ChronicleState,
}

/// What a chronicle keeps beside its flags.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChronicleState {
    /// The class of the chronicle's own script.
    pub script: Option<String>,
    /// The place Walk the Abyss leads to and one of its entrances.
    pub portal: [u32; 2],
    /// The place the fallen come back at, likewise.
    pub revive: [u32; 2],
    /// What falls from the sky.
    pub weather: String,
}

#[derive(Clone, Debug)]
pub struct NsgFile {
    pub title: String,
    pub chronicle: String,
    pub locations: Vec<SavedLocation>,
    pub current: usize,
    pub party: Vec<SavedActor>,
    pub active: usize,
    pub gold: i32,
    pub quests: Vec<Quest>,
    data: Campaign,
}

/// Where the clock keeps the elapsed milliseconds, and the same time in seconds.
const ELAPSED_MS: usize = 11;
const ELAPSED_SECONDS: usize = 12;
/// Effect fields: when it ends and next acts, in game time, a constant, its guid, who gave it,
/// its flags, level, value and two parameters.
const EFFECT_EXPIRY: usize = 0;
const EFFECT_NEXT_TICK: usize = 1;
const EFFECT_GUID: usize = 3;
const EFFECT_CREATOR: usize = 4;
const EFFECT_FLAGS: usize = 5;
/// Set on an effect once what it changes of the actor counts it.
pub const EFFECT_COUNTED: u32 = 0x100_0000;
/// Set on effects that act once when given.
const EFFECT_INSTANT: u32 = 0x80_0000;
/// Set in an actor's flags while it goes with the party.
const ACTOR_IN_PARTY: u32 = 0x2000_0000;
/// Set on effects to be dropped without ending.
const EFFECT_DISCARDED: u32 = 0x200_0000;
/// Guids below this belong to the first player and the things made with them.
const FIRST_FREE_GUID: u32 = 6;

fn set_name(name: &mut Name, text: &str) {
    if name.text() != text {
        name.set(text);
    }
}

impl SavedItem {
    pub(crate) fn from_thing(thing: &Thing) -> Option<Self> {
        let item = thing.item()?;
        Some(Self {
            guid: thing.guid,
            template: thing.template.text(),
            kind: thing.kind,
            flags: item.flags,
            charges: item.charges,
            slot: item.slot,
            grid: item.grid,
            given: given_effects(item),
            held: false,
            state: ItemState::read(thing),
        })
    }
}

fn given_effects(item: &thing::Item) -> Vec<u32> {
    item.modifiers
        .iter()
        .map(|effect| effect.values[3])
        .collect()
}

impl EffectState {
    pub(crate) fn from_record(effect: &thing::Effect) -> Option<Self> {
        let v = &effect.values;
        if v[EFFECT_FLAGS] & (EFFECT_INSTANT | EFFECT_DISCARDED) != 0 {
            return None;
        }
        Some(Self {
            guid: v[EFFECT_GUID],
            name: effect.name.text(),
            ends_at: v[EFFECT_EXPIRY],
            acts_at: v[EFFECT_NEXT_TICK],
            creator: v[EFFECT_CREATOR],
            flags: v[EFFECT_FLAGS],
            level: v[6] as i32,
            value: v[7],
            int_param: v[8] as i32,
            float_param: v[9],
            script: effect.script.as_ref().map(|script| EffectScript {
                class_name: script.class_name.text(),
                data: script.data.clone(),
            }),
        })
    }
    /// A record of the effect, with nothing in it but the name and what is the same for all.
    fn blank_record(&self) -> thing::Effect {
        let mut values = [0; 10];
        values[2] = 200f32.to_bits();
        thing::Effect {
            name: Name::new(&self.name),
            values,
            script: None,
        }
    }
    fn write(&self, values: &mut [u32; 10]) {
        values[EFFECT_EXPIRY] = self.ends_at;
        values[EFFECT_NEXT_TICK] = self.acts_at;
        values[EFFECT_GUID] = self.guid;
        values[EFFECT_CREATOR] = self.creator;
        values[EFFECT_FLAGS] = self.flags;
        values[6] = self.level as u32;
        values[7] = self.value;
        values[8] = self.int_param as u32;
        values[9] = self.float_param;
    }
    /// Puts what the effect's script keeps into the saved effect. A script that could not
    /// say what to keep leaves the saved one as it was.
    fn write_script(&self, saved: &mut Option<thing::Script>) {
        let Some(state) = &self.script else {
            return;
        };
        match saved {
            Some(saved) => {
                if !saved
                    .class_name
                    .text()
                    .eq_ignore_ascii_case(&state.class_name)
                {
                    saved.class_name = Name::new(&state.class_name);
                }
                saved.data = state.data.clone();
            }
            None => {
                *saved = Some(thing::Script {
                    class_name: Name::new(&state.class_name),
                    // Numbered with the rest of the new scripts: [`number_scripts`].
                    guid: 0,
                    flags: 0,
                    variables: Vec::new(),
                    data: state.data.clone(),
                })
            }
        }
    }
}

/// Numbers the scripts of disciplines, effects and carried items that have no guid yet from
/// `next`.
pub(crate) fn number_scripts(things: &mut [Thing], next: &mut u32) {
    let actors = things.iter_mut().filter_map(Thing::actor_mut);
    for actor in actors {
        let disciplines = actor.disciplines.iter_mut().map(|d| &mut d.values[4]);
        let effects = actor.effects.iter_mut().filter_map(|e| e.script.as_mut());
        let items = actor.inventory.iter_mut();
        let weapons = [&mut actor.held, &mut actor.unarmed, &mut actor.worn];
        let items = items
            .chain(weapons.into_iter().flatten())
            .filter_map(|item| item.script.as_mut());
        let scripts = effects.chain(items).map(|script| &mut script.guid);
        for guid in disciplines.chain(scripts) {
            if *guid == 0 {
                *guid = *next;
                *next += 1;
            }
        }
    }
}

/// The records of an actor's effects as `states` lists them. An effect saved before keeps its
/// record by its guid, with the guid of its script; the ones that ended are dropped.
pub(crate) fn merge_effects(
    mut saved: Vec<thing::Effect>,
    states: &[EffectState],
) -> Vec<thing::Effect> {
    states
        .iter()
        .map(|state| {
            let before = saved.iter().position(|effect| {
                effect.values[EFFECT_GUID] == state.guid
                    && effect.name.text().eq_ignore_ascii_case(&state.name)
            });
            let mut record = match before {
                Some(i) => saved.remove(i),
                None => state.blank_record(),
            };
            state.write(&mut record.values);
            state.write_script(&mut record.script);
            record
        })
        .collect()
}

/// What an actor's record says of its effects.
pub(crate) fn effect_states(actor: &thing::Actor) -> Vec<EffectState> {
    actor
        .effects
        .iter()
        .filter_map(EffectState::from_record)
        .collect()
}

impl SavedActor {
    fn from_thing(thing: &Thing) -> Result<Self> {
        let ThingData::Player(actor, player) = &thing.data else {
            return Err(SaveError("Party member is not a player"));
        };
        let health = f32::from_bits(actor.vitals[0]);
        let max_health = f32::from_bits(actor.vitals[1]);
        ensure!(
            health.is_finite() && max_health.is_finite() && max_health > 0.,
            "Invalid health"
        );
        let position = thing.position();
        ensure!(
            position.iter().all(|v| v.is_finite()),
            "Invalid coordinates"
        );
        Ok(Self {
            name: thing.template.text(),
            guid: thing.guid,
            position,
            yaw: transform_yaw(&thing.transform),
            health,
            max_health,
            flags: [actor.flags, actor.flags2],
            traits: ActorTraits::read(actor),
            player: PlayerTraits::read(player),
            stats: actor.stats,
            base_stats: actor.base_stats,
            xp: player.xp,
            total_xp: player.total_xp,
            items: actor
                .inventory
                .iter()
                .filter_map(SavedItem::from_thing)
                .chain(
                    actor
                        .held
                        .as_ref()
                        .and_then(SavedItem::from_thing)
                        .map(|item| SavedItem { held: true, ..item }),
                )
                .collect(),
            unarmed: actor.unarmed.as_ref().and_then(SavedItem::from_thing),
            override_weapon: actor
                .worn
                .as_ref()
                .filter(|_| actor.flags2 & ACTOR_WEAPON_OVERRIDDEN != 0)
                .and_then(SavedItem::from_thing),
            equipped: actor.equipped,
            shape: actor
                .shape
                .as_ref()
                .map(|(name, flags)| (name.text(), *flags)),
            look: thing::Look::read(thing),
            effects: effect_states(actor),
        })
    }
}

impl Quest {
    fn from_record(q: &QuestRecord) -> Self {
        Self {
            name: q.name.text(),
            flags: q.flags,
            text_key: q.text_key.text(),
            detail_key: q.detail_key.text(),
            value: q.value,
            icon_template: q.icon_template.text(),
            items: q
                .steps
                .iter()
                .map(|s| QuestItem {
                    flags: s.flags,
                    num_steps: s.num_steps,
                    cur_step: s.cur_step,
                    text_key: s.text_key.text(),
                    detail_key: s.detail_key.text(),
                    value: s.value,
                    icon_template: s.icon_template.text(),
                })
                .collect(),
            slot: Some(q.slot),
        }
    }
}

impl NsgFile {
    pub const HEADER_SIZE: usize = campaign::TITLE_WIDTH + 8;

    pub fn header(bytes: &[u8]) -> Result<String> {
        Campaign::read_title(bytes)
    }

    pub fn parse(bytes: Vec<u8>) -> Result<Self> {
        Self::from_campaign(Campaign::parse(&bytes)?)
    }

    fn from_campaign(data: Campaign) -> Result<Self> {
        let current = data.current as usize;
        ensure!(current < data.locations.len(), "Invalid location index");
        ensure!(!data.party.is_empty(), "Empty party");
        let party = data
            .party
            .iter()
            .map(SavedActor::from_thing)
            .collect::<Result<Vec<_>>>()?;
        let active = party
            .iter()
            .position(|p| p.guid == data.selected)
            .ok_or(SaveError("Unknown party leader"))?;
        Ok(Self {
            title: data.title_text(),
            chronicle: data.chronicle.text(),
            locations: data
                .locations
                .iter()
                .map(|l| SavedLocation {
                    name: re_core::decode_game_text(
                        l.name.split(|&b| b == 0).next().unwrap_or_default(),
                    ),
                    flags: l.flags,
                    scene: l.scene.text(),
                    exits: l.exits.clone(),
                })
                .collect(),
            current,
            party,
            active,
            gold: data.gold,
            quests: data.quests.iter().map(Quest::from_record).collect(),
            data,
        })
    }

    pub fn campaign(&self) -> &Campaign {
        &self.data
    }

    pub fn elapsed_ms(&self) -> u32 {
        self.data.clock[ELAPSED_MS]
    }
    pub fn set_elapsed_ms(&mut self, ms: u32) {
        self.data.clock[ELAPSED_MS] = ms;
        self.data.clock[ELAPSED_SECONDS] = (ms as f32 / 1000.).to_bits();
    }
    pub fn main_bytes(&self) -> Vec<u8> {
        self.data.to_bytes()
    }

    /// A campaign at its start: every location unvisited, the player alone in the party.
    pub fn create(
        chronicle: &str,
        locations: &[Location],
        metafile: &str,
        player: &str,
    ) -> Result<Self> {
        ensure!((1..=128).contains(&locations.len()), "Invalid chronicle");
        let mut locs = Vec::new();
        for l in locations {
            ensure!(l.exits.len() <= 64, "Too many exits");
            let mut name = Box::new([0; 128]);
            for (dst, ch) in name.iter_mut().take(127).zip(l.name.chars()) {
                *dst = u8::try_from(ch).unwrap_or(b'?');
            }
            locs.push(campaign::Location {
                flags: l.flags,
                name,
                level: Name::new(&l.level_name),
                scene: Name::new(&l.initial_scene_name),
                map_nui: Name::new(&l.map_nui_name),
                map_location: Name::new(&l.map_location_name),
                field_74: 0,
                exits: l.exits.clone(),
            });
        }
        let leader = FIRST_FREE_GUID - 1;
        let data = Campaign {
            title: Box::new([0; campaign::TITLE_WIDTH]),
            field_e4: u32::MAX,
            field_108: u32::MAX,
            field_e8: Name::default(),
            chronicle: Name::new(chronicle),
            field_0: 1,
            field_4: 0x10000,
            current: 0,
            portal: [0; 2],
            revive: [0; 2],
            weather: Name::default(),
            locations: locs,
            metafile: Name::new(metafile),
            chronicle_flags: [0; 32],
            quests: Vec::new(),
            scripts: Vec::new(),
            globals: vec![[0; 7]; 16],
            clock: std::array::from_fn(|i| u32::from(i == 0)),
            guid_counters: [FIRST_FREE_GUID, 1],
            field_14: 1,
            speakers: Vec::new(),
            next_effect_id: 1,
            gold: 0,
            scratch: [1, 0, 0, 0].repeat(4).try_into().expect("16 bytes"),
            party_fields: [1; 4],
            selected: leader,
            party: vec![Thing::new(KIND_PLAYER, leader, player)],
        };
        Self::from_campaign(data)
    }

    pub fn next_id(&self) -> Result<u32> {
        Ok(self.data.guid_counters[0].max(FIRST_FREE_GUID))
    }

    pub fn reserve_ids(&mut self, next: u32) {
        self.data.guid_counters[0] = next;
    }

    /// The guid the next script takes. Scripts are numbered apart from things.
    pub fn next_script_id(&self) -> u32 {
        self.data.guid_counters[1].max(1)
    }

    /// Keeps the guids of scripts below `next` for those the game has numbered.
    pub fn reserve_script_ids(&mut self, next: u32) {
        self.data.guid_counters[1] = self.data.guid_counters[1].max(next);
    }

    /// What scripts remember of the chronicle, a bit each.
    pub fn chronicle_flags(&self) -> &[u32; 32] {
        &self.data.chronicle_flags
    }

    pub fn state(&self) -> ChronicleState {
        let scripts = &self.data.scripts;
        ChronicleState {
            script: scripts.first().map(|(name, _)| name.text()),
            portal: self.data.portal,
            revive: self.data.revive,
            weather: self.data.weather.text(),
        }
    }

    /// The guid the next effect takes.
    pub fn next_effect_id(&self) -> u32 {
        self.data.next_effect_id.max(1)
    }

    /// Keeps the guids of effects below `next` for those the game has numbered.
    pub fn reserve_effect_ids(&mut self, next: u32) {
        self.data.next_effect_id = self.data.next_effect_id.max(next);
    }

    fn take_guid(data: &mut Campaign) -> Result<u32> {
        let guid = data.guid_counters[0].max(FIRST_FREE_GUID);
        let next = guid.checked_add(1).ok_or(SaveError("Guid overflow"))?;
        data.guid_counters[0] = next;
        Ok(guid)
    }

    pub fn updated(&self, changes: CampaignUpdate) -> Result<Self> {
        ensure!(
            changes.current < self.locations.len()
                && changes.locations.len() == self.locations.len(),
            "Invalid campaign layout"
        );
        let staying = changes
            .party
            .iter()
            .filter(|c| !matches!(c, MemberChange::Left))
            .count();
        ensure!(
            changes.party.len() >= self.party.len()
                && (1..=4).contains(&staying)
                && changes
                    .party
                    .get(changes.active)
                    .is_some_and(|c| !matches!(c, MemberChange::Left)),
            "Invalid party layout"
        );
        let mut data = self.data.clone();
        if data.title_text() != changes.title {
            data.set_title(&changes.title);
        }
        data.current = changes.current as u32;
        data.gold = changes.gold;
        data.chronicle_flags = changes.chronicle_flags;
        let state = &changes.state;
        (data.portal, data.revive) = (state.portal, state.revive);
        set_name(&mut data.weather, &state.weather);
        if let Some(name) = &state.script
            && data.scripts.is_empty()
        {
            let class_name = Name::new(name);
            let script = thing::Script {
                class_name,
                guid: 0,
                flags: 1,
                variables: Vec::new(),
                data: Vec::new(),
            };
            data.scripts.push((class_name, script));
        }
        for (saved, new) in data.locations.iter_mut().zip(&changes.locations) {
            set_name(&mut saved.scene, &new.scene);
            saved.flags = new.flags;
            saved.exits = new.exits.clone();
        }
        let mut party = std::mem::take(&mut data.party);
        for (index, change) in changes.party.iter().enumerate() {
            let MemberChange::Update(change) = change else {
                ensure!(index < party.len(), "Missing new party member");
                continue;
            };
            if index == party.len() {
                let guid = match change.guid {
                    0 => Self::take_guid(&mut data)?,
                    guid => guid,
                };
                let punch = match change.unarmed_guid {
                    0 => Self::take_guid(&mut data)?,
                    guid => guid,
                };
                let mut member = (changes.make)(KIND_PLAYER, guid, &change.template);
                member.flags |= THING_PLACED;
                member.frames.clone_from(&change.frames);
                member.previous_transform = change.first_place.unwrap_or(thing::AT_ORIGIN);
                if let Some(unarmed) = member.actor_mut().and_then(|a| a.unarmed.as_mut()) {
                    unarmed.guid = punch;
                }
                party.push(member);
            } else if change.guid != 0 {
                party[index].guid = change.guid;
            }
        }
        // Whoever leads a new campaign is written before any template is read.
        for member in party.iter_mut().filter(|m| m.render == Render::None) {
            let made = (changes.make)(member.kind, member.guid, &member.template.text());
            member.render = made.render;
            if member.motion.is_none() {
                member.motion = made.motion;
            }
            if member.description.is_empty() {
                member.description = made.description;
            }
        }
        for (index, change) in changes.party.iter().enumerate() {
            if let MemberChange::Update(change) = change {
                apply_actor(
                    &mut data,
                    &mut party[index],
                    changes.current,
                    change,
                    changes.make,
                )?;
            }
        }
        data.selected = party[changes.active].guid;
        data.party = party
            .into_iter()
            .zip(&changes.party)
            .filter(|(_, change)| !matches!(change, MemberChange::Left))
            .map(|(member, _)| member)
            .collect();
        // Things the game numbered may go by guids past the saved counter.
        let end = data
            .party
            .iter()
            .flat_map(|member| {
                let actor = member.actor();
                std::iter::once(member.guid)
                    .chain(
                        actor
                            .into_iter()
                            .flat_map(|a| a.inventory.iter().map(|i| i.guid)),
                    )
                    .chain(actor.into_iter().flat_map(|a| {
                        [&a.held, &a.unarmed, &a.worn]
                            .into_iter()
                            .flatten()
                            .map(|t| t.guid)
                    }))
            })
            .max()
            .map_or(0, |guid| guid.saturating_add(1));
        if data.guid_counters[0] < end {
            data.guid_counters[0] = end;
        }
        let mut next_script = data.guid_counters[1].max(1);
        number_scripts(&mut data.party, &mut next_script);
        data.guid_counters[1] = next_script;
        write_quests(&mut data, &changes.quests)?;
        Self::from_campaign(data)
    }
}

impl ItemUpdate {
    /// What the record of a carried item keeps.
    pub(crate) fn from_thing(thing: &Thing) -> Option<Self> {
        let item = thing.item()?;
        Some(Self {
            guid: thing.guid,
            template: thing.template.text(),
            kind: thing.kind,
            charges: item.charges,
            flags: Some(item.flags),
            placement: Some([item.slot, item.grid[0], item.grid[1]]),
            given: given_effects(item),
            held: false,
            state: ItemState::read(thing),
        })
    }

    /// What an actor carries, the item in hand last.
    pub(crate) fn carried(actor: &thing::Actor) -> Vec<Self> {
        let held = actor.held.as_ref().and_then(Self::from_thing);
        let held = held.map(|item| Self { held: true, ..item });
        let inventory = actor.inventory.iter().filter_map(Self::from_thing);
        inventory.chain(held).collect()
    }
}

/// Makes the records of what an actor carries what `items` lists. A record saved before is
/// kept by its guid, with what the game keeps of it that `items` does not say.
pub(crate) fn merge_inventory(
    actor: &mut thing::Actor,
    items: &[ItemUpdate],
    make: MakeThing,
) -> Result<()> {
    let mut unused = actor.inventory.clone();
    unused.extend(actor.held.clone());
    let mut inventory = Vec::new();
    let mut held = None;
    for item in items {
        let mut record = match unused.iter().position(|t| t.guid == item.guid) {
            Some(i) => unused.remove(i),
            None => new_item_record(item, item.guid, make)?,
        };
        update_item_record(&mut record, item)?;
        if item.held {
            held = Some(record);
        } else {
            inventory.push(record);
        }
    }
    actor.inventory = inventory;
    actor.held = held;
    Ok(())
}

/// The record of an item carried in an inventory, made afresh.
pub(crate) fn new_item_record(item: &ItemUpdate, guid: u32, make: MakeThing) -> Result<Thing> {
    ensure!(
        matches!(item.kind, KIND_ITEM | KIND_WEAPON | KIND_AMMO),
        "Invalid inventory item"
    );
    Ok(make(item.kind, guid, &item.template))
}

/// Writes what changed of a carried item into its record.
pub(crate) fn update_item_record(record: &mut Thing, item: &ItemUpdate) -> Result<()> {
    if item.guid != 0 {
        record.guid = item.guid;
    }
    item.state.write(record);
    let fields = record
        .item_mut()
        .ok_or(SaveError("Inventory record is not an item"))?;
    if let Some(flags) = item.flags {
        fields.flags = flags;
    }
    fields.charges = item.charges;
    if let Some([slot, x, y]) = item.placement {
        fields.slot = slot;
        fields.grid = [x, y];
    }
    for (effect, &guid) in fields.modifiers.iter_mut().zip(&item.given) {
        // The game leaves the guid of an effect that is gone.
        if guid != 0 {
            effect.values[3] = guid;
        }
    }
    Ok(())
}

/// Keeps the weapon a script made an actor fight with in place of its own, and the shape it
/// took, as the game keeps them.
pub(crate) fn set_override_and_shape(
    actor: &mut thing::Actor,
    override_weapon: Option<&OverrideWeapon>,
    shape: Option<&(String, u32)>,
    make: MakeThing,
) {
    actor.worn = override_weapon.map(|over| {
        let (guid, template) = (over.guid, &over.template);
        let mut weapon = actor
            .worn
            .take()
            .filter(|weapon| {
                weapon.guid == guid && weapon.template.text().eq_ignore_ascii_case(template)
            })
            .unwrap_or_else(|| make(KIND_WEAPON, guid, template));
        let state = ItemState {
            attack_mode: over.attack_mode,
            ..Default::default()
        };
        state.write(&mut weapon);
        weapon
    });
    if override_weapon.is_some() {
        actor.flags2 |= ACTOR_WEAPON_OVERRIDDEN;
    } else {
        actor.flags2 &= !ACTOR_WEAPON_OVERRIDDEN;
    }
    actor.shape = shape.map(|(template, flags)| (Name::new(template), *flags));
}

fn apply_actor(
    data: &mut Campaign,
    thing: &mut Thing,
    current: usize,
    change: &ActorUpdate,
    make: MakeThing,
) -> Result<()> {
    thing.location = current as i32;
    change.look.write(thing);
    if let Some(actor) = thing.actor_mut()
        && actor.selected_discipline.is_empty()
        && let (Some(unarmed), Some(template)) = (&mut actor.unarmed, &change.unarmed_template)
    {
        *unarmed = make(KIND_WEAPON, unarmed.guid, template);
    }
    if change.unarmed_guid != 0
        && let Some(unarmed) = thing.actor_mut().and_then(|a| a.unarmed.as_mut())
    {
        unarmed.guid = change.unarmed_guid;
    }
    if let Some(actor) = thing.actor_mut() {
        [actor.flags, actor.flags2] = change.flags;
        actor.flags |= ACTOR_IN_PARTY;
        set_override_and_shape(
            actor,
            change.override_weapon.as_ref(),
            change.shape.as_ref(),
            make,
        );
        change.traits.write(actor);
        actor.equipped = change.equipped;
        // With nothing else in hand the member fights with the unarmed weapon.
        if actor.equipped[0] == 0 {
            actor.equipped[0] = actor.unarmed.as_ref().map_or(0, |weapon| weapon.guid);
        }
    }
    if let Some(sector) = change.sector {
        thing.sector = sector as i32;
    }
    let turned = transform_yaw(&thing.transform) - change.yaw;
    if thing.transform[9..] != change.transform[9..] || turned.abs() > 1e-3 {
        thing.transform = change.transform;
    }
    let actor = thing
        .actor_mut()
        .ok_or(SaveError("Party member is not an actor"))?;
    let mut unused = std::mem::take(&mut actor.inventory);
    unused.extend(actor.held.take());
    let mut inventory = Vec::new();
    let mut held = None;
    for item in &change.inventory {
        // An item saved before is the one with its guid; one saved by a version that gave
        // items guids of their own is found by template.
        let saved = unused
            .iter()
            .position(|t| item.guid != 0 && t.guid == item.guid)
            .or_else(|| {
                unused
                    .iter()
                    .position(|t| t.template.text().eq_ignore_ascii_case(&item.template))
            });
        let mut record = if let Some(i) = saved {
            unused.remove(i)
        } else {
            let guid = match item.guid {
                0 => NsgFile::take_guid(data)?,
                guid => guid,
            };
            new_item_record(item, guid, make)?
        };
        update_item_record(&mut record, item)?;
        if item.held {
            held = Some(record);
        } else {
            inventory.push(record);
        }
    }
    let mut effects = change.effects.clone();
    for effect in effects.iter_mut().filter(|effect| effect.guid == 0) {
        effect.guid = data.next_effect_id;
        data.next_effect_id = effect
            .guid
            .checked_add(1)
            .ok_or(SaveError("Guid overflow"))?;
    }
    let actor = thing.actor_mut().expect("checked above");
    actor.inventory = inventory;
    actor.held = held;
    actor.effects = merge_effects(std::mem::take(&mut actor.effects), &effects);
    actor.vitals[0] = change.health;
    actor.vitals[1] = change.max_health;
    actor.stats = change.stats;
    actor.base_stats = change.base_stats;
    if let ThingData::Player(_, player) = &mut thing.data {
        player.xp = change.xp;
        player.total_xp = change.total_xp;
        change.player.write(player);
    }
    Ok(())
}

/// Quests already in the journal keep their slot and the fields the game state does not
/// track; new ones take the first free slot.
fn write_quests(data: &mut Campaign, quests: &[Quest]) -> Result<()> {
    let mut records = Vec::new();
    for quest in quests {
        let Some(slot) = quest.slot else { continue };
        let mut record = data
            .quests
            .iter()
            .find(|q| q.slot == slot)
            .cloned()
            .ok_or(SaveError("Missing quest record"))?;
        ensure!(
            record.steps.len() == quest.items.len(),
            "Changed quest layout"
        );
        record.flags = quest.flags;
        for (step, item) in record.steps.iter_mut().zip(&quest.items) {
            step.flags = item.flags;
            step.num_steps = item.num_steps;
            step.cur_step = item.cur_step;
        }
        records.push(record);
    }
    for quest in quests.iter().filter(|q| q.slot.is_none()) {
        let slot = (0..QUEST_SLOTS)
            .find(|i| records.iter().all(|r| r.slot != *i))
            .ok_or(SaveError("Quest slots full"))?;
        records.push(QuestRecord {
            slot,
            name: Name::new(&quest.name),
            text_key: Name::new(&quest.text_key),
            detail_key: Name::new(&quest.detail_key),
            index: slot,
            flags: quest.flags,
            value: quest.value,
            icon_template: Name::new(&quest.icon_template),
            field_30: 0,
            steps: quest
                .items
                .iter()
                .map(|item| QuestStep {
                    text_key: Name::new(&item.text_key),
                    detail_key: Name::new(&item.detail_key),
                    flags: item.flags,
                    value: item.value,
                    icon_template: Name::new(&item.icon_template),
                    num_steps: item.num_steps,
                    cur_step: item.cur_step,
                })
                .collect(),
        });
    }
    data.quests = records;
    Ok(())
}

pub fn parse_nsg(bytes: &[u8]) -> Result<NsgFile> {
    NsgFile::parse(bytes.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn fresh_player_has_unarmed_equipment() {
        let file = NsgFile::create("test.nsc", &[Location::default()], "", "Christof").unwrap();
        assert_eq!(file.party[0].unarmed.as_ref().unwrap().template, "punch");
        let bytes = file.main_bytes();
        assert_eq!(parse_nsg(&bytes).unwrap().main_bytes(), bytes);
    }

    #[test]
    fn campaign_roundtrip_preserves_travel_and_journal() {
        let mut town = Location {
            name: "Town".into(),
            initial_scene_name: "Day".into(),
            ..Default::default()
        };
        town.exits.push(Exit {
            flags: 1,
            target: 1,
            entrance: 3,
        });
        let cave = Location {
            name: "Cave".into(),
            ..Default::default()
        };
        let mut file = NsgFile::create("test.nsc", &[town, cave], "test.nmf", "hero").unwrap();
        file.set_elapsed_ms(2200);
        let mut locations = file.locations.clone();
        locations[0].scene = "Night".into();
        locations[0].exits[0].flags = 0;
        let mut quest = Quest::new("Search".into());
        quest.items.push(QuestItem {
            flags: 1,
            num_steps: 4,
            cur_step: 2,
            text_key: "key".into(),
            detail_key: "detail".into(),
            value: 10,
            icon_template: "icon".into(),
        });
        let mut flags = [0; 32];
        flags[1] = 1 << 11;
        let changes = CampaignUpdate {
            make: &Thing::new,
            title: "Camp".into(),
            current: 1,
            gold: 15,
            active: 0,
            locations,
            party: vec![MemberChange::Keep],
            quests: vec![quest],
            chronicle_flags: flags,
            state: Default::default(),
        };
        let updated = file.updated(changes).unwrap();
        let saved = parse_nsg(&updated.main_bytes()).unwrap();
        assert_eq!(saved.elapsed_ms(), 2200);
        assert_eq!(saved.current, 1);
        assert_eq!(saved.locations[0].scene, "Night");
        assert_eq!(saved.locations[0].exits[0].flags, 0);
        assert_eq!(saved.locations[0].exits[0].entrance, 3);
        assert_eq!(saved.quests[0].items[0].cur_step, 2);
        assert_eq!(saved.gold, 15);
        assert_eq!(saved.chronicle_flags(), &flags);
        assert_eq!(saved.title, "Camp");
        assert_eq!(file.locations[0].scene, "Day");
    }

    fn member(template: &str, x: f32) -> ActorUpdate {
        ActorUpdate {
            guid: 0,
            unarmed_guid: 0,
            unarmed_template: None,
            flags: [0; 2],
            traits: ActorTraits::default(),
            player: PlayerTraits::default(),
            equipped: [0; 6],
            override_weapon: None,
            shape: None,
            look: thing::Look::default(),
            template: template.into(),
            transform: thing::yaw_transform([x, 2., 3.], 90.),
            yaw: 90.,
            first_place: None,
            frames: Vec::new(),
            sector: Some(4),
            health: 50f32.to_bits(),
            max_health: 100f32.to_bits(),
            stats: [7; 19],
            base_stats: [8; 19],
            xp: 11,
            total_xp: 12,
            inventory: vec![ItemUpdate {
                guid: 900 + x as u32,
                template: "sword".into(),
                kind: KIND_WEAPON,
                charges: 3,
                flags: Some(0x200),
                placement: Some([1, 2, 3]),
                given: Vec::new(),
                held: false,
                state: ItemState::default(),
            }],
            effects: vec![EffectState {
                guid: 40 + x as u32,
                name: "ef_haste".into(),
                ends_at: 5000,
                acts_at: 0,
                creator: 0,
                flags: 0,
                level: 2,
                value: 1f32.to_bits(),
                int_param: 0,
                float_param: 0,
                script: Some(EffectScript {
                    class_name: "EffectDiscCelerity".into(),
                    data: vec![5, 0, 0, 0],
                }),
            }],
        }
    }

    #[test]
    fn an_override_and_a_shape_of_a_member_are_kept_and_dropped() {
        let file = NsgFile::create("test.nsc", &[Location::default()], "", "hero").unwrap();
        let update = |override_weapon, shape| CampaignUpdate {
            make: &Thing::new,
            title: String::new(),
            current: 0,
            gold: 0,
            active: 0,
            locations: file.locations.clone(),
            party: vec![MemberChange::Update(ActorUpdate {
                equipped: [700, 1, 0, 0, 0, 0],
                override_weapon,
                shape,
                ..member("hero", 1.)
            })],
            quests: Vec::new(),
            chronicle_flags: [0; 32],
            state: Default::default(),
        };
        let on = file
            .updated(update(
                Some(OverrideWeapon {
                    guid: 700,
                    template: "torch_weapon".into(),
                    attack_mode: Some(1),
                }),
                Some(("wolf".into(), 1)),
            ))
            .unwrap();
        let saved = parse_nsg(&on.main_bytes()).unwrap();
        let hero = &saved.party[0];
        assert_eq!(hero.override_weapon.as_ref().unwrap().guid, 700);
        assert_eq!(
            hero.override_weapon.as_ref().unwrap().template,
            "torch_weapon"
        );
        assert_eq!(
            hero.override_weapon.as_ref().unwrap().state.attack_mode,
            Some(1)
        );
        assert_eq!(hero.shape, Some(("wolf".into(), 1)));
        assert_eq!(hero.equipped, [700, 1, 0, 0, 0, 0]);

        // What the save tells of the weapon stays while the actor fights with it.
        let mut saved = saved;
        if let ThingData::Player(actor, _) = &mut saved.data.party[0].data {
            actor.worn.as_mut().unwrap().description = Name::new("TORCH");
        }
        let description = |guid| {
            let weapon = Some(OverrideWeapon {
                guid,
                template: "torch_weapon".into(),
                attack_mode: None,
            });
            let file = saved.updated(update(weapon, None)).unwrap();
            let ThingData::Player(actor, _) = &file.campaign().party[0].data else {
                panic!("The hero is not a player");
            };
            actor.worn.as_ref().unwrap().description.text()
        };
        assert_eq!(description(700), "TORCH");
        assert_ne!(description(701), "TORCH");

        let off = saved.updated(update(None, None)).unwrap();
        let saved = parse_nsg(&off.main_bytes()).unwrap();
        assert!(saved.party[0].override_weapon.is_none() && saved.party[0].shape.is_none());
        let actor = off.campaign().party[0].actor().unwrap();
        assert_eq!(actor.flags2 & ACTOR_WEAPON_OVERRIDDEN, 0);
        assert!(actor.worn.is_none());
    }

    #[test]
    fn what_scripts_make_a_member_look_like_is_saved() {
        let file = NsgFile::create("test.nsc", &[Location::default()], "", "hero").unwrap();
        let update = |file: &NsgFile, look| {
            let made = file.updated(CampaignUpdate {
                make: &Thing::new,
                title: String::new(),
                current: 0,
                gold: 0,
                active: 0,
                locations: file.locations.clone(),
                party: vec![MemberChange::Update(ActorUpdate {
                    look,
                    ..member("hero", 1.)
                })],
                quests: Vec::new(),
                chronicle_flags: [0; 32],
                state: Default::default(),
            });
            parse_nsg(&made.unwrap().main_bytes()).unwrap()
        };
        let human = thing::Look {
            model: Some("human.nod".into()),
            motion_set: Some("human.nag".into()),
        };
        // A new campaign's leader has no model until they are drawn with one.
        let mut file = file;
        file.data.party[0].render = Render::Model {
            flags: 0,
            skin: None,
            model: Name::new("hero.nod"),
            animation: None,
        };
        let saved = update(&file, human.clone());
        assert_eq!(saved.party[0].look, human);
        // A look nothing is known of stays as it was saved.
        let saved = update(&saved, thing::Look::default());
        assert_eq!(saved.party[0].look, human);
    }

    #[test]
    fn companions_who_joined_are_saved_with_their_things() {
        let file = NsgFile::create("test.nsc", &[Location::default()], "", "hero").unwrap();
        let updated = file
            .updated(CampaignUpdate {
                make: &Thing::new,
                title: String::new(),
                current: 0,
                gold: 0,
                active: 1,
                locations: file.locations.clone(),
                party: vec![
                    MemberChange::Update(member("hero", 1.)),
                    MemberChange::Update(member("wilhelm", 5.)),
                ],
                quests: Vec::new(),
                chronicle_flags: [0; 32],
                state: Default::default(),
            })
            .unwrap();
        let saved = parse_nsg(&updated.main_bytes()).unwrap();
        assert_eq!(saved.party.len(), 2);
        assert_eq!(saved.active, 1);
        let joined = &saved.party[1];
        assert_eq!(joined.name, "wilhelm");
        assert_eq!(joined.position, [5., 2., 3.]);
        assert!((joined.yaw - 90.).abs() < 1e-3);
        assert_eq!(joined.xp, 11);
        assert_eq!(joined.items[0].template, "sword");
        assert_eq!(joined.items[0].slot, 1);
        assert_eq!(joined.items[0].grid, [2, 3]);
        // With nothing in hand the member fights with the unarmed weapon, as the game saves it.
        let actor = updated.campaign().party[1].actor().unwrap();
        assert_eq!(actor.equipped[0], actor.unarmed.as_ref().unwrap().guid);
        assert!(joined.override_weapon.is_none() && joined.shape.is_none());
        assert_eq!(
            joined.effects,
            member("", 5.).effects,
            "effects keep their guid and time"
        );
        let again = saved
            .updated(CampaignUpdate {
                make: &Thing::new,
                title: String::new(),
                current: 0,
                gold: 0,
                active: 1,
                locations: saved.locations.clone(),
                party: vec![
                    MemberChange::Update(member("hero", 1.)),
                    MemberChange::Update(member("wilhelm", 5.)),
                ],
                quests: Vec::new(),
                chronicle_flags: [0; 32],
                state: Default::default(),
            })
            .unwrap();
        let effect_guids: Vec<_> = again.campaign().party[1]
            .actor()
            .unwrap()
            .effects
            .iter()
            .map(|e| e.values[EFFECT_GUID])
            .collect();
        let before: Vec<_> = updated.campaign().party[1]
            .actor()
            .unwrap()
            .effects
            .iter()
            .map(|e| e.values[EFFECT_GUID])
            .collect();
        assert_eq!(effect_guids, before, "a saved effect keeps its guid");
        let mut moved = member("wilhelm", 5.);
        let script = moved.effects[0].script.as_mut().unwrap();
        script.data = [6u32, 4242].iter().flat_map(|w| w.to_le_bytes()).collect();
        moved.guid = 4242;
        let later = parse_nsg(
            &saved
                .updated(CampaignUpdate {
                    make: &Thing::new,
                    title: String::new(),
                    current: 0,
                    gold: 0,
                    active: 1,
                    locations: saved.locations.clone(),
                    party: vec![MemberChange::Keep, MemberChange::Update(moved)],
                    quests: Vec::new(),
                    chronicle_flags: [0; 32],
                    state: Default::default(),
                })
                .unwrap()
                .main_bytes(),
        )
        .unwrap();
        let script = later.party[1].effects[0].script.clone().unwrap();
        let words: Vec<u32> = script
            .data
            .chunks(4)
            .map(|w| u32::from_le_bytes(w.try_into().unwrap()))
            .collect();
        assert_eq!(words, [6, 4242], "the script's new data is saved as it is");
        assert_eq!(
            later.party[1].guid, 4242,
            "the member takes the guid they go by"
        );
        let script_guid = |file: &NsgFile| {
            let actor = file.campaign().party[1].actor().unwrap();
            actor.effects[0].script.as_ref().unwrap().guid
        };
        let given = script_guid(&updated);
        assert!((1..updated.next_script_id()).contains(&given));
        assert_eq!(script_guid(&later), given, "a saved script keeps its guid");
        let guids: std::collections::BTreeSet<_> = updated
            .campaign()
            .party
            .iter()
            .flat_map(|t| {
                std::iter::once(t.guid).chain(t.actor().unwrap().inventory.iter().map(|i| i.guid))
            })
            .collect();
        assert_eq!(guids.len(), 4, "every thing has its own guid");
        assert!(updated.next_id().unwrap() > *guids.iter().max().unwrap());
    }

    #[test]
    fn a_companion_who_left_is_dropped_from_the_party() {
        let file = NsgFile::create("test.nsc", &[Location::default()], "", "hero").unwrap();
        let update = |file: &NsgFile, party, active| CampaignUpdate {
            make: &Thing::new,
            title: String::new(),
            current: 0,
            gold: 0,
            active,
            locations: file.locations.clone(),
            party,
            quests: Vec::new(),
            chronicle_flags: [0; 32],
            state: Default::default(),
        };
        let three = file
            .updated(update(
                &file,
                vec![
                    MemberChange::Keep,
                    MemberChange::Update(member("wilhelm", 5.)),
                    MemberChange::Update(member("serena", 6.)),
                ],
                2,
            ))
            .unwrap();
        let two = three
            .updated(update(
                &three,
                vec![MemberChange::Keep, MemberChange::Left, MemberChange::Keep],
                2,
            ))
            .unwrap();
        let saved = parse_nsg(&two.main_bytes()).unwrap();
        let names: Vec<_> = saved.party.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["hero", "serena"]);
        assert_eq!(saved.active, 1, "the leader is still the one who led");
        assert!(
            three
                .updated(update(
                    &three,
                    vec![MemberChange::Keep, MemberChange::Keep, MemberChange::Left],
                    2,
                ))
                .is_err(),
            "the leader cannot leave"
        );
    }

    #[test]
    fn incomplete_campaign_is_rejected() {
        let file = NsgFile::create("test.nsc", &[Location::default()], "", "hero").unwrap();
        let bytes = file.main_bytes();
        for end in [
            0,
            NsgFile::HEADER_SIZE - 1,
            NsgFile::HEADER_SIZE,
            bytes.len() / 2,
            bytes.len() - 1,
        ] {
            assert!(parse_nsg(&bytes[..end]).is_err());
        }
    }

    #[test]
    #[ignore = "GAME_DATA with the game's own saves"]
    fn game_slots() {
        let root = PathBuf::from(std::env::var("GAME_DATA").unwrap()).join("SaveGames");
        let mut count = 0;
        for i in 0..30 {
            let p = root.join(format!("SP{i}/!main.nsg"));
            if !p.exists() {
                continue;
            }
            let b = std::fs::read(p).unwrap();
            let save = NsgFile::parse(b.clone()).unwrap_or_else(|e| panic!("SP{i} {e:#}"));
            assert_eq!(save.main_bytes(), b);
            let same = save
                .updated(CampaignUpdate {
                    make: &Thing::new,
                    title: save.title.clone(),
                    current: save.current,
                    gold: save.gold,
                    active: save.active,
                    locations: save.locations.clone(),
                    party: save.party.iter().map(|_| MemberChange::Keep).collect(),
                    quests: save.quests.clone(),
                    chronicle_flags: *save.chronicle_flags(),
                    state: save.state(),
                })
                .unwrap();
            let written = same.main_bytes();
            let differs = written.iter().zip(&b).position(|(x, y)| x != y);
            assert!(
                written == b,
                "SP{i}: an unchanged update differs at {differs:?} ({} / {} bytes)",
                written.len(),
                b.len()
            );
            assert!(NsgFile::parse(b[..b.len() - 1].to_vec()).is_err());
            count += 1;
        }
        assert!(count > 0);
    }
}
