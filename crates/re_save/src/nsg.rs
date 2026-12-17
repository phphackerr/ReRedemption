//! NSG campaign, party and quest data.
use crate::io::*;
mod party;
mod quests;
use crate::io::records::actor_record;
pub use party::{ActorUpdate, ItemUpdate, SavedActor, SavedItem};
pub use quests::{Quest, QuestItem};
use quests::{read_quests, write_quests};

mod travel;
pub use travel::{Exit, Location, SavedLocation};
use travel::{TITLE_WIDTH, Travel, read_header};
pub struct CampaignUpdate {
    pub title: String,
    pub current: usize,
    pub gold: i32,
    pub active: usize,
    pub locations: Vec<SavedLocation>,
    pub party: Vec<Option<ActorUpdate>>,
    pub quests: Vec<Quest>,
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
    travel: Travel,
    clock: usize,
    pub quests: Vec<Quest>,
    main: Vec<u8>,
    quest_block: std::ops::Range<usize>,
}

impl NsgFile {
    pub const HEADER_SIZE: usize = TITLE_WIDTH + 8;
    pub fn header(b: &[u8]) -> Result<String> {
        read_header(&mut Reader::new(b))
    }
    pub fn parse(main: Vec<u8>) -> Result<Self> {
        let b = &main;
        let mut reader = Reader::new(b);
        let title = read_header(&mut reader)?;
        let (travel, chronicle, current, locations) = Travel::read(&mut reader)?;
        let (end, entries) = read_quests(b, reader.position)?;
        let quests = reader.position..end;
        tag(b, quests.end, 7)?;
        // Variable quest, script, timer and vault blocks. Locate the party
        // by its 0x0c header, count, selected GUID and first player tag.
        let first = b[quests.end..]
            .windows(8)
            .enumerate()
            .find_map(|(at, bytes)| {
                let start = quests.end + at;
                (bytes == [7, 0, 0, 0, 30, 0, 0, 0]
                    && word(b, start - 48).ok() == Some(12)
                    && matches!(word(b, start - 8), Ok(1..=4)))
                .then_some(start)
            })
            .ok_or(SaveError("Missing party chunk"))?;
        tag(b, first - 48, 12)?;
        let clock = b[quests.end..first]
            .windows(88)
            .position(|bytes| {
                bytes[..4] == 9u32.to_le_bytes()
                    && bytes[76..80] == 10u32.to_le_bytes()
                    && bytes[84..88] == 11u32.to_le_bytes()
            })
            .ok_or(SaveError("Missing game clock"))?
            + quests.end
            + 48;
        let gold = word(b, first - 44)? as i32;
        let size = word(b, first - 8)?;
        ensure!((1..=4).contains(&size), "Invalid party size");
        let selected = word(b, first - 4)?;
        let mut party = vec![];
        let mut cursor = first;
        for _ in 0..size {
            let (actor, end) = SavedActor::parse(b, cursor)?;
            party.push(actor);
            cursor = end;
        }
        let active = party
            .iter()
            .position(|p| p.guid == selected)
            .ok_or(SaveError("Unknown party leader"))?;
        Ok(Self {
            title,
            chronicle,
            locations,
            current,
            party,
            active,
            gold,
            travel,
            clock,
            quests: entries,
            main,
            quest_block: quests,
        })
    }
    pub fn elapsed_ms(&self) -> u32 {
        word(&self.main, self.clock).expect("validated NSG clock")
    }
    pub fn set_elapsed_ms(&mut self, ms: u32) {
        put(&mut self.main, self.clock, ms);
        put(
            &mut self.main,
            self.clock + 4,
            (ms as f32 / 1000.).to_bits(),
        );
    }
    pub fn main_bytes(&self) -> &[u8] {
        &self.main
    }
}
impl NsgFile {
    pub fn create(
        chronicle: &str,
        locations: &[Location],
        metafile: &str,
        player: &str,
    ) -> Result<Self> {
        let mut b = Travel::create(chronicle, locations, metafile)?;
        append(&mut b, &[4, 0, 7, 0, 8, 16]);
        append(&mut b, &[0; 112]);
        append(&mut b, &[9, 1]);
        append(&mut b, &[0; 17]);
        append(&mut b, &[10, 6, 11, 1, 14, 1, 15, 0, 17, 1, 12, 0]);
        append(&mut b, &[1; 9]);
        append(&mut b, &[5]);
        b.extend(actor_record(player, true));
        Self::parse(b)
    }

    pub fn next_id(&self) -> Result<u32> {
        Ok(word(&self.main, self.clock + 32)?
            .max(word(&self.main, self.clock + 40)?)
            .max(6))
    }

    pub fn reserve_ids(&mut self, next: u32) {
        put(&mut self.main, self.clock + 32, next);
        put(&mut self.main, self.clock + 40, next);
    }

    pub fn updated(&self, changes: CampaignUpdate) -> Result<Self> {
        ensure!(
            changes.current < self.locations.len()
                && changes.locations.len() == self.locations.len(),
            "Invalid campaign layout"
        );
        ensure!(
            changes.party.len() == self.party.len() && changes.active < self.party.len(),
            "Invalid party layout"
        );
        let mut b = self.main.clone();
        self.travel.update(&mut b, &changes)?;
        let first = self.party[0].start;
        put(&mut b, first - 44, changes.gold as u32);
        put(&mut b, first - 4, self.party[changes.active].guid);
        // Write variable length inventories back to front.
        for (record, change) in self.party.iter().zip(&changes.party).rev() {
            if let Some(actor) = change {
                record.write(&mut b, changes.current, actor)?;
            }
        }
        let quests = write_quests(
            self.main[self.quest_block.clone()].to_vec(),
            &changes.quests,
        )?;
        b.splice(self.quest_block.clone(), quests);
        Self::parse(b)
    }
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
        let bytes = actor_record("Christof", true);
        let (actor, end) = SavedActor::parse(&bytes, 0).unwrap();
        assert_eq!(end, bytes.len());
        assert_eq!(actor.unarmed.unwrap().template, "punch");
        assert!(SavedActor::parse(&bytes[..bytes.len() / 2], 0).is_err());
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
        let changes = CampaignUpdate {
            title: "Camp".into(),
            current: 1,
            gold: 15,
            active: 0,
            locations,
            party: vec![None],
            quests: vec![quest],
        };
        let updated = file.updated(changes).unwrap();
        let saved = parse_nsg(updated.main_bytes()).unwrap();
        assert_eq!(saved.elapsed_ms(), 2200);
        assert_eq!(saved.current, 1);
        assert_eq!(saved.locations[0].scene, "Night");
        assert_eq!(saved.locations[0].exits[0].flags, 0);
        assert_eq!(saved.locations[0].exits[0].entrance, 3);
        assert_eq!(saved.quests[0].items[0].cur_step, 2);
        assert_eq!(saved.gold, 15);
        assert_eq!(saved.title, "Camp");
        assert_eq!(file.locations[0].scene, "Day");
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
            println!(
                "SP{i} {} {:?} {} items",
                save.locations[save.current].name,
                save.party[save.active].position,
                save.party[0].items.len()
            );
            assert_eq!(save.main_bytes(), b);
            assert!(NsgFile::parse(b[..b.len() - 1].to_vec()).is_err());
            count += 1;
        }
        assert!(count > 0);
    }
}
