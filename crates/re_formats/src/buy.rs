#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuyCatalog {
    pub items: Vec<BuyCatalogItem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuyCatalogItem {
    pub source: BuyItemSource,
    /// Stock semantics: 0 in the file becomes -1 (infinite stock).
    pub stock: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BuyItemSource {
    Definition(String),
    Numeric(u32),
}

/// Line parser for .buy files.
///
/// Each non-comment line is lowercased and scanned as three tokens with
/// `%s %s %u`. A first token beginning with `d` resolves the second token
/// as an item-definition name; all other rows parse the second token as an
/// integer id and reject values above 0x100. Stock zero is stored as -1.
pub fn parse_buy(bytes: &[u8]) -> BuyCatalog {
    let source = re_core::decode_game_text(bytes);
    let items = source.lines().filter_map(parse_buy_line).collect();
    BuyCatalog { items }
}

fn parse_buy_line(raw_line: &str) -> Option<BuyCatalogItem> {
    let line = raw_line.trim();
    if line.is_empty() || line.starts_with(';') || line.starts_with('#') || line.starts_with("//") {
        return None;
    }

    // Lines are lowercased before scanning.
    let line = line.to_ascii_lowercase();
    let mut tokens = line.split_whitespace();
    let kind = tokens.next()?;
    let payload = tokens.next()?;
    let stock = parse_u32_plain(tokens.next()?)?;

    let source = if kind.as_bytes().first().copied() == Some(b'd') {
        BuyItemSource::Definition(payload.to_owned())
    } else {
        let value = parse_u32_plain(payload)?;
        (value < 0x101).then_some(BuyItemSource::Numeric(value))?
    };

    Some(BuyCatalogItem {
        source,
        stock: if stock == 0 { -1 } else { stock as i32 },
    })
}

fn parse_u32_plain(value: &str) -> Option<u32> {
    // The stock column is read as a plain unsigned integer.
    value.trim().parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_buy_rows_and_stock_sentinel() {
        let catalog = parse_buy(
            b"; heading\n\
              # hidden\n\
              // hidden too\n\
              d BloodPack 3\n\
              D InfiniteItem 0\n\
              p 255 2\n\
              x 256 1\n",
        );
        assert_eq!(
            catalog.items,
            vec![
                BuyCatalogItem {
                    source: BuyItemSource::Definition("bloodpack".to_owned()),
                    stock: 3,
                },
                BuyCatalogItem {
                    source: BuyItemSource::Definition("infiniteitem".to_owned()),
                    stock: -1,
                },
                BuyCatalogItem {
                    source: BuyItemSource::Numeric(255),
                    stock: 2,
                },
                BuyCatalogItem {
                    source: BuyItemSource::Numeric(256),
                    stock: 1,
                },
            ]
        );
    }

    #[test]
    fn rejects_malformed_and_out_of_range_numeric_rows() {
        let catalog = parse_buy(
            b"bad\n\
              p nope 1\n\
              p 257 1\n\
              p 1 nope\n\
              d valid 4 trailing tokens are ignored\n",
        );
        assert_eq!(
            catalog.items,
            vec![BuyCatalogItem {
                source: BuyItemSource::Definition("valid".to_owned()),
                stock: 4,
            }]
        );
    }
}
