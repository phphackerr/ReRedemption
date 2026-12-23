//! UI overlay pipeline: resources and per-frame submission.

use super::*;

#[derive(Debug)]
pub struct UiOverlayPipeline {
    pub(crate) pipeline: wgpu::RenderPipeline,
    pub(crate) rollover_texture_pipeline: wgpu::RenderPipeline,
    pub(crate) rollover_texture_bind_group_layout: wgpu::BindGroupLayout,
    pub(crate) rollover_sampler: wgpu::Sampler,
    pub(crate) rollover_backgrounds: Option<[RolloverGpuTexture; 2]>,
    pub(crate) rollover_large_backgrounds: Option<[RolloverGpuTexture; 2]>,
    pub(crate) advancement_skin: Option<AdvancementGpuSkin>,
    pub(crate) advancement_skin_vertex_buffer: Option<wgpu::Buffer>,
    pub(crate) advancement_skin_vertex_capacity: usize,
    pub(crate) advancement_skin_vertex_count: u32,
    pub(crate) advancement_control_textures: Vec<AdvancementControlTexture>,
    pub(crate) advancement_character_only: bool,
    pub(crate) advancement_discipline_only: bool,
    pub(crate) advancement_side_panes_both: bool,
    pub(crate) frontend_menu_skin: Option<FrontendMenuGpuSkin>,
    pub(crate) escape_menu_skin: Option<EscapeMenuGpuSkin>,
    pub(crate) escape_menu_vertex_buffer: Option<wgpu::Buffer>,
    pub(crate) escape_menu_vertex_capacity: usize,
    pub(crate) escape_menu_vertex_count: u32,
    pub(crate) escape_menu_highlighted: Vec<(usize, usize)>,
    pub(crate) frontend_menu_vertex_buffer: Option<wgpu::Buffer>,
    pub(crate) frontend_menu_vertex_capacity: usize,
    pub(crate) frontend_menu_vertex_count: u32,
    pub(crate) frontend_menu_bindings: Vec<wgpu::BindGroup>,
    pub(crate) quest_skin: Option<QuestGpuSkin>,
    pub(crate) conversation_skin: Option<ConversationGpuSkin>,
    pub(crate) conversation_vertex_buffer: Option<wgpu::Buffer>,
    pub(crate) conversation_vertex_capacity: usize,
    pub(crate) conversation_vertex_count: u32,
    pub(crate) buy_sell: BuySellPass,
    pub(crate) read_text: ReadTextPass,
    pub(crate) panels: PanelsPass,
    pub(crate) quest_skin_vertex_buffer: Option<wgpu::Buffer>,
    pub(crate) quest_skin_vertex_capacity: usize,
    pub(crate) quest_skin_vertex_count: u32,
    pub(crate) quest_icon_texture_names: Vec<String>,
    pub(crate) inventory_skin: Option<InventoryGpuSkin>,
    pub(crate) inventory_skin_vertex_buffer: Option<wgpu::Buffer>,
    pub(crate) inventory_skin_vertex_capacity: usize,
    pub(crate) inventory_skin_vertex_count: u32,
    pub(crate) inventory_icon_texture_names: Vec<String>,
    /// The icon of the item the player holds: the last quad of the inventory vertices, drawn
    /// after everything else since it is the pointer.
    pub(crate) inventory_held_icon: Option<String>,
    pub(crate) inventory_pane_visible: bool,
    /// The vault pane is drawn in the inventory pass, its OK button held down or not.
    pub(crate) inventory_vault_visible: bool,
    pub(crate) inventory_vault_ok_pressed: bool,
    pub(crate) status_bar_skin: Option<StatusBarGpuSkin>,
    pub(crate) status_bar_vertex_buffer: Option<wgpu::Buffer>,
    pub(crate) status_bar_vertex_capacity: usize,
    pub(crate) status_bar_vertex_count: u32,
    pub(crate) status_bar_quest_flash_visible: bool,
    pub(crate) status_bar_quest_overlay_visible: bool,
    pub(crate) status_bar_inventory_checked: bool,
    pub(crate) status_bar_character_checked: bool,
    pub(crate) status_bar_discipline_checked: bool,
    pub(crate) status_bar_map_pressed: bool,
    pub(crate) status_bar_party_mode: Option<i32>,
    pub(crate) status_bar_regroup_pressed: bool,
    pub(crate) status_bar_party_texture_names: Vec<String>,
    pub(crate) status_bar_discipline_texture_names: Vec<String>,
    pub(crate) status_bar_icon_texture_names: Vec<String>,
    pub(crate) status_bar_heads: Option<StatusBarHeads>,
    /// The bar's vertices hold a quad for the heads strip after its art.
    pub(crate) status_bar_heads_quad: bool,
    pub(crate) touch: TouchPass,
    pub(crate) map_skin: Option<MapGpuSkin>,
    pub(crate) map_vertex_buffer: Option<wgpu::Buffer>,
    pub(crate) map_vertex_capacity: usize,
    pub(crate) map_vertex_count: u32,
    pub(crate) map_texture_names: Vec<String>,
    pub(crate) rollover_background_vertex_buffer: Option<wgpu::Buffer>,
    pub(crate) rollover_background_vertex_capacity: usize,
    pub(crate) rollover_background_vertex_count: u32,
    /// The rollover background vertices start with the large description's art.
    pub(crate) rollover_large_background_shown: bool,
    pub(crate) vertex_buffer: Option<wgpu::Buffer>,
    pub(crate) vertex_capacity: usize,
    pub(crate) vertex_count: u32,
    pub(crate) rollover_font: Option<UiFont>,
    pub(crate) rollover_large_font: Option<UiFont>,
    pub(crate) scene_title_font: Option<UiFont>,
    pub(crate) game_over_font: Option<UiFont>,
    /// The status bar message box's font.
    pub(crate) status_bar_font: Option<UiFont>,
    /// The system's font, for how the game runs.
    pub(crate) performance_font: Option<UiFont>,
    /// The system's font for the console of the fingers.
    pub(crate) console_letters: Option<UiFont>,
    /// The glyph atlas the plain overlay reads text from.
    pub(crate) glyph_atlas: RolloverGpuTexture,
    /// A glyph atlas packed since the last frame, still to be uploaded.
    pub(crate) pending_glyph_atlas: Option<GlyphAtlas>,
}

#[cfg(test)]
pub(crate) fn build_console_overlay_vertices(
    width: u32,
    height: u32,
    frame: &ConsoleOverlayFrame,
) -> Vec<ConsoleOverlayVertex> {
    build_console_overlay_vertices_with_rollover_font(width, height, frame, None, None, None, false)
}

impl UiOverlayPipeline {
    pub fn new(device: &wgpu::Device, surface_format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ReRedemption console overlay shader"),
            source: wgpu::ShaderSource::Wgsl(
                ui_shader_source(CONSOLE_SHADER, surface_format).into(),
            ),
        });
        let rollover_texture_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ReRedemption rollover texture shader"),
            source: wgpu::ShaderSource::Wgsl(
                ui_shader_source(ROLLOVER_TEXTURE_SHADER, surface_format).into(),
            ),
        });
        let rollover_texture_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("ReRedemption rollover texture bind group layout"),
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
        let rollover_texture_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("ReRedemption rollover texture pipeline layout"),
                bind_group_layouts: &[Some(&rollover_texture_bind_group_layout)],
                immediate_size: 0,
            });
        let rollover_texture_pipeline =
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("ReRedemption rollover texture pipeline"),
                layout: Some(&rollover_texture_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &rollover_texture_shader,
                    entry_point: Some("vs_main"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<RolloverTextureVertex>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &[
                            wgpu::VertexAttribute {
                                offset: std::mem::offset_of!(RolloverTextureVertex, position)
                                    as u64,
                                shader_location: 0,
                                format: wgpu::VertexFormat::Float32x2,
                            },
                            wgpu::VertexAttribute {
                                offset: std::mem::offset_of!(RolloverTextureVertex, uv) as u64,
                                shader_location: 1,
                                format: wgpu::VertexFormat::Float32x2,
                            },
                            wgpu::VertexAttribute {
                                offset: std::mem::offset_of!(RolloverTextureVertex, alpha) as u64,
                                shader_location: 2,
                                format: wgpu::VertexFormat::Float32,
                            },
                        ],
                    })],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &rollover_texture_shader,
                    entry_point: Some("fs_main"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: surface_format,
                        blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    strip_index_format: None,
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode: None,
                    unclipped_depth: false,
                    polygon_mode: wgpu::PolygonMode::Fill,
                    conservative: false,
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            });
        let rollover_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("ReRedemption rollover texture sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            // The UI is drawn on a 640x480 canvas stretched to the window; filtering keeps the
            // stretched art smooth instead of blocky.
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ReRedemption console overlay pipeline layout"),
            bind_group_layouts: &[Some(&rollover_texture_bind_group_layout)],
            immediate_size: 0,
        });
        let glyph_atlas = upload_glyph_atlas(
            device,
            &GlyphAtlas {
                width: 1,
                height: 1,
                texels: vec![0],
            },
            &rollover_texture_bind_group_layout,
            &rollover_sampler,
        );
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ReRedemption console overlay pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<ConsoleOverlayVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &[
                        wgpu::VertexAttribute {
                            offset: std::mem::offset_of!(ConsoleOverlayVertex, position) as u64,
                            shader_location: 0,
                            format: wgpu::VertexFormat::Float32x2,
                        },
                        wgpu::VertexAttribute {
                            offset: std::mem::offset_of!(ConsoleOverlayVertex, color) as u64,
                            shader_location: 1,
                            format: wgpu::VertexFormat::Float32x4,
                        },
                        wgpu::VertexAttribute {
                            offset: std::mem::offset_of!(ConsoleOverlayVertex, uv) as u64,
                            shader_location: 2,
                            format: wgpu::VertexFormat::Float32x2,
                        },
                    ],
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: surface_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                unclipped_depth: false,
                polygon_mode: wgpu::PolygonMode::Fill,
                conservative: false,
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        Self {
            pipeline,
            rollover_texture_pipeline,
            rollover_texture_bind_group_layout,
            rollover_sampler,
            rollover_backgrounds: None,
            rollover_large_backgrounds: None,
            advancement_skin: None,
            advancement_skin_vertex_buffer: None,
            advancement_skin_vertex_capacity: 0,
            advancement_skin_vertex_count: 0,
            advancement_control_textures: Vec::new(),
            advancement_character_only: false,
            advancement_discipline_only: false,
            advancement_side_panes_both: false,
            frontend_menu_skin: None,
            escape_menu_skin: None,
            escape_menu_vertex_buffer: None,
            escape_menu_vertex_capacity: 0,
            escape_menu_vertex_count: 0,
            escape_menu_highlighted: Vec::new(),
            frontend_menu_vertex_buffer: None,
            frontend_menu_vertex_capacity: 0,
            frontend_menu_vertex_count: 0,
            frontend_menu_bindings: Vec::new(),
            quest_skin: None,
            conversation_skin: None,
            conversation_vertex_buffer: None,
            conversation_vertex_capacity: 0,
            conversation_vertex_count: 0,
            buy_sell: BuySellPass::default(),
            read_text: ReadTextPass::default(),
            panels: PanelsPass::default(),
            quest_skin_vertex_buffer: None,
            quest_skin_vertex_capacity: 0,
            quest_skin_vertex_count: 0,
            quest_icon_texture_names: Vec::new(),
            inventory_skin: None,
            inventory_skin_vertex_buffer: None,
            inventory_skin_vertex_capacity: 0,
            inventory_skin_vertex_count: 0,
            inventory_icon_texture_names: Vec::new(),
            inventory_held_icon: None,
            inventory_pane_visible: false,
            inventory_vault_visible: false,
            inventory_vault_ok_pressed: false,
            status_bar_skin: None,
            status_bar_vertex_buffer: None,
            status_bar_vertex_capacity: 0,
            status_bar_vertex_count: 0,
            status_bar_quest_flash_visible: false,
            status_bar_quest_overlay_visible: false,
            status_bar_inventory_checked: false,
            status_bar_character_checked: false,
            status_bar_discipline_checked: false,
            status_bar_map_pressed: false,
            status_bar_party_mode: None,
            status_bar_regroup_pressed: false,
            status_bar_party_texture_names: Vec::new(),
            status_bar_discipline_texture_names: Vec::new(),
            status_bar_icon_texture_names: Vec::new(),
            status_bar_heads: None,
            status_bar_heads_quad: false,
            touch: TouchPass::default(),
            map_skin: None,
            map_vertex_buffer: None,
            map_vertex_capacity: 0,
            map_vertex_count: 0,
            map_texture_names: Vec::new(),
            rollover_background_vertex_buffer: None,
            rollover_background_vertex_capacity: 0,
            rollover_background_vertex_count: 0,
            rollover_large_background_shown: false,
            vertex_buffer: None,
            vertex_capacity: 0,
            vertex_count: 0,
            rollover_font: None,
            rollover_large_font: None,
            scene_title_font: None,
            game_over_font: None,
            status_bar_font: None,
            glyph_atlas,
            pending_glyph_atlas: None,
            performance_font: None,
            console_letters: None,
        }
    }

    pub fn update_frame(
        &mut self,
        device: &wgpu::Device,
        queue: &crate::FrameQueue,
        width: u32,
        height: u32,
        frame: &ConsoleOverlayFrame,
    ) {
        let advancement_skinned = (frame.advancement.is_some()
            || frame.character.is_some()
            || frame.discipline.is_some())
            && self.advancement_skin.is_some();
        let quest_skinned = frame.quest.is_some() && self.quest_skin.is_some();
        let inventory_skinned = (frame.inventory.is_some() || frame.held_inventory_item.is_some())
            && self.inventory_skin.is_some();
        let status_bar_skinned = frame.status_bar.is_some() && self.status_bar_skin.is_some();
        let map_skinned = frame.map.is_some() && self.map_skin.is_some();
        self.upload_escape_menu(device, queue, width, height, frame.escape_menu);
        let pane_height = frame.pane_height(height.max(1));
        let hang = |vertices: &mut Vec<RolloverTextureVertex>| {
            let height = height.max(1) as f32;
            for vertex in vertices {
                vertex.position = from_pane_height(vertex.position, pane_height as f32, height);
            }
        };
        if let Some(atlas) = self.pending_glyph_atlas.take() {
            self.glyph_atlas = upload_glyph_atlas(
                device,
                &atlas,
                &self.rollover_texture_bind_group_layout,
                &self.rollover_sampler,
            );
            write_glyph_atlas(queue, &self.glyph_atlas, &atlas);
        }
        let mut vertices = build_console_overlay_vertices_with_rollover_font(
            width.max(1),
            height.max(1),
            frame,
            self.rollover_font.as_ref(),
            self.rollover_large_font.as_ref(),
            self.status_bar_font.as_ref(),
            advancement_skinned,
        );
        push_performance(
            &mut vertices,
            width.max(1) as f32,
            height.max(1) as f32,
            &frame.performance,
            self.performance_font.as_ref(),
        );
        touch::push_touch_shapes(
            &mut vertices,
            width.max(1) as f32,
            height.max(1) as f32,
            &frame.finger_console,
            [self.console_letters.as_ref(), None],
        );
        let conversation_pane_vertices =
            match (frame.conversation.as_ref(), &self.conversation_skin) {
                (Some(conversation), Some(skin)) if conversation.choices_shown => {
                    build_conversation_skin_vertices(width.max(1), height.max(1), &skin.layout)
                }
                _ => Vec::new(),
            };
        if let (Some(conversation), Some(font)) = (
            frame.conversation.as_ref(),
            self.rollover_large_font.as_ref(),
        ) {
            let layout = match self.conversation_skin.as_ref() {
                Some(skin) => &skin.layout,
                None => ConversationLayout::fallback(),
            };
            push_conversation_overlay_vertices(
                &mut vertices,
                width.max(1) as f32,
                height.max(1) as f32,
                conversation,
                layout,
                font,
                !conversation_pane_vertices.is_empty(),
            );
        }
        self.conversation_vertex_count = conversation_pane_vertices.len() as u32;
        if !conversation_pane_vertices.is_empty() {
            if conversation_pane_vertices.len() > self.conversation_vertex_capacity {
                let capacity = conversation_pane_vertices.len().next_power_of_two();
                self.conversation_vertex_buffer =
                    Some(device.create_buffer(&wgpu::BufferDescriptor {
                        label: Some("ReRedemption conversation pane vertices"),
                        size: (capacity * std::mem::size_of::<RolloverTextureVertex>()) as u64,
                        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    }));
                self.conversation_vertex_capacity = capacity;
            }
            if let Some(buffer) = &self.conversation_vertex_buffer {
                queue.write_buffer(buffer, 0, bytemuck::cast_slice(&conversation_pane_vertices));
            }
        }
        if let (Some(title), Some(font)) =
            (frame.scene_title.as_ref(), self.scene_title_font.as_ref())
        {
            push_scene_title_vertices(
                &mut vertices,
                width.max(1) as f32,
                height.max(1) as f32,
                title,
                font,
            );
        }
        if let (Some(over), Some(font)) = (frame.game_over.as_ref(), self.game_over_font.as_ref()) {
            push_game_over_vertices(
                &mut vertices,
                width.max(1) as f32,
                height.max(1) as f32,
                over,
                font,
            );
        }
        if let (Some(status_bar), Some(font)) =
            (frame.status_bar.as_ref(), self.status_bar_font.as_ref())
            && status_bar_skinned
        {
            push_status_bar_message_vertices(
                &mut vertices,
                width.max(1) as f32,
                height.max(1) as f32,
                self.status_bar_skin
                    .as_ref()
                    .map_or(StatusBarLayout::fallback(), |skin| &skin.layout)
                    .message_box,
                &status_bar.messages,
                font,
                // The description box lies over the message box and hides it as it shows.
                if frame.rollover.is_some() {
                    frame.rollover_faded.clamp(0.0, 1.0)
                } else {
                    1.0
                },
            );
        }
        self.advancement_character_only =
            frame.advancement.is_none() && frame.character.is_some() && frame.discipline.is_none();
        self.advancement_discipline_only =
            frame.advancement.is_none() && frame.character.is_none() && frame.discipline.is_some();
        self.advancement_side_panes_both =
            frame.advancement.is_none() && frame.character.is_some() && frame.discipline.is_some();
        let (advancement_skin_vertices, advancement_control_textures) = if advancement_skinned {
            if let Some(advancement) = frame.advancement.as_ref() {
                let mut vertices = build_advancement_skin_vertices(width.max(1), height.max(1));
                let (controls, textures) =
                    build_advancement_control_vertices(width.max(1), height.max(1), advancement);
                vertices.extend(controls);
                (vertices, textures)
            } else {
                let mut vertices = Vec::new();
                if frame.character.is_some() {
                    vertices.extend(build_character_pane_skin_vertices(
                        width.max(1),
                        pane_height,
                    ));
                }
                if frame.discipline.is_some() {
                    vertices.extend(build_discipline_pane_skin_vertices(
                        width.max(1),
                        pane_height,
                    ));
                }
                let mut controls = Vec::new();
                let mut textures = Vec::new();
                if let Some(character) = frame.character.as_ref() {
                    let (pane_controls, pane_textures) = build_character_control_vertices(
                        width.max(1),
                        pane_height,
                        &character.data,
                    );
                    controls.extend(pane_controls);
                    textures.extend(pane_textures);
                }
                if let Some(discipline) = frame.discipline.as_ref() {
                    let (pane_controls, pane_textures) =
                        build_discipline_control_vertices(width.max(1), pane_height, discipline);
                    controls.extend(pane_controls);
                    textures.extend(pane_textures);
                }
                vertices.extend(controls);
                hang(&mut vertices);
                (vertices, textures)
            }
        } else {
            (Vec::new(), Vec::new())
        };
        self.advancement_control_textures = advancement_control_textures;
        self.advancement_skin_vertex_count = advancement_skin_vertices.len() as u32;
        if !advancement_skin_vertices.is_empty() {
            if advancement_skin_vertices.len() > self.advancement_skin_vertex_capacity {
                let capacity = advancement_skin_vertices.len().next_power_of_two();
                self.advancement_skin_vertex_buffer =
                    Some(device.create_buffer(&wgpu::BufferDescriptor {
                        label: Some("ReRedemption advancement skin vertices"),
                        size: (capacity * std::mem::size_of::<RolloverTextureVertex>()) as u64,
                        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    }));
                self.advancement_skin_vertex_capacity = capacity;
            }
            if let Some(buffer) = &self.advancement_skin_vertex_buffer {
                queue.write_buffer(buffer, 0, bytemuck::cast_slice(&advancement_skin_vertices));
            }
        }
        if let Some(menu) = &frame.frontend_menu {
            let (w, h) = (width as f32, height as f32);
            for control in &menu.controls {
                if let MenuControl::Credit {
                    y,
                    text,
                    title,
                    opacity,
                } = control
                {
                    let font = if *title {
                        self.scene_title_font.as_ref()
                    } else {
                        self.rollover_font.as_ref()
                    };
                    let color = if *title {
                        [1., 0.82, 0.54, *opacity]
                    } else {
                        [1., 0.97, 0.9, *opacity]
                    };
                    push_advancement_textbox(
                        &mut vertices,
                        w,
                        h,
                        [0., *y, 640., 20.],
                        text,
                        color,
                        font,
                        h / 480.,
                    );
                }
                if let MenuControl::Text(rect, text, selected) = control {
                    let color = if *selected {
                        [1., 0.78, 0.36, 1.]
                    } else {
                        [0.9, 0.87, 0.8, 1.]
                    };
                    push_advancement_textbox(
                        &mut vertices,
                        w,
                        h,
                        *rect,
                        text,
                        color,
                        self.status_bar_font.as_ref(),
                        h / 480.,
                    );
                }
            }
        }
        self.frontend_menu_bindings.clear();
        let frontend_menu_vertices = match (&self.frontend_menu_skin, &frame.frontend_menu) {
            (Some(skin), Some(menu)) => build_frontend_menu_vertices(
                width.max(1),
                height.max(1),
                menu,
                skin,
                &mut self.frontend_menu_bindings,
            ),
            _ => Vec::new(),
        };
        self.frontend_menu_vertex_count = frontend_menu_vertices.len() as u32;
        if !frontend_menu_vertices.is_empty() {
            if frontend_menu_vertices.len() > self.frontend_menu_vertex_capacity {
                let capacity = frontend_menu_vertices.len().next_power_of_two();
                self.frontend_menu_vertex_buffer =
                    Some(device.create_buffer(&wgpu::BufferDescriptor {
                        label: Some("ReRedemption frontend menu vertices"),
                        size: (capacity * std::mem::size_of::<RolloverTextureVertex>()) as u64,
                        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    }));
                self.frontend_menu_vertex_capacity = capacity;
            }
            if let Some(buffer) = &self.frontend_menu_vertex_buffer {
                queue.write_buffer(buffer, 0, bytemuck::cast_slice(&frontend_menu_vertices));
            }
        }
        let (mut quest_skin_vertices, quest_icon_texture_names) = if quest_skinned {
            build_quest_skin_vertices(
                width.max(1),
                pane_height,
                frame.quest.as_ref().expect("quest frame"),
            )
        } else {
            (Vec::new(), Vec::new())
        };
        hang(&mut quest_skin_vertices);
        self.quest_icon_texture_names = quest_icon_texture_names;
        self.quest_skin_vertex_count = quest_skin_vertices.len() as u32;
        if !quest_skin_vertices.is_empty() {
            if quest_skin_vertices.len() > self.quest_skin_vertex_capacity {
                let capacity = quest_skin_vertices.len().next_power_of_two();
                self.quest_skin_vertex_buffer =
                    Some(device.create_buffer(&wgpu::BufferDescriptor {
                        label: Some("ReRedemption quest skin vertices"),
                        size: (capacity * std::mem::size_of::<RolloverTextureVertex>()) as u64,
                        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    }));
                self.quest_skin_vertex_capacity = capacity;
            }
            if let Some(buffer) = &self.quest_skin_vertex_buffer {
                queue.write_buffer(buffer, 0, bytemuck::cast_slice(&quest_skin_vertices));
            }
        }
        let (mut inventory_skin_vertices, inventory_icon_texture_names) = if inventory_skinned {
            let icon_sizes = self.inventory_skin.as_ref().map(|skin| &skin.icon_sizes);
            build_inventory_skin_vertices(
                width.max(1),
                pane_height,
                frame.inventory.as_ref(),
                frame.held_inventory_item.as_ref(),
                self.inventory_skin
                    .as_ref()
                    .and_then(|skin| skin.vault.as_ref())
                    .map(|vault| &vault.layout),
                &|name| icon_sizes.and_then(|sizes| sizes.get(name).copied()),
            )
        } else {
            (Vec::new(), Vec::new())
        };
        hang(&mut inventory_skin_vertices);
        self.inventory_pane_visible = frame.inventory.is_some();
        let vault_frame = frame
            .inventory
            .as_ref()
            .and_then(|inventory| inventory.vault.as_ref());
        self.inventory_vault_visible = inventory_skinned
            && vault_frame.is_some()
            && self
                .inventory_skin
                .as_ref()
                .is_some_and(|skin| skin.vault.is_some());
        self.inventory_vault_ok_pressed = vault_frame.is_some_and(|vault| vault.ok_pressed);
        self.inventory_icon_texture_names = inventory_icon_texture_names;
        // The held item is built last; it is drawn on its own, over the status bar and text.
        self.inventory_held_icon = if inventory_skinned && frame.held_inventory_item.is_some() {
            self.inventory_icon_texture_names.pop()
        } else {
            None
        };
        self.inventory_skin_vertex_count = inventory_skin_vertices.len() as u32;
        if !inventory_skin_vertices.is_empty() {
            if inventory_skin_vertices.len() > self.inventory_skin_vertex_capacity {
                let capacity = inventory_skin_vertices.len().next_power_of_two();
                self.inventory_skin_vertex_buffer =
                    Some(device.create_buffer(&wgpu::BufferDescriptor {
                        label: Some("ReRedemption inventory skin vertices"),
                        size: (capacity * std::mem::size_of::<RolloverTextureVertex>()) as u64,
                        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    }));
                self.inventory_skin_vertex_capacity = capacity;
            }
            if let Some(buffer) = &self.inventory_skin_vertex_buffer {
                queue.write_buffer(buffer, 0, bytemuck::cast_slice(&inventory_skin_vertices));
            }
        }
        let (
            status_bar_vertices,
            status_bar_party_texture_names,
            status_bar_discipline_texture_names,
            status_bar_icon_texture_names,
        ) = if status_bar_skinned {
            let icon_sizes = self.inventory_skin.as_ref().map(|skin| &skin.icon_sizes);
            build_status_bar_skin_vertices(
                width.max(1),
                height.max(1),
                self.status_bar_skin
                    .as_ref()
                    .map_or(StatusBarLayout::fallback(), |skin| &skin.layout),
                self.status_bar_skin
                    .as_ref()
                    .map_or(&[][..], |skin| &skin.pane_uv),
                frame.status_bar.as_ref().expect("status bar frame"),
                &|name| icon_sizes.and_then(|sizes| sizes.get(name).copied()),
            )
        } else {
            (Vec::new(), Vec::new(), Vec::new(), Vec::new())
        };
        self.status_bar_quest_flash_visible = frame
            .status_bar
            .as_ref()
            .is_some_and(|status| status.quest_flash_visible && !status.quest_checked);
        self.status_bar_quest_overlay_visible = frame
            .status_bar
            .as_ref()
            .is_some_and(|status| status.quest_checked || status.quest_flash_visible);
        self.status_bar_inventory_checked = frame
            .status_bar
            .as_ref()
            .is_some_and(|status| status.inventory_checked);
        self.status_bar_character_checked = frame
            .status_bar
            .as_ref()
            .is_some_and(|status| status.character_checked);
        self.status_bar_discipline_checked = frame
            .status_bar
            .as_ref()
            .is_some_and(|status| status.discipline_checked);
        self.status_bar_map_pressed = frame
            .status_bar
            .as_ref()
            .is_some_and(|status| status.map_pressed);
        self.status_bar_party_mode = frame
            .status_bar
            .as_ref()
            .and_then(|status| status.party_mode);
        self.status_bar_regroup_pressed = frame
            .status_bar
            .as_ref()
            .is_some_and(|status| status.regroup_pressed);
        self.status_bar_party_texture_names = status_bar_party_texture_names;
        self.status_bar_discipline_texture_names = status_bar_discipline_texture_names;
        self.status_bar_icon_texture_names = status_bar_icon_texture_names;
        self.status_bar_vertex_count = status_bar_vertices.len() as u32;
        self.status_bar_heads_quad = status_bar_skinned
            && frame
                .status_bar
                .as_ref()
                .is_some_and(|status| status.heads_visible);
        if let Some(heads) = self.status_bar_heads.as_mut() {
            heads.visible = self.status_bar_heads_quad;
            heads.cells.clear();
            if heads.visible {
                let [_, _, strip_width, strip_height] =
                    status_bar_heads_screen_rect(width.max(1), height.max(1));
                heads.prepare(
                    device,
                    queue,
                    &self.rollover_texture_bind_group_layout,
                    &self.rollover_sampler,
                    [strip_width as u32, strip_height as u32],
                );
            }
        }
        if !status_bar_vertices.is_empty() {
            if status_bar_vertices.len() > self.status_bar_vertex_capacity {
                let capacity = status_bar_vertices.len().next_power_of_two();
                self.status_bar_vertex_buffer =
                    Some(device.create_buffer(&wgpu::BufferDescriptor {
                        label: Some("ReRedemption status bar vertices"),
                        size: (capacity * std::mem::size_of::<RolloverTextureVertex>()) as u64,
                        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    }));
                self.status_bar_vertex_capacity = capacity;
            }
            if let Some(buffer) = &self.status_bar_vertex_buffer {
                queue.write_buffer(buffer, 0, bytemuck::cast_slice(&status_bar_vertices));
            }
        }
        let (map_vertices, map_texture_names) = if map_skinned {
            build_map_skin_vertices(
                width.max(1),
                height.max(1),
                frame.map.as_ref().expect("map frame"),
            )
        } else {
            (Vec::new(), Vec::new())
        };
        self.map_texture_names = map_texture_names;
        self.map_vertex_count = map_vertices.len() as u32;
        if !map_vertices.is_empty() {
            if map_vertices.len() > self.map_vertex_capacity {
                let capacity = map_vertices.len().next_power_of_two();
                self.map_vertex_buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("ReRedemption map vertices"),
                    size: (capacity * std::mem::size_of::<RolloverTextureVertex>()) as u64,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }));
                self.map_vertex_capacity = capacity;
            }
            if let Some(buffer) = &self.map_vertex_buffer {
                queue.write_buffer(buffer, 0, bytemuck::cast_slice(&map_vertices));
            }
        }
        let mut background_vertices = Vec::new();
        // Their art is made to lie behind the frame of the bar. Away from it they have none.
        self.rollover_large_background_shown = frame.rollover_large.is_some()
            && frame.rollover_shift.is_none()
            && self.rollover_large_backgrounds.is_some();
        if self.rollover_large_background_shown {
            background_vertices.extend(build_rollover_large_background_vertices(
                width.max(1),
                height.max(1),
                1.0 - frame.rollover_large_faded.clamp(0.0, 1.0),
            ));
        }
        if frame.rollover.is_some()
            && frame.rollover_shift.is_none()
            && self.rollover_backgrounds.is_some()
        {
            background_vertices.extend(build_rollover_background_vertices(
                width.max(1),
                height.max(1),
                1.0 - frame.rollover_faded.clamp(0.0, 1.0),
            ));
        }
        let [right, up] = rollover_shift_ndc(
            width.max(1) as f32,
            height.max(1) as f32,
            frame.rollover_shift.unwrap_or_default(),
        );
        for vertex in &mut background_vertices {
            vertex.position[0] += right;
            vertex.position[1] += up;
        }
        self.rollover_background_vertex_count = background_vertices.len() as u32;
        if !background_vertices.is_empty() {
            if background_vertices.len() > self.rollover_background_vertex_capacity {
                let capacity = background_vertices.len().next_power_of_two();
                self.rollover_background_vertex_buffer =
                    Some(device.create_buffer(&wgpu::BufferDescriptor {
                        label: Some("ReRedemption rollover background vertices"),
                        size: (capacity * std::mem::size_of::<RolloverTextureVertex>()) as u64,
                        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    }));
                self.rollover_background_vertex_capacity = capacity;
            }
            if let Some(buffer) = &self.rollover_background_vertex_buffer {
                queue.write_buffer(buffer, 0, bytemuck::cast_slice(&background_vertices));
            }
        }
        self.update_buy_sell(
            device,
            queue,
            width.max(1) as f32,
            height.max(1) as f32,
            pane_height as f32,
            frame.buy_sell.as_ref(),
            &mut vertices,
        );
        self.update_read_text(
            device,
            queue,
            width.max(1) as f32,
            height.max(1) as f32,
            frame.read_text.as_ref(),
            &mut vertices,
        );
        self.update_panels(
            device,
            queue,
            width.max(1) as f32,
            height.max(1) as f32,
            &frame.panels,
            &mut vertices,
        );
        self.update_touch(
            device,
            queue,
            width.max(1) as f32,
            height.max(1) as f32,
            &frame.touch,
        );
        self.vertex_count = vertices.len() as u32;
        if vertices.is_empty() {
            return;
        }
        if vertices.len() > self.vertex_capacity {
            let capacity = vertices.len().next_power_of_two();
            self.vertex_buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("ReRedemption console overlay vertices"),
                size: (capacity * std::mem::size_of::<ConsoleOverlayVertex>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
            self.vertex_capacity = capacity;
        }
        if let Some(buffer) = &self.vertex_buffer {
            queue.write_buffer(buffer, 0, bytemuck::cast_slice(&vertices));
        }
    }

    /// Draws a run of the UI's glyph and shape vertices.
    pub(crate) fn draw_glyph_vertices<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        range: std::ops::Range<u32>,
    ) {
        if range.is_empty() {
            return;
        }
        if let Some(vertex_buffer) = &self.vertex_buffer {
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.glyph_atlas.bind_group, &[]);
            pass.set_vertex_buffer(0, vertex_buffer.slice(..));
            pass.draw(range, 0..1);
        }
    }

    /// Draws the large description's art when it is shown. Leaves the rollover background
    /// buffer bound; returns whether it drew.
    fn draw_rollover_large_background<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>) -> bool {
        let (Some(buffer), Some(backgrounds)) = (
            self.rollover_background_vertex_buffer.as_ref(),
            self.rollover_large_backgrounds.as_ref(),
        ) else {
            return false;
        };
        if !self.rollover_large_background_shown || self.rollover_background_vertex_count < 12 {
            return false;
        }
        pass.set_pipeline(&self.rollover_texture_pipeline);
        pass.set_vertex_buffer(0, buffer.slice(..));
        pass.set_bind_group(0, &backgrounds[0].bind_group, &[]);
        pass.draw(0..6, 0..1);
        pass.set_bind_group(0, &backgrounds[1].bind_group, &[]);
        pass.draw(6..12, 0..1);
        true
    }

    pub fn encode_overlay_pass(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
    ) {
        if self.vertex_count == 0
            && self.rollover_background_vertex_count == 0
            && self.advancement_skin_vertex_count == 0
            && self.frontend_menu_vertex_count == 0
            && self.quest_skin_vertex_count == 0
            && self.inventory_skin_vertex_count == 0
            && self.status_bar_vertex_count == 0
            && self.map_vertex_count == 0
            && self.escape_menu_vertex_count == 0
            && self.read_text.art_pieces == 0
            && !self.panels.drawn()
            && !self.buy_sell.drawn()
            && !self.touch_drawn()
        {
            return;
        }
        if (self.status_bar_heads_quad || self.touch.heads)
            && let Some(heads) = self.status_bar_heads.as_ref()
        {
            heads.encode(encoder);
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("ReRedemption console overlay pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        if self.frontend_menu_vertex_count != 0
            && let Some(buffer) = self.frontend_menu_vertex_buffer.as_ref()
        {
            pass.set_pipeline(&self.rollover_texture_pipeline);
            pass.set_vertex_buffer(0, buffer.slice(..));
            for (index, binding) in self.frontend_menu_bindings.iter().enumerate() {
                let offset = index as u32 * 6;
                pass.set_bind_group(0, binding, &[]);
                pass.draw(offset..offset + 6, 0..1);
            }
        }
        if self.map_vertex_count != 0
            && let Some(buffer) = self.map_vertex_buffer.as_ref()
            && let Some(skin) = self.map_skin.as_ref()
        {
            pass.set_pipeline(&self.rollover_texture_pipeline);
            pass.set_vertex_buffer(0, buffer.slice(..));
            let mut vertex_offset = 0u32;
            for name in &self.map_texture_names {
                if let Some((_, texture)) = skin
                    .textures
                    .iter()
                    .find(|(candidate, _)| candidate == name)
                {
                    pass.set_bind_group(0, &texture.bind_group, &[]);
                    pass.draw(vertex_offset..vertex_offset + 6, 0..1);
                }
                vertex_offset += 6;
            }
        }
        if self.quest_skin_vertex_count != 0
            && let Some(buffer) = self.quest_skin_vertex_buffer.as_ref()
            && let Some(skin) = self.quest_skin.as_ref()
        {
            pass.set_pipeline(&self.rollover_texture_pipeline);
            pass.set_vertex_buffer(0, buffer.slice(..));
            let mut vertex_offset = 0u32;
            for texture in &skin.pane {
                pass.set_bind_group(0, &texture.bind_group, &[]);
                pass.draw(vertex_offset..vertex_offset + 6, 0..1);
                vertex_offset += 6;
            }
            for name in &self.quest_icon_texture_names {
                if let Some((_, texture)) =
                    skin.icons.iter().find(|(candidate, _)| candidate == name)
                {
                    pass.set_bind_group(0, &texture.bind_group, &[]);
                    pass.draw(vertex_offset..vertex_offset + 6, 0..1);
                }
                vertex_offset += 6;
            }
        }
        self.draw_buy_sell_art(&mut pass);
        if self.inventory_skin_vertex_count != 0
            && let Some(buffer) = self.inventory_skin_vertex_buffer.as_ref()
            && let Some(skin) = self.inventory_skin.as_ref()
        {
            pass.set_pipeline(&self.rollover_texture_pipeline);
            pass.set_vertex_buffer(0, buffer.slice(..));
            let mut vertex_offset = 0u32;
            if self.inventory_vault_visible
                && let Some(vault) = skin.vault.as_ref()
            {
                for texture in &vault.pane {
                    pass.set_bind_group(0, &texture.bind_group, &[]);
                    pass.draw(vertex_offset..vertex_offset + 6, 0..1);
                    vertex_offset += 6;
                }
                if self.inventory_vault_ok_pressed {
                    pass.set_bind_group(0, &vault.ok_depressed.bind_group, &[]);
                    pass.draw(vertex_offset..vertex_offset + 6, 0..1);
                    vertex_offset += 6;
                }
            }
            // With the pane closed only the held item is built, so its art is not drawn.
            if self.inventory_pane_visible {
                for texture in &skin.pane {
                    pass.set_bind_group(0, &texture.bind_group, &[]);
                    pass.draw(vertex_offset..vertex_offset + 6, 0..1);
                    vertex_offset += 6;
                }
            }
            for name in &self.inventory_icon_texture_names {
                if let Some((_, texture)) =
                    skin.icons.iter().find(|(candidate, _)| candidate == name)
                {
                    pass.set_bind_group(0, &texture.bind_group, &[]);
                    pass.draw(vertex_offset..vertex_offset + 6, 0..1);
                }
                vertex_offset += 6;
            }
        }
        // The small description's art sits behind the status bar so its frame stays on top.
        // The large description covers the heads strip, so its art goes over the status bar
        // (see below): the heads fade out as it fades in.
        let status_bar_drawn = self.status_bar_vertex_count != 0
            && self.status_bar_vertex_buffer.is_some()
            && self.status_bar_skin.is_some();
        let large_background_vertices = if self.rollover_large_background_shown {
            12
        } else {
            0
        };
        if self.rollover_background_vertex_count != 0
            && let Some(buffer) = self.rollover_background_vertex_buffer.as_ref()
        {
            pass.set_pipeline(&self.rollover_texture_pipeline);
            pass.set_vertex_buffer(0, buffer.slice(..));
            let vertex_offset = large_background_vertices;
            if !status_bar_drawn {
                self.draw_rollover_large_background(&mut pass);
            }
            if let Some(backgrounds) = self.rollover_backgrounds.as_ref()
                && self.rollover_background_vertex_count >= vertex_offset + 12
            {
                pass.set_bind_group(0, &backgrounds[0].bind_group, &[]);
                pass.draw(vertex_offset..vertex_offset + 6, 0..1);
                pass.set_bind_group(0, &backgrounds[1].bind_group, &[]);
                pass.draw(vertex_offset + 6..vertex_offset + 12, 0..1);
            }
        }
        if self.status_bar_vertex_count != 0
            && let Some(buffer) = self.status_bar_vertex_buffer.as_ref()
            && let Some(skin) = self.status_bar_skin.as_ref()
        {
            pass.set_pipeline(&self.rollover_texture_pipeline);
            pass.set_vertex_buffer(0, buffer.slice(..));
            let mut vertex_offset = 0u32;
            for texture in &skin.pane {
                pass.set_bind_group(0, &texture.bind_group, &[]);
                pass.draw(vertex_offset..vertex_offset + 6, 0..1);
                vertex_offset += 6;
            }
            if let Some(texture) = skin.heads_backdrop.as_ref() {
                pass.set_bind_group(0, &texture.bind_group, &[]);
                pass.draw(vertex_offset..vertex_offset + 6, 0..1);
            }
            if self.status_bar_heads_quad
                && let Some(bind_group) = self
                    .status_bar_heads
                    .as_ref()
                    .and_then(StatusBarHeads::bind_group)
            {
                pass.set_bind_group(0, bind_group, &[]);
                pass.draw(vertex_offset..vertex_offset + 6, 0..1);
            }
            vertex_offset += 6;
            if self.status_bar_inventory_checked
                && let Some(texture) = skin.inventory_checked.as_ref()
            {
                pass.set_bind_group(0, &texture.bind_group, &[]);
                pass.draw(vertex_offset..vertex_offset + 6, 0..1);
                vertex_offset += 6;
            }
            if self.status_bar_character_checked
                && let Some(texture) = skin.character_checked.as_ref()
            {
                pass.set_bind_group(0, &texture.bind_group, &[]);
                pass.draw(vertex_offset..vertex_offset + 6, 0..1);
                vertex_offset += 6;
            }
            if self.status_bar_discipline_checked
                && let Some(texture) = skin.discipline_checked.as_ref()
            {
                pass.set_bind_group(0, &texture.bind_group, &[]);
                pass.draw(vertex_offset..vertex_offset + 6, 0..1);
                vertex_offset += 6;
            }
            if self.status_bar_quest_overlay_visible {
                let texture = if self.status_bar_quest_flash_visible {
                    skin.quest_flash.as_ref()
                } else {
                    skin.quest_checked.as_ref()
                };
                if let Some(texture) = texture {
                    pass.set_bind_group(0, &texture.bind_group, &[]);
                    pass.draw(vertex_offset..vertex_offset + 6, 0..1);
                }
                vertex_offset += 6;
            }
            if self.status_bar_map_pressed
                && let Some(texture) = skin.map_depressed.as_ref()
            {
                pass.set_bind_group(0, &texture.bind_group, &[]);
                pass.draw(vertex_offset..vertex_offset + 6, 0..1);
                vertex_offset += 6;
            }
            if let Some(mode) = self.status_bar_party_mode
                && (0..=2).contains(&mode)
            {
                let texture = match mode {
                    0 => skin.attack_checked.as_ref(),
                    1 => skin.neutral_checked.as_ref(),
                    2 => skin.defense_checked.as_ref(),
                    _ => None,
                };
                if let Some(texture) = texture {
                    pass.set_bind_group(0, &texture.bind_group, &[]);
                    pass.draw(vertex_offset..vertex_offset + 6, 0..1);
                }
                vertex_offset += 6;
            }
            if self.status_bar_regroup_pressed {
                if let Some(texture) = skin.regroup_depressed.as_ref() {
                    pass.set_bind_group(0, &texture.bind_group, &[]);
                    pass.draw(vertex_offset..vertex_offset + 6, 0..1);
                }
                vertex_offset += 6;
            }
            if let Some(texture) = skin.message_slider.as_ref() {
                pass.set_bind_group(0, &texture.bind_group, &[]);
                pass.draw(vertex_offset..vertex_offset + 6, 0..1);
            }
            vertex_offset += 6;
            for name in &self.status_bar_party_texture_names {
                if let Some((_, texture)) = skin
                    .party_textures
                    .iter()
                    .find(|(candidate, _)| candidate == name)
                {
                    pass.set_bind_group(0, &texture.bind_group, &[]);
                    pass.draw(vertex_offset..vertex_offset + 6, 0..1);
                }
                vertex_offset += 6;
            }
            for name in &self.status_bar_discipline_texture_names {
                if let Some((_, texture)) = skin
                    .discipline_icons
                    .iter()
                    .find(|(candidate, _)| candidate == name)
                {
                    pass.set_bind_group(0, &texture.bind_group, &[]);
                    pass.draw(vertex_offset..vertex_offset + 6, 0..1);
                }
                vertex_offset += 6;
            }
            if let Some(inventory_skin) = self.inventory_skin.as_ref() {
                for name in &self.status_bar_icon_texture_names {
                    if let Some((_, texture)) = inventory_skin
                        .icons
                        .iter()
                        .find(|(candidate, _)| candidate == name)
                    {
                        pass.set_bind_group(0, &texture.bind_group, &[]);
                        pass.draw(vertex_offset..vertex_offset + 6, 0..1);
                    }
                    vertex_offset += 6;
                }
            }
            // The large description lies over the whole bar: the heads and the bars under
            // them fade out as it fades in.
            self.draw_rollover_large_background(&mut pass);
        }
        if self.advancement_skin_vertex_count != 0
            && let Some(buffer) = self.advancement_skin_vertex_buffer.as_ref()
            && let Some(skin) = self.advancement_skin.as_ref()
        {
            pass.set_pipeline(&self.rollover_texture_pipeline);
            pass.set_vertex_buffer(0, buffer.slice(..));
            let mut vertex_offset = 0u32;
            let background_texture_skip = if self.advancement_discipline_only {
                7
            } else {
                0
            };
            let background_texture_count = if self.advancement_side_panes_both {
                14
            } else if self.advancement_character_only || self.advancement_discipline_only {
                7
            } else {
                20
            };
            for texture in skin
                .character_pane
                .iter()
                .chain(skin.discipline_pane.iter())
                .chain(skin.status_bar.iter())
                .skip(background_texture_skip)
                .take(background_texture_count)
            {
                pass.set_bind_group(0, &texture.bind_group, &[]);
                pass.draw(vertex_offset..vertex_offset + 6, 0..1);
                vertex_offset += 6;
            }
            for texture_key in &self.advancement_control_textures {
                let texture = match texture_key {
                    AdvancementControlTexture::AddStat => skin.add_stat.as_ref(),
                    AdvancementControlTexture::AddStatGrey => skin.add_stat_grey.as_ref(),
                    AdvancementControlTexture::AddStatDepressed => skin.add_stat_depressed.as_ref(),
                    AdvancementControlTexture::Learn => skin.learn.as_ref(),
                    AdvancementControlTexture::LearnGrey => skin.learn_grey.as_ref(),
                    AdvancementControlTexture::LearnDepressed => skin.learn_depressed.as_ref(),
                    AdvancementControlTexture::TabChecked => skin.tab_checked.as_ref(),
                    AdvancementControlTexture::TabUnchecked => skin.tab_unchecked.as_ref(),
                    AdvancementControlTexture::TabScrollLeftGrey => {
                        skin.tab_scroll_left_grey.as_ref()
                    }
                    AdvancementControlTexture::TabScrollRightGrey => {
                        skin.tab_scroll_right_grey.as_ref()
                    }
                    AdvancementControlTexture::DisciplineScrollUpGrey => {
                        skin.discipline_scroll_up_grey.as_ref()
                    }
                    AdvancementControlTexture::DisciplineScrollDownGrey => {
                        skin.discipline_scroll_down_grey.as_ref()
                    }
                    AdvancementControlTexture::TabScrollLeftDepressed => {
                        skin.tab_scroll_left_depressed.as_ref()
                    }
                    AdvancementControlTexture::TabScrollRightDepressed => {
                        skin.tab_scroll_right_depressed.as_ref()
                    }
                    AdvancementControlTexture::DisciplineScrollUpDepressed => {
                        skin.discipline_scroll_up_depressed.as_ref()
                    }
                    AdvancementControlTexture::DisciplineScrollDownDepressed => {
                        skin.discipline_scroll_down_depressed.as_ref()
                    }
                    AdvancementControlTexture::ResetDepressed => skin.reset_depressed.as_ref(),
                    AdvancementControlTexture::OkDepressed => skin.ok_depressed.as_ref(),
                    AdvancementControlTexture::DisciplineLevel(index) => {
                        skin.discipline_levels.get(*index)
                    }
                    AdvancementControlTexture::ElementalSoakSlice(element, index) => skin
                        .elemental_soak_slices
                        .get(*element)
                        .and_then(|family| family.get(*index)),
                    AdvancementControlTexture::DamageIcon(index) => skin.damage_icons.get(*index),
                    AdvancementControlTexture::ProgressBar(index) => skin.progress_bars.get(*index),
                    AdvancementControlTexture::ResourceLabel(index) => {
                        skin.resource_labels.get(*index)
                    }
                    AdvancementControlTexture::ClanIcon(name) => skin
                        .clan_icons
                        .iter()
                        .find(|(candidate, _)| candidate.eq_ignore_ascii_case(name))
                        .map(|(_, texture)| texture),
                    AdvancementControlTexture::DisciplineIcon(name) => skin
                        .discipline_icons
                        .iter()
                        .find(|(candidate, _)| candidate.eq_ignore_ascii_case(name))
                        .map(|(_, texture)| texture),
                    AdvancementControlTexture::DisciplineRolloverIcon(name) => skin
                        .discipline_rollover_icons
                        .iter()
                        .find(|(candidate, _)| candidate.eq_ignore_ascii_case(name))
                        .map(|(_, texture)| texture),
                    AdvancementControlTexture::GroupIcon(name) => skin
                        .group_icons
                        .iter()
                        .find(|(candidate, _)| candidate.eq_ignore_ascii_case(name))
                        .map(|(_, texture)| texture),
                };
                if let Some(texture) = texture {
                    pass.set_bind_group(0, &texture.bind_group, &[]);
                    pass.draw(vertex_offset..vertex_offset + 6, 0..1);
                }
                vertex_offset += 6;
            }
        }
        if self.conversation_vertex_count != 0
            && let Some(buffer) = self.conversation_vertex_buffer.as_ref()
            && let Some(skin) = self.conversation_skin.as_ref()
        {
            pass.set_pipeline(&self.rollover_texture_pipeline);
            pass.set_vertex_buffer(0, buffer.slice(..));
            let mut vertex_offset = 0u32;
            for texture in &skin.pane {
                pass.set_bind_group(0, &texture.bind_group, &[]);
                pass.draw(vertex_offset..vertex_offset + 6, 0..1);
                vertex_offset += 6;
            }
        }
        self.draw_touch(&mut pass);
        // The menu opened by Escape lies over the status bar, under the console text.
        self.draw_escape_menu(&mut pass);
        // A book or letter lies over everything, so its art goes between the rest of the UI's
        // text and its own.
        let panels_start = self.panels.text_start().unwrap_or(self.vertex_count);
        let read_text_start = self.read_text.text_start.unwrap_or(panels_start);
        self.draw_glyph_vertices(&mut pass, 0..read_text_start);
        self.draw_read_text_art(&mut pass);
        self.draw_glyph_vertices(&mut pass, read_text_start..panels_start);
        self.draw_panels(&mut pass);
        // The held item is the pointer: it goes over everything.
        if let Some(name) = self.inventory_held_icon.as_ref()
            && self.inventory_skin_vertex_count >= 6
            && let Some(buffer) = self.inventory_skin_vertex_buffer.as_ref()
            && let Some((_, texture)) = self
                .inventory_skin
                .as_ref()
                .and_then(|skin| skin.icons.iter().find(|(candidate, _)| candidate == name))
        {
            let start = self.inventory_skin_vertex_count - 6;
            pass.set_pipeline(&self.rollover_texture_pipeline);
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.set_bind_group(0, &texture.bind_group, &[]);
            pass.draw(start..start + 6, 0..1);
        }
    }
}

/// Creates the glyph atlas texture, sized for `atlas`, and its bind group.
fn upload_glyph_atlas(
    device: &wgpu::Device,
    atlas: &GlyphAtlas,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
) -> RolloverGpuTexture {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("ReRedemption glyph atlas"),
        size: wgpu::Extent3d {
            width: atlas.width,
            height: atlas.height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("ReRedemption glyph atlas"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    });
    RolloverGpuTexture {
        _texture: texture,
        bind_group,
    }
}

/// Copies the atlas texels into its texture.
fn write_glyph_atlas(queue: &crate::FrameQueue, target: &RolloverGpuTexture, atlas: &GlyphAtlas) {
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &target._texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &atlas.texels,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(atlas.width),
            rows_per_image: Some(atlas.height),
        },
        wgpu::Extent3d {
            width: atlas.width,
            height: atlas.height,
            depth_or_array_layers: 1,
        },
    );
}
