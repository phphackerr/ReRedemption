//! Render-plan report for one scene (`--render-scene`).

use crate::*;

pub(crate) fn print_render_scene_report(args: &Args, scene_path: &str) -> Result<()> {
    let mut provider = re_assets::AssetProvider::new();
    re_assets::mount_default_game_data(&mut provider, &args.game_data)
        .with_context(|| format!("mounting game files at {}", args.game_data.display()))?;
    let plan = re_scene::build_render_scene_plan(&provider, scene_path)
        .with_context(|| format!("building render scene plan for {scene_path}"))?;
    let level_sector_count = plan.level.as_ref().map_or(0, |level| level.sector_count);
    let level_lightmap_count = plan.level.as_ref().map_or(0, |level| level.lightmap_count);
    let level_lightmap_rgba_bytes = plan
        .level
        .as_ref()
        .map_or(0, |level| level.lightmap_rgba_bytes);
    let level_batches = plan
        .level
        .as_ref()
        .map_or(0, |level| level.geometry.batches.len());
    let level_polygons = plan
        .level
        .as_ref()
        .map_or(0, |level| level.geometry.polygons.len());
    let level_vertices = plan
        .level
        .as_ref()
        .map_or(0, |level| level.geometry.vertices.len());
    let level_indices = plan
        .level
        .as_ref()
        .map_or(0, |level| level.geometry.indices.len());
    let level_materials = plan
        .level
        .as_ref()
        .map_or(0, |level| level.render_materials.len());
    let level_passes = plan
        .level
        .as_ref()
        .map_or(0, |level| level.pass_plans.len());
    let level_lightmap_bindings = plan
        .level
        .as_ref()
        .map_or(0, |level| level.lightmap_bindings.len());
    let sky_model_name = plan.sky.as_ref().map_or("", |sky| sky.model_name.as_str());
    let sky_animation_name = plan.sky_animation_name.as_deref().unwrap_or("");
    let sky_animation_duration_ms = plan
        .sky_animation
        .as_ref()
        .map_or(0.0, |animation| animation.duration_ms);
    let sky_animation_tracks = plan
        .sky_animation
        .as_ref()
        .map_or(0, |animation| animation.tracks.len());
    let sky_batches = plan
        .sky
        .as_ref()
        .map_or(0, |sky| sky.geometry.batches.len());
    let sky_vertices = plan
        .sky
        .as_ref()
        .map_or(0, |sky| sky.geometry.vertices.len());
    let sky_indices = plan
        .sky
        .as_ref()
        .map_or(0, |sky| sky.geometry.indices.len());
    let sky_passes = plan
        .sky
        .as_ref()
        .map_or(0, |sky| sky.render_plan.passes.len());
    let model_batches = plan
        .drawables
        .iter()
        .map(|drawable| drawable.geometry.batches.len())
        .sum::<usize>();
    let model_vertices = plan
        .drawables
        .iter()
        .map(|drawable| drawable.geometry.vertices.len())
        .sum::<usize>();
    let model_indices = plan
        .drawables
        .iter()
        .map(|drawable| drawable.geometry.indices.len())
        .sum::<usize>();
    let model_prelit_vertices = plan
        .drawables
        .iter()
        .flat_map(|drawable| drawable.geometry.vertices.iter())
        .filter(|vertex| vertex.has_prelit_color)
        .count();
    let model_passes = plan
        .drawables
        .iter()
        .map(|drawable| drawable.render_plan.passes.len())
        .sum::<usize>();
    let model_motion_sets = plan
        .drawables
        .iter()
        .filter(|drawable| drawable.motion_set.is_some())
        .count();
    let model_motion_entries = plan
        .drawables
        .iter()
        .filter_map(|drawable| drawable.motion_set.as_ref())
        .map(|motion_set| motion_set.motions.len())
        .sum::<usize>();
    let upload = re_scene::build_scene_upload(&plan);
    let upload_world_vertices = upload
        .world
        .as_ref()
        .map_or(0, |world| world.vertices.len());
    let upload_world_indices = upload.world.as_ref().map_or(0, |world| world.indices.len());
    let upload_lightmaps = upload
        .world
        .as_ref()
        .map_or(0, |world| world.lightmaps.len());
    let upload_lightmap_rgba_bytes = upload.world.as_ref().map_or(0, |world| {
        world
            .lightmaps
            .iter()
            .map(|lightmap| lightmap.rgba_pixels.len())
            .sum::<usize>()
    });
    let upload_sky_vertices = upload.sky.as_ref().map_or(0, |sky| sky.vertices.len());
    let upload_sky_indices = upload.sky.as_ref().map_or(0, |sky| sky.indices.len());
    let upload_model_vertices = upload
        .drawables
        .iter()
        .map(|drawable| drawable.vertices.len())
        .sum::<usize>();
    let upload_model_indices = upload
        .drawables
        .iter()
        .map(|drawable| drawable.indices.len())
        .sum::<usize>();
    re_render::validate_lightmap_payloads(&upload)?;
    let mut bitmap_cache = BitmapTextureLoadCache::default();
    let bitmap_report = load_bitmap_textures_for_upload(&provider, &upload, &mut bitmap_cache);
    re_render::validate_bitmap_payloads(&bitmap_report.textures)?;
    let resources = re_render::build_scene_resource_blueprint(&upload);
    let draw_pass = re_render::build_scene_draw_pass_plan(&resources);
    let camera_start = plan
        .debug_camera_start
        .map(|start| {
            format!(
                "{:.3},{:.3},{:.3}/{:.3},{:.3},{:.3}/{}",
                start.position[0],
                start.position[1],
                start.position[2],
                start.forward[0],
                start.forward[1],
                start.forward[2],
                start.sector_index
            )
        })
        .unwrap_or_else(|| "none".to_owned());
    println!(
        "render_scene_visual path={} gamma={:.3} trilinear_filtering={} max_thing_shadows={} shadow_height={:.3} shadow_max_distance={:.3} shadow_full_distance={:.3} fog_enabled={} fog_mode={} fog_color={:.3},{:.3},{:.3} fog_start_or_density={:.6} fog_end={:.3} fog_far_clip={:.3} fog_raw_flags={} debug_camera_start={}",
        plan.scene_path,
        plan.visual.gamma,
        plan.visual.trilinear_filtering,
        plan.visual.max_thing_shadows,
        plan.visual.shadow_height,
        plan.visual.shadow_max_distance,
        plan.visual.shadow_full_distance,
        plan.visual.fog.enabled,
        plan.visual.fog.mode,
        plan.visual.fog.color_rgb[0],
        plan.visual.fog.color_rgb[1],
        plan.visual.fog.color_rgb[2],
        plan.visual.fog.start_or_density,
        plan.visual.fog.end,
        plan.visual.fog.far_clip,
        plan.visual.fog.raw_flags,
        camera_start,
    );
    for (index, start) in plan.player_starts.iter().enumerate() {
        println!(
            "render_scene_player_start path={} index={} entrance={} order={} position={:.3},{:.3},{:.3} forward={:.3},{:.3},{:.3} sector={}",
            plan.scene_path,
            index,
            start.entrance_num,
            start.order,
            start.position[0],
            start.position[1],
            start.position[2],
            start.forward[0],
            start.forward[1],
            start.forward[2],
            start.sector_index
        );
    }
    for (index, start) in plan.alternate_starts.iter().enumerate() {
        println!(
            "render_scene_alternate_start path={} index={} entrance={} order={} position={:.3},{:.3},{:.3} forward={:.3},{:.3},{:.3} sector={}",
            plan.scene_path,
            index,
            start.entrance_num,
            start.order,
            start.position[0],
            start.position[1],
            start.position[2],
            start.forward[0],
            start.forward[1],
            start.forward[2],
            start.sector_index
        );
    }
    println!(
        "render_scene path={} scene={} primary={} lighting={} dependencies={} player_starts={} alternate_starts={} interest_points={} level_sectors={} level_lightmaps={} level_lightmap_rgba_bytes={} level_batches={} level_polygons={} level_vertices={} level_indices={} level_materials={} level_passes={} level_lightmap_bindings={} sky_model={} sky_animation={} sky_animation_duration_ms={:.3} sky_animation_tracks={} sky_batches={} sky_vertices={} sky_indices={} sky_passes={} instances={} drawables={} weapon_fx={} actor_ai={} model_batches={} model_vertices={} model_indices={} model_prelit_vertices={} model_passes={} model_motion_sets={} model_motion_entries={} upload_world_vertices={} upload_world_indices={} upload_sky_vertices={} upload_sky_indices={} upload_model_vertices={} upload_model_indices={} upload_vertex_bytes={} upload_index_bytes={} upload_textures={} upload_lightmaps={} upload_lightmap_rgba_bytes={} bitmap_requests={} bitmap_loaded={} bitmap_rgba_bytes={} bitmap_missing={} bitmap_decode_errors={} resource_buffers={} resource_buffer_bytes={} resource_textures={} resource_draws={} resource_material_binds={} draw_items={} draw_sky_items={} draw_world_items={} draw_model_items={} draw_missing_material_binds={} draw_missing_bitmap_textures={} draw_missing_lightmap_textures={} draw_multi_lightmap_draws={} materials={} unique_models={} missing_models={} model_geometry_failures={} missing_templates={} embedded_static={} surface_value_instances={}",
        plan.scene_path,
        plan.scene_name,
        plan.primary_level_name,
        plan.lighting_level_name,
        plan.dependencies.len(),
        plan.player_starts.len(),
        plan.alternate_starts.len(),
        plan.interest_points.len(),
        level_sector_count,
        level_lightmap_count,
        level_lightmap_rgba_bytes,
        level_batches,
        level_polygons,
        level_vertices,
        level_indices,
        level_materials,
        level_passes,
        level_lightmap_bindings,
        sky_model_name,
        sky_animation_name,
        sky_animation_duration_ms,
        sky_animation_tracks,
        sky_batches,
        sky_vertices,
        sky_indices,
        sky_passes,
        plan.instances.len(),
        plan.drawables.len(),
        plan.weapon_fx.len(),
        plan.actor_ai.len(),
        model_batches,
        model_vertices,
        model_indices,
        model_prelit_vertices,
        model_passes,
        model_motion_sets,
        model_motion_entries,
        upload_world_vertices,
        upload_world_indices,
        upload_sky_vertices,
        upload_sky_indices,
        upload_model_vertices,
        upload_model_indices,
        upload.total_vertex_bytes,
        upload.total_index_bytes,
        upload.textures.len(),
        upload_lightmaps,
        upload_lightmap_rgba_bytes,
        bitmap_report.requests,
        bitmap_report.loaded,
        bitmap_report.rgba_bytes,
        bitmap_report.missing,
        bitmap_report.decode_errors,
        resources.buffers.len(),
        resources.total_buffer_bytes,
        resources.textures.len(),
        resources.draws.len(),
        resources.material_binds.len(),
        draw_pass.items.len(),
        draw_pass.sky_items,
        draw_pass.world_items,
        draw_pass.model_items,
        draw_pass.missing_material_binds,
        draw_pass.missing_bitmap_textures,
        draw_pass.missing_lightmap_textures,
        draw_pass.multi_lightmap_draws,
        plan.materials.len(),
        plan.unique_models,
        plan.missing_models,
        plan.model_geometry_failures,
        plan.missing_templates,
        plan.embedded_static_instances,
        plan.surface_value_instances
    );
    print_render_scene_sky_diagnostics(&plan, &upload);
    print_render_scene_world_wrapper_diagnostics(&plan);
    Ok(())
}
