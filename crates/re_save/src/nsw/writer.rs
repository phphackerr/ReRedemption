//! Encoding scene resources and live object state as an NSW snapshot.
use super::*;
use crate::io::records::{actor_record, base_record, write_item};
use re_formats::{NilWorld, NsdScene, NsdThing};

pub enum ScriptArgument {
    Text(String),
    Value { kind: u32, value: u32 },
}
pub struct ScriptState {
    pub class_name: String,
    pub arguments: Vec<ScriptArgument>,
    pub data: Vec<u8>,
}

pub struct ObjectRecord<'a> {
    pub name: &'a str,
    pub description: Option<&'a str>,
    pub kind: u32,
    pub guid: u32,
    pub layer: SceneLayer,
    pub scene_path: &'a str,
    pub source: Option<&'a NsdThing>,
    pub index: usize,
    pub sector: Option<u32>,
    pub matrix: [f32; 12],
    pub flags: i32,
    pub physics_flags: i32,
    pub collision: i32,
    pub radius: u32,
    pub height: u32,
    pub model: Option<&'a str>,
    pub motion: Option<&'a str>,
    pub render_flags: i32,
    pub script: Option<ScriptState>,
    pub actor: Option<ActorState>,
    pub container_flags: i32,
    pub container_health: u32,
    pub item_category: u32,
    pub item_subtype: u32,
    pub charges: i32,
}
pub struct ActorState {
    pub flags: i32,
    pub flags2: i32,
    pub archetype: Option<u8>,
    pub stats: [u32; 19],
    pub base_stats: [u32; 19],
}
pub struct Timer {
    pub script: u32,
    pub id: i32,
    pub delay_ms: u32,
    pub params: [u32; 4],
}
pub struct Capture {
    pub target: u32,
    pub script: u32,
    pub id: i32,
}
pub struct WorldWriter {
    data: Vec<u8>,
    count_field: usize,
    count: u32,
    current: usize,
}
fn name(out: &mut Vec<u8>, value: &str) {
    let at = out.len();
    out.resize(at + 32, 0);
    fixed(out, at, 32, value);
}

fn scene_record(out: &mut Vec<u8>, scene: &NsdScene, path: &str) {
    let env = &scene.environment;
    append(out, &[23, 1, 27, scene.things.len() as u32, 0, 0]);
    name(out, path.rsplit(['/', '\\']).next().unwrap_or(path));
    name(out, &scene.primary_scene_name);
    name(out, &scene.lighting_scene_name);
    append(
        out,
        &[
            env.field_70,
            env.vector_74.x.to_bits(),
            env.vector_74.y.to_bits(),
            env.vector_74.z.to_bits(),
            env.field_80,
            env.field_84,
            env.field_88,
            env.field_8c,
            env.field_90,
        ],
    );
    name(out, &env.material_name);
    name(out, &env.material_animation_name);
    append(out, &[scene.dependencies.len() as u32]);
    for dep in &scene.dependencies {
        name(out, dep);
    }
    append(out, &[env.field_9c]);
    name(out, &env.music_name);
    append(out, &[env.field_c0]);
    name(out, &env.ambient_sound_name);
    append(out, &[env.field_e4]);
}

impl WorldWriter {
    /// Copy existing records verbatim except for explicitly edited script streams or removed objects.
    pub fn resume(
        bytes: &[u8],
        current: usize,
        world: &NswFile,
        removed: &std::collections::BTreeSet<u32>,
    ) -> Result<Self> {
        let start = world_start(bytes)?;
        ensure!(
            world.footer <= bytes.len() && start <= world.footer,
            "Invalid world layout"
        );
        let mut data = bytes[..start].to_vec();
        let mut count = world.total as u32;
        for (i, obj) in world.objects.iter().enumerate() {
            let end = world
                .objects
                .get(i + 1)
                .map_or(world.footer, |o| o.fields.at);
            let at = obj.fields.at;
            ensure!(
                at >= start && at <= end && end <= world.footer,
                "Invalid object range"
            );
            if i == 0 {
                data.extend(&bytes[start..at]);
            }
            if removed.contains(&obj.guid) {
                ensure!(
                    world.objects.len() == world.total && obj.layer == SceneLayer::Dynamic,
                    "Incomplete dynamic object table"
                );
                count -= 1;
                continue;
            }
            if let Some(script) = &obj.script {
                let range = &script.range;
                ensure!(
                    at <= range.start && range.end <= end,
                    "Invalid script range"
                );
                data.extend(&bytes[at..range.start]);
                data.extend(&script.data);
                data.extend(&bytes[range.end..end]);
            } else {
                data.extend(&bytes[at..end]);
            }
        }
        if world.objects.is_empty() {
            data.extend(&bytes[start..world.footer]);
        }
        Ok(Self {
            data,
            count_field: start - 4,
            count,
            current,
        })
    }

    pub fn new(
        nil: &NilWorld,
        scenes: &[NsdScene],
        paths: &[&str],
        current: usize,
        links: &[Vec<u32>],
    ) -> Result<Self> {
        ensure!(
            links.len() == nil.sectors.len() && paths.len() == scenes.len(),
            "Invalid scene layout"
        );
        ensure!((1..=2).contains(&scenes.len()), "Invalid NSW scene count");
        let mut out = Vec::new();
        append(&mut out, &[18, 21]);
        for (i, sector) in nil.sectors.iter().enumerate() {
            let links = &links[i];
            ensure!(links.len() <= 64 && i <= 65535, "Invalid sector");
            append(
                &mut out,
                &[
                    22,
                    sector.flags,
                    i as u32 | ((current as u32) << 16),
                    links.len() as u32 | (u32::from(sector.num_surface_planes) << 16),
                ],
            );
            append(&mut out, links);
        }
        append(&mut out, &[20]);
        for alt in [false, true] {
            let starts: Vec<_> = scenes
                .iter()
                .flat_map(|scene| {
                    if alt {
                        &scene.alternate_starts
                    } else {
                        &scene.player_starts
                    }
                })
                .collect();
            append(&mut out, &[starts.len() as u32]);
            for start in starts {
                out.extend(start.raw_record);
            }
        }
        let conversations: Vec<_> = scenes.iter().flat_map(|s| &s.conversation_starts).collect();
        append(&mut out, &[19, conversations.len() as u32]);
        for start in conversations {
            out.extend(&start.raw_record[..4]);
            out.extend(&start.raw_record[8..]);
        }
        if scenes.len() == 1 {
            append(&mut out, &[23, 0]);
        }

        for (scene, path) in scenes.iter().zip(paths) {
            scene_record(&mut out, scene, path);
        }
        append(&mut out, &[24, 0]);
        Ok(Self {
            count_field: out.len() - 4,
            data: out,
            count: 0,
            current,
        })
    }

    pub fn push(&mut self, obj: ObjectRecord<'_>) -> Result<()> {
        let mut raw = if obj.kind == 0 {
            actor_record(obj.name, false)
        } else {
            base_record(obj.kind, obj.guid, obj.name)
        };
        let mut tail = raw.split_off(288);
        let raw = &mut raw;
        if let Some(key) = obj.description {
            fixed(raw, 44, 32, key);
        }
        put(raw, 8, obj.guid);
        put(raw, 76, self.current as u32);
        put(
            raw,
            80,
            match obj.layer {
                SceneLayer::Dynamic => u32::MAX,
                SceneLayer::Base => (-2i32) as u32,
                SceneLayer::Location => 0,
            },
        );
        put(raw, 84, obj.sector.unwrap_or(u32::MAX));
        for at in [88, 136] {
            for (i, v) in obj.matrix.into_iter().enumerate() {
                put(raw, at + 4 * i, v.to_bits());
            }
        }
        put(raw, 188, obj.flags as u32);
        put(raw, 192, obj.physics_flags as u32);
        put(raw, 196, obj.collision as u32);
        put(raw, 200, obj.radius);
        put(raw, 208, obj.height);
        raw.truncate(240);
        let frames = obj.source.map_or(&[][..], |s| s.frames.as_slice());
        append(raw, &[frames.len() as u32]);
        for frame in frames {
            raw.extend(frame.raw_record);
        }
        if let Some(motion) = obj.motion {
            append(raw, &[1]);
            name(raw, motion);
        } else {
            append(raw, &[0]);
        }
        append(raw, &[obj.index as u32, 31]);
        if let Some(model) = obj.source.and_then(|s| s.static_model.as_ref()) {
            append(raw, &[1, obj.render_flags as u32]);
            name(raw, obj.scene_path);
            append(
                raw,
                &[
                    0,
                    0,
                    u32::try_from(model.source_offset)
                        .map_err(|_| SaveError("Model reference too large"))?,
                ],
            );
        } else if let Some(model) = obj.model {
            append(raw, &[2, obj.render_flags as u32, 0]);
            name(raw, model);
            append(raw, &[0]);
        } else {
            append(raw, &[0]);
        }
        append(raw, &[33, 34, 35, 0, 0, 32]);
        if let Some(script) = obj.script {
            append(raw, &[1]);
            name(raw, &script.class_name);
            append(raw, &[obj.guid, 28, 0, script.arguments.len() as u32]);
            for arg in script.arguments {
                match arg {
                    ScriptArgument::Text(text) => {
                        append(raw, &[7, text.len() as u32 + 1]);
                        raw.extend(text.as_bytes());
                        raw.push(0);
                    }
                    ScriptArgument::Value { kind: 7, .. } => append(raw, &[7, 0]),
                    ScriptArgument::Value { kind, value } => append(raw, &[kind, value, 0, 0]),
                }
            }
            append(raw, &[29]);
            raw.extend(script.data);
            append(raw, &[29]);
        } else {
            append(raw, &[0]);
        }
        if obj.kind == 0
            && let Some(actor) = obj.actor
        {
            put(&mut tail, 4, actor.flags as u32);
            put(&mut tail, 8, actor.flags2 as u32);
            if let Some(kind) = actor.archetype {
                tail[12] = kind;
            }
            for (base, stats) in [(92, actor.stats), (208, actor.base_stats)] {
                for (i, v) in stats.into_iter().enumerate() {
                    put(&mut tail, base + 4 * i, v);
                }
            }
        }
        raw.extend(tail);
        match obj.kind {
            0 => {}
            1 | 5 | 6 => write_item(
                raw,
                obj.kind,
                obj.item_category,
                obj.item_subtype,
                obj.charges,
            ),
            2 => append(raw, &[47, obj.container_flags as u32, obj.container_health]),
            3 => append(raw, &[48, 0]),
            8 => append(
                raw,
                &[49, obj.container_flags as u32, obj.container_health, 0],
            ),
            _ => return Err(SaveError("Unsupported world object")),
        }
        self.data.extend_from_slice(raw);
        self.count += 1;
        Ok(())
    }

    pub fn finish(mut self, timers: &[Timer], captures: &[Capture]) -> Vec<u8> {
        put(&mut self.data, self.count_field, self.count);
        append(&mut self.data, &[25, timers.len() as u32]);
        for t in timers {
            append(&mut self.data, &[t.script, t.id as u32, t.delay_ms]);
            append(&mut self.data, &t.params);
        }
        append(&mut self.data, &[26, captures.len() as u32]);
        for c in captures {
            append(&mut self.data, &[c.target, c.script, c.id as u32]);
        }
        self.data
    }
}
