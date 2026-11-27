//! Whole-install consistency check of the game data (the `--check-assets` smoke):
//! parses every format, resolves cross references and reports counts.

use super::*;

mod codex;
mod conversations;
mod formats;
mod particles;
mod render;
mod report;
mod scenes;

pub(crate) use codex::*;
pub(crate) use conversations::*;
pub(crate) use formats::*;
pub(crate) use particles::*;
pub(crate) use render::*;
pub use report::*;
pub(crate) use scenes::*;

impl ConversationPlaybackCommand {
    pub(crate) fn reached_timing(&self) -> Option<ConversationReachedTiming> {
        match self.kind {
            re_formats::ConversationCommandKind::Line => {
                Some(ConversationReachedTiming::VoiceOrText {
                    game_flags: self.game_flags,
                    tail_delay_ms: self.game_tail_delay_ms,
                })
            }
            re_formats::ConversationCommandKind::AnswerGoto
            | re_formats::ConversationCommandKind::AnswerReturn => {
                Some(ConversationReachedTiming::FixedMs(50))
            }
            re_formats::ConversationCommandKind::Delay => {
                Some(ConversationReachedTiming::FixedMs(self.delay_ms))
            }
            re_formats::ConversationCommandKind::Jump => None,
        }
    }
}
