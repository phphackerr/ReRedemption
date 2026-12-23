//! Mirrors and polished floors. The scene is drawn mirrored in the surface first; the surface
//! itself goes over that picture, letting through as much of it as it is see-through, and the
//! rest of the scene follows around it.

use super::*;

/// The scene as seen in a mirror this frame.
#[derive(Debug, Clone)]
pub struct MirrorView {
    pub(crate) view_proj: [[f32; 4]; 4],
    pub(crate) frustum: Option<SceneFrustum>,
    /// The pixel rectangle the surfaces cover.
    pub(crate) scissor: [u32; 4],
    pub(crate) reflection: glam::Mat4,
}

#[derive(Debug)]
pub(crate) struct SceneMirror {
    pub(crate) globals_buffer: wgpu::Buffer,
    pub(crate) globals_bind_group: wgpu::BindGroup,
    pub(crate) view: Option<MirrorView>,
    /// The draws of the reflecting surfaces that are in sight.
    pub(crate) surfaces_in_sight: BTreeSet<usize>,
}

/// Mirrors points in the plane `normal . p = distance`.
pub(crate) fn plane_reflection(normal: glam::Vec3, distance: f32) -> glam::Mat4 {
    let n = normal;
    glam::Mat4::from_cols(
        (glam::Vec3::X - 2.0 * n.x * n).extend(0.0),
        (glam::Vec3::Y - 2.0 * n.y * n).extend(0.0),
        (glam::Vec3::Z - 2.0 * n.z * n).extend(0.0),
        (2.0 * distance * n).extend(1.0),
    )
}

/// `matrix` with its near plane laid into the plane `normal . p = distance`, so that nothing
/// behind it is drawn.
pub(crate) fn clip_behind_plane(
    matrix: glam::Mat4,
    normal: glam::Vec3,
    distance: f32,
) -> glam::Mat4 {
    let plane = normal.extend(-distance);
    let inverse = matrix.inverse();
    let in_clip_space = inverse.transpose() * plane;
    let far_corner =
        inverse * glam::Vec4::new(in_clip_space.x.signum(), in_clip_space.y.signum(), 1.0, 1.0);
    let depth = plane / plane.dot(far_corner);
    if !depth.is_finite() {
        return matrix;
    }
    let mut rows = matrix.transpose();
    rows.z_axis = depth;
    rows.transpose()
}

impl SceneMirror {
    pub(crate) fn new(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
        globals: &SceneGlobalsUniform,
    ) -> Self {
        let globals_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("ReRedemption mirror globals"),
            contents: bytemuck::bytes_of(globals),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let globals_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ReRedemption mirror globals bind group"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: globals_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        });
        Self {
            globals_buffer,
            globals_bind_group,
            view: None,
            surfaces_in_sight: BTreeSet::new(),
        }
    }
}

impl SceneRenderPipeline {
    /// What this frame shows in a mirror, if anything.
    pub fn mirror_view(&self) -> Option<&MirrorView> {
        self.mirror.view.as_ref()
    }

    /// Finds the reflecting surfaces in sight and how the scene looks in them.
    pub(crate) fn update_mirror(
        &mut self,
        queue: &crate::FrameQueue,
        globals: &SceneGlobalsUniform,
        width: u32,
        height: u32,
    ) {
        self.mirror.view = None;
        self.mirror.surfaces_in_sight.clear();
        let blueprint = &self.resources.blueprint;
        if blueprint.reflective_surfaces.is_empty() {
            return;
        }
        let [x, y, z, _] = globals.camera_position_gamma;
        let eye = glam::Vec3::new(x, y, z);
        let sectors =
            portal_visible_sector_set(&blueprint.sector_topology, [x, y, z], globals.view_proj);
        let view_projection = glam::Mat4::from_cols_array_2d(&globals.view_proj);
        let mut covered: Option<PortalScreenRect> = None;
        let mut plane = None;
        for surface in &blueprint.reflective_surfaces {
            let normal = glam::Vec3::from_array(surface.normal);
            if (!sectors.is_empty() && !sectors.contains(&surface.sector_index))
                || normal.dot(eye) <= surface.distance
            {
                continue;
            }
            for &[a, b, c] in &surface.triangles {
                let Some(rect) =
                    portal_screen_rect([a, b, c, c], view_projection, PortalScreenRect::FULL)
                else {
                    continue;
                };
                covered = Some(covered.map_or(rect, |covered| PortalScreenRect {
                    min: covered.min.min(rect.min),
                    max: covered.max.max(rect.max),
                }));
                // Surfaces in sight together lie in one plane in all levels.
                plane = Some((normal, surface.distance));
                self.mirror.surfaces_in_sight.insert(surface.draw_index);
            }
        }
        let (Some(covered), Some((normal, distance))) = (covered, plane) else {
            return;
        };
        if !blueprint.visual.reflections {
            return;
        }
        let across = |ndc: f32| (ndc + 1.0) * 0.5 * width as f32;
        let down = |ndc: f32| (1.0 - ndc) * 0.5 * height as f32;
        let mut left = across(covered.min.x).floor().max(0.0) as u32;
        let mut right = (across(covered.max.x).ceil() as u32).min(width);
        let mut top = down(covered.max.y).floor().max(0.0) as u32;
        let mut bottom = (down(covered.min.y).ceil() as u32).min(height);
        if let Some(([x, y, columns, rows], _, _)) = self.view_rect {
            left = left.max(x);
            right = right.min(x + columns);
            top = top.max(y);
            bottom = bottom.min(y + rows);
        }
        if left >= right || top >= bottom {
            return;
        }

        let reflection = plane_reflection(normal, distance);
        let mirrored = clip_behind_plane(view_projection * reflection, normal, distance);
        let turn = glam::Mat4::from_mat3(glam::Mat3::from_mat4(reflection));
        let sky = glam::Mat4::from_cols_array_2d(&globals.sky_view_proj) * turn;
        let position = reflection.transform_point3(eye);
        let [x, y, z, _] = globals.camera_forward;
        let forward = reflection.transform_vector3(glam::Vec3::new(x, y, z));
        let mut mirror_globals = *globals;
        mirror_globals.view_proj = mirrored.to_cols_array_2d();
        mirror_globals.sky_view_proj = sky.to_cols_array_2d();
        mirror_globals.camera_position_gamma[..3].copy_from_slice(&position.to_array());
        mirror_globals.camera_forward[..3].copy_from_slice(&forward.to_array());
        // A mirror turns faces round.
        mirror_globals.camera_forward[3] = 1.0;
        queue.write_buffer(
            &self.mirror.globals_buffer,
            0,
            bytemuck::bytes_of(&mirror_globals),
        );
        self.mirror.view = Some(MirrorView {
            view_proj: mirror_globals.view_proj,
            frustum: SceneFrustum::from_view_projection(mirror_globals.view_proj),
            scissor: [left, top, right - left, bottom - top],
            reflection,
        });
    }

    /// Draws the scene as the mirror shows it, `particles` with it. Says whether there was
    /// anything to draw.
    pub(crate) fn encode_mirror_pass(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        target: &SceneTarget,
        clear_color: wgpu::Color,
        particles: Option<&crate::ParticleRenderPipeline>,
    ) -> bool {
        let Some(mirror) = &self.mirror.view else {
            return false;
        };
        let mut pass = target.begin_pass(
            encoder,
            "ReRedemption mirror pass",
            wgpu::LoadOp::Clear(clear_color),
            None,
        );
        let [x, y, columns, rows] = mirror.scissor;
        pass.set_scissor_rect(x, y, columns, rows);
        pass.set_bind_group(0, &self.mirror.globals_bind_group, &[]);
        self.encode_draw_items(&mut pass, mirror.frustum.as_ref(), |item| {
            !item.pipeline.is_reflective()
                && self.draw_item_is_in_frustum(item, mirror.frustum.as_ref())
        });
        if let Some(particles) = particles {
            particles.draw(&mut pass, true);
        }
        true
    }
}

/// What a scene is drawn into: several samples a pixel, which end up averaged in `resolved`.
///
/// A phone's graphics card draws a pass tile by tile in its own small memory, and every pass that
/// goes on with the picture of the one before costs carrying all the samples out and in again. So
/// all that can be is drawn in one pass, and that pass averages the samples as it ends.
#[derive(Debug, Clone)]
pub struct SceneTarget {
    /// None when a pixel has only one sample: then `resolved` is drawn into at once.
    pub multisampled: Option<wgpu::TextureView>,
    pub resolved: wgpu::TextureView,
    pub depth: wgpu::TextureView,
}

impl SceneTarget {
    /// Begins the pass after which only the averaged picture is needed.
    pub(crate) fn begin_last_pass<'a>(
        &self,
        encoder: &'a mut wgpu::CommandEncoder,
        label: &str,
        color_load: wgpu::LoadOp<wgpu::Color>,
    ) -> wgpu::RenderPass<'a> {
        self.begin_pass(encoder, label, color_load, Some(&self.resolved))
    }

    /// Ends the pass after which only the averaged picture is needed. OpenGL averages no more
    /// than the part of the picture that is drawn in just then, so all of it has to be.
    pub(crate) fn end_last_pass(&self, mut pass: wgpu::RenderPass<'_>) {
        let whole = self.resolved.texture().size();
        pass.set_scissor_rect(0, 0, whole.width, whole.height);
    }

    /// Begins a pass with a fresh depth buffer. Without `resolved` its samples are kept for the
    /// next pass.
    fn begin_pass<'a>(
        &self,
        encoder: &'a mut wgpu::CommandEncoder,
        label: &str,
        color_load: wgpu::LoadOp<wgpu::Color>,
        resolved: Option<&wgpu::TextureView>,
    ) -> wgpu::RenderPass<'a> {
        let (view, resolved) = match &self.multisampled {
            Some(multisampled) => (multisampled, resolved),
            None => (&self.resolved, None),
        };
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(label),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                resolve_target: resolved,
                ops: wgpu::Operations {
                    load: color_load,
                    store: match resolved {
                        Some(_) => wgpu::StoreOp::Discard,
                        None => wgpu::StoreOp::Store,
                    },
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mirror_shows_what_stands_before_it_and_nothing_behind() {
        let (normal, distance) = (glam::Vec3::Z, -8.0);
        let reflection = plane_reflection(normal, distance);
        let above = glam::Vec3::new(3.0, 5.0, 12.0);
        let below = reflection.transform_point3(above);
        assert!((below - glam::Vec3::new(3.0, 5.0, -28.0)).length() < 1.0e-4);

        let eye = glam::Vec3::new(0.0, -200.0, 100.0);
        let view = glam::camera::rh::view::look_at_mat4(eye, glam::Vec3::ZERO, glam::Vec3::Z);
        let projection = glam::camera::rh::proj::directx::perspective(1.0, 1.5, 0.5, 5000.0);
        let plain = projection * view * reflection;
        let clipped = clip_behind_plane(plain, normal, distance);
        let depth = |matrix: glam::Mat4, point: glam::Vec3| {
            let clip = matrix * point.extend(1.0);
            clip.z / clip.w
        };
        // The point lands where the eye sees its image, and within the depth range.
        let image = projection * view * below.extend(1.0);
        let seen = clipped * above.extend(1.0);
        assert!((image.truncate().truncate() - seen.truncate().truncate()).length() < 1.0e-2);
        assert!((0.0..=1.0).contains(&depth(clipped, above)));
        assert!(depth(clipped, glam::Vec3::new(0.0, 300.0, 40.0)) <= 1.0);
        // Nearer to the mirror is nearer to the eye in it.
        assert!(
            depth(clipped, glam::Vec3::new(0.0, 0.0, 10.0))
                < depth(clipped, glam::Vec3::new(0.0, 0.0, 90.0))
        );
        // Behind the mirror nothing shows.
        assert!(depth(clipped, glam::Vec3::new(0.0, 0.0, -20.0)) < 0.0);
    }
}
