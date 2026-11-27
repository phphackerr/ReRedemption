//! Conversation packages, voice resources and script launch metadata.

use super::*;

#[derive(Debug, Clone, Default)]
pub(crate) struct VoiceResourceTableBinding {
    pub(crate) entries: Vec<VoiceResourceEntryBinding>,
}

#[derive(Debug, Clone)]
pub(crate) struct VoiceResourceEntryBinding {
    pub(crate) key: String,
    pub(crate) has_subtitle: bool,
    pub(crate) sound: ResolvedVoiceSound,
}

#[derive(Debug, Clone)]
pub(crate) struct ResolvedVoiceSound {
    pub(crate) canonical_name: String,
    pub(crate) found: bool,
    pub(crate) lipsync: Option<re_formats::LipsyncPayload>,
}

#[derive(Debug, Default)]
pub(crate) struct VoiceResourceScan {
    pub(crate) tables: Vec<VoiceResourceTableBinding>,
    pub(crate) voice_tables: usize,
    pub(crate) voice_entries: usize,
    pub(crate) voice_resolved: usize,
    pub(crate) voice_missing: usize,
    pub(crate) voice_streamed: usize,
    pub(crate) voice_lipsync: usize,
    pub(crate) voice_lipsync_frames: usize,
    pub(crate) voice_lipsync_ignored_lines: usize,
    pub(crate) voice_subtitles: usize,
    pub(crate) voice_unique_resolved_audio: usize,
    pub(crate) voice_unique_missing_audio: usize,
    pub(crate) voice_lookup_failures: usize,
    pub(crate) nlp_files: usize,
    pub(crate) nlp_frames: usize,
    pub(crate) nlp_max_frames: usize,
    pub(crate) nlp_ignored_lines: usize,
    pub(crate) nlp_shape_a: usize,
    pub(crate) nlp_shape_b: usize,
    pub(crate) nlp_shape_c: usize,
    pub(crate) nlp_shape_d: usize,
    pub(crate) nlp_shape_e: usize,
    pub(crate) nlp_shape_f: usize,
    pub(crate) nlp_shape_g: usize,
    pub(crate) nlp_shape_h: usize,
    pub(crate) nlp_shape_i: usize,
}

pub(crate) fn scan_voice_resources(
    provider: &AssetProvider,
) -> Result<VoiceResourceScan, DataError> {
    let mut scan = VoiceResourceScan::default();
    let mut unique_resolved_audio = BTreeSet::new();
    let mut unique_missing_audio = BTreeSet::new();

    for entry in provider.enumerate("Strings") {
        if entry.directory || !entry.relative_path.to_ascii_lowercase().ends_with(".nvo") {
            continue;
        }
        let blob = provider.open(&entry.relative_path, AssetClass::StringTableAlt)?;
        let table = parse_nvo(&entry.relative_path, &blob.bytes)?;
        let mut table_binding = VoiceResourceTableBinding::default();
        scan.voice_tables += 1;
        scan.voice_entries += table.entries.len();

        for voice in &table.entries {
            if re_formats::find_nvo_voice_entry(&table, &voice.key).is_none() {
                scan.voice_lookup_failures += 1;
            }
            if !is_blank(&voice.subtitle) {
                scan.voice_subtitles += 1;
            }

            let sound = resolve_streamed_voice_sound(provider, &voice.audio_name)?;
            if sound.found {
                scan.voice_resolved += 1;
                scan.voice_streamed += 1;
                unique_resolved_audio.insert(sound.canonical_name.clone());
            } else {
                scan.voice_missing += 1;
                unique_missing_audio.insert(sound.canonical_name.clone());
            }
            if let Some(lipsync) = &sound.lipsync {
                scan.voice_lipsync += 1;
                scan.voice_lipsync_frames += lipsync.frames.len();
                scan.voice_lipsync_ignored_lines += lipsync.ignored_lines.len();
            }
            table_binding.entries.push(VoiceResourceEntryBinding {
                key: voice.key.clone(),
                has_subtitle: !is_blank(&voice.subtitle),
                sound,
            });
        }
        scan.tables.push(table_binding);
    }

    scan.voice_unique_resolved_audio = unique_resolved_audio.len();
    scan.voice_unique_missing_audio = unique_missing_audio.len();
    scan_lipsync_payloads(provider, &mut scan)?;
    Ok(scan)
}

pub(crate) fn resolve_streamed_voice_sound(
    provider: &AssetProvider,
    sound_name: &str,
) -> Result<ResolvedVoiceSound, DataError> {
    let canonical_name = canonicalize_sound_name(sound_name);
    if canonical_name.is_empty() {
        return Ok(ResolvedVoiceSound {
            canonical_name,
            found: false,
            lipsync: None,
        });
    }

    let mp3_path = format!("{canonical_name}.mp3");
    let found = match provider.open(&mp3_path, AssetClass::StreamedAudio) {
        Ok(blob) => !blob.bytes.is_empty(),
        Err(AssetError::NotFound { .. }) => false,
        Err(error) => return Err(error.into()),
    };
    let lipsync = if found {
        load_lipsync_payload(provider, &canonical_name)?
    } else {
        None
    };
    Ok(ResolvedVoiceSound {
        canonical_name,
        found,
        lipsync,
    })
}

pub(crate) fn load_lipsync_payload(
    provider: &AssetProvider,
    sound_or_payload_name: &str,
) -> Result<Option<re_formats::LipsyncPayload>, DataError> {
    let path = replace_extension(sound_or_payload_name, ".nlp");
    match provider.open(path, AssetClass::StreamedAudio) {
        Ok(blob) => Ok(Some(parse_nlp(&blob.resolved_path, &blob.bytes)?)),
        Err(AssetError::NotFound { .. }) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

pub(crate) fn scan_lipsync_payloads(
    provider: &AssetProvider,
    scan: &mut VoiceResourceScan,
) -> Result<(), DataError> {
    let mut shape_counts = [0usize; 9];
    for entry in provider.enumerate("Sounds\\Dialog") {
        if entry.directory || !entry.relative_path.to_ascii_lowercase().ends_with(".nlp") {
            continue;
        }
        let blob = provider.open(&entry.relative_path, AssetClass::StreamedAudio)?;
        let payload = parse_nlp(&entry.relative_path, &blob.bytes)?;
        scan.nlp_files += 1;
        scan.nlp_frames += payload.frames.len();
        scan.nlp_max_frames = scan.nlp_max_frames.max(payload.frames.len());
        scan.nlp_ignored_lines += payload.ignored_lines.len();
        for shape in payload.shape_timeline {
            if let Some(count) = shape_counts.get_mut(shape as usize) {
                *count += 1;
            }
        }
    }
    scan.nlp_shape_a = shape_counts[0];
    scan.nlp_shape_b = shape_counts[1];
    scan.nlp_shape_c = shape_counts[2];
    scan.nlp_shape_d = shape_counts[3];
    scan.nlp_shape_e = shape_counts[4];
    scan.nlp_shape_f = shape_counts[5];
    scan.nlp_shape_g = shape_counts[6];
    scan.nlp_shape_h = shape_counts[7];
    scan.nlp_shape_i = shape_counts[8];
    Ok(())
}

#[derive(Debug, Default)]
pub(crate) struct ConversationPackageScan {
    pub(crate) conversation_files: usize,
    pub(crate) conversation_packages: usize,
    pub(crate) conversation_package_failures: usize,
    pub(crate) conversation_conversations: usize,
    pub(crate) conversation_events: usize,
    pub(crate) conversation_commands: usize,
    pub(crate) conversation_voice_commands: usize,
    pub(crate) conversation_resolved_voice_keys: usize,
    pub(crate) conversation_unresolved_voice_keys: usize,
    pub(crate) conversation_resolved_voice_audio: usize,
    pub(crate) conversation_missing_voice_audio: usize,
    pub(crate) conversation_lipsync_voice: usize,
    pub(crate) conversation_target_event_refs: usize,
    pub(crate) conversation_resolved_target_events: usize,
    pub(crate) conversation_missing_target_events: usize,
    pub(crate) conversation_unique_voice_keys: usize,
    pub(crate) conversation_unique_unresolved_voice_keys: usize,
    pub(crate) conversation_unique_missing_audio_keys: usize,
    pub(crate) conversation_package_count_mismatches: usize,
}

pub(crate) fn scan_conversation_packages(
    provider: &AssetProvider,
    voice_tables: &[VoiceResourceTableBinding],
) -> Result<ConversationPackageScan, DataError> {
    let mut scan = ConversationPackageScan::default();
    let mut unique_voice_keys = BTreeSet::new();
    let mut unique_unresolved_voice_keys = BTreeSet::new();
    let mut unique_missing_audio_keys = BTreeSet::new();

    for entry in provider.enumerate("Conversations") {
        if entry.directory || !entry.relative_path.to_ascii_lowercase().ends_with(".nco") {
            continue;
        }

        let blob = provider.open(&entry.relative_path, AssetClass::Conversation)?;
        let conversation_file = match parse_nco(&entry.relative_path, &blob.bytes) {
            Ok(file) => file,
            Err(_) => {
                scan.conversation_package_failures += 1;
                continue;
            }
        };

        scan.conversation_files += 1;
        scan.conversation_packages += 1;
        let package_conversation_count = conversation_file.conversations.len();
        let mut package_command_binding_count = 0usize;
        let mut package_command_count = 0usize;

        scan.conversation_conversations += package_conversation_count;
        for conversation in &conversation_file.conversations {
            scan.conversation_events += conversation.events.len();
            for event in &conversation.events {
                for command in &event.commands {
                    scan.conversation_commands += 1;
                    package_command_count += 1;
                    package_command_binding_count += 1;

                    if conversation_command_uses_voice(command.kind) {
                        scan.conversation_voice_commands += 1;
                        let key = command.voice_key.to_ascii_lowercase();
                        unique_voice_keys.insert(key.clone());
                        if let Some(voice) = find_voice_resource(voice_tables, &command.voice_key) {
                            scan.conversation_resolved_voice_keys += 1;
                            if voice.sound.found {
                                scan.conversation_resolved_voice_audio += 1;
                            } else {
                                scan.conversation_missing_voice_audio += 1;
                                unique_missing_audio_keys.insert(key);
                            }
                            if voice.sound.lipsync.is_some() {
                                scan.conversation_lipsync_voice += 1;
                            }
                        } else {
                            scan.conversation_unresolved_voice_keys += 1;
                            unique_unresolved_voice_keys.insert(key);
                        }
                    }

                    if conversation_command_targets_event(command.kind) {
                        scan.conversation_target_event_refs += 1;
                        if find_conversation_event(conversation, &command.speaker_or_event)
                            .is_some()
                        {
                            scan.conversation_resolved_target_events += 1;
                        } else {
                            scan.conversation_missing_target_events += 1;
                        }
                    }
                }
            }
        }

        if conversation_file.conversations.len() != package_conversation_count
            || package_command_binding_count != package_command_count
        {
            scan.conversation_package_count_mismatches += 1;
        }
    }

    scan.conversation_unique_voice_keys = unique_voice_keys.len();
    scan.conversation_unique_unresolved_voice_keys = unique_unresolved_voice_keys.len();
    scan.conversation_unique_missing_audio_keys = unique_missing_audio_keys.len();
    Ok(scan)
}

#[derive(Debug, Clone)]
pub(crate) struct ConversationCommandBinding {
    pub(crate) conversation_name: String,
    pub(crate) event_name: String,
    pub(crate) command_index: usize,
    pub(crate) voice_resource: Option<VoiceResourceEntryBinding>,
    pub(crate) has_voice_key: bool,
    pub(crate) voice_key_resolved: bool,
    pub(crate) voice_audio_resolved: bool,
    pub(crate) has_lipsync: bool,
    pub(crate) has_subtitle: bool,
    pub(crate) has_target_event: bool,
    pub(crate) target_event_resolved: bool,
    pub(crate) target_event_name: String,
}

#[derive(Debug, Clone)]
pub(crate) struct ConversationPackage {
    pub(crate) file: re_formats::ConversationFile,
    pub(crate) command_bindings: Vec<ConversationCommandBinding>,
    pub(crate) conversation_count: usize,
    pub(crate) event_count: usize,
    pub(crate) command_count: usize,
    pub(crate) voice_command_count: usize,
    pub(crate) resolved_voice_key_count: usize,
    pub(crate) unresolved_voice_key_count: usize,
    pub(crate) resolved_voice_audio_count: usize,
    pub(crate) missing_voice_audio_count: usize,
    pub(crate) lipsync_voice_count: usize,
    pub(crate) target_event_ref_count: usize,
    pub(crate) missing_target_event_count: usize,
}

pub(crate) fn load_conversation_package(
    provider: &AssetProvider,
    conversation_file: &str,
    voice_tables: &[VoiceResourceTableBinding],
) -> Result<Option<ConversationPackage>, DataError> {
    let blob = match provider.open(
        with_extension(conversation_file, ".nco"),
        AssetClass::Conversation,
    ) {
        Ok(blob) => blob,
        Err(AssetError::NotFound { .. }) => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    let file = match parse_nco(&blob.resolved_path, &blob.bytes) {
        Ok(file) => file,
        Err(_) => return Ok(None),
    };
    Ok(Some(build_conversation_package(file, voice_tables)))
}

pub(crate) fn build_conversation_package(
    file: re_formats::ConversationFile,
    voice_tables: &[VoiceResourceTableBinding],
) -> ConversationPackage {
    let mut package = ConversationPackage {
        conversation_count: file.conversations.len(),
        file,
        command_bindings: Vec::new(),
        event_count: 0,
        command_count: 0,
        voice_command_count: 0,
        resolved_voice_key_count: 0,
        unresolved_voice_key_count: 0,
        resolved_voice_audio_count: 0,
        missing_voice_audio_count: 0,
        lipsync_voice_count: 0,
        target_event_ref_count: 0,
        missing_target_event_count: 0,
    };

    for conversation in &package.file.conversations {
        package.event_count += conversation.events.len();
        for event in &conversation.events {
            for (command_index, command) in event.commands.iter().enumerate() {
                let mut binding = ConversationCommandBinding {
                    conversation_name: conversation.name.clone(),
                    event_name: event.name.clone(),
                    command_index,
                    voice_resource: None,
                    has_voice_key: false,
                    voice_key_resolved: false,
                    voice_audio_resolved: false,
                    has_lipsync: false,
                    has_subtitle: false,
                    has_target_event: false,
                    target_event_resolved: false,
                    target_event_name: String::new(),
                };

                if conversation_command_uses_voice(command.kind) {
                    binding.has_voice_key = !command.voice_key.is_empty();
                    package.voice_command_count += 1;
                    if let Some(voice) = find_voice_resource(voice_tables, &command.voice_key) {
                        binding.voice_key_resolved = true;
                        binding.voice_audio_resolved = voice.sound.found;
                        binding.has_lipsync = voice.sound.lipsync.is_some();
                        binding.has_subtitle = voice.has_subtitle;
                        binding.voice_resource = Some(voice.clone());
                        package.resolved_voice_key_count += 1;
                        if binding.voice_audio_resolved {
                            package.resolved_voice_audio_count += 1;
                        } else {
                            package.missing_voice_audio_count += 1;
                        }
                        if binding.has_lipsync {
                            package.lipsync_voice_count += 1;
                        }
                    } else {
                        package.unresolved_voice_key_count += 1;
                    }
                }

                if conversation_command_targets_event(command.kind) {
                    binding.has_target_event = !command.speaker_or_event.is_empty();
                    binding.target_event_name = command.speaker_or_event.clone();
                    binding.target_event_resolved =
                        find_conversation_event(conversation, &command.speaker_or_event).is_some();
                    package.target_event_ref_count += 1;
                    if !binding.target_event_resolved {
                        package.missing_target_event_count += 1;
                    }
                }

                package.command_count += 1;
                package.command_bindings.push(binding);
            }
        }
    }

    package
}

pub(crate) fn find_command_binding<'a>(
    package: &'a ConversationPackage,
    conversation_name: &str,
    event_name: &str,
    command_index: usize,
) -> Option<&'a ConversationCommandBinding> {
    package.command_bindings.iter().find(|binding| {
        binding.command_index == command_index
            && binding.conversation_name == conversation_name
            && binding.event_name == event_name
    })
}

#[derive(Debug, Clone)]
pub(crate) struct ConversationRuntimeLaunch {
    pub(crate) script_relative_path: String,
    pub(crate) script_class_name: String,
    pub(crate) source_line: u32,
    pub(crate) source_call_index: u32,
    pub(crate) conversation_name: String,
    pub(crate) conversation_file: String,
    pub(crate) flags_expression: String,
    pub(crate) execution_flags: u32,
    pub(crate) has_flags_expression: bool,
    pub(crate) wants_feedback: bool,
    pub(crate) no_auto_begin: bool,
    pub(crate) no_auto_end: bool,
    pub(crate) no_restore_weapons: bool,
    pub(crate) has_teleport_entrance: bool,
    pub(crate) teleport_entrance_index: u32,
    pub(crate) package_loaded: bool,
    pub(crate) conversation_found: bool,
}

#[derive(Debug, Default)]
pub(crate) struct ConversationRuntimeScan {
    pub(crate) ready: bool,
    pub(crate) launches: Vec<ConversationRuntimeLaunch>,
    pub(crate) script_count: usize,
    pub(crate) script_with_launch_count: usize,
    pub(crate) launch_count: usize,
    pub(crate) unique_conversation_file_count: usize,
    pub(crate) loaded_package_count: usize,
    pub(crate) missing_package_count: usize,
    pub(crate) resolved_launch_count: usize,
    pub(crate) unresolved_launch_count: usize,
    pub(crate) want_feedback_launch_count: usize,
    pub(crate) no_auto_begin_launch_count: usize,
    pub(crate) no_auto_end_launch_count: usize,
    pub(crate) no_restore_weapons_launch_count: usize,
    pub(crate) teleport_launch_count: usize,
    pub(crate) highest_teleport_entrance_index: u32,
    pub(crate) package_conversation_count: usize,
    pub(crate) package_event_count: usize,
    pub(crate) package_command_count: usize,
    pub(crate) package_voice_command_count: usize,
    pub(crate) package_resolved_voice_key_count: usize,
    pub(crate) package_unresolved_voice_key_count: usize,
    pub(crate) package_resolved_voice_audio_count: usize,
    pub(crate) package_missing_voice_audio_count: usize,
    pub(crate) package_lipsync_voice_count: usize,
    pub(crate) package_target_event_ref_count: usize,
    pub(crate) package_missing_target_event_count: usize,
}

#[derive(Debug, Default)]
pub(crate) struct ConversationPlaybackScan {
    pub(crate) plans: usize,
    pub(crate) plan_failures: usize,
    pub(crate) package_cache_size: usize,
    pub(crate) events: usize,
    pub(crate) commands: usize,
    pub(crate) lines: usize,
    pub(crate) answer_goto: usize,
    pub(crate) answer_return: usize,
    pub(crate) jumps: usize,
    pub(crate) delays: usize,
    pub(crate) delay_ms: u32,
    pub(crate) voice_commands: usize,
    pub(crate) resolved_voice_keys: usize,
    pub(crate) unresolved_voice_keys: usize,
    pub(crate) resolved_voice_audio: usize,
    pub(crate) missing_voice_audio: usize,
    pub(crate) lipsync_voice: usize,
    pub(crate) subtitles: usize,
    pub(crate) target_refs: usize,
    pub(crate) missing_targets: usize,
    pub(crate) no_auto_end_plans: usize,
    pub(crate) no_restore_weapon_plans: usize,
}

#[derive(Debug, Default)]
pub(crate) struct ConversationStateScan {
    pub(crate) states: usize,
    pub(crate) state_failures: usize,
    pub(crate) guard_failures: usize,
    pub(crate) ended_states: usize,
    pub(crate) package_cache_size: usize,
    pub(crate) line_steps: usize,
    pub(crate) delay_steps: usize,
    pub(crate) jump_steps: usize,
    pub(crate) choice_sets: usize,
    pub(crate) selected_choices: usize,
    pub(crate) end_steps: usize,
    pub(crate) answer_return_endings: usize,
    pub(crate) total_delay_ms: u32,
    pub(crate) max_state_steps: u32,
}

#[derive(Debug, Default)]
pub(crate) struct ConversationRuntimePlaybackStateScan {
    pub(crate) runtime: ConversationRuntimeScan,
    pub(crate) playback: ConversationPlaybackScan,
    pub(crate) state: ConversationStateScan,
}

pub(crate) fn scan_conversation_runtime_playback_state(
    provider: &AssetProvider,
    voice_tables: &[VoiceResourceTableBinding],
) -> Result<ConversationRuntimePlaybackStateScan, DataError> {
    let mut runtime = build_conversation_runtime_catalog(provider, voice_tables)?;
    let playback = scan_conversation_playback(provider, voice_tables, &runtime)?;
    let state = scan_conversation_state(provider, voice_tables, &runtime)?;
    runtime.ready = runtime.launch_count == runtime.launches.len()
        && runtime.unique_conversation_file_count == runtime.loaded_package_count
        && runtime.missing_package_count == 0
        && runtime.unresolved_launch_count == 0
        && runtime.package_missing_target_event_count == 0
        && runtime
            .launches
            .iter()
            .all(validate_runtime_launch_metadata);
    Ok(ConversationRuntimePlaybackStateScan {
        runtime,
        playback,
        state,
    })
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct TeleportCallInfo {
    pub(crate) source_line: u32,
    pub(crate) entrance_index: u32,
}

pub(crate) fn build_conversation_runtime_catalog(
    provider: &AssetProvider,
    voice_tables: &[VoiceResourceTableBinding],
) -> Result<ConversationRuntimeScan, DataError> {
    let mut runtime = ConversationRuntimeScan::default();
    let mut scripts_with_launches = BTreeSet::new();
    let mut package_launch_counts = BTreeMap::<String, usize>::new();
    let mut package_display_names = BTreeMap::<String, String>::new();

    for entry in enumerate_asset_tree(provider, "Codex") {
        if entry.directory
            || !entry.relative_path.to_ascii_lowercase().ends_with(".java")
            || !is_single_player_codex_path(&entry.relative_path)
        {
            continue;
        }
        runtime.script_count += 1;
        let blob = provider.open(&entry.relative_path, AssetClass::Misc)?;
        let source = String::from_utf8_lossy(&blob.bytes);
        let code = strip_java_comments_keep_strings(&source);
        let launches = collect_conversation_launches(&code, &entry.relative_path);
        if !launches.is_empty() {
            scripts_with_launches.insert(entry.relative_path.to_ascii_lowercase());
        }
        for launch in launches {
            let key = launch.conversation_file.to_ascii_lowercase();
            *package_launch_counts.entry(key.clone()).or_default() += 1;
            package_display_names.insert(key, launch.conversation_file.clone());
            runtime.launches.push(launch);
        }
    }

    runtime.script_with_launch_count = scripts_with_launches.len();
    runtime.unique_conversation_file_count = package_launch_counts.len();

    let mut loaded_packages = BTreeMap::<String, ConversationPackage>::new();
    for key in package_launch_counts.keys() {
        let display_name = &package_display_names[key];
        if let Some(package) = load_conversation_package(provider, display_name, voice_tables)? {
            loaded_packages.insert(key.clone(), package);
        }
    }

    for index in 0..runtime.launches.len() {
        let launch_snapshot = {
            let launch = &mut runtime.launches[index];
            let key = launch.conversation_file.to_ascii_lowercase();
            if let Some(package) = loaded_packages.get(&key) {
                launch.package_loaded = true;
                launch.conversation_found =
                    find_conversation(&package.file, &launch.conversation_name).is_some();
            }
            launch.clone()
        };
        update_runtime_launch_counters(&launch_snapshot, &mut runtime);
    }

    for (key, launch_count) in package_launch_counts {
        if let Some(package) = loaded_packages.get(&key) {
            runtime.loaded_package_count += 1;
            runtime.package_conversation_count += package.conversation_count;
            runtime.package_event_count += package.event_count;
            runtime.package_command_count += package.command_count;
            runtime.package_voice_command_count += package.voice_command_count;
            runtime.package_resolved_voice_key_count += package.resolved_voice_key_count;
            runtime.package_unresolved_voice_key_count += package.unresolved_voice_key_count;
            runtime.package_resolved_voice_audio_count += package.resolved_voice_audio_count;
            runtime.package_missing_voice_audio_count += package.missing_voice_audio_count;
            runtime.package_lipsync_voice_count += package.lipsync_voice_count;
            runtime.package_target_event_ref_count += package.target_event_ref_count;
            runtime.package_missing_target_event_count += package.missing_target_event_count;
        } else {
            let _ = launch_count;
            runtime.missing_package_count += 1;
        }
    }

    Ok(runtime)
}

pub(crate) fn update_runtime_launch_counters(
    launch: &ConversationRuntimeLaunch,
    runtime: &mut ConversationRuntimeScan,
) {
    runtime.launch_count += 1;
    if launch.package_loaded && launch.conversation_found {
        runtime.resolved_launch_count += 1;
    } else {
        runtime.unresolved_launch_count += 1;
    }
    if launch.wants_feedback {
        runtime.want_feedback_launch_count += 1;
    }
    if launch.no_auto_begin {
        runtime.no_auto_begin_launch_count += 1;
    }
    if launch.no_auto_end {
        runtime.no_auto_end_launch_count += 1;
    }
    if launch.no_restore_weapons {
        runtime.no_restore_weapons_launch_count += 1;
    }
    if launch.has_teleport_entrance {
        runtime.teleport_launch_count += 1;
        runtime.highest_teleport_entrance_index = runtime
            .highest_teleport_entrance_index
            .max(launch.teleport_entrance_index);
    }
}

pub(crate) fn validate_runtime_launch_metadata(launch: &ConversationRuntimeLaunch) -> bool {
    !launch.script_relative_path.is_empty()
        && !launch.script_class_name.is_empty()
        && launch.source_line != 0
        && launch.has_flags_expression == !launch.flags_expression.is_empty()
        && launch.source_call_index < u32::MAX
}

#[derive(Debug, Clone)]
pub(crate) struct ConversationPlaybackCommand {
    pub(crate) kind: re_formats::ConversationCommandKind,
    pub(crate) delay_ms: i32,
    pub(crate) game_flags: i32,
    pub(crate) game_tail_delay_ms: i32,
    pub(crate) has_voice_key: bool,
    pub(crate) voice_key_resolved: bool,
    pub(crate) voice_audio_resolved: bool,
    pub(crate) has_lipsync: bool,
    pub(crate) has_subtitle: bool,
    pub(crate) has_target_event: bool,
    pub(crate) target_event_resolved: bool,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct ConversationPlaybackPlan {
    pub(crate) ready: bool,
    pub(crate) conversation_found: bool,
    pub(crate) conversation_name: String,
    pub(crate) execution_flags: u32,
    pub(crate) auto_end_ui: bool,
    pub(crate) wants_feedback: bool,
    pub(crate) restore_weapons: bool,
    pub(crate) commands: Vec<ConversationPlaybackCommand>,
    pub(crate) event_count: usize,
    pub(crate) command_count: usize,
    pub(crate) line_count: usize,
    pub(crate) answer_goto_count: usize,
    pub(crate) answer_return_count: usize,
    pub(crate) jump_count: usize,
    pub(crate) delay_count: usize,
    pub(crate) total_delay_ms: u32,
    pub(crate) voice_command_count: usize,
    pub(crate) resolved_voice_key_count: usize,
    pub(crate) unresolved_voice_key_count: usize,
    pub(crate) resolved_voice_audio_count: usize,
    pub(crate) missing_voice_audio_count: usize,
    pub(crate) lipsync_voice_count: usize,
    pub(crate) subtitle_count: usize,
    pub(crate) target_event_ref_count: usize,
    pub(crate) missing_target_event_count: usize,
}

pub(crate) fn build_conversation_playback_plan(
    package: &ConversationPackage,
    launch: &ConversationRuntimeLaunch,
) -> ConversationPlaybackPlan {
    let mut plan = ConversationPlaybackPlan {
        conversation_name: launch.conversation_name.clone(),
        execution_flags: launch.execution_flags,
        auto_end_ui: !has_conversation_flag(launch.execution_flags, CONV_XFLAG_NO_AUTO_END),
        wants_feedback: has_conversation_flag(launch.execution_flags, CONV_XFLAG_WANT_FEEDBACK),
        restore_weapons: !has_conversation_flag(
            launch.execution_flags,
            CONV_XFLAG_NO_RESTORE_WEAPONS,
        ),
        ..Default::default()
    };
    let Some(conversation) = find_conversation(&package.file, &launch.conversation_name) else {
        return plan;
    };
    plan.conversation_found = true;
    plan.event_count = conversation.events.len();

    for event in &conversation.events {
        for (command_index, source) in event.commands.iter().enumerate() {
            let binding =
                find_command_binding(package, &conversation.name, &event.name, command_index);
            let command = build_playback_command(source, binding);
            update_playback_kind_counters(&command, &mut plan);
            update_playback_voice_counters(&command, &mut plan);
            update_playback_target_counters(&command, &mut plan);
            plan.commands.push(command);
        }
    }

    plan.command_count = plan.commands.len();
    plan.ready = plan.conversation_found
        && plan.command_count != 0
        && plan.missing_target_event_count == 0
        && plan.command_count
            == plan.line_count
                + plan.answer_goto_count
                + plan.answer_return_count
                + plan.jump_count
                + plan.delay_count;
    plan
}

pub(crate) fn build_playback_command(
    source: &re_formats::ConversationCommand,
    binding: Option<&ConversationCommandBinding>,
) -> ConversationPlaybackCommand {
    let mut command = ConversationPlaybackCommand {
        kind: source.kind,
        delay_ms: source.delay_ms,
        game_flags: source.game_flags(),
        game_tail_delay_ms: source.game_tail_delay_ms(),
        has_voice_key: false,
        voice_key_resolved: false,
        voice_audio_resolved: false,
        has_lipsync: false,
        has_subtitle: false,
        has_target_event: false,
        target_event_resolved: false,
    };
    if let Some(binding) = binding {
        command.has_voice_key = binding.has_voice_key;
        command.voice_key_resolved = binding.voice_key_resolved;
        command.voice_audio_resolved = binding.voice_audio_resolved;
        command.has_lipsync = binding.has_lipsync;
        command.has_subtitle = binding.has_subtitle;
        command.has_target_event = binding.has_target_event;
        command.target_event_resolved = binding.target_event_resolved;
    }
    command
}

pub(crate) fn update_playback_kind_counters(
    command: &ConversationPlaybackCommand,
    plan: &mut ConversationPlaybackPlan,
) {
    match command.kind {
        re_formats::ConversationCommandKind::Line => plan.line_count += 1,
        re_formats::ConversationCommandKind::AnswerGoto => plan.answer_goto_count += 1,
        re_formats::ConversationCommandKind::AnswerReturn => plan.answer_return_count += 1,
        re_formats::ConversationCommandKind::Jump => plan.jump_count += 1,
        re_formats::ConversationCommandKind::Delay => {
            plan.delay_count += 1;
            if command.delay_ms > 0 {
                plan.total_delay_ms += command.delay_ms as u32;
            }
        }
    }
}

pub(crate) fn update_playback_voice_counters(
    command: &ConversationPlaybackCommand,
    plan: &mut ConversationPlaybackPlan,
) {
    if !command.has_voice_key {
        return;
    }
    plan.voice_command_count += 1;
    if command.voice_key_resolved {
        plan.resolved_voice_key_count += 1;
        if command.voice_audio_resolved {
            plan.resolved_voice_audio_count += 1;
        } else {
            plan.missing_voice_audio_count += 1;
        }
        if command.has_lipsync {
            plan.lipsync_voice_count += 1;
        }
        if command.has_subtitle {
            plan.subtitle_count += 1;
        }
    } else {
        plan.unresolved_voice_key_count += 1;
    }
}

pub(crate) fn update_playback_target_counters(
    command: &ConversationPlaybackCommand,
    plan: &mut ConversationPlaybackPlan,
) {
    if !command.has_target_event {
        return;
    }
    plan.target_event_ref_count += 1;
    if !command.target_event_resolved {
        plan.missing_target_event_count += 1;
    }
}

pub(crate) fn scan_conversation_playback(
    provider: &AssetProvider,
    voice_tables: &[VoiceResourceTableBinding],
    runtime: &ConversationRuntimeScan,
) -> Result<ConversationPlaybackScan, DataError> {
    let mut scan = ConversationPlaybackScan::default();
    let mut package_cache = BTreeMap::<String, ConversationPackage>::new();
    for launch in &runtime.launches {
        let Some(package) = load_cached_conversation_package(
            provider,
            voice_tables,
            &launch.conversation_file,
            &mut package_cache,
        )?
        else {
            scan.plan_failures += 1;
            continue;
        };
        let plan = build_conversation_playback_plan(package, launch);
        if !validate_playback_plan(launch, &plan) {
            scan.plan_failures += 1;
            continue;
        }
        scan.plans += 1;
        scan.events += plan.event_count;
        scan.commands += plan.command_count;
        scan.lines += plan.line_count;
        scan.answer_goto += plan.answer_goto_count;
        scan.answer_return += plan.answer_return_count;
        scan.jumps += plan.jump_count;
        scan.delays += plan.delay_count;
        scan.delay_ms += plan.total_delay_ms;
        scan.voice_commands += plan.voice_command_count;
        scan.resolved_voice_keys += plan.resolved_voice_key_count;
        scan.unresolved_voice_keys += plan.unresolved_voice_key_count;
        scan.resolved_voice_audio += plan.resolved_voice_audio_count;
        scan.missing_voice_audio += plan.missing_voice_audio_count;
        scan.lipsync_voice += plan.lipsync_voice_count;
        scan.subtitles += plan.subtitle_count;
        scan.target_refs += plan.target_event_ref_count;
        scan.missing_targets += plan.missing_target_event_count;
        if !plan.auto_end_ui {
            scan.no_auto_end_plans += 1;
        }
        if !plan.restore_weapons {
            scan.no_restore_weapon_plans += 1;
        }
    }
    scan.package_cache_size = package_cache.len();
    Ok(scan)
}

pub(crate) fn validate_playback_plan(
    launch: &ConversationRuntimeLaunch,
    plan: &ConversationPlaybackPlan,
) -> bool {
    plan.ready
        && plan.conversation_found
        && plan.conversation_name == launch.conversation_name
        && plan.execution_flags == launch.execution_flags
        && plan.wants_feedback == launch.wants_feedback
        && plan.auto_end_ui == !launch.no_auto_end
        && plan.restore_weapons == !launch.no_restore_weapons
        && plan.event_count != 0
        && plan.command_count != 0
        && plan.command_count == plan.commands.len()
        && plan.missing_target_event_count == 0
        && plan.commands.iter().all(|command| {
            command.reached_timing().is_some()
                == !matches!(command.kind, re_formats::ConversationCommandKind::Jump)
        })
}

pub(crate) fn scan_conversation_state(
    provider: &AssetProvider,
    voice_tables: &[VoiceResourceTableBinding],
    runtime: &ConversationRuntimeScan,
) -> Result<ConversationStateScan, DataError> {
    let mut scan = ConversationStateScan::default();
    let mut package_cache = BTreeMap::<String, ConversationPackage>::new();
    for launch in &runtime.launches {
        let Some(package) = load_cached_conversation_package(
            provider,
            voice_tables,
            &launch.conversation_file,
            &mut package_cache,
        )?
        else {
            scan.state_failures += 1;
            continue;
        };
        let plan = build_conversation_playback_plan(package, launch);
        if !validate_playback_plan(launch, &plan) {
            scan.state_failures += 1;
            continue;
        }
        let Some(conversation) =
            find_conversation(&package.file, &launch.conversation_name).cloned()
        else {
            scan.state_failures += 1;
            continue;
        };
        let Some(mut state) = ConversationPlayback::new(conversation) else {
            scan.state_failures += 1;
            continue;
        };

        let mut guard = 0u32;
        let mut failed = false;
        let mut total_delay_ms = 0u32;
        while state.is_active() && guard < 512 {
            guard += 1;
            let Some(step) = state.advance() else {
                failed = true;
                break;
            };
            match step {
                ConversationAdvance::Reached(reached) => match reached.kind {
                    re_formats::ConversationCommandKind::Line => scan.line_steps += 1,
                    re_formats::ConversationCommandKind::Delay => {
                        scan.delay_steps += 1;
                        if let ConversationReachedTiming::FixedMs(delay_ms) = reached.timing
                            && delay_ms > 0
                        {
                            total_delay_ms += delay_ms as u32;
                        }
                    }
                    re_formats::ConversationCommandKind::AnswerGoto
                    | re_formats::ConversationCommandKind::AnswerReturn => {
                        if reached.waiting_for_choice {
                            scan.choice_sets += 1;
                            if state.choices().is_empty() {
                                failed = true;
                                break;
                            }
                            let Some(chosen) = state.choose(0) else {
                                failed = true;
                                break;
                            };
                            scan.selected_choices += 1;
                            if chosen.ended {
                                scan.answer_return_endings += 1;
                            }
                        }
                    }
                    re_formats::ConversationCommandKind::Jump => {
                        failed = true;
                        break;
                    }
                },
                ConversationAdvance::Jump(_) => scan.jump_steps += 1,
                ConversationAdvance::Ended(_) => scan.end_steps += 1,
            }
        }
        if guard >= 512 && state.is_active() {
            scan.guard_failures += 1;
            failed = true;
        }
        if failed {
            scan.state_failures += 1;
            continue;
        }
        scan.states += 1;
        if state.is_ended() {
            scan.ended_states += 1;
        }
        scan.total_delay_ms += total_delay_ms;
        scan.max_state_steps = scan.max_state_steps.max(guard);
    }
    scan.package_cache_size = package_cache.len();
    Ok(scan)
}

pub(crate) fn load_cached_conversation_package<'a>(
    provider: &AssetProvider,
    voice_tables: &[VoiceResourceTableBinding],
    conversation_file: &str,
    cache: &'a mut BTreeMap<String, ConversationPackage>,
) -> Result<Option<&'a ConversationPackage>, DataError> {
    let key = conversation_file.to_ascii_lowercase();
    if !cache.contains_key(&key) {
        let Some(package) = load_conversation_package(provider, conversation_file, voice_tables)?
        else {
            return Ok(None);
        };
        cache.insert(key.clone(), package);
    }
    Ok(cache.get(&key))
}

pub(crate) const CONV_XFLAG_NO_AUTO_BEGIN: u32 = 0x0000_0001;

pub(crate) const CONV_XFLAG_NO_AUTO_END: u32 = 0x0000_0002;

pub(crate) const CONV_XFLAG_WANT_FEEDBACK: u32 = 0x0000_0004;

pub(crate) const CONV_XFLAG_ALLOW_ABORT: u32 = 0x0000_0008;

pub(crate) const CONV_XFLAG_NO_SKIP: u32 = 0x0000_0010;

pub(crate) const CONV_XFLAG_NO_TALK_LISTEN: u32 = 0x0000_0020;

pub(crate) const CONV_XFLAG_STOP_ACTORS: u32 = 0x0000_0100;

pub(crate) const CONV_XFLAG_NO_REMOVE_WEAPONS: u32 = 0x0000_0200;

pub(crate) const CONV_XFLAG_NO_RESTORE_WEAPONS: u32 = 0x0000_0400;

pub(crate) fn is_single_player_codex_path(path: &str) -> bool {
    let path = normalize_asset_path(path);
    path.starts_with("codex\\sp\\")
}

pub(crate) fn strip_java_comments_keep_strings(source: &str) -> String {
    #[derive(Clone, Copy)]
    enum State {
        Normal,
        LineComment,
        BlockComment,
        StringLiteral,
        CharLiteral,
    }

    let mut output = String::with_capacity(source.len());
    let mut state = State::Normal;
    let mut escaped = false;
    let chars = source.as_bytes();
    let mut index = 0usize;
    while index < chars.len() {
        let ch = chars[index] as char;
        let next = chars
            .get(index + 1)
            .copied()
            .map(char::from)
            .unwrap_or('\0');
        match state {
            State::Normal => {
                if ch == '/' && next == '/' {
                    output.push(' ');
                    output.push(' ');
                    index += 1;
                    state = State::LineComment;
                } else if ch == '/' && next == '*' {
                    output.push(' ');
                    output.push(' ');
                    index += 1;
                    state = State::BlockComment;
                } else if ch == '"' {
                    output.push(ch);
                    state = State::StringLiteral;
                    escaped = false;
                } else if ch == '\'' {
                    output.push(ch);
                    state = State::CharLiteral;
                    escaped = false;
                } else {
                    output.push(ch);
                }
            }
            State::LineComment => {
                output.push(if ch == '\n' { '\n' } else { ' ' });
                if ch == '\n' {
                    state = State::Normal;
                }
            }
            State::BlockComment => {
                if ch == '*' && next == '/' {
                    output.push(' ');
                    output.push(' ');
                    index += 1;
                    state = State::Normal;
                } else {
                    output.push(if ch == '\n' { '\n' } else { ' ' });
                }
            }
            State::StringLiteral => {
                output.push(ch);
                if !escaped && ch == '"' {
                    state = State::Normal;
                }
                escaped = !escaped && ch == '\\';
                if ch != '\\' {
                    escaped = false;
                }
            }
            State::CharLiteral => {
                output.push(ch);
                if !escaped && ch == '\'' {
                    state = State::Normal;
                }
                escaped = !escaped && ch == '\\';
                if ch != '\\' {
                    escaped = false;
                }
            }
        }
        index += 1;
    }
    output
}

pub(crate) fn collect_conversation_launches(
    source: &str,
    script_path: &str,
) -> Vec<ConversationRuntimeLaunch> {
    let teleports = collect_teleport_calls(source);
    let mut launches = Vec::new();
    let mut pos = 0usize;
    let mut call_index = 0u32;
    while let Some(found) = source[pos..].find("ExecuteConversation") {
        let call_pos = pos + found;
        if let Some(mut launch) =
            parse_execute_conversation_call(source, script_path, call_pos, call_index)
        {
            attach_nearest_teleport(&teleports, &mut launch);
            launches.push(launch);
            call_index += 1;
        }
        pos = call_pos + 1;
    }
    launches
}

pub(crate) fn collect_teleport_calls(source: &str) -> Vec<TeleportCallInfo> {
    let mut calls = Vec::new();
    let mut pos = 0usize;
    while let Some(found) = source[pos..].find("TeleportPartyToConversation") {
        let call_pos = pos + found;
        if let Some(call) = parse_teleport_call(source, call_pos) {
            calls.push(call);
        }
        pos = call_pos + 1;
    }
    calls
}

pub(crate) fn parse_teleport_call(source: &str, call_pos: usize) -> Option<TeleportCallInfo> {
    let open = source[call_pos..].find('(')? + call_pos;
    let close = find_matching_paren(source, open)?;
    let args = split_call_arguments(&source[open + 1..close]);
    if args.len() < 2 {
        return None;
    }
    let entrance_index = parse_u32_literal(args.last()?)?;
    Some(TeleportCallInfo {
        source_line: source_line_at(source, call_pos),
        entrance_index,
    })
}

pub(crate) fn parse_execute_conversation_call(
    source: &str,
    script_path: &str,
    call_pos: usize,
    source_call_index: u32,
) -> Option<ConversationRuntimeLaunch> {
    let open = source[call_pos..].find('(')? + call_pos;
    let close = find_matching_paren(source, open)?;
    let args = split_call_arguments(&source[open + 1..close]);
    let mut string_args = Vec::<(usize, String)>::new();
    for (index, arg) in args.iter().enumerate() {
        if let Some(text) = extract_quoted_string(arg) {
            string_args.push((index, text));
        }
    }
    if string_args.len() < 2 {
        return None;
    }

    let flag_arg_index = string_args[1].0 + 1;
    let flags_expression = args.get(flag_arg_index).cloned().unwrap_or_default();
    let execution_flags = parse_flag_expression(&flags_expression);
    Some(ConversationRuntimeLaunch {
        script_relative_path: script_path.to_owned(),
        script_class_name: file_stem(script_path),
        source_line: source_line_at(source, call_pos),
        source_call_index,
        conversation_name: string_args[0].1.clone(),
        conversation_file: with_extension(&string_args[1].1, ".nco"),
        has_flags_expression: !flags_expression.is_empty(),
        flags_expression,
        execution_flags,
        wants_feedback: has_conversation_flag(execution_flags, CONV_XFLAG_WANT_FEEDBACK),
        no_auto_begin: has_conversation_flag(execution_flags, CONV_XFLAG_NO_AUTO_BEGIN),
        no_auto_end: has_conversation_flag(execution_flags, CONV_XFLAG_NO_AUTO_END),
        no_restore_weapons: has_conversation_flag(execution_flags, CONV_XFLAG_NO_RESTORE_WEAPONS),
        has_teleport_entrance: false,
        teleport_entrance_index: 0,
        package_loaded: false,
        conversation_found: false,
    })
}

pub(crate) fn attach_nearest_teleport(
    teleports: &[TeleportCallInfo],
    launch: &mut ConversationRuntimeLaunch,
) {
    let mut nearest = None::<TeleportCallInfo>;
    for teleport in teleports {
        if teleport.source_line > launch.source_line {
            continue;
        }
        let distance = launch.source_line - teleport.source_line;
        if distance > 8 {
            continue;
        }
        if nearest.is_none_or(|item| teleport.source_line > item.source_line) {
            nearest = Some(*teleport);
        }
    }
    if let Some(nearest) = nearest {
        launch.has_teleport_entrance = true;
        launch.teleport_entrance_index = nearest.entrance_index;
    }
}

pub(crate) fn find_matching_paren(source: &str, open_paren: usize) -> Option<usize> {
    if source.as_bytes().get(open_paren).copied()? != b'(' {
        return None;
    }
    let mut depth = 1u32;
    let mut in_string = false;
    let mut in_char = false;
    let mut escaped = false;
    for (offset, ch) in source[open_paren + 1..].char_indices() {
        let index = open_paren + 1 + offset;
        if in_string {
            if !escaped && ch == '"' {
                in_string = false;
            }
            escaped = !escaped && ch == '\\';
            if ch != '\\' {
                escaped = false;
            }
            continue;
        }
        if in_char {
            if !escaped && ch == '\'' {
                in_char = false;
            }
            escaped = !escaped && ch == '\\';
            if ch != '\\' {
                escaped = false;
            }
            continue;
        }
        match ch {
            '"' => {
                in_string = true;
                escaped = false;
            }
            '\'' => {
                in_char = true;
                escaped = false;
            }
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(index);
                }
            }
            _ => {}
        }
    }
    None
}

pub(crate) fn split_call_arguments(arguments: &str) -> Vec<String> {
    let mut items = Vec::new();
    let mut begin = 0usize;
    let mut depth = 0u32;
    let mut in_string = false;
    let mut in_char = false;
    let mut escaped = false;
    let chars = arguments.char_indices().collect::<Vec<_>>();
    for cursor in 0..=chars.len() {
        let (index, ch) = if cursor < chars.len() {
            chars[cursor]
        } else {
            (arguments.len(), ',')
        };
        if in_string {
            if !escaped && ch == '"' {
                in_string = false;
            }
            escaped = !escaped && ch == '\\';
            if ch != '\\' {
                escaped = false;
            }
            continue;
        }
        if in_char {
            if !escaped && ch == '\'' {
                in_char = false;
            }
            escaped = !escaped && ch == '\\';
            if ch != '\\' {
                escaped = false;
            }
            continue;
        }
        match ch {
            '"' => {
                in_string = true;
                escaped = false;
            }
            '\'' => {
                in_char = true;
                escaped = false;
            }
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' if depth != 0 => depth -= 1,
            ',' if depth == 0 => {
                items.push(arguments[begin..index].trim().to_owned());
                begin = index + 1;
            }
            _ => {}
        }
    }
    items
}

pub(crate) fn extract_quoted_string(value: &str) -> Option<String> {
    let begin = value.find('"')?;
    let mut result = String::new();
    let mut escaped = false;
    for ch in value[begin + 1..].chars() {
        if !escaped && ch == '"' {
            return Some(result);
        }
        if escaped {
            result.push(ch);
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else {
            result.push(ch);
        }
    }
    None
}

pub(crate) fn parse_flag_expression(expression: &str) -> u32 {
    let mut flags = 0u32;
    let mut token = String::new();
    for ch in expression.chars().chain(std::iter::once(' ')) {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            token.push(ch);
            continue;
        }
        if token.is_empty() {
            continue;
        }
        let named = flag_value_for_name(&token);
        if named != 0 {
            flags |= named;
        } else if let Some(literal) = parse_u32_literal(&token) {
            flags |= literal;
        }
        token.clear();
    }
    flags
}

pub(crate) fn flag_value_for_name(name: &str) -> u32 {
    match name {
        "CONV_XFLAG_NOAUTOBEGIN" => CONV_XFLAG_NO_AUTO_BEGIN,
        "CONV_XFLAG_NOAUTOEND" => CONV_XFLAG_NO_AUTO_END,
        "CONV_XFLAG_WANTFEEDBACK" => CONV_XFLAG_WANT_FEEDBACK,
        "CONV_XFLAG_ALLOWABORT" => CONV_XFLAG_ALLOW_ABORT,
        "CONV_XFLAG_NOSKIP" => CONV_XFLAG_NO_SKIP,
        "CONV_XFLAG_NOTALKLISTEN" => CONV_XFLAG_NO_TALK_LISTEN,
        "CONV_XFLAG_STOPACTORS" => CONV_XFLAG_STOP_ACTORS,
        "CONV_XFLAG_NOREMOVEWEAPONS" => CONV_XFLAG_NO_REMOVE_WEAPONS,
        "CONV_XFLAG_NORESTOREWEAPONS" => CONV_XFLAG_NO_RESTORE_WEAPONS,
        _ => 0,
    }
}

pub(crate) fn has_conversation_flag(flags: u32, flag: u32) -> bool {
    flags & flag != 0
}

pub(crate) fn source_line_at(source: &str, offset: usize) -> u32 {
    source[..offset.min(source.len())]
        .bytes()
        .filter(|byte| *byte == b'\n')
        .count() as u32
        + 1
}

pub(crate) fn file_stem(path: &str) -> String {
    let slash = path.rfind(['\\', '/']);
    let begin = slash.map_or(0, |slash| slash + 1);
    without_extension(&path[begin..])
}

pub(crate) fn conversation_command_uses_voice(kind: re_formats::ConversationCommandKind) -> bool {
    matches!(
        kind,
        re_formats::ConversationCommandKind::Line
            | re_formats::ConversationCommandKind::AnswerGoto
            | re_formats::ConversationCommandKind::AnswerReturn
    )
}

pub(crate) fn conversation_command_targets_event(
    kind: re_formats::ConversationCommandKind,
) -> bool {
    matches!(
        kind,
        re_formats::ConversationCommandKind::AnswerGoto | re_formats::ConversationCommandKind::Jump
    )
}

pub(crate) fn find_voice_resource<'a>(
    voice_tables: &'a [VoiceResourceTableBinding],
    voice_key: &str,
) -> Option<&'a VoiceResourceEntryBinding> {
    let lowered = voice_key.to_ascii_lowercase();
    voice_tables
        .iter()
        .rev()
        .flat_map(|table| table.entries.iter().rev())
        .find(|entry| entry.key == lowered)
}

pub(crate) fn canonicalize_sound_name(name: &str) -> String {
    without_extension(name)
        .trim_end_matches('\0')
        .to_ascii_lowercase()
}

pub(crate) fn replace_extension(path: &str, extension: &str) -> String {
    let slash = path.rfind(['\\', '/']);
    let dot = path.rfind('.');
    if dot.is_none() || slash.is_some_and(|slash| dot.unwrap() < slash) {
        return format!("{path}{extension}");
    }
    format!("{}{}", &path[..dot.unwrap()], extension)
}

pub(crate) fn is_blank(value: &str) -> bool {
    value.chars().all(char::is_whitespace)
}
