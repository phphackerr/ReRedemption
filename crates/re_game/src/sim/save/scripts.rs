//! Snapshot script state without changing the live VM.
use super::*;
use re_save::nsw::{Capture, ScriptArgument, ScriptState, Timer};

pub(super) fn capture(
    session: &mut crate::CodexSceneSession,
    id: u32,
    source: Option<&re_formats::NsdThing>,
    next_script: &mut u32,
) -> Option<ScriptState> {
    let (n, inst) = session
        .scene_runtime
        .instances
        .iter()
        .enumerate()
        .find(|(_, i)| i.binding.thing_handle == id)?;
    let binding = &inst.binding;
    let class_name = binding.class_name.clone();
    let mut arguments = Vec::new();
    let parameters = binding
        .constructor_descriptor
        .as_deref()
        .and_then(re_codex::parse_codex_method_descriptor)
        .map(|descriptor| descriptor.parameters)
        .unwrap_or_default();
    use crate::CodexSceneConstructorArg::*;
    for (arg_index, arg) in binding.constructor_args.iter().enumerate() {
        let (kind, value) = match arg {
            Int(i) => (1, *i as u32),
            Boolean(b) => (1, u32::from(*b)),
            FloatBits(f) => (2, *f),
            SceneThing { thing_handle, .. } => (8, *thing_handle),
            String(s) => {
                arguments.push(ScriptArgument::Text(s.clone()));
                continue;
            }
            Null if parameters
                .get(arg_index)
                .is_some_and(|parameter| parameter.class_name == "java/lang/String") =>
            {
                arguments.push(ScriptArgument::Text(std::string::String::new()));
                continue;
            }
            Null => (8, 0),
            Long(i) => (1, *i as u32),
            DoubleBits(f) => (2, (f64::from_bits(*f) as f32).to_bits()),
        };
        let kind = source
            .and_then(|s| s.codex_params.get(arg_index))
            .map_or(kind, |p| p.param_type);

        arguments.push(ScriptArgument::Value { kind, value });
    }
    let data = save_data(session, n).unwrap_or_default();
    Some(ScriptState {
        guid: take(next_script),
        class_name,
        arguments,
        data,
    })
}

fn save_data(session: &mut crate::CodexSceneSession, n: usize) -> Option<Vec<u8>> {
    session.save_script_data(n)
}

fn take(next: &mut u32) -> u32 {
    let guid = *next;
    *next += 1;
    guid
}

struct Binding {
    object: usize,
    layer: usize,
    instance: usize,
    guid: u32,
    handle: i32,
}
fn bindings(
    runtime: &GameRuntime,
    world: &nsw::NswFile,
    ids: &BTreeMap<u32, i32>,
) -> (BTreeMap<u32, i32>, Vec<Binding>) {
    let mut targets = BTreeMap::new();
    let mut bindings = Vec::new();
    for (i, obj) in world.objects.iter().enumerate() {
        let Some((layer, id)) =
            restore_world::resolve(runtime, obj).or_else(|| ids.get(&obj.guid).map(|&id| (0, id)))
        else {
            continue;
        };
        targets.insert(obj.guid, id);
        let Some(script) = &obj.script else {
            continue;
        };
        if let Some((n, inst)) = runtime.sessions[layer]
            .session
            .scene_runtime
            .instances
            .iter()
            .enumerate()
            .find(|(_, inst)| {
                inst.binding.thing_handle == id as u32
                    && inst
                        .binding
                        .class_name
                        .eq_ignore_ascii_case(&script.class_name)
            })
        {
            bindings.push(Binding {
                object: i,
                layer,
                instance: n,
                guid: script.guid,
                handle: inst.script_handle as i32,
            });
        }
    }
    (targets, bindings)
}
pub(super) fn restore(runtime: &mut GameRuntime, world: &nsw::NswFile) {
    let (targets, bindings) = bindings(runtime, world, &runtime.saved_spawns);
    let mut restored = Vec::new();
    for Binding {
        object: i,
        layer,
        instance: n,
        guid,
        handle,
    } in bindings
    {
        let session = &mut runtime.sessions[layer].session;
        let data = &world.objects[i].script.as_ref().unwrap().data;
        if !data.is_empty()
            || session.scene_runtime.instances[n]
                .binding
                .callbacks
                .iter()
                .any(|c| c.name == "restore")
        {
            if !session.restore_script_data(n, data) {
                runtime.unresolved_scripts.insert(guid);
                continue;
            }
            runtime.unresolved_scripts.remove(&guid);
        }
        session.script_runtime.host_mut().replace_script_events(
            handle,
            world
                .timers
                .iter()
                .filter(|t| t.script == guid)
                .map(|t| (t.id, t.delay_ms, t.params)),
            world
                .captures
                .iter()
                .filter(|c| c.script == guid)
                .filter_map(|c| Some((*targets.get(&c.target)?, c.id))),
        );
        restored.push((layer, n));
    }
    for (layer, n) in restored {
        let session = &mut runtime.sessions[layer].session;
        session.scene_runtime.invoke_callback(
            &mut session.script_runtime,
            n,
            "restored",
            &[crate::CodexHostValue::Int(0)],
        );
    }
    for layer in 0..runtime.sessions.len() {
        let (_, updates) = runtime.apply_new_world_commands_for_session(layer);
        runtime.initial_render_updates.extend(updates);
    }
}

/// Brings the scripts, timers and captures of a saved world up to what runs now. Gives the
/// scripts of the things in `added`, by the guids of the things.
pub(super) fn refresh(
    runtime: &GameRuntime,
    world: &mut nsw::NswFile,
    ids: &BTreeMap<u32, i32>,
    added: &BTreeMap<u32, i32>,
    removed: &BTreeSet<u32>,
    next_script: &mut u32,
) -> BTreeMap<u32, ScriptState> {
    let (mut targets, bindings) = bindings(runtime, world, ids);
    targets.extend(added);
    let mut sessions: Vec<_> = runtime.sessions.iter().map(|s| s.session.clone()).collect();
    let mut owners = BTreeMap::new();
    let mut changed = BTreeSet::new();
    for Binding {
        object: i,
        layer,
        instance: n,
        guid,
        handle,
    } in bindings
    {
        let obj = &mut world.objects[i];
        if removed.contains(&obj.guid) {
            changed.insert(guid);
            continue;
        }
        if runtime.unresolved_scripts.contains(&guid) {
            continue;
        }
        let script = obj.script.as_mut().unwrap();
        if let Some(data) = save_data(&mut sessions[layer], n) {
            script.data = data;
        } else if !script.data.is_empty() {
            continue;
        }
        owners.insert((layer, handle), guid);
        changed.insert(guid);
    }
    let mut made = BTreeMap::new();
    for (&guid, &id) in added {
        for (layer, session) in sessions.iter_mut().enumerate() {
            let Some(handle) = session
                .scene_runtime
                .instances
                .iter()
                .find(|i| i.binding.thing_handle == id as u32)
                .map(|i| i.script_handle as i32)
            else {
                continue;
            };
            if let Some(script) = capture(session, id as u32, None, next_script) {
                owners.insert((layer, handle), script.guid);
                made.insert(guid, script);
                break;
            }
        }
    }
    world.timers.retain(|t| !changed.contains(&t.script));
    world
        .captures
        .retain(|c| !changed.contains(&c.script) && !removed.contains(&c.target));
    for (layer, s) in runtime.sessions.iter().enumerate() {
        let host = s.session.script_runtime.host();
        for t in host.timer_entries() {
            if let Some(&script) = owners.get(&(layer, t.script_guid)) {
                world.timers.push(Timer {
                    script,
                    id: t.timer_id,
                    delay_ms: t.delay_ms.max(0) as u32,
                    params: t.params,
                });
            }
        }
        for (&target, &id) in &targets {
            if removed.contains(&target) {
                continue;
            }
            for c in host.capture_entries_for_thing(id) {
                if let Some(&script) = owners.get(&(layer, c.script_guid)) {
                    world.captures.push(Capture {
                        target,
                        script,
                        id: c.capture_id,
                    });
                }
            }
        }
    }
    made
}
