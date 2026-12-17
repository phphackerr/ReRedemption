use crate::*;
use std::{collections::VecDeque, sync::mpsc::TryRecvError, time::Duration};

#[derive(Default)]
pub(crate) struct VideoPlayer {
    current: Option<Playback>,
    pending: VecDeque<String>,
    disabled: bool,
    filter: re_render::VideoFilter,
    after: AfterVideo,
}

#[derive(Default, Debug, PartialEq, Eq)]
enum AfterVideo {
    #[default]
    Resume,
    Trailer,
    Menu,
    NewGame,
}

struct Playback {
    movie: re_video::Movie,
    filter: re_render::VideoFilter,
    audio: Option<rodio::Player>,
    texture: Option<re_render::VideoTexture>,
    next: Instant,
    skip: bool,
}

impl Playback {
    fn advance(&mut self, renderer: &re_render::SurfaceRenderer) -> anyhow::Result<bool> {
        if self.skip {
            return Ok(false);
        }
        let output = [
            renderer.config().width.max(1),
            renderer.config().height.max(1),
        ];
        self.movie.set_output_size(output);
        let now = Instant::now();
        while self.next <= now {
            let frame = match self.movie.try_frame() {
                Ok(result) => result?,
                Err(TryRecvError::Disconnected) => return Ok(false),
                Err(TryRecvError::Empty) => break,
            };
            let video = frame.video;
            let re_video::BikPixels::Rgba(pixels) = video.pixels else {
                anyhow::bail!("expected RGBA")
            };
            if self
                .texture
                .as_ref()
                .is_none_or(|t| t.source_size() != [video.width, video.height])
            {
                let first = self.texture.is_none();
                self.texture = Some(re_render::VideoTexture::with_filter(
                    renderer.device(),
                    renderer.surface_format(),
                    video.width,
                    video.height,
                    self.filter,
                    output,
                ));
                if first {
                    self.next = Instant::now();
                }
            }
            self.texture
                .as_ref()
                .unwrap()
                .upload(renderer.queue(), &pixels);
            if let Some(player) = &self.audio {
                for chunk in frame.audio {
                    let samples: Vec<f32> = chunk
                        .samples
                        .into_iter()
                        .map(|s| s as f32 / 32768.)
                        .collect();
                    player.append(rodio::buffer::SamplesBuffer::new(
                        u16::from(chunk.channels).try_into()?,
                        chunk.sample_rate.try_into()?,
                        samples,
                    ));
                }
            }
            self.next += self.movie.duration_per_frame;
        }
        Ok(true)
    }
}

impl VideoPlayer {
    pub(crate) fn new(disabled: bool, filter: re_render::VideoFilter) -> Self {
        Self {
            disabled,
            filter,
            ..Self::default()
        }
    }

    // Only play the intro after opening the logo successfully.
    fn begin_startup(&mut self) {
        self.after = AfterVideo::Menu;
        if !self.disabled {
            self.after = AfterVideo::Trailer;
            self.pending.push_back("logo.bik".into());
        }
    }

    fn finished(&mut self) {
        if self.after == AfterVideo::Trailer {
            self.pending.push_back("trailer.bik".into());
            self.after = AfterVideo::Menu;
        }
    }

    pub(super) fn active(&self) -> bool {
        self.current.is_some()
    }
    pub(super) fn wake_at(&self) -> Instant {
        let next = self.current.as_ref().unwrap().next;
        if next <= Instant::now() {
            Instant::now() + Duration::from_millis(3)
        } else {
            next
        }
    }
    pub(super) fn skip(&mut self) {
        if let Some(playback) = &mut self.current {
            playback.skip = true;
        }
    }
}

impl WindowShell {
    pub(super) fn draw_video(&mut self) {
        if let Some(renderer) = &mut self.renderer
            && let Some(texture) = self.video.current.as_mut().and_then(|p| p.texture.as_mut())
            && let Err(error) = renderer.render_video(texture)
        {
            eprintln!("Bink render failed: {error}");
            self.video.skip();
        }
    }

    pub(super) fn start_frontend_videos(&mut self) {
        self.video.begin_startup();
        self.poll_video();
    }

    pub(super) fn start_intro(&mut self) {
        self.video.after = AfterVideo::NewGame;
        if !self.video.disabled {
            self.video.pending.push_back("intro.bik".into());
        }
        self.poll_video();
    }

    pub(super) fn poll_video(&mut self) -> bool {
        if let Some(playback) = &mut self.video.current {
            if let Some(renderer) = &self.renderer {
                let previous = playback.next;
                match playback.advance(renderer) {
                    Ok(true) => {
                        if playback.next != previous
                            && let Some(window) = &self.window
                        {
                            window.request_redraw();
                        }
                        return true;
                    }
                    Ok(false) => {}
                    Err(error) => eprintln!("Bink playback failed: {error}"),
                }
            }
            self.video.current = None;
            self.video.finished();
            re_core::clock::tick(Instant::now());
            self.sync_game_pause();
            if let Some(window) = &self.window {
                window.request_redraw();
            }
        }
        if self.video.after == AfterVideo::Resume
            && let Some(runtime) = &mut self.script_runtime
        {
            for session in &mut runtime.sessions {
                let host = session.session.script_runtime.host_mut();
                for event in host.take_video_events() {
                    if !self.video.disabled
                        && let Some(name) = event.bink_name.and_then(|id| host.string_value(id))
                    {
                        self.video.pending.push_back(name.to_string());
                    }
                }
            }
        }
        while let Some(mut name) = self.video.pending.pop_front() {
            if !name.to_ascii_lowercase().ends_with(".bik") {
                name.push_str(".bik");
            }
            let result = self
                .provider
                .open(&name, re_assets::AssetClass::Video)
                .map_err(anyhow::Error::from)
                .and_then(|asset| {
                    let cpu_size = self
                        .surface_size()
                        .filter(|_| self.video.filter == re_render::VideoFilter::CpuLanczos)
                        .map(|(w, h)| [w.max(1), h.max(1)]);
                    re_video::Movie::open_with_cpu_size(name.clone(), asset.bytes, cpu_size)
                });
            match result {
                Ok(movie) => {
                    self.video.current = Some(Playback {
                        filter: self.video.filter,
                        movie,
                        audio: self.audio.as_ref().map(|a| a.video_player()),
                        texture: None,
                        next: Instant::now(),
                        skip: false,
                    });
                    if let Some(audio) = &mut self.audio {
                        audio.set_background_lowered(true);
                    }
                    re_core::clock::set_paused(true);
                    return true;
                }
                Err(error) => self
                    .console
                    .runtime
                    .print(format!("Cannot play {name}: {error}")),
            }
        }
        match std::mem::take(&mut self.video.after) {
            AfterVideo::Resume => {}
            AfterVideo::Menu | AfterVideo::Trailer => {
                if let Some(audio) = &mut self.audio {
                    audio.set_background_lowered(false);
                }
                self.play_menu_music(WindowFrontendMenu::Main);
            }
            AfterVideo::NewGame => {
                // Nothing of a game left for the menu goes into the new one.
                self.script_runtime = None;
                self.current_request = None;
                self.saves.loaded = None;
                self.saves.since = Some(re_core::clock::now());
                self.persistent_rpg_state = PersistentRpgState::default();
                self.sequence_exit_state = SequenceExitState::default();
                // A new game numbers its things from the first guid again.
                self.thing_guid_tables.clear();
                if let Some(runtime) = &self.codex_runtime_template {
                    runtime.host().thing_guids().set(1);
                }
                self.console_load_request(WindowLoadRequest::Chronicle {
                    chronicle: "prague.nsc".to_owned(),
                    location: None,
                    entrance: None,
                });
                if self.current_request.is_some() {
                    self.frontend_menu = None;
                }
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_plays_logo_then_trailer_then_menu() {
        let mut video = VideoPlayer::new(false, Default::default());
        video.begin_startup();
        assert_eq!(video.pending.pop_front().as_deref(), Some("logo.bik"));
        assert!(video.pending.is_empty());
        video.finished();
        assert_eq!(video.pending.pop_front().as_deref(), Some("trailer.bik"));
        video.finished();
        assert!(video.pending.is_empty());
        assert_eq!(video.after, AfterVideo::Menu);
    }

    #[test]
    fn disabled_startup_goes_to_menu() {
        let mut video = VideoPlayer::new(true, Default::default());
        video.begin_startup();
        assert!(video.pending.is_empty());
        assert_eq!(video.after, AfterVideo::Menu);
    }

    #[test]
    fn unavailable_logo_skips_trailer() {
        let mut shell = WindowShell::default();
        shell.start_frontend_videos();
        assert!(!shell.video.active());
        assert!(shell.video.pending.is_empty());
        assert_eq!(shell.video.after, AfterVideo::Resume);
    }
}
