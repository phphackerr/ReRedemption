#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct QuestDefinition {
    pub item_count: u32,
    pub flags: u32,
    pub text_key: String,
    pub detail_key: String,
    pub icon_template: String,
    pub value: u32,
    pub items: Vec<QuestItemDefinition>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct QuestItemDefinition {
    pub num_steps: u32,
    pub flags: u32,
    pub text_key: String,
    pub detail_key: String,
    pub icon_template: String,
    pub value: u32,
}

pub fn parse_nqd(bytes: &[u8]) -> Option<QuestDefinition> {
    // The game reads these files without regard to case.
    let source = re_core::decode_game_text(bytes).to_ascii_lowercase();
    let mut quest = None;
    let mut items = Vec::new();

    for raw_line in source.lines() {
        let tokens = strip_comment(raw_line)
            .split_whitespace()
            .collect::<Vec<_>>();
        if tokens.len() < 7 {
            continue;
        }
        match tokens[0] {
            "quest" if quest.is_none() => {
                quest = Some(QuestDefinition {
                    item_count: parse_u32_base0(tokens[1])?,
                    flags: parse_u32_base0(tokens[2])?,
                    text_key: tokens[3].to_owned(),
                    detail_key: tokens[4].to_owned(),
                    icon_template: tokens[5].to_owned(),
                    value: parse_u32_base0(tokens[6])?,
                    items: Vec::new(),
                });
            }
            "qitem" if quest.is_some() => {
                items.push(QuestItemDefinition {
                    num_steps: parse_u32_base0(tokens[1])?.max(1),
                    flags: parse_u32_base0(tokens[2])?,
                    text_key: tokens[3].to_owned(),
                    detail_key: tokens[4].to_owned(),
                    icon_template: tokens[5].to_owned(),
                    value: parse_u32_base0(tokens[6])?,
                });
            }
            _ => {}
        }
    }

    let mut quest = quest?;
    items.truncate(quest.item_count as usize);
    quest.items = items;
    Some(quest)
}

fn strip_comment(line: &str) -> &str {
    let semicolon = line.find(';');
    let hash = line.find('#');
    let slash = line.find("//");
    let cut = [semicolon, hash, slash]
        .into_iter()
        .flatten()
        .min()
        .unwrap_or(line.len());
    &line[..cut]
}

fn parse_u32_base0(value: &str) -> Option<u32> {
    if let Some(hex) = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
    {
        u32::from_str_radix(hex, 16).ok()
    } else {
        value.parse().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quest_may_be_written_in_capitals() {
        let quest = parse_nqd(b"# A quest\r\n\r\nQUEST 0 0 Q_MINES_S Q_MINES_L Check.tga 1200\r\n")
            .expect("quest");
        assert_eq!(quest.text_key, "q_mines_s");
        assert_eq!(quest.detail_key, "q_mines_l");
        assert_eq!(quest.icon_template, "check.tga");
        assert_eq!(quest.value, 1200);
    }

    #[test]
    fn parses_quest_and_item_rows() {
        let quest = parse_nqd(
            b"; comment\nquest 2 0x4 QUEST_TITLE QUEST_DETAIL questIcon 100\nqitem 3 0x0 ITEM_ONE ITEM_ONE_L itemIcon 25\nqitem 0 0x2 ITEM_TWO ITEM_TWO_L - 0\n",
        )
        .expect("quest");

        assert_eq!(quest.item_count, 2);
        assert_eq!(quest.flags, 0x4);
        assert_eq!(quest.text_key, "quest_title");
        assert_eq!(quest.icon_template, "questicon");
        assert_eq!(quest.items.len(), 2);
        assert_eq!(quest.items[0].num_steps, 3);
        assert_eq!(quest.items[1].num_steps, 1);
        assert_eq!(quest.items[1].flags, 0x2);
    }

    #[test]
    fn ignores_items_beyond_authored_count() {
        let quest = parse_nqd(
            b"quest 1 0 TITLE DETAIL icon 0\nqitem 1 0 FIRST FIRST_L icon 0\nqitem 1 0 EXTRA EXTRA_L icon 0\n",
        )
        .expect("quest");

        assert_eq!(quest.items.len(), 1);
        assert_eq!(quest.items[0].text_key, "first");
    }
}
