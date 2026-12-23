//! Material parameters, bind groups and textures.

use std::sync::Arc;

use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BitmapMipLevelUpload {
    pub width: u32,
    pub height: u32,
    pub rgba_pixels: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BitmapMipOptions {
    pub max_mip_size: u32,
    pub max_mips: u32,
    pub skip_mips: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparedBitmapTexture {
    pub width: u16,
    pub height: u16,
    pub rgba_pixels: Vec<u8>,
    pub mip_levels: Vec<BitmapMipLevelUpload>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BitmapTextureUpload {
    pub name: String,
    pub resolved_path: String,
    pub width: u16,
    pub height: u16,
    pub rgba_pixels: Arc<[u8]>,
    pub mip_levels: Arc<[BitmapMipLevelUpload]>,
    pub no_mip: bool,
    pub user_count: usize,
}

#[derive(Debug, Clone)]
pub struct GpuBitmapTexture {
    pub name: String,
    pub resolved_path: String,
    pub width: u32,
    pub height: u32,
    pub format: wgpu::TextureFormat,
    pub rgba_byte_len: usize,
    pub mip_level_count: u32,
    pub no_mip: bool,
    pub user_count: usize,
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
}

pub fn upload_scene_static_resources_with_bitmaps(
    device: &wgpu::Device,
    queue: &crate::FrameQueue,
    upload: &RenderSceneUpload,
    bitmap_textures: &[BitmapTextureUpload],
) -> Result<GpuSceneStaticResources, GpuUploadError> {
    upload_changed_scene_static_resources(device, queue, upload, bitmap_textures, None)
}

/// Uploads a scene that was drawn with `previous` until something in it changed. The pictures
/// already on the graphics card stay there.
pub fn upload_changed_scene_static_resources(
    device: &wgpu::Device,
    queue: &crate::FrameQueue,
    upload: &RenderSceneUpload,
    bitmap_textures: &[BitmapTextureUpload],
    previous: Option<&GpuSceneStaticResources>,
) -> Result<GpuSceneStaticResources, GpuUploadError> {
    validate_lightmap_payloads(upload)?;
    validate_bitmap_payloads(bitmap_textures)?;
    let drawn = || upload.sky.iter().chain(upload.drawables.iter());
    let (blueprint, world_vertices, model_vertices) = std::thread::scope(|scope| {
        let blueprint = scope.spawn(|| build_scene_resource_blueprint(upload));
        let world_vertices = upload
            .world
            .as_ref()
            .map(|world| world.vertices.clone())
            .unwrap_or_default();
        let vertex_count = drawn().map(|drawable| drawable.vertices.len());
        let mut model_vertices =
            Vec::<ModelUploadVertex>::with_capacity(vertex_count.sum::<usize>() + SPARE_VERTICES);
        for drawable in drawn() {
            model_vertices.extend_from_slice(&drawable.vertices);
        }
        let blueprint = blueprint.join().expect("the scene's blueprint is built");
        (blueprint, world_vertices, model_vertices)
    });
    let world_vertex = upload.world.as_ref().and_then(|_| {
        create_buffer_init_if_not_empty(
            device,
            &format!("{} world vertex buffer", upload.scene_name),
            bytemuck::cast_slice(&world_vertices),
            wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        )
    });
    let world_index = upload.world.as_ref().and_then(|world| {
        create_buffer_init_if_not_empty(
            device,
            &format!("{} world index buffer", upload.scene_name),
            bytemuck::cast_slice(&world.indices),
            wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
        )
    });

    let mut models = ModelRecords::default();
    let (mut vertex_base, mut index_base) = (0u32, 0u32);
    if let Some(sky) = &upload.sky {
        if let Some(animation) = &sky.animation {
            models.animations.push(GpuModelAnimationDrawable {
                vertex_base,
                vertex_count: sky.vertices.len() as u32,
                drawable_index: None,
                parent_pose_drawable_index: None,
                animation: animation.clone(),
                animation_start_time_ms: 0,
                animation_speed: 1.0,
                looping: true,
                crossfade: None,
            });
        }
        models.add_light_style_vertices(None, sky, vertex_base);
        vertex_base = sky.vertices.len() as u32;
        index_base = sky.indices.len() as u32;
    }
    for (index, drawable) in upload.drawables.iter().enumerate() {
        models.add(
            index,
            drawable,
            ModelPlace::of(drawable, vertex_base, index_base),
        );
        vertex_base += drawable.vertices.len() as u32;
        index_base += drawable.indices.len() as u32;
    }
    let index_count = drawn().map(|drawable| drawable.indices.len());
    let mut model_indices = Vec::<u32>::with_capacity(index_count.sum::<usize>() + SPARE_INDICES);
    for drawable in drawn() {
        model_indices.extend_from_slice(&drawable.indices);
    }

    let model_vertex = create_buffer_with_room(
        device,
        &format!("{} model vertex buffer", upload.scene_name),
        &model_vertices,
        ROOM_FOR_VERTICES,
        wgpu::BufferUsages::VERTEX,
    );
    let model_index = create_buffer_with_room(
        device,
        &format!("{} model index buffer", upload.scene_name),
        &model_indices,
        ROOM_FOR_INDICES,
        wgpu::BufferUsages::INDEX,
    );
    let silhouette_shadows = upload
        .silhouette_shadows
        .iter()
        .map(|shadow| placed_shadow(shadow, &models.drawables))
        .collect::<Vec<_>>();
    let silhouette_shadow_masks = silhouette_shadows
        .iter()
        .enumerate()
        .map(|(index, shadow)| {
            // The mask is drawn anew before the shadow is next seen.
            if let Some(mask) =
                previous.and_then(|previous| previous.silhouette_shadow_masks.get(index))
            {
                return mask.clone();
            }
            let mask = rasterize_silhouette_shadow_mask_from_model(
                shadow,
                &model_vertices,
                &model_indices,
            );
            upload_silhouette_shadow_mask_texture(device, queue, &upload.scene_name, index, &mask)
        })
        .collect::<Vec<_>>();

    let mut lightmaps = Vec::new();
    if let Some(world) = &upload.world {
        for lightmap in &world.lightmaps {
            let name = format!("{}:lightmap:{}", world.level_name, lightmap.lightmap_index);
            let width = u32::from(lightmap.width);
            let height = u32::from(lightmap.height);
            let kept = previous
                .and_then(|previous| previous.lightmaps.get(lightmaps.len()))
                .filter(|kept| (kept.width, kept.height) == (width, height) && kept.name == name);
            if let Some(kept) = kept {
                lightmaps.push(kept.clone());
                continue;
            }
            let size = wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            };
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some(&name),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &lightmap.rgba_pixels,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(width * 4),
                    rows_per_image: Some(height),
                },
                size,
            );
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            lightmaps.push(GpuLightmapTexture {
                name,
                lightmap_index: lightmap.lightmap_index,
                width,
                height,
                rgba_byte_len: lightmap.rgba_pixels.len(),
                texture,
                view,
            });
        }
    }

    let kept_bitmaps = previous
        .into_iter()
        .flat_map(|previous| &previous.bitmaps)
        .map(|bitmap| (bitmap.name.as_str(), bitmap))
        .collect::<BTreeMap<_, _>>();
    let bitmaps = bitmap_textures
        .iter()
        .map(|bitmap| match kept_bitmaps.get(bitmap.name.as_str()) {
            Some(kept) if kept.shows(bitmap) => Ok(GpuBitmapTexture {
                user_count: bitmap.user_count,
                ..(*kept).clone()
            }),
            _ => upload_bitmap_texture(device, queue, bitmap),
        })
        .collect::<Result<Vec<_>, GpuUploadError>>()?;

    let shadow_receivers_by_sector = shadow_receivers_by_sector(&blueprint.world_shadow_receivers);
    let silhouette_shadow_receiver_ranges = silhouette_shadows
        .iter()
        .map(|shadow| shadow_receiver_ranges(&blueprint, &shadow_receivers_by_sector, shadow))
        .collect::<Vec<_>>();

    Ok(GpuSceneStaticResources {
        blueprint,
        buffers: GpuSceneBuffers {
            world_vertex,
            world_index,
            model_vertex,
            model_index,
        },
        lightmaps,
        bitmaps,
        world_index_count: upload
            .world
            .as_ref()
            .map_or(0, |world| world.indices.len() as u32),
        default_model_ambient_rgb: upload.default_model_ambient_rgb,
        sector_model_ambient: upload.sector_model_ambient.clone(),
        world_vertices,
        sky_vertex_count: upload.sky.as_ref().map_or(0, |sky| sky.vertices.len()),
        world_indices: upload
            .world
            .as_ref()
            .map_or_else(Vec::new, |world| world.indices.clone()),
        model_vertices,
        model_indices,
        silhouette_shadows,
        silhouette_shadow_masks,
        active_silhouette_shadow_indices: upload
            .silhouette_shadows
            .iter()
            .enumerate()
            .filter_map(|(index, shadow)| (shadow.alpha > 0.0).then_some(index))
            .take(MAX_ACTIVE_SILHOUETTE_SHADOW_DRAWS)
            .collect(),
        max_thing_shadows: upload.visual.max_thing_shadows as usize,
        silhouette_shadow_receiver_ranges,
        shadow_receivers_by_sector,
        silhouette_shadows_outdated: vec![true; upload.silhouette_shadows.len()],
        parts_without_shadow: BTreeSet::new(),
        silhouette_shadow_drawings: Vec::new(),
        silhouette_receivers_outdated: vec![false; upload.silhouette_shadows.len()],
        outdated_shadowblob_things: BTreeSet::new(),
        model_animation_scratch: AnimationScratch::default(),
        model_animation_scratches: Vec::new(),
        model_light_style_vertices: models.light_style_vertices,
        thing_lit_drawables: BTreeSet::new(),
        model_drawables: models.drawables,
        model_lod_surfaces: models.lod_surfaces,
        model_animation_drawables: models.animations,
        model_lipsync_samples: BTreeMap::new(),
        active_shadow_sectors: BTreeSet::new(),
    })
}

fn shadow_receiver_ranges(
    blueprint: &SceneResourceBlueprint,
    receivers_by_sector: &[Vec<u32>],
    shadow: &SilhouetteShadowUpload,
) -> Vec<(u32, u32)> {
    silhouette_shadow_receiver_ranges(
        shadow,
        &blueprint.world_shadow_receivers,
        receivers_by_sector,
        blueprint.visual.shadow_height,
        &blueprint.sector_topology,
        caster_sector(&blueprint.world_shadow_casters, shadow.thing_index),
    )
}

/// How much may join a scene before its buffers have to grow.
const ROOM_FOR_VERTICES: usize = 16 * 1024;
const ROOM_FOR_INDICES: usize = 4 * ROOM_FOR_VERTICES;
/// The same for the lists kept here: moving those is slow, and room costs them nothing.
const SPARE_VERTICES: usize = 4 * ROOM_FOR_VERTICES;
const SPARE_INDICES: usize = 4 * ROOM_FOR_INDICES;

/// Where the vertices and indices of a model are, and how many fit there.
#[derive(Clone, Copy)]
struct ModelPlace {
    vertex_base: u32,
    index_base: u32,
    vertex_room: u32,
    index_room: u32,
}

impl ModelPlace {
    /// A place with room for just this `drawable`.
    fn of(drawable: &re_scene::ModelUploadDrawable, vertex_base: u32, index_base: u32) -> Self {
        Self {
            vertex_base,
            index_base,
            vertex_room: drawable.vertices.len() as u32,
            index_room: drawable.indices.len() as u32,
        }
    }
}

/// A `shadow` of an upload with its sources where the scene keeps their models.
fn placed_shadow(
    shadow: &SilhouetteShadowUpload,
    drawables: &[GpuModelDrawableInfo],
) -> SilhouetteShadowUpload {
    let mut shadow = shadow.clone();
    for source in &mut shadow.source_ranges {
        let drawable = &drawables[source.drawable_index];
        source.vertex_base += drawable.vertex_base;
        source.first_index += drawable.index_base;
    }
    shadow
}

/// What is kept of each model of a scene besides its vertices and indices.
#[derive(Default)]
struct ModelRecords {
    light_style_vertices: Vec<GpuModelLightStyleVertex>,
    drawables: Vec<GpuModelDrawableInfo>,
    lod_surfaces: Vec<GpuModelLodSurface>,
    animations: Vec<GpuModelAnimationDrawable>,
}

impl ModelRecords {
    fn add(
        &mut self,
        drawable_index: usize,
        drawable: &re_scene::ModelUploadDrawable,
        place: ModelPlace,
    ) {
        self.drawables.push(GpuModelDrawableInfo {
            drawable_index,
            thing_index: drawable.thing_index,
            thing_guid: drawable.thing_guid,
            thing_type: drawable.thing_type,
            parent_pose_drawable_index: drawable.parent_pose_drawable_index,
            frame_position: drawable.frame_position,
            frame_aux_vector: drawable.frame_aux_vector,
            current_scale: [1.0; 3],
            has_prelit_colors: drawable.has_prelit_colors,
            ambient_rgb: drawable.ambient_rgb,
            global_light_rgb: drawable.global_light_rgb,
            global_light_direction: drawable.global_light_direction,
            global_light_intensity: drawable.global_light_intensity,
            global_light_style_id: drawable.global_light_style_id,
            sector_index: drawable.sector_index,
            vertex_base: place.vertex_base,
            vertex_count: drawable.vertices.len() as u32,
            index_base: place.index_base,
            vertex_room: place.vertex_room,
            index_room: place.index_room,
            lod_last_camera_depth: None,
        });
        self.add_lod_surfaces(drawable_index, drawable, place.index_base);
        if let Some(animation) = &drawable.animation {
            self.animations.push(GpuModelAnimationDrawable {
                vertex_base: place.vertex_base,
                vertex_count: drawable.vertices.len() as u32,
                drawable_index: Some(drawable_index),
                parent_pose_drawable_index: drawable.parent_pose_drawable_index,
                animation: animation.clone(),
                animation_start_time_ms: 0,
                animation_speed: 1.0,
                looping: !animation.plays_once,
                crossfade: None,
            });
        }
        self.add_light_style_vertices(Some(drawable_index), drawable, place.vertex_base);
    }

    fn add_lod_surfaces(
        &mut self,
        drawable_index: usize,
        drawable: &re_scene::ModelUploadDrawable,
        index_base: u32,
    ) {
        for batch in &drawable.batches {
            if batch.lod_collapse_indices.len() < batch.vertex_count as usize
                || batch.min_vertex_count >= batch.vertex_count
            {
                continue;
            }
            let start = batch.first_index as usize;
            let end = start.saturating_add(batch.index_count as usize);
            let Some(original_indices) = drawable.indices.get(start..end) else {
                continue;
            };
            self.lod_surfaces.push(GpuModelLodSurface {
                drawable_index,
                batch_index: batch.batch_index,
                first_index: index_base.saturating_add(batch.first_index),
                original_indices: original_indices.to_vec(),
                first_vertex: batch.first_vertex,
                vertex_count: batch.vertex_count,
                min_vertex_count: batch.min_vertex_count,
                collapse_indices: batch.lod_collapse_indices.clone(),
                current_vertex_count: batch.vertex_count,
                current_index_count: batch.index_count,
            });
        }
    }

    fn add_light_style_vertices(
        &mut self,
        drawable_index: Option<usize>,
        drawable: &re_scene::ModelUploadDrawable,
        vertex_base: u32,
    ) {
        for animated in &drawable.light_style_vertices {
            self.light_style_vertices.push(GpuModelLightStyleVertex {
                vertex_index: vertex_base.saturating_add(animated.vertex_index),
                drawable_index,
                base_color_rgba: animated.base_color_rgba,
                contributions: animated.contributions.clone(),
            });
        }
    }
}

impl GpuSceneStaticResources {
    /// Brings the drawables `remade` up to `upload`, along with the pictures it has that are not
    /// here yet, `bitmaps`. The models carry on with their clips, apart from the `changed` ones;
    /// clips that play once start at `now_ms`. Returns the new numbers of what is drawn.
    pub(crate) fn update_models(
        &mut self,
        device: &wgpu::Device,
        queue: &crate::FrameQueue,
        upload: &RenderSceneUpload,
        bitmaps: &[BitmapTextureUpload],
        remade: &BTreeSet<usize>,
        changed: &[usize],
        now_ms: u64,
    ) -> Result<DrawNumbers, GpuUploadError> {
        validate_bitmap_payloads(bitmaps)?;
        for bitmap in bitmaps {
            self.bitmaps
                .push(upload_bitmap_texture(device, queue, bitmap)?);
        }
        let (first_vertex, first_index) = (self.model_vertices.len(), self.model_indices.len());
        let mut models = ModelRecords::default();
        let (mut vertices, mut indices) = (Vec::new(), Vec::new());
        for &index in remade {
            let drawable = &upload.drawables[index];
            let place = self.place_model(index, drawable);
            let (vertex, first) = (place.vertex_base as usize, place.index_base as usize);
            if vertex < first_vertex {
                vertices.push((vertex, vertex + drawable.vertices.len()));
            }
            if first < first_index {
                indices.push((first, first + drawable.indices.len()));
            }
            models.add(index, drawable, place);
        }
        let numbers =
            update_models_in_blueprint(&mut self.blueprint, upload, remade, &models.drawables);

        for info in models.drawables {
            match self.model_drawables.get_mut(info.drawable_index) {
                Some(shown) => *shown = info,
                None => self.model_drawables.push(info),
            }
        }
        let is_remade = |index: Option<usize>| index.is_some_and(|index| remade.contains(&index));
        self.model_light_style_vertices
            .retain(|vertex| !is_remade(vertex.drawable_index));
        self.model_light_style_vertices
            .extend(models.light_style_vertices);
        self.model_lod_surfaces
            .retain(|surface| !remade.contains(&surface.drawable_index));
        self.model_lod_surfaces.extend(models.lod_surfaces);
        for animation in &mut models.animations {
            if !animation.looping {
                animation.animation_start_time_ms = now_ms;
            }
        }
        let shown = self
            .model_animation_drawables
            .extract_if(.., |animation| is_remade(animation.drawable_index))
            .collect::<Vec<_>>();
        carry_model_animations(
            &mut models.animations,
            &shown,
            &self.model_drawables,
            changed,
        );
        self.model_animation_drawables.extend(models.animations);

        let label = format!("{} model vertex buffer", upload.scene_name);
        add_to_buffer(
            device,
            queue,
            &label,
            &mut self.buffers.model_vertex,
            &self.model_vertices,
            first_vertex,
            ROOM_FOR_VERTICES,
            wgpu::BufferUsages::VERTEX,
        );
        let label = format!("{} model index buffer", upload.scene_name);
        add_to_buffer(
            device,
            queue,
            &label,
            &mut self.buffers.model_index,
            &self.model_indices,
            first_index,
            ROOM_FOR_INDICES,
            wgpu::BufferUsages::INDEX,
        );
        if let Some(buffer) = &self.buffers.model_vertex {
            write_vertex_ranges(queue, buffer, &self.model_vertices, &mut vertices);
        }
        if let Some(buffer) = &self.buffers.model_index {
            write_vertex_ranges(queue, buffer, &self.model_indices, &mut indices);
        }
        self.update_shadows_of_models(device, queue, upload, remade);
        Ok(numbers)
    }

    /// Puts the vertices and indices of a model where those it had before were, or at the end
    /// if there is no room for them.
    fn place_model(
        &mut self,
        index: usize,
        drawable: &re_scene::ModelUploadDrawable,
    ) -> ModelPlace {
        let (vertices, indices) = (&drawable.vertices, &drawable.indices);
        let shown = self.model_drawables.get(index);
        if let Some(shown) = shown.filter(|shown| {
            vertices.len() <= shown.vertex_room as usize
                && indices.len() <= shown.index_room as usize
        }) {
            let place = ModelPlace {
                vertex_base: shown.vertex_base,
                index_base: shown.index_base,
                vertex_room: shown.vertex_room,
                index_room: shown.index_room,
            };
            let (vertex, index) = (place.vertex_base as usize, place.index_base as usize);
            self.model_vertices[vertex..][..vertices.len()].copy_from_slice(vertices);
            self.model_indices[index..][..indices.len()].copy_from_slice(indices);
            return place;
        }
        let (vertex, index) = (self.model_vertices.len(), self.model_indices.len());
        self.model_vertices.extend_from_slice(vertices);
        self.model_indices.extend_from_slice(indices);
        ModelPlace::of(drawable, vertex as u32, index as u32)
    }

    /// Brings the shadows of the things that the drawables `remade` belong to up to `upload`.
    fn update_shadows_of_models(
        &mut self,
        device: &wgpu::Device,
        queue: &crate::FrameQueue,
        upload: &RenderSceneUpload,
        remade: &BTreeSet<usize>,
    ) {
        let remade = remade.iter().map(|&index| &upload.drawables[index]);
        let casting = remade.clone().filter(|drawable| drawable.casts_shadow);
        let things = casting
            .map(|drawable| drawable.thing_index)
            .collect::<BTreeSet<_>>();
        if things.is_empty() {
            return;
        }
        let full = remade.filter(|drawable| drawable.casts_full_shadow);
        let blueprint = &mut self.blueprint;
        blueprint
            .full_shadow_casters
            .retain(|(thing, _)| !things.contains(thing));
        blueprint
            .full_shadow_casters
            .extend(full.map(|drawable| (drawable.thing_index, drawable.thing_guid)));
        if let Some(world) = &upload.world {
            let casters = &mut blueprint.world_shadow_casters;
            casters.retain(|caster| !things.contains(&caster.thing_index));
            let made = world.shadow_casters.iter().cloned();
            casters.extend(made.filter(|caster| things.contains(&caster.thing_index)));
            let sources = &mut blueprint.world_shadow_sources;
            sources.retain(|source| !things.contains(&source.thing_index));
            let made = world.shadow_sources.iter().cloned();
            sources.extend(made.filter(|source| things.contains(&source.thing_index)));
        }
        self.outdated_shadowblob_things.extend(&things);

        for (index, shadow) in upload.silhouette_shadows.iter().enumerate() {
            if !things.contains(&shadow.thing_index) {
                continue;
            }
            let shadow = placed_shadow(shadow, &self.model_drawables);
            let receivers =
                shadow_receiver_ranges(&self.blueprint, &self.shadow_receivers_by_sector, &shadow);
            if index < self.silhouette_shadows.len() {
                // Its mask is drawn anew before it is next seen.
                self.silhouette_shadow_receiver_ranges[index] = receivers;
                self.silhouette_shadows_outdated[index] = true;
                self.silhouette_receivers_outdated[index] = false;
                self.silhouette_shadows[index] = shadow;
                continue;
            }
            let mask = rasterize_silhouette_shadow_mask_from_model(
                &shadow,
                &self.model_vertices,
                &self.model_indices,
            );
            self.silhouette_shadow_masks
                .push(upload_silhouette_shadow_mask_texture(
                    device,
                    queue,
                    &upload.scene_name,
                    index,
                    &mask,
                ));
            self.silhouette_shadow_receiver_ranges.push(receivers);
            self.silhouette_shadows_outdated.push(true);
            self.silhouette_receivers_outdated.push(false);
            self.silhouette_shadows.push(shadow);
        }
    }
}

impl GpuBitmapTexture {
    /// Whether this is the picture `bitmap` would become on the graphics card.
    fn shows(&self, bitmap: &BitmapTextureUpload) -> bool {
        self.resolved_path == bitmap.resolved_path
            && (self.width, self.height) == (u32::from(bitmap.width), u32::from(bitmap.height))
            && self.mip_level_count == bitmap.mip_level_count()
            && self.no_mip == bitmap.no_mip
    }
}

pub fn validate_bitmap_payloads(textures: &[BitmapTextureUpload]) -> Result<(), GpuUploadError> {
    for texture in textures {
        let expected_bytes = usize::from(texture.width) * usize::from(texture.height) * 4;
        if texture.rgba_pixels.len() != expected_bytes {
            return Err(GpuUploadError::BitmapPayloadSizeMismatch {
                name: texture.name.clone(),
                width: texture.width,
                height: texture.height,
                actual_bytes: texture.rgba_pixels.len(),
                expected_bytes,
            });
        }
        for (mip_index, mip) in texture.effective_mip_levels().iter().enumerate() {
            let expected_bytes = mip.width as usize * mip.height as usize * 4;
            if mip.rgba_pixels.len() != expected_bytes {
                return Err(GpuUploadError::BitmapMipPayloadSizeMismatch {
                    name: texture.name.clone(),
                    mip_level: mip_index as u32 + 1,
                    width: mip.width,
                    height: mip.height,
                    actual_bytes: mip.rgba_pixels.len(),
                    expected_bytes,
                });
            }
        }
    }
    Ok(())
}

pub fn generate_bitmap_mip_levels(
    width: u16,
    height: u16,
    rgba_pixels: &[u8],
    options: BitmapMipOptions,
) -> Vec<BitmapMipLevelUpload> {
    prepare_bitmap_texture_mips(width, height, rgba_pixels, options).mip_levels
}

pub fn prepare_bitmap_texture_mips(
    width: u16,
    height: u16,
    rgba_pixels: &[u8],
    options: BitmapMipOptions,
) -> PreparedBitmapTexture {
    let base_width = u32::from(width).max(1);
    let base_height = u32::from(height).max(1);
    if rgba_pixels.len() != base_width as usize * base_height as usize * 4 {
        return PreparedBitmapTexture {
            width,
            height,
            rgba_pixels: rgba_pixels.to_vec(),
            mip_levels: Vec::new(),
        };
    }

    let mut current_width = base_width;
    let mut current_height = base_height;
    let mut current_pixels = rgba_pixels.to_vec();
    let max_mip_size = options.max_mip_size.max(1);
    let mut skipped_base_levels = 0u32;
    while (current_width > 1 && current_height > 1)
        && (current_width > max_mip_size
            || current_height > max_mip_size
            || skipped_base_levels < options.skip_mips)
    {
        let next_width = (current_width / 2).max(1);
        let next_height = (current_height / 2).max(1);
        current_pixels = downsample_rgba_box(
            &current_pixels,
            current_width,
            current_height,
            next_width,
            next_height,
        );
        current_width = next_width;
        current_height = next_height;
        skipped_base_levels += 1;
    }

    let mip_levels = generate_bitmap_mip_levels_from_base(
        current_width,
        current_height,
        &current_pixels,
        options.max_mips,
    );

    PreparedBitmapTexture {
        width: current_width as u16,
        height: current_height as u16,
        rgba_pixels: current_pixels,
        mip_levels,
    }
}

pub(crate) fn generate_bitmap_mip_levels_from_base(
    base_width: u32,
    base_height: u32,
    rgba_pixels: &[u8],
    max_mips: u32,
) -> Vec<BitmapMipLevelUpload> {
    if max_mips <= 1 || rgba_pixels.len() != base_width as usize * base_height as usize * 4 {
        return Vec::new();
    }

    let mut current_width = base_width;
    let mut current_height = base_height;
    let mut current_pixels = rgba_pixels.to_vec();
    let mut built_levels = 0u32;
    let mut emitted_levels = Vec::new();
    let max_generated_levels = max_mips.saturating_sub(1);

    while (current_width > 1 || current_height > 1) && built_levels < max_generated_levels {
        let next_width = (current_width / 2).max(1);
        let next_height = (current_height / 2).max(1);
        let next_pixels = downsample_rgba_box(
            &current_pixels,
            current_width,
            current_height,
            next_width,
            next_height,
        );
        built_levels += 1;

        emitted_levels.push(BitmapMipLevelUpload {
            width: next_width,
            height: next_height,
            rgba_pixels: next_pixels.clone(),
        });

        current_width = next_width;
        current_height = next_height;
        current_pixels = next_pixels;
    }

    emitted_levels
}

pub(crate) fn upload_bitmap_texture(
    device: &wgpu::Device,
    queue: &crate::FrameQueue,
    bitmap: &BitmapTextureUpload,
) -> Result<GpuBitmapTexture, GpuUploadError> {
    let expected_bytes = usize::from(bitmap.width) * usize::from(bitmap.height) * 4;
    if bitmap.rgba_pixels.len() != expected_bytes {
        return Err(GpuUploadError::BitmapPayloadSizeMismatch {
            name: bitmap.name.clone(),
            width: bitmap.width,
            height: bitmap.height,
            actual_bytes: bitmap.rgba_pixels.len(),
            expected_bytes,
        });
    }
    let width = u32::from(bitmap.width);
    let height = u32::from(bitmap.height);
    let size = wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    };
    let format = texture_format_for_request(crate::TextureSemantic::Bitmap, &bitmap.name);
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(&bitmap.name),
        size,
        mip_level_count: bitmap.mip_level_count(),
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &bitmap.rgba_pixels,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(width * 4),
            rows_per_image: Some(height),
        },
        size,
    );
    for (mip_index, mip) in bitmap.effective_mip_levels().iter().enumerate() {
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: mip_index as u32 + 1,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &mip.rgba_pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(mip.width * 4),
                rows_per_image: Some(mip.height),
            },
            wgpu::Extent3d {
                width: mip.width,
                height: mip.height,
                depth_or_array_layers: 1,
            },
        );
    }
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    Ok(GpuBitmapTexture {
        name: bitmap.name.clone(),
        resolved_path: bitmap.resolved_path.clone(),
        width,
        height,
        format,
        rgba_byte_len: bitmap.rgba_byte_len(),
        mip_level_count: bitmap.mip_level_count(),
        no_mip: bitmap.no_mip,
        user_count: bitmap.user_count,
        texture,
        view,
    })
}
