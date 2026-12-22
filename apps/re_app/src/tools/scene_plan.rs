//! Script-binding plan and callback runs for one scene (`--scene-plan`).

use crate::*;

pub(crate) fn print_scene_plan(args: &Args, scene_path: &str) -> Result<()> {
    let mut scene_session = re_game::CodexSceneSession::load(&args.game_data, scene_path)
        .with_context(|| format!("building Codex scene runtime for {scene_path}"))?;
    let scene_runtime = &scene_session.scene_runtime;
    let plan = &scene_runtime.plan;
    println!(
        "codex_scene_plan_ready={} codex_scene_plan_scene={} codex_scene_plan_things={} codex_scene_plan_cast_ids={} codex_scene_plan_scripts={} codex_scene_plan_instances={} codex_scene_plan_constructed={} codex_scene_plan_callback_bindings={} codex_scene_plan_callbacks={} codex_scene_plan_codex_param_candidates={} codex_scene_plan_template_record_candidates={} codex_scene_plan_unresolved_candidates={}",
        !plan.script_bindings.is_empty(),
        plan.scene_name,
        plan.thing_count,
        plan.cast_id_bindings.len(),
        plan.script_bindings.len(),
        scene_runtime.instance_count(),
        scene_runtime.constructed_count(),
        plan.callback_binding_count(),
        plan.callback_count(),
        plan.codex_param_candidate_count,
        plan.template_record_candidate_count,
        plan.unresolved_candidate_count,
    );
    for binding in plan.script_bindings.iter().take(8) {
        println!(
            "codex_scene_script thing={} handle={} class={} source={:?} constructor={} constructor_args={} callbacks={}",
            binding.thing_index,
            binding.thing_handle,
            binding.class_name,
            binding.source,
            binding.constructor_descriptor.as_deref().unwrap_or(""),
            binding.constructor_args.len(),
            binding
                .callbacks
                .iter()
                .map(|callback| callback.name.as_str())
                .collect::<Vec<_>>()
                .join(",")
        );
    }
    if let Some(callback_name) = &args.scene_call {
        let results = scene_session.invoke_all_callbacks_with_default_args(callback_name);
        println!(
            "codex_scene_call callback={} invoked={} returned={} boundary={} fault={}",
            callback_name,
            results.len(),
            results
                .iter()
                .filter(|(_, result)| matches!(
                    result.exit,
                    re_game::CodexScriptExit::ReturnedVoid
                        | re_game::CodexScriptExit::ReturnedValue
                ))
                .count(),
            results
                .iter()
                .filter(|(_, result)| result.exit == re_game::CodexScriptExit::NeedsHostBoundary)
                .count(),
            results
                .iter()
                .filter(|(_, result)| result.exit == re_game::CodexScriptExit::Fault)
                .count(),
        );
        for (instance_index, result) in results.iter().take(8) {
            let instance = &scene_session.scene_runtime.instances[*instance_index];
            println!(
                "codex_scene_call_result instance={} class={} handle={} exit={:?} native_calls={} pc={} opcode={}",
                instance_index,
                instance.binding.class_name,
                instance.script_handle,
                result.exit,
                result.native_calls,
                result.pc,
                result.opcode
            );
        }
    }
    let pending_timers = scene_session.pending_timers();
    println!("codex_scene_timers pending={}", pending_timers.len());
    for timer in pending_timers.iter().take(8) {
        println!(
            "codex_scene_timer instance={} thing={} handle={} timer_id={} delay_ms={} params={:?}",
            timer.instance_index,
            timer.thing_handle,
            timer.script_handle,
            timer.timer_id,
            timer.delay_ms,
            timer.params()
        );
    }
    println!(
        "codex_scene_captures pending={}",
        scene_session.capture_count()
    );
    println!(
        "codex_scene_commands conversations={} buysells={} texts={} videos={} world={} unhandled_native={}",
        scene_session
            .script_runtime
            .host()
            .conversation_events()
            .len(),
        scene_session.script_runtime.host().buy_sell_events().len(),
        scene_session.script_runtime.host().text_events().len(),
        scene_session.script_runtime.host().video_events().len(),
        scene_session.script_runtime.host().world_commands().len(),
        scene_session
            .script_runtime
            .host()
            .unhandled_native_calls()
            .len()
    );
    {
        let host = scene_session.script_runtime.host();
        for event in host.conversation_events().iter().take(4) {
            match *event {
                re_game::RuntimeConversationEvent::Execute {
                    script_guid,
                    conversation_name,
                    conversation_file,
                    flags,
                    starter_guid,
                    npc_guid,
                } => println!(
                    "codex_scene_conversation_execute script={} name={} file={} flags={} starter={} npc={}",
                    script_guid,
                    describe_runtime_string(host, conversation_name),
                    describe_runtime_string(host, conversation_file),
                    flags,
                    starter_guid,
                    npc_guid
                ),
                re_game::RuntimeConversationEvent::Begin {
                    script_guid,
                    flags,
                    starter_guid,
                } => println!(
                    "codex_scene_conversation_begin script={} flags={} starter={}",
                    script_guid, flags, starter_guid
                ),
                re_game::RuntimeConversationEvent::End {
                    script_guid,
                    flags,
                    starter_guid,
                } => println!(
                    "codex_scene_conversation_end script={} flags={} starter={}",
                    script_guid, flags, starter_guid
                ),
            }
        }
        for event in host.buy_sell_events().iter().take(4) {
            match *event {
                re_game::RuntimeBuySellEvent::Execute {
                    script_guid,
                    thing_guid,
                    shopper_guid,
                    flags,
                } => println!(
                    "codex_scene_buysell_execute script={} thing={} shopper={} flags={}",
                    script_guid, thing_guid, shopper_guid, flags
                ),
                re_game::RuntimeBuySellEvent::Add {
                    script_guid,
                    filename,
                    thing_guid,
                    description_id,
                    flags,
                    buy_rate_bits,
                    sell_rate_bits,
                    sell_flags,
                } => println!(
                    "codex_scene_buysell_add script={} file={} thing={} desc={} flags={} buy_rate={} sell_rate={} sell_flags={}",
                    script_guid,
                    describe_runtime_string(host, filename),
                    thing_guid,
                    describe_runtime_string(host, description_id),
                    flags,
                    f32::from_bits(buy_rate_bits),
                    f32::from_bits(sell_rate_bits),
                    sell_flags
                ),
                re_game::RuntimeBuySellEvent::Begin { script_guid, flags } => println!(
                    "codex_scene_buysell_begin script={} flags={}",
                    script_guid, flags
                ),
                re_game::RuntimeBuySellEvent::End { script_guid, flags } => println!(
                    "codex_scene_buysell_end script={} flags={}",
                    script_guid, flags
                ),
            }
        }
        for event in host.text_events().iter().take(4) {
            println!(
                "codex_scene_text script={} owner={} thing={} text={}",
                event.script_guid,
                event.owner_guid,
                event.thing_guid,
                describe_runtime_string(host, event.text_name)
            );
        }
        for event in host.video_events().iter().take(4) {
            println!(
                "codex_scene_video script={} bink={} id={}",
                event.script_guid,
                describe_runtime_string(host, event.bink_name),
                event.id
            );
        }
        for command in host.world_commands().iter().take(8) {
            match *command {
                re_game::RuntimeWorldCommand::ModelPreload { model_name } => println!(
                    "codex_scene_world_model_preload model={}",
                    describe_runtime_string(host, model_name)
                ),
                re_game::RuntimeWorldCommand::TeleportPartyToConversation {
                    actor_guid,
                    entrance_num,
                } => println!(
                    "codex_scene_world_teleport_conversation actor={} entrance={}",
                    actor_guid, entrance_num
                ),
                re_game::RuntimeWorldCommand::TeleportPartyToEntrance {
                    actor_guid,
                    entrance_num,
                } => println!(
                    "codex_scene_world_teleport_entrance actor={} entrance={}",
                    actor_guid, entrance_num
                ),
                re_game::RuntimeWorldCommand::SoundCreateAtThing {
                    sound_guid,
                    script_guid,
                    name,
                    min_dist_bits,
                    max_dist_bits,
                    volume,
                    pan,
                    flags,
                    thing_guid,
                } => println!(
                    "codex_scene_world_sound_at_thing sound={} script={} name={} min={} max={} volume={} pan={} flags={} thing={}",
                    sound_guid,
                    script_guid,
                    describe_runtime_string(host, name),
                    f32::from_bits(min_dist_bits),
                    f32::from_bits(max_dist_bits),
                    volume,
                    pan,
                    flags,
                    thing_guid
                ),
                re_game::RuntimeWorldCommand::SoundCreateLocal {
                    sound_guid,
                    name,
                    volume,
                    pan,
                    flags,
                    client_guid,
                    ..
                } => println!(
                    "codex_scene_world_sound_create_local sound={} client={} name={} volume={} pan={} flags=0x{:x}",
                    sound_guid,
                    client_guid,
                    describe_runtime_string(host, name),
                    volume,
                    pan,
                    flags,
                ),
                re_game::RuntimeWorldCommand::SoundCreateAtPos {
                    sound_guid,
                    name,
                    min_dist_bits,
                    max_dist_bits,
                    volume,
                    pan,
                    flags,
                    position_bits,
                    ..
                } => println!(
                    "codex_scene_world_sound_create_at_pos sound={} name={} pos={:.1},{:.1},{:.1} min={} max={} volume={} pan={} flags=0x{:x}",
                    sound_guid,
                    describe_runtime_string(host, name),
                    f32::from_bits(position_bits[0]),
                    f32::from_bits(position_bits[1]),
                    f32::from_bits(position_bits[2]),
                    f32::from_bits(min_dist_bits),
                    f32::from_bits(max_dist_bits),
                    volume,
                    pan,
                    flags,
                ),
                re_game::RuntimeWorldCommand::SoundPlayVoice {
                    source_guid,
                    voice_id,
                    volume,
                } => println!(
                    "codex_scene_world_sound_play_voice source={} voice={} volume={}",
                    source_guid,
                    describe_runtime_string(host, voice_id),
                    volume
                ),
                re_game::RuntimeWorldCommand::SoundStop { sound_guid } => {
                    println!("codex_scene_world_sound_stop sound={}", sound_guid)
                }
                re_game::RuntimeWorldCommand::SoundStartMusic { name, volume } => println!(
                    "codex_scene_world_music_start name={} volume={}",
                    describe_runtime_string(host, name),
                    volume
                ),
                re_game::RuntimeWorldCommand::SoundStopMusic => {
                    println!("codex_scene_world_music_stop")
                }
                re_game::RuntimeWorldCommand::SoundSetMusicVolume { volume } => {
                    println!("codex_scene_world_music_volume volume={}", volume)
                }
                re_game::RuntimeWorldCommand::SoundStartAmbient { name, volume } => println!(
                    "codex_scene_world_ambient_start name={} volume={}",
                    describe_runtime_string(host, name),
                    volume
                ),
                re_game::RuntimeWorldCommand::SoundStopAmbient => {
                    println!("codex_scene_world_ambient_stop")
                }
                re_game::RuntimeWorldCommand::SoundSetAmbientVolume { volume } => {
                    println!("codex_scene_world_ambient_volume volume={}", volume)
                }
                re_game::RuntimeWorldCommand::ThingFoley { thing_guid, mode } => println!(
                    "codex_scene_world_thing_foley thing={} mode=0x{:x}",
                    thing_guid, mode
                ),
                re_game::RuntimeWorldCommand::MaterialSetFrame { material, frame } => println!(
                    "codex_scene_world_material_set_frame material={} frame={}",
                    describe_runtime_string(host, material),
                    frame
                ),
                re_game::RuntimeWorldCommand::LightStyleSetEnabled {
                    light_style,
                    enabled,
                } => println!(
                    "codex_scene_world_light_style light_style={} enabled={}",
                    light_style, enabled
                ),
                re_game::RuntimeWorldCommand::ThingLookAtThing {
                    thing_guid,
                    target_guid,
                } => println!(
                    "codex_scene_world_look_at thing={} target={}",
                    thing_guid, target_guid
                ),
                re_game::RuntimeWorldCommand::ThingLookAtPos {
                    thing_guid,
                    position_array,
                    ..
                } => println!(
                    "codex_scene_world_look_at_pos thing={} array={}",
                    thing_guid,
                    position_array.unwrap_or(0)
                ),
                re_game::RuntimeWorldCommand::ThingPlayMotionSetMode {
                    thing_guid,
                    motion_set_mode,
                    motion,
                    speed_bits,
                } => println!(
                    "codex_scene_world_play_motion thing={} mode={} motion={} speed={}",
                    thing_guid,
                    motion_set_mode,
                    motion,
                    f32::from_bits(speed_bits)
                ),
                re_game::RuntimeWorldCommand::ThingRotatePivot {
                    thing_guid,
                    frame_num,
                    duration_bits,
                } => println!(
                    "codex_scene_world_rotate_pivot thing={} frame={} duration={}",
                    thing_guid,
                    frame_num,
                    f32::from_bits(duration_bits)
                ),
                re_game::RuntimeWorldCommand::ThingMoveToFrame {
                    thing_guid,
                    frame_num,
                    speed_bits,
                } => println!(
                    "codex_scene_world_move_to_frame thing={} frame={} speed={}",
                    thing_guid,
                    frame_num,
                    f32::from_bits(speed_bits)
                ),
                re_game::RuntimeWorldCommand::ThingAllocateFrames {
                    thing_guid,
                    old_frame_count,
                    new_frame_count,
                } => println!(
                    "codex_scene_world_allocate_frames thing={} old={} new={}",
                    thing_guid, old_frame_count, new_frame_count
                ),
                re_game::RuntimeWorldCommand::ThingClearFrames {
                    thing_guid,
                    old_frame_count,
                } => println!(
                    "codex_scene_world_clear_frames thing={} old={}",
                    thing_guid, old_frame_count
                ),
                re_game::RuntimeWorldCommand::ThingSetFramePosition {
                    thing_guid,
                    frame_num,
                    position_array,
                    ..
                } => println!(
                    "codex_scene_world_set_frame_position thing={} frame={} array={}",
                    thing_guid,
                    frame_num,
                    position_array.unwrap_or(0)
                ),
                re_game::RuntimeWorldCommand::ThingSetFrameOrientation {
                    thing_guid,
                    frame_num,
                    orientation_array,
                    ..
                } => println!(
                    "codex_scene_world_set_frame_orientation thing={} frame={} array={}",
                    thing_guid,
                    frame_num,
                    orientation_array.unwrap_or(0)
                ),
                re_game::RuntimeWorldCommand::ThingStop { thing_guid } => {
                    println!("codex_scene_world_thing_stop thing={}", thing_guid)
                }
                re_game::RuntimeWorldCommand::ThingStopMotion { thing_guid } => {
                    println!("codex_scene_world_thing_stop_motion thing={}", thing_guid)
                }
                re_game::RuntimeWorldCommand::ThingStopAction { thing_guid } => {
                    println!("codex_scene_world_thing_stop_action thing={}", thing_guid)
                }
                re_game::RuntimeWorldCommand::ThingSetAnimationsFrozen {
                    thing_guid,
                    old_state,
                    new_state,
                } => println!(
                    "codex_scene_world_thing_animations_frozen thing={} old={} new={}",
                    thing_guid, old_state, new_state
                ),
                re_game::RuntimeWorldCommand::ThingSetEmitterEnabled {
                    thing_guid,
                    enabled,
                } => println!(
                    "codex_scene_world_thing_emitter thing={} enabled={}",
                    thing_guid, enabled
                ),
                re_game::RuntimeWorldCommand::ThingTrigger {
                    thing_guid,
                    triggerer_guid,
                    trigger_id,
                    params,
                } => println!(
                    "codex_scene_world_trigger thing={} triggerer={} trigger_id={} p0={} p1={} p2={} p3={}",
                    thing_guid,
                    triggerer_guid,
                    trigger_id,
                    f32::from_bits(params[0]),
                    f32::from_bits(params[1]),
                    f32::from_bits(params[2]),
                    f32::from_bits(params[3])
                ),
                re_game::RuntimeWorldCommand::ThingAttach {
                    thing_guid,
                    attach_guid,
                    attach_bone,
                    offset_array,
                    flags,
                    ..
                } => println!(
                    "codex_scene_world_attach thing={} attach={} bone={} offset_array={} flags={}",
                    thing_guid,
                    attach_guid,
                    attach_bone,
                    offset_array.unwrap_or(0),
                    flags
                ),
                re_game::RuntimeWorldCommand::ThingDetach {
                    thing_guid,
                    detach_guid,
                    autoremove,
                } => println!(
                    "codex_scene_world_detach thing={} detach={} autoremove={}",
                    thing_guid, detach_guid, autoremove
                ),
                re_game::RuntimeWorldCommand::ThingFireProjectileAtThing {
                    owner_guid,
                    projectile_guid,
                    template_name,
                    target_guid,
                    fire_offset_array,
                    ..
                } => println!(
                    "codex_scene_world_fire_projectile owner={} projectile={} template={} target={} offset_array={}",
                    owner_guid,
                    projectile_guid,
                    describe_runtime_string(host, template_name),
                    target_guid,
                    fire_offset_array.unwrap_or(0)
                ),
                re_game::RuntimeWorldCommand::ThingFireProjectileAtPos {
                    owner_guid,
                    projectile_guid,
                    template_name,
                    target_position_array,
                    fire_offset_array,
                    ..
                } => println!(
                    "codex_scene_world_fire_projectile_pos owner={} projectile={} template={} position_array={} offset_array={}",
                    owner_guid,
                    projectile_guid,
                    describe_runtime_string(host, template_name),
                    target_position_array.unwrap_or(0),
                    fire_offset_array.unwrap_or(0)
                ),
                re_game::RuntimeWorldCommand::ProjectileSetFlags {
                    projectile_guid,
                    old_flags,
                    new_flags,
                    changed_flags,
                } => println!(
                    "codex_scene_world_projectile_flags projectile={} old=0x{:x} new=0x{:x} changed=0x{:x}",
                    projectile_guid, old_flags, new_flags, changed_flags
                ),
                re_game::RuntimeWorldCommand::ProjectileSetDamage {
                    projectile_guid,
                    old_damage,
                    new_damage,
                } => println!(
                    "codex_scene_world_projectile_damage projectile={} old={} new={}",
                    projectile_guid, old_damage, new_damage
                ),
                re_game::RuntimeWorldCommand::ProjectileSetDamageType {
                    projectile_guid,
                    old_damage_type,
                    new_damage_type,
                } => println!(
                    "codex_scene_world_projectile_damage_type projectile={} old={} new={}",
                    projectile_guid, old_damage_type, new_damage_type
                ),
                re_game::RuntimeWorldCommand::ProjectileSetOwner {
                    projectile_guid,
                    old_owner_guid,
                    new_owner_guid,
                } => println!(
                    "codex_scene_world_projectile_owner projectile={} old={} new={}",
                    projectile_guid, old_owner_guid, new_owner_guid
                ),
                re_game::RuntimeWorldCommand::ActorOverrideWeapon {
                    actor_guid,
                    weapon_template,
                    remove_shield,
                    remove_hands,
                    ..
                } => println!(
                    "codex_scene_world_override_weapon actor={} weapon={} remove_shield={} remove_hands={}",
                    actor_guid,
                    describe_runtime_string(host, weapon_template),
                    remove_shield,
                    remove_hands
                ),
                re_game::RuntimeWorldCommand::ThingSpawn {
                    owner_guid,
                    spawned_guid,
                    template_name,
                    near_distance_bits,
                    near_flags,
                } => println!(
                    "codex_scene_world_spawn owner={} spawned={} template={} near_distance={} near_flags={}",
                    owner_guid,
                    spawned_guid,
                    describe_runtime_string(host, template_name),
                    near_distance_bits.map(f32::from_bits).unwrap_or(0.0),
                    near_flags.unwrap_or(0)
                ),
                re_game::RuntimeWorldCommand::ThingSetFlags {
                    thing_guid,
                    old_flags,
                    new_flags,
                    changed_flags,
                } => println!(
                    "codex_scene_world_thing_set_flags thing={} old={} new={} changed={}",
                    thing_guid, old_flags, new_flags, changed_flags
                ),
                re_game::RuntimeWorldCommand::ThingClearFlags {
                    thing_guid,
                    old_flags,
                    new_flags,
                    changed_flags,
                } => println!(
                    "codex_scene_world_thing_clear_flags thing={} old={} new={} changed={}",
                    thing_guid, old_flags, new_flags, changed_flags
                ),
                re_game::RuntimeWorldCommand::ThingSetRenderFlags {
                    thing_guid,
                    old_flags,
                    new_flags,
                    changed_flags,
                } => println!(
                    "codex_scene_world_thing_set_render_flags thing={} old={} new={} changed={}",
                    thing_guid, old_flags, new_flags, changed_flags
                ),
                re_game::RuntimeWorldCommand::ThingClearRenderFlags {
                    thing_guid,
                    old_flags,
                    new_flags,
                    changed_flags,
                } => println!(
                    "codex_scene_world_thing_clear_render_flags thing={} old={} new={} changed={}",
                    thing_guid, old_flags, new_flags, changed_flags
                ),
                re_game::RuntimeWorldCommand::ThingSetPhysicsFlags {
                    thing_guid,
                    old_flags,
                    new_flags,
                    changed_flags,
                } => println!(
                    "codex_scene_world_thing_set_physics_flags thing={} old={} new={} changed={}",
                    thing_guid, old_flags, new_flags, changed_flags
                ),
                re_game::RuntimeWorldCommand::ThingClearPhysicsFlags {
                    thing_guid,
                    old_flags,
                    new_flags,
                    changed_flags,
                } => println!(
                    "codex_scene_world_thing_clear_physics_flags thing={} old={} new={} changed={}",
                    thing_guid, old_flags, new_flags, changed_flags
                ),
                re_game::RuntimeWorldCommand::ThingSetExpireTime {
                    thing_guid,
                    old_expire_time,
                    new_expire_time,
                } => println!(
                    "codex_scene_world_thing_set_expire_time thing={} old={} new={}",
                    thing_guid, old_expire_time, new_expire_time
                ),
                re_game::RuntimeWorldCommand::ThingSetMoveType {
                    thing_guid,
                    old_move_type,
                    new_move_type,
                } => println!(
                    "codex_scene_world_thing_set_move_type thing={} old={} new={}",
                    thing_guid, old_move_type, new_move_type
                ),
                re_game::RuntimeWorldCommand::ThingSetCollideType {
                    thing_guid,
                    old_collide_type,
                    new_collide_type,
                } => println!(
                    "codex_scene_world_thing_set_collide_type thing={} old={} new={}",
                    thing_guid, old_collide_type, new_collide_type
                ),
                re_game::RuntimeWorldCommand::ThingSetCollideRadius {
                    thing_guid,
                    old_radius_bits,
                    new_radius_bits,
                } => println!(
                    "codex_scene_world_thing_set_collide_radius thing={} old={} new={}",
                    thing_guid,
                    f32::from_bits(old_radius_bits),
                    f32::from_bits(new_radius_bits)
                ),
                re_game::RuntimeWorldCommand::ThingSetCollideHeight {
                    thing_guid,
                    old_height_bits,
                    new_height_bits,
                } => println!(
                    "codex_scene_world_thing_set_collide_height thing={} old={} new={}",
                    thing_guid,
                    f32::from_bits(old_height_bits),
                    f32::from_bits(new_height_bits)
                ),
                re_game::RuntimeWorldCommand::ThingSetVelocity {
                    thing_guid,
                    velocity_array,
                    velocity_bits,
                    rotational,
                } => println!(
                    "codex_scene_world_thing_set_velocity thing={} array={} velocity={:?} rotational={}",
                    thing_guid,
                    velocity_array.unwrap_or(0),
                    velocity_bits.map(|bits| bits.map(f32::from_bits)),
                    rotational
                ),
                re_game::RuntimeWorldCommand::ThingSetDescriptionId {
                    thing_guid,
                    old_description_id,
                    new_description_id,
                } => println!(
                    "codex_scene_world_thing_set_description thing={} old={} new={}",
                    thing_guid,
                    describe_runtime_string(host, old_description_id),
                    describe_runtime_string(host, new_description_id)
                ),
                re_game::RuntimeWorldCommand::ItemSetFlags {
                    item_guid,
                    old_flags,
                    new_flags,
                    changed_flags,
                } => println!(
                    "codex_scene_world_item_set_flags item={} old={} new={} changed={}",
                    item_guid, old_flags, new_flags, changed_flags
                ),
                re_game::RuntimeWorldCommand::ItemClearFlags {
                    item_guid,
                    old_flags,
                    new_flags,
                    changed_flags,
                } => println!(
                    "codex_scene_world_item_clear_flags item={} old={} new={} changed={}",
                    item_guid, old_flags, new_flags, changed_flags
                ),
                re_game::RuntimeWorldCommand::ActorSetFlags {
                    actor_guid,
                    old_flags,
                    new_flags,
                    changed_flags,
                    flags2,
                } => println!(
                    "codex_scene_world_actor_set_flags actor={} old={} new={} changed={} flags2={}",
                    actor_guid, old_flags, new_flags, changed_flags, flags2
                ),
                re_game::RuntimeWorldCommand::ActorClearFlags {
                    actor_guid,
                    old_flags,
                    new_flags,
                    changed_flags,
                    flags2,
                } => println!(
                    "codex_scene_world_actor_clear_flags actor={} old={} new={} changed={} flags2={}",
                    actor_guid, old_flags, new_flags, changed_flags, flags2
                ),
                re_game::RuntimeWorldCommand::ActorSendToPos {
                    actor_guid,
                    position_array,
                    speed_bits,
                    ..
                } => println!(
                    "codex_scene_world_actor_send_to_pos actor={} array={} speed={}",
                    actor_guid,
                    position_array.unwrap_or(0),
                    f32::from_bits(speed_bits)
                ),
                re_game::RuntimeWorldCommand::ActorStopAction { actor_guid } => {
                    println!("codex_scene_world_actor_stop_action actor={}", actor_guid)
                }
                re_game::RuntimeWorldCommand::ActorFeed {
                    actor_guid,
                    target_guid,
                } => println!(
                    "codex_scene_world_actor_feed actor={} target={}",
                    actor_guid, target_guid
                ),
                re_game::RuntimeWorldCommand::ActorStopFeeding { actor_guid } => {
                    println!("codex_scene_world_actor_stop_feeding actor={}", actor_guid)
                }
                re_game::RuntimeWorldCommand::ActorEnableWeapon { actor_guid, enable } => {
                    println!(
                        "codex_scene_world_actor_enable_weapon actor={} enable={}",
                        actor_guid, enable
                    )
                }
                re_game::RuntimeWorldCommand::ActorEnableShield { actor_guid, enable } => {
                    println!(
                        "codex_scene_world_actor_enable_shield actor={} enable={}",
                        actor_guid, enable
                    )
                }
                re_game::RuntimeWorldCommand::ActorEnableArmor { actor_guid, enable } => {
                    println!(
                        "codex_scene_world_actor_enable_armor actor={} enable={}",
                        actor_guid, enable
                    )
                }
                re_game::RuntimeWorldCommand::ActorSetNoItemArmor {
                    actor_guid,
                    armor_template,
                } => println!(
                    "codex_scene_world_actor_set_no_item_armor actor={} armor={}",
                    actor_guid,
                    describe_runtime_string(host, armor_template)
                ),
                re_game::RuntimeWorldCommand::ActorCancelOverrideWeapon { actor_guid } => {
                    println!(
                        "codex_scene_world_actor_cancel_override_weapon actor={}",
                        actor_guid
                    )
                }
                re_game::RuntimeWorldCommand::ActorAddToInventory {
                    actor_guid,
                    item_guid,
                } => println!(
                    "codex_scene_world_actor_add_to_inventory actor={} item={}",
                    actor_guid, item_guid
                ),
                re_game::RuntimeWorldCommand::ActorHoldItem {
                    actor_guid,
                    item_guid,
                } => println!(
                    "codex_scene_world_actor_hold_item actor={} item={}",
                    actor_guid, item_guid
                ),
                re_game::RuntimeWorldCommand::ActorAddGold {
                    actor_guid, delta, ..
                } => println!(
                    "codex_scene_world_actor_add_gold actor={} delta={}",
                    actor_guid, delta
                ),
                re_game::RuntimeWorldCommand::ActorRemoveFromInventory {
                    actor_guid,
                    item_guid,
                } => println!(
                    "codex_scene_world_actor_remove_from_inventory actor={} item={}",
                    actor_guid, item_guid
                ),
                re_game::RuntimeWorldCommand::ActorSetHealth {
                    actor_guid,
                    old_health_bits,
                    new_health_bits,
                } => println!(
                    "codex_scene_world_actor_set_health actor={} old={} new={}",
                    actor_guid,
                    f32::from_bits(old_health_bits),
                    f32::from_bits(new_health_bits)
                ),
                re_game::RuntimeWorldCommand::ActorSetMaxHealth {
                    actor_guid,
                    old_max_health_bits,
                    new_max_health_bits,
                } => println!(
                    "codex_scene_world_actor_set_max_health actor={} old={} new={}",
                    actor_guid,
                    f32::from_bits(old_max_health_bits),
                    f32::from_bits(new_max_health_bits)
                ),
                re_game::RuntimeWorldCommand::ActorSetBaseSoak {
                    actor_guid,
                    soak_index,
                    old_soak_bits,
                    new_soak_bits,
                } => println!(
                    "codex_scene_world_actor_set_base_soak actor={} index={} old={} new={}",
                    actor_guid,
                    soak_index,
                    f32::from_bits(old_soak_bits),
                    f32::from_bits(new_soak_bits)
                ),
                re_game::RuntimeWorldCommand::ActorDamage {
                    actor_guid,
                    old_health_bits,
                    new_health_bits,
                    damage_bits,
                    damage_type,
                    damager_guid,
                } => println!(
                    "codex_scene_world_actor_damage actor={} damage={} type={} damager={} old={} new={}",
                    actor_guid,
                    f32::from_bits(damage_bits),
                    damage_type,
                    damager_guid,
                    f32::from_bits(old_health_bits),
                    f32::from_bits(new_health_bits)
                ),
                re_game::RuntimeWorldCommand::ActorSetDisciplineLevel {
                    actor_guid,
                    discipline_name,
                    level,
                } => println!(
                    "codex_scene_world_actor_set_discipline actor={} discipline={} level={}",
                    actor_guid,
                    describe_runtime_string(host, discipline_name),
                    level
                ),
                re_game::RuntimeWorldCommand::ActorSetDisciplineSlot {
                    actor_guid,
                    discipline_name,
                    slot,
                } => println!(
                    "codex_scene_world_actor_set_discipline_slot actor={} discipline={} slot={}",
                    actor_guid,
                    describe_runtime_string(host, discipline_name),
                    slot
                ),
                re_game::RuntimeWorldCommand::ActorSetFrenzyState {
                    actor_guid,
                    old_state,
                    new_state,
                } => println!(
                    "codex_scene_world_actor_frenzy actor={} old={} new={}",
                    actor_guid, old_state, new_state
                ),
                re_game::RuntimeWorldCommand::ActorSetRestrained {
                    actor_guid,
                    old_state,
                    new_state,
                } => println!(
                    "codex_scene_world_actor_restrained actor={} old={} new={}",
                    actor_guid, old_state, new_state
                ),
                re_game::RuntimeWorldCommand::ActorSetStill {
                    actor_guid,
                    old_state,
                    new_state,
                } => println!(
                    "codex_scene_world_actor_still actor={} old={} new={}",
                    actor_guid, old_state, new_state
                ),
                re_game::RuntimeWorldCommand::ActorSetTarget {
                    actor_guid,
                    target_guid,
                } => println!(
                    "codex_scene_world_actor_set_target actor={} target={}",
                    actor_guid, target_guid
                ),
                re_game::RuntimeWorldCommand::ActorSetAiMode {
                    actor_guid,
                    old_mode,
                    new_mode,
                } => println!(
                    "codex_scene_world_actor_ai_mode actor={} old={} new={}",
                    actor_guid,
                    old_mode
                        .map(|mode| mode.to_string())
                        .unwrap_or_else(|| "none".to_owned()),
                    new_mode
                ),
                re_game::RuntimeWorldCommand::ActorSetAiModeLocked {
                    actor_guid,
                    old_state,
                    new_state,
                } => println!(
                    "codex_scene_world_actor_ai_mode_locked actor={} old={} new={}",
                    actor_guid, old_state, new_state
                ),
                re_game::RuntimeWorldCommand::ActorActionAttack {
                    actor_guid,
                    target_guid,
                    attack_mode,
                    control_mod,
                } => println!(
                    "codex_scene_world_actor_action_attack actor={} target={} mode={} control={}",
                    actor_guid, target_guid, attack_mode, control_mod
                ),
                re_game::RuntimeWorldCommand::ActorActionCast {
                    actor_guid,
                    target_guid,
                    source_item_guid,
                    discipline_name,
                    level,
                    flags,
                    cast_motion_mode,
                    max_distance_bits,
                    resource_stat,
                    resource_cost_bits,
                    resource_sufficient,
                    recast_time_ms,
                } => println!(
                    "codex_scene_world_actor_action_cast actor={} target={} source_item={} discipline={} level={} flags=0x{:x} motion={} max_distance={:.1} resource_stat={} resource_cost={:.2} resource_ok={:?} recast_ms={}",
                    actor_guid,
                    target_guid,
                    source_item_guid,
                    describe_runtime_string(host, discipline_name),
                    level,
                    flags,
                    cast_motion_mode,
                    f32::from_bits(max_distance_bits),
                    resource_stat,
                    f32::from_bits(resource_cost_bits),
                    resource_sufficient,
                    recast_time_ms
                ),
                re_game::RuntimeWorldCommand::ActorActionCastPos {
                    actor_guid,
                    position_bits,
                    discipline_name,
                    level,
                    flags,
                    cast_motion_mode,
                    max_distance_bits,
                    resource_stat,
                    resource_cost_bits,
                    resource_sufficient,
                    recast_time_ms,
                    ..
                } => println!(
                    "codex_scene_world_actor_action_cast_pos actor={} position={:?} discipline={} level={} flags=0x{:x} motion={} max_distance={:.1} resource_stat={} resource_cost={:.2} resource_ok={:?} recast_ms={}",
                    actor_guid,
                    position_bits.map(|bits| frame_position_from_bits(&bits)),
                    describe_runtime_string(host, discipline_name),
                    level,
                    flags,
                    cast_motion_mode,
                    f32::from_bits(max_distance_bits),
                    resource_stat,
                    f32::from_bits(resource_cost_bits),
                    resource_sufficient,
                    recast_time_ms
                ),
                re_game::RuntimeWorldCommand::AiSetMainFlags {
                    old_flags,
                    new_flags,
                    changed_flags,
                } => println!(
                    "codex_scene_world_ai_set_main_flags old=0x{:08x} new=0x{:08x} changed=0x{:08x}",
                    old_flags, new_flags, changed_flags
                ),
                re_game::RuntimeWorldCommand::AiClearMainFlags {
                    old_flags,
                    new_flags,
                    changed_flags,
                } => println!(
                    "codex_scene_world_ai_clear_main_flags old=0x{:08x} new=0x{:08x} changed=0x{:08x}",
                    old_flags, new_flags, changed_flags
                ),
                re_game::RuntimeWorldCommand::ActorSetTeam { actor_guid, teams } => println!(
                    "codex_scene_world_actor_set_team actor={} now={} own={}",
                    actor_guid, teams.now, teams.own
                ),
                re_game::RuntimeWorldCommand::ActorSetType {
                    actor_guid,
                    old_type,
                    new_type,
                } => println!(
                    "codex_scene_world_actor_set_type actor={} old={} new={}",
                    actor_guid, old_type, new_type
                ),
                re_game::RuntimeWorldCommand::ActorShapeShift {
                    actor_guid,
                    template_name,
                    flags,
                    original_template_name,
                } => println!(
                    "codex_scene_world_actor_shape_shift actor={} template={} flags=0x{:08x} original_template={}",
                    actor_guid,
                    describe_runtime_string(host, template_name),
                    flags,
                    describe_runtime_string(host, original_template_name)
                ),
                re_game::RuntimeWorldCommand::ActorEndShapeShift {
                    actor_guid,
                    old_template_name,
                    restored_template_name,
                } => println!(
                    "codex_scene_world_actor_end_shape_shift actor={} old_template={} restored_template={}",
                    actor_guid,
                    describe_runtime_string(host, old_template_name),
                    describe_runtime_string(host, restored_template_name)
                ),
                re_game::RuntimeWorldCommand::ActorAddEffect {
                    actor_guid,
                    effect_guid,
                    effect_name,
                    duration,
                    level,
                    creator_guid,
                    flags,
                    weapon_guid,
                    weapon_value_bits,
                } => println!(
                    "codex_scene_world_actor_add_effect actor={} effect_guid={} effect={} duration={} level={} creator={} flags={} weapon={} weapon_value={}",
                    actor_guid,
                    effect_guid,
                    describe_runtime_string(host, effect_name),
                    duration,
                    level,
                    creator_guid,
                    flags,
                    weapon_guid,
                    f32::from_bits(weapon_value_bits)
                ),
                re_game::RuntimeWorldCommand::ActorAddEffectValue {
                    actor_guid,
                    effect_guid,
                    effect_name,
                    duration,
                    value_bits,
                    creator_guid,
                    flags,
                    int_param,
                    float_param_bits,
                } => println!(
                    "codex_scene_world_actor_add_effect_value actor={} effect_guid={} effect={} duration={} value={} creator={} flags={} int_param={} float_param={}",
                    actor_guid,
                    effect_guid,
                    describe_runtime_string(host, effect_name),
                    duration,
                    f32::from_bits(value_bits),
                    creator_guid,
                    flags,
                    int_param,
                    f32::from_bits(float_param_bits)
                ),
                re_game::RuntimeWorldCommand::ActorRemoveEffect {
                    actor_guid,
                    effect_guid,
                    effect_name,
                } => println!(
                    "codex_scene_world_actor_remove_effect actor={} effect_guid={} effect={}",
                    actor_guid,
                    effect_guid,
                    describe_runtime_string(host, effect_name)
                ),
                re_game::RuntimeWorldCommand::ActorExpandEffect {
                    actor_guid,
                    effect_guid,
                    duration,
                    append_duration,
                } => println!(
                    "codex_scene_world_actor_expand_effect actor={} effect_guid={} duration={} append={}",
                    actor_guid, effect_guid, duration, append_duration
                ),
                re_game::RuntimeWorldCommand::ThingRemove { thing_guid } => {
                    println!("codex_scene_world_thing_remove thing={}", thing_guid)
                }
                re_game::RuntimeWorldCommand::ThingSetPosition {
                    thing_guid,
                    position_array,
                    ..
                } => println!(
                    "codex_scene_world_thing_set_position thing={} array={}",
                    thing_guid,
                    position_array.unwrap_or(0)
                ),
                re_game::RuntimeWorldCommand::ThingSetOrientation {
                    thing_guid,
                    orientation_array,
                    ..
                } => println!(
                    "codex_scene_world_thing_set_orientation thing={} array={}",
                    thing_guid,
                    orientation_array.unwrap_or(0)
                ),
                re_game::RuntimeWorldCommand::ThingSetModel {
                    thing_guid,
                    model_name,
                } => println!(
                    "codex_scene_world_thing_set_model thing={} model={}",
                    thing_guid,
                    describe_runtime_string(host, model_name)
                ),
                re_game::RuntimeWorldCommand::ThingSetFoley {
                    thing_guid,
                    foley_name,
                } => println!(
                    "codex_scene_world_thing_set_foley thing={} foley={}",
                    thing_guid,
                    describe_runtime_string(host, foley_name)
                ),
                re_game::RuntimeWorldCommand::ThingSetAlpha {
                    thing_guid,
                    alpha_bits,
                    ramp_time_bits,
                } => println!(
                    "codex_scene_world_thing_set_alpha thing={} alpha={} ramp={}",
                    thing_guid,
                    f32::from_bits(alpha_bits),
                    f32::from_bits(ramp_time_bits)
                ),
                re_game::RuntimeWorldCommand::ThingSetShell {
                    thing_guid,
                    material_name,
                    flags,
                    start_alpha_bits,
                    end_alpha_bits,
                    ramp_time_bits,
                    scale_bits,
                } => println!(
                    "codex_scene_world_thing_set_shell thing={} material={} flags={} start_alpha={} end_alpha={} ramp={} scale={}",
                    thing_guid,
                    describe_runtime_string(host, material_name),
                    flags,
                    f32::from_bits(start_alpha_bits),
                    f32::from_bits(end_alpha_bits),
                    f32::from_bits(ramp_time_bits),
                    f32::from_bits(scale_bits)
                ),
                re_game::RuntimeWorldCommand::ThingEndShell { thing_guid } => {
                    println!("codex_scene_world_thing_end_shell thing={}", thing_guid)
                }
                re_game::RuntimeWorldCommand::ThingSetScale {
                    thing_guid,
                    scale_bits,
                    scale_array,
                    scale_vector_bits,
                    ramp_time_bits,
                } => println!(
                    "codex_scene_world_thing_set_scale thing={} scale={} scale_array={} scale_vector={:?} ramp={}",
                    thing_guid,
                    scale_bits.map(f32::from_bits).unwrap_or(0.0),
                    scale_array.unwrap_or(0),
                    scale_vector_bits.map(|bits| bits.map(f32::from_bits)),
                    f32::from_bits(ramp_time_bits)
                ),
                re_game::RuntimeWorldCommand::PlayerSetCurrent { player_guid } => {
                    println!(
                        "codex_scene_world_player_set_current player={}",
                        player_guid
                    )
                }
                re_game::RuntimeWorldCommand::PlayerSetPartyMode {
                    player_guid,
                    old_mode,
                    new_mode,
                } => println!(
                    "codex_scene_world_player_set_party_mode player={} old={} new={}",
                    player_guid, old_mode, new_mode
                ),
                re_game::RuntimeWorldCommand::PlayerSetHeadModel {
                    player_guid,
                    head_model_name,
                } => println!(
                    "codex_scene_world_player_set_head player={} head={}",
                    player_guid,
                    describe_runtime_string(host, head_model_name)
                ),
                re_game::RuntimeWorldCommand::PlayerSetName { player_guid, name } => println!(
                    "codex_scene_world_player_set_name player={} name={}",
                    player_guid,
                    describe_runtime_string(host, name)
                ),
                re_game::RuntimeWorldCommand::PlayerAwardExperience { player_guid, xp } => {
                    println!(
                        "codex_scene_world_player_award_xp player={} xp={}",
                        player_guid, xp
                    )
                }
                re_game::RuntimeWorldCommand::PlayerAwardPartyExperience { xp } => {
                    println!("codex_scene_world_player_award_party_xp xp={}", xp)
                }
                re_game::RuntimeWorldCommand::PlayerSetGroupLevel {
                    player_guid,
                    group_name,
                    old_level,
                    new_level,
                } => println!(
                    "codex_scene_world_player_group_level player={} group={} old={} new={}",
                    player_guid,
                    describe_runtime_string(host, group_name),
                    old_level,
                    new_level
                ),
                re_game::RuntimeWorldCommand::PlayerSetDisciplineState {
                    player_guid,
                    discipline_name,
                    old_state,
                    new_state,
                } => println!(
                    "codex_scene_world_player_discipline_state player={} discipline={} old={} new={}",
                    player_guid,
                    describe_runtime_string(host, discipline_name),
                    old_state,
                    new_state
                ),
                re_game::RuntimeWorldCommand::PlayerAddToParty { player_guid } => {
                    println!("codex_scene_world_player_add_party player={}", player_guid)
                }
                re_game::RuntimeWorldCommand::PlayerRemoveFromParty { player_guid } => {
                    println!(
                        "codex_scene_world_player_remove_party player={}",
                        player_guid
                    )
                }
                re_game::RuntimeWorldCommand::SequenceChangeChronicle { chronicle_name } => {
                    println!(
                        "codex_scene_world_sequence_change_chronicle chronicle={}",
                        describe_runtime_string(host, chronicle_name)
                    )
                }
                re_game::RuntimeWorldCommand::SequenceChangeScene { location, scene } => {
                    println!(
                        "codex_scene_world_sequence_change_scene location={} scene={}",
                        describe_runtime_string(host, location),
                        describe_runtime_string(host, scene)
                    )
                }
                re_game::RuntimeWorldCommand::SequenceCreateTeleporter {
                    creator_guid,
                    in_guid,
                    out_guid,
                    in_location,
                    out_location,
                    portal_entrance,
                    expire_time,
                    flags,
                } => println!(
                    "codex_scene_world_sequence_create_teleporter creator={} in={}@{} out={}@{} portal_entrance={} expire={} flags=0x{:x}",
                    creator_guid,
                    in_guid,
                    in_location,
                    out_guid,
                    out_location,
                    portal_entrance,
                    expire_time,
                    flags
                ),
                re_game::RuntimeWorldCommand::SequenceActivateTeleporter {
                    teleporter_guid,
                    paired_guid,
                    destination_location,
                    direction,
                    player_guid,
                } => println!(
                    "codex_scene_world_sequence_activate_teleporter teleporter={} paired={} destination_location={} direction={} player={}",
                    teleporter_guid,
                    paired_guid,
                    destination_location,
                    direction as u8,
                    player_guid
                ),
                re_game::RuntimeWorldCommand::SequenceClearTeleporter {
                    endpoint_guid,
                    paired_guid,
                } => println!(
                    "codex_scene_world_sequence_clear_teleporter endpoint={} paired={}",
                    endpoint_guid, paired_guid
                ),
                re_game::RuntimeWorldCommand::SequenceChangeExit {
                    location,
                    exit_num,
                    to_location,
                    entrance_num,
                } => println!(
                    "codex_scene_world_sequence_change_exit location={} exit={} to_location={} entrance={}",
                    describe_runtime_string(host, location),
                    exit_num,
                    describe_runtime_string(host, to_location),
                    entrance_num
                ),
                re_game::RuntimeWorldCommand::SequenceCloseExit { location, exit_num } => {
                    println!(
                        "codex_scene_world_sequence_close_exit location={} exit={}",
                        describe_runtime_string(host, location),
                        exit_num
                    )
                }
                re_game::RuntimeWorldCommand::SequenceOpenExit { location, exit_num } => {
                    println!(
                        "codex_scene_world_sequence_open_exit location={} exit={}",
                        describe_runtime_string(host, location),
                        exit_num
                    )
                }
                re_game::RuntimeWorldCommand::SequenceJump {
                    location,
                    entrance_num,
                } => println!(
                    "codex_scene_world_sequence_jump location={} entrance={}",
                    describe_runtime_string(host, location),
                    entrance_num
                ),
                re_game::RuntimeWorldCommand::SequenceTakeExit {
                    exit_num,
                    actor_guid,
                } => println!(
                    "codex_scene_world_sequence_take_exit exit={} actor={}",
                    exit_num, actor_guid
                ),
                re_game::RuntimeWorldCommand::SequenceEndGame => {
                    println!("codex_scene_world_sequence_end_game")
                }
                re_game::RuntimeWorldCommand::SequenceSetupAdvance {
                    location,
                    scene,
                    entrance_num,
                } => println!(
                    "codex_scene_world_sequence_setup_advance location={} scene={} entrance={}",
                    describe_runtime_string(host, location),
                    describe_runtime_string(host, scene),
                    entrance_num
                ),
                re_game::RuntimeWorldCommand::ActorUse {
                    actor_guid,
                    target_guid,
                } => {
                    println!("codex_scene_world_actor_use actor={actor_guid} target={target_guid}")
                }
                re_game::RuntimeWorldCommand::CameraHold { client_guid } => {
                    println!("codex_scene_world_camera_hold client={client_guid}")
                }
                re_game::RuntimeWorldCommand::WeatherChanged => {
                    println!("codex_scene_world_weather_changed")
                }
                re_game::RuntimeWorldCommand::SequenceSetReviveLocation { location, entrance } => {
                    println!(
                        "codex_scene_world_sequence_set_revive location={} entrance={}",
                        location, entrance
                    )
                }
                re_game::RuntimeWorldCommand::SequenceSetPortalLocation { location, entrance } => {
                    println!(
                        "codex_scene_world_sequence_set_portal location={} entrance={}",
                        location, entrance
                    )
                }
                re_game::RuntimeWorldCommand::SequenceSetNssIndex {
                    old_index,
                    new_index,
                } => println!(
                    "codex_scene_world_sequence_set_nss old={} new={}",
                    old_index, new_index
                ),
                re_game::RuntimeWorldCommand::SequenceAdvance { player_guid } => {
                    println!("codex_scene_world_sequence_advance player={}", player_guid)
                }
                re_game::RuntimeWorldCommand::SequenceVault { client_guid } => {
                    println!("codex_scene_world_sequence_vault client={}", client_guid)
                }
                re_game::RuntimeWorldCommand::SequenceSaveGame => {
                    println!("codex_scene_world_sequence_save_game")
                }
                re_game::RuntimeWorldCommand::MessageRemoveBySystemId { system_id } => {
                    println!("codex_scene_world_message_remove_system id={}", system_id)
                }
                re_game::RuntimeWorldCommand::ChronicleSetFlag {
                    flag_num,
                    old_value,
                } => println!(
                    "codex_scene_world_chronicle_set flag={} old={}",
                    flag_num, old_value
                ),
                re_game::RuntimeWorldCommand::ChronicleClearFlag {
                    flag_num,
                    old_value,
                } => println!(
                    "codex_scene_world_chronicle_clear flag={} old={}",
                    flag_num, old_value
                ),
                re_game::RuntimeWorldCommand::ChronicleToggleFlag {
                    flag_num,
                    old_value,
                    new_value,
                } => println!(
                    "codex_scene_world_chronicle_toggle flag={} old={} new={}",
                    flag_num, old_value, new_value
                ),
                re_game::RuntimeWorldCommand::ChronicleClearAllFlags => {
                    println!("codex_scene_world_chronicle_clear_all")
                }
                re_game::RuntimeWorldCommand::CameraFade {
                    fade_guid,
                    client_guid,
                    initial_bits,
                    target_bits,
                    fade_time_bits,
                    bounce,
                } => println!(
                    "codex_scene_world_camera_fade fade={} client={} initial={} target={} time={} bounce={}",
                    fade_guid,
                    client_guid,
                    f32::from_bits(initial_bits),
                    f32::from_bits(target_bits),
                    f32::from_bits(fade_time_bits),
                    bounce
                ),
                re_game::RuntimeWorldCommand::CameraFlash {
                    flash_guid,
                    client_guid,
                    initial_bits,
                    target_bits,
                    fade_time_bits,
                    color,
                    bounce,
                } => println!(
                    "codex_scene_world_camera_flash flash={} client={} initial={} target={} time={} color={} bounce={}",
                    flash_guid,
                    client_guid,
                    f32::from_bits(initial_bits),
                    f32::from_bits(target_bits),
                    f32::from_bits(fade_time_bits),
                    color,
                    bounce
                ),
                re_game::RuntimeWorldCommand::CameraFilter {
                    filter_guid,
                    client_guid,
                    filter_time_bits,
                    color,
                } => println!(
                    "codex_scene_world_camera_filter filter={} client={} time={} color={}",
                    filter_guid,
                    client_guid,
                    f32::from_bits(filter_time_bits),
                    color
                ),
                re_game::RuntimeWorldCommand::CameraSetupCutscene {
                    client_guid,
                    target0_guid,
                    target1_guid,
                } => println!(
                    "codex_scene_world_camera_setup_cutscene client={} target0={} target1={}",
                    client_guid, target0_guid, target1_guid
                ),
                re_game::RuntimeWorldCommand::CameraSetShot {
                    client_guid,
                    shot,
                    angle,
                    distance,
                    side,
                    lerp_time_bits,
                } => println!(
                    "codex_scene_world_camera_set_shot client={} shot={} angle={} distance={} side={} lerp={}",
                    client_guid,
                    shot,
                    angle,
                    distance,
                    side,
                    f32::from_bits(lerp_time_bits)
                ),
                re_game::RuntimeWorldCommand::CameraRelease { client_guid } => {
                    println!("codex_scene_world_camera_release client={}", client_guid)
                }
                re_game::RuntimeWorldCommand::CameraPlayPath {
                    client_guid,
                    script_guid,
                    path_name,
                    speed_bits,
                } => println!(
                    "codex_scene_world_camera_play_path client={} script={} path={} speed={}",
                    client_guid,
                    script_guid,
                    describe_runtime_string(host, path_name),
                    f32::from_bits(speed_bits)
                ),
                re_game::RuntimeWorldCommand::CameraClearAllEffects { client_guid } => {
                    println!(
                        "codex_scene_world_camera_clear_all_effects client={}",
                        client_guid
                    )
                }
                re_game::RuntimeWorldCommand::ThingReturnToWorld { thing_guid } => {
                    println!(
                        "codex_scene_world_thing_return_to_world thing={}",
                        thing_guid
                    )
                }
                re_game::RuntimeWorldCommand::ActorSetStat {
                    actor_guid,
                    stat,
                    old_stat_bits,
                    new_stat_bits,
                } => println!(
                    "codex_scene_world_actor_set_stat actor={} stat={} old={} new={}",
                    actor_guid,
                    stat,
                    f32::from_bits(old_stat_bits),
                    f32::from_bits(new_stat_bits)
                ),
                re_game::RuntimeWorldCommand::ActorSetBaseStat {
                    actor_guid,
                    stat,
                    old_stat_bits,
                    new_stat_bits,
                } => println!(
                    "codex_scene_world_actor_set_base_stat actor={} stat={} old={} new={}",
                    actor_guid,
                    stat,
                    f32::from_bits(old_stat_bits),
                    f32::from_bits(new_stat_bits)
                ),
            }
        }
        for event in host.unhandled_native_calls().iter().take(8) {
            println!(
                "codex_scene_unhandled_native class={} method={} descriptor={} args={}",
                event.class_name,
                event.method_name,
                event.descriptor,
                event.args.len()
            );
        }
    }
    if let Some(elapsed_ms) = args.scene_tick_ms {
        let timer_results = scene_session.advance_timers(elapsed_ms);
        println!(
            "codex_scene_timer_tick elapsed_ms={} fired={} returned={} boundary={} fault={}",
            elapsed_ms,
            timer_results.len(),
            timer_results
                .iter()
                .filter(|(_, result)| matches!(
                    result.exit,
                    re_game::CodexScriptExit::ReturnedVoid
                        | re_game::CodexScriptExit::ReturnedValue
                ))
                .count(),
            timer_results
                .iter()
                .filter(|(_, result)| result.exit == re_game::CodexScriptExit::NeedsHostBoundary)
                .count(),
            timer_results
                .iter()
                .filter(|(_, result)| result.exit == re_game::CodexScriptExit::Fault)
                .count(),
        );
        for (timer, result) in timer_results.iter().take(8) {
            let instance = &scene_session.scene_runtime.instances[timer.instance_index];
            println!(
                "codex_scene_timer_tick_result instance={} class={} handle={} timer_id={} exit={:?} native_calls={} pc={} opcode={}",
                timer.instance_index,
                instance.binding.class_name,
                timer.script_handle,
                timer.timer_id,
                result.exit,
                result.native_calls,
                result.pc,
                result.opcode
            );
        }
    }
    if args.scene_fire_timers {
        let timer_results = scene_session.fire_pending_timers_now();
        println!(
            "codex_scene_timer_fire fired={} returned={} boundary={} fault={}",
            timer_results.len(),
            timer_results
                .iter()
                .filter(|(_, result)| matches!(
                    result.exit,
                    re_game::CodexScriptExit::ReturnedVoid
                        | re_game::CodexScriptExit::ReturnedValue
                ))
                .count(),
            timer_results
                .iter()
                .filter(|(_, result)| result.exit == re_game::CodexScriptExit::NeedsHostBoundary)
                .count(),
            timer_results
                .iter()
                .filter(|(_, result)| result.exit == re_game::CodexScriptExit::Fault)
                .count(),
        );
        for (timer, result) in timer_results.iter().take(8) {
            let instance = &scene_session.scene_runtime.instances[timer.instance_index];
            println!(
                "codex_scene_timer_fire_result instance={} class={} handle={} timer_id={} exit={:?} native_calls={} pc={} opcode={}",
                timer.instance_index,
                instance.binding.class_name,
                timer.script_handle,
                timer.timer_id,
                result.exit,
                result.native_calls,
                result.pc,
                result.opcode
            );
        }
    }
    Ok(())
}
