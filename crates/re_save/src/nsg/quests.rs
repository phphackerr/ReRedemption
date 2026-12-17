use super::*;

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

pub(super) fn read_quests(b: &[u8], start: usize) -> Result<(usize, Vec<Quest>)> {
    tag(b, start, 4)?;
    let count = word(b, start + 4)?;
    ensure!(count <= 64, "Invalid quest count");
    let mut at = start + 8;
    let mut quests = Vec::new();
    for _ in 0..count {
        let slot = word(b, at)?;
        at += 4;
        tag(b, at, 5)?;
        let mut quest = Quest {
            slot: Some(slot),
            name: string(b, at + 4, 32)?,
            text_key: string(b, at + 36, 32)?,
            detail_key: string(b, at + 68, 32)?,
            flags: word(b, at + 104)? as i32,
            value: word(b, at + 108)?,
            icon_template: string(b, at + 112, 32)?,
            items: vec![],
        };
        let count = word(b, at + 144)?;
        ensure!(count <= 4096, "Invalid quest item count");
        at += 152;
        for _ in 0..count {
            tag(b, at, 6)?;
            quest.items.push(QuestItem {
                text_key: string(b, at + 4, 32)?,
                detail_key: string(b, at + 36, 32)?,
                flags: word(b, at + 68)? as i32,
                value: word(b, at + 72)?,
                icon_template: string(b, at + 76, 32)?,
                num_steps: word(b, at + 108)? as i32,
                cur_step: word(b, at + 112)? as i32,
            });
            at += 116;
        }
        quests.push(quest);
    }
    Ok((at, quests))
}

// Retain unrecognized fields for existing quests, including their slot order.
pub(super) fn write_quests(mut data: Vec<u8>, quests: &[Quest]) -> Result<Vec<u8>> {
    let mut taken = std::collections::BTreeSet::new();
    let mut cursor = 8;
    for quest in quests.iter().filter(|q| q.slot.is_some()) {
        taken.insert(word(&data, cursor)?);
        let start = cursor + 4;
        ensure!(
            word(&data, start + 144)? as usize == quest.items.len(),
            "Changed quest layout"
        );
        put(&mut data, start + 104, quest.flags as u32);
        for (i, item) in quest.items.iter().enumerate() {
            let at = start + 152 + i * 116;
            put(&mut data, at + 68, item.flags as u32);
            put(&mut data, at + 108, item.num_steps as u32);
            put(&mut data, at + 112, item.cur_step as u32);
        }
        cursor = start + 152 + quest.items.len() * 116;
    }
    ensure!(cursor == data.len(), "Missing quest record");
    for def in quests.iter().filter(|q| q.slot.is_none()) {
        let slot = (0..64)
            .find(|i| !taken.contains(i))
            .ok_or(SaveError("Quest slots full"))?;
        taken.insert(slot);
        append(&mut data, &[slot]);
        let at = data.len();
        data.resize(at + 152, 0);
        put(&mut data, at, 5);
        fixed(&mut data, at + 4, 32, &def.name);
        fixed(&mut data, at + 36, 32, &def.text_key);
        fixed(&mut data, at + 68, 32, &def.detail_key);
        put(&mut data, at + 100, slot);
        put(&mut data, at + 104, def.flags as u32);
        put(&mut data, at + 108, def.value);
        fixed(&mut data, at + 112, 32, &def.icon_template);
        put(&mut data, at + 144, def.items.len() as u32);
        for item in &def.items {
            let at = data.len();
            data.resize(at + 116, 0);
            put(&mut data, at, 6);
            fixed(&mut data, at + 4, 32, &item.text_key);
            fixed(&mut data, at + 36, 32, &item.detail_key);
            put(&mut data, at + 68, item.flags as u32);
            put(&mut data, at + 72, item.value);
            fixed(&mut data, at + 76, 32, &item.icon_template);
            put(&mut data, at + 108, item.num_steps as u32);
            put(&mut data, at + 112, item.cur_step as u32);
        }
    }
    put(&mut data, 4, quests.len() as u32);
    Ok(data)
}
