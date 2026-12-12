use std::collections::BTreeMap;

pub fn load_voice_catalog(
    provider: &re_assets::AssetProvider,
) -> (
    BTreeMap<String, String>,
    BTreeMap<String, String>,
    BTreeMap<String, Vec<u8>>,
) {
    fn visit(
        provider: &re_assets::AssetProvider,
        directory: &str,
        audio_out: &mut BTreeMap<String, String>,
        subtitle_out: &mut BTreeMap<String, String>,
        lipsync_out: &mut BTreeMap<String, Vec<u8>>,
        lipsync_by_audio: &mut BTreeMap<String, Option<Vec<u8>>>,
    ) {
        for entry in provider.enumerate(directory) {
            if entry.directory {
                visit(
                    provider,
                    &entry.relative_path,
                    audio_out,
                    subtitle_out,
                    lipsync_out,
                    lipsync_by_audio,
                );
                continue;
            }
            if !entry.relative_path.to_ascii_lowercase().ends_with(".nvo") {
                continue;
            }
            let Ok(blob) = provider.open(&entry.relative_path, re_assets::AssetClass::StringTable)
            else {
                continue;
            };
            let Ok(table) = re_formats::parse_nvo(&entry.relative_path, &blob.bytes) else {
                continue;
            };
            for voice in table.entries {
                let key = voice.key.to_ascii_lowercase();
                let audio_name = voice.audio_name;
                let audio_key = audio_name.to_ascii_lowercase();
                let lipsync = lipsync_by_audio
                    .entry(audio_key)
                    .or_insert_with(|| {
                        let stem = audio_name
                            .rsplit_once('.')
                            .map_or(audio_name.as_str(), |(stem, _)| stem);
                        let path = format!("{stem}.nlp");
                        provider
                            .open(&path, re_assets::AssetClass::StreamedAudio)
                            .ok()
                            .and_then(|blob| {
                                re_formats::parse_nlp(&blob.resolved_path, &blob.bytes).ok()
                            })
                            .map(|payload| payload.shape_timeline)
                    })
                    .clone();
                if let Some(lipsync) = lipsync {
                    lipsync_out.insert(key.clone(), lipsync);
                }
                audio_out.insert(key.clone(), audio_name);
                subtitle_out.insert(key, voice.subtitle);
            }
        }
    }

    let mut audio_catalog = BTreeMap::new();
    let mut subtitle_catalog = BTreeMap::new();
    let mut lipsync_catalog = BTreeMap::new();
    let mut lipsync_by_audio = BTreeMap::new();
    visit(
        provider,
        "Strings",
        &mut audio_catalog,
        &mut subtitle_catalog,
        &mut lipsync_catalog,
        &mut lipsync_by_audio,
    );
    (audio_catalog, subtitle_catalog, lipsync_catalog)
}

/// How long a recording plays. An MP3 says so only to a decoder that knows the file's size;
/// one that still does not is decoded to its end.
fn recording_duration(bytes: &[u8], hint: &str) -> Option<std::time::Duration> {
    use rodio::Source as _;

    let decoder = rodio::decoder::DecoderBuilder::new()
        .with_data(std::io::Cursor::new(bytes.to_vec()))
        .with_hint(hint)
        .with_byte_len(bytes.len() as u64)
        .build()
        .ok()?;
    decoder.total_duration().or_else(|| {
        let samples_per_second =
            f64::from(decoder.sample_rate().get()) * f64::from(decoder.channels().get());
        Some(std::time::Duration::from_secs_f64(
            decoder.count() as f64 / samples_per_second,
        ))
    })
}

pub fn load_voice_duration_catalog(
    provider: &re_assets::AssetProvider,
) -> (
    BTreeMap<String, u32>,
    BTreeMap<String, u32>,
    BTreeMap<String, String>,
) {
    fn audio_duration_ms(provider: &re_assets::AssetProvider, audio_name: &str) -> Option<u32> {
        let blob = crate::AudioRuntime::open_streamed_audio_asset(provider, audio_name).ok()?;
        if blob.bytes.is_empty() {
            return None;
        }
        let hint = blob
            .resolved_path
            .rsplit_once('.')
            .map(|(_, extension)| extension)
            .unwrap_or("");
        let duration = recording_duration(&blob.bytes, hint)?;
        Some(u32::try_from(duration.as_millis()).unwrap_or(u32::MAX))
    }

    fn visit(
        provider: &re_assets::AssetProvider,
        directory: &str,
        seconds_out: &mut BTreeMap<String, u32>,
        milliseconds_out: &mut BTreeMap<String, u32>,
        subtitles_out: &mut BTreeMap<String, String>,
        by_audio_name_ms: &mut BTreeMap<String, u32>,
    ) {
        for entry in provider.enumerate(directory) {
            if entry.directory {
                visit(
                    provider,
                    &entry.relative_path,
                    seconds_out,
                    milliseconds_out,
                    subtitles_out,
                    by_audio_name_ms,
                );
                continue;
            }
            if !entry.relative_path.to_ascii_lowercase().ends_with(".nvo") {
                continue;
            }
            let Ok(blob) = provider.open(&entry.relative_path, re_assets::AssetClass::StringTable)
            else {
                continue;
            };
            let Ok(table) = re_formats::parse_nvo(&entry.relative_path, &blob.bytes) else {
                continue;
            };
            for voice in table.entries {
                let voice_key = voice.key.to_ascii_lowercase();
                let audio_key = voice.audio_name.to_ascii_lowercase();
                subtitles_out.insert(voice_key.clone(), voice.subtitle.clone());
                subtitles_out
                    .entry(audio_key.clone())
                    .or_insert(voice.subtitle);
                let duration_ms = by_audio_name_ms.get(&audio_key).copied().or_else(|| {
                    let duration_ms = audio_duration_ms(provider, &voice.audio_name)?;
                    by_audio_name_ms.insert(audio_key.clone(), duration_ms);
                    Some(duration_ms)
                });
                let Some(duration_ms) = duration_ms else {
                    continue;
                };
                let duration_seconds = duration_ms / 1000;
                seconds_out.insert(voice_key.clone(), duration_seconds);
                seconds_out
                    .entry(audio_key.clone())
                    .or_insert(duration_seconds);
                milliseconds_out.insert(voice_key, duration_ms);
                milliseconds_out.entry(audio_key).or_insert(duration_ms);
            }
        }
    }

    let mut seconds_catalog = BTreeMap::new();
    let mut milliseconds_catalog = BTreeMap::new();
    let mut subtitles_catalog = BTreeMap::new();
    let mut by_audio_name_ms = BTreeMap::new();
    visit(
        provider,
        "Strings",
        &mut seconds_catalog,
        &mut milliseconds_catalog,
        &mut subtitles_catalog,
        &mut by_audio_name_ms,
    );
    (seconds_catalog, milliseconds_catalog, subtitles_catalog)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Eighty silent 44.1 kHz mono frames of 64 kbit/s, 1152 samples each.
    fn silent_mp3() -> Vec<u8> {
        let mut frame = [0u8; 208];
        frame[..4].copy_from_slice(&[0xff, 0xfb, 0x50, 0xc0]);
        frame.repeat(80)
    }

    #[test]
    fn a_line_is_timed_by_a_recording_named_without_its_extension() {
        let root = std::env::temp_dir().join(format!("re_audio_lines_{}", std::process::id()));
        std::fs::create_dir_all(root.join("Strings")).expect("strings");
        std::fs::create_dir_all(root.join("Sounds/Dialog")).expect("dialog");
        std::fs::write(
            root.join("Strings/game.nvo"),
            "Line_1  Recording_1  Nay.\r\n",
        )
        .expect("voice table");
        std::fs::write(root.join("Sounds/Dialog/Recording_1.mp3"), silent_mp3())
            .expect("recording");
        let mut provider = re_assets::AssetProvider::new();
        assert!(provider.mount_loose_root(&root));

        let (seconds, milliseconds, _) = load_voice_duration_catalog(&provider);
        std::fs::remove_dir_all(&root).expect("clean up");

        assert_eq!(seconds.get("line_1"), Some(&2));
        assert!(milliseconds["line_1"].abs_diff(2090) < 50);
    }

    #[test]
    fn an_mp3_recording_tells_its_length() {
        let duration = recording_duration(&silent_mp3(), "mp3").expect("duration");

        assert!((duration.as_secs_f64() - 80.0 * 1152.0 / 44100.0).abs() < 0.05);
    }
}
