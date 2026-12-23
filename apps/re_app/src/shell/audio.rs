use crate::*;

pub(crate) fn conversation_lipsync_sample(
    position: std::time::Duration,
    shape_timeline: &[u8],
) -> Option<re_scene::ModelLipsyncSample> {
    if shape_timeline.len() < 2 {
        return None;
    }
    let frame = position.as_secs_f32() * 30.0;
    if !frame.is_finite() || frame < 0.0 {
        return None;
    }
    // Positions are rounded toward -infinity here. For non-negative audio
    // positions this is floor().
    let raw_index = frame.floor() as usize;
    let lerp = frame - raw_index as f32;
    let index = raw_index.min(shape_timeline.len() - 2);
    Some(re_scene::ModelLipsyncSample {
        shape1: shape_timeline[index],
        shape2: shape_timeline[index + 1],
        lerp,
    })
}

impl WindowShell {
    /// Where the world is heard from, and which way that one faces: in play from where the
    /// leader stands, turned as the camera is.
    pub(crate) fn listener(&self) -> Option<([f32; 3], [f32; 3])> {
        let camera = self.camera.as_ref()?;
        let position = match &self.player {
            Some(player) => player.controller.position,
            None => camera.eye_position(),
        };
        Some((position, camera.forward_direction()))
    }

    pub(crate) fn sync_scene_environment_audio(&mut self) {
        let Some((listener_position, listener_forward)) = self.listener() else {
            return;
        };
        let Some(audio) = &mut self.audio else {
            return;
        };
        let current_sector = self
            .player
            .as_ref()
            .and_then(|player| player.current_sector_index);

        for (index, sound) in self.scene_sector_sounds.iter().enumerate() {
            let guid = AudioRuntime::SCENE_SECTOR_SOUND_GUID_BASE - index as i32;
            let active = current_sector.is_some_and(|sector| sound.sector_links.contains(&sector));
            if !active || sound.sound_name.is_empty() {
                audio.stop_sound(guid);
                continue;
            }
            if !audio.has_sound(guid) {
                if let Err(error) = audio.play_managed_asset(
                    &self.provider,
                    guid,
                    &sound.sound_name,
                    re_assets::AssetClass::Sound,
                    sound.volume_scalar,
                    AudioRuntime::SOUND_FLAG_LOOP,
                    None,
                ) {
                    eprintln!(
                        "audio_scene_sector failed sound={}: {error:#}",
                        sound.sound_name
                    );
                    continue;
                }
                audio.set_sound_speed(guid, sound.pitch_scalar);
            }
        }

        for (index, sound) in self.scene_point_sounds.iter().enumerate() {
            let guid = AudioRuntime::SCENE_POINT_SOUND_GUID_BASE - index as i32;
            let active = current_sector.is_some_and(|sector| sound.sector_links.contains(&sector));
            if !active || sound.sound_name.is_empty() {
                audio.stop_sound(guid);
                continue;
            }
            if !audio.has_sound(guid) {
                if let Err(error) = audio.play_managed_spatial_asset(
                    &self.provider,
                    guid,
                    &sound.sound_name,
                    SpatialAudioSource::Position(sound.position),
                    sound.position,
                    listener_position,
                    listener_forward,
                    sound.min_distance,
                    sound.max_distance,
                    sound.volume_scalar,
                    AudioRuntime::SOUND_FLAG_LOOP,
                ) {
                    eprintln!(
                        "audio_scene_point failed sound={}: {error:#}",
                        sound.sound_name
                    );
                    continue;
                }
                audio.set_sound_speed(guid, sound.pitch_scalar);
            }
        }
    }

    pub(crate) fn sync_spatial_audio(&mut self) {
        self.sync_scene_environment_audio();
        let Some((listener_position, listener_forward)) = self.listener() else {
            return;
        };
        let bindings = self
            .audio
            .as_ref()
            .map(re_audio::AudioRuntime::spatial_sources)
            .unwrap_or_default();
        let sources = bindings
            .into_iter()
            .filter_map(|(sound_guid, source)| {
                let position = match source {
                    SpatialAudioSource::Thing(guid) => self.sounding_position(guid),
                    SpatialAudioSource::Position(position) => Some(position),
                }?;
                Some((sound_guid, position))
            })
            .collect::<Vec<_>>();
        let Some(audio) = &mut self.audio else {
            return;
        };
        for (sound_guid, emitter_position) in sources {
            audio.sync_spatial_sound(
                sound_guid,
                emitter_position,
                listener_position,
                listener_forward,
            );
        }
        audio.prune_finished();
    }
}
