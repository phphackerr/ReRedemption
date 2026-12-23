use std::collections::BTreeMap;

/// The recording of every line that is spoken, and its text.
pub fn load_voice_catalog(
    provider: &re_assets::AssetProvider,
) -> (BTreeMap<String, String>, BTreeMap<String, String>) {
    fn visit(
        provider: &re_assets::AssetProvider,
        directory: &str,
        audio_out: &mut BTreeMap<String, String>,
        subtitle_out: &mut BTreeMap<String, String>,
    ) {
        for entry in provider.enumerate(directory) {
            if entry.directory {
                visit(provider, &entry.relative_path, audio_out, subtitle_out);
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
                audio_out.insert(key.clone(), voice.audio_name);
                subtitle_out.insert(key, voice.subtitle);
            }
        }
    }

    let mut audio_catalog = BTreeMap::new();
    let mut subtitle_catalog = BTreeMap::new();
    visit(
        provider,
        "Strings",
        &mut audio_catalog,
        &mut subtitle_catalog,
    );
    (audio_catalog, subtitle_catalog)
}

/// The shapes of the mouth that speaks a recording. They are read when the line is spoken: there
/// are thousands of them.
pub fn load_voice_lipsync(
    provider: &re_assets::AssetProvider,
    audio_name: &str,
) -> Option<Vec<u8>> {
    let stem = audio_name
        .rsplit_once('.')
        .map_or(audio_name, |(stem, _)| stem);
    let blob = provider
        .open(format!("{stem}.nlp"), re_assets::AssetClass::StreamedAudio)
        .ok()?;
    let payload = re_formats::parse_nlp(&blob.resolved_path, &blob.bytes).ok()?;
    Some(payload.shape_timeline)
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

/// How many milliseconds the recording `audio_name` plays.
pub fn voice_duration_ms(provider: &re_assets::AssetProvider, audio_name: &str) -> Option<u32> {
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

/// The recordings and the texts of the lines, by the names of the lines and by the names of the
/// recordings themselves.
pub fn load_voice_names(
    provider: &re_assets::AssetProvider,
) -> (BTreeMap<String, String>, BTreeMap<String, String>) {
    fn visit(
        provider: &re_assets::AssetProvider,
        directory: &str,
        recordings_out: &mut BTreeMap<String, String>,
        subtitles_out: &mut BTreeMap<String, String>,
    ) {
        for entry in provider.enumerate(directory) {
            if entry.directory {
                visit(
                    provider,
                    &entry.relative_path,
                    recordings_out,
                    subtitles_out,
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
                recordings_out.insert(voice_key, voice.audio_name.clone());
                recordings_out.entry(audio_key).or_insert(voice.audio_name);
            }
        }
    }

    let mut recordings = BTreeMap::new();
    let mut subtitles = BTreeMap::new();
    visit(provider, "Strings", &mut recordings, &mut subtitles);
    (recordings, subtitles)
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

        let (recordings, subtitles) = load_voice_names(&provider);
        let milliseconds = voice_duration_ms(&provider, &recordings["line_1"]);
        std::fs::remove_dir_all(&root).expect("clean up");

        assert_eq!(recordings["recording_1"], "Recording_1");
        assert_eq!(subtitles["line_1"], "Nay.");
        assert!(milliseconds.expect("its length").abs_diff(2090) < 50);
    }

    #[test]
    fn an_mp3_recording_tells_its_length() {
        let duration = recording_duration(&silent_mp3(), "mp3").expect("duration");

        assert!((duration.as_secs_f64() - 80.0 * 1152.0 / 44100.0).abs() < 0.05);
    }
}
