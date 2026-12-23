use crate::*;

/// The bitmaps read so far. Those who load scenes at the same time share them through its clones.
#[derive(Clone, Default)]
pub(crate) struct BitmapTextureLoadCache(Arc<std::sync::Mutex<LoadedBitmaps>>);

impl BitmapTextureLoadCache {
    pub(crate) fn loaded(&self) -> std::sync::MutexGuard<'_, LoadedBitmaps> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

#[derive(Default)]
pub(crate) struct LoadedBitmaps {
    pub(crate) textures: BTreeMap<String, re_render::BitmapTextureUpload>,
    pub(crate) missing: BTreeMap<String, String>,
    pub(crate) decode_errors: BTreeMap<String, String>,
}

#[derive(Default)]
pub(crate) struct BitmapTextureLoadReport {
    pub(crate) textures: Vec<re_render::BitmapTextureUpload>,
    pub(crate) requests: usize,
    pub(crate) loaded: usize,
    pub(crate) rgba_bytes: usize,
    pub(crate) missing: usize,
    pub(crate) decode_errors: usize,
}

pub(crate) fn load_bitmap_textures_for_upload(
    provider: &re_assets::AssetProvider,
    upload: &re_scene::RenderSceneUpload,
    cache: &mut BitmapTextureLoadCache,
) -> BitmapTextureLoadReport {
    load_bitmap_textures(provider, &upload.textures, cache)
}

pub(crate) fn load_bitmap_textures(
    provider: &re_assets::AssetProvider,
    requests: &[re_scene::TextureUploadRequest],
    cache: &mut BitmapTextureLoadCache,
) -> BitmapTextureLoadReport {
    let mut report = BitmapTextureLoadReport::default();
    let mut seen = BTreeSet::<String>::new();
    // Read when there is something to load: a changed scene mostly shows what it did before.
    let mut mip_options = None;

    for request in requests {
        if request.semantic != re_scene::TextureSemantic::Bitmap {
            continue;
        }
        let key = request.name.to_ascii_lowercase();
        if !seen.insert(key.clone()) {
            continue;
        }
        report.requests += 1;

        let loaded = cache.loaded();
        if let Some(texture) = loaded.textures.get(&key) {
            let mut texture = texture.clone();
            texture.no_mip |= request.no_mip;
            texture.user_count = request.user_count;
            report.rgba_bytes += texture.rgba_byte_len();
            report.loaded += 1;
            report.textures.push(texture);
            continue;
        }
        if loaded.missing.contains_key(&key) {
            report.missing += 1;
            continue;
        }
        if loaded.decode_errors.contains_key(&key) {
            report.decode_errors += 1;
            continue;
        }
        drop(loaded);

        match re_assets::load_material_rgba_texture(provider, &request.name) {
            Ok(texture) => {
                let prepared = re_render::prepare_bitmap_texture_mips(
                    texture.width,
                    texture.height,
                    &texture.rgba,
                    *mip_options.get_or_insert_with(|| load_bitmap_mip_options(provider)),
                );
                let upload_texture = re_render::BitmapTextureUpload {
                    name: request.name.clone(),
                    resolved_path: texture.resolved_path,
                    width: prepared.width,
                    height: prepared.height,
                    mip_levels: prepared.mip_levels.into(),
                    rgba_pixels: prepared.rgba_pixels.into(),
                    no_mip: false,
                    user_count: request.user_count,
                };
                cache.loaded().textures.insert(key, upload_texture.clone());
                let mut upload_texture = upload_texture;
                upload_texture.no_mip = request.no_mip;
                report.rgba_bytes += upload_texture.rgba_byte_len();
                report.loaded += 1;
                report.textures.push(upload_texture.clone());
            }
            Err(re_assets::TextureAssetError::Asset(re_assets::AssetError::NotFound {
                ..
            })) => {
                report.missing += 1;
                cache.loaded().missing.insert(key, request.name.clone());
            }
            Err(error) => {
                report.decode_errors += 1;
                cache.loaded().decode_errors.insert(key, error.to_string());
            }
        }
    }

    report
}

pub(crate) fn load_bitmap_mip_options(
    provider: &re_assets::AssetProvider,
) -> re_render::BitmapMipOptions {
    let settings = re_config::Settings::load_game(provider);
    let render = |key| settings.u32(re_config::RENDER, key);
    let defaults = re_render::BitmapMipOptions::default();
    re_render::BitmapMipOptions {
        max_mip_size: render("maxMipSize").map_or(defaults.max_mip_size, |value| value.max(1)),
        max_mips: render("maxMips").map_or(defaults.max_mips, |value| value.max(1)),
        skip_mips: render("skipMips").unwrap_or(defaults.skip_mips),
    }
}

pub(crate) fn print_render_scene_sky_diagnostics(
    plan: &re_scene::RenderScenePlan,
    upload: &re_scene::RenderSceneUpload,
) {
    let Some(sky) = &upload.sky else {
        return;
    };

    let mut bone_counts = BTreeMap::<u32, usize>::new();
    for vertex in &sky.vertices {
        *bone_counts.entry(vertex.bone_index).or_default() += 1;
    }
    let used_bones = bone_counts
        .iter()
        .map(|(bone, count)| format!("{bone}:{count}"))
        .collect::<Vec<_>>()
        .join(",");

    println!(
        "render_scene_sky_bones path={} model={} vertices={} bone_count={} used_bones={}",
        plan.scene_path,
        sky.model_name,
        sky.vertices.len(),
        plan.sky_animation
            .as_ref()
            .map_or(0, |animation| animation.bone_count),
        used_bones
    );
    if let Some(drawable) = &plan.sky {
        for (batch_index, batch) in drawable.geometry.batches.iter().take(16).enumerate() {
            let counts = bone_counts_for_model_batch(&drawable.geometry.vertices, batch)
                .iter()
                .map(|(bone, count)| format!("{bone}:{count}"))
                .collect::<Vec<_>>()
                .join(",");
            let group_bone = drawable
                .runtime
                .surfaces
                .get(batch_index)
                .map(|surface| surface.bone_index)
                .unwrap_or(0);
            println!(
                "render_scene_sky_batch path={} model={} group={} flags=0x{:04x} group_bone={} material={} vertices={} indices={} used_bones={}",
                plan.scene_path,
                drawable.model_name,
                batch.group_index,
                batch.group_flags,
                group_bone,
                batch.material_name.as_deref().unwrap_or(""),
                batch.vertex_count,
                batch.index_count,
                counts
            );
        }
    }
    for batch in sky.batches.iter().take(16) {
        let material = batch
            .material_index
            .and_then(|index| sky.materials.get(index as usize));
        let passes = material.map_or_else(String::new, |material| {
            material
                .passes
                .iter()
                .map(|pass| {
                    format!(
                        "{}:{:?}:{}:{}",
                        pass.pass_index,
                        pass.texture_semantic,
                        pass.texture_name,
                        pass.blend_mode.as_deref().unwrap_or("")
                    )
                })
                .collect::<Vec<_>>()
                .join("|")
        });
        println!(
            "render_scene_sky_material path={} model={} batch={} material={} num_frames={} page_flip_ms={} fully_lit={} add={} sub={} alpha_test={} masked={} passes={}",
            plan.scene_path,
            sky.model_name,
            batch.batch_index,
            material.map_or("", |material| material.name.as_str()),
            material.map_or(0, |material| material.num_frames),
            material.map_or(0, |material| material.page_flip_ms),
            material.is_some_and(|material| material.fully_lit),
            material.is_some_and(|material| material.add_blend),
            material.is_some_and(|material| material.sub_blend),
            material.is_some_and(|material| material.alpha_test),
            material.is_some_and(|material| material.masked),
            trim_for_log(&passes, 220),
        );
    }

    let Some(animation) = &plan.sky_animation else {
        return;
    };

    for (track_index, track) in animation.tracks.iter().take(12).enumerate() {
        let first = track.keys.first();
        let last = track.keys.last();
        println!(
            "render_scene_sky_track path={} animation={} track={} bone={} type={} keys={} first_frame={:.3} last_frame={:.3} first_value={} last_value={}",
            plan.scene_path,
            animation.name,
            track_index,
            track.bone_index,
            track.track_type,
            track.keys.len(),
            first.map_or(0.0, |key| key.frame_ms),
            last.map_or(0.0, |key| key.frame_ms),
            format_vec3_raw(first.map_or([0.0; 3], |key| key.value)),
            format_vec3_raw(last.map_or([0.0; 3], |key| key.value))
        );
    }
}

pub(crate) fn print_render_scene_world_wrapper_diagnostics(plan: &re_scene::RenderScenePlan) {
    if plan.sky.is_none() {
        return;
    }
    let Some(level) = &plan.level else {
        return;
    };
    if level.geometry.vertices.is_empty() {
        return;
    }

    let Some((level_min, level_max)) =
        bounds_for_vertices(&level.geometry.vertices, 0, level.geometry.vertices.len())
    else {
        return;
    };
    let level_diag = bounds_diag(level_min, level_max).max(1.0);

    let mut candidates = Vec::new();
    for (batch_index, batch) in level.geometry.batches.iter().enumerate() {
        let Some((min, max)) = bounds_for_vertices(
            &level.geometry.vertices,
            batch.first_vertex as usize,
            batch.vertex_count as usize,
        ) else {
            continue;
        };
        let material_name = batch.material_name.as_deref().unwrap_or("");
        let textures = usize::try_from(batch.material_index_raw)
            .ok()
            .and_then(|index| level.render_materials.get(index))
            .map(|material| material.texture_names.join("|"))
            .unwrap_or_default();
        let material_hit =
            contains_wrapper_token(material_name) || contains_wrapper_token(&textures);
        let batch_diag = bounds_diag(min, max);
        let large_hit = batch_diag / level_diag >= 0.35;
        if !material_hit && !large_hit {
            continue;
        }

        let score = if material_hit { 10.0 } else { 0.0 } + batch_diag / level_diag;
        let batch_plan = level.batch_plans.get(batch_index);
        candidates.push((score, batch_index, batch, batch_plan, min, max, textures));
    }
    candidates.sort_by(|left, right| {
        right
            .0
            .partial_cmp(&left.0)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    for (score, batch_index, batch, batch_plan, min, max, textures) in
        candidates.into_iter().take(20)
    {
        println!(
            "render_scene_world_wrapper_candidate path={} score={:.3} batch={} first_polygon={} sector={} group={} flags=0x{:08x} material={} textures={} vertices={} indices={} uses_lightmap={} lightmap_bindings={} bounds_min={} bounds_max={}",
            plan.scene_path,
            score,
            batch_index,
            batch.first_polygon,
            batch.sector_index,
            batch.group_index,
            batch.flags,
            batch.material_name.as_deref().unwrap_or(""),
            trim_for_log(&textures, 160),
            batch.vertex_count,
            batch.index_count,
            batch_plan.is_some_and(|plan| plan.uses_lightmap),
            batch_plan.map_or(0, |plan| plan.lightmap_binding_count),
            format_vec3_raw(min),
            format_vec3_raw(max)
        );
    }
}

pub(crate) fn contains_wrapper_token(value: &str) -> bool {
    let value = value.to_ascii_lowercase();
    ["black", "grey", "gray", "sky", "mask", "horizon", "fog"]
        .iter()
        .any(|token| value.contains(token))
}

pub(crate) fn bounds_for_vertices(
    vertices: &[re_scene::RenderLevelVertex],
    first_vertex: usize,
    vertex_count: usize,
) -> Option<([f32; 3], [f32; 3])> {
    let end = first_vertex
        .saturating_add(vertex_count)
        .min(vertices.len());
    let mut iter = vertices.get(first_vertex..end)?.iter();
    let first = iter.next()?.position;
    let mut min = first;
    let mut max = first;
    for vertex in iter {
        for axis in 0..3 {
            min[axis] = min[axis].min(vertex.position[axis]);
            max[axis] = max[axis].max(vertex.position[axis]);
        }
    }
    Some((min, max))
}

pub(crate) fn bone_counts_for_model_batch(
    vertices: &[re_scene::RenderModelVertex],
    batch: &re_scene::RenderModelBatch,
) -> BTreeMap<u8, usize> {
    let first = batch.first_vertex as usize;
    let end = first
        .saturating_add(batch.vertex_count as usize)
        .min(vertices.len());
    let mut counts = BTreeMap::<u8, usize>::new();
    for vertex in &vertices[first..end] {
        *counts.entry(vertex.bone_index).or_default() += 1;
    }
    counts
}

pub(crate) fn bounds_diag(min: [f32; 3], max: [f32; 3]) -> f32 {
    let dx = max[0] - min[0];
    let dy = max[1] - min[1];
    let dz = max[2] - min[2];
    (dx * dx + dy * dy + dz * dz).sqrt()
}

pub(crate) fn format_vec3_raw(value: [f32; 3]) -> String {
    format!("{:.3},{:.3},{:.3}", value[0], value[1], value[2])
}

pub(crate) fn trim_for_log(value: &str, max_len: usize) -> String {
    if value.len() <= max_len {
        value.to_owned()
    } else {
        format!("{}...", &value[..max_len])
    }
}

pub(crate) fn run_render_scene_drawables(game_data: &PathBuf, scene_path: &str) -> Result<()> {
    let mut provider = re_assets::AssetProvider::new();
    re_assets::mount_default_game_data(&mut provider, game_data)
        .with_context(|| format!("mounting game files at {}", game_data.display()))?;
    let plan = re_scene::build_render_scene_plan(&provider, scene_path)
        .with_context(|| format!("building render scene plan for {scene_path}"))?;

    println!(
        "render_scene_drawables path={} scene={} drawables={} weapon_fx={} instances={}",
        plan.scene_path,
        plan.scene_name,
        plan.drawables.len(),
        plan.weapon_fx.len(),
        plan.instances.len()
    );
    for drawable in &plan.drawables {
        let material_names = drawable
            .render_plan
            .materials
            .iter()
            .map(|material| {
                format!(
                    "{}:{}",
                    material.name,
                    material.texture_names.first().map_or("", String::as_str)
                )
            })
            .collect::<Vec<_>>()
            .join(",");
        let animation = drawable
            .animation
            .as_ref()
            .map(|animation| {
                format!(
                    "{}:{}:{}:bones={} tracks={} duration={:.3}",
                    animation.motion_set_name,
                    animation.mode,
                    animation.animation_name,
                    animation.bones.len(),
                    animation.tracks.len(),
                    animation.duration_ms
                )
            })
            .unwrap_or_else(|| "none".to_owned());
        println!(
            "render_scene_drawable thing_index={} thing_guid={} template={} thing_type={} model={} frame={} sectors={} surfaces={} batches={} vertices={} indices={} prelit={} animation={} materials={}",
            drawable.thing_index,
            drawable.thing_guid,
            drawable.template_name.as_deref().unwrap_or(""),
            drawable
                .thing_type
                .map(|value| value.to_string())
                .unwrap_or_default(),
            drawable.model_name,
            format_vec3(drawable.frame_position),
            plan.instances
                .get(drawable.thing_index)
                .map_or(0, |instance| instance.sector_links.len()),
            plan.instances
                .get(drawable.thing_index)
                .map_or(0, |instance| instance.surface_values.len()),
            drawable.geometry.batches.len(),
            drawable.geometry.vertices.len(),
            drawable.geometry.indices.len(),
            drawable.has_prelit_colors,
            animation,
            material_names
        );
    }
    for fx in &plan.weapon_fx {
        println!(
            "render_scene_weapon_fx thing_index={} thing_guid={} actor_template={} weapon_template={} overlay_template={} overlay_thing_type={} emitter={} attack_mode={} attack_flags=0x{:x} attach_enabled={} motion_tag={} attachment_flags=0x{:x} trail_start={} trail_end={}",
            fx.thing_index,
            fx.thing_guid,
            fx.actor_template_name.as_deref().unwrap_or(""),
            fx.weapon_template_name,
            fx.overlay_template_name,
            fx.overlay_thing_type
                .map(|value| value.to_string())
                .unwrap_or_default(),
            fx.emitter_name.as_deref().unwrap_or(""),
            fx.attack_mode,
            fx.attack_flags,
            fx.attach_enabled,
            fx.motion_tag,
            fx.attachment_flags,
            format_vec3_raw(fx.trail_line[0]),
            format_vec3_raw(fx.trail_line[1]),
        );
    }
    Ok(())
}

pub(crate) fn format_vec3(value: Option<[f32; 3]>) -> String {
    value.map_or_else(String::new, |value| {
        format!("{:.3},{:.3},{:.3}", value[0], value[1], value[2])
    })
}

pub(crate) fn run_render_scene_gpu_smoke(game_data: &PathBuf, scene_path: &str) -> Result<()> {
    let renderer = pollster::block_on(re_render::HeadlessRenderer::new(
        re_render::OffscreenRenderConfig::default(),
    ))?;
    let mut scene_renderer = load_headless_scene_pipeline(game_data, scene_path, &renderer)?;
    let frame = renderer.render_scene_offscreen(&mut scene_renderer)?;
    let stats = scene_renderer.stats();
    println!(
        "render_scene_gpu_smoke path={} width={} height={} format={:?} draw_items={} visible_draw_items={} culled_draw_items={} sky_items={} world_items={} model_items={} world_dynamic_lights={} world_shadowblobs={} silhouette_shadows={} model_light_style_vertices={} draw_bind_groups={} fallback_bind_groups={} fallback_base_textures={} fallback_lightmap_textures={} readback_bytes={} color_hash={:016x} non_uniform_pixels={}",
        scene_path,
        frame.width,
        frame.height,
        frame.format,
        frame.draw_items,
        frame.visible_draw_items,
        frame.culled_draw_items,
        frame.sky_items,
        frame.world_items,
        frame.model_items,
        stats.world_dynamic_lights,
        stats.world_shadowblobs,
        stats.silhouette_shadows,
        stats.model_light_style_vertices,
        stats.draw_bind_groups,
        frame.fallback_bind_groups,
        frame.fallback_base_textures,
        frame.fallback_lightmap_textures,
        frame.readback_bytes,
        frame.color_hash,
        frame.non_uniform_pixels
    );
    Ok(())
}

pub(crate) fn run_render_scene_particles_gpu_smoke(
    game_data: &PathBuf,
    scene_path: &str,
) -> Result<()> {
    let mut provider = re_assets::AssetProvider::new();
    re_assets::mount_default_game_data(&mut provider, game_data)
        .with_context(|| format!("mounting game files at {}", game_data.display()))?;
    let renderer = pollster::block_on(re_render::HeadlessRenderer::new(
        re_render::OffscreenRenderConfig::default(),
    ))?;
    let mut scene_renderer = load_headless_scene_pipeline(game_data, scene_path, &renderer)?;
    let (scene_particle_plan, particle_plan) =
        re_scene::build_scene_particle_plan(&provider, scene_path)
            .with_context(|| format!("building scene particle plan for {scene_path}"))?;
    let particle_configs = re_scene::build_particle_runtime_configs(&particle_plan);
    let mut particle_runtime =
        WindowSceneParticleRuntime::warmed(&scene_particle_plan, &particle_configs, 1000.0);
    let billboards = particle_runtime.advance_and_snapshot(1000);
    let upload = re_render::build_particle_billboard_upload(&billboards);
    let mut particle_texture_cache = ParticleTextureLoadCache::default();
    let texture_report = load_particle_texture_uploads_for_billboards(
        &provider,
        &particle_plan,
        &billboards,
        &mut particle_texture_cache,
    );
    let mut particle_renderer = re_render::ParticleRenderPipeline::new(
        renderer.device(),
        renderer.queue(),
        renderer.scene_format(),
        upload,
        &texture_report.textures,
    )?;
    let mut camera = scene_renderer.default_debug_camera();
    if let Some(instance) = scene_particle_plan.instances.first() {
        camera.target = instance.position;
        camera.distance = camera.distance.clamp(180.0, 900.0);
        camera.pitch_radians = camera.pitch_radians.clamp(0.25, 0.65);
    } else if let Some(billboard) = billboards.first() {
        camera.target = billboard.center;
        camera.distance = camera.distance.clamp(180.0, 900.0);
        camera.pitch_radians = camera.pitch_radians.clamp(0.25, 0.65);
    }
    let frame = renderer.render_scene_with_particles_offscreen(
        &mut scene_renderer,
        &mut particle_renderer,
        &camera,
    )?;
    let scene_stats = scene_renderer.stats();
    println!(
        "render_scene_particles_gpu_smoke path={} width={} height={} format={:?} draw_items={} visible_draw_items={} culled_draw_items={} sky_items={} world_items={} model_items={} world_dynamic_lights={} world_shadowblobs={} silhouette_shadows={} model_light_style_vertices={} particle_instances={} particle_billboards={} particle_draw_items={} particle_batches={} particle_gpu_textures={} particle_fallback_texture_batches={} fallback_bind_groups={} fallback_base_textures={} fallback_lightmap_textures={} readback_bytes={} color_hash={:016x} non_uniform_pixels={} texture_loaded={} texture_missing={} texture_decode_errors={}",
        scene_path,
        frame.width,
        frame.height,
        frame.format,
        frame.draw_items,
        frame.visible_draw_items,
        frame.culled_draw_items,
        frame.sky_items,
        frame.world_items,
        frame.model_items,
        scene_stats.world_dynamic_lights,
        scene_stats.world_shadowblobs,
        scene_stats.silhouette_shadows,
        scene_stats.model_light_style_vertices,
        scene_particle_plan.instances.len(),
        frame.particle_billboards,
        frame.particle_draw_items,
        frame.particle_batches,
        frame.particle_gpu_textures,
        frame.particle_fallback_texture_batches,
        frame.fallback_bind_groups,
        frame.fallback_base_textures,
        frame.fallback_lightmap_textures,
        frame.readback_bytes,
        frame.color_hash,
        frame.non_uniform_pixels,
        texture_report.loaded,
        texture_report.missing,
        texture_report.decode_errors
    );
    Ok(())
}

pub(crate) fn run_render_scene_gpu_smoke_batch(args: &Args) -> Result<()> {
    let mut provider = re_assets::AssetProvider::new();
    re_assets::mount_default_game_data(&mut provider, &args.game_data)
        .with_context(|| format!("mounting game files at {}", args.game_data.display()))?;
    let scene_paths = enumerate_scene_paths(&provider);
    let limit = args
        .render_scene_gpu_smoke_limit
        .unwrap_or(scene_paths.len());
    let renderer = pollster::block_on(re_render::HeadlessRenderer::new(
        re_render::OffscreenRenderConfig::default(),
    ))?;
    let mut build_cache = re_scene::RenderSceneBuildCache::new();
    let mut bitmap_cache = BitmapTextureLoadCache::default();

    let mut scenes_seen = 0usize;
    let mut scene_errors = 0usize;
    let mut gpu_errors = 0usize;
    let mut rendered = 0usize;
    let mut draw_items = 0usize;
    let mut sky_items = 0usize;
    let mut world_items = 0usize;
    let mut model_items = 0usize;
    let mut draw_bind_groups = 0usize;
    let mut fallback_bind_groups = 0usize;
    let mut fallback_base_textures = 0usize;
    let mut fallback_lightmap_textures = 0usize;
    let mut readback_bytes = 0usize;
    let mut non_uniform_pixels = 0usize;
    let mut color_hash_xor = 0u64;
    let mut bitmap_requests = 0usize;
    let mut bitmap_loaded = 0usize;
    let mut bitmap_rgba_bytes = 0usize;
    let mut bitmap_missing = 0usize;
    let mut bitmap_decode_errors = 0usize;
    let mut resource_buffers = 0usize;
    let mut resource_buffer_bytes = 0u64;
    let mut resource_textures = 0usize;
    let mut resource_draws = 0usize;

    for scene_path in scene_paths.into_iter().take(limit) {
        scenes_seen += 1;
        let plan = match re_scene::build_render_scene_plan_with_cache(
            &provider,
            &scene_path,
            &mut build_cache,
        ) {
            Ok(plan) => plan,
            Err(error) => {
                scene_errors += 1;
                println!(
                    "render_scene_gpu_smoke_scene path={} stage=plan error={}",
                    scene_path, error
                );
                continue;
            }
        };
        let upload = re_scene::build_scene_upload(&plan);
        if let Err(error) = re_render::validate_lightmap_payloads(&upload) {
            scene_errors += 1;
            println!(
                "render_scene_gpu_smoke_scene path={} stage=lightmap error={}",
                scene_path, error
            );
            continue;
        }

        let bitmap_report = load_bitmap_textures_for_upload(&provider, &upload, &mut bitmap_cache);
        bitmap_requests += bitmap_report.requests;
        bitmap_loaded += bitmap_report.loaded;
        bitmap_rgba_bytes += bitmap_report.rgba_bytes;
        bitmap_missing += bitmap_report.missing;
        bitmap_decode_errors += bitmap_report.decode_errors;
        if bitmap_report.missing != 0 || bitmap_report.decode_errors != 0 {
            scene_errors += 1;
            println!(
                "render_scene_gpu_smoke_scene path={} stage=bitmap missing={} decode_errors={}",
                scene_path, bitmap_report.missing, bitmap_report.decode_errors
            );
            continue;
        }

        let bounds = re_scene::SceneBounds::from_upload(&upload);
        let resources = match re_render::upload_scene_static_resources_with_bitmaps(
            renderer.device(),
            renderer.queue(),
            &upload,
            &bitmap_report.textures,
        ) {
            Ok(resources) => resources,
            Err(error) => {
                gpu_errors += 1;
                println!(
                    "render_scene_gpu_smoke_scene path={} stage=upload error={}",
                    scene_path, error
                );
                continue;
            }
        };
        resource_buffers += resources.blueprint.buffers.len();
        resource_buffer_bytes += resources.blueprint.total_buffer_bytes;
        resource_textures += resources.blueprint.textures.len();
        resource_draws += resources.blueprint.draws.len();

        let mut scene_renderer = re_render::SceneRenderPipeline::new(
            renderer.device(),
            renderer.queue(),
            renderer.scene_format(),
            resources,
            bounds,
        );
        let frame = match renderer.render_scene_offscreen(&mut scene_renderer) {
            Ok(frame) => frame,
            Err(error) => {
                gpu_errors += 1;
                println!(
                    "render_scene_gpu_smoke_scene path={} stage=render error={}",
                    scene_path, error
                );
                continue;
            }
        };
        let stats = scene_renderer.stats();
        rendered += 1;
        draw_items += frame.draw_items;
        sky_items += frame.sky_items;
        world_items += frame.world_items;
        model_items += frame.model_items;
        draw_bind_groups += stats.draw_bind_groups;
        fallback_bind_groups += frame.fallback_bind_groups;
        fallback_base_textures += frame.fallback_base_textures;
        fallback_lightmap_textures += frame.fallback_lightmap_textures;
        readback_bytes += frame.readback_bytes;
        non_uniform_pixels += frame.non_uniform_pixels;
        color_hash_xor ^= frame.color_hash;
    }

    println!(
        "render_scene_gpu_smoke_batch scenes={} rendered={} scene_errors={} gpu_errors={} width={} height={} format={:?} draw_items={} sky_items={} world_items={} model_items={} draw_bind_groups={} fallback_bind_groups={} fallback_base_textures={} fallback_lightmap_textures={} readback_bytes={} color_hash_xor={:016x} non_uniform_pixels={} bitmap_requests={} bitmap_loaded={} bitmap_rgba_bytes={} bitmap_missing={} bitmap_decode_errors={} bitmap_cached={} resource_buffers={} resource_buffer_bytes={} resource_textures={} resource_draws={} cached_levels={} cached_model_infos={} cached_nod_models={} cached_materials={}",
        scenes_seen,
        rendered,
        scene_errors,
        gpu_errors,
        re_render::OffscreenRenderConfig::default().width,
        re_render::OffscreenRenderConfig::default().height,
        renderer.scene_format(),
        draw_items,
        sky_items,
        world_items,
        model_items,
        draw_bind_groups,
        fallback_bind_groups,
        fallback_base_textures,
        fallback_lightmap_textures,
        readback_bytes,
        color_hash_xor,
        non_uniform_pixels,
        bitmap_requests,
        bitmap_loaded,
        bitmap_rgba_bytes,
        bitmap_missing,
        bitmap_decode_errors,
        bitmap_cache.loaded().textures.len(),
        resource_buffers,
        resource_buffer_bytes,
        resource_textures,
        resource_draws,
        build_cache.cached_level_count(),
        build_cache.cached_model_info_count(),
        build_cache.cached_nod_model_count(),
        build_cache.cached_material_count()
    );
    for missing in bitmap_cache.loaded().missing.values().take(16) {
        println!("render_scene_gpu_smoke_bitmap_missing name={missing}");
    }
    for (name, error) in bitmap_cache.loaded().decode_errors.iter().take(16) {
        println!("render_scene_gpu_smoke_bitmap_decode_error name={name} error={error}");
    }

    if args.render_scene_smoke_strict
        && (scene_errors != 0
            || gpu_errors != 0
            || bitmap_missing != 0
            || bitmap_decode_errors != 0)
    {
        bail!(
            "render scene GPU smoke strict failed: scene_errors={} gpu_errors={} bitmap_missing={} bitmap_decode_errors={}",
            scene_errors,
            gpu_errors,
            bitmap_missing,
            bitmap_decode_errors
        );
    }

    Ok(())
}

pub(crate) fn run_render_scene_smoke(args: &Args) -> Result<()> {
    let mut provider = re_assets::AssetProvider::new();
    re_assets::mount_default_game_data(&mut provider, &args.game_data)
        .with_context(|| format!("mounting game files at {}", args.game_data.display()))?;
    let scene_paths = enumerate_scene_paths(&provider);
    let limit = args.render_scene_smoke_limit.unwrap_or(scene_paths.len());
    let mut build_cache = re_scene::RenderSceneBuildCache::new();
    let mut bitmap_cache = BitmapTextureLoadCache::default();

    let mut scenes_seen = 0usize;
    let mut scene_error_count = 0usize;
    let mut scenes_with_level = 0usize;
    let mut level_batches = 0usize;
    let mut level_polygons = 0usize;
    let mut level_vertices = 0usize;
    let mut level_indices = 0usize;
    let mut level_lightmaps = 0usize;
    let mut level_lightmap_bindings = 0usize;
    let mut scenes_with_sky = 0usize;
    let mut sky_batches = 0usize;
    let mut sky_vertices = 0usize;
    let mut sky_indices = 0usize;
    let mut sky_passes = 0usize;
    let mut instances = 0usize;
    let mut drawables = 0usize;
    let mut model_batches = 0usize;
    let mut model_vertices = 0usize;
    let mut model_indices = 0usize;
    let mut model_prelit_vertices = 0usize;
    let mut model_passes = 0usize;
    let mut upload_world_vertices = 0usize;
    let mut upload_world_indices = 0usize;
    let mut upload_sky_vertices = 0usize;
    let mut upload_sky_indices = 0usize;
    let mut upload_model_vertices = 0usize;
    let mut upload_model_indices = 0usize;
    let mut upload_model_light_style_vertices = 0usize;
    let mut upload_vertex_bytes = 0usize;
    let mut upload_index_bytes = 0usize;
    let mut upload_textures = 0usize;
    let mut upload_lightmaps = 0usize;
    let mut upload_lightmap_rgba_bytes = 0usize;
    let mut bitmap_requests = 0usize;
    let mut bitmap_loaded = 0usize;
    let mut bitmap_rgba_bytes = 0usize;
    let mut bitmap_missing = 0usize;
    let mut bitmap_decode_errors = 0usize;
    let mut resource_buffers = 0usize;
    let mut resource_buffer_bytes = 0u64;
    let mut resource_textures = 0usize;
    let mut resource_draws = 0usize;
    let mut resource_material_binds = 0usize;
    let mut draw_items = 0usize;
    let mut draw_sky_items = 0usize;
    let mut draw_world_items = 0usize;
    let mut draw_model_items = 0usize;
    let mut draw_missing_material_binds = 0usize;
    let mut draw_missing_bitmap_textures = 0usize;
    let mut draw_missing_lightmap_textures = 0usize;
    let mut draw_multi_lightmap_draws = 0usize;
    let mut missing_models = 0usize;
    let mut model_geometry_failures = 0usize;
    let mut missing_templates = 0usize;
    let mut embedded_static_instances = 0usize;
    let mut surface_value_instances = 0usize;

    for scene_path in scene_paths.into_iter().take(limit) {
        scenes_seen += 1;
        let plan = match re_scene::build_render_scene_plan_with_cache(
            &provider,
            &scene_path,
            &mut build_cache,
        ) {
            Ok(plan) => plan,
            Err(error) => {
                scene_error_count += 1;
                println!(
                    "render_scene_smoke_scene path={} error={}",
                    scene_path, error
                );
                continue;
            }
        };

        if let Some(level) = &plan.level {
            scenes_with_level += 1;
            level_batches += level.geometry.batches.len();
            level_polygons += level.geometry.polygons.len();
            level_vertices += level.geometry.vertices.len();
            level_indices += level.geometry.indices.len();
            level_lightmaps += level.lightmap_count;
            level_lightmap_bindings += level.lightmap_bindings.len();
        }
        if let Some(sky) = &plan.sky {
            scenes_with_sky += 1;
            sky_batches += sky.geometry.batches.len();
            sky_vertices += sky.geometry.vertices.len();
            sky_indices += sky.geometry.indices.len();
            sky_passes += sky.render_plan.passes.len();
        }
        if let Some(animation) = &plan.sky_animation {
            println!(
                "render_scene_smoke_sky_animation path={} sky_model={} animation={} duration_ms={:.3} tracks={} bones={}",
                plan.scene_path,
                plan.sky.as_ref().map_or("", |sky| sky.model_name.as_str()),
                animation.name,
                animation.duration_ms,
                animation.tracks.len(),
                animation.bone_count
            );
        }
        if !plan.interest_points.is_empty() {
            let mut groups = plan
                .interest_points
                .iter()
                .map(|point| point.interest_num)
                .collect::<Vec<_>>();
            groups.sort_unstable();
            groups.dedup();
            println!(
                "render_scene_smoke_interest_points path={} points={} groups={:?}",
                plan.scene_path,
                plan.interest_points.len(),
                groups
            );
        }
        instances += plan.instances.len();
        drawables += plan.drawables.len();
        missing_models += plan.missing_models;
        model_geometry_failures += plan.model_geometry_failures;
        missing_templates += plan.missing_templates;
        embedded_static_instances += plan.embedded_static_instances;
        surface_value_instances += plan.surface_value_instances;

        for drawable in &plan.drawables {
            model_batches += drawable.geometry.batches.len();
            model_vertices += drawable.geometry.vertices.len();
            model_indices += drawable.geometry.indices.len();
            model_prelit_vertices += drawable
                .geometry
                .vertices
                .iter()
                .filter(|vertex| vertex.has_prelit_color)
                .count();
            model_passes += drawable.render_plan.passes.len();
        }

        let upload = re_scene::build_scene_upload(&plan);
        if let Some(world) = &upload.world {
            upload_world_vertices += world.vertices.len();
            upload_world_indices += world.indices.len();
            upload_lightmaps += world.lightmaps.len();
            upload_lightmap_rgba_bytes += world
                .lightmaps
                .iter()
                .map(|lightmap| lightmap.rgba_pixels.len())
                .sum::<usize>();
        }
        if let Some(sky) = &upload.sky {
            upload_sky_vertices += sky.vertices.len();
            upload_sky_indices += sky.indices.len();
        }
        upload_model_vertices += upload
            .drawables
            .iter()
            .map(|drawable| drawable.vertices.len())
            .sum::<usize>();
        upload_model_indices += upload
            .drawables
            .iter()
            .map(|drawable| drawable.indices.len())
            .sum::<usize>();
        let scene_light_style_vertices = upload
            .drawables
            .iter()
            .map(|drawable| drawable.light_style_vertices.len())
            .sum::<usize>();
        upload_model_light_style_vertices += scene_light_style_vertices;
        if scene_light_style_vertices != 0 {
            println!(
                "render_scene_smoke_light_styles path={} model_light_style_vertices={}",
                plan.scene_path, scene_light_style_vertices
            );
        }
        upload_vertex_bytes += upload.total_vertex_bytes;
        upload_index_bytes += upload.total_index_bytes;
        upload_textures += upload.textures.len();
        re_render::validate_lightmap_payloads(&upload)?;
        let bitmap_report = load_bitmap_textures_for_upload(&provider, &upload, &mut bitmap_cache);
        re_render::validate_bitmap_payloads(&bitmap_report.textures)?;
        bitmap_requests += bitmap_report.requests;
        bitmap_loaded += bitmap_report.loaded;
        bitmap_rgba_bytes += bitmap_report.rgba_bytes;
        bitmap_missing += bitmap_report.missing;
        bitmap_decode_errors += bitmap_report.decode_errors;
        let resources = re_render::build_scene_resource_blueprint(&upload);
        resource_buffers += resources.buffers.len();
        resource_buffer_bytes += resources.total_buffer_bytes;
        resource_textures += resources.textures.len();
        resource_draws += resources.draws.len();
        resource_material_binds += resources.material_binds.len();
        let draw_pass = re_render::build_scene_draw_pass_plan(&resources);
        draw_items += draw_pass.items.len();
        draw_sky_items += draw_pass.sky_items;
        draw_world_items += draw_pass.world_items;
        draw_model_items += draw_pass.model_items;
        draw_missing_material_binds += draw_pass.missing_material_binds;
        draw_missing_bitmap_textures += draw_pass.missing_bitmap_textures;
        draw_missing_lightmap_textures += draw_pass.missing_lightmap_textures;
        draw_multi_lightmap_draws += draw_pass.multi_lightmap_draws;
    }

    println!(
        "render_scene_smoke scenes={} scene_errors={} scenes_with_level={} level_batches={} level_polygons={} level_vertices={} level_indices={} level_lightmaps={} level_lightmap_bindings={} scenes_with_sky={} sky_batches={} sky_vertices={} sky_indices={} sky_passes={} instances={} drawables={} model_batches={} model_vertices={} model_indices={} model_prelit_vertices={} model_passes={} upload_world_vertices={} upload_world_indices={} upload_sky_vertices={} upload_sky_indices={} upload_model_vertices={} upload_model_indices={} upload_model_light_style_vertices={} upload_vertex_bytes={} upload_index_bytes={} upload_textures={} upload_lightmaps={} upload_lightmap_rgba_bytes={} bitmap_requests={} bitmap_loaded={} bitmap_rgba_bytes={} bitmap_missing={} bitmap_decode_errors={} bitmap_cached={} resource_buffers={} resource_buffer_bytes={} resource_textures={} resource_draws={} resource_material_binds={} draw_items={} draw_sky_items={} draw_world_items={} draw_model_items={} draw_missing_material_binds={} draw_missing_bitmap_textures={} draw_missing_lightmap_textures={} draw_multi_lightmap_draws={} missing_models={} model_geometry_failures={} missing_templates={} embedded_static={} surface_value_instances={} cached_levels={} cached_model_infos={} cached_nod_models={} cached_materials={}",
        scenes_seen,
        scene_error_count,
        scenes_with_level,
        level_batches,
        level_polygons,
        level_vertices,
        level_indices,
        level_lightmaps,
        level_lightmap_bindings,
        scenes_with_sky,
        sky_batches,
        sky_vertices,
        sky_indices,
        sky_passes,
        instances,
        drawables,
        model_batches,
        model_vertices,
        model_indices,
        model_prelit_vertices,
        model_passes,
        upload_world_vertices,
        upload_world_indices,
        upload_sky_vertices,
        upload_sky_indices,
        upload_model_vertices,
        upload_model_indices,
        upload_model_light_style_vertices,
        upload_vertex_bytes,
        upload_index_bytes,
        upload_textures,
        upload_lightmaps,
        upload_lightmap_rgba_bytes,
        bitmap_requests,
        bitmap_loaded,
        bitmap_rgba_bytes,
        bitmap_missing,
        bitmap_decode_errors,
        bitmap_cache.loaded().textures.len(),
        resource_buffers,
        resource_buffer_bytes,
        resource_textures,
        resource_draws,
        resource_material_binds,
        draw_items,
        draw_sky_items,
        draw_world_items,
        draw_model_items,
        draw_missing_material_binds,
        draw_missing_bitmap_textures,
        draw_missing_lightmap_textures,
        draw_multi_lightmap_draws,
        missing_models,
        model_geometry_failures,
        missing_templates,
        embedded_static_instances,
        surface_value_instances,
        build_cache.cached_level_count(),
        build_cache.cached_model_info_count(),
        build_cache.cached_nod_model_count(),
        build_cache.cached_material_count()
    );
    for missing in bitmap_cache.loaded().missing.values().take(16) {
        println!("render_scene_smoke_bitmap_missing name={missing}");
    }
    for (name, error) in bitmap_cache.loaded().decode_errors.iter().take(16) {
        println!("render_scene_smoke_bitmap_decode_error name={name} error={error}");
    }

    if args.render_scene_smoke_strict
        && (scene_error_count != 0
            || missing_models != 0
            || model_geometry_failures != 0
            || bitmap_missing != 0
            || bitmap_decode_errors != 0)
    {
        bail!(
            "render scene smoke strict failed: scene_errors={} missing_models={} model_geometry_failures={} bitmap_missing={} bitmap_decode_errors={}",
            scene_error_count,
            missing_models,
            model_geometry_failures,
            bitmap_missing,
            bitmap_decode_errors
        );
    }
    Ok(())
}

pub(crate) fn run_scene_smoke(args: &Args) -> Result<()> {
    let mut provider = re_assets::AssetProvider::new();
    re_assets::mount_default_game_data(&mut provider, &args.game_data)
        .with_context(|| format!("mounting game files at {}", args.game_data.display()))?;
    let base_runtime = re_game::load_game_script_runtime(&provider)?;
    let scene_paths = enumerate_scene_paths(&provider);
    let limit = args.scene_smoke_limit.unwrap_or(scene_paths.len());

    let mut scenes_seen = 0usize;
    let mut scene_error_count = 0usize;
    let mut scenes_with_scripts = 0usize;
    let mut script_count = 0usize;
    let mut invoked_count = 0usize;
    let mut returned_count = 0usize;
    let mut boundary_count = 0usize;
    let mut fault_count = 0usize;
    let mut unhandled_count = 0usize;
    let mut world_command_count = 0usize;
    let mut world_state_things = 0usize;
    let mut world_state_actors = 0usize;
    let mut world_state_players = 0usize;
    let mut world_state_sounds = 0usize;
    let mut world_state_camera_effects = 0usize;
    let mut world_state_preloaded_models = 0usize;
    let mut unhandled_by_method = BTreeMap::<String, usize>::new();

    for scene_path in scene_paths.into_iter().take(limit) {
        scenes_seen += 1;
        let mut runtime = base_runtime.clone();
        let plan = match re_game::build_codex_scene_script_plan(&provider, &runtime, &scene_path) {
            Ok(plan) => plan,
            Err(error) => {
                scene_error_count += 1;
                println!(
                    "codex_scene_smoke_scene path={} error={}",
                    scene_path, error
                );
                continue;
            }
        };
        if plan.script_bindings.is_empty() {
            continue;
        }
        scenes_with_scripts += 1;
        script_count += plan.script_bindings.len();
        let scene_runtime = re_game::CodexSceneRuntime::instantiate(plan, &mut runtime);
        let mut session = re_game::CodexSceneSession {
            script_runtime: runtime,
            scene_runtime,
        };

        let callback_names = session
            .scene_runtime
            .instances
            .iter()
            .flat_map(|instance| instance.binding.callbacks.iter())
            .map(|callback| callback.name.clone())
            .collect::<BTreeSet<_>>();
        for callback_name in callback_names {
            for (_, invocation) in session.invoke_all_callbacks_with_default_args(&callback_name) {
                invoked_count += 1;
                match invocation.exit {
                    re_game::CodexScriptExit::ReturnedVoid
                    | re_game::CodexScriptExit::ReturnedValue => returned_count += 1,
                    re_game::CodexScriptExit::NeedsHostBoundary => boundary_count += 1,
                    re_game::CodexScriptExit::Fault => fault_count += 1,
                    re_game::CodexScriptExit::StepLimit
                    | re_game::CodexScriptExit::Threw(_)
                    | re_game::CodexScriptExit::Unsupported => boundary_count += 1,
                }
            }
        }
        for (_, invocation) in session.fire_pending_timers_now() {
            invoked_count += 1;
            match invocation.exit {
                re_game::CodexScriptExit::ReturnedVoid
                | re_game::CodexScriptExit::ReturnedValue => returned_count += 1,
                re_game::CodexScriptExit::NeedsHostBoundary => boundary_count += 1,
                re_game::CodexScriptExit::Fault => fault_count += 1,
                re_game::CodexScriptExit::StepLimit
                | re_game::CodexScriptExit::Threw(_)
                | re_game::CodexScriptExit::Unsupported => boundary_count += 1,
            }
        }

        let mut world_state =
            re_game::RuntimeWorldState::from_scene_plan(&session.scene_runtime.plan);
        world_state.apply_host_commands(session.script_runtime.host());
        world_command_count += world_state.applied_command_count;
        world_state_things += world_state.things.len();
        world_state_actors += world_state.actors.len();
        world_state_players += world_state.players.len();
        world_state_sounds += world_state.sounds.len();
        world_state_camera_effects += world_state.camera.effects.len();
        world_state_preloaded_models += world_state.preloaded_models.len();

        let scene_unhandled = session.script_runtime.host().unhandled_native_calls();
        if !scene_unhandled.is_empty() {
            println!(
                "codex_scene_smoke_scene path={} scripts={} unhandled={}",
                scene_path,
                session.scene_runtime.instance_count(),
                scene_unhandled.len()
            );
        }
        unhandled_count += scene_unhandled.len();
        for event in scene_unhandled {
            *unhandled_by_method
                .entry(format!(
                    "{}.{}{}",
                    event.class_name, event.method_name, event.descriptor
                ))
                .or_default() += 1;
        }
    }

    println!(
        "codex_scene_smoke scenes={} scene_errors={} scenes_with_scripts={} scripts={} invoked={} returned={} boundary={} fault={} unhandled_native={} unique_unhandled_native={} world_commands={} world_things={} world_actors={} world_players={} world_sounds={} world_camera_effects={} world_preloaded_models={}",
        scenes_seen,
        scene_error_count,
        scenes_with_scripts,
        script_count,
        invoked_count,
        returned_count,
        boundary_count,
        fault_count,
        unhandled_count,
        unhandled_by_method.len(),
        world_command_count,
        world_state_things,
        world_state_actors,
        world_state_players,
        world_state_sounds,
        world_state_camera_effects,
        world_state_preloaded_models
    );
    let mut unhandled = unhandled_by_method.into_iter().collect::<Vec<_>>();
    unhandled.sort_by(|left, right| right.1.cmp(&left.1).then_with(|| left.0.cmp(&right.0)));
    for (method, count) in unhandled.into_iter().take(16) {
        println!(
            "codex_scene_smoke_unhandled method={} count={}",
            method, count
        );
    }
    if args.scene_smoke_strict
        && (scene_error_count != 0
            || boundary_count != 0
            || fault_count != 0
            || unhandled_count != 0)
    {
        bail!(
            "scene smoke strict failed: scene_errors={} boundary={} fault={} unhandled_native={}",
            scene_error_count,
            boundary_count,
            fault_count,
            unhandled_count
        );
    }
    Ok(())
}

pub(crate) fn enumerate_scene_paths(provider: &re_assets::AssetProvider) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec!["Scenes".to_owned()];
    while let Some(directory) = stack.pop() {
        for entry in provider.enumerate(&directory) {
            if entry.directory {
                stack.push(entry.relative_path);
            } else if entry.relative_path.to_ascii_lowercase().ends_with(".nsd") {
                out.push(entry.relative_path);
            }
        }
    }
    out.sort_by_key(|path| path.to_ascii_lowercase());
    out
}

pub(crate) fn describe_runtime_string(
    host: &re_game::RuntimeCodexHost,
    handle: Option<u32>,
) -> String {
    match handle {
        Some(handle) => host
            .string_value(handle)
            .map(|value| format!("{handle}:{value}"))
            .unwrap_or_else(|| handle.to_string()),
        None => "null".to_owned(),
    }
}

pub(crate) fn print_help() {
    println!(
        "ReRedemption\n\n  --game-data <path>                  Game folder (default: current directory)\n  --video-cpu                        Scale Bink frames on the CPU with Lanczos3 (default)\n  --video-catmull-rom                GPU cleanup and Catmull-Rom scaling\n  --video-fsr-denoise                Denoise and deblock before FSR 1.0\n  --video-fsr                        Scale Bink movies with FSR 1.0 (EASU + RCAS)\n  --video-linear                     Use plain bilinear Bink scaling without enhancement\n  --no-video                         Skip Bink videos only (also -novideo or /novideo)\n  --check-assets                      Run VFS/TGA/NAM smoke check\n  --particle-fx-plan                  Print game.npd emitter/material/texture runtime plan\n  --particle-runtime-smoke-ms <ms>    Tick all game.npd particle emitters and print billboard counts\n  --particle-render-plan-ms <ms>      Build particle billboard upload/draw plan after a runtime tick\n  --particle-gpu-smoke-ms <ms>        Render particle billboard plan to a headless wgpu target\n  --particle-template <name>          Resolve one thing template to a game.npd emitter\n  --scene-particle-plan <path>        Print particle emitters placed by one .nsd scene\n  --scene-plan <path>                 Print Codex script bindings for one .nsd scene\n  --render-scene <path>               Print renderer-facing asset plan for one .nsd scene\n  --render-scene-drawables <path>     Print model drawables selected for one .nsd scene\n  --render-scene-gpu-smoke <path>     Render one .nsd scene to a headless wgpu target\n  --render-scene-particles-gpu-smoke <path>\n                                      Render one .nsd scene plus scene particles headlessly\n  --render-scene-gpu-smoke-limit <n>  Headless-render first n .nsd scenes through wgpu\n  --render-scene-smoke-limit <n>      Build renderer-facing plans for first n .nsd scenes\n  --render-scene-smoke-strict         Fail render smoke on scene, bitmap, model, or GPU errors\n  --scene-call <name>                 Invoke a callback with default args for matching scene scripts\n  --scene-tick-ms <ms>                Advance Codex scene timers and invoke due timer callbacks\n  --scene-fire-timers                 Invoke all currently pending Codex scene timers immediately\n  --scene-smoke-limit <n>             Invoke all default scene callbacks for first n .nsd scenes\n  --scene-smoke-strict                Fail if scene smoke sees errors, host boundaries, faults, or unhandled natives\n  --console-command <line>            Execute one console command line through the console runtime\n  --window                            Open minimal winit shell\n  --window-scene <path>               Open a raw .nsd scene\n  --window-level <path>               Open a raw .nil level for geometry debug\n  --window-chronicle <path>           Open a .nsc Chronicle location initial scene\n  --window-location <name>            Location name/level/scene for --window-chronicle\n\nThe game's own options, with - or / before them:\n  -window, -full                      Play in a window (default) or on the whole screen\n  -size <width> [height]              Size of the window\n  -gamma <0.5-2>                      Brightness of the picture\n  -novsync                            Do not wait for the display between frames\n  -nofog                              Leave out the fog\n  -modellod <scale>                   How soon far models lose detail\n  -shadowdetail <mode> [detail height max full]\n                                      Kind of shadows, and how far they are cast\n  -nosound, -nocutscenes              Play without sound or movies\n  -user <folder>                      Files in this folder stand in for the game's\n  -chron <name>, -level <name>, -scene <name>\n                                      Where a new game begins"
    );
}

pub(crate) fn run_particle_template_resolution(
    game_data: &PathBuf,
    template_name: &str,
) -> Result<()> {
    let mut provider = re_assets::AssetProvider::new();
    re_assets::mount_default_game_data(&mut provider, game_data)
        .with_context(|| format!("mounting game files at {}", game_data.display()))?;
    let mut render_cache = re_scene::RenderSceneBuildCache::new();
    let template_files = render_cache.template_files(&provider)?;
    let particle_plan = re_scene::build_particle_fx_runtime_plan(&provider, &template_files)?;
    let emitter_index = re_scene::resolve_template_particle_emitter_index(
        template_name,
        &template_files,
        &particle_plan,
    )?;
    match emitter_index.and_then(|index| particle_plan.emitters.get(index)) {
        Some(emitter) => println!(
            "particle_template name={} resolved=true emitter={} emitter_type={:?} material={} spawned_template={}",
            template_name,
            emitter.emitter.name,
            emitter.emitter.emitter_type,
            emitter.emitter.material_name,
            emitter.emitter.template_name,
        ),
        None => println!("particle_template name={} resolved=false", template_name),
    }
    Ok(())
}

pub(crate) fn run_particle_fx_plan(game_data: &PathBuf) -> Result<()> {
    let plan =
        re_scene::build_particle_fx_runtime_plan_from_game_data(game_data).with_context(|| {
            format!(
                "building particle FX runtime plan from {}",
                game_data.display()
            )
        })?;
    let loaded_textures = plan
        .textures
        .iter()
        .filter(|texture| texture.loaded)
        .count();
    let missing_textures = plan.textures.len().saturating_sub(loaded_textures);
    let texture_rgba_bytes = plan
        .textures
        .iter()
        .filter_map(|texture| texture.rgba_byte_len)
        .sum::<usize>();
    let implied_materials = plan
        .materials
        .iter()
        .filter(|material| material.implied_from_tga)
        .count();
    let explicit_materials = plan.materials.len().saturating_sub(implied_materials);
    let emitters_with_material = plan
        .emitters
        .iter()
        .filter(|emitter| emitter.emitter.has_material)
        .count();
    let emitters_with_template = plan
        .emitters
        .iter()
        .filter(|emitter| emitter.emitter.has_template)
        .count();
    let emitters_with_storage = plan
        .emitters
        .iter()
        .filter(|emitter| emitter.emitter.estimated_live_storage_bytes > 0)
        .count();
    let max_particles = plan
        .emitters
        .iter()
        .map(|emitter| emitter.emitter.max_particles)
        .max()
        .unwrap_or(0);
    let typed_parameters = plan
        .emitters
        .iter()
        .map(|emitter| emitter.emitter.parsed_parameters.len())
        .sum::<usize>();
    let untyped_parameters = plan
        .emitters
        .iter()
        .map(|emitter| emitter.emitter.untyped_parameters.len())
        .sum::<usize>();
    let mut type_counts = BTreeMap::<String, usize>::new();
    for emitter in &plan.emitters {
        *type_counts
            .entry(emitter.emitter.type_name.clone())
            .or_default() += 1;
    }
    let type_summary = type_counts
        .iter()
        .map(|(name, count)| format!("{name}:{count}"))
        .collect::<Vec<_>>()
        .join(",");

    println!(
        "particle_fx_plan ready={} table={} emitters={} emitter_types={} emitters_with_material={} emitters_with_template={} emitters_with_storage={} max_particles={} materials={} explicit_materials={} implied_materials={} resolved_materials={} missing_materials={} textures={} loaded_textures={} missing_textures={} texture_rgba_bytes={} resolved_templates={} missing_templates={} total_live_storage_bytes={} typed_parameters={} untyped_parameters={}",
        plan.ready,
        plan.table_name,
        plan.emitters.len(),
        type_summary,
        emitters_with_material,
        emitters_with_template,
        emitters_with_storage,
        max_particles,
        plan.materials.len(),
        explicit_materials,
        implied_materials,
        plan.resolved_materials,
        plan.missing_materials,
        plan.textures.len(),
        loaded_textures,
        missing_textures,
        texture_rgba_bytes,
        plan.resolved_templates,
        plan.missing_templates,
        plan.total_live_storage_bytes,
        typed_parameters,
        untyped_parameters
    );
    for texture in plan.textures.iter().filter(|texture| !texture.loaded) {
        println!("particle_fx_missing_texture name={}", texture.name);
    }

    Ok(())
}

pub(crate) fn run_particle_runtime_smoke(game_data: &PathBuf, simulated_ms: f32) -> Result<()> {
    let plan =
        re_scene::build_particle_fx_runtime_plan_from_game_data(game_data).with_context(|| {
            format!(
                "building particle FX runtime plan from {}",
                game_data.display()
            )
        })?;
    let report = re_scene::build_particle_runtime_smoke_report(&plan, simulated_ms);
    println!(
        "particle_runtime_smoke simulated_ms={} emitters={} particle_slots={} simulated_emitters={} active_particles={} billboards={}",
        simulated_ms,
        report.emitters,
        report.particle_slots,
        report.simulated_emitters,
        report.active_particles,
        report.billboards
    );
    Ok(())
}

pub(crate) fn run_particle_render_plan(game_data: &PathBuf, simulated_ms: f32) -> Result<()> {
    let plan =
        re_scene::build_particle_fx_runtime_plan_from_game_data(game_data).with_context(|| {
            format!(
                "building particle FX runtime plan from {}",
                game_data.display()
            )
        })?;
    let billboards = build_particle_billboard_snapshot(&plan, simulated_ms);
    let upload = re_render::build_particle_billboard_upload(&billboards);
    let draw_plan = re_render::build_particle_draw_plan(&upload);
    println!(
        "particle_render_plan simulated_ms={} billboards={} vertices={} indices={} batches={} draw_items={} missing_texture_billboards={} vertex_bytes={} index_bytes={}",
        simulated_ms,
        upload.billboard_count,
        upload.vertices.len(),
        upload.indices.len(),
        upload.batches.len(),
        draw_plan.items.len(),
        upload.missing_texture_billboards,
        upload.total_vertex_bytes,
        upload.total_index_bytes
    );
    Ok(())
}

pub(crate) fn run_particle_gpu_smoke(game_data: &PathBuf, simulated_ms: f32) -> Result<()> {
    let mut provider = re_assets::AssetProvider::new();
    re_assets::mount_default_game_data(&mut provider, game_data)
        .with_context(|| format!("mounting game files at {}", game_data.display()))?;
    let plan =
        re_scene::build_particle_fx_runtime_plan_from_game_data(game_data).with_context(|| {
            format!(
                "building particle FX runtime plan from {}",
                game_data.display()
            )
        })?;
    let billboards = build_particle_billboard_snapshot(&plan, simulated_ms);
    let upload = re_render::build_particle_billboard_upload(&billboards);
    let mut particle_texture_cache = ParticleTextureLoadCache::default();
    let texture_report = load_particle_texture_uploads_for_billboards(
        &provider,
        &plan,
        &billboards,
        &mut particle_texture_cache,
    );
    let renderer = pollster::block_on(re_render::HeadlessRenderer::new(
        re_render::OffscreenRenderConfig::default(),
    ))?;
    let mut particles = re_render::ParticleRenderPipeline::new(
        renderer.device(),
        renderer.queue(),
        renderer.scene_format(),
        upload,
        &texture_report.textures,
    )?;
    let frame = renderer.render_particles_offscreen(&mut particles)?;
    let world_quads = billboards
        .iter()
        .filter(|billboard| billboard.world_corners.is_some())
        .count();
    let streaks = billboards
        .iter()
        .filter(|billboard| billboard.streak_end.is_some())
        .count();
    let trail_names = plan
        .emitters
        .iter()
        .filter(|emitter| emitter.emitter.emitter_type == re_formats::ParticleEmitterType::Trail)
        .map(|emitter| emitter.emitter.name.to_ascii_lowercase())
        .collect::<BTreeSet<_>>();
    let ring_names = plan
        .emitters
        .iter()
        .filter(|emitter| emitter.emitter.emitter_type == re_formats::ParticleEmitterType::Ring)
        .map(|emitter| emitter.emitter.name.to_ascii_lowercase())
        .collect::<BTreeSet<_>>();
    let trail_quads = billboards
        .iter()
        .filter(|billboard| {
            billboard.world_corner_uvs.is_some()
                && trail_names.contains(&billboard.emitter_name.to_ascii_lowercase())
        })
        .count();
    let ring_quads = billboards
        .iter()
        .filter(|billboard| {
            billboard.world_corner_uvs.is_some()
                && ring_names.contains(&billboard.emitter_name.to_ascii_lowercase())
        })
        .count();
    println!(
        "particle_gpu_smoke simulated_ms={} width={} height={} format={:?} billboards={} world_quads={} trail_quads={} ring_quads={} streaks={} draw_items={} batches={} gpu_textures={} fallback_texture_batches={} readback_bytes={} color_hash={:016x} non_uniform_pixels={} texture_requests={} texture_loaded={} texture_missing={} texture_decode_errors={} texture_rgba_bytes={}",
        simulated_ms,
        frame.width,
        frame.height,
        frame.format,
        frame.billboards,
        world_quads,
        trail_quads,
        ring_quads,
        streaks,
        frame.draw_items,
        frame.batches,
        frame.gpu_textures,
        frame.fallback_texture_batches,
        frame.readback_bytes,
        frame.color_hash,
        frame.non_uniform_pixels,
        texture_report.requests,
        texture_report.loaded,
        texture_report.missing,
        texture_report.decode_errors,
        texture_report.rgba_bytes
    );
    for missing in particle_texture_cache.missing.values().take(16) {
        println!("particle_gpu_smoke_texture_missing name={missing}");
    }
    for (name, error) in particle_texture_cache.decode_errors.iter().take(16) {
        println!("particle_gpu_smoke_texture_decode_error name={name} error={error}");
    }
    let missing_texture_emitters = billboards
        .iter()
        .filter(|billboard| billboard.texture_indices.is_empty())
        .map(|billboard| billboard.emitter_name.as_str())
        .collect::<BTreeSet<_>>();
    for emitter in missing_texture_emitters.iter().take(16) {
        println!("particle_gpu_smoke_fallback_emitter name={emitter}");
    }
    Ok(())
}

pub(crate) fn run_scene_particle_plan(game_data: &PathBuf, scene_path: &str) -> Result<()> {
    let mut provider = re_assets::AssetProvider::new();
    re_assets::mount_default_game_data(&mut provider, game_data)
        .with_context(|| format!("mounting game files at {}", game_data.display()))?;
    let (plan, particle_plan, billboards) =
        re_scene::build_scene_particle_billboards(&provider, scene_path, 1000.0)
            .with_context(|| format!("building scene particle plan for {scene_path}"))?;
    let upload = re_render::build_particle_billboard_upload(&billboards);
    let draw_plan = re_render::build_particle_draw_plan(&upload);
    println!(
        "scene_particle_plan path={} scene={} instances={} missing_emitters={} unresolved_templates={} billboards={} batches={} draw_items={} missing_texture_billboards={}",
        scene_path,
        plan.scene_name,
        plan.instances.len(),
        plan.missing_emitters,
        plan.unresolved_templates,
        billboards.len(),
        upload.batches.len(),
        draw_plan.items.len(),
        upload.missing_texture_billboards
    );
    for instance in plan.instances.iter().take(16) {
        let material = instance
            .material_index
            .and_then(|index| particle_plan.materials.get(index));
        let material_name = material
            .map(|material| material.name.as_str())
            .unwrap_or("");
        let material_blend = material
            .map(|material| format!("{:?}", material.blend))
            .unwrap_or_else(|| "Alpha".to_owned());
        println!(
            "scene_particle_instance thing={} guid={} template={} emitter={} material={} blend={} position=({:.3},{:.3},{:.3}) textures={}",
            instance.thing_index,
            instance.thing_guid,
            instance.template_name.as_deref().unwrap_or(""),
            instance.emitter_name,
            material_name,
            material_blend,
            instance.position[0],
            instance.position[1],
            instance.position[2],
            instance.texture_indices.len()
        );
    }
    Ok(())
}

pub(crate) fn build_particle_billboard_snapshot(
    plan: &re_scene::ParticleFxRuntimePlan,
    simulated_ms: f32,
) -> Vec<re_scene::ParticleBillboard> {
    let mut billboards = Vec::new();
    for config in re_scene::build_particle_runtime_configs(plan) {
        let mut state = re_scene::ParticleEmitterState::new(config);
        state.tick(simulated_ms, [0.0; 3]);
        billboards.extend(state.billboard_snapshot());
    }
    billboards
}

#[derive(Default)]
pub(crate) struct ParticleTextureLoadReport {
    pub(crate) textures: Vec<re_render::ParticleTextureUpload>,
    pub(crate) requests: usize,
    pub(crate) loaded: usize,
    pub(crate) missing: usize,
    pub(crate) decode_errors: usize,
    pub(crate) rgba_bytes: usize,
}

#[derive(Default)]
pub(crate) struct ParticleTextureLoadCache {
    pub(crate) textures: BTreeMap<String, re_render::BitmapTextureUpload>,
    pub(crate) missing: BTreeMap<String, String>,
    pub(crate) decode_errors: BTreeMap<String, String>,
}

impl ParticleTextureLoadCache {
    /// Whether the texture called `name` was read, or was not tried yet.
    pub(crate) fn may_have(&self, name: &str) -> bool {
        let key = name.to_ascii_lowercase();
        !self.missing.contains_key(&key) && !self.decode_errors.contains_key(&key)
    }
}

pub(crate) fn load_particle_texture_uploads_for_billboards(
    provider: &re_assets::AssetProvider,
    plan: &re_scene::ParticleFxRuntimePlan,
    billboards: &[re_scene::ParticleBillboard],
    cache: &mut ParticleTextureLoadCache,
) -> ParticleTextureLoadReport {
    let texture_indices = billboards
        .iter()
        .flat_map(|billboard| billboard.texture_indices.iter().copied())
        .collect::<BTreeSet<_>>();
    load_particle_texture_uploads_for_indices(provider, plan, texture_indices, cache)
}

pub(crate) fn load_particle_texture_uploads_for_indices<I>(
    provider: &re_assets::AssetProvider,
    plan: &re_scene::ParticleFxRuntimePlan,
    texture_indices: I,
    cache: &mut ParticleTextureLoadCache,
) -> ParticleTextureLoadReport
where
    I: IntoIterator<Item = usize>,
{
    let mut report = ParticleTextureLoadReport::default();
    let mip_options = load_bitmap_mip_options(provider);
    for texture_index in texture_indices {
        let Some(texture) = plan.textures.get(texture_index) else {
            continue;
        };
        let key = texture.name.to_ascii_lowercase();
        report.requests += 1;
        if let Some(upload) = cache.textures.get(&key) {
            let mut upload = upload.clone();
            upload.user_count = texture.user_count;
            report.rgba_bytes += upload.rgba_byte_len();
            report.loaded += 1;
            report.textures.push(re_render::ParticleTextureUpload {
                texture_index: texture_index as u32,
                texture: upload,
            });
            continue;
        }
        if cache.missing.contains_key(&key) {
            report.missing += 1;
            continue;
        }
        if cache.decode_errors.contains_key(&key) {
            report.decode_errors += 1;
            continue;
        }
        match re_assets::load_material_rgba_texture(provider, &texture.name) {
            Ok(asset) => {
                let prepared = re_render::prepare_bitmap_texture_mips(
                    asset.width,
                    asset.height,
                    &asset.rgba,
                    mip_options,
                );
                let upload = re_render::BitmapTextureUpload {
                    name: texture.name.clone(),
                    resolved_path: asset.resolved_path,
                    width: prepared.width,
                    height: prepared.height,
                    mip_levels: prepared.mip_levels.into(),
                    rgba_pixels: prepared.rgba_pixels.into(),
                    no_mip: false,
                    user_count: texture.user_count,
                };
                cache.textures.insert(key, upload.clone());
                report.rgba_bytes += upload.rgba_byte_len();
                report.loaded += 1;
                report.textures.push(re_render::ParticleTextureUpload {
                    texture_index: texture_index as u32,
                    texture: upload,
                });
            }
            Err(re_assets::TextureAssetError::Asset(re_assets::AssetError::NotFound {
                ..
            })) => {
                report.missing += 1;
                cache.missing.insert(key, texture.name.clone());
            }
            Err(error) => {
                report.decode_errors += 1;
                cache.decode_errors.insert(key, error.to_string());
            }
        }
    }
    report
}
