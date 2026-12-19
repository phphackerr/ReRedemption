use crate::*;

impl WindowShell {
    pub(crate) fn start_camera_path(&mut self, request: CameraPathRequest) -> bool {
        let mut path_name = request.path_name.trim().replace('/', "\\");
        if !path_name.contains('\\') {
            path_name = format!("paths\\{path_name}");
        }
        if !path_name.to_ascii_lowercase().ends_with(".ncp") {
            path_name.push_str(".ncp");
        }
        let Ok(blob) = self.provider.open(&path_name, re_assets::AssetClass::Misc) else {
            self.console
                .runtime
                .print_error(format!("camera_path missing {path_name}"));
            return false;
        };
        let Ok(path) = re_game::parse_camera_path(&blob.bytes) else {
            self.console
                .runtime
                .print_error(format!("camera_path invalid {path_name}"));
            return false;
        };
        let distance = path.initial_distance();
        self.camera_path = Some(WindowActiveCameraPath {
            request,
            path,
            distance,
        });
        // A path takes over from a cutscene shot, at the usual field of view.
        self.release_cutscene_camera();
        // Taking the camera closes the status bar's panes along with hiding the bar.
        self.script_camera_owned = true;
        self.close_status_bar_panes();
        self.desktop_input.keys.clear();
        self.desktop_input.pointer.looking = false;
        self.touch_input.joystick_touch = None;
        self.touch_input.look_touch = None;
        self.touch_input.last_look_position = None;
        self.apply_camera_path_sample();
        true
    }

    pub(crate) fn apply_camera_path_sample(&mut self) {
        let Some(active) = self.camera_path.as_ref() else {
            return;
        };
        let Some(sample) = active.path.sample(active.distance) else {
            return;
        };
        let Some(forward) = re_scene::camera_transform_vector_for_orientation(
            sample.angles_degrees,
            [0.0, 1.0, 0.0],
        ) else {
            return;
        };
        let up = re_scene::camera_transform_vector_for_orientation(
            sample.angles_degrees,
            [0.0, 0.0, 1.0],
        )
        .and_then(|up| glam::Vec3::from_array(up).try_normalize());
        let forward = glam::Vec3::from_array(forward)
            .try_normalize()
            .unwrap_or(glam::Vec3::Y);
        let eye = glam::Vec3::from_array(sample.position);
        let distance = 100.0f32;
        let target = eye + forward * distance;
        let offset = eye - target;
        let horizontal = glam::Vec2::new(offset.x, offset.y).length().max(0.0001);
        if let Some(camera) = &mut self.camera {
            camera.target = target.to_array();
            camera.up_direction = up.map(|up| up.to_array());
            camera.yaw_radians = offset.y.atan2(offset.x);
            camera.pitch_radians = offset.z.atan2(horizontal);
            camera.distance = distance;
            camera.min_distance = camera.min_distance.min(distance);
            camera.max_distance = camera.max_distance.max(distance);
        }
    }

    pub(crate) fn advance_camera_path(&mut self, frame_seconds: f32) {
        let Some(active) = self.camera_path.as_mut() else {
            return;
        };
        let Some((distance, sample, completed)) =
            active
                .path
                .advance(active.distance, frame_seconds, active.request.speed)
        else {
            self.camera_path = None;
            return;
        };
        active.distance = distance;
        let request = active.request.clone();
        let forward = re_scene::camera_transform_vector_for_orientation(
            sample.angles_degrees,
            [0.0, 1.0, 0.0],
        )
        .and_then(|forward| glam::Vec3::from_array(forward).try_normalize());
        let up = re_scene::camera_transform_vector_for_orientation(
            sample.angles_degrees,
            [0.0, 0.0, 1.0],
        )
        .and_then(|up| glam::Vec3::from_array(up).try_normalize());
        if let (Some(camera), Some(forward)) = (&mut self.camera, forward) {
            let eye = glam::Vec3::from_array(sample.position);
            let distance = 100.0f32;
            let target = eye + forward * distance;
            let offset = eye - target;
            let horizontal = glam::Vec2::new(offset.x, offset.y).length().max(0.0001);
            camera.target = target.to_array();
            camera.up_direction = up.map(|up| up.to_array());
            camera.yaw_radians = offset.y.atan2(offset.x);
            camera.pitch_radians = offset.z.atan2(horizontal);
            camera.distance = distance;
            camera.min_distance = camera.min_distance.min(distance);
            camera.max_distance = camera.max_distance.max(distance);
        }
        if !completed {
            return;
        }
        self.camera_path = None;
        let effects = self
            .script_runtime
            .as_mut()
            .map(|runtime| {
                runtime.complete_camera_path(
                    request.source_session_index,
                    request.script_guid,
                    request.client_guid,
                )
            })
            .unwrap_or_default();
        self.apply_window_script_effects("script_camera_path_complete", effects);
    }

    pub(crate) fn skip_current_conversation(&mut self) {
        let Some(effects) = self
            .script_runtime
            .as_mut()
            .and_then(|runtime| runtime.skip_live_conversation(re_core::clock::now(), false))
        else {
            return;
        };
        self.apply_window_script_effects("conversation_skip", effects);
    }

    pub(crate) fn abort_current_conversation(&mut self) {
        let Some(effects) = self
            .script_runtime
            .as_mut()
            .and_then(|runtime| runtime.abort_live_conversation(false))
        else {
            return;
        };
        self.apply_window_script_effects("conversation_abort", effects);
    }

    pub(crate) fn activate_conversation_choice(&mut self, choice_index: usize) {
        let Some(choice_state) = self.conversation_choices.clone() else {
            return;
        };
        if choice_index >= choice_state.voice_keys.len() {
            return;
        }
        let Some(effects) = self.script_runtime.as_mut().and_then(|runtime| {
            runtime.choose_live_conversation(
                choice_state.script_guid,
                choice_state.starter_guid,
                choice_index,
                re_core::clock::now(),
            )
        }) else {
            return;
        };
        self.conversation_choices = None;
        self.apply_window_script_effects("conversation_choice", effects);
    }

    pub(crate) fn console_health(&mut self) {
        let player = self
            .player
            .as_ref()
            .map(|player| (player.health, player.max_health));
        match player {
            Some((health, max_health)) => self
                .console
                .runtime
                .print(format!("health player={health:.1}/{max_health:.1}")),
            None => self.console.runtime.print_error("player is not ready"),
        }
        let Some(script_runtime) = &self.script_runtime else {
            return;
        };
        for target in script_runtime
            .combat_targets(self.player_position_for_interaction().unwrap_or([0.0; 3]))
            .into_iter()
            .take(8)
        {
            self.console.runtime.print(format!(
                "health actor={} distance={:.1} value={:.1} flags=0x{:08x} thing={} index={}",
                target.actor_guid,
                target.distance,
                target.health,
                target.flags,
                target.thing_handle,
                target.thing_index,
            ));
        }
    }

    pub(crate) fn console_inventory(&mut self) {
        let Some(script_runtime) = &self.script_runtime else {
            self.console
                .runtime
                .print_error("script runtime is not ready");
            return;
        };
        let player_guid = script_runtime.current_player_guid();
        let Some(actor) = script_runtime.world_state.actor(player_guid) else {
            self.console
                .runtime
                .print_error("current player inventory is not ready");
            return;
        };
        if actor.inventory.is_empty() {
            self.console
                .runtime
                .print(format!("inventory actor={} empty", player_guid));
            return;
        }

        let lines = actor
            .inventory
            .iter()
            .map(|item_guid| {
                let flags = script_runtime
                    .world_state
                    .item_flags
                    .get(item_guid)
                    .copied()
                    .unwrap_or(0);
                let worn = flags & ITEM_FLAG_BEINGWORN != 0;
                let template = script_runtime
                    .world_state
                    .thing(*item_guid)
                    .and_then(|thing| thing.template_name)
                    .and_then(|handle| script_runtime.resolve_optional_string_handle(Some(handle)))
                    .unwrap_or_else(|| "none".to_owned());
                format!(
                    "inventory actor={} item={} template={} flags=0x{:08x} worn={}",
                    player_guid, item_guid, template, flags, worn
                )
            })
            .collect::<Vec<_>>();
        for line in lines {
            self.console.runtime.print(line);
        }
    }

    pub(crate) fn console_set_item_worn(&mut self, item_arg: Option<&str>, worn: bool) {
        let (item_guid, wearer_guid) = match self.resolve_console_player_item(item_arg) {
            Ok(value) => value,
            Err(error) => {
                self.console.runtime.print_error(error);
                return;
            }
        };
        let Some(script_runtime) = &mut self.script_runtime else {
            self.console
                .runtime
                .print_error("script runtime is not ready");
            return;
        };
        let effects = script_runtime.set_item_worn_state(item_guid, wearer_guid, worn);
        self.console.runtime.print(format!(
            "{} item={} wearer={}",
            if worn { "wear" } else { "unwear" },
            item_guid,
            wearer_guid,
        ));
        self.apply_window_script_effects(
            if worn {
                "script_item_wear"
            } else {
                "script_item_unwear"
            },
            effects,
        );
    }

    pub(crate) fn console_use_item(&mut self, item_arg: Option<&str>) {
        let (item_guid, user_guid) = match self.resolve_console_player_item(item_arg) {
            Ok(value) => value,
            Err(error) => {
                self.console.runtime.print_error(error);
                return;
            }
        };
        let Some(script_runtime) = &mut self.script_runtime else {
            self.console
                .runtime
                .print_error("script runtime is not ready");
            return;
        };
        let effects = script_runtime.use_item(item_guid, user_guid);
        self.console
            .runtime
            .print(format!("useitem item={} user={}", item_guid, user_guid));
        self.apply_window_script_effects("script_item_use", effects);
    }

    pub(crate) fn resolve_console_player_item(
        &self,
        item_arg: Option<&str>,
    ) -> std::result::Result<(i32, i32), String> {
        let Some(script_runtime) = &self.script_runtime else {
            return Err("script runtime is not ready".to_owned());
        };
        let player_guid = script_runtime.current_player_guid();
        let actor = script_runtime
            .world_state
            .actor(player_guid)
            .ok_or_else(|| "current player inventory is not ready".to_owned())?;
        let arg = item_arg.unwrap_or("first").trim();
        let item_guid = match arg {
            "" | "first" | "held" => actor
                .inventory
                .first()
                .copied()
                .ok_or_else(|| "inventory is empty".to_owned())?,
            "worn" => actor
                .inventory
                .iter()
                .copied()
                .find(|item_guid| {
                    script_runtime
                        .world_state
                        .item_flags
                        .get(item_guid)
                        .copied()
                        .unwrap_or(0)
                        & ITEM_FLAG_BEINGWORN
                        != 0
                })
                .ok_or_else(|| "no worn inventory item".to_owned())?,
            value => parse_console_i32(value, "item")?,
        };
        Ok((item_guid, player_guid))
    }

    pub(crate) fn console_print_script_sequence_events(&mut self, events: &[ScriptSequenceEvent]) {
        for event in events {
            match event {
                ScriptSequenceEvent::ConversationExecute {
                    script_guid,
                    conversation_name,
                    conversation_file,
                    flags,
                    starter_guid,
                    npc_guid,
                } => {
                    self.console.runtime.print(format!(
                        "script_conversation_execute script={} name={} file={} flags={} starter={} npc={}",
                        script_guid,
                        conversation_name.as_deref().unwrap_or("none"),
                        conversation_file.as_deref().unwrap_or("none"),
                        flags,
                        starter_guid,
                        npc_guid,
                    ));
                }
                ScriptSequenceEvent::ConversationChoices {
                    script_guid,
                    starter_guid,
                    voice_keys,
                } => {
                    self.console.runtime.print(format!(
                        "script_conversation_choices script={} starter={} count={} [{}]",
                        script_guid,
                        starter_guid,
                        voice_keys.len(),
                        voice_keys.join(", "),
                    ));
                }
                ScriptSequenceEvent::ConversationVoice {
                    voice_key,
                    volume_percent,
                    speaker_guid,
                    speaker_name,
                } => {
                    self.console.runtime.print(format!(
                        "script_conversation_voice voice={} volume={} speaker={} name={}",
                        voice_key, volume_percent, speaker_guid, speaker_name
                    ));
                }
                ScriptSequenceEvent::ConversationUiOpen => {
                    self.console.runtime.print("script_conversation_ui_open");
                }
                ScriptSequenceEvent::ConversationUiClose => {
                    self.console.runtime.print("script_conversation_ui_close");
                }
                ScriptSequenceEvent::ConversationActorMotion {
                    actor_guid,
                    motion_mode,
                } => {
                    self.console.runtime.print(format!(
                        "script_conversation_actor_motion actor={} mode={}",
                        actor_guid, motion_mode
                    ));
                }
                ScriptSequenceEvent::ConversationClear => {}
                ScriptSequenceEvent::ConversationAutoEnd {
                    script_guid,
                    starter_guid,
                    invocations,
                } => {
                    self.console.runtime.print(format!(
                        "script_conversation_auto_end script={} starter={} invocations={}",
                        script_guid, starter_guid, invocations,
                    ));
                }
                ScriptSequenceEvent::ActorKilled {
                    actor_guid,
                    killer_guid,
                    invocations,
                } => {
                    self.console.runtime.print(format!(
                        "script_actor_killed actor={} killer={} invocations={}",
                        actor_guid, killer_guid, invocations,
                    ));
                }
                ScriptSequenceEvent::ActorDamaged {
                    actor_guid,
                    damager_guid,
                    damage_bits,
                    damage_type,
                    invocations,
                } => {
                    self.console.runtime.print(format!(
                        "script_actor_damaged actor={} damager={} damage={:.1} type={} invocations={}",
                        actor_guid,
                        damager_guid,
                        f32::from_bits(*damage_bits),
                        damage_type,
                        invocations,
                    ));
                }
                ScriptSequenceEvent::ActorSoaked {
                    actor_guid,
                    cause_guid,
                    damage_bits,
                    damage_type,
                    soak_bits,
                    invocations,
                } => {
                    self.console.runtime.print(format!(
                        "script_actor_soaked actor={} cause={} damage={:.1} type={} soak={:.1} invocations={}",
                        actor_guid,
                        cause_guid,
                        f32::from_bits(*damage_bits),
                        damage_type,
                        f32::from_bits(*soak_bits),
                        invocations,
                    ));
                }
                ScriptSequenceEvent::ActorHit {
                    damager_guid,
                    damaged_guid,
                    damage_bits,
                    invocations,
                } => {
                    self.console.runtime.print(format!(
                        "script_actor_hit damager={} damaged={} damage={:.1} invocations={}",
                        damager_guid,
                        damaged_guid,
                        f32::from_bits(*damage_bits),
                        invocations,
                    ));
                }
                ScriptSequenceEvent::ActorUnstill {
                    actor_guid,
                    invocations,
                } => {
                    self.console.runtime.print(format!(
                        "script_actor_unstill actor={} invocations={}",
                        actor_guid, invocations,
                    ));
                }
                ScriptSequenceEvent::ActorStill {
                    actor_guid,
                    invocations,
                } => {
                    self.console.runtime.print(format!(
                        "script_actor_still actor={} invocations={}",
                        actor_guid, invocations,
                    ));
                }
                ScriptSequenceEvent::ActorAwakened {
                    actor_guid,
                    awakener_guid,
                    invocations,
                } => {
                    self.console.runtime.print(format!(
                        "script_actor_awakened actor={} awakener={} invocations={}",
                        actor_guid, awakener_guid, invocations,
                    ));
                }
                ScriptSequenceEvent::ExitStateChanged { invocations } => {
                    self.console.runtime.print(format!(
                        "script_exit_state_changed invocations={}",
                        invocations,
                    ));
                }
                ScriptSequenceEvent::ThingCreated {
                    thing_guid,
                    invocations,
                } => {
                    self.console.runtime.print(format!(
                        "script_thing_created thing={} invocations={}",
                        thing_guid, invocations,
                    ));
                }
                ScriptSequenceEvent::ThingDestroyed {
                    thing_guid,
                    destroyer_guid,
                    invocations,
                } => {
                    self.console.runtime.print(format!(
                        "script_thing_destroyed thing={} destroyer={} invocations={}",
                        thing_guid, destroyer_guid, invocations,
                    ));
                }
                ScriptSequenceEvent::ItemPickedUp {
                    item_guid,
                    picker_guid,
                    accepted,
                    invocations,
                } => {
                    self.console.runtime.print(format!(
                        "script_item_pickup item={} picker={} accepted={} invocations={}",
                        item_guid, picker_guid, accepted, invocations,
                    ));
                }
                ScriptSequenceEvent::ItemWorn {
                    item_guid,
                    wearer_guid,
                    invocations,
                } => {
                    self.console.runtime.print(format!(
                        "script_item_worn item={} wearer={} invocations={}",
                        item_guid, wearer_guid, invocations,
                    ));
                }
                ScriptSequenceEvent::ItemUnworn {
                    item_guid,
                    wearer_guid,
                    accepted,
                    invocations,
                } => {
                    self.console.runtime.print(format!(
                        "script_item_unworn item={} wearer={} accepted={} invocations={}",
                        item_guid, wearer_guid, accepted, invocations,
                    ));
                }
                ScriptSequenceEvent::ItemUsed {
                    item_guid,
                    user_guid,
                    accepted,
                    invocations,
                } => {
                    self.console.runtime.print(format!(
                        "script_item_used item={} user={} accepted={} invocations={}",
                        item_guid, user_guid, accepted, invocations,
                    ));
                }
                ScriptSequenceEvent::ItemCanUse {
                    item_guid,
                    user_guid,
                    accepted,
                    invocations,
                } => {
                    self.console.runtime.print(format!(
                        "script_item_canuse item={} user={} accepted={} invocations={}",
                        item_guid, user_guid, accepted, invocations,
                    ));
                }
                ScriptSequenceEvent::ActorItemWorn {
                    actor_guid,
                    item_guid,
                    invocations,
                } => {
                    self.console.runtime.print(format!(
                        "script_actor_item_worn actor={} item={} invocations={}",
                        actor_guid, item_guid, invocations,
                    ));
                }
                ScriptSequenceEvent::ActorItemUnworn {
                    actor_guid,
                    item_guid,
                    accepted,
                    invocations,
                } => {
                    self.console.runtime.print(format!(
                        "script_actor_item_unworn actor={} item={} accepted={} invocations={}",
                        actor_guid, item_guid, accepted, invocations,
                    ));
                }
                ScriptSequenceEvent::ActorItemCanUse {
                    actor_guid,
                    item_guid,
                    accepted,
                    invocations,
                } => {
                    self.console.runtime.print(format!(
                        "script_actor_item_canuse actor={} item={} accepted={} invocations={}",
                        actor_guid, item_guid, accepted, invocations,
                    ));
                }
                ScriptSequenceEvent::ThingTriggered {
                    thing_guid,
                    triggerer_guid,
                    trigger_id,
                    params,
                    invocations,
                } => {
                    self.console.runtime.print(format!(
                        "script_thing_triggered thing={} triggerer={} trigger_id={} p0={} p1={} p2={} p3={} invocations={}",
                        thing_guid,
                        triggerer_guid,
                        trigger_id,
                        f32::from_bits(params[0]),
                        f32::from_bits(params[1]),
                        f32::from_bits(params[2]),
                        f32::from_bits(params[3]),
                        invocations,
                    ));
                }
                ScriptSequenceEvent::WeaponHit {
                    class_name,
                    damager_guid,
                    damaged_guid,
                    damage_bits,
                    invocations,
                } => {
                    self.console.runtime.print(format!(
                        "script_weapon_hit class={} damager={} damaged={} damage={:.1} invocations={}",
                        class_name,
                        damager_guid,
                        damaged_guid,
                        f32::from_bits(*damage_bits),
                        invocations,
                    ));
                }
                ScriptSequenceEvent::ActorEffectStarted {
                    class_name,
                    actor_guid,
                    effect_guid,
                    creator_guid,
                    duration,
                } => {
                    self.console.runtime.print(format!(
                        "script_effect_started class={} actor={} effect_guid={} creator={} duration={}",
                        class_name, actor_guid, effect_guid, creator_guid, duration,
                    ));
                }
                ScriptSequenceEvent::ActorEffectEnded {
                    class_name,
                    actor_guid,
                    effect_guid,
                    creator_guid,
                    reason,
                } => {
                    self.console.runtime.print(format!(
                        "script_effect_ended class={} actor={} effect_guid={} creator={} reason={}",
                        class_name, actor_guid, effect_guid, creator_guid, reason,
                    ));
                }
                ScriptSequenceEvent::CameraPathStarted {
                    client_guid,
                    script_guid,
                    path_name,
                    speed_bits,
                    ..
                } => {
                    self.console.runtime.print(format!(
                        "script_camera_path_started script={} client={} path={} speed={:.3}",
                        script_guid,
                        client_guid,
                        path_name.as_deref().unwrap_or("none"),
                        f32::from_bits(*speed_bits),
                    ));
                }
                ScriptSequenceEvent::CameraPathEnded {
                    script_guid,
                    client_guid,
                    invocations,
                } => {
                    self.console.runtime.print(format!(
                        "script_camera_path_ended script={} client={} invocations={}",
                        script_guid, client_guid, invocations,
                    ));
                }
                ScriptSequenceEvent::CameraReleased { client_guid } => {
                    self.console
                        .runtime
                        .print(format!("script_camera_released client={}", client_guid,));
                }
                ScriptSequenceEvent::CameraCutsceneSetup {
                    client_guid,
                    target0_guid,
                    target1_guid,
                } => {
                    self.console.runtime.print(format!(
                        "script_camera_cutscene client={client_guid} first={target0_guid} second={target1_guid}"
                    ));
                }
                ScriptSequenceEvent::CameraShotSet {
                    client_guid,
                    shot,
                    angle,
                    distance,
                    side,
                    lerp_ms,
                } => {
                    self.console.runtime.print(format!(
                        "script_camera_shot client={client_guid} shot={shot} angle={angle} distance={distance} side={side} lerp_ms={lerp_ms}"
                    ));
                }
                ScriptSequenceEvent::Text {
                    script_guid,
                    owner_guid,
                    thing_guid,
                    text_name,
                } => {
                    self.console.runtime.print(format!(
                        "script_text script={} owner={} thing={} text={}",
                        script_guid,
                        owner_guid,
                        thing_guid,
                        text_name.as_deref().unwrap_or("none"),
                    ));
                }
                ScriptSequenceEvent::BuySellExecute {
                    source_session_index,
                    script_guid,
                    thing_guid,
                    shopper_guid,
                    flags,
                } => {
                    self.console.runtime.print(format!(
                        "script_buysell_execute session={} script={} thing={} shopper={} flags={}",
                        source_session_index, script_guid, thing_guid, shopper_guid, flags,
                    ));
                }
                ScriptSequenceEvent::BuySellAdd {
                    script_guid,
                    filename,
                    thing_guid,
                    description_id,
                    flags,
                    buy_rate_bits,
                    sell_rate_bits,
                    sell_flags,
                } => {
                    self.console.runtime.print(format!(
                        "script_buysell_add script={} file={} thing={} desc={} flags={} buy_rate={} sell_rate={} sell_flags={}",
                        script_guid,
                        filename.as_deref().unwrap_or("none"),
                        thing_guid,
                        description_id.as_deref().unwrap_or("none"),
                        flags,
                        f32::from_bits(*buy_rate_bits),
                        f32::from_bits(*sell_rate_bits),
                        sell_flags,
                    ));
                }
                ScriptSequenceEvent::BuySellBegin { script_guid, flags } => {
                    self.console.runtime.print(format!(
                        "script_buysell_begin script={} flags={}",
                        script_guid, flags,
                    ));
                }
                ScriptSequenceEvent::BuySellEnd { script_guid, flags } => {
                    self.console.runtime.print(format!(
                        "script_buysell_end script={} flags={}",
                        script_guid, flags,
                    ));
                }
                ScriptSequenceEvent::BuySellClosed {
                    script_guid,
                    aborted,
                    feedback_requested,
                    invocations,
                } => {
                    self.console.runtime.print(format!(
                        "script_buysell_closed script={} aborted={} feedback={} invocations={}",
                        script_guid, aborted, feedback_requested, invocations,
                    ));
                }
                ScriptSequenceEvent::ReadText {
                    owner_guid,
                    thing_guid,
                    text,
                } => {
                    self.console.runtime.print(format!(
                        "script_read_text owner={} thing={} text={} title={}",
                        owner_guid, thing_guid, text.key, text.title,
                    ));
                }
                ScriptSequenceEvent::ItemUseFoley { actor_guid } => {
                    self.console
                        .runtime
                        .print(format!("script_item_use_foley actor={actor_guid}"));
                }
                ScriptSequenceEvent::ThingFoley { thing_guid, mode } => {
                    self.console.runtime.print(format!(
                        "script_thing_foley thing={} mode=0x{:x}",
                        thing_guid, mode,
                    ));
                }
                ScriptSequenceEvent::SoundCreateAtThing {
                    sound_guid,
                    name,
                    min_dist_bits,
                    max_dist_bits,
                    volume,
                    flags,
                    thing_guid,
                } => {
                    self.console.runtime.print(format!(
                        "script_sound_create_at_thing sound={} thing={} name={} min={} max={} volume={} flags=0x{:x}",
                        sound_guid,
                        thing_guid,
                        name.as_deref().unwrap_or("none"),
                        f32::from_bits(*min_dist_bits),
                        f32::from_bits(*max_dist_bits),
                        volume,
                        flags,
                    ));
                }
                ScriptSequenceEvent::SoundCreateLocal {
                    sound_guid,
                    name,
                    volume,
                    pan,
                    flags,
                    client_guid,
                } => {
                    self.console.runtime.print(format!(
                        "script_sound_create_local sound={} client={} name={} volume={} pan={} flags=0x{:x}",
                        sound_guid,
                        client_guid,
                        name.as_deref().unwrap_or("none"),
                        volume,
                        pan,
                        flags,
                    ));
                }
                ScriptSequenceEvent::SoundCreateAtPos {
                    sound_guid,
                    name,
                    min_dist_bits,
                    max_dist_bits,
                    volume,
                    pan,
                    flags,
                    position_bits,
                } => {
                    self.console.runtime.print(format!(
                        "script_sound_create_at_pos sound={} name={} pos={:.1},{:.1},{:.1} min={} max={} volume={} pan={} flags=0x{:x}",
                        sound_guid,
                        name.as_deref().unwrap_or("none"),
                        f32::from_bits(position_bits[0]),
                        f32::from_bits(position_bits[1]),
                        f32::from_bits(position_bits[2]),
                        f32::from_bits(*min_dist_bits),
                        f32::from_bits(*max_dist_bits),
                        volume,
                        pan,
                        flags,
                    ));
                }
                ScriptSequenceEvent::SoundPlayVoice {
                    source_guid,
                    voice_id,
                    volume,
                } => {
                    self.console.runtime.print(format!(
                        "script_sound_play_voice source={} voice={} volume={}",
                        source_guid,
                        voice_id.as_deref().unwrap_or("none"),
                        volume,
                    ));
                }
                ScriptSequenceEvent::SoundStop { sound_guid } => {
                    self.console
                        .runtime
                        .print(format!("script_sound_stop sound={sound_guid}"));
                }
                ScriptSequenceEvent::SoundStartMusic { name, volume } => {
                    self.console.runtime.print(format!(
                        "script_music_start name={} volume={}",
                        name.as_deref().unwrap_or("none"),
                        volume,
                    ));
                }
                ScriptSequenceEvent::SoundStopMusic => {
                    self.console.runtime.print("script_music_stop");
                }
                ScriptSequenceEvent::SoundSetMusicVolume { volume } => {
                    self.console
                        .runtime
                        .print(format!("script_music_volume volume={volume}"));
                }
                ScriptSequenceEvent::SoundStartAmbient { name, volume } => {
                    self.console.runtime.print(format!(
                        "script_ambient_start name={} volume={}",
                        name.as_deref().unwrap_or("none"),
                        volume,
                    ));
                }
                ScriptSequenceEvent::SoundStopAmbient => {
                    self.console.runtime.print("script_ambient_stop");
                }
                ScriptSequenceEvent::SoundSetAmbientVolume { volume } => {
                    self.console
                        .runtime
                        .print(format!("script_ambient_volume volume={volume}"));
                }
                ScriptSequenceEvent::ConsolePrint {
                    operation,
                    argument,
                    localized,
                    message,
                    color,
                    ..
                } => {
                    if matches!(operation, re_game::ConsoleOperation::Clear) {
                        self.console.runtime.clear();
                        self.console.scroll = 0;
                        continue;
                    }
                    if let Some(message) = message.as_deref() {
                        if matches!(operation, re_game::ConsoleOperation::Execute) {
                            if !self.console.in_script_command {
                                self.console.in_script_command = true;
                                self.execute_window_console_line(message);
                                self.console.in_script_command = false;
                            }
                            continue;
                        }
                        if matches!(operation, re_game::ConsoleOperation::QuestsChanged)
                            && !self.quest_open
                        {
                            self.quest_flash_started_at = Some(Instant::now());
                        }
                        let text = if *localized {
                            localized_ui_string(&self.localized_strings, message)
                        } else {
                            message.to_owned()
                        };
                        let text = if let Some(arg) = argument {
                            text.replacen("%s", arg, 1)
                        } else {
                            text
                        };
                        self.console.runtime.print(&text);
                        self.push_status_message(&text, (*color as u32).wrapping_add(0xff00_0000));
                    }
                }
                ScriptSequenceEvent::PartyTeleport {
                    kind,
                    actor_guid,
                    entrance_num,
                } => {
                    self.console.runtime.print(format!(
                        "script_party_teleport kind={kind:?} actor={actor_guid} entrance={entrance_num}"
                    ));
                }
                ScriptSequenceEvent::TeleporterActivate {
                    teleporter_guid,
                    destination_guid,
                    destination_location,
                    direction,
                    player_guid,
                } => {
                    self.console.runtime.print(format!(
                        "script_teleporter_activate teleporter={} destination={} location={} direction={} player={}",
                        teleporter_guid,
                        destination_guid,
                        destination_location,
                        *direction as u8,
                        player_guid,
                    ));
                }
                ScriptSequenceEvent::ChangeScene { location, scene } => {
                    self.console.runtime.print(format!(
                        "script_scene_change location={} scene={}",
                        location.as_deref().unwrap_or("none"),
                        scene.as_deref().unwrap_or("none")
                    ));
                }
                ScriptSequenceEvent::Vault { client_guid } => {
                    self.console
                        .runtime
                        .print(format!("script_vault client={client_guid}"));
                }
                ScriptSequenceEvent::ChangeChronicle { .. }
                | ScriptSequenceEvent::TakeExit { .. }
                | ScriptSequenceEvent::Jump { .. }
                | ScriptSequenceEvent::Advance { .. }
                | ScriptSequenceEvent::SaveGame => {}
            }
        }
    }

    pub(crate) fn apply_window_script_effects(&mut self, label: &str, effects: ScriptEffects) {
        if effects.new_world_commands == 0
            && effects.render_updates.is_empty()
            && effects.sequence_events.is_empty()
        {
            return;
        }
        if let Some(script_runtime) = &mut self.script_runtime {
            let collision = self.player.as_ref().map(|player| &player.collision);
            let moved_near = script_runtime.resolve_pending_move_near(collision);
            if moved_near != 0 {
                self.console
                    .runtime
                    .print(format!("{label} move_near={moved_near}"));
            }
        }
        let moved_drawables = self.apply_script_render_updates(&effects.render_updates);
        if moved_drawables != 0 || effects.new_world_commands != 0 {
            self.console.runtime.print(format!(
                "{label} new_commands={} render_updates={} moved_drawables={}",
                effects.new_world_commands,
                effects.render_updates.len(),
                moved_drawables,
            ));
        }
        self.console_print_script_sequence_events(&effects.sequence_events);
        self.apply_script_sequence_events(&effects.sequence_events);
        if effects.new_world_commands != 0
            && let Some(script_runtime) = &self.script_runtime
        {
            self.sequence_exit_state
                .apply_script_runtime(script_runtime);
        }
        self.emit_pending_console_output();
    }

    pub(crate) fn run_end_scene_callbacks(&mut self, exit_num: i32) {
        let Some(script_runtime) = &mut self.script_runtime else {
            return;
        };
        let effects = script_runtime.end_scene(exit_num);
        if effects.new_world_commands == 0
            && effects.render_updates.is_empty()
            && effects.sequence_events.is_empty()
        {
            return;
        }
        let moved_drawables = self.apply_script_render_updates(&effects.render_updates);
        self.console.runtime.print(format!(
            "script_end_scene exit={} new_commands={} render_updates={} moved_drawables={}",
            exit_num,
            effects.new_world_commands,
            effects.render_updates.len(),
            moved_drawables,
        ));
        self.console_print_script_sequence_events(&effects.sequence_events);
        self.apply_local_script_sequence_event_effects(&effects.sequence_events);
        if effects.new_world_commands != 0
            && let Some(script_runtime) = &self.script_runtime
        {
            self.sequence_exit_state
                .apply_script_runtime(script_runtime);
        }
        self.emit_pending_console_output();
    }

    pub(crate) fn apply_script_sequence_events(&mut self, events: &[ScriptSequenceEvent]) {
        self.apply_local_script_sequence_event_effects(events);
        for event in events.iter().rev() {
            match self.window_request_for_script_sequence_event(event) {
                Ok(Some((request, message))) => {
                    if let ScriptSequenceEvent::TeleporterActivate {
                        destination_guid,
                        destination_location,
                        direction,
                        player_guid,
                        ..
                    } = *event
                    {
                        self.pending_teleporter_arrival = Some(WindowPendingTeleporterArrival {
                            destination_guid,
                            destination_location,
                            direction,
                            player_guid,
                        });
                    }
                    self.console.runtime.print(message);
                    self.console_load_request_with_end_scene(
                        request,
                        script_sequence_end_scene_exit_num(event),
                    );
                    return;
                }
                Ok(None) => {}
                Err(error) => {
                    self.console
                        .runtime
                        .print_error(format!("script transition unresolved: {error:#}"));
                    return;
                }
            }
        }
    }

    pub(crate) fn apply_local_script_sequence_event_effects(
        &mut self,
        events: &[ScriptSequenceEvent],
    ) {
        let mut handled_killed_actors = BTreeSet::new();
        for event in events {
            if let ScriptSequenceEvent::CameraPathStarted {
                source_session_index,
                client_guid,
                script_guid,
                path_name: Some(path_name),
                speed_bits,
            } = event
            {
                let _ = self.start_camera_path(CameraPathRequest {
                    source_session_index: *source_session_index,
                    client_guid: *client_guid,
                    script_guid: *script_guid,
                    path_name: path_name.clone(),
                    speed: f32::from_bits(*speed_bits),
                });
            }
            if let ScriptSequenceEvent::CameraCutsceneSetup {
                target0_guid,
                target1_guid,
                ..
            } = event
            {
                self.setup_cutscene_camera(*target0_guid, *target1_guid);
            }
            if let ScriptSequenceEvent::CameraShotSet {
                shot,
                angle,
                distance,
                side,
                lerp_ms,
                ..
            } = event
            {
                self.set_cutscene_camera_shot(*shot, *angle, *distance, *side != 0, *lerp_ms);
            }
            if let ScriptSequenceEvent::CameraReleased { .. } = event {
                self.release_cutscene_camera();
                self.script_camera_owned = false;
                self.camera_path = None;
                // Releasing the camera returns it behind the player at the default pitch and
                // distance, wherever the script left it.
                if let Some(camera) = &mut self.camera {
                    place_camera_behind_player(
                        camera,
                        self.player.as_ref(),
                        PLAYER_CAMERA_RELEASE_DISTANCE,
                    );
                }
            }
            if let ScriptSequenceEvent::Advance { player_guid } = event {
                let should_open = self
                    .script_runtime
                    .as_mut()
                    .is_some_and(|runtime| runtime.prepare_sequence_advancement(*player_guid));
                if should_open {
                    self.advancement = self
                        .script_runtime
                        .as_ref()
                        .and_then(|runtime| runtime.advancement_snapshot(*player_guid))
                        .map(WindowAdvancementState::new);
                    if let Some(script_runtime) = &self.script_runtime {
                        self.sequence_exit_state
                            .apply_script_runtime(script_runtime);
                    }
                    self.desktop_input.keys.clear();
                    self.desktop_input.pointer.looking = false;
                    self.touch_input.joystick_touch = None;
                    self.touch_input.look_touch = None;
                    self.touch_input.last_look_position = None;
                }
            }
            if let ScriptSequenceEvent::Vault { .. } = event {
                self.open_vault();
            }
            if let ScriptSequenceEvent::SaveGame = event {
                self.open_frontend(WindowFrontendMenu::Save);
                self.desktop_input.keys.clear();
                self.desktop_input.pointer.looking = false;
            }
            if let ScriptSequenceEvent::ConversationUiOpen = event {
                self.conversation_ui_open = true;
                self.conversation_subtitles.clear();
                // A conversation hides the status bar and closes its panes, and the player
                // stands and waits for it to end.
                self.close_status_bar_panes();
                self.desktop_input.keys.clear();
                self.desktop_input.pointer.looking = false;
                self.touch_input.joystick_touch = None;
                self.touch_input.look_touch = None;
                self.touch_input.last_look_position = None;
                self.game_control = WindowControlState::default();
            }
            if let ScriptSequenceEvent::ConversationUiClose = event {
                self.conversation_ui_open = false;
                self.conversation_choices = None;
                self.conversation_subtitles.clear();
                if let Some(previous) = self.conversation_lipsync.take()
                    && let Some(scene_renderer) = self.scene_renderer.as_mut()
                    && previous.speaker_guid > 0
                {
                    scene_renderer
                        .set_model_lipsync_for_thing_guid(previous.speaker_guid as u32, None);
                }
                if let Some(audio) = &mut self.audio {
                    audio.stop_conversation_voice();
                }
            }
            if let ScriptSequenceEvent::ConversationActorMotion {
                actor_guid,
                motion_mode,
            } = event
            {
                self.apply_actor_motion_updates(&[ActorMotionUpdate {
                    actor_guid: *actor_guid,
                    motion_mode: *motion_mode,
                    speed: 1.0,
                }]);
            }
            if let ScriptSequenceEvent::ConversationVoice {
                voice_key,
                volume_percent,
                speaker_guid,
                speaker_name,
            } = event
            {
                let key = voice_key.to_ascii_lowercase();

                if let Some(previous) = self.conversation_lipsync.take()
                    && let Some(scene_renderer) = self.scene_renderer.as_mut()
                    && previous.speaker_guid > 0
                {
                    scene_renderer
                        .set_model_lipsync_for_thing_guid(previous.speaker_guid as u32, None);
                }
                self.conversation_lipsync = self
                    .voice_lipsync_catalog
                    .get(&key)
                    .filter(|timeline| timeline.len() >= 2 && *speaker_guid > 0)
                    .map(|timeline| WindowConversationLipsyncState {
                        speaker_guid: *speaker_guid,
                        shape_timeline: timeline.clone(),
                    });
                let voiced = if let Some(audio_name) = self.voice_catalog.get(&key)
                    && let Some(audio) = &mut self.audio
                {
                    match audio.play_conversation_voice(
                        &self.provider,
                        audio_name,
                        (*volume_percent).clamp(0, 100) as f32 * 0.01,
                    ) {
                        Ok(()) => true,
                        Err(error) => {
                            eprintln!(
                                "audio_conversation_voice failed voice={voice_key} sound={audio_name}: {error:#}"
                            );
                            false
                        }
                    }
                } else {
                    false
                };
                if !voiced || self.options.checked("opgpsubtitling") {
                    self.add_conversation_subtitle(speaker_name, &key);
                }
            }
            if let ScriptSequenceEvent::ConversationClear = event {
                if let Some(previous) = self.conversation_lipsync.take()
                    && let Some(scene_renderer) = self.scene_renderer.as_mut()
                    && previous.speaker_guid > 0
                {
                    scene_renderer
                        .set_model_lipsync_for_thing_guid(previous.speaker_guid as u32, None);
                }
                if let Some(audio) = &mut self.audio {
                    audio.stop_conversation_voice();
                }
            }
            if let ScriptSequenceEvent::ConversationChoices {
                script_guid,
                starter_guid,
                voice_keys,
            } = event
            {
                self.conversation_choices = Some(WindowConversationChoiceState {
                    script_guid: *script_guid,
                    starter_guid: *starter_guid,
                    voice_keys: voice_keys.clone(),
                });
                self.desktop_input.keys.clear();
                self.desktop_input.pointer.looking = false;
            }
            if let ScriptSequenceEvent::ConversationAutoEnd { .. } = event {
                self.conversation_choices = None;
                self.conversation_subtitles.clear();
                if let Some(previous) = self.conversation_lipsync.take()
                    && let Some(scene_renderer) = self.scene_renderer.as_mut()
                    && previous.speaker_guid > 0
                {
                    scene_renderer
                        .set_model_lipsync_for_thing_guid(previous.speaker_guid as u32, None);
                }
                if let Some(audio) = &mut self.audio {
                    audio.stop_conversation_voice();
                }
            }
            if let ScriptSequenceEvent::BuySellExecute {
                source_session_index,
                ..
            } = *event
                && self.buy_sell.is_none()
                && self
                    .script_runtime
                    .as_ref()
                    .and_then(|runtime| {
                        runtime.active_buy_sell_view(source_session_index, BuySellMode::Buy)
                    })
                    .is_some()
            {
                self.buy_sell = Some(WindowBuySellState {
                    source_session_index,
                    mode: BuySellMode::Buy,
                    scroll_offset: 0,
                });
                self.desktop_input.keys.clear();
                self.desktop_input.pointer.looking = false;
                self.touch_input.joystick_touch = None;
                self.touch_input.look_touch = None;
                self.touch_input.last_look_position = None;
            }
            if let ScriptSequenceEvent::BuySellClosed { .. } = *event {
                self.buy_sell = None;
            }
            if let ScriptSequenceEvent::ItemUseFoley { actor_guid } = *event {
                let _ = self.consume_thing_foley_rng(actor_guid, ITEM_USE_FOLEY_MODE);
            }
            if let ScriptSequenceEvent::ThingFoley { thing_guid, mode } = *event
                && let Some(mode_name) = thing_foley_mode_name(mode)
            {
                let _ = self.consume_thing_foley_rng(thing_guid, mode_name);
            }
            if let ScriptSequenceEvent::SoundCreateAtThing {
                sound_guid,
                name: Some(name),
                min_dist_bits,
                max_dist_bits,
                volume,
                flags,
                thing_guid,
                ..
            } = event
            {
                let volume = (*volume).clamp(0, 100) as f32 * 0.01;
                let source_position = self
                    .script_runtime
                    .as_ref()
                    .and_then(|runtime| runtime.thing_position(*thing_guid));
                let listener = self
                    .camera
                    .as_ref()
                    .map(|camera| (camera.eye_position(), camera.forward_direction()));
                if let (
                    Some(audio),
                    Some(source_position),
                    Some((listener_position, listener_forward)),
                ) = (&mut self.audio, source_position, listener)
                {
                    if let Err(error) = audio.play_managed_spatial_asset(
                        &self.provider,
                        *sound_guid,
                        name,
                        SpatialAudioSource::Thing(*thing_guid),
                        source_position,
                        listener_position,
                        listener_forward,
                        f32::from_bits(*min_dist_bits),
                        f32::from_bits(*max_dist_bits),
                        volume,
                        *flags,
                    ) {
                        eprintln!(
                            "audio_sound failed guid={} thing={} sound={}: {error:#}",
                            sound_guid, thing_guid, name
                        );
                    }
                } else if let Some(audio) = &mut self.audio
                    && let Err(error) = audio.play_managed_asset(
                        &self.provider,
                        *sound_guid,
                        name,
                        re_assets::AssetClass::Sound,
                        volume,
                        *flags,
                        None,
                    )
                {
                    eprintln!(
                        "audio_sound failed guid={} thing={} sound={}: {error:#}",
                        sound_guid, thing_guid, name
                    );
                }
            }
            if let ScriptSequenceEvent::SoundCreateLocal {
                sound_guid,
                name: Some(name),
                volume,
                pan,
                flags,
                ..
            } = event
            {
                let volume = (*volume).clamp(0, 100) as f32 * 0.01;
                if let Some(audio) = &mut self.audio
                    && let Err(error) = audio.play_managed_asset(
                        &self.provider,
                        *sound_guid,
                        name,
                        re_assets::AssetClass::Sound,
                        volume,
                        *flags,
                        Some(*pan),
                    )
                {
                    eprintln!(
                        "audio_local failed guid={} sound={}: {error:#}",
                        sound_guid, name
                    );
                }
            }
            if let ScriptSequenceEvent::SoundCreateAtPos {
                sound_guid,
                name: Some(name),
                min_dist_bits,
                max_dist_bits,
                volume,
                flags,
                position_bits,
                ..
            } = event
            {
                let emitter_position = position_bits.map(f32::from_bits);
                let volume = (*volume).clamp(0, 100) as f32 * 0.01;
                if let (Some(audio), Some(camera)) = (&mut self.audio, self.camera.as_ref())
                    && let Err(error) = audio.play_managed_spatial_asset(
                        &self.provider,
                        *sound_guid,
                        name,
                        SpatialAudioSource::Position(emitter_position),
                        emitter_position,
                        camera.eye_position(),
                        camera.forward_direction(),
                        f32::from_bits(*min_dist_bits),
                        f32::from_bits(*max_dist_bits),
                        volume,
                        *flags,
                    )
                {
                    eprintln!(
                        "audio_at_pos failed guid={} sound={}: {error:#}",
                        sound_guid, name
                    );
                }
            }
            if let ScriptSequenceEvent::SoundPlayVoice {
                source_guid,
                voice_id: Some(voice_id),
                volume,
            } = event
            {
                let audio_name = self
                    .voice_catalog
                    .get(&voice_id.to_ascii_lowercase())
                    .cloned()
                    .or_else(|| {
                        voice_id
                            .to_ascii_lowercase()
                            .ends_with(".mp3")
                            .then(|| voice_id.clone())
                    });
                if let Some(audio_name) = audio_name {
                    let volume = volume.unsigned_abs().min(100) as f32 * 0.01;
                    if let Some(audio) = &self.audio
                        && let Err(error) = audio.play_asset(
                            &self.provider,
                            &audio_name,
                            re_assets::AssetClass::StreamedAudio,
                            volume,
                        )
                    {
                        eprintln!(
                            "audio_voice failed source={} voice={} sound={}: {error:#}",
                            source_guid, voice_id, audio_name
                        );
                    }
                }
            }
            match event {
                ScriptSequenceEvent::SoundStop { sound_guid } => {
                    if let Some(audio) = &mut self.audio {
                        audio.stop_sound(*sound_guid);
                    }
                }
                ScriptSequenceEvent::SoundStartMusic {
                    name: Some(name),
                    volume,
                } => {
                    let volume = (*volume).clamp(0, 100) as f32 * 0.01;
                    if let Some(audio) = &mut self.audio
                        && let Err(error) = audio.start_music(&self.provider, name, volume)
                    {
                        eprintln!("audio_music failed sound={name}: {error:#}");
                    }
                }
                ScriptSequenceEvent::SoundStopMusic => {
                    if let Some(audio) = &mut self.audio {
                        audio.stop_music();
                    }
                }
                ScriptSequenceEvent::SoundSetMusicVolume { volume } => {
                    if let Some(audio) = &mut self.audio {
                        audio.set_music_volume((*volume).clamp(0, 100) as f32 * 0.01);
                    }
                }
                ScriptSequenceEvent::SoundStartAmbient {
                    name: Some(name),
                    volume,
                } => {
                    let volume = (*volume).clamp(0, 100) as f32 * 0.01;
                    if let Some(audio) = &mut self.audio
                        && let Err(error) = audio.start_ambient(&self.provider, name, volume)
                    {
                        eprintln!("audio_ambient failed sound={name}: {error:#}");
                    }
                }
                ScriptSequenceEvent::SoundStopAmbient => {
                    if let Some(audio) = &mut self.audio {
                        audio.stop_ambient();
                    }
                }
                ScriptSequenceEvent::SoundSetAmbientVolume { volume } => {
                    if let Some(audio) = &mut self.audio {
                        audio.set_ambient_volume((*volume).clamp(0, 100) as f32 * 0.01);
                    }
                }
                _ => {}
            }
            if self.read_text.is_none() {
                let read_text = match event {
                    ScriptSequenceEvent::ReadText {
                        owner_guid, text, ..
                    } => Some((0, *owner_guid, text.clone())),
                    ScriptSequenceEvent::Text {
                        script_guid,
                        owner_guid,
                        text_name: Some(text_name),
                        ..
                    } => self.script_runtime.as_ref().and_then(|runtime| {
                        resolved_read_text(&runtime.read_text_catalog, text_name)
                            .map(|text| (*script_guid, *owner_guid, text))
                    }),
                    _ => None,
                };
                if let Some((script_guid, owner_guid, text)) = read_text {
                    if let Some(audio_name) = text.audio_name.as_deref()
                        && let Some(audio) = &mut self.audio
                        && let Err(error) = audio.start_read_text(&self.provider, audio_name)
                    {
                        eprintln!("audio_read_text failed sound={audio_name}: {error:#}");
                    }
                    self.close_vault();
                    self.read_text = Some(text);
                    self.read_text_scroll = 0;
                    self.read_text_pressed = None;
                    self.read_text_script_guid = script_guid;
                    self.read_text_owner_guid = owner_guid;
                    self.desktop_input.keys.clear();
                    self.desktop_input.pointer.looking = false;
                    self.touch_input.joystick_touch = None;
                    self.touch_input.look_touch = None;
                    self.touch_input.last_look_position = None;
                }
            }
            if let ScriptSequenceEvent::ActorKilled { actor_guid, .. } = *event {
                if !handled_killed_actors.insert(actor_guid) {
                    continue;
                }
                self.clear_actor_combat_state(actor_guid);
                let target_clear_reports = if let Some(script_runtime) = &mut self.script_runtime {
                    script_runtime.clear_actor_combat_target(actor_guid);
                    script_runtime.clear_actor_targeters(actor_guid, "target_killed")
                } else {
                    Vec::new()
                };
                for report in target_clear_reports {
                    self.clear_actor_combat_state(report.actor_guid);
                    self.console.runtime.print(format!(
                        "combat_target_clear actor={} target={} reason={} distance=none break=none",
                        report.actor_guid, report.target_guid, report.reason,
                    ));
                }
            }
        }
    }

    pub(crate) fn clear_actor_combat_state(&mut self, actor_guid: i32) {
        if actor_guid == 0 {
            return;
        }
        let current_player_guid = self
            .script_runtime
            .as_ref()
            .map(|script_runtime| script_runtime.current_player_guid())
            .unwrap_or(0);
        if let Some(script_runtime) = &mut self.script_runtime {
            script_runtime.clear_actor_ai_state(actor_guid);
        }
        self.cancel_actor_discipline_cast(actor_guid, "actor_combat_cleared");
        self.combat
            .pending_attacks
            .retain(|_, attack| !attack.source.involves_actor(actor_guid));
        self.combat.last_actor_attacks.remove(&actor_guid);
        self.combat.action_recovery_until.remove(&actor_guid);
        self.game_control
            .clear_for_actor_death(actor_guid, current_player_guid);
    }

    pub(crate) fn script_sequence_string(&self, handle: Option<u32>) -> String {
        match handle {
            Some(handle) => self
                .script_runtime
                .as_ref()
                .and_then(|script_runtime| {
                    script_runtime.resolve_optional_string_handle(Some(handle))
                })
                .unwrap_or_else(|| format!("#{handle}")),
            None => "none".to_owned(),
        }
    }

    pub(crate) fn window_request_for_script_sequence_event(
        &self,
        event: &ScriptSequenceEvent,
    ) -> Result<Option<(WindowLoadRequest, String)>> {
        match event {
            ScriptSequenceEvent::PartyTeleport { .. } => Ok(None),
            ScriptSequenceEvent::ConversationExecute { .. }
            | ScriptSequenceEvent::ConversationChoices { .. }
            | ScriptSequenceEvent::ConversationVoice { .. }
            | ScriptSequenceEvent::ConversationUiOpen
            | ScriptSequenceEvent::ConversationUiClose
            | ScriptSequenceEvent::ConversationActorMotion { .. }
            | ScriptSequenceEvent::ConversationClear
            | ScriptSequenceEvent::ConversationAutoEnd { .. }
            | ScriptSequenceEvent::ActorKilled { .. }
            | ScriptSequenceEvent::ActorDamaged { .. }
            | ScriptSequenceEvent::ActorSoaked { .. }
            | ScriptSequenceEvent::ActorHit { .. }
            | ScriptSequenceEvent::ActorUnstill { .. }
            | ScriptSequenceEvent::ActorStill { .. }
            | ScriptSequenceEvent::ActorAwakened { .. }
            | ScriptSequenceEvent::ExitStateChanged { .. }
            | ScriptSequenceEvent::ThingCreated { .. }
            | ScriptSequenceEvent::ThingDestroyed { .. }
            | ScriptSequenceEvent::ItemPickedUp { .. }
            | ScriptSequenceEvent::ItemWorn { .. }
            | ScriptSequenceEvent::ItemUnworn { .. }
            | ScriptSequenceEvent::ItemUsed { .. }
            | ScriptSequenceEvent::ItemCanUse { .. }
            | ScriptSequenceEvent::ActorItemWorn { .. }
            | ScriptSequenceEvent::ActorItemUnworn { .. }
            | ScriptSequenceEvent::ActorItemCanUse { .. }
            | ScriptSequenceEvent::ThingTriggered { .. }
            | ScriptSequenceEvent::WeaponHit { .. }
            | ScriptSequenceEvent::ActorEffectStarted { .. }
            | ScriptSequenceEvent::ActorEffectEnded { .. }
            | ScriptSequenceEvent::CameraPathStarted { .. }
            | ScriptSequenceEvent::CameraPathEnded { .. }
            | ScriptSequenceEvent::CameraReleased { .. }
            | ScriptSequenceEvent::CameraCutsceneSetup { .. }
            | ScriptSequenceEvent::CameraShotSet { .. }
            | ScriptSequenceEvent::Text { .. }
            | ScriptSequenceEvent::BuySellExecute { .. }
            | ScriptSequenceEvent::BuySellAdd { .. }
            | ScriptSequenceEvent::BuySellBegin { .. }
            | ScriptSequenceEvent::BuySellEnd { .. }
            | ScriptSequenceEvent::BuySellClosed { .. }
            | ScriptSequenceEvent::ReadText { .. }
            | ScriptSequenceEvent::ItemUseFoley { .. }
            | ScriptSequenceEvent::ThingFoley { .. }
            | ScriptSequenceEvent::SoundCreateAtThing { .. }
            | ScriptSequenceEvent::SoundCreateLocal { .. }
            | ScriptSequenceEvent::SoundCreateAtPos { .. }
            | ScriptSequenceEvent::SoundPlayVoice { .. }
            | ScriptSequenceEvent::SoundStop { .. }
            | ScriptSequenceEvent::SoundStartMusic { .. }
            | ScriptSequenceEvent::SoundStopMusic
            | ScriptSequenceEvent::SoundSetMusicVolume { .. }
            | ScriptSequenceEvent::SoundStartAmbient { .. }
            | ScriptSequenceEvent::SoundStopAmbient
            | ScriptSequenceEvent::SoundSetAmbientVolume { .. }
            | ScriptSequenceEvent::ConsolePrint { .. } => Ok(None),
            ScriptSequenceEvent::ChangeChronicle { chronicle } => {
                self.window_request_for_script_chronicle_change(chronicle.as_deref())
            }
            ScriptSequenceEvent::ChangeScene { .. } => Ok(None),
            ScriptSequenceEvent::TakeExit {
                exit_num,
                actor_guid,
            } => self.window_request_for_script_take_exit(*exit_num, *actor_guid),
            ScriptSequenceEvent::Jump {
                location,
                entrance_num,
            } => self.window_request_for_script_jump(location.as_deref(), *entrance_num),
            ScriptSequenceEvent::Advance { .. }
            | ScriptSequenceEvent::Vault { .. }
            | ScriptSequenceEvent::SaveGame => Ok(None),
            ScriptSequenceEvent::TeleporterActivate {
                destination_guid,
                destination_location,
                direction,
                player_guid,
                ..
            } => self.window_request_for_teleporter_activation(
                *destination_guid,
                *destination_location,
                *direction,
                *player_guid,
            ),
        }
    }

    pub(crate) fn window_request_for_teleporter_activation(
        &self,
        destination_guid: i32,
        destination_location: i32,
        direction: bool,
        player_guid: i32,
    ) -> Result<Option<(WindowLoadRequest, String)>> {
        let Some((chronicle, _)) = self.current_chronicle_context() else {
            return Ok(None);
        };
        let chronicle_info = re_scene::load_chronicle(&self.provider, &chronicle)
            .with_context(|| format!("loading Chronicle {chronicle}"))?;
        let Some(location) = usize::try_from(destination_location)
            .ok()
            .and_then(|index| chronicle_info.locations.get(index))
        else {
            return Ok(None);
        };
        let location_name = location.name.clone();
        Ok(Some((
            WindowLoadRequest::Chronicle {
                chronicle,
                location: Some(location_name.clone()),
                // Entrance -2 is a private dynamic-teleporter branch.
                // Keep authored entrance resolution out of this transition;
                // pending_teleporter_arrival performs post-load placement.
                entrance: None,
            },
            format!(
                "script_transition teleporter player={} destination={} location={} direction={}",
                player_guid, destination_guid, location_name, direction as u8,
            ),
        )))
    }

    pub(crate) fn window_request_for_script_chronicle_change(
        &self,
        chronicle: Option<&str>,
    ) -> Result<Option<(WindowLoadRequest, String)>> {
        let Some(chronicle) = chronicle
            .map(str::trim)
            .filter(|chronicle| !chronicle.is_empty())
        else {
            return Ok(None);
        };
        Ok(Some((
            WindowLoadRequest::Chronicle {
                chronicle: chronicle.to_owned(),
                location: None,
                entrance: None,
            },
            format!("script_transition change_chronicle chronicle={chronicle}"),
        )))
    }

    pub(crate) fn window_request_for_script_take_exit(
        &self,
        exit_num: i32,
        actor_guid: i32,
    ) -> Result<Option<(WindowLoadRequest, String)>> {
        let Some((chronicle, current_location)) = self.current_chronicle_context() else {
            return Ok(None);
        };
        let Some((target_location, entrance_num)) =
            self.resolve_script_take_exit_target(&chronicle, &current_location, exit_num)?
        else {
            return Ok(None);
        };
        let request = WindowLoadRequest::Chronicle {
            chronicle,
            location: Some(target_location.clone()),
            entrance: Some(entrance_num),
        };
        Ok(Some((
            request,
            format!(
                "script_transition take_exit exit={} actor={} from={} to={} entrance={}",
                exit_num, actor_guid, current_location, target_location, entrance_num
            ),
        )))
    }

    pub(crate) fn window_request_for_script_jump(
        &self,
        location: Option<&str>,
        entrance_num: i32,
    ) -> Result<Option<(WindowLoadRequest, String)>> {
        let Some((chronicle, current_location)) = self.current_chronicle_context() else {
            return Ok(None);
        };
        let target_location = location.unwrap_or(&current_location).to_owned();
        let request = WindowLoadRequest::Chronicle {
            chronicle,
            location: Some(target_location.clone()),
            entrance: Some(entrance_num),
        };
        Ok(Some((
            request,
            format!(
                "script_transition jump location={} entrance={}",
                target_location, entrance_num
            ),
        )))
    }

    pub(crate) fn commit_script_advancement(&mut self) {
        let Some(state) = self.advancement.take() else {
            return;
        };
        match self.window_request_for_script_advance_commit(state.player_guid) {
            Ok(Some((request, message))) => {
                self.console.runtime.print(message);
                self.console_load_request_with_end_scene(request, None);
            }
            Ok(None) => {}
            Err(error) => self
                .console
                .runtime
                .print_error(format!("script advancement unresolved: {error:#}")),
        }
    }

    pub(crate) fn reset_script_advancement(&mut self) {
        let Some(state) = self.advancement.as_ref().cloned() else {
            return;
        };
        if let Some(runtime) = self.script_runtime.as_mut() {
            runtime.reset_advancement(&state);
        }
    }

    pub(crate) fn spend_script_advancement_row(&mut self, row: usize) {
        let Some(state) = self.advancement.as_ref() else {
            return;
        };
        let Some(&(stat, _)) = ADVANCEMENT_STAT_ROWS.get(row) else {
            return;
        };
        if let Some(runtime) = self.script_runtime.as_mut() {
            runtime.spend_advancement_stat(state.player_guid, stat);
        }
    }

    pub(crate) fn spend_script_advancement_discipline_row(&mut self, row: usize) {
        let Some(state) = self.advancement.as_ref() else {
            return;
        };
        let player_guid = state.player_guid;
        let group_index = state.discipline_group_index;
        let row_offset = state
            .discipline_row_offsets
            .get(&group_index)
            .copied()
            .unwrap_or(0);
        let discipline_name = self.script_runtime.as_ref().and_then(|runtime| {
            runtime
                .advancement_discipline_rows_for_group(player_guid, group_index)
                .into_iter()
                .skip(row_offset)
                .take(5)
                .nth(row)
                .map(|(name, _, _, _)| name)
        });
        if let (Some(runtime), Some(discipline_name)) =
            (self.script_runtime.as_mut(), discipline_name)
        {
            runtime.spend_advancement_discipline(player_guid, &discipline_name);
        }
    }

    pub(crate) fn cycle_script_advancement_discipline_group(&mut self, delta: i32) {
        let Some(state) = self.advancement.as_mut() else {
            return;
        };
        let Some(runtime) = self.script_runtime.as_ref() else {
            return;
        };
        let group_count = runtime
            .advancement_discipline_groups(state.player_guid)
            .len();
        if group_count <= 1 {
            state.discipline_group_index = 0;
            return;
        }
        let current = state.discipline_group_index.min(group_count - 1) as i32;
        state.discipline_group_index = (current + delta).rem_euclid(group_count as i32) as usize;
        let max_start = group_count.saturating_sub(5);
        if state.discipline_group_index < state.discipline_tab_offset {
            state.discipline_tab_offset = state.discipline_group_index;
        } else if state.discipline_group_index >= state.discipline_tab_offset.saturating_add(5) {
            state.discipline_tab_offset = state
                .discipline_group_index
                .saturating_add(1)
                .saturating_sub(5);
        }
        state.discipline_tab_offset = state.discipline_tab_offset.min(max_start);
    }

    pub(crate) fn scroll_script_advancement_discipline_tabs(&mut self, delta: i32) {
        let Some(state) = self.advancement.as_mut() else {
            return;
        };
        let Some(runtime) = self.script_runtime.as_ref() else {
            return;
        };
        let group_count = runtime
            .advancement_discipline_groups(state.player_guid)
            .len();
        let max_start = group_count.saturating_sub(5) as i32;
        state.discipline_tab_offset =
            (state.discipline_tab_offset as i32 + delta).clamp(0, max_start) as usize;
    }

    pub(crate) fn select_script_advancement_discipline_tab(&mut self, visible_slot: usize) {
        let Some(state) = self.advancement.as_mut() else {
            return;
        };
        let Some(runtime) = self.script_runtime.as_ref() else {
            return;
        };
        let group_count = runtime
            .advancement_discipline_groups(state.player_guid)
            .len();
        if let Some((group_index, tab_offset)) =
            advancement_tab_click(group_count, state.discipline_tab_offset, visible_slot)
        {
            state.discipline_group_index = group_index;
            state.discipline_tab_offset = tab_offset;
        }
    }

    pub(crate) fn scroll_script_advancement_discipline_rows(&mut self, delta: i32) {
        let Some(state) = self.advancement.as_mut() else {
            return;
        };
        let Some(runtime) = self.script_runtime.as_ref() else {
            return;
        };
        let group_index = state.discipline_group_index;
        let row_count = runtime
            .advancement_discipline_rows_for_group(state.player_guid, group_index)
            .len();
        let max_start = row_count.saturating_sub(5) as i32;
        let current = state
            .discipline_row_offsets
            .get(&group_index)
            .copied()
            .unwrap_or(0) as i32;
        let next = (current + delta).clamp(0, max_start) as usize;
        state.discipline_row_offsets.insert(group_index, next);
    }

    pub(crate) fn window_request_for_script_advance_commit(
        &mut self,
        player_guid: i32,
    ) -> Result<Option<(WindowLoadRequest, String)>> {
        let Some((chronicle, _)) = self.current_chronicle_context() else {
            return Ok(None);
        };
        let Some(script_runtime) = self.script_runtime.as_mut() else {
            return Ok(None);
        };
        let Some((location, entrance_num)) = script_runtime.take_sequence_advance_target() else {
            return Ok(None);
        };

        let request = WindowLoadRequest::Chronicle {
            chronicle,
            location: Some(location.clone()),
            entrance: Some(entrance_num),
        };
        Ok(Some((
            request,
            format!(
                "script_transition advance player={} location={} entrance={}",
                player_guid, location, entrance_num
            ),
        )))
    }

    pub(crate) fn resolve_script_take_exit_target(
        &self,
        chronicle: &str,
        current_location: &str,
        exit_num: i32,
    ) -> Result<Option<(String, i32)>> {
        let chronicle_info = re_scene::load_chronicle(&self.provider, chronicle)
            .with_context(|| format!("loading Chronicle {chronicle}"))?;
        if self.is_chronicle_exit_closed(&chronicle_info, current_location, exit_num) {
            return Ok(None);
        }
        if let Some(target) = self.changed_exit_target(current_location, exit_num) {
            return Ok(Some(target));
        }
        if let Some(target) =
            resolve_direct_chronicle_exit_target(&chronicle_info, current_location, exit_num)
        {
            return Ok(Some(target));
        }
        if let Some(target) =
            self.resolve_reverse_chronicle_exit_target(&chronicle_info, current_location, exit_num)
        {
            return Ok(Some(target));
        }
        Ok(None)
    }

    pub(crate) fn resolve_reverse_chronicle_exit_target(
        &self,
        chronicle_info: &re_scene::ChronicleInfo,
        current_location: &str,
        exit_num: i32,
    ) -> Option<(String, i32)> {
        let current_key = asset_stem_key(current_location);
        chronicle_info
            .exits
            .iter()
            .find(|exit| {
                exit.flags & re_scene::CHRONICLE_EXIT_FLAG_ONEWAY == 0
                    && !self.is_chronicle_exit_closed(
                        chronicle_info,
                        &exit.from_location,
                        exit.exit_num,
                    )
                    && asset_stem_key(&exit.to_location) == current_key
                    && exit.entrance_num == exit_num
            })
            .map(|exit| (exit.from_location.clone(), exit.exit_num))
    }

    pub(crate) fn is_chronicle_exit_closed(
        &self,
        chronicle_info: &re_scene::ChronicleInfo,
        location: &str,
        exit_num: i32,
    ) -> bool {
        let location_key = asset_stem_key(location);
        let mut matched_default = false;
        let mut default_closed = true;
        for exit in &chronicle_info.exits {
            if asset_stem_key(&exit.from_location) == location_key && exit.exit_num == exit_num {
                matched_default = true;
                default_closed &= exit.flags & re_scene::CHRONICLE_EXIT_FLAG_CLOSED != 0;
            }
        }
        if !matched_default {
            default_closed = false;
        }
        if self.sequence_exit_state.is_open(location, exit_num) {
            return false;
        }
        if self.sequence_exit_state.is_closed(location, exit_num) {
            return true;
        }
        let Some(script_runtime) = self.script_runtime.as_ref() else {
            return default_closed;
        };
        if script_runtime_sequence_exit_contains(
            script_runtime,
            &script_runtime.world_state.sequence.open_exits,
            location,
            exit_num,
        ) {
            return false;
        }
        if script_runtime_sequence_exit_contains(
            script_runtime,
            &script_runtime.world_state.sequence.closed_exits,
            location,
            exit_num,
        ) {
            return true;
        }
        default_closed
    }

    pub(crate) fn changed_exit_target(
        &self,
        current_location: &str,
        exit_num: i32,
    ) -> Option<(String, i32)> {
        if let Some(target) = self
            .sequence_exit_state
            .changed_exit_target(current_location, exit_num)
        {
            return Some(target);
        }
        let script_runtime = self.script_runtime.as_ref()?;
        let current_key = asset_stem_key(current_location);
        script_runtime
            .world_state
            .sequence
            .changed_exits
            .iter()
            .find_map(
                |((location, changed_exit_num), (to_location, entrance_num))| {
                    if *changed_exit_num != exit_num {
                        return None;
                    }
                    let location_name = script_runtime.resolve_optional_string_handle(*location)?;
                    if asset_stem_key(&location_name) != current_key {
                        return None;
                    }
                    let to_location_name =
                        script_runtime.resolve_optional_string_handle(*to_location)?;
                    Some((to_location_name, *entrance_num))
                },
            )
    }

    pub(crate) fn current_chronicle_context(&self) -> Option<(String, String)> {
        match self.current_request.as_ref()? {
            WindowLoadRequest::Chronicle {
                chronicle,
                location: Some(location),
                ..
            } => Some((chronicle.clone(), location.clone())),
            WindowLoadRequest::ChronicleScene {
                chronicle,
                location,
                ..
            } => Some((chronicle.clone(), location.clone())),
            WindowLoadRequest::Chronicle { location: None, .. }
            | WindowLoadRequest::Scene(_)
            | WindowLoadRequest::Level(_) => None,
        }
    }

    /// Shows the things of a loaded game at the end of the clips they stayed in, such as a
    /// chest left open.
    fn show_saved_poses(&mut self) {
        /// Fast enough for any clip to be at its end at once.
        const POSE_SPEED: f32 = 1.0e6;
        let poses = self
            .script_runtime
            .as_mut()
            .map(|runtime| std::mem::take(&mut runtime.saved_poses))
            .unwrap_or_default();
        for (thing_guid, clip) in poses {
            let Ok(render_guid) = u32::try_from(thing_guid) else {
                continue;
            };
            let shown = self
                .script_runtime
                .as_ref()
                .and_then(|runtime| runtime.world_state.thing(thing_guid))
                .is_none_or(|thing| thing.action.is_some());
            let Some(mode) = (!shown)
                .then(|| {
                    (0..=re_scene::LAST_MOTION_MODE).find(|&mode| {
                        self.resolve_render_thing_motion_mode(render_guid, mode)
                            .animation_name
                            .eq_ignore_ascii_case(&clip)
                    })
                })
                .flatten()
            else {
                continue;
            };
            if let Some(runtime) = &mut self.script_runtime {
                runtime.play_actor_motion_set_mode(thing_guid, mode, false, POSE_SPEED);
            }
            self.play_scripted_motion_set_mode(thing_guid, mode, false, POSE_SPEED);
        }
    }

    pub(crate) fn sync_initial_script_render_state(&mut self) {
        if let Some(scene_renderer) = &mut self.scene_renderer {
            scene_renderer.clear_model_thing_hidden();
        }
        let updates = self
            .script_runtime
            .as_ref()
            .map(|runtime| runtime.initial_render_updates.clone())
            .unwrap_or_default();
        self.apply_script_render_updates(&updates);
        self.show_saved_poses();

        // Startup callbacks can rebuild an actor model/weapon before a later
        // ActorEnableWeapon(false) is replayed. Re-apply the authoritative
        // runtime visibility after all initial render updates so an attached
        // weapon cannot become visible again as a side effect of ModelSet.
        let hidden_weapon_actors = self
            .script_runtime
            .as_ref()
            .map(|runtime| {
                runtime
                    .world_state
                    .actors
                    .iter()
                    .filter_map(|(&actor_guid, actor)| {
                        (actor.weapon_enabled == Some(false)).then_some(actor_guid)
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        for actor_guid in hidden_weapon_actors {
            let _ = self.sync_runtime_actor_weapon_visibility(actor_guid);
        }
    }

    pub(crate) fn sync_player_controller_to_initial_script_transform(&mut self) -> bool {
        let Some(runtime) = self.script_runtime.as_ref() else {
            return false;
        };
        let player_guid = runtime.current_player_guid();
        let Some(thing) = runtime.world_state.thing(player_guid) else {
            return false;
        };
        let Some(position_bits) = thing.position_bits else {
            return false;
        };
        let position = position_bits.map(f32::from_bits);
        if !position.iter().all(|value| value.is_finite()) {
            return false;
        }
        let orientation = thing.orientation_bits.map(|bits| bits.map(f32::from_bits));
        let Some(player) = self.player.as_mut() else {
            return false;
        };
        player.controller.position = position;
        if let Some(orientation) = orientation
            && orientation.iter().all(|value| value.is_finite())
        {
            player.controller.yaw_radians =
                visual_yaw_degrees_to_player_controller_yaw(orientation[2]);
        }
        if let Some(visual) = player.visual.as_mut() {
            visual.position = position;
            if let Some(orientation) = orientation
                && orientation.iter().all(|value| value.is_finite())
            {
                visual.yaw_degrees = orientation[2];
            }
        }
        true
    }

    /// Stands the player unless a script already gave them a motion. An action the opening
    /// script put on them leaves the motion channel empty, so they stand under it, and show
    /// the stand once it is stopped.
    pub(crate) fn seed_default_player_motion_if_unscripted(&mut self) {
        if window_script_runtime_has_current_player_motion(self.script_runtime.as_ref()) {
            return;
        }
        self.set_player_visual_motion_mode(MOTION_STAND, COMBAT_MOTION_SPEED);
    }

    /// Lets go of the last scene's camera and does what this scene's opening scripts asked for,
    /// so a scene can start on a camera path, a cutscene shot or a conversation.
    pub(crate) fn run_initial_script_events(&mut self) {
        let events = self
            .script_runtime
            .as_ref()
            .map(|runtime| runtime.initial_events.clone())
            .unwrap_or_default();
        self.camera_path = None;
        self.release_cutscene_camera();
        self.script_camera_owned = false;
        self.console_print_script_sequence_events(&events);
        self.apply_local_script_sequence_event_effects(&events);
    }

    pub(crate) fn sync_and_apply_player_visual_to_controller(&mut self) -> usize {
        let update = self
            .player
            .as_mut()
            .and_then(sync_window_player_visual_state_to_controller);
        self.apply_player_visual_update(update)
    }

    pub(crate) fn apply_player_visual_update(
        &mut self,
        update: Option<WindowPlayerVisualUpdate>,
    ) -> usize {
        let Some(update) = update else {
            return 0;
        };
        let sector_index = self
            .player
            .as_ref()
            .and_then(|player| {
                player.collision.floor_at_xy_near(
                    update.new_position[0],
                    update.new_position[1],
                    update.new_position[2],
                    96.0,
                    512.0,
                )
            })
            .and_then(|hit| hit.sector_index);
        let (Some(renderer), Some(scene_renderer)) = (&self.renderer, &mut self.scene_renderer)
        else {
            return 0;
        };
        let delta = [
            update.new_position[0] - update.old_position[0],
            update.new_position[1] - update.old_position[1],
            update.new_position[2] - update.old_position[2],
        ];
        let mut moved = scene_renderer.translate_model_drawables_by_thing_indices(
            renderer.queue(),
            &[(update.thing_index, delta)],
        );
        let yaw_delta = normalized_degrees_delta(update.old_yaw_degrees, update.new_yaw_degrees);
        moved += scene_renderer.rotate_model_drawables_around_pivots_by_thing_indices(
            renderer.queue(),
            &[(
                update.thing_index,
                update.new_position,
                [0.0, 0.0, yaw_delta],
            )],
        );
        moved += scene_renderer.relight_model_drawables_by_thing_sectors(
            renderer.queue(),
            &[(update.thing_index, sector_index)],
        );
        moved
    }

    pub(crate) fn set_player_visual_hidden(&mut self, hidden: bool) -> bool {
        let Some(visual) = self.player.as_ref().and_then(|player| player.visual) else {
            return false;
        };
        let Some(scene_renderer) = &mut self.scene_renderer else {
            return false;
        };
        scene_renderer.set_model_thing_hidden(visual.thing_index, hidden)
    }

    pub(crate) fn set_player_visual_motion_mode(&mut self, motion_mode: i32, speed: f32) -> bool {
        let player_guid = self
            .script_runtime
            .as_ref()
            .map(GameRuntime::current_player_guid)
            .unwrap_or(0);
        let Some(visual_thing_guid) = self
            .player
            .as_ref()
            .and_then(|player| player.visual.as_ref())
            .map(|visual| visual.thing_guid)
        else {
            return false;
        };
        let should_change = self
            .player
            .as_ref()
            .and_then(|player| player.visual.as_ref())
            .is_some_and(|visual| {
                visual.motion_mode != motion_mode || (visual.motion_speed - speed).abs() > 0.001
            });
        if !should_change {
            return false;
        }
        if player_guid != 0 {
            self.sync_moving_foley(player_guid, motion_mode);
        }
        // Under an action the walk or stand waits its turn, as for any other actor.
        let started = if self.render_thing_shows_action(visual_thing_guid) {
            self.defer_render_thing_motion(visual_thing_guid, motion_mode, speed);
            true
        } else {
            let motion_class = self.actor_locomotion_motion_class(player_guid);
            let resolution = self.resolve_render_thing_locomotion_mode(
                visual_thing_guid,
                motion_mode,
                motion_class,
            );
            self.apply_render_thing_motion_mode(visual_thing_guid, &resolution, speed)
        };
        if started {
            let t_ms = self.current_scene_animation_time_ms();
            self.console.runtime.print(format!(
                "player_motion t_ms={} motion_mode={} deferred={}",
                t_ms,
                motion_mode,
                self.render_thing_shows_action(visual_thing_guid)
            ));
            if player_guid != 0
                && let Some(script_runtime) = &mut self.script_runtime
            {
                script_runtime.play_actor_motion_set_mode(player_guid, motion_mode, true, speed);
            }
            if let Some(visual) = self
                .player
                .as_mut()
                .and_then(|player| player.visual.as_mut())
            {
                visual.motion_mode = motion_mode;
                visual.motion_speed = speed;
            }
        }
        started
    }
}

pub(crate) fn window_script_runtime_has_current_player_motion(
    runtime: Option<&GameRuntime>,
) -> bool {
    let Some(runtime) = runtime else {
        return false;
    };
    let player_guid = runtime.current_player_guid();
    player_guid != 0
        && runtime
            .world_state
            .thing(player_guid)
            .and_then(|thing| thing.motion)
            .is_some()
}

pub(crate) fn advancement_tab_click(
    group_count: usize,
    tab_offset: usize,
    visible_slot: usize,
) -> Option<(usize, usize)> {
    if visible_slot >= 5 {
        return None;
    }
    let group_index = tab_offset.saturating_add(visible_slot);
    if group_index >= group_count {
        return None;
    }
    let max_start = group_count.saturating_sub(5);
    let tab_offset = match visible_slot {
        0 => tab_offset.saturating_sub(1),
        4 => tab_offset.saturating_add(1).min(max_start),
        _ => tab_offset.min(max_start),
    };
    Some((group_index, tab_offset))
}

#[cfg(test)]
#[test]
pub(crate) fn advancement_tab_click_scrolls_only_edge_slots_like_game() {
    assert_eq!(advancement_tab_click(8, 2, 0), Some((2, 1)));
    assert_eq!(advancement_tab_click(8, 2, 2), Some((4, 2)));
    assert_eq!(advancement_tab_click(8, 2, 4), Some((6, 3)));
    assert_eq!(advancement_tab_click(5, 0, 4), Some((4, 0)));
    assert_eq!(advancement_tab_click(3, 0, 4), None);
    assert_eq!(advancement_tab_click(8, 0, 5), None);
}
