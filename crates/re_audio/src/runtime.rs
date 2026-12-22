use std::collections::BTreeMap;
use std::time::Duration;

use anyhow::{Context, Result, bail};

use crate::spatial::{spatial_audio_geometry, stereo_pan_gains};

pub struct AudioRuntime {
    sound_cache: std::cell::RefCell<crate::cache::SoundCache>,
    room: crate::room::SpatialBus,
    effects_gain: f32,
    device_sink: rodio::stream::MixerDeviceSink,
    sounds: BTreeMap<i32, ManagedAudio>,
    music: StreamedLoop,
    ambient: StreamedLoop,
    /// Whether music and ambience stay back behind someone speaking.
    background_lowered: bool,
    read_text: Option<rodio::Player>,
    conversation_voice: Option<rodio::Player>,
    /// A line someone speaks outside a conversation.
    spoken_voice: Option<rodio::Player>,
}

/// Music or ambience: the player it loops in, and how loud it was asked to be.
#[derive(Default)]
struct StreamedLoop {
    gain: f32,
    player: Option<rodio::Player>,
    volume: f32,
}

impl StreamedLoop {
    fn stop(&mut self) {
        if let Some(player) = self.player.take() {
            player.stop();
        }
    }

    fn set_volume(&mut self, volume: f32, lowered: bool) {
        self.volume = volume;
        if let Some(player) = &self.player {
            player.set_volume(self.gain * background_volume(volume, lowered));
        }
    }
}

/// How loud music or ambience asked to play at `volume` is: half of it while it is lowered.
fn background_volume(volume: f32, lowered: bool) -> f32 {
    volume.clamp(0.0, 1.0) * if lowered { 0.5 } else { 1.0 }
}

pub enum ManagedAudio {
    Plain(rodio::Player),
    Spatial {
        player: rodio::SpatialPlayer,
        source: SpatialAudioSource,
        min_distance: f32,
        max_distance: f32,
        base_volume: f32,
    },
}

#[derive(Clone, Copy)]
pub enum SpatialAudioSource {
    Thing(i32),
    Position([f32; 3]),
}

impl ManagedAudio {
    pub fn stop(self) {
        match self {
            Self::Plain(player) => player.stop(),
            Self::Spatial { player, .. } => player.stop(),
        }
    }

    pub fn empty(&self) -> bool {
        match self {
            Self::Plain(player) => player.empty(),
            Self::Spatial { player, .. } => player.empty(),
        }
    }
}

impl AudioRuntime {
    pub fn sound_count(&self) -> usize {
        self.sounds.len()
    }
    pub fn set_room_type(&mut self, room: u8) {
        self.room.set(room);
    }
    pub fn room_type(&self) -> u8 {
        self.room.current()
    }
    pub fn set_output_levels(&mut self, music: f32, effects: f32) {
        self.effects_gain = effects.clamp(0., 1.);
        self.music.gain = music.clamp(0., 1.);
        self.ambient.gain = self.effects_gain;
        for stream in [&mut self.music, &mut self.ambient] {
            stream.set_volume(stream.volume, self.background_lowered);
        }
    }

    pub fn video_player(&self) -> rodio::Player {
        rodio::Player::connect_new(self.device_sink.mixer())
    }

    /// Whether a managed sound with this guid is currently tracked.
    pub fn has_sound(&self, sound_guid: i32) -> bool {
        self.sounds.contains_key(&sound_guid)
    }

    pub const SOUND_FLAG_LOOP: i32 = 0x00008;
    pub const SOUND_FLAG_STREAM: i32 = 0x00400;
    pub const SCENE_SECTOR_SOUND_GUID_BASE: i32 = -1_000_000;
    pub const SCENE_POINT_SOUND_GUID_BASE: i32 = -2_000_000;

    pub fn sound_cache_limit(&self) -> usize {
        self.sound_cache.borrow().limit
    }
    pub fn set_sound_cache_limit(&mut self, bytes: usize) {
        self.sound_cache.get_mut().resize(bytes);
    }
    fn cached_sound(
        &self,
        provider: &re_assets::AssetProvider,
        path: &str,
        flags: i32,
    ) -> Result<crate::cache::Sound> {
        if codex_sound_prefers_streamed_audio(path, flags) {
            return Self::open_codex_sound_asset(provider, path, flags).map(Into::into);
        }
        if let Some(hit) = self.sound_cache.borrow_mut().get(path) {
            return Ok(hit);
        }
        let data = crate::cache::Sound::from(Self::open_codex_sound_asset(provider, path, flags)?);
        self.sound_cache
            .borrow_mut()
            .insert(path.to_owned(), data.clone());
        Ok(data)
    }
    pub fn open_codex_sound_asset(
        provider: &re_assets::AssetProvider,
        path: &str,
        flags: i32,
    ) -> Result<re_assets::AssetBlob> {
        let prefer_streamed = codex_sound_prefers_streamed_audio(path, flags);
        let (first, second) = if prefer_streamed {
            (
                re_assets::AssetClass::StreamedAudio,
                re_assets::AssetClass::Sound,
            )
        } else {
            (
                re_assets::AssetClass::Sound,
                re_assets::AssetClass::StreamedAudio,
            )
        };
        let direct = provider
            .open(path, first)
            .or_else(|_| provider.open(path, second));
        if direct.is_ok()
            || path
                .rsplit(['\\', '/'])
                .next()
                .is_some_and(|name| name.contains('.'))
        {
            return direct.with_context(|| format!("opening Codex audio asset {path}"));
        }
        let extensions = if prefer_streamed {
            [".mp3", ".wav"]
        } else {
            [".wav", ".mp3"]
        };
        for extension in extensions {
            let with_extension = format!("{path}{extension}");
            if let Ok(blob) = provider
                .open(&with_extension, first)
                .or_else(|_| provider.open(&with_extension, second))
            {
                return Ok(blob);
            }
        }
        direct.with_context(|| format!("opening Codex audio asset {path}"))
    }

    pub fn open_streamed_audio_asset(
        provider: &re_assets::AssetProvider,
        path: &str,
    ) -> Result<re_assets::AssetBlob> {
        let direct = provider.open(path, re_assets::AssetClass::StreamedAudio);
        if direct.is_ok() {
            return direct.with_context(|| format!("opening streamed audio asset {path}"));
        }
        let file_name = path.rsplit(['\\', '/']).next().unwrap_or(path);
        if file_name.contains('.') {
            return direct.with_context(|| format!("opening streamed audio asset {path}"));
        }
        let with_mp3 = format!("{path}.mp3");
        provider
            .open(&with_mp3, re_assets::AssetClass::StreamedAudio)
            .with_context(|| format!("opening streamed audio asset {path}"))
    }

    pub fn open() -> Result<Self> {
        let mut device_sink = rodio::DeviceSinkBuilder::open_default_sink()
            .context("opening default audio output")?;
        device_sink.log_on_drop(false);
        let (room, output) = crate::room::SpatialBus::new(device_sink.config().sample_rate());
        device_sink.mixer().add(output);
        Ok(Self {
            effects_gain: 1.0,
            device_sink,
            sound_cache: std::cell::RefCell::new(crate::cache::SoundCache::new(8_000_000)),
            room,
            sounds: BTreeMap::new(),
            music: StreamedLoop {
                gain: 1.,
                ..Default::default()
            },
            ambient: StreamedLoop {
                gain: 1.,
                ..Default::default()
            },
            background_lowered: false,
            read_text: None,
            conversation_voice: None,
            spoken_voice: None,
        })
    }

    pub fn play_conversation_voice(
        &mut self,
        provider: &re_assets::AssetProvider,
        path: &str,
        volume: f32,
    ) -> Result<()> {
        let player = self.voice_player(provider, path, volume)?;
        if let Some(old) = self.conversation_voice.replace(player) {
            old.stop();
        }
        Ok(())
    }

    /// Speaks a line outside a conversation; one still being spoken goes on beside it.
    pub fn play_spoken_voice(
        &mut self,
        provider: &re_assets::AssetProvider,
        path: &str,
        volume: f32,
    ) -> Result<()> {
        let player = self.voice_player(provider, path, volume)?;
        if let Some(old) = self.spoken_voice.replace(player) {
            old.detach();
        }
        Ok(())
    }

    pub fn spoken_voice_position(&self) -> Option<Duration> {
        self.spoken_voice
            .as_ref()
            .filter(|player| !player.empty())
            .map(rodio::Player::get_pos)
    }

    pub fn stop_spoken_voice(&mut self) {
        if let Some(player) = self.spoken_voice.take() {
            player.stop();
        }
    }

    fn voice_player(
        &self,
        provider: &re_assets::AssetProvider,
        path: &str,
        volume: f32,
    ) -> Result<rodio::Player> {
        let blob = Self::open_streamed_audio_asset(provider, path)?;
        if blob.bytes.is_empty() {
            bail!("audio asset is empty: {}", blob.resolved_path);
        }
        let hint = blob
            .resolved_path
            .rsplit_once('.')
            .map(|(_, extension)| extension)
            .unwrap_or("");
        let decoder = rodio::decoder::DecoderBuilder::new()
            .with_data(std::io::Cursor::new(blob.bytes))
            .with_hint(hint)
            .build()
            .with_context(|| format!("decoding voice asset {}", blob.resolved_path))?;
        let player = rodio::Player::connect_new(self.device_sink.mixer());
        player.set_volume(self.effects_gain * volume.clamp(0.0, 1.0));
        player.append(decoder);
        Ok(player)
    }

    pub fn conversation_voice_position(&self) -> Option<Duration> {
        self.conversation_voice
            .as_ref()
            .filter(|player| !player.empty())
            .map(rodio::Player::get_pos)
    }

    pub fn stop_conversation_voice(&mut self) {
        if let Some(player) = self.conversation_voice.take() {
            player.stop();
        }
    }

    pub fn play_asset(
        &self,
        provider: &re_assets::AssetProvider,
        path: &str,
        class: re_assets::AssetClass,
        volume: f32,
    ) -> Result<()> {
        use rodio::Source as _;

        let blob = if class == re_assets::AssetClass::Sound {
            self.cached_sound(provider, path, 0)?
        } else {
            provider
                .open(path, class)
                .with_context(|| format!("opening audio asset {path}"))?
                .into()
        };
        if blob.bytes.is_empty() {
            bail!("audio asset is empty: {}", blob.resolved_path);
        }
        let hint = blob
            .resolved_path
            .rsplit_once('.')
            .map(|(_, extension)| extension)
            .unwrap_or("");
        let decoder = rodio::decoder::DecoderBuilder::new()
            .with_data(std::io::Cursor::new(blob.bytes))
            .with_hint(hint)
            .build()
            .with_context(|| format!("decoding audio asset {}", blob.resolved_path))?;
        self.device_sink
            .mixer()
            .add(decoder.amplify(self.effects_gain * volume.clamp(0.0, 1.0)));
        Ok(())
    }

    pub fn play_asset_with_speed(
        &self,
        provider: &re_assets::AssetProvider,
        path: &str,
        class: re_assets::AssetClass,
        volume: f32,
        speed: f32,
    ) -> Result<()> {
        let blob = if class == re_assets::AssetClass::Sound {
            self.cached_sound(provider, path, 0)?
        } else {
            provider
                .open(path, class)
                .with_context(|| format!("opening audio asset {path}"))?
                .into()
        };
        let hint = blob
            .resolved_path
            .rsplit_once('.')
            .map(|(_, extension)| extension)
            .unwrap_or("");
        let decoder = rodio::decoder::DecoderBuilder::new()
            .with_data(std::io::Cursor::new(blob.bytes))
            .with_hint(hint)
            .build()
            .with_context(|| format!("decoding audio asset {}", blob.resolved_path))?;
        let player = rodio::Player::connect_new(self.device_sink.mixer());
        player.set_volume(self.effects_gain * volume.clamp(0.0, 1.0));
        player.set_speed(speed.max(0.01));
        player.append(decoder);
        player.detach();
        Ok(())
    }

    pub fn play_spatial_asset(
        &self,
        provider: &re_assets::AssetProvider,
        path: &str,
        emitter_position: [f32; 3],
        listener_position: [f32; 3],
        listener_forward: [f32; 3],
        min_distance: f32,
        max_distance: f32,
        volume: f32,
        speed: f32,
    ) -> Result<()> {
        let distance = glam::Vec3::from_array(emitter_position)
            .distance(glam::Vec3::from_array(listener_position));
        if distance > max_distance.max(min_distance) {
            return Ok(());
        }
        let blob = self.cached_sound(provider, path, 0)?;
        let hint = blob
            .resolved_path
            .rsplit_once('.')
            .map(|(_, extension)| extension)
            .unwrap_or("");
        let decoder = rodio::decoder::DecoderBuilder::new()
            .with_data(std::io::Cursor::new(blob.bytes))
            .with_hint(hint)
            .build()
            .with_context(|| format!("decoding audio asset {}", blob.resolved_path))?;
        let (emitter, left_ear, right_ear, gain) = spatial_audio_geometry(
            emitter_position,
            listener_position,
            listener_forward,
            min_distance,
            max_distance,
        );
        let player =
            rodio::SpatialPlayer::connect_new(&self.room.mixer, emitter, left_ear, right_ear);
        player.set_volume(self.effects_gain * (volume * gain).clamp(0.0, 1.0));
        player.set_speed(speed.max(0.01));
        player.append(decoder);
        player.detach();
        Ok(())
    }

    pub fn play_managed_asset(
        &mut self,
        provider: &re_assets::AssetProvider,
        sound_guid: i32,
        path: &str,
        class: re_assets::AssetClass,
        volume: f32,
        flags: i32,
        pan: Option<i32>,
    ) -> Result<()> {
        let blob = if class == re_assets::AssetClass::Sound {
            self.cached_sound(provider, path, flags)?
        } else {
            provider
                .open(path, class)
                .with_context(|| format!("opening audio asset {path}"))?
                .into()
        };
        if blob.bytes.is_empty() {
            bail!("audio asset is empty: {}", blob.resolved_path);
        }
        let hint = blob
            .resolved_path
            .rsplit_once('.')
            .map(|(_, extension)| extension)
            .unwrap_or("");
        let decoder = rodio::decoder::DecoderBuilder::new()
            .with_data(std::io::Cursor::new(blob.bytes))
            .with_hint(hint)
            .build()
            .with_context(|| format!("decoding audio asset {}", blob.resolved_path))?;
        if let Some(old) = self.sounds.remove(&sound_guid) {
            old.stop();
        }
        let player = rodio::Player::connect_new(self.device_sink.mixer());
        player.set_volume(self.effects_gain * volume.clamp(0.0, 1.0));
        if let Some(pan) = pan {
            let gains = stereo_pan_gains(pan);
            let panned = rodio::source::ChannelVolume::new(decoder, gains.to_vec());
            if flags & Self::SOUND_FLAG_LOOP != 0 {
                use rodio::Source as _;
                player.append(panned.repeat_infinite());
            } else {
                player.append(panned);
            }
        } else if flags & Self::SOUND_FLAG_LOOP != 0 {
            use rodio::Source as _;
            player.append(decoder.repeat_infinite());
        } else {
            player.append(decoder);
        }
        self.sounds.insert(sound_guid, ManagedAudio::Plain(player));
        self.prune_finished();
        Ok(())
    }

    pub fn play_managed_spatial_asset(
        &mut self,
        provider: &re_assets::AssetProvider,
        sound_guid: i32,
        path: &str,
        source: SpatialAudioSource,
        emitter_position: [f32; 3],
        listener_position: [f32; 3],
        listener_forward: [f32; 3],
        min_distance: f32,
        max_distance: f32,
        volume: f32,
        flags: i32,
    ) -> Result<()> {
        let min_distance = min_distance.max(1.0);
        let max_distance = max_distance.max(min_distance);
        let distance = glam::Vec3::from_array(emitter_position)
            .distance(glam::Vec3::from_array(listener_position));
        // A voice is rejected before creation when the initial source/listener
        // distance exceeds maxDist.
        if distance > max_distance {
            self.stop_sound(sound_guid);
            return Ok(());
        }

        let blob = self.cached_sound(provider, path, flags)?;
        if blob.bytes.is_empty() {
            bail!("audio asset is empty: {}", blob.resolved_path);
        }
        let hint = blob
            .resolved_path
            .rsplit_once('.')
            .map(|(_, extension)| extension)
            .unwrap_or("");
        let decoder = rodio::decoder::DecoderBuilder::new()
            .with_data(std::io::Cursor::new(blob.bytes))
            .with_hint(hint)
            .build()
            .with_context(|| format!("decoding audio asset {}", blob.resolved_path))?;

        if let Some(old) = self.sounds.remove(&sound_guid) {
            old.stop();
        }
        let (emitter, left_ear, right_ear, gain) = spatial_audio_geometry(
            emitter_position,
            listener_position,
            listener_forward,
            min_distance,
            max_distance,
        );
        let player =
            rodio::SpatialPlayer::connect_new(&self.room.mixer, emitter, left_ear, right_ear);
        player.set_volume(self.effects_gain * (volume * gain).clamp(0.0, 1.0));
        if flags & Self::SOUND_FLAG_LOOP != 0 {
            use rodio::Source as _;
            player.append(decoder.repeat_infinite());
        } else {
            player.append(decoder);
        }
        self.sounds.insert(
            sound_guid,
            ManagedAudio::Spatial {
                player,
                source,
                min_distance,
                max_distance,
                base_volume: volume.clamp(0.0, 1.0),
            },
        );
        self.prune_finished();
        Ok(())
    }

    pub fn stop_sound(&mut self, sound_guid: i32) {
        if let Some(player) = self.sounds.remove(&sound_guid) {
            player.stop();
        }
    }

    pub fn set_sound_speed(&self, sound_guid: i32, speed: f32) {
        let speed = speed.max(0.01);
        match self.sounds.get(&sound_guid) {
            Some(ManagedAudio::Plain(player)) => player.set_speed(speed),
            Some(ManagedAudio::Spatial { player, .. }) => player.set_speed(speed),
            None => {}
        }
    }

    pub fn stop_scene_environment_sounds(&mut self) {
        let guids = self
            .sounds
            .keys()
            .copied()
            .filter(|guid| {
                *guid <= Self::SCENE_SECTOR_SOUND_GUID_BASE
                    && *guid > Self::SCENE_POINT_SOUND_GUID_BASE - 100_000
            })
            .collect::<Vec<_>>();
        for guid in guids {
            self.stop_sound(guid);
        }
    }

    pub fn prune_finished(&mut self) {
        self.sounds.retain(|_, player| !player.empty());
    }

    /// Spatial sounds currently playing, with the source each one follows.
    pub fn spatial_sources(&self) -> Vec<(i32, SpatialAudioSource)> {
        self.sounds
            .iter()
            .filter_map(|(&sound_guid, sound)| match sound {
                ManagedAudio::Spatial { source, .. } => Some((sound_guid, *source)),
                ManagedAudio::Plain(_) => None,
            })
            .collect()
    }

    pub fn sync_spatial_sound(
        &mut self,
        sound_guid: i32,
        emitter_position: [f32; 3],
        listener_position: [f32; 3],
        listener_forward: [f32; 3],
    ) {
        let Some(ManagedAudio::Spatial {
            player,
            source: _,
            min_distance,
            max_distance,
            base_volume,
        }) = self.sounds.get(&sound_guid)
        else {
            return;
        };
        let (emitter, left_ear, right_ear, gain) = spatial_audio_geometry(
            emitter_position,
            listener_position,
            listener_forward,
            *min_distance,
            *max_distance,
        );
        player.set_emitter_position(emitter);
        player.set_left_ear_position(left_ear);
        player.set_right_ear_position(right_ear);
        player.set_volume(self.effects_gain * (*base_volume * gain).clamp(0.0, 1.0));
    }

    pub fn start_music(
        &mut self,
        provider: &re_assets::AssetProvider,
        path: &str,
        volume: f32,
    ) -> Result<()> {
        let player = Self::start_streamed_loop(&self.device_sink, provider, path)?;
        self.music.stop();
        self.music.player = Some(player);
        self.music.set_volume(volume, self.background_lowered);
        Ok(())
    }

    pub fn stop_music(&mut self) {
        self.music.stop();
    }

    pub fn set_music_volume(&mut self, volume: f32) {
        self.music.set_volume(volume, self.background_lowered);
    }

    pub fn start_ambient(
        &mut self,
        provider: &re_assets::AssetProvider,
        path: &str,
        volume: f32,
    ) -> Result<()> {
        let player = Self::start_streamed_loop(&self.device_sink, provider, path)?;
        self.ambient.stop();
        self.ambient.player = Some(player);
        self.ambient.set_volume(volume, self.background_lowered);
        Ok(())
    }

    pub fn stop_ambient(&mut self) {
        self.ambient.stop();
    }

    pub fn set_ambient_volume(&mut self, volume: f32) {
        self.ambient.set_volume(volume, self.background_lowered);
    }

    /// Plays music and ambience at half their volume while `lowered`, so that a conversation or a
    /// letter being read aloud is heard over them.
    pub fn set_background_lowered(&mut self, lowered: bool) {
        if self.background_lowered == lowered {
            return;
        }
        self.background_lowered = lowered;
        for streamed in [&mut self.music, &mut self.ambient] {
            streamed.set_volume(streamed.volume, lowered);
        }
    }

    pub fn start_read_text(
        &mut self,
        provider: &re_assets::AssetProvider,
        path: &str,
    ) -> Result<()> {
        let blob = Self::open_streamed_audio_asset(provider, path)
            .or_else(|_| provider.open(path, re_assets::AssetClass::Sound))
            .with_context(|| format!("opening read-text audio asset {path}"))?;
        if blob.bytes.is_empty() {
            bail!("read-text audio asset is empty: {}", blob.resolved_path);
        }
        let hint = blob
            .resolved_path
            .rsplit_once('.')
            .map(|(_, extension)| extension)
            .unwrap_or("");
        let decoder = rodio::decoder::DecoderBuilder::new()
            .with_data(std::io::Cursor::new(blob.bytes))
            .with_hint(hint)
            .build()
            .with_context(|| format!("decoding read-text audio asset {}", blob.resolved_path))?;
        if let Some(old) = self.read_text.take() {
            old.stop();
        }
        let player = rodio::Player::connect_new(self.device_sink.mixer());
        player.set_volume(self.effects_gain * 0.8);
        player.append(decoder);
        self.read_text = Some(player);
        Ok(())
    }

    pub fn stop_read_text(&mut self) {
        if let Some(player) = self.read_text.take() {
            player.stop();
        }
    }

    fn start_streamed_loop(
        device_sink: &rodio::stream::MixerDeviceSink,
        provider: &re_assets::AssetProvider,
        path: &str,
    ) -> Result<rodio::Player> {
        use rodio::Source as _;

        let blob = Self::open_streamed_audio_asset(provider, path)?;
        let hint = blob
            .resolved_path
            .rsplit_once('.')
            .map(|(_, extension)| extension)
            .unwrap_or("");
        let decoder = rodio::decoder::DecoderBuilder::new()
            .with_data(std::io::Cursor::new(blob.bytes))
            .with_hint(hint)
            .build()
            .with_context(|| format!("decoding streamed audio asset {}", blob.resolved_path))?;
        let player = rodio::Player::connect_new(device_sink.mixer());
        player.append(decoder.repeat_infinite());
        Ok(player)
    }
}

pub fn codex_sound_prefers_streamed_audio(path: &str, flags: i32) -> bool {
    flags & AudioRuntime::SOUND_FLAG_STREAM != 0 || path.to_ascii_lowercase().ends_with(".mp3")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn music_is_half_as_loud_behind_a_voice() {
        assert_eq!(background_volume(0.8, false), 0.8);
        assert_eq!(background_volume(0.8, true), 0.4);
        assert_eq!(background_volume(1.5, true), 0.5);
    }

    #[test]
    #[ignore = "set GAME_DATA to a local game installation"]
    fn a_line_is_found_by_its_name_alone() {
        let mut provider = re_assets::AssetProvider::new();
        re_assets::mount_default_game_data(&mut provider, std::env::var("GAME_DATA").unwrap())
            .unwrap();
        let blob = AudioRuntime::open_streamed_audio_asset(&provider, "Christof_5_1_113").unwrap();
        assert!(!blob.bytes.is_empty());
    }
}
