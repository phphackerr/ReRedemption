use crate::{
    DataError, ParticleFxRuntimePlan, build_particle_fx_runtime_plan,
    build_particle_runtime_configs,
};
use re_assets::{AssetClass, AssetProvider};
use re_formats::{NsdTemplateRecord, NsdThing, find_not_template, flatten_not_template_modifiers};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SceneParticlePlan {
    pub scene_path: String,
    pub scene_name: String,
    pub instances: Vec<SceneParticleInstance>,
    pub missing_emitters: usize,
    pub unresolved_templates: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SceneParticleInstance {
    pub thing_index: usize,
    pub thing_guid: u32,
    pub template_name: Option<String>,
    pub emitter_name: String,
    pub emitter_index: usize,
    pub position: [f32; 3],
    pub orientation_degrees: [f32; 3],
    pub second_frame_position: Option<[f32; 3]>,
    pub material_index: Option<usize>,
    pub texture_indices: Vec<usize>,
}

pub fn build_scene_particle_plan(
    provider: &AssetProvider,
    scene_path: &str,
) -> Result<(SceneParticlePlan, ParticleFxRuntimePlan), DataError> {
    let template_files = crate::templates::load_default_template_files(provider)?;
    let particle_plan = build_particle_fx_runtime_plan(provider, &template_files)?;
    let plan = build_scene_particle_plan_with_templates(
        provider,
        scene_path,
        &template_files,
        &particle_plan,
    )?;
    Ok((plan, particle_plan))
}

pub fn build_scene_particle_plan_with_templates(
    provider: &AssetProvider,
    scene_path: &str,
    template_files: &[re_formats::NotTemplateFile],
    particle_plan: &ParticleFxRuntimePlan,
) -> Result<SceneParticlePlan, DataError> {
    let scene_blob = provider.open(scene_path, AssetClass::Scene)?;
    let scene = re_formats::parse_nsd(&scene_blob.resolved_path, &scene_blob.bytes)?;
    let emitter_indices = particle_plan
        .emitters
        .iter()
        .enumerate()
        .map(|(index, emitter)| (emitter.emitter.name.to_ascii_lowercase(), index))
        .collect::<BTreeMap<_, _>>();

    let mut plan = SceneParticlePlan {
        scene_path: scene_blob.resolved_path,
        scene_name: scene.name,
        ..SceneParticlePlan::default()
    };

    for (thing_index, thing) in scene.things.iter().enumerate() {
        let Some(resolved) =
            resolve_thing_particle_emitter(thing, &template_files, &emitter_indices)?
        else {
            continue;
        };
        let Some(emitter_index) = emitter_indices
            .get(&resolved.emitter_name.to_ascii_lowercase())
            .copied()
        else {
            plan.missing_emitters += 1;
            continue;
        };
        let emitter = &particle_plan.emitters[emitter_index];
        plan.instances.push(SceneParticleInstance {
            thing_index,
            thing_guid: crate::templates::thing_handle_from_index(thing_index),
            template_name: resolved.template_name,
            emitter_name: emitter.emitter.name.clone(),
            emitter_index,
            position: first_thing_frame_position(thing).unwrap_or([0.0; 3]),
            orientation_degrees: first_thing_frame_orientation(thing).unwrap_or([0.0; 3]),
            second_frame_position: thing
                .frames
                .get(1)
                .map(|frame| [frame.position.x, frame.position.y, frame.position.z]),
            material_index: emitter.material_index,
            texture_indices: emitter.texture_indices.clone(),
        });
    }

    Ok(plan)
}

pub fn build_scene_particle_billboards(
    provider: &AssetProvider,
    scene_path: &str,
    simulated_ms: f32,
) -> Result<
    (
        SceneParticlePlan,
        ParticleFxRuntimePlan,
        Vec<crate::ParticleBillboard>,
    ),
    DataError,
> {
    let (plan, particle_plan) = build_scene_particle_plan(provider, scene_path)?;
    let configs = build_particle_runtime_configs(&particle_plan);
    let mut billboards = Vec::new();
    for instance in &plan.instances {
        let Some(config) = configs.get(instance.emitter_index).cloned() else {
            continue;
        };
        let mut state = crate::ParticleEmitterState::new(config);
        state.set_beam_endpoint(instance.second_frame_position);
        state.tick_with_transform(
            simulated_ms.max(state.initial_warmup_ms()),
            instance.position,
            instance.orientation_degrees,
        );
        billboards.extend(state.billboard_snapshot());
    }
    Ok((plan, particle_plan, billboards))
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ResolvedThingEmitter {
    template_name: Option<String>,
    emitter_name: String,
}

pub fn resolve_template_particle_emitter_index(
    template_name: &str,
    template_files: &[re_formats::NotTemplateFile],
    particle_plan: &ParticleFxRuntimePlan,
) -> Result<Option<usize>, DataError> {
    if let Some(index) = particle_plan
        .emitters
        .iter()
        .position(|emitter| emitter.emitter.name.eq_ignore_ascii_case(template_name))
    {
        return Ok(Some(index));
    }
    let Some(template) = find_not_template(template_files, template_name) else {
        return Ok(None);
    };
    let flattened = flatten_not_template_modifiers(template_files, template)?;
    let Some(emitter_name) = crate::templates::find_modifier_string(&flattened, 0x77) else {
        return Ok(None);
    };
    Ok(particle_plan
        .emitters
        .iter()
        .position(|emitter| emitter.emitter.name.eq_ignore_ascii_case(&emitter_name)))
}

fn resolve_thing_particle_emitter(
    thing: &NsdThing,
    template_files: &[re_formats::NotTemplateFile],
    emitter_indices: &BTreeMap<String, usize>,
) -> Result<Option<ResolvedThingEmitter>, DataError> {
    for candidate in crate::templates::template_candidates_for_thing(thing) {
        if emitter_indices.contains_key(&candidate.to_ascii_lowercase()) {
            return Ok(Some(ResolvedThingEmitter {
                template_name: None,
                emitter_name: candidate,
            }));
        }
        let Some(template) = find_not_template(template_files, &candidate) else {
            continue;
        };
        let flattened = flatten_not_template_modifiers(template_files, template)?;
        if let Some(emitter_name) = crate::templates::find_modifier_string(&flattened, 0x77) {
            return Ok(Some(ResolvedThingEmitter {
                template_name: Some(template.name.clone()),
                emitter_name,
            }));
        }
    }
    Ok(None)
}

fn first_thing_frame_position(thing: &NsdThing) -> Option<[f32; 3]> {
    thing
        .frames
        .first()
        .map(|frame| [frame.position.x, frame.position.y, frame.position.z])
        .or_else(|| first_thing_template_record_vec3(thing, 2))
}

fn first_thing_frame_orientation(thing: &NsdThing) -> Option<[f32; 3]> {
    thing
        .frames
        .first()
        .map(|frame| [frame.aux_vector.x, frame.aux_vector.y, frame.aux_vector.z])
        .or_else(|| first_thing_template_record_vec3(thing, 1))
}

fn first_thing_template_record_vec3(thing: &NsdThing, record_type: u32) -> Option<[f32; 3]> {
    thing
        .template_records
        .iter()
        .find(|record| record.record_type == record_type)
        .and_then(template_record_payload_vec3)
}

fn template_record_payload_vec3(record: &NsdTemplateRecord) -> Option<[f32; 3]> {
    Some([
        template_record_payload_f32(record, 0)?,
        template_record_payload_f32(record, 1)?,
        template_record_payload_f32(record, 2)?,
    ])
}

fn template_record_payload_f32(record: &NsdTemplateRecord, index: usize) -> Option<f32> {
    let begin = index.checked_mul(4)?;
    let end = begin.checked_add(4)?;
    let bytes = record.payload.get(begin..end)?;
    Some(f32::from_le_bytes(bytes.try_into().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn template_record_payload_reads_vec3() {
        let mut payload = [0u8; 0x20];
        payload[0..4].copy_from_slice(&1.0f32.to_le_bytes());
        payload[4..8].copy_from_slice(&2.0f32.to_le_bytes());
        payload[8..12].copy_from_slice(&3.0f32.to_le_bytes());
        let thing = NsdThing {
            template_records: vec![NsdTemplateRecord {
                record_type: 2,
                payload,
                payload_string: String::new(),
            }],
            frame_count: 0,
            sector_links: Vec::new(),
            frames: Vec::new(),
            codex_params: Vec::new(),
            has_static_model: false,
            static_model: None,
            surface_values: Vec::new(),
            surface_offset: 0,
        };

        assert_eq!(first_thing_frame_position(&thing), Some([1.0, 2.0, 3.0]));
    }
}
