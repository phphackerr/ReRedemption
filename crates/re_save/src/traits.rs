//! What an actor is, past its stats and what it carries, as the campaign and world files keep it.
use crate::stream::Name;
use crate::thing::{Actor, Discipline, Player};

/// The aura of an actor described by a text of its own rather than by one of the game's.
pub const AURA_OWN_TEXT: u8 = 0x22;
/// The name saved for an actor that has no discipline chosen.
const NO_DISCIPLINE: &str = "...";
/// Set on a discipline the actor has not been given a level of yet.
const DISCIPLINE_NEW: u32 = 8;
/// Where a discipline keeps its flags, level and quick slot.
const DISCIPLINE_FLAGS: usize = 0;
const DISCIPLINE_LEVEL: usize = 1;
const DISCIPLINE_SLOT: usize = 2;
const DISCIPLINE_USES: usize = 3;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DisciplineState {
    pub name: String,
    /// -1 for a discipline the actor may learn next.
    pub level: i32,
    /// The quick slot it is in, or -1.
    pub slot: i32,
    /// How many times the actor has cast it.
    pub uses: u32,
    /// The actor may learn it and has not been shown so yet.
    pub new: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActorTraits {
    /// The actor's kind: vampire, ghoul, human or other.
    pub archetype: Option<u8>,
    /// Which of the game's auras the actor has, or [`AURA_OWN_TEXT`].
    pub aura: u8,
    pub aura_text: Option<String>,
    pub clan: Option<String>,
    pub team: u8,
    /// The team the actor goes back to when what turned it wears off.
    pub own_team: u8,
    pub treasure_class: u32,
    pub walk_speed: u32,
    pub run_speed: u32,
    /// The experience the party gets for killing the actor.
    pub kill_experience: u32,
    pub soaks: [u32; 10],
    pub base_soaks: [u32; 10],
    /// The one the actor came by last is first.
    pub disciplines: Vec<DisciplineState>,
    pub selected_discipline: Option<String>,
    /// The game time at which the body of a dead actor fades from sight, or 0.
    pub body_fades_at: u32,
}

impl Default for ActorTraits {
    /// An actor before its template says anything of it.
    fn default() -> Self {
        Self {
            archetype: None,
            aura: 0,
            aura_text: None,
            clan: None,
            team: 8,
            own_team: 8,
            treasure_class: 0,
            walk_speed: 0,
            run_speed: 0,
            kill_experience: 0,
            soaks: [0; 10],
            base_soaks: [0; 10],
            disciplines: Vec::new(),
            selected_discipline: None,
            body_fades_at: 0,
        }
    }
}

/// What a player is besides an actor.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlayerTraits {
    pub display_name: String,
    pub head_model: Option<String>,
}

impl ActorTraits {
    /// `None` when the record was never given any.
    pub(crate) fn read(actor: &Actor) -> Option<Self> {
        let selected = actor.selected_discipline.text();
        if selected.is_empty() {
            return None;
        }
        Some(Self {
            archetype: Some(actor.archetype),
            aura: actor.field_1fe,
            aura_text: (actor.field_1fe == AURA_OWN_TEXT)
                .then(|| re_core::decode_game_text(&actor.description)),
            clan: actor.group.as_ref().map(Name::text),
            team: actor.field_1ff,
            own_team: actor.field_200,
            treasure_class: actor.field_22c,
            walk_speed: actor.vitals[2],
            run_speed: actor.vitals[3],
            kill_experience: actor.vitals[6],
            soaks: actor.soaks,
            base_soaks: actor.base_soaks,
            disciplines: actor
                .disciplines
                .iter()
                .map(|d| DisciplineState {
                    name: d.name.text(),
                    level: d.values[DISCIPLINE_LEVEL] as i32,
                    slot: d.values[DISCIPLINE_SLOT] as i32,
                    uses: d.values[DISCIPLINE_USES],
                    new: d.values[DISCIPLINE_FLAGS] & DISCIPLINE_NEW != 0,
                })
                .collect(),
            selected_discipline: (selected != NO_DISCIPLINE).then_some(selected),
            body_fades_at: actor.body_fades_at,
        })
    }

    /// Writes what the actor's template gave it, which its record keeps from then on.
    fn write_template(&self, actor: &mut Actor) {
        actor.group = self.clan.as_deref().map(Name::new);
        actor.field_22c = self.treasure_class;
        actor.vitals[2] = self.walk_speed;
        actor.vitals[3] = self.run_speed;
        actor.vitals[6] = self.kill_experience;
    }

    /// Writes what changes in play, leaving the rest of the record as it was saved.
    pub(crate) fn write(&self, actor: &mut Actor) {
        if actor.selected_discipline.is_empty() {
            self.write_template(actor);
        }
        actor.field_1ff = self.team;
        actor.field_200 = self.own_team;
        if let Some(archetype) = self.archetype {
            actor.archetype = archetype;
        }
        actor.field_1fe = self.aura;
        if let Some(text) = &self.aura_text {
            actor.description = text
                .chars()
                .map(|ch| u8::try_from(ch).unwrap_or(b'?'))
                .collect();
        }
        actor.soaks = self.soaks;
        actor.base_soaks = self.base_soaks;
        actor.body_fades_at = self.body_fades_at;
        let mut records = std::mem::take(&mut actor.disciplines);
        for state in &self.disciplines {
            let known = records
                .iter()
                .position(|record| record.name.text().eq_ignore_ascii_case(&state.name));
            // One without a script guid takes the next free one when the game reads it.
            let mut record = known.map_or_else(
                || Discipline {
                    name: Name::new(&state.name.to_ascii_lowercase()),
                    values: [0; 5],
                },
                |index| records.remove(index),
            );
            let values = &mut record.values;
            values[DISCIPLINE_FLAGS] &= !DISCIPLINE_NEW;
            if state.new {
                values[DISCIPLINE_FLAGS] |= DISCIPLINE_NEW;
            }
            values[DISCIPLINE_LEVEL] = state.level as u32;
            values[DISCIPLINE_SLOT] = state.slot as u32;
            values[DISCIPLINE_USES] = state.uses;
            actor.disciplines.push(record);
        }
        let selected = self.selected_discipline.as_deref();
        let selected = selected.unwrap_or(NO_DISCIPLINE);
        if actor.selected_discipline.text() != selected {
            actor.selected_discipline.set(selected);
        }
    }
}

impl PlayerTraits {
    pub(crate) fn read(player: &Player) -> Self {
        Self {
            display_name: player.display_name.text(),
            head_model: player.head_model.as_ref().map(Name::text),
        }
    }

    pub(crate) fn write(&self, player: &mut Player) {
        if player.display_name.text() != self.display_name {
            player.display_name.set(&self.display_name);
        }
        if player.head_model.as_ref().map(Name::text) != self.head_model {
            player.head_model = self.head_model.as_deref().map(Name::new);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stream::{Output, read_all};
    use crate::thing::{KIND_PLAYER, Thing, ThingData};

    #[test]
    fn a_record_keeps_what_it_holds_of_a_discipline_past_its_level_and_slot() {
        let mut thing = Thing::new(KIND_PLAYER, 5, "hero");
        let ThingData::Player(actor, _) = &mut thing.data else {
            unreachable!()
        };
        let state = |name: &str, level, slot| DisciplineState {
            name: name.into(),
            level,
            slot,
            uses: 6,
            new: level == -1,
        };
        let mut traits = ActorTraits {
            clan: Some("brujah".into()),
            team: 3,
            own_team: 3,
            walk_speed: 100f32.to_bits(),
            disciplines: vec![state("Potence", -1, -1), state("Celerity", 1, -1)],
            ..Default::default()
        };
        assert_eq!(ActorTraits::read(actor), None);
        traits.write(actor);
        assert_eq!(actor.selected_discipline.text(), "...");
        assert_eq!((actor.field_1ff, actor.field_200), (3, 3));
        assert_eq!(actor.disciplines[0].name.text(), "potence");
        assert_eq!(actor.disciplines[0].values, [8, u32::MAX, u32::MAX, 6, 0]);
        assert_eq!(actor.disciplines[1].values, [0, 1, u32::MAX, 6, 0]);
        actor.disciplines[0].values[4] = 41;
        actor.disciplines[1].values[4] = 40;
        actor.disciplines[1].values[0] = 2;
        actor.vitals[2] = 70f32.to_bits();

        // Reading a save turns their order round.
        traits.disciplines = vec![state("Celerity", 2, 3), state("Potence", 0, -1)];
        traits.selected_discipline = Some("celerity".into());
        traits.aura = AURA_OWN_TEXT;
        traits.aura_text = Some("Calm".into());
        traits.write(actor);
        assert_eq!(actor.disciplines[0].values, [2, 2, 3, 6, 40]);
        assert_eq!(actor.disciplines[1].values, [0, 0, u32::MAX, 6, 41]);
        assert_eq!(actor.vitals[2], 70f32.to_bits());
        let read = ActorTraits::read(actor).unwrap();
        assert_eq!(read.selected_discipline, traits.selected_discipline);
        assert_eq!(read.aura_text.as_deref(), Some("Calm"));
        assert_eq!(read.disciplines.len(), 2);

        traits.disciplines.remove(0);
        traits.selected_discipline = None;
        traits.write(actor);
        assert_eq!(actor.disciplines.len(), 1);
        assert_eq!(ActorTraits::read(actor).unwrap().selected_discipline, None);
    }

    #[test]
    fn what_an_actor_has_of_its_own_is_kept_before_what_effects_make_of_it() {
        let mut thing = Thing::new(KIND_PLAYER, 5, "hero");
        let word = |bytes: &[u8], value: u32| {
            let value = value.to_le_bytes();
            bytes.windows(4).position(|w| w == value).unwrap()
        };
        let actor = thing.actor_mut().unwrap();
        (actor.base_stats[0], actor.stats[0]) = (0x1111_1111, 0x2222_2222);
        (actor.base_soaks[0], actor.soaks[0]) = (0x3333_3333, 0x4444_4444);
        // A record from before this was known holds them the other way round.
        let bytes = |thing: &Thing| {
            let mut out = Output::default();
            thing.write(&mut out);
            out.0
        };
        let old = bytes(&thing);
        assert!(word(&old, 0x2222_2222) < word(&old, 0x1111_1111));
        assert_eq!(read_all(&old, Thing::read).unwrap(), thing);

        thing.actor_mut().unwrap().selected_discipline = Name::new(NO_DISCIPLINE);
        let new = bytes(&thing);
        assert!(word(&new, 0x1111_1111) < word(&new, 0x3333_3333));
        assert!(word(&new, 0x3333_3333) < word(&new, 0x2222_2222));
        assert!(word(&new, 0x2222_2222) < word(&new, 0x4444_4444));
        assert_eq!(read_all(&new, Thing::read).unwrap(), thing);
    }
}
