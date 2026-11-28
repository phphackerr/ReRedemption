//! Text as the game stores it.

/// Decodes game text one byte per character (byte `b` becomes `U+00bb`).
///
/// The game's text files and fixed-size name fields use whatever single-byte code page the
/// installed language was built with (for example Windows-1251 for Russian), and its bitmap
/// fonts index glyphs by that byte. Keeping each byte as the character with the same code lets
/// the text reach those fonts unchanged, whatever the language; ASCII keys and markup are
/// unaffected.
pub fn decode_game_text(bytes: &[u8]) -> String {
    bytes.iter().map(|&byte| char::from(byte)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_byte_maps_to_the_character_with_the_same_code() {
        let bytes = [b'K', 0xCA, 0xF0, 0x80, 0xFF, b'\n'];
        let text = decode_game_text(&bytes);
        let codes = text.chars().map(u32::from).collect::<Vec<_>>();
        assert_eq!(codes, vec![0x4B, 0xCA, 0xF0, 0x80, 0xFF, 0x0A]);
    }
}
