use bytemuck::{Pod, Zeroable};
use std::collections::BTreeMap;
use wgpu::util::DeviceExt;

const MISSING_INDEX: u32 = u32::MAX;

const PARTICLE_SHADER: &str = include_str!("../shaders/particle.wgsl");

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Pod, Zeroable)]
pub struct ParticleUploadVertex {
    pub center: [f32; 3],
    pub size: f32,
    pub corner: [f32; 2],
    pub uv: [f32; 2],
    pub color_rgba: [f32; 4],
    pub particle_id: u32,
    pub material_index: u32,
    pub texture_index: u32,
    pub _pad0: u32,
    pub beam_direction: [f32; 4],
    pub beam_origin: [f32; 4],
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParticleWorldQuad {
    pub positions: [[f32; 3]; 4],
    pub uvs: [[f32; 2]; 4],
    pub color_rgba: [f32; 4],
    pub particle_id: u32,
    pub material_index: Option<u32>,
    pub texture_index: Option<u32>,
    pub pipeline: ParticlePipelineKind,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ParticleUploadBatch {
    pub pipeline: ParticlePipelineKind,
    pub batch_index: u32,
    pub first_index: u32,
    pub index_count: u32,
    pub first_vertex: u32,
    pub vertex_count: u32,
    pub billboard_count: u32,
    pub material_index: Option<u32>,
    pub texture_index: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ParticleUploadPlan {
    pub vertices: Vec<ParticleUploadVertex>,
    pub indices: Vec<u32>,
    pub batches: Vec<ParticleUploadBatch>,
    pub billboard_count: usize,
    pub missing_texture_billboards: usize,
    pub total_vertex_bytes: usize,
    pub total_index_bytes: usize,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum ParticlePipelineKind {
    #[default]
    AlphaBlend,
    Additive,
    Subtractive,
    Glow,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParticleDrawItem {
    pub pipeline: ParticlePipelineKind,
    pub batch_index: u32,
    pub first_index: u32,
    pub index_count: u32,
    pub base_vertex: i32,
    pub material_index: Option<u32>,
    pub texture_index: Option<u32>,
    pub billboard_count: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ParticleDrawPlan {
    pub items: Vec<ParticleDrawItem>,
    pub billboards: usize,
    pub batches: usize,
    pub missing_texture_billboards: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParticleTextureUpload {
    pub texture_index: u32,
    pub texture: crate::BitmapTextureUpload,
}

#[derive(Debug)]
pub struct GpuParticleTexture {
    pub texture_index: u32,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub rgba_byte_len: usize,
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParticleRenderPipelineStats {
    pub draw_items: usize,
    pub billboards: usize,
    pub batches: usize,
    pub gpu_textures: usize,
    pub fallback_texture_batches: usize,
    pub vertex_bytes: usize,
    pub index_bytes: usize,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
struct ParticleGlobalsUniform {
    view_proj: [[f32; 4]; 4],
    camera_right: [f32; 4],
    camera_up: [f32; 4],
    camera_position: [f32; 4],
}

#[derive(Debug)]
pub struct ParticleRenderPipeline {
    upload: ParticleUploadPlan,
    draw_plan: ParticleDrawPlan,
    vertex_buffer: Option<wgpu::Buffer>,
    index_buffer: Option<wgpu::Buffer>,
    globals_buffer: wgpu::Buffer,
    globals_bind_group: wgpu::BindGroup,
    /// The same for what a mirror shows, and the part of the screen it covers.
    mirror_globals_buffer: wgpu::Buffer,
    mirror_globals_bind_group: wgpu::BindGroup,
    mirror_scissor: Option<[u32; 4]>,
    _globals_bind_group_layout: wgpu::BindGroupLayout,
    _texture_bind_group_layout: wgpu::BindGroupLayout,
    alpha_pipeline: wgpu::RenderPipeline,
    additive_pipeline: wgpu::RenderPipeline,
    subtractive_pipeline: wgpu::RenderPipeline,
    glow_pipeline: wgpu::RenderPipeline,
    _fallback_texture: wgpu::Texture,
    _fallback_view: wgpu::TextureView,
    fallback_bind_group: wgpu::BindGroup,
    _sampler: wgpu::Sampler,
    textures: Vec<GpuParticleTexture>,
    texture_bind_groups: BTreeMap<u32, wgpu::BindGroup>,
}

impl ParticleRenderPipeline {
    pub fn new(
        device: &wgpu::Device,
        queue: &crate::FrameQueue,
        surface_format: wgpu::TextureFormat,
        upload: ParticleUploadPlan,
        texture_uploads: &[ParticleTextureUpload],
    ) -> Result<Self, crate::GpuUploadError> {
        validate_particle_texture_uploads(texture_uploads)?;
        let draw_plan = build_particle_draw_plan(&upload);
        let vertex_buffer = create_buffer_init_if_not_empty(
            device,
            "ReRedemption particle vertex buffer",
            bytemuck::cast_slice(&upload.vertices),
            wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        );
        let index_buffer = create_buffer_init_if_not_empty(
            device,
            "ReRedemption particle index buffer",
            bytemuck::cast_slice(&upload.indices),
            wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
        );
        let globals = ParticleGlobalsUniform {
            view_proj: identity_matrix(),
            camera_right: [1.0, 0.0, 0.0, 0.0],
            camera_up: [0.0, 1.0, 0.0, 0.0],
            camera_position: [0.0, 0.0, 1.0, 1.0],
        };
        let [globals_buffer, mirror_globals_buffer] = std::array::from_fn(|_| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("ReRedemption particle globals"),
                contents: bytemuck::bytes_of(&globals),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            })
        });
        let globals_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("ReRedemption particle globals layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });
        let [globals_bind_group, mirror_globals_bind_group] =
            [&globals_buffer, &mirror_globals_buffer].map(|buffer| {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("ReRedemption particle globals bind group"),
                    layout: &globals_bind_group_layout,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: buffer.as_entire_binding(),
                    }],
                })
            });
        let texture_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("ReRedemption particle texture layout"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
            });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ReRedemption particle pipeline layout"),
            bind_group_layouts: &[
                Some(&globals_bind_group_layout),
                Some(&texture_bind_group_layout),
            ],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ReRedemption particle shader"),
            source: wgpu::ShaderSource::Wgsl(PARTICLE_SHADER.into()),
        });
        let alpha_pipeline = create_particle_pipeline(
            device,
            &pipeline_layout,
            &shader,
            "ReRedemption particle alpha pipeline",
            surface_format,
            "fs_particle",
            Some(wgpu::BlendState::ALPHA_BLENDING),
            wgpu::CompareFunction::LessEqual,
        );
        let additive_pipeline = create_particle_pipeline(
            device,
            &pipeline_layout,
            &shader,
            "ReRedemption particle additive pipeline",
            surface_format,
            "fs_particle_additive_framebuffer",
            Some(particle_additive_blend_state()),
            wgpu::CompareFunction::LessEqual,
        );
        let subtractive_pipeline = create_particle_pipeline(
            device,
            &pipeline_layout,
            &shader,
            "ReRedemption particle subtractive pipeline",
            surface_format,
            "fs_particle",
            Some(crate::scene_pipeline::subtractive_blend_state()),
            wgpu::CompareFunction::LessEqual,
        );
        let glow_pipeline = create_particle_pipeline(
            device,
            &pipeline_layout,
            &shader,
            "ReRedemption particle glow pipeline",
            surface_format,
            "fs_particle_additive_framebuffer",
            Some(particle_additive_blend_state()),
            wgpu::CompareFunction::Always,
        );
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("ReRedemption particle sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..wgpu::SamplerDescriptor::default()
        });
        let (fallback_texture, fallback_view) = create_particle_fallback_texture(device, queue);
        let fallback_bind_group = create_particle_texture_bind_group(
            device,
            &texture_bind_group_layout,
            &fallback_view,
            &sampler,
            "ReRedemption particle fallback bind group",
        );
        let textures = texture_uploads
            .iter()
            .map(|upload| upload_particle_texture(device, queue, upload))
            .collect::<Result<Vec<_>, crate::GpuUploadError>>()?;
        let mut texture_bind_groups = BTreeMap::new();
        for texture in &textures {
            texture_bind_groups.insert(
                texture.texture_index,
                create_particle_texture_bind_group(
                    device,
                    &texture_bind_group_layout,
                    &texture.view,
                    &sampler,
                    &format!(
                        "ReRedemption particle texture bind {}",
                        texture.texture_index
                    ),
                ),
            );
        }

        Ok(Self {
            upload,
            draw_plan,
            vertex_buffer,
            index_buffer,
            globals_buffer,
            globals_bind_group,
            mirror_globals_buffer,
            mirror_globals_bind_group,
            mirror_scissor: None,
            _globals_bind_group_layout: globals_bind_group_layout,
            _texture_bind_group_layout: texture_bind_group_layout,
            alpha_pipeline,
            additive_pipeline,
            subtractive_pipeline,
            glow_pipeline,
            _fallback_texture: fallback_texture,
            _fallback_view: fallback_view,
            fallback_bind_group,
            _sampler: sampler,
            textures,
            texture_bind_groups,
        })
    }

    pub fn stats(&self) -> ParticleRenderPipelineStats {
        ParticleRenderPipelineStats {
            draw_items: self.draw_plan.items.len(),
            billboards: self.draw_plan.billboards,
            batches: self.draw_plan.batches,
            gpu_textures: self.textures.len(),
            fallback_texture_batches: self
                .draw_plan
                .items
                .iter()
                .filter(|item| {
                    item.texture_index
                        .is_none_or(|index| !self.texture_bind_groups.contains_key(&index))
                })
                .count(),
            vertex_bytes: self.upload.total_vertex_bytes,
            index_bytes: self.upload.total_index_bytes,
        }
    }

    pub fn replace_upload(
        &mut self,
        device: &wgpu::Device,
        queue: &crate::FrameQueue,
        upload: ParticleUploadPlan,
    ) {
        self.draw_plan = build_particle_draw_plan(&upload);
        replace_contents(
            device,
            queue,
            &mut self.vertex_buffer,
            "ReRedemption particle vertex buffer",
            bytemuck::cast_slice(&upload.vertices),
            wgpu::BufferUsages::VERTEX,
        );
        replace_contents(
            device,
            queue,
            &mut self.index_buffer,
            "ReRedemption particle index buffer",
            bytemuck::cast_slice(&upload.indices),
            wgpu::BufferUsages::INDEX,
        );
        self.upload = upload;
    }

    pub fn update_view_for_surface(&self, queue: &crate::FrameQueue, width: u32, height: u32) {
        let globals = particle_globals_for_upload(&self.upload, width, height);
        queue.write_buffer(&self.globals_buffer, 0, bytemuck::bytes_of(&globals));
    }

    pub fn update_view_matrix(
        &self,
        queue: &crate::FrameQueue,
        view_proj: [[f32; 4]; 4],
        camera_right: [f32; 3],
        camera_up: [f32; 3],
        camera_position: [f32; 3],
    ) {
        let globals = ParticleGlobalsUniform {
            view_proj,
            camera_right: [camera_right[0], camera_right[1], camera_right[2], 0.0],
            camera_up: [camera_up[0], camera_up[1], camera_up[2], 0.0],
            camera_position: [
                camera_position[0],
                camera_position[1],
                camera_position[2],
                1.0,
            ],
        };
        queue.write_buffer(&self.globals_buffer, 0, bytemuck::bytes_of(&globals));
    }

    pub fn encode_render_pass(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        depth: Option<&wgpu::TextureView>,
        clear_color: wgpu::Color,
    ) {
        self.encode_pass(
            encoder,
            target,
            depth,
            wgpu::LoadOp::Clear(clear_color),
            wgpu::LoadOp::Clear(1.0),
            None,
        );
    }

    pub fn encode_overlay_pass(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        depth: Option<&wgpu::TextureView>,
    ) {
        self.encode_pass(
            encoder,
            target,
            depth,
            wgpu::LoadOp::Load,
            wgpu::LoadOp::Load,
            None,
        );
    }

    /// Takes over what a mirror shows this frame, after the plain view was set.
    pub fn update_mirror_view(
        &mut self,
        queue: &crate::FrameQueue,
        mirror: Option<&crate::scene_pipeline::MirrorView>,
        camera_right: [f32; 3],
        camera_up: [f32; 3],
        camera_position: [f32; 3],
    ) {
        self.mirror_scissor = mirror.map(|mirror| mirror.scissor);
        let Some(mirror) = mirror else {
            return;
        };
        let turn = |axis: [f32; 3]| {
            let axis = mirror.reflection.transform_vector3(axis.into());
            axis.extend(0.0).to_array()
        };
        let position = mirror.reflection.transform_point3(camera_position.into());
        let globals = ParticleGlobalsUniform {
            view_proj: mirror.view_proj,
            camera_right: turn(camera_right),
            camera_up: turn(camera_up),
            camera_position: position.extend(1.0).to_array(),
        };
        queue.write_buffer(&self.mirror_globals_buffer, 0, bytemuck::bytes_of(&globals));
    }

    pub(crate) fn encode_mirror_pass(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        depth: Option<&wgpu::TextureView>,
    ) {
        if self.mirror_scissor.is_some() {
            self.encode_pass(
                encoder,
                target,
                depth,
                wgpu::LoadOp::Load,
                wgpu::LoadOp::Load,
                self.mirror_scissor,
            );
        }
    }

    fn encode_pass(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        depth: Option<&wgpu::TextureView>,
        color_load: wgpu::LoadOp<wgpu::Color>,
        depth_load: wgpu::LoadOp<f32>,
        mirror_scissor: Option<[u32; 4]>,
    ) {
        if self.upload.indices.is_empty() {
            return;
        }
        let Some(vertex_buffer) = &self.vertex_buffer else {
            return;
        };
        let Some(index_buffer) = &self.index_buffer else {
            return;
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("ReRedemption particle pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: color_load,
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: depth.map(|view| wgpu::RenderPassDepthStencilAttachment {
                view,
                depth_ops: Some(wgpu::Operations {
                    load: depth_load,
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        if let Some([x, y, columns, rows]) = mirror_scissor {
            pass.set_scissor_rect(x, y, columns, rows);
            pass.set_bind_group(0, &self.mirror_globals_bind_group, &[]);
        } else {
            pass.set_bind_group(0, &self.globals_bind_group, &[]);
        }
        pass.set_vertex_buffer(0, vertex_buffer.slice(..));
        pass.set_index_buffer(index_buffer.slice(..), wgpu::IndexFormat::Uint32);
        let mut current_pipeline = None;
        for item in &self.draw_plan.items {
            if current_pipeline != Some(item.pipeline) {
                pass.set_pipeline(self.pipeline_for_kind(item.pipeline));
                current_pipeline = Some(item.pipeline);
            }
            let bind_group = item
                .texture_index
                .and_then(|index| self.texture_bind_groups.get(&index))
                .unwrap_or(&self.fallback_bind_group);
            pass.set_bind_group(1, bind_group, &[]);
            pass.draw_indexed(
                item.first_index..item.first_index.saturating_add(item.index_count),
                item.base_vertex,
                0..1,
            );
        }
    }

    /// Whether the texture `index` of the particle plan was uploaded.
    pub fn has_texture(&self, index: usize) -> bool {
        u32::try_from(index).is_ok_and(|index| self.texture_bind_groups.contains_key(&index))
    }

    /// The particle plan textures this renderer has.
    pub fn texture_indices(&self) -> impl Iterator<Item = usize> + '_ {
        self.texture_bind_groups.keys().map(|&index| index as usize)
    }

    fn pipeline_for_kind(&self, kind: ParticlePipelineKind) -> &wgpu::RenderPipeline {
        match kind {
            ParticlePipelineKind::AlphaBlend => &self.alpha_pipeline,
            ParticlePipelineKind::Additive => &self.additive_pipeline,
            ParticlePipelineKind::Subtractive => &self.subtractive_pipeline,
            ParticlePipelineKind::Glow => &self.glow_pipeline,
        }
    }
}

pub fn build_particle_billboard_upload(
    billboards: &[re_scene::ParticleBillboard],
) -> ParticleUploadPlan {
    let mut sorted = billboards.iter().collect::<Vec<_>>();
    sorted.sort_by(|left, right| {
        particle_sort_key(left)
            .cmp(&particle_sort_key(right))
            .then(left.emitter_name.cmp(&right.emitter_name))
            .then(left.particle_id.cmp(&right.particle_id))
    });

    let mut upload = ParticleUploadPlan {
        billboard_count: sorted.len(),
        missing_texture_billboards: sorted
            .iter()
            .filter(|billboard| selected_texture_index(billboard).is_none())
            .count(),
        ..ParticleUploadPlan::default()
    };
    let mut current_key = None::<(ParticlePipelineKind, Option<u32>, Option<u32>)>;

    for billboard in sorted {
        let key = particle_sort_key(billboard);
        if current_key != Some(key) {
            current_key = Some(key);
            upload.batches.push(ParticleUploadBatch {
                pipeline: key.0,
                batch_index: upload.batches.len() as u32,
                first_index: upload.indices.len() as u32,
                first_vertex: upload.vertices.len() as u32,
                material_index: key.1,
                texture_index: key.2,
                ..ParticleUploadBatch::default()
            });
        }
        append_billboard_quad(&mut upload, billboard);
        if let Some(batch) = upload.batches.last_mut() {
            batch.index_count += 6;
            batch.vertex_count += 4;
            batch.billboard_count += 1;
        }
    }

    upload.total_vertex_bytes = upload.vertices.len() * std::mem::size_of::<ParticleUploadVertex>();
    upload.total_index_bytes = upload.indices.len() * std::mem::size_of::<u32>();
    upload
}

pub fn build_particle_world_quad_upload(quads: &[ParticleWorldQuad]) -> ParticleUploadPlan {
    let mut upload = ParticleUploadPlan::default();
    let mut sorted = quads.iter().collect::<Vec<_>>();
    sorted.sort_by_key(|quad| {
        (
            quad.pipeline,
            quad.material_index,
            quad.texture_index,
            quad.particle_id,
        )
    });
    let mut current_key = None::<(ParticlePipelineKind, Option<u32>, Option<u32>)>;

    for quad in sorted {
        let key = (quad.pipeline, quad.material_index, quad.texture_index);
        if current_key != Some(key) {
            current_key = Some(key);
            upload.batches.push(ParticleUploadBatch {
                pipeline: key.0,
                batch_index: upload.batches.len() as u32,
                first_index: upload.indices.len() as u32,
                first_vertex: upload.vertices.len() as u32,
                material_index: key.1,
                texture_index: key.2,
                ..ParticleUploadBatch::default()
            });
        }
        append_world_quad(&mut upload, quad);
        if let Some(batch) = upload.batches.last_mut() {
            batch.index_count += 6;
            batch.vertex_count += 4;
            batch.billboard_count += 1;
        }
    }

    upload.billboard_count = quads.len();
    upload.missing_texture_billboards = quads
        .iter()
        .filter(|quad| quad.texture_index.is_none())
        .count();
    upload.total_vertex_bytes = upload.vertices.len() * std::mem::size_of::<ParticleUploadVertex>();
    upload.total_index_bytes = upload.indices.len() * std::mem::size_of::<u32>();
    upload
}

pub fn build_particle_draw_plan(upload: &ParticleUploadPlan) -> ParticleDrawPlan {
    ParticleDrawPlan {
        items: upload
            .batches
            .iter()
            .map(|batch| ParticleDrawItem {
                pipeline: batch.pipeline,
                batch_index: batch.batch_index,
                first_index: batch.first_index,
                index_count: batch.index_count,
                base_vertex: 0,
                material_index: batch.material_index,
                texture_index: batch.texture_index,
                billboard_count: batch.billboard_count,
            })
            .collect(),
        billboards: upload.billboard_count,
        batches: upload.batches.len(),
        missing_texture_billboards: upload.missing_texture_billboards,
    }
}

pub fn particle_vertex_layout_desc() -> crate::VertexLayoutDesc {
    crate::VertexLayoutDesc {
        label: "particle_vertex",
        array_stride: std::mem::size_of::<ParticleUploadVertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: vec![
            crate::VertexAttributeDesc {
                shader_location: 0,
                offset: std::mem::offset_of!(ParticleUploadVertex, center) as u64,
                format: wgpu::VertexFormat::Float32x3,
            },
            crate::VertexAttributeDesc {
                shader_location: 1,
                offset: std::mem::offset_of!(ParticleUploadVertex, size) as u64,
                format: wgpu::VertexFormat::Float32,
            },
            crate::VertexAttributeDesc {
                shader_location: 2,
                offset: std::mem::offset_of!(ParticleUploadVertex, corner) as u64,
                format: wgpu::VertexFormat::Float32x2,
            },
            crate::VertexAttributeDesc {
                shader_location: 3,
                offset: std::mem::offset_of!(ParticleUploadVertex, uv) as u64,
                format: wgpu::VertexFormat::Float32x2,
            },
            crate::VertexAttributeDesc {
                shader_location: 4,
                offset: std::mem::offset_of!(ParticleUploadVertex, color_rgba) as u64,
                format: wgpu::VertexFormat::Float32x4,
            },
            crate::VertexAttributeDesc {
                shader_location: 5,
                offset: std::mem::offset_of!(ParticleUploadVertex, particle_id) as u64,
                format: wgpu::VertexFormat::Uint32x4,
            },
            crate::VertexAttributeDesc {
                shader_location: 6,
                offset: std::mem::offset_of!(ParticleUploadVertex, beam_direction) as u64,
                format: wgpu::VertexFormat::Float32x4,
            },
            crate::VertexAttributeDesc {
                shader_location: 7,
                offset: std::mem::offset_of!(ParticleUploadVertex, beam_origin) as u64,
                format: wgpu::VertexFormat::Float32x4,
            },
        ],
    }
}

fn append_billboard_quad(upload: &mut ParticleUploadPlan, billboard: &re_scene::ParticleBillboard) {
    let first_vertex = upload.vertices.len() as u32;
    let material_index = billboard
        .material_index
        .map(|index| index as u32)
        .unwrap_or(MISSING_INDEX);
    let texture_index = selected_texture_index(billboard)
        .map(|index| index as u32)
        .unwrap_or(MISSING_INDEX);
    let uv_rect = billboard_uv_rect(billboard);
    if let Some(streak_end) = billboard.streak_end {
        let beam_data = billboard.streak_offsets.zip(billboard.streak_basis_origin);
        let geometry_mode = if beam_data.is_some() { 3 } else { 2 };
        let (streak_offsets, beam_origin) = beam_data.unwrap_or(([0.0; 2], [0.0; 3]));
        let beam_twist_radians = billboard.streak_twist_degrees.unwrap_or(0.0).to_radians();
        let beam_direction = if geometry_mode == 3 {
            (glam::Vec3::from_array(streak_end) - glam::Vec3::from_array(billboard.center))
                .try_normalize()
                .unwrap_or(glam::Vec3::X)
                .to_array()
        } else {
            [0.0; 3]
        };
        let default_uvs = [
            [uv_rect[0], uv_rect[3]],
            [uv_rect[2], uv_rect[3]],
            [uv_rect[2], uv_rect[1]],
            [uv_rect[0], uv_rect[1]],
        ];
        let uvs = billboard.world_corner_uvs.unwrap_or(default_uvs);
        let colors = billboard
            .world_corner_colors
            .unwrap_or([billboard.color_rgba; 4]);
        for (index, (center, corner)) in [
            (billboard.center, [-1.0, streak_offsets[0]]),
            (billboard.center, [1.0, streak_offsets[0]]),
            (streak_end, [1.0, streak_offsets[1]]),
            (streak_end, [-1.0, streak_offsets[1]]),
        ]
        .into_iter()
        .enumerate()
        {
            upload.vertices.push(ParticleUploadVertex {
                center,
                size: billboard.size,
                corner,
                uv: uvs[index],
                color_rgba: colors[index],
                particle_id: billboard.particle_id,
                material_index,
                texture_index,
                _pad0: geometry_mode,
                beam_direction: [beam_direction[0], beam_direction[1], beam_direction[2], 0.0],
                beam_origin: [
                    beam_origin[0],
                    beam_origin[1],
                    beam_origin[2],
                    beam_twist_radians,
                ],
            });
        }
        upload.indices.extend_from_slice(&[
            first_vertex,
            first_vertex + 1,
            first_vertex + 2,
            first_vertex,
            first_vertex + 2,
            first_vertex + 3,
        ]);
        return;
    }
    if let Some(positions) = billboard.world_corners {
        let default_uvs = [
            [uv_rect[0], uv_rect[3]],
            [uv_rect[2], uv_rect[3]],
            [uv_rect[2], uv_rect[1]],
            [uv_rect[0], uv_rect[1]],
        ];
        let uvs = billboard.world_corner_uvs.unwrap_or(default_uvs);
        let colors = billboard
            .world_corner_colors
            .unwrap_or([billboard.color_rgba; 4]);
        for index in 0..4 {
            upload.vertices.push(ParticleUploadVertex {
                center: positions[index],
                size: 0.0,
                corner: [0.0; 2],
                uv: uvs[index],
                color_rgba: colors[index],
                particle_id: billboard.particle_id,
                material_index,
                texture_index,
                _pad0: 1,
                beam_direction: [0.0; 4],
                beam_origin: [0.0; 4],
            });
        }
        upload.indices.extend_from_slice(&[
            first_vertex,
            first_vertex + 1,
            first_vertex + 2,
            first_vertex,
            first_vertex + 2,
            first_vertex + 3,
        ]);
        return;
    }
    for (corner, uv) in [
        ([-1.0, -1.0], [uv_rect[0], uv_rect[3]]),
        ([1.0, -1.0], [uv_rect[2], uv_rect[3]]),
        ([1.0, 1.0], [uv_rect[2], uv_rect[1]]),
        ([-1.0, 1.0], [uv_rect[0], uv_rect[1]]),
    ] {
        upload.vertices.push(ParticleUploadVertex {
            center: billboard.center,
            size: billboard.size,
            corner,
            uv,
            color_rgba: billboard.color_rgba,
            particle_id: billboard.particle_id,
            material_index,
            texture_index,
            _pad0: 0,
            beam_direction: [0.0; 4],
            beam_origin: [0.0; 4],
        });
    }
    upload.indices.extend_from_slice(&[
        first_vertex,
        first_vertex + 1,
        first_vertex + 2,
        first_vertex,
        first_vertex + 2,
        first_vertex + 3,
    ]);
}

fn append_world_quad(upload: &mut ParticleUploadPlan, quad: &ParticleWorldQuad) {
    let first_vertex = upload.vertices.len() as u32;
    let material_index = quad.material_index.unwrap_or(MISSING_INDEX);
    let texture_index = quad.texture_index.unwrap_or(MISSING_INDEX);
    for index in 0..4 {
        upload.vertices.push(ParticleUploadVertex {
            center: quad.positions[index],
            size: 0.0,
            corner: [0.0; 2],
            uv: quad.uvs[index],
            color_rgba: quad.color_rgba,
            particle_id: quad.particle_id,
            material_index,
            texture_index,
            _pad0: 1,
            beam_direction: [0.0; 4],
            beam_origin: [0.0; 4],
        });
    }
    upload.indices.extend_from_slice(&[
        first_vertex,
        first_vertex + 1,
        first_vertex + 2,
        first_vertex,
        first_vertex + 2,
        first_vertex + 3,
    ]);
}

fn particle_sort_key(
    billboard: &re_scene::ParticleBillboard,
) -> (ParticlePipelineKind, Option<u32>, Option<u32>) {
    (
        particle_pipeline_for_material_blend(billboard.material_blend),
        billboard.material_index.map(|index| index as u32),
        selected_texture_index(billboard).map(|index| index as u32),
    )
}

fn selected_texture_index(billboard: &re_scene::ParticleBillboard) -> Option<usize> {
    if billboard.texture_indices.len() > 1 {
        let frame = usize::from(billboard.texture_frame);
        billboard
            .texture_indices
            .get(frame % billboard.texture_indices.len())
            .copied()
    } else {
        billboard.texture_indices.first().copied()
    }
}

fn billboard_uv_rect(_billboard: &re_scene::ParticleBillboard) -> [f32; 4] {
    [0.0, 0.0, 1.0, 1.0]
}

fn particle_pipeline_for_material_blend(
    blend: re_scene::ParticleMaterialBlend,
) -> ParticlePipelineKind {
    match blend {
        re_scene::ParticleMaterialBlend::Alpha => ParticlePipelineKind::AlphaBlend,
        re_scene::ParticleMaterialBlend::Additive => ParticlePipelineKind::Additive,
        re_scene::ParticleMaterialBlend::Subtractive => ParticlePipelineKind::Subtractive,
        re_scene::ParticleMaterialBlend::Glow => ParticlePipelineKind::Glow,
    }
}

fn validate_particle_texture_uploads(
    texture_uploads: &[ParticleTextureUpload],
) -> Result<(), crate::GpuUploadError> {
    for upload in texture_uploads {
        let texture = &upload.texture;
        let expected_bytes = usize::from(texture.width) * usize::from(texture.height) * 4;
        if texture.rgba_pixels.len() != expected_bytes {
            return Err(crate::GpuUploadError::BitmapPayloadSizeMismatch {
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
                return Err(crate::GpuUploadError::BitmapMipPayloadSizeMismatch {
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

fn upload_particle_texture(
    device: &wgpu::Device,
    queue: &crate::FrameQueue,
    upload: &ParticleTextureUpload,
) -> Result<GpuParticleTexture, crate::GpuUploadError> {
    let bitmap = &upload.texture;
    let expected_bytes = usize::from(bitmap.width) * usize::from(bitmap.height) * 4;
    if bitmap.rgba_pixels.len() != expected_bytes {
        return Err(crate::GpuUploadError::BitmapPayloadSizeMismatch {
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
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(&format!("ReRedemption particle texture {}", bitmap.name)),
        size,
        mip_level_count: bitmap.mip_level_count(),
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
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
    Ok(GpuParticleTexture {
        texture_index: upload.texture_index,
        name: bitmap.name.clone(),
        width,
        height,
        rgba_byte_len: bitmap.rgba_byte_len(),
        texture,
        view,
    })
}

fn create_particle_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    label: &str,
    surface_format: wgpu::TextureFormat,
    fragment_entry_point: &str,
    blend: Option<wgpu::BlendState>,
    depth_compare: wgpu::CompareFunction,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_particle"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[Some(particle_vertex_buffer_layout())],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..wgpu::PrimitiveState::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: crate::SCENE_DEPTH_FORMAT,
            depth_write_enabled: Some(false),
            depth_compare: Some(depth_compare),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: crate::SCENE_SAMPLE_COUNT,
            ..wgpu::MultisampleState::default()
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(fragment_entry_point),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: surface_format,
                blend,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

fn particle_additive_blend_state() -> wgpu::BlendState {
    wgpu::BlendState {
        color: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        },
        alpha: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Zero,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        },
    }
}

fn particle_vertex_buffer_layout() -> wgpu::VertexBufferLayout<'static> {
    const ATTRIBUTES: [wgpu::VertexAttribute; 8] = [
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x3,
            offset: std::mem::offset_of!(ParticleUploadVertex, center) as u64,
            shader_location: 0,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32,
            offset: std::mem::offset_of!(ParticleUploadVertex, size) as u64,
            shader_location: 1,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x2,
            offset: std::mem::offset_of!(ParticleUploadVertex, corner) as u64,
            shader_location: 2,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x2,
            offset: std::mem::offset_of!(ParticleUploadVertex, uv) as u64,
            shader_location: 3,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x4,
            offset: std::mem::offset_of!(ParticleUploadVertex, color_rgba) as u64,
            shader_location: 4,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Uint32x4,
            offset: std::mem::offset_of!(ParticleUploadVertex, particle_id) as u64,
            shader_location: 5,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x4,
            offset: std::mem::offset_of!(ParticleUploadVertex, beam_direction) as u64,
            shader_location: 6,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x4,
            offset: std::mem::offset_of!(ParticleUploadVertex, beam_origin) as u64,
            shader_location: 7,
        },
    ];
    wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<ParticleUploadVertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &ATTRIBUTES,
    }
}

fn create_particle_texture_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    view: &wgpu::TextureView,
    sampler: &wgpu::Sampler,
    label: &str,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    })
}

fn create_particle_fallback_texture(
    device: &wgpu::Device,
    queue: &crate::FrameQueue,
) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("ReRedemption particle fallback texture"),
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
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
        &[0xff, 0x00, 0xff, 0xff],
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4),
            rows_per_image: Some(1),
        },
        wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
    );
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, view)
}

fn create_buffer_init_if_not_empty(
    device: &wgpu::Device,
    label: &str,
    contents: &[u8],
    usage: wgpu::BufferUsages,
) -> Option<wgpu::Buffer> {
    if contents.is_empty() {
        return None;
    }
    Some(
        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(label),
            contents,
            usage,
        }),
    )
}

/// Puts `contents` at the start of `buffer`, and makes a larger one if they do not fit.
fn replace_contents(
    device: &wgpu::Device,
    queue: &crate::FrameQueue,
    buffer: &mut Option<wgpu::Buffer>,
    label: &str,
    contents: &[u8],
    usage: wgpu::BufferUsages,
) {
    let needed = contents.len() as u64;
    if needed == 0 {
        return;
    }
    if buffer.as_ref().is_none_or(|buffer| buffer.size() < needed) {
        *buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            // Room for more, as the number of particles changes all the time.
            size: needed.next_power_of_two(),
            usage: usage | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        }));
    }
    if let Some(buffer) = buffer {
        queue.write_buffer(buffer, 0, contents);
    }
}

fn particle_globals_for_upload(
    upload: &ParticleUploadPlan,
    width: u32,
    height: u32,
) -> ParticleGlobalsUniform {
    let bounds = ParticleBounds::from_upload(upload);
    let aspect = width.max(1) as f32 / height.max(1) as f32;
    let (center, extent) = bounds
        .map(|bounds| {
            let min = glam::Vec3::from_array(bounds.min);
            let max = glam::Vec3::from_array(bounds.max);
            (
                (min + max) * 0.5,
                (max - min).abs().max(glam::Vec3::splat(1.0)),
            )
        })
        .unwrap_or((glam::Vec3::ZERO, glam::Vec3::splat(10.0)));
    let half_height = (extent.y * 0.6).max(1.0);
    let half_width = (half_height * aspect).max(extent.x * 0.6).max(1.0);
    let depth = extent.z.max(1.0);
    let eye = center + glam::Vec3::Z * (depth * 2.0 + 10.0);
    let view = glam::camera::rh::view::look_at_mat4(eye, center, glam::Vec3::Y);
    let projection = orthographic_rh_zero_to_one(
        -half_width,
        half_width,
        -half_height,
        half_height,
        0.1,
        depth * 4.0 + 100.0,
    );
    ParticleGlobalsUniform {
        view_proj: (projection * view).to_cols_array_2d(),
        camera_right: [1.0, 0.0, 0.0, 0.0],
        camera_up: [0.0, 1.0, 0.0, 0.0],
        camera_position: [eye.x, eye.y, eye.z, 1.0],
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct ParticleBounds {
    min: [f32; 3],
    max: [f32; 3],
}

impl ParticleBounds {
    fn from_upload(upload: &ParticleUploadPlan) -> Option<Self> {
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        let mut any = false;
        for vertex in &upload.vertices {
            let radius = vertex.size.max(0.0);
            for axis in 0..3 {
                min[axis] = min[axis].min(vertex.center[axis] - radius);
                max[axis] = max[axis].max(vertex.center[axis] + radius);
            }
            any = true;
        }
        any.then_some(Self { min, max })
    }
}

fn identity_matrix() -> [[f32; 4]; 4] {
    glam::Mat4::IDENTITY.to_cols_array_2d()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn billboard(
        id: u32,
        material: Option<usize>,
        texture: Option<usize>,
        blend: re_scene::ParticleMaterialBlend,
    ) -> re_scene::ParticleBillboard {
        re_scene::ParticleBillboard {
            emitter_name: format!("emitter{id}"),
            particle_id: id,
            material_index: material,
            material_blend: blend,
            texture_indices: texture.into_iter().collect(),
            center: [id as f32, 2.0, 3.0],
            size: 4.0,
            color_rgba: [1.0, 0.5, 0.25, 0.75],
            age_fraction: 0.5,
            texture_frame: 0,
            atlas_frame_count: 1,
            world_corners: None,
            world_corner_colors: None,
            world_corner_uvs: None,
            streak_end: None,
            streak_offsets: None,
            streak_basis_origin: None,
            streak_twist_degrees: None,
        }
    }

    #[test]
    fn upload_expands_billboards_to_indexed_quads_grouped_by_texture() {
        let upload = build_particle_billboard_upload(&[
            billboard(1, Some(1), Some(4), re_scene::ParticleMaterialBlend::Alpha),
            billboard(2, Some(1), Some(4), re_scene::ParticleMaterialBlend::Alpha),
            billboard(3, Some(2), Some(8), re_scene::ParticleMaterialBlend::Alpha),
        ]);

        assert_eq!(upload.billboard_count, 3);
        assert_eq!(upload.vertices.len(), 12);
        assert_eq!(upload.indices.len(), 18);
        assert_eq!(upload.batches.len(), 2);
        assert_eq!(upload.batches[0].billboard_count, 2);
        assert_eq!(upload.batches[0].index_count, 12);
        assert_eq!(upload.batches[0].material_index, Some(1));
        assert_eq!(upload.batches[0].texture_index, Some(4));
        assert_eq!(upload.vertices[0].corner, [-1.0, -1.0]);
        assert_eq!(upload.vertices[0].uv, [0.0, 1.0]);
        assert_eq!(upload.vertices[0].color_rgba, [1.0, 0.5, 0.25, 0.75]);
        assert_eq!(upload.indices[0..6], [0, 1, 2, 0, 2, 3]);
    }

    #[test]
    fn world_quad_upload_preserves_world_vertices_and_sets_geometry_mode() {
        let quad = ParticleWorldQuad {
            positions: [
                [1.0, 2.0, 3.0],
                [5.0, 2.0, 3.0],
                [5.0, 6.0, 7.0],
                [1.0, 6.0, 7.0],
            ],
            uvs: [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
            color_rgba: [0.5, 0.6, 0.7, 0.8],
            particle_id: 42,
            material_index: Some(3),
            texture_index: Some(9),
            pipeline: ParticlePipelineKind::Additive,
        };

        let upload = build_particle_world_quad_upload(&[quad.clone()]);

        assert_eq!(upload.vertices.len(), 4);
        assert_eq!(upload.indices, [0, 1, 2, 0, 2, 3]);
        assert_eq!(upload.batches.len(), 1);
        assert_eq!(upload.batches[0].pipeline, ParticlePipelineKind::Additive);
        for (index, vertex) in upload.vertices.iter().enumerate() {
            assert_eq!(vertex.center, quad.positions[index]);
            assert_eq!(vertex.size, 0.0);
            assert_eq!(vertex.corner, [0.0; 2]);
            assert_eq!(vertex._pad0, 1);
        }
    }

    #[test]
    fn upload_keeps_full_uvs_for_single_texture_particles() {
        let mut billboard = billboard(1, Some(1), Some(4), re_scene::ParticleMaterialBlend::Alpha);
        billboard.texture_frame = 2;
        billboard.atlas_frame_count = 4;

        let upload = build_particle_billboard_upload(&[billboard]);

        assert_eq!(upload.vertices[0].uv, [0.0, 1.0]);
        assert_eq!(upload.vertices[1].uv, [1.0, 1.0]);
        assert_eq!(upload.vertices[2].uv, [1.0, 0.0]);
        assert_eq!(upload.vertices[3].uv, [0.0, 0.0]);
    }

    #[test]
    fn upload_uses_world_corners_without_camera_facing_expansion() {
        let mut billboard = billboard(1, Some(1), Some(4), re_scene::ParticleMaterialBlend::Alpha);
        billboard.world_corners = Some([
            [1.0, 2.0, 3.0],
            [4.0, 5.0, 6.0],
            [7.0, 8.0, 9.0],
            [10.0, 11.0, 12.0],
        ]);

        let upload = build_particle_billboard_upload(&[billboard]);

        assert_eq!(upload.vertices[0].center, [1.0, 2.0, 3.0]);
        assert_eq!(upload.vertices[3].center, [10.0, 11.0, 12.0]);
        assert_eq!(upload.vertices[0].size, 0.0);
        assert_eq!(upload.vertices[0].corner, [0.0; 2]);
        assert_eq!(upload.vertices[0]._pad0, 1);
    }

    #[test]
    fn upload_preserves_world_corner_colors_and_uvs_for_trails() {
        let mut billboard = billboard(1, Some(1), Some(4), re_scene::ParticleMaterialBlend::Alpha);
        billboard.world_corners = Some([
            [1.0, 2.0, 3.0],
            [4.0, 5.0, 6.0],
            [7.0, 8.0, 9.0],
            [10.0, 11.0, 12.0],
        ]);
        billboard.world_corner_colors = Some([
            [0.1, 0.2, 0.3, 0.4],
            [0.1, 0.2, 0.3, 0.4],
            [0.5, 0.6, 0.7, 0.8],
            [0.5, 0.6, 0.7, 0.8],
        ]);
        billboard.world_corner_uvs = Some([[0.0, 0.25], [1.0, 0.25], [1.0, 0.75], [0.0, 0.75]]);

        let upload = build_particle_billboard_upload(&[billboard]);

        assert_eq!(upload.vertices[0].uv, [0.0, 0.25]);
        assert_eq!(upload.vertices[2].uv, [1.0, 0.75]);
        assert_eq!(upload.vertices[0].color_rgba, [0.1, 0.2, 0.3, 0.4]);
        assert_eq!(upload.vertices[3].color_rgba, [0.5, 0.6, 0.7, 0.8]);
        assert_eq!(upload.vertices[0]._pad0, 1);
    }

    #[test]
    fn streak_upload_preserves_custom_beam_uvs() {
        let mut billboard = billboard(1, Some(1), Some(4), re_scene::ParticleMaterialBlend::Alpha);
        billboard.center = [0.0, 0.0, 0.0];
        billboard.streak_end = Some([10.0, 0.0, 0.0]);
        billboard.streak_offsets = Some([2.5, -1.5]);
        billboard.streak_basis_origin = Some([0.0, 0.0, 0.0]);
        billboard.streak_twist_degrees = Some(90.0);
        billboard.world_corner_uvs = Some([[2.0, 0.0], [2.0, 1.0], [3.0, 1.0], [3.0, 0.0]]);
        billboard.world_corner_colors = Some([[0.25, 0.5, 0.75, 1.0]; 4]);

        let upload = build_particle_billboard_upload(&[billboard]);

        assert_eq!(upload.vertices[0].uv, [2.0, 0.0]);
        assert_eq!(upload.vertices[2].uv, [3.0, 1.0]);
        assert_eq!(upload.vertices[1].color_rgba, [0.25, 0.5, 0.75, 1.0]);
        assert_eq!(upload.vertices[0]._pad0, 3);
        assert_eq!(upload.vertices[0].corner, [-1.0, 2.5]);
        assert_eq!(upload.vertices[2].corner, [1.0, -1.5]);
        assert_eq!(upload.vertices[0].beam_direction, [1.0, 0.0, 0.0, 0.0]);
        assert_eq!(
            upload.vertices[0].beam_origin,
            [0.0, 0.0, 0.0, std::f32::consts::FRAC_PI_2]
        );
    }

    #[test]
    fn upload_uses_camera_facing_streak_mode_for_rain_ribbons() {
        let mut billboard = billboard(1, Some(1), Some(4), re_scene::ParticleMaterialBlend::Alpha);
        billboard.center = [1.0, 2.0, 3.0];
        billboard.size = 5.0;
        billboard.streak_end = Some([4.0, 5.0, 6.0]);

        let upload = build_particle_billboard_upload(&[billboard]);

        assert_eq!(upload.vertices[0].center, [1.0, 2.0, 3.0]);
        assert_eq!(upload.vertices[1].center, [1.0, 2.0, 3.0]);
        assert_eq!(upload.vertices[2].center, [4.0, 5.0, 6.0]);
        assert_eq!(upload.vertices[3].center, [4.0, 5.0, 6.0]);
        assert_eq!(upload.vertices[0].corner, [-1.0, 0.0]);
        assert_eq!(upload.vertices[1].corner, [1.0, 0.0]);
        assert_eq!(upload.vertices[0]._pad0, 2);
    }

    #[test]
    fn upload_selects_texture_frame_for_multi_texture_particles() {
        let mut billboard = billboard(1, Some(1), Some(4), re_scene::ParticleMaterialBlend::Alpha);
        billboard.texture_indices = vec![4, 5, 6];
        billboard.texture_frame = 4;
        billboard.atlas_frame_count = 4;

        let upload = build_particle_billboard_upload(&[billboard]);

        assert_eq!(upload.batches[0].texture_index, Some(5));
        assert_eq!(upload.vertices[0].uv, [0.0, 1.0]);
        assert_eq!(upload.vertices[2].uv, [1.0, 0.0]);
    }

    #[test]
    fn draw_plan_maps_batches_to_alpha_blend_items() {
        let upload = build_particle_billboard_upload(&[
            billboard(
                1,
                Some(1),
                Some(4),
                re_scene::ParticleMaterialBlend::Additive,
            ),
            billboard(2, None, None, re_scene::ParticleMaterialBlend::Alpha),
        ]);

        let plan = build_particle_draw_plan(&upload);

        assert_eq!(plan.billboards, 2);
        assert_eq!(plan.batches, 2);
        assert_eq!(plan.missing_texture_billboards, 1);
        assert_eq!(plan.items[0].pipeline, ParticlePipelineKind::AlphaBlend);
        assert_eq!(plan.items[1].pipeline, ParticlePipelineKind::Additive);
        assert_eq!(plan.items[0].index_count, 6);
    }

    #[test]
    fn vertex_layout_matches_particle_vertex_shape() {
        let layout = particle_vertex_layout_desc();

        assert_eq!(
            layout.array_stride,
            std::mem::size_of::<ParticleUploadVertex>() as u64
        );
        assert_eq!(layout.attributes.len(), 8);
        assert_eq!(layout.attributes[0].format, wgpu::VertexFormat::Float32x3);
        assert_eq!(layout.attributes[5].format, wgpu::VertexFormat::Uint32x4);
        assert_eq!(layout.attributes[6].format, wgpu::VertexFormat::Float32x4);
        assert_eq!(layout.attributes[7].format, wgpu::VertexFormat::Float32x4);
    }
}

/// Right-handed orthographic projection with a `[0, 1]` depth range, matching
/// wgpu's clip space.
fn orthographic_rh_zero_to_one(
    left: f32,
    right: f32,
    bottom: f32,
    top: f32,
    near: f32,
    far: f32,
) -> glam::Mat4 {
    let rcp_width = 1.0 / (right - left);
    let rcp_height = 1.0 / (top - bottom);
    let r = 1.0 / (near - far);
    glam::Mat4::from_cols(
        glam::Vec4::new(rcp_width + rcp_width, 0.0, 0.0, 0.0),
        glam::Vec4::new(0.0, rcp_height + rcp_height, 0.0, 0.0),
        glam::Vec4::new(0.0, 0.0, r, 0.0),
        glam::Vec4::new(
            -(left + right) * rcp_width,
            -(top + bottom) * rcp_height,
            r * near,
            1.0,
        ),
    )
}
