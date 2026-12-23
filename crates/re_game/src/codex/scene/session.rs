//! Scene script sessions.

use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodexSceneRuntime {
    pub plan: CodexSceneScriptPlan,
    pub instances: Vec<CodexSceneScriptInstance>,
}

#[derive(Debug, Clone)]
pub struct CodexSceneSession {
    pub script_runtime: CodexScriptRuntime,
    pub scene_runtime: CodexSceneRuntime,
}

pub(crate) fn default_args_for_descriptor(descriptor: &str) -> Option<Vec<CodexHostValue>> {
    let descriptor = parse_codex_method_descriptor(descriptor)?;
    descriptor
        .parameters
        .iter()
        .map(default_host_value_for_type)
        .collect()
}

pub(crate) fn codex_param_script_candidates(thing: &NsdThing) -> Vec<String> {
    thing
        .codex_params
        .iter()
        .filter(|param| param.has_text)
        .map(|param| param.text.clone())
        .filter(|value| is_useful_candidate(value))
        .collect()
}

pub(crate) fn append_cast_id_candidate_aliases(out: &mut Vec<String>, value: &str) {
    let trimmed = value.trim_matches(char::from(0)).trim();
    append_cast_id_candidate(out, trimmed);

    let leaf = trimmed.rsplit(['\\', '/']).next().unwrap_or(trimmed).trim();
    append_cast_id_candidate(out, leaf);

    if let Some(dot) = leaf.rfind('.') {
        append_cast_id_candidate(out, leaf[..dot].trim());
    }
}

pub(crate) fn append_cast_id_candidate(out: &mut Vec<String>, value: &str) {
    if is_useful_candidate(value)
        && !out
            .iter()
            .any(|item: &String| item.eq_ignore_ascii_case(value))
    {
        out.push(value.to_owned());
    }
}

pub(crate) fn normalize_script_candidate(candidate: &str) -> Option<String> {
    let trimmed = candidate.trim_matches(char::from(0)).trim();
    if trimmed.is_empty() {
        return None;
    }

    let leaf = trimmed.rsplit(['\\', '/']).next().unwrap_or(trimmed).trim();
    let lower = leaf.to_ascii_lowercase();
    let class_name = if lower.ends_with(".class") || lower.ends_with(".java") {
        &leaf[..leaf.rfind('.').unwrap_or(leaf.len())]
    } else {
        leaf
    }
    .trim();
    is_useful_candidate(class_name).then(|| class_name.to_owned())
}

pub(crate) fn is_useful_candidate(value: &str) -> bool {
    !value.is_empty()
        && value.bytes().all(|byte| {
            byte == b'_'
                || byte == b'.'
                || byte == b'\\'
                || byte == b'/'
                || byte.is_ascii_alphanumeric()
        })
}

impl CodexSceneRuntime {
    pub fn instantiate(plan: CodexSceneScriptPlan, runtime: &mut CodexScriptRuntime) -> Self {
        for binding in &plan.cast_id_bindings {
            if let Ok(thing_guid) = i32::try_from(binding.thing_handle) {
                runtime.host_mut().set_cast_id(&binding.cast_id, thing_guid);
            }
        }
        for (thing_index, positions) in plan.thing_frame_positions.iter().enumerate() {
            if let Ok(thing_guid) = i32::try_from(plan.thing_handle(thing_index)) {
                runtime
                    .host_mut()
                    .set_thing_frame_positions(thing_guid, positions.clone());
            }
        }
        for (thing_index, aux_vectors) in plan.thing_frame_aux_vectors.iter().enumerate() {
            if let Ok(thing_guid) = i32::try_from(plan.thing_handle(thing_index)) {
                runtime
                    .host_mut()
                    .set_thing_frame_aux_vectors(thing_guid, aux_vectors.clone());
            }
        }

        let instances = plan
            .script_bindings
            .iter()
            .cloned()
            .map(|binding| {
                let script_handle = runtime.allocate_object_handle();
                if let Ok(script_guid) = i32::try_from(script_handle) {
                    runtime.set_object_int_field(script_handle, "Codex", "guid", "I", script_guid);
                    let thing_guid = i32::try_from(binding.thing_handle).unwrap_or(0);
                    runtime.host_mut().register_script_instance(
                        script_guid,
                        binding.class_name.clone(),
                        thing_guid,
                        true,
                        binding
                            .callbacks
                            .iter()
                            .map(|callback| callback.name.clone()),
                    );
                }
                let constructor = binding
                    .constructor_descriptor
                    .as_ref()
                    .and_then(|descriptor| {
                        let args = constructor_host_args(
                            runtime,
                            &binding.class_name,
                            &binding.constructor_args,
                        );
                        runtime.invoke_instance(
                            &binding.class_name,
                            "<init>",
                            descriptor,
                            script_handle,
                            &args,
                        )
                    });
                CodexSceneScriptInstance {
                    binding,
                    script_handle,
                    constructor,
                }
            })
            .collect();

        Self { plan, instances }
    }

    pub fn constructed_count(&self) -> usize {
        self.instances
            .iter()
            .filter(|instance| {
                instance
                    .constructor
                    .as_ref()
                    .is_some_and(|result| result.exit == CodexScriptExit::ReturnedVoid)
            })
            .count()
    }
}

impl CodexSceneSession {
    pub(crate) fn detached_clone(&self) -> Self {
        Self {
            script_runtime: self.script_runtime.detached_clone(),
            scene_runtime: self.scene_runtime.clone(),
        }
    }

    pub(crate) fn exit_state_changed(&mut self) -> Vec<(usize, CodexScriptInvocation)> {
        self.invoke_all_callbacks_with_default_args("exitstatechanged")
    }

    pub(crate) fn begin_scene(
        &mut self,
        client_guid: i32,
        capture_id: i32,
    ) -> Vec<(usize, CodexScriptInvocation)> {
        self.invoke_callbacks_with_args(
            "beginscene",
            &[
                CodexHostValue::Int(client_guid),
                CodexHostValue::Int(capture_id),
            ],
        )
    }

    pub fn end_scene(
        &mut self,
        client_guid: i32,
        capture_id: i32,
        exit_num: i32,
    ) -> Vec<(usize, CodexScriptInvocation)> {
        self.invoke_callbacks_with_args(
            "endscene",
            &[
                CodexHostValue::Int(client_guid),
                CodexHostValue::Int(capture_id),
                CodexHostValue::Int(exit_num),
            ],
        )
    }

    pub(crate) fn create_scene_things(&mut self) -> Vec<(usize, CodexScriptInvocation)> {
        let targets = self
            .scene_runtime
            .instances
            .iter()
            .enumerate()
            .filter_map(|(index, instance)| {
                instance
                    .binding
                    .callbacks
                    .iter()
                    .any(|callback| callback.name == "created")
                    .then_some((index, instance.binding.thing_handle))
            })
            .collect::<Vec<_>>();
        targets
            .into_iter()
            .filter_map(|(index, thing_handle)| {
                let thing_guid = i32::try_from(thing_handle).ok()?;
                self.scene_runtime
                    .invoke_callback(
                        &mut self.script_runtime,
                        index,
                        "created",
                        &[CodexHostValue::Int(thing_guid)],
                    )
                    .map(|result| (index, result))
            })
            .collect()
    }

    pub(crate) fn created(&mut self, thing_handle: u32) -> Vec<(usize, CodexScriptInvocation)> {
        let Some(thing_guid) = i32::try_from(thing_handle).ok() else {
            return Vec::new();
        };
        self.invoke_callbacks_for_thing_with_args(
            thing_handle,
            "created",
            &[CodexHostValue::Int(thing_guid)],
        )
    }

    pub(crate) fn destroyed(
        &mut self,
        thing_handle: u32,
        destroyer_guid: i32,
    ) -> Vec<(usize, CodexScriptInvocation)> {
        let Some(thing_guid) = i32::try_from(thing_handle).ok() else {
            return Vec::new();
        };
        self.invoke_callbacks_for_thing_with_args(
            thing_handle,
            "destroyed",
            &[
                CodexHostValue::Int(thing_guid),
                CodexHostValue::Int(destroyer_guid),
            ],
        )
    }

    pub(crate) fn pickup(
        &mut self,
        item_handle: u32,
        picker_guid: i32,
    ) -> Vec<(usize, CodexScriptInvocation)> {
        let Some(item_guid) = i32::try_from(item_handle).ok() else {
            return Vec::new();
        };
        self.invoke_thing_capture_bool_callback(item_handle, "pickup", |capture_id| {
            vec![
                CodexHostValue::Int(item_guid),
                CodexHostValue::Int(picker_guid),
                CodexHostValue::Int(capture_id),
            ]
        })
    }

    pub(crate) fn dropped(
        &mut self,
        item_handle: u32,
        position: [f32; 3],
    ) -> Vec<(usize, CodexScriptInvocation)> {
        let Some(item_guid) = i32::try_from(item_handle).ok() else {
            return Vec::new();
        };
        self.invoke_thing_capture_bool_callback(item_handle, "dropped", |capture_id| {
            vec![
                CodexHostValue::Int(item_guid),
                CodexHostValue::FloatBits(position[0].to_bits()),
                CodexHostValue::FloatBits(position[1].to_bits()),
                CodexHostValue::FloatBits(position[2].to_bits()),
                CodexHostValue::Int(capture_id),
            ]
        })
    }

    pub(crate) fn used(
        &mut self,
        item_handle: u32,
        user_guid: i32,
    ) -> Vec<(usize, CodexScriptInvocation)> {
        let Some(item_guid) = i32::try_from(item_handle).ok() else {
            return Vec::new();
        };
        self.invoke_thing_capture_bool_callback(item_handle, "used", |capture_id| {
            vec![
                CodexHostValue::Int(item_guid),
                CodexHostValue::Int(user_guid),
                CodexHostValue::Int(capture_id),
            ]
        })
    }

    /// Whether a script would be asked if the item may be used by the actor.
    pub(crate) fn asks_about_use(&self, item_handle: u32, actor_handle: u32) -> bool {
        let asks = |handle, callback| {
            !self
                .thing_capture_callback_targets(handle, callback)
                .is_empty()
        };
        asks(item_handle, "canuse") || asks(actor_handle, "actorcanuse")
    }

    pub(crate) fn can_use(
        &mut self,
        item_handle: u32,
        user_guid: i32,
    ) -> Vec<(usize, CodexScriptInvocation)> {
        let Some(item_guid) = i32::try_from(item_handle).ok() else {
            return Vec::new();
        };
        self.invoke_thing_capture_bool_callback(item_handle, "canuse", |capture_id| {
            vec![
                CodexHostValue::Int(item_guid),
                CodexHostValue::Int(user_guid),
                CodexHostValue::Int(capture_id),
            ]
        })
    }

    pub(crate) fn actor_can_use(
        &mut self,
        actor_handle: u32,
        item_guid: i32,
    ) -> Vec<(usize, CodexScriptInvocation)> {
        let Some(actor_guid) = i32::try_from(actor_handle).ok() else {
            return Vec::new();
        };
        self.invoke_thing_capture_bool_callback(actor_handle, "actorcanuse", |capture_id| {
            vec![
                CodexHostValue::Int(actor_guid),
                CodexHostValue::Int(item_guid),
                CodexHostValue::Int(capture_id),
            ]
        })
    }

    pub(crate) fn clicked(
        &mut self,
        thing_handle: u32,
        clicker_guid: i32,
    ) -> Vec<(usize, CodexScriptInvocation)> {
        let Some(thing_guid) = i32::try_from(thing_handle).ok() else {
            return Vec::new();
        };
        self.invoke_thing_capture_callback(thing_handle, "clicked", |capture_id| {
            vec![
                CodexHostValue::Int(thing_guid),
                CodexHostValue::Int(clicker_guid),
                CodexHostValue::Int(capture_id),
            ]
        })
    }

    pub(crate) fn touched(
        &mut self,
        thing_handle: u32,
        toucher_guid: i32,
    ) -> Vec<(usize, CodexScriptInvocation)> {
        let Some(thing_guid) = i32::try_from(thing_handle).ok() else {
            return Vec::new();
        };
        self.invoke_thing_capture_callback(thing_handle, "touched", |capture_id| {
            vec![
                CodexHostValue::Int(thing_guid),
                CodexHostValue::Int(toucher_guid),
                CodexHostValue::Int(capture_id),
            ]
        })
    }

    pub(crate) fn keytag(
        &mut self,
        thing_handle: u32,
        key_tag: i32,
    ) -> Vec<(usize, CodexScriptInvocation)> {
        let Some(thing_guid) = i32::try_from(thing_handle).ok() else {
            return Vec::new();
        };
        self.invoke_thing_capture_callback(thing_handle, "keytag", |capture_id| {
            vec![
                CodexHostValue::Int(thing_guid),
                CodexHostValue::Int(key_tag),
                CodexHostValue::Int(capture_id),
            ]
        })
    }

    pub(crate) fn beginswing(
        &mut self,
        actor_handle: u32,
        target_guid: i32,
        swing_duration_ms: i32,
    ) -> Vec<(usize, CodexScriptInvocation)> {
        let Some(actor_guid) = i32::try_from(actor_handle).ok() else {
            return Vec::new();
        };
        self.invoke_thing_capture_callback(actor_handle, "beginswing", |capture_id| {
            vec![
                CodexHostValue::Int(actor_guid),
                CodexHostValue::Int(target_guid),
                CodexHostValue::Int(swing_duration_ms),
                CodexHostValue::Int(capture_id),
            ]
        })
    }

    /// The scripts watching an actor hear how its drinking from another goes.
    pub(crate) fn actorfeed(
        &mut self,
        actor_handle: u32,
        target_guid: i32,
        status: i32,
    ) -> Vec<(usize, CodexScriptInvocation)> {
        let Ok(actor_guid) = i32::try_from(actor_handle) else {
            return Vec::new();
        };
        self.invoke_thing_capture_callback(actor_handle, "actorfeed", |capture_id| {
            vec![
                CodexHostValue::Int(actor_guid),
                CodexHostValue::Int(target_guid),
                CodexHostValue::Int(status),
                CodexHostValue::Int(capture_id),
            ]
        })
    }

    pub(crate) fn entered(
        &mut self,
        thing_handle: u32,
        cause_guid: i32,
    ) -> Vec<(usize, CodexScriptInvocation)> {
        let Some(thing_guid) = i32::try_from(thing_handle).ok() else {
            return Vec::new();
        };
        self.invoke_thing_capture_callback(thing_handle, "entered", |capture_id| {
            vec![
                CodexHostValue::Int(thing_guid),
                CodexHostValue::Int(cause_guid),
                CodexHostValue::Int(capture_id),
            ]
        })
    }

    pub(crate) fn exited(
        &mut self,
        thing_handle: u32,
        cause_guid: i32,
    ) -> Vec<(usize, CodexScriptInvocation)> {
        let Some(thing_guid) = i32::try_from(thing_handle).ok() else {
            return Vec::new();
        };
        self.invoke_thing_capture_callback(thing_handle, "exited", |capture_id| {
            vec![
                CodexHostValue::Int(thing_guid),
                CodexHostValue::Int(cause_guid),
                CodexHostValue::Int(capture_id),
            ]
        })
    }

    pub(crate) fn triggered(
        &mut self,
        thing_handle: u32,
        triggerer_guid: i32,
        trigger_id: i32,
        params: [u32; 4],
    ) -> Vec<(usize, CodexScriptInvocation)> {
        let Some(thing_guid) = i32::try_from(thing_handle).ok() else {
            return Vec::new();
        };
        self.invoke_thing_capture_callback(thing_handle, "triggered", |capture_id| {
            vec![
                CodexHostValue::Int(thing_guid),
                CodexHostValue::Int(triggerer_guid),
                CodexHostValue::Int(trigger_id),
                CodexHostValue::FloatBits(params[0]),
                CodexHostValue::FloatBits(params[1]),
                CodexHostValue::FloatBits(params[2]),
                CodexHostValue::FloatBits(params[3]),
                CodexHostValue::Int(capture_id),
            ]
        })
    }

    pub(crate) fn arrived(
        &mut self,
        thing_handle: u32,
        frame_num: i32,
    ) -> Vec<(usize, CodexScriptInvocation)> {
        let Some(thing_guid) = i32::try_from(thing_handle).ok() else {
            return Vec::new();
        };
        self.script_runtime
            .host_mut()
            .set_thing_current_frame(thing_guid, frame_num);
        self.invoke_thing_capture_callback(thing_handle, "arrived", |capture_id| {
            vec![
                CodexHostValue::Int(thing_guid),
                CodexHostValue::Int(frame_num),
                CodexHostValue::Int(capture_id),
            ]
        })
    }

    pub fn killed(
        &mut self,
        thing_handle: u32,
        killer_guid: i32,
    ) -> Vec<(usize, CodexScriptInvocation)> {
        let Some(thing_guid) = i32::try_from(thing_handle).ok() else {
            return Vec::new();
        };
        self.invoke_thing_capture_callback(thing_handle, "killed", |capture_id| {
            vec![
                CodexHostValue::Int(thing_guid),
                CodexHostValue::Int(killer_guid),
                CodexHostValue::Int(capture_id),
            ]
        })
    }

    pub(crate) fn damaged_filtered(
        &mut self,
        thing_handle: u32,
        damager_guid: i32,
        damage_amount: f32,
        damage_type: i32,
    ) -> (f32, Vec<(usize, CodexScriptInvocation)>) {
        let Some(thing_guid) = i32::try_from(thing_handle).ok() else {
            return (damage_amount, Vec::new());
        };
        let mut damage = damage_amount;
        let mut invocations = Vec::new();
        for (index, capture_id) in self.thing_capture_callback_targets(thing_handle, "damaged") {
            let args = [
                CodexHostValue::Int(thing_guid),
                CodexHostValue::Int(damager_guid),
                CodexHostValue::FloatBits(damage.to_bits()),
                CodexHostValue::Int(damage_type),
                CodexHostValue::Int(capture_id),
            ];
            let Some(invocation) = self.scene_runtime.invoke_callback(
                &mut self.script_runtime,
                index,
                "damaged",
                &args,
            ) else {
                continue;
            };
            if let Some(CodexHostValue::FloatBits(bits)) = invocation.return_value {
                damage = f32::from_bits(bits);
            }
            invocations.push((index, invocation));
            if damage < 0.0 {
                return (0.0, invocations);
            }
        }
        (damage, invocations)
    }

    pub(crate) fn soaked_filtered(
        &mut self,
        thing_handle: u32,
        cause_guid: i32,
        damage_amount: f32,
        damage_type: i32,
        soak_amount: f32,
    ) -> (f32, Vec<(usize, CodexScriptInvocation)>) {
        let Some(thing_guid) = i32::try_from(thing_handle).ok() else {
            return (soak_amount, Vec::new());
        };
        let mut soak = soak_amount;
        let mut invocations = Vec::new();
        for (index, capture_id) in self.thing_capture_callback_targets(thing_handle, "soaked") {
            let args = [
                CodexHostValue::Int(thing_guid),
                CodexHostValue::Int(cause_guid),
                CodexHostValue::FloatBits(damage_amount.to_bits()),
                CodexHostValue::Int(damage_type),
                CodexHostValue::FloatBits(soak.to_bits()),
                CodexHostValue::Int(capture_id),
            ];
            let Some(invocation) = self.scene_runtime.invoke_callback(
                &mut self.script_runtime,
                index,
                "soaked",
                &args,
            ) else {
                continue;
            };
            if let Some(CodexHostValue::FloatBits(bits)) = invocation.return_value {
                soak = f32::from_bits(bits);
            }
            invocations.push((index, invocation));
        }
        (soak, invocations)
    }

    pub(crate) fn actor_cast(
        &mut self,
        actor_handle: u32,
        discipline_name: &str,
        level: i32,
        cast_num: i32,
    ) -> Vec<(usize, CodexScriptInvocation)> {
        let Some(actor_guid) = i32::try_from(actor_handle).ok() else {
            return Vec::new();
        };
        let discipline_name_handle = self
            .script_runtime
            .register_host_string("actorcast", discipline_name);
        self.invoke_thing_capture_callback(actor_handle, "actorcast", |capture_id| {
            vec![
                CodexHostValue::Int(actor_guid),
                CodexHostValue::Object(discipline_name_handle),
                CodexHostValue::Int(level),
                CodexHostValue::Int(cast_num),
                CodexHostValue::Int(capture_id),
            ]
        })
    }

    pub(crate) fn actor_unstill(
        &mut self,
        thing_handle: u32,
    ) -> Vec<(usize, CodexScriptInvocation)> {
        let Some(thing_guid) = i32::try_from(thing_handle).ok() else {
            return Vec::new();
        };
        self.invoke_thing_capture_callback(thing_handle, "actorunstill", |capture_id| {
            vec![
                CodexHostValue::Int(thing_guid),
                CodexHostValue::Int(capture_id),
            ]
        })
    }

    pub(crate) fn actor_still(&mut self, thing_handle: u32) -> Vec<(usize, CodexScriptInvocation)> {
        let Some(thing_guid) = i32::try_from(thing_handle).ok() else {
            return Vec::new();
        };
        self.invoke_thing_capture_callback(thing_handle, "actorstill", |capture_id| {
            vec![
                CodexHostValue::Int(thing_guid),
                CodexHostValue::Int(capture_id),
            ]
        })
    }

    pub(crate) fn awaken(
        &mut self,
        actor_handle: u32,
        awakener_guid: i32,
    ) -> Vec<(usize, CodexScriptInvocation)> {
        let Some(actor_guid) = i32::try_from(actor_handle).ok() else {
            return Vec::new();
        };
        self.invoke_thing_capture_callback(actor_handle, "awaken", |capture_id| {
            vec![
                CodexHostValue::Int(actor_guid),
                CodexHostValue::Int(awakener_guid),
                CodexHostValue::Int(capture_id),
            ]
        })
    }

    pub fn text_ended(
        &mut self,
        script_guid: i32,
        actor_guid: i32,
    ) -> Vec<(usize, CodexScriptInvocation)> {
        if script_guid == 0 || actor_guid == 0 {
            return Vec::new();
        }
        let mut invocations = Vec::new();
        let script_handle = u32::try_from(script_guid).ok();
        if let Some(script_handle) = script_handle
            && let Some((index, _)) =
                self.scene_runtime
                    .instances
                    .iter()
                    .enumerate()
                    .find(|(_, instance)| {
                        instance.script_handle == script_handle
                            && instance
                                .binding
                                .callbacks
                                .iter()
                                .any(|callback| callback.name == "textended")
                    })
            && let Some(invocation) = self.scene_runtime.invoke_callback(
                &mut self.script_runtime,
                index,
                "textended",
                &[CodexHostValue::Int(actor_guid)],
            )
        {
            invocations.push((index, invocation));
        }

        let mut capture_targets = BTreeSet::new();
        for capture in self
            .script_runtime
            .host()
            .capture_entries_for_thing(actor_guid)
        {
            let Ok(capture_script_handle) = u32::try_from(capture.script_guid) else {
                continue;
            };
            if Some(capture_script_handle) == script_handle {
                continue;
            }
            let Some((index, _)) =
                self.scene_runtime
                    .instances
                    .iter()
                    .enumerate()
                    .find(|(_, instance)| {
                        instance.script_handle == capture_script_handle
                            && instance
                                .binding
                                .callbacks
                                .iter()
                                .any(|callback| callback.name == "textended")
                    })
            else {
                continue;
            };
            capture_targets.insert(index);
        }
        for index in capture_targets {
            if let Some(invocation) = self.scene_runtime.invoke_callback(
                &mut self.script_runtime,
                index,
                "textended",
                &[CodexHostValue::Int(actor_guid)],
            ) {
                invocations.push((index, invocation));
            }
        }
        invocations
    }

    pub fn hit(
        &mut self,
        thing_handle: u32,
        damager_guid: i32,
        damaged_guid: i32,
        damage_amount: f32,
    ) -> Vec<(usize, CodexScriptInvocation)> {
        if i32::try_from(thing_handle).is_err() {
            return Vec::new();
        };
        self.invoke_thing_capture_callback(thing_handle, "hit", |capture_id| {
            vec![
                CodexHostValue::Int(damager_guid),
                CodexHostValue::Int(damaged_guid),
                CodexHostValue::FloatBits(damage_amount.to_bits()),
                CodexHostValue::Int(capture_id),
            ]
        })
    }

    pub(crate) fn transient_hit(
        &mut self,
        class_name: &str,
        damager_guid: i32,
        damaged_guid: i32,
        damage_amount: f32,
    ) -> Option<CodexScriptInvocation> {
        let descriptor = CALLBACKS
            .iter()
            .find(|(name, descriptor, _)| {
                *name == "hit" && self.script_runtime.has_method(class_name, name, descriptor)
            })
            .map(|(_, descriptor, _)| *descriptor)?;
        let script_handle = self.script_runtime.allocate_object_handle();
        if let Ok(script_guid) = i32::try_from(script_handle) {
            self.script_runtime.set_object_int_field(
                script_handle,
                "Codex",
                "guid",
                "I",
                script_guid,
            );
        }
        if let Some(constructor_descriptor) = script_constructor(&self.script_runtime, class_name) {
            let args = default_constructor_args(&constructor_descriptor);
            let args = constructor_host_args(&mut self.script_runtime, class_name, &args);
            let _ = self.script_runtime.invoke_instance(
                class_name,
                "<init>",
                &constructor_descriptor,
                script_handle,
                &args,
            );
        }
        self.script_runtime.invoke_instance(
            class_name,
            "hit",
            descriptor,
            script_handle,
            &[
                CodexHostValue::Int(damager_guid),
                CodexHostValue::Int(damaged_guid),
                CodexHostValue::FloatBits(damage_amount.to_bits()),
                CodexHostValue::Int(0),
            ],
        )
    }

    pub(crate) fn start_actor_effect(
        &mut self,
        class_name: &str,
        actor_guid: i32,
        effect_guid: i32,
        creator_guid: i32,
        duration: i32,
    ) -> Option<(usize, CodexScriptInvocation)> {
        let actor_handle = u32::try_from(actor_guid).unwrap_or(0);
        let instance_index = self.instantiate_transient_script(class_name, actor_handle)?;
        let invocation = self.scene_runtime.invoke_callback(
            &mut self.script_runtime,
            instance_index,
            "effectstarted",
            &[
                CodexHostValue::Int(actor_guid),
                CodexHostValue::Int(effect_guid),
                CodexHostValue::Int(creator_guid),
                CodexHostValue::Int(duration),
            ],
        );
        let Some(invocation) = invocation else {
            self.deactivate_transient_script(instance_index);
            return None;
        };
        Some((instance_index, invocation))
    }

    pub(crate) fn end_actor_effect(
        &mut self,
        instance_index: usize,
        actor_guid: i32,
        effect_guid: i32,
        creator_guid: i32,
        reason: i32,
    ) -> Option<CodexScriptInvocation> {
        let invocation = self.scene_runtime.invoke_callback(
            &mut self.script_runtime,
            instance_index,
            "effectended",
            &[
                CodexHostValue::Int(actor_guid),
                CodexHostValue::Int(effect_guid),
                CodexHostValue::Int(creator_guid),
                CodexHostValue::Int(reason),
            ],
        );
        if invocation.is_some() {
            self.deactivate_transient_script(instance_index);
        }
        invocation
    }

    fn script_has_callback(&self, instance_index: usize, name: &str) -> bool {
        self.scene_runtime
            .instances
            .get(instance_index)
            .is_some_and(|script| script.binding.callbacks.iter().any(|c| c.name == name))
    }

    /// What a script's own save callback writes, or `None` when it cannot run. A script
    /// without one has nothing to write.
    pub(crate) fn save_script_data(&mut self, instance_index: usize) -> Option<Vec<u8>> {
        if !self.script_has_callback(instance_index, "save") {
            return Some(Vec::new());
        }
        self.script_runtime.host_mut().save_stream = Some(Vec::new());
        let call = self.scene_runtime.invoke_callback(
            &mut self.script_runtime,
            instance_index,
            "save",
            &[CodexHostValue::Int(0)],
        );
        let data = self.script_runtime.host_mut().save_stream.take()?;
        (call?.exit == re_codex::CodexScriptExit::ReturnedVoid).then_some(data)
    }

    /// Hands a script what its save callback wrote. The script is left as it was unless its
    /// restore callback runs to the end and reads all of it.
    pub(crate) fn restore_script_data(&mut self, instance_index: usize, data: &[u8]) -> bool {
        if data.is_empty() && !self.script_has_callback(instance_index, "restore") {
            return true;
        }
        let mut vm = self.script_runtime.clone();
        vm.host_mut().restore_stream = Some(re_save::nsw::ScriptInput::new(data.to_vec()));
        let result = self.scene_runtime.invoke_callback(
            &mut vm,
            instance_index,
            "restore",
            &[CodexHostValue::Int(0)],
        );
        let read_all = vm
            .host_mut()
            .restore_stream
            .take()
            .is_some_and(|stream| stream.complete());
        let restored =
            result.is_some_and(|r| r.exit == re_codex::CodexScriptExit::ReturnedVoid) && read_all;
        if restored {
            self.script_runtime = vm;
        }
        restored
    }

    pub(crate) fn discard_actor_effect(&mut self, instance_index: usize) {
        self.deactivate_transient_script(instance_index);
    }

    pub(crate) fn instantiate_transient_script(
        &mut self,
        class_name: &str,
        thing_handle: u32,
    ) -> Option<usize> {
        self.instantiate_thing_script(class_name, thing_handle, false)
    }

    pub(crate) fn instantiate_thing_script(
        &mut self,
        class_name: &str,
        thing_handle: u32,
        direct: bool,
    ) -> Option<usize> {
        if !self.script_runtime.has_class(class_name) {
            return None;
        }
        let constructor_descriptor = script_constructor(&self.script_runtime, class_name);
        let constructor_args = constructor_descriptor
            .as_deref()
            .map(default_constructor_args)
            .unwrap_or_default();
        let callbacks = callbacks_for_class(&self.script_runtime, class_name);
        if callbacks.is_empty() {
            return None;
        }
        let script_handle = self.script_runtime.allocate_object_handle();
        if let Ok(script_guid) = i32::try_from(script_handle) {
            self.script_runtime.set_object_int_field(
                script_handle,
                "Codex",
                "guid",
                "I",
                script_guid,
            );
            self.script_runtime
                .host_mut()
                .register_thing_kind(script_guid, RuntimeThingKind::Thing);
            let thing_guid = i32::try_from(thing_handle).unwrap_or(0);
            self.script_runtime.host_mut().register_script_instance(
                script_guid,
                class_name.to_owned(),
                thing_guid,
                direct,
                callbacks.iter().map(|callback| callback.name.clone()),
            );
        }
        let constructor = constructor_descriptor.as_ref().and_then(|descriptor| {
            let args =
                constructor_host_args(&mut self.script_runtime, class_name, &constructor_args);
            self.script_runtime.invoke_instance(
                class_name,
                "<init>",
                descriptor,
                script_handle,
                &args,
            )
        });
        let instance_index = self.scene_runtime.instances.len();
        self.scene_runtime.instances.push(CodexSceneScriptInstance {
            binding: CodexSceneScriptBinding {
                scene_name: self.scene_runtime.plan.scene_name.clone(),
                thing_index: usize::MAX,
                thing_handle,
                class_name: class_name.to_owned(),
                source: CodexSceneScriptSource::TemplateRecord,
                constructor_descriptor,
                constructor_args,
                callbacks,
            },
            script_handle,
            constructor,
        });
        Some(instance_index)
    }

    pub(crate) fn deactivate_transient_script(&mut self, instance_index: usize) {
        if let Some(instance) = self.scene_runtime.instances.get_mut(instance_index) {
            if let Ok(script_guid) = i32::try_from(instance.script_handle) {
                self.script_runtime
                    .host_mut()
                    .deactivate_script_instance(script_guid);
            }
            instance.binding.callbacks.clear();
        }
    }

    pub(crate) fn conversation_ended(
        &mut self,
        script_guid: i32,
        starter_guid: i32,
        aborted: bool,
        return_value: i32,
    ) -> Vec<(usize, CodexScriptInvocation)> {
        let Some(script_handle) = u32::try_from(script_guid).ok() else {
            return Vec::new();
        };
        let indices = self
            .scene_runtime
            .instances
            .iter()
            .enumerate()
            .filter_map(|(index, instance)| {
                (instance.script_handle == script_handle
                    && instance
                        .binding
                        .callbacks
                        .iter()
                        .any(|callback| callback.name == "convended"))
                .then_some(index)
            })
            .collect::<Vec<_>>();
        indices
            .into_iter()
            .filter_map(|index| {
                self.scene_runtime
                    .invoke_callback(
                        &mut self.script_runtime,
                        index,
                        "convended",
                        &[
                            CodexHostValue::Int(starter_guid),
                            CodexHostValue::Boolean(aborted),
                            CodexHostValue::Int(return_value),
                        ],
                    )
                    .map(|result| (index, result))
            })
            .collect()
    }

    pub(crate) fn conversation_reached(
        &mut self,
        script_guid: i32,
        args: [i32; 5],
    ) -> Vec<(usize, CodexScriptInvocation)> {
        self.invoke_script_direct_callback(script_guid, "convreached", args)
    }

    pub(crate) fn conversation_chosen(
        &mut self,
        script_guid: i32,
        args: [i32; 5],
    ) -> Vec<(usize, CodexScriptInvocation)> {
        self.invoke_script_direct_callback(script_guid, "convchosen", args)
    }

    pub(crate) fn buy_sell_ended(
        &mut self,
        script_guid: i32,
        aborted: bool,
    ) -> Vec<(usize, CodexScriptInvocation)> {
        let Some(script_handle) = u32::try_from(script_guid).ok() else {
            return Vec::new();
        };
        let indices = self
            .scene_runtime
            .instances
            .iter()
            .enumerate()
            .filter_map(|(index, instance)| {
                (instance.script_handle == script_handle
                    && instance
                        .binding
                        .callbacks
                        .iter()
                        .any(|callback| callback.name == "buysellended"))
                .then_some(index)
            })
            .collect::<Vec<_>>();
        indices
            .into_iter()
            .filter_map(|index| {
                self.scene_runtime
                    .invoke_callback(
                        &mut self.script_runtime,
                        index,
                        "buysellended",
                        &[CodexHostValue::Boolean(aborted)],
                    )
                    .map(|result| (index, result))
            })
            .collect()
    }

    pub(crate) fn buy_sell_query(
        &mut self,
        script_guid: i32,
        buying: bool,
        item_guid: i32,
    ) -> bool {
        let Some(script_handle) = u32::try_from(script_guid).ok() else {
            return true;
        };
        let Some(index) =
            self.scene_runtime
                .instances
                .iter()
                .enumerate()
                .find_map(|(index, instance)| {
                    (instance.script_handle == script_handle
                        && instance
                            .binding
                            .callbacks
                            .iter()
                            .any(|callback| callback.name == "buysellquery"))
                    .then_some(index)
                })
        else {
            // Returns true when the class has no buysellquery callback.
            return true;
        };
        self.scene_runtime
            .invoke_callback(
                &mut self.script_runtime,
                index,
                "buysellquery",
                &[
                    CodexHostValue::Boolean(buying),
                    CodexHostValue::Int(item_guid),
                ],
            )
            .and_then(|invocation| invocation.return_value)
            .is_none_or(|value| {
                matches!(
                    value,
                    CodexHostValue::Boolean(true) | CodexHostValue::Int(1)
                )
            })
    }

    pub(crate) fn path_ended(
        &mut self,
        script_guid: i32,
        client_guid: i32,
    ) -> Vec<(usize, CodexScriptInvocation)> {
        let Some(script_handle) = u32::try_from(script_guid).ok() else {
            return Vec::new();
        };
        let indices = self
            .scene_runtime
            .instances
            .iter()
            .enumerate()
            .filter_map(|(index, instance)| {
                (instance.script_handle == script_handle
                    && instance
                        .binding
                        .callbacks
                        .iter()
                        .any(|callback| callback.name == "pathended"))
                .then_some(index)
            })
            .collect::<Vec<_>>();
        indices
            .into_iter()
            .filter_map(|index| {
                self.scene_runtime
                    .invoke_callback(
                        &mut self.script_runtime,
                        index,
                        "pathended",
                        &[CodexHostValue::Int(client_guid)],
                    )
                    .map(|result| (index, result))
            })
            .collect()
    }
}
