//! Scene script bindings and loading.

use super::*;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodexSceneScriptSource {
    CodexParam,
    TemplateRecord,
    /// The script class of the thing's template.
    Template,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodexSceneScriptBinding {
    pub scene_name: String,
    pub thing_index: usize,
    pub thing_handle: u32,
    pub class_name: String,
    pub source: CodexSceneScriptSource,
    pub constructor_descriptor: Option<String>,
    pub constructor_args: Vec<CodexSceneConstructorArg>,
    pub callbacks: Vec<CodexSceneCallback>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CodexSceneConstructorArg {
    SceneThing {
        thing_index: usize,
        thing_handle: u32,
        class_name: String,
    },
    Int(i32),
    Long(i64),
    FloatBits(u32),
    DoubleBits(u64),
    Boolean(bool),
    String(String),
    Null,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodexSceneCastIdBinding {
    pub(crate) cast_id: String,
    pub thing_index: usize,
    pub thing_handle: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CodexSceneScriptPlan {
    pub scene_name: String,
    pub thing_count: usize,
    /// The guid of each thing of this scene, by index. Empty until the scene's things are
    /// given guids; till then each goes by its index plus one.
    pub thing_handles: Vec<u32>,
    pub cast_id_bindings: Vec<CodexSceneCastIdBinding>,
    /// Per thing: the template name and the description key the scene gives that one thing,
    /// if any.
    pub thing_template_names: Vec<Option<String>>,
    pub thing_description_keys: Vec<Option<String>>,
    pub(crate) thing_frame_positions: Vec<Vec<[u32; 3]>>,
    pub(crate) thing_frame_aux_vectors: Vec<Vec<[u32; 3]>>,
    pub script_bindings: Vec<CodexSceneScriptBinding>,
    pub codex_param_candidate_count: usize,
    pub template_record_candidate_count: usize,
    pub unresolved_candidate_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodexSceneScriptInstance {
    pub binding: CodexSceneScriptBinding,
    pub script_handle: u32,
    pub(crate) constructor: Option<CodexScriptInvocation>,
}

pub fn build_codex_scene_script_plan(
    provider: &AssetProvider,
    runtime: &CodexScriptRuntime,
    scene_path: &str,
) -> Result<CodexSceneScriptPlan, DataError> {
    build_codex_scene_script_plan_with_actor_names(
        provider,
        runtime,
        scene_path,
        &BTreeMap::new(),
        &BTreeMap::new(),
    )
}

/// Builds the scene plan and registers each actor under the name its template gives it, so
/// `GuidFromCastID("Anezka")` finds the actor whose template names her. `actor_cast_names` maps
/// lowercase template names to actor names. `template_script_classes` maps lowercase template
/// names to the script class the template gives its things.
pub fn build_codex_scene_script_plan_with_actor_names(
    provider: &AssetProvider,
    runtime: &CodexScriptRuntime,
    scene_path: &str,
    actor_cast_names: &BTreeMap<String, String>,
    template_script_classes: &BTreeMap<String, String>,
) -> Result<CodexSceneScriptPlan, DataError> {
    let blob = provider.open(scene_path, AssetClass::Scene)?;
    let scene = parse_nsd(&blob.resolved_path, &blob.bytes)?;
    let mut plan = build_codex_scene_script_plan_from_scene(runtime, &scene);
    append_template_script_bindings(runtime, &scene, template_script_classes, &mut plan);
    prepend_actor_cast_name_bindings(&scene.things, actor_cast_names, &mut plan);
    Ok(plan)
}

/// A scene thing the scene gives no script runs the one its template names (the haven vault's
/// chest, for one).
pub(crate) fn append_template_script_bindings(
    runtime: &CodexScriptRuntime,
    scene: &NsdScene,
    template_script_classes: &BTreeMap<String, String>,
    plan: &mut CodexSceneScriptPlan,
) {
    if template_script_classes.is_empty() {
        return;
    }
    let scripted = plan
        .script_bindings
        .iter()
        .map(|binding| binding.thing_index)
        .collect::<BTreeSet<_>>();
    for (thing_index, thing) in scene.things.iter().enumerate() {
        if scripted.contains(&thing_index) {
            continue;
        }
        let Some(class_name) = plan
            .thing_template_names
            .get(thing_index)
            .and_then(Option::as_deref)
            .and_then(|template| template_script_classes.get(&template.to_ascii_lowercase()))
        else {
            continue;
        };
        append_binding_for_candidate(
            runtime,
            scene,
            thing_index,
            thing,
            class_name,
            CodexSceneScriptSource::Template,
            &mut BTreeSet::new(),
            &mut plan.script_bindings,
        );
    }
    plan.script_bindings
        .sort_by_key(|binding| binding.thing_index);
}

/// Actor names come first so they win over the template-string aliases when both match.
pub(crate) fn prepend_actor_cast_name_bindings(
    things: &[NsdThing],
    actor_cast_names: &BTreeMap<String, String>,
    plan: &mut CodexSceneScriptPlan,
) {
    if actor_cast_names.is_empty() {
        return;
    }
    let mut actor_bindings = Vec::new();
    for (thing_index, thing) in things.iter().enumerate() {
        let cast_name = template_record_cast_id_candidates(thing)
            .iter()
            .find_map(|candidate| actor_cast_names.get(&candidate.to_ascii_lowercase()));
        if let Some(cast_name) = cast_name.filter(|name| !name.is_empty()) {
            actor_bindings.push(CodexSceneCastIdBinding {
                cast_id: cast_name.clone(),
                thing_index,
                thing_handle: plan.thing_handle(thing_index),
            });
        }
    }
    actor_bindings.append(&mut plan.cast_id_bindings);
    plan.cast_id_bindings = actor_bindings;
}

/// Scene thing record holding the key of the thing's description (its display name).
pub(crate) const SCENE_THING_DESCRIPTION_RECORD: u32 = 0x52;

/// The last non-empty string a scene thing stores in records of `record_type`.
pub(crate) fn scene_thing_record_string(thing: &NsdThing, record_type: u32) -> Option<String> {
    thing
        .template_records
        .iter()
        .rev()
        .filter(|record| record.record_type == record_type)
        .map(|record| record.payload_string.trim_matches(char::from(0)).trim())
        .find(|value| !value.is_empty())
        .map(str::to_owned)
}

pub(crate) fn build_codex_scene_script_plan_from_scene(
    runtime: &CodexScriptRuntime,
    scene: &NsdScene,
) -> CodexSceneScriptPlan {
    let mut plan = CodexSceneScriptPlan {
        scene_name: scene.name.clone(),
        thing_count: scene.things.len(),
        thing_handles: Vec::new(),
        thing_template_names: scene
            .things
            .iter()
            .map(|thing| scene_thing_record_string(thing, 0))
            .collect(),
        thing_description_keys: scene
            .things
            .iter()
            .map(|thing| scene_thing_record_string(thing, SCENE_THING_DESCRIPTION_RECORD))
            .collect(),
        thing_frame_positions: scene
            .things
            .iter()
            .map(|thing| {
                thing
                    .frames
                    .iter()
                    .map(|frame| {
                        [
                            frame.position.x.to_bits(),
                            frame.position.y.to_bits(),
                            frame.position.z.to_bits(),
                        ]
                    })
                    .collect()
            })
            .collect(),
        thing_frame_aux_vectors: scene
            .things
            .iter()
            .map(|thing| {
                thing
                    .frames
                    .iter()
                    .map(|frame| {
                        [
                            frame.aux_vector.x.to_bits(),
                            frame.aux_vector.y.to_bits(),
                            frame.aux_vector.z.to_bits(),
                        ]
                    })
                    .collect()
            })
            .collect(),
        ..CodexSceneScriptPlan::default()
    };

    for (thing_index, thing) in scene.things.iter().enumerate() {
        append_thing_cast_id_bindings(thing_index, thing, &mut plan);
        append_thing_script_bindings(runtime, scene, thing_index, thing, &mut plan);
    }

    plan
}

pub(crate) fn append_thing_cast_id_bindings(
    thing_index: usize,
    thing: &NsdThing,
    plan: &mut CodexSceneScriptPlan,
) {
    let mut seen = plan
        .cast_id_bindings
        .iter()
        .map(|binding| binding.cast_id.to_ascii_lowercase())
        .collect::<BTreeSet<_>>();
    for candidate in template_record_cast_id_candidates(thing) {
        if !seen.insert(candidate.to_ascii_lowercase()) {
            continue;
        }
        plan.cast_id_bindings.push(CodexSceneCastIdBinding {
            cast_id: candidate,
            thing_index,
            thing_handle: thing_handle_from_index(thing_index),
        });
    }
}

pub(crate) fn append_thing_script_bindings(
    runtime: &CodexScriptRuntime,
    scene: &NsdScene,
    thing_index: usize,
    thing: &NsdThing,
    plan: &mut CodexSceneScriptPlan,
) {
    let mut seen_classes = BTreeSet::new();
    for candidate in codex_param_script_candidates(thing) {
        plan.codex_param_candidate_count += 1;
        if append_binding_for_candidate(
            runtime,
            scene,
            thing_index,
            thing,
            &candidate,
            CodexSceneScriptSource::CodexParam,
            &mut seen_classes,
            &mut plan.script_bindings,
        ) {
            continue;
        }
        plan.unresolved_candidate_count += 1;
    }

    for candidate in template_record_script_candidates(thing) {
        plan.template_record_candidate_count += 1;
        if append_binding_for_candidate(
            runtime,
            scene,
            thing_index,
            thing,
            &candidate,
            CodexSceneScriptSource::TemplateRecord,
            &mut seen_classes,
            &mut plan.script_bindings,
        ) {
            continue;
        }
        plan.unresolved_candidate_count += 1;
    }
}

pub(crate) fn append_binding_for_candidate(
    runtime: &CodexScriptRuntime,
    scene: &NsdScene,
    thing_index: usize,
    thing: &NsdThing,
    candidate: &str,
    source: CodexSceneScriptSource,
    seen_classes: &mut BTreeSet<String>,
    bindings: &mut Vec<CodexSceneScriptBinding>,
) -> bool {
    let Some(class_name) = normalize_script_candidate(candidate) else {
        return false;
    };
    if !runtime.has_class(&class_name) || !seen_classes.insert(class_name.clone()) {
        return false;
    }

    bindings.push(CodexSceneScriptBinding {
        scene_name: scene.name.clone(),
        thing_index,
        thing_handle: thing_handle_from_index(thing_index),
        constructor_descriptor: constructor_descriptor_for_binding(
            runtime,
            &class_name,
            thing.codex_params.len(),
        ),
        constructor_args: constructor_args_for_binding(runtime, scene, thing, &class_name),
        callbacks: callbacks_for_class(runtime, &class_name),
        class_name,
        source,
    });
    true
}

pub(crate) fn constructor_descriptor_for_binding(
    runtime: &CodexScriptRuntime,
    class_name: &str,
    available_params: usize,
) -> Option<String> {
    let descriptors = runtime.constructor_descriptors(class_name);
    descriptors
        .iter()
        .find(|descriptor| {
            available_params != 0
                && descriptor_parameter_count(descriptor) == Some(available_params)
        })
        .cloned()
        .or_else(|| {
            descriptors
                .iter()
                .filter(|descriptor| {
                    descriptor_parameter_count(descriptor)
                        .is_some_and(|count| count != 0 && count <= available_params)
                })
                .max_by_key(|descriptor| descriptor_parameter_count(descriptor).unwrap_or(0))
                .cloned()
        })
        .or_else(|| {
            descriptors
                .iter()
                .find(|descriptor| descriptor_parameter_count(descriptor) == Some(0))
                .cloned()
        })
}

pub(crate) fn constructor_args_for_binding(
    runtime: &CodexScriptRuntime,
    scene: &NsdScene,
    thing: &NsdThing,
    class_name: &str,
) -> Vec<CodexSceneConstructorArg> {
    let Some(descriptor) =
        constructor_descriptor_for_binding(runtime, class_name, thing.codex_params.len())
    else {
        return Vec::new();
    };
    let Some(parsed) = parse_codex_method_descriptor(&descriptor) else {
        return Vec::new();
    };

    parsed
        .parameters
        .iter()
        .enumerate()
        .map(|(index, parameter)| {
            thing
                .codex_params
                .get(index)
                .map(|param| constructor_arg_from_param(scene, param, parameter))
                .unwrap_or_else(|| default_constructor_arg(parameter))
        })
        .collect()
}

pub(crate) fn constructor_arg_from_param(
    scene: &NsdScene,
    param: &NsdCodexParam,
    value_type: &CodexTypeInfo,
) -> CodexSceneConstructorArg {
    match value_type.kind {
        Some(CodexValueKind::Boolean) => CodexSceneConstructorArg::Boolean(param.value != 0),
        Some(
            CodexValueKind::Byte
            | CodexValueKind::Char
            | CodexValueKind::Short
            | CodexValueKind::Int,
        ) => CodexSceneConstructorArg::Int(param.value as i32),
        Some(CodexValueKind::Long) => CodexSceneConstructorArg::Long(i64::from(param.value)),
        Some(CodexValueKind::Float) => CodexSceneConstructorArg::FloatBits(param.value),
        Some(CodexValueKind::Double) => {
            CodexSceneConstructorArg::DoubleBits(f64::from(f32::from_bits(param.value)).to_bits())
        }
        Some(CodexValueKind::Object) if value_type.class_name == "java/lang/String" => {
            if param.has_text {
                CodexSceneConstructorArg::String(param.text.clone())
            } else {
                CodexSceneConstructorArg::Null
            }
        }
        Some(CodexValueKind::Object) if param.has_value => {
            scene_thing_constructor_arg_from_value(scene, param.value, &value_type.class_name)
        }
        Some(CodexValueKind::Array)
        | Some(CodexValueKind::Object)
        | Some(CodexValueKind::Void)
        | None => default_constructor_arg(value_type),
    }
}

pub(crate) fn default_constructor_arg(value_type: &CodexTypeInfo) -> CodexSceneConstructorArg {
    match value_type.kind {
        Some(CodexValueKind::Boolean) => CodexSceneConstructorArg::Boolean(false),
        Some(
            CodexValueKind::Byte
            | CodexValueKind::Char
            | CodexValueKind::Short
            | CodexValueKind::Int,
        ) => CodexSceneConstructorArg::Int(0),
        Some(CodexValueKind::Long) => CodexSceneConstructorArg::Long(0),
        Some(CodexValueKind::Float) => CodexSceneConstructorArg::FloatBits(0),
        Some(CodexValueKind::Double) => CodexSceneConstructorArg::DoubleBits(0),
        Some(CodexValueKind::Object)
        | Some(CodexValueKind::Array)
        | Some(CodexValueKind::Void)
        | None => CodexSceneConstructorArg::Null,
    }
}

pub(crate) fn scene_thing_constructor_arg_from_value(
    scene: &NsdScene,
    value: u32,
    class_name: &str,
) -> CodexSceneConstructorArg {
    usize::try_from(value)
        .ok()
        .filter(|&thing_index| thing_index < scene.things.len())
        .map(|thing_index| CodexSceneConstructorArg::SceneThing {
            thing_index,
            thing_handle: thing_handle_from_index(thing_index),
            class_name: class_name.to_owned(),
        })
        .unwrap_or_else(|| CodexSceneConstructorArg::Int(value as i32))
}

pub(crate) fn constructor_host_args(
    runtime: &mut CodexScriptRuntime,
    binding: &CodexSceneScriptBinding,
) -> Vec<CodexHostValue> {
    binding
        .constructor_args
        .iter()
        .enumerate()
        .map(|(index, arg)| constructor_host_arg(runtime, &binding.class_name, index, arg))
        .collect()
}

pub(crate) fn constructor_host_arg(
    runtime: &mut CodexScriptRuntime,
    class_name: &str,
    arg_index: usize,
    arg: &CodexSceneConstructorArg,
) -> CodexHostValue {
    match arg {
        CodexSceneConstructorArg::SceneThing {
            thing_handle,
            class_name,
            ..
        } => {
            let object_handle = runtime.allocate_object_handle();
            if let Ok(thing_guid) = i32::try_from(*thing_handle) {
                runtime.set_object_int_field(object_handle, "Codex", "guid", "I", thing_guid);
                runtime.host_mut().register_thing_kind(
                    thing_guid,
                    RuntimeThingKind::from_codex_class_name(class_name),
                );
            }
            CodexHostValue::Object(object_handle)
        }
        CodexSceneConstructorArg::Int(value) => CodexHostValue::Int(*value),
        CodexSceneConstructorArg::Long(value) => CodexHostValue::Long(*value),
        CodexSceneConstructorArg::FloatBits(value) => CodexHostValue::FloatBits(*value),
        CodexSceneConstructorArg::DoubleBits(value) => CodexHostValue::DoubleBits(*value),
        CodexSceneConstructorArg::Boolean(value) => CodexHostValue::Boolean(*value),
        CodexSceneConstructorArg::String(value) => {
            let namespace = format!("{class_name}::<init>#{arg_index}");
            let handle = runtime.register_host_string(&namespace, value);
            CodexHostValue::Object(handle)
        }
        CodexSceneConstructorArg::Null => CodexHostValue::Null,
    }
}

pub(crate) fn template_record_script_candidates(thing: &NsdThing) -> Vec<String> {
    thing
        .template_records
        .iter()
        .map(|record| record.payload_string.clone())
        .filter(|value| is_useful_candidate(value))
        .collect()
}

pub(crate) fn template_record_cast_id_candidates(thing: &NsdThing) -> Vec<String> {
    let mut out = Vec::new();
    for record in &thing.template_records {
        append_cast_id_candidate_aliases(&mut out, &record.payload_string);
    }
    out
}

impl CodexSceneRuntime {
    pub fn instance_count(&self) -> usize {
        self.instances.len()
    }
}

impl CodexSceneSession {
    pub fn load(game_data_root: impl AsRef<Path>, scene_path: &str) -> Result<Self, DataError> {
        let mut provider = AssetProvider::new();
        mount_default_game_data(&mut provider, game_data_root)?;
        let mut script_runtime = crate::load_game_script_runtime(&provider)?;
        let plan = build_codex_scene_script_plan(&provider, &script_runtime, scene_path)?;
        let scene_runtime = CodexSceneRuntime::instantiate(plan, &mut script_runtime);
        Ok(Self {
            script_runtime,
            scene_runtime,
        })
    }

    pub(crate) fn deactivate_template_thing_scripts(&mut self, thing_handle: u32) {
        let script_guids = self
            .scene_runtime
            .instances
            .iter_mut()
            .filter(|instance| {
                instance.binding.thing_index == usize::MAX
                    && instance.binding.thing_handle == thing_handle
            })
            .filter_map(|instance| {
                instance.binding.callbacks.clear();
                i32::try_from(instance.script_handle).ok()
            })
            .collect::<Vec<_>>();
        for script_guid in script_guids {
            self.script_runtime
                .host_mut()
                .deactivate_script_instance(script_guid);
        }
    }

    pub(crate) fn instantiate_template_thing_script(
        &mut self,
        class_name: &str,
        thing_handle: u32,
    ) -> Option<usize> {
        self.instantiate_thing_script(class_name, thing_handle, true)
    }
}
