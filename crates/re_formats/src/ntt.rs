use std::collections::BTreeMap;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TreasureCatalog {
    pub categories: BTreeMap<String, Vec<String>>,
    pub amount_ranges: BTreeMap<String, (i32, i32)>,
    pub classes: BTreeMap<u8, Vec<TreasureClassItem>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TreasureClassItem {
    pub category: String,
    /// CITEM percentage normalized to 0..1.
    pub chance: f32,
    pub alterations: [String; 3],
}

/// Parses base item selection and the amount ranges used by treasure drops.
pub fn parse_ntt(bytes: &[u8]) -> TreasureCatalog {
    let source = re_core::decode_game_text(bytes);
    let mut catalog = TreasureCatalog::default();
    let mut current_class = None;

    for raw_line in source.lines() {
        let line = raw_line.trim();
        if line.is_empty()
            || line.starts_with(';')
            || line.starts_with('#')
            || line.starts_with("//")
        {
            continue;
        }
        let tokens = line
            .split_whitespace()
            .map(|token| token.trim().to_ascii_lowercase())
            .collect::<Vec<_>>();
        if tokens.is_empty() {
            continue;
        }
        let keyword = tokens[0].trim_end_matches(':');
        match keyword {
            "alter" if tokens.len() == 10 => {
                if let (Ok(min), Ok(max)) = (tokens[8].parse::<i32>(), tokens[9].parse::<i32>())
                    && min <= max
                {
                    catalog.amount_ranges.insert(tokens[1].clone(), (min, max));
                }
            }
            "categ" if tokens.len() > 2 => {
                let name = tokens[1].clone();
                let templates = tokens[2..].to_vec();
                if !name.is_empty() && !templates.is_empty() {
                    catalog.categories.insert(name, templates);
                }
            }
            "class" if tokens.len() == 2 => {
                current_class = tokens[1]
                    .parse::<u32>()
                    .ok()
                    .filter(|value| (1..0x100).contains(value))
                    .map(|value| value as u8);
                if let Some(class_id) = current_class {
                    catalog.classes.entry(class_id).or_default();
                }
            }
            // CITEM is accepted only while a CLASS is active and only for the exact
            // 9-token record: category, chance, then 3 ALTER pairs.
            "citem" if tokens.len() == 9 => {
                let Some(class_id) = current_class else {
                    continue;
                };
                let Some(chance_percent) = tokens[2].parse::<f32>().ok() else {
                    continue;
                };
                let category = tokens[1].clone();
                if !catalog.categories.contains_key(&category) {
                    continue;
                }
                catalog
                    .classes
                    .entry(class_id)
                    .or_default()
                    .push(TreasureClassItem {
                        category,
                        chance: chance_percent * 0.01,
                        alterations: std::array::from_fn(|i| tokens[3 + 2 * i].clone()),
                    });
            }
            _ => {}
        }
    }

    catalog
}

impl TreasureCatalog {
    /// Template-selection step of treasure generation.
    /// Returns the chosen base template and advances the shared treasure RNG.
    pub fn resolve_template(&self, class_id: u32, random_state: &mut u32) -> Option<&str> {
        self.select_item(class_id, random_state)
            .map(|(name, _)| name)
    }
    pub fn select_item(
        &self,
        class_id: u32,
        random_state: &mut u32,
    ) -> Option<(&str, &TreasureClassItem)> {
        let class_id = u8::try_from(class_id).ok()?;
        if class_id == 0 {
            return None;
        }
        let class_items = self.classes.get(&class_id)?;
        let selected = class_items.iter().find(|item| {
            let roll = treasure_random(random_state);
            roll <= item.chance
        })?;
        let templates = self.categories.get(&selected.category)?;
        if templates.is_empty() {
            return None;
        }
        let roll = treasure_random(random_state);
        let index = ((roll * templates.len() as f32).trunc() as usize).min(templates.len() - 1);
        Some((templates.get(index)?.as_str(), selected))
    }
    pub fn roll_amount(&self, row: &TreasureClassItem, state: &mut u32) -> Option<i32> {
        let mut amount = None;
        for key in &row.alterations {
            if let Some(&(min, max)) = self.amount_ranges.get(key) {
                let span = f64::from(max) - f64::from(min) + 1.;
                amount = Some(
                    (f64::from(min) + (span * f64::from(treasure_random(state))).floor()) as i32,
                );
            }
        }
        amount
    }
}

fn treasure_random(state: &mut u32) -> f32 {
    *state = state.wrapping_mul(0x0019_660d).wrapping_add(0x3c6e_f35f);
    f32::from_bits((*state & 0x007f_ffff) | 0x3f80_0000) - 1.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_category_class_and_citem_shape() {
        let catalog = parse_ntt(
            b"; comment\n\
              CATEG: swords shortSword longSword\n\
              CATEG: potions vitae healPotion\n\
              CLASS: 26\n\
              CITEM: swords 30 - 0 - 0 - 0\n\
              CITEM: potions 90 - 0 - 0 - 0\n",
        );
        assert_eq!(
            catalog.categories["swords"],
            vec!["shortsword".to_owned(), "longsword".to_owned()]
        );
        assert_eq!(catalog.classes[&26].len(), 2);
        assert_eq!(catalog.classes[&26][0].category, "swords");
        assert!((catalog.classes[&26][0].chance - 0.30).abs() < f32::EPSILON);
    }

    #[test]
    fn resolver_consumes_lcg_for_row_and_template_selection() {
        let catalog = parse_ntt(
            b"CATEG: first a b c\n\
              CATEG: second d e\n\
              CLASS: 7\n\
              CITEM: first 0 - 0 - 0 - 0\n\
              CITEM: second 100 - 0 - 0 - 0\n",
        );
        let mut state = 1u32;
        let resolved = catalog.resolve_template(7, &mut state);
        assert!(matches!(resolved, Some("d" | "e")));

        // Two CITEM rolls plus one category-index roll are consumed: the first
        // 0% row necessarily fails, the second 100% row necessarily succeeds.
        let mut expected = 1u32;
        for _ in 0..3 {
            expected = expected.wrapping_mul(0x0019_660d).wrapping_add(0x3c6e_f35f);
        }
        assert_eq!(state, expected);
    }
}

#[test]
fn amounts_include_both_endpoints_and_preserve_selection_order() {
    let catalog=parse_ntt(b"ALTER: PAY P - 0 0 0 0 11 50\nCATEG: coins bag\nCLASS: 1\nCITEM: coins 100 pay 0 - 0 - 0\n");
    let mut state = 1;
    let (name, row) = catalog.select_item(1, &mut state).unwrap();
    assert_eq!(name, "bag");
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..1000 {
        seen.insert(catalog.roll_amount(row, &mut state).unwrap());
    }
    assert_eq!(seen, (11..=50).collect());
}
