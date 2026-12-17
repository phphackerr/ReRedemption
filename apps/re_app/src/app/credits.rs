//! Credits sequence and scrolling.
use crate::*;
use re_ui::MenuControl;

const LINE_MS: u64 = 1200;
const GAP_MS: u64 = 300;
const LIFETIME_MS: u64 = 20000 - LINE_MS;
const FADE_MS: f32 = 2000.0;

struct Line {
    start_ms: u64,
    title: bool,
    text: String,
}

#[derive(Default)]
pub(crate) struct CreditsRoll {
    start: Option<Instant>,
    lines: Vec<Line>,
    end_ms: u64,
}

impl CreditsRoll {
    pub(super) fn load(provider: &re_assets::AssetProvider) -> Self {
        match provider.open("credits.nls", re_assets::AssetClass::StringTable) {
            Ok(blob) => Self::parse(&blob.bytes),
            Err(error) => {
                eprintln!("Could not load credits.nls: {error}");
                Self::default()
            }
        }
    }

    fn parse(bytes: &[u8]) -> Self {
        // Unlike ordinary localized strings, duplicate labels are separate lines.
        let mut lines = Vec::new();
        let mut cursor = 0;
        for entry in re_formats::parse_nls("credits", bytes).entries {
            cursor += LINE_MS;
            if entry.text.trim() == "<>" {
                cursor += GAP_MS;
            } else {
                lines.push(Line {
                    start_ms: cursor,
                    title: entry.key.starts_with("credits_title_"),
                    text: entry.text,
                });
            }
        }
        Self {
            start: Some(Instant::now()),
            end_ms: if lines.is_empty() { 0 } else { cursor + 21000 },
            lines,
        }
    }

    fn elapsed_ms(&self) -> u64 {
        self.start
            .map_or(0, |start| start.elapsed().as_millis() as u64)
    }

    pub(super) fn finished(&self) -> bool {
        self.elapsed_ms() >= self.end_ms
    }

    pub(super) fn visible_lines(&self) -> Vec<MenuControl> {
        self.lines_at(self.elapsed_ms())
    }

    fn lines_at(&self, ms: u64) -> Vec<MenuControl> {
        let first = self
            .lines
            .partition_point(|line| line.start_ms + LIFETIME_MS <= ms);
        self.lines[first..]
            .iter()
            .take_while(|line| line.start_ms <= ms)
            .map(|line| {
                let age = ms - line.start_ms;
                MenuControl::Credit {
                    y: 40. + age as f32 * 0.02,
                    text: line.text.clone(),
                    title: line.title,
                    opacity: (age.min(LIFETIME_MS - age) as f32 / FADE_MS).min(1.),
                }
            })
            .collect()
    }
}

impl WindowShell {
    pub(super) fn play_menu_music(&mut self, page: WindowFrontendMenu) {
        if let Some(audio) = &mut self.audio
            && let Some(theme) = self
                .frontend_menu_skin
                .as_ref()
                .and_then(|skin| skin.pages.get(&page))
                .and_then(|layout| layout.music.as_deref())
            && let Err(error) = audio.start_music(&self.provider, theme, 1.0)
        {
            eprintln!("Menu music {theme} failed: {error:#}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credits_follow_file_order_and_fade() {
        let roll=CreditsRoll::parse(b"// header\nCREDITS_TITLE_0001 Title\nCREDITS_SUBTL_0002 <>\nCREDITS_SUBTL_0002 Name\n");
        assert!(roll.lines_at(1199).is_empty());
        assert!(matches!(
            &roll.lines_at(2200)[..],
            [MenuControl::Credit {
                title: true,
                y: 60.,
                opacity: 0.5,
                ..
            }]
        ));
        assert_eq!(roll.lines[1].start_ms, 3900);
        assert_eq!(roll.lines_at(4000).len(), 2);
        assert!(
            matches!(&roll.lines_at(20000)[..],[MenuControl::Credit{title:false,text,..}] if text=="Name")
        );
        assert!(roll.lines_at(23000).is_empty());
        assert_eq!(roll.end_ms, 24900);
        assert!(CreditsRoll::parse(b"").finished());
    }
}
