//! Scene bounds and the free/scripted debug camera.

use crate::*;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SceneBounds {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

impl SceneBounds {
    pub fn from_upload(upload: &crate::RenderSceneUpload) -> Option<Self> {
        let mut out = SceneBoundsAccumulator::default();
        if let Some(world) = &upload.world {
            for vertex in &world.vertices {
                out.include(vertex.position);
            }
        }
        for drawable in &upload.drawables {
            for vertex in &drawable.vertices {
                out.include(vertex.position);
            }
        }
        out.finish()
    }

    pub fn center(&self) -> [f32; 3] {
        [
            (self.min[0] + self.max[0]) * 0.5,
            (self.min[1] + self.max[1]) * 0.5,
            (self.min[2] + self.max[2]) * 0.5,
        ]
    }
}

/// The half of the screen the world is drawn in while a side pane covers the other half.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameraViewHalf {
    Left,
    Right,
}

impl CameraViewHalf {
    /// The view's pixel columns on a screen `width` pixels wide: `(x, width)`.
    pub fn columns(self, width: u32) -> (u32, u32) {
        let half = width / 2;
        match self {
            Self::Left => (0, half),
            Self::Right => (half, width - half),
        }
    }

    /// The other half's pixel columns: the one the pane covers.
    pub fn covered_columns(self, width: u32) -> (u32, u32) {
        match self {
            Self::Left => Self::Right.columns(width),
            Self::Right => Self::Left.columns(width),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SceneDebugCamera {
    pub target: [f32; 3],
    pub up_direction: Option<[f32; 3]>,
    pub yaw_radians: f32,
    pub pitch_radians: f32,
    pub distance: f32,
    pub min_distance: f32,
    pub max_distance: f32,
    pub move_speed: f32,
    /// Set while a side pane covers half of the screen: the world is drawn in the other half
    /// only, seen across half the field of view.
    pub view_half: Option<CameraViewHalf>,
}

impl SceneDebugCamera {
    pub fn from_bounds(bounds: Option<SceneBounds>) -> Self {
        let Some(bounds) = bounds else {
            return Self {
                target: [0.0, 0.0, 0.0],
                up_direction: None,
                yaw_radians: -2.22,
                pitch_radians: 0.5,
                distance: 100.0,
                min_distance: 1.0,
                max_distance: 10_000.0,
                move_speed: 25.0,
                view_half: None,
            };
        };
        let min = glam::Vec3::from_array(bounds.min);
        let max = glam::Vec3::from_array(bounds.max);
        let center = (min + max) * 0.5;
        let extent = (max - min).abs().max(glam::Vec3::splat(1.0));
        let half_ground_diagonal = glam::Vec2::new(extent.x, extent.y).length() * 0.5;
        let half_height = extent.z * 0.5;
        let radius = half_ground_diagonal.max(half_height).max(1.0);
        let distance = radius * 3.2;

        Self {
            target: (center + glam::Vec3::new(0.0, 0.0, half_height * 0.12)).to_array(),
            up_direction: None,
            yaw_radians: -2.22,
            pitch_radians: 0.5,
            distance,
            min_distance: (radius * 0.05).max(0.25),
            max_distance: (radius * 40.0).max(distance),
            move_speed: (radius * 0.28).max(12.0),
            view_half: None,
        }
    }

    pub fn from_scene_start(start: SceneCameraStartUpload, bounds: Option<SceneBounds>) -> Self {
        let eye = glam::Vec3::from_array(start.position);
        if !eye.is_finite() {
            return Self::from_bounds(bounds);
        }

        let bounds_radius = bounds.map(scene_bounds_radius).unwrap_or(1.0);
        let distance = (bounds_radius * 0.06).clamp(80.0, 260.0);
        let forward = glam::Vec3::from_array(start.forward)
            .try_normalize()
            .unwrap_or_else(|| {
                bounds
                    .map(|bounds| {
                        (glam::Vec3::from_array(bounds.center()) - eye)
                            .try_normalize()
                            .unwrap_or(glam::Vec3::Y)
                    })
                    .unwrap_or(glam::Vec3::Y)
            });
        let target = eye + forward * distance;
        let offset = eye - target;
        let horizontal = glam::Vec2::new(offset.x, offset.y).length().max(0.0001);
        let yaw = offset.y.atan2(offset.x);
        let pitch = offset.z.atan2(horizontal).clamp(-1.25, 1.25);

        Self {
            target: target.to_array(),
            up_direction: None,
            yaw_radians: yaw,
            pitch_radians: pitch,
            distance,
            min_distance: 0.25,
            max_distance: (bounds_radius * 40.0).max(distance * 4.0),
            move_speed: (bounds_radius * 0.035).clamp(18.0, 120.0),
            view_half: None,
        }
    }

    pub fn view_projection_matrix(&self, width: u32, height: u32) -> [[f32; 4]; 4] {
        self.view_projection_matrix_with_far(width, height, None)
    }

    pub fn view_projection_matrix_with_far(
        &self,
        width: u32,
        height: u32,
        far_clip: Option<f32>,
    ) -> [[f32; 4]; 4] {
        let aspect = width.max(1) as f32 / height.max(1) as f32;
        let near = (self.distance * 0.0008).clamp(0.05, 10.0);
        let default_far = (self.max_distance + self.distance * 2.0).max(near + 1.0);
        let far = far_clip
            .filter(|value| value.is_finite() && *value > near + 1.0)
            .map_or(default_far, |value| default_far.max(value));
        let target = glam::Vec3::from_array(self.target);
        let eye = self.eye_position_vec3();
        let up = self
            .up_direction
            .and_then(|up| glam::Vec3::from_array(up).try_normalize())
            .unwrap_or(glam::Vec3::Z);
        let view = glam::camera::rh::view::look_at_mat4(eye, target, up);
        let projection = self.projection(aspect, near, far);

        (projection * view).to_cols_array_2d()
    }

    pub fn sky_view_projection_matrix(&self, width: u32, height: u32) -> [[f32; 4]; 4] {
        let aspect = width.max(1) as f32 / height.max(1) as f32;
        let forward = self.forward_vector();
        let up = self
            .up_direction
            .and_then(|up| glam::Vec3::from_array(up).try_normalize())
            .unwrap_or(glam::Vec3::Z);
        let view = glam::camera::rh::view::look_at_mat4(glam::Vec3::ZERO, forward, up);
        let projection = self.projection(aspect, 0.05, 1_000_000.0);

        (projection * view).to_cols_array_2d()
    }

    /// The projection onto a screen `aspect` wide per unit of height. With a pane over half of
    /// the screen the world is seen across half the field of view in the other half: that
    /// half's view, squeezed into it.
    fn projection(&self, aspect: f32, near: f32, far: f32) -> glam::Mat4 {
        let Some(half) = self.view_half else {
            return perspective_rh_zero_to_one(vertical_fov_for_aspect(aspect), aspect, near, far);
        };
        let half_aspect = aspect * 0.5;
        let projection = perspective_rh_zero_to_one(
            vertical_fov_for_view(
                half_aspect,
                CAMERA_HORIZONTAL_FOV_DEGREES * 0.5,
                CAMERA_FRAME_ASPECT * 0.5,
            ),
            half_aspect,
            near,
            far,
        );
        let offset = match half {
            CameraViewHalf::Left => -0.5,
            CameraViewHalf::Right => 0.5,
        };
        glam::Mat4::from_cols(
            glam::Vec4::new(0.5, 0.0, 0.0, 0.0),
            glam::Vec4::Y,
            glam::Vec4::Z,
            glam::Vec4::new(offset, 0.0, 0.0, 1.0),
        ) * projection
    }

    pub fn billboard_axes(&self) -> ([f32; 3], [f32; 3]) {
        let forward = self.forward_vector();
        let up_hint = self
            .up_direction
            .and_then(|up| glam::Vec3::from_array(up).try_normalize())
            .unwrap_or(glam::Vec3::Z);
        let right = forward
            .cross(up_hint)
            .try_normalize()
            .unwrap_or(glam::Vec3::X);
        let up = right
            .cross(forward)
            .try_normalize()
            .unwrap_or(glam::Vec3::Z);
        (right.to_array(), up.to_array())
    }

    pub fn eye_position(&self) -> [f32; 3] {
        self.eye_position_vec3().to_array()
    }

    pub fn forward_direction(&self) -> [f32; 3] {
        self.forward_vector().to_array()
    }

    pub fn orbit_pixels(&mut self, delta_x: f32, delta_y: f32) {
        self.up_direction = None;
        self.yaw_radians -= delta_x * 0.006;
        self.pitch_radians = (self.pitch_radians + delta_y * 0.006).clamp(-1.25, 1.25);
    }

    pub fn look_pixels(&mut self, delta_x: f32, delta_y: f32) {
        let eye = glam::Vec3::from_array(self.target) + self.eye_offset();
        self.up_direction = None;
        self.orbit_pixels(delta_x, delta_y);
        self.target = (eye - self.eye_offset()).to_array();
    }

    pub fn zoom_lines(&mut self, lines: f32) {
        let scale = (1.0 - lines * 0.07).clamp(0.35, 3.0);
        self.distance = (self.distance * scale).clamp(self.min_distance, self.max_distance);
    }

    pub fn move_local(&mut self, right_units: f32, forward_units: f32, up_units: f32) {
        let forward = self.forward_vector();
        let ground_forward = glam::Vec3::new(forward.x, forward.y, 0.0)
            .try_normalize()
            .unwrap_or(glam::Vec3::Y);
        let right = ground_forward
            .cross(glam::Vec3::Z)
            .try_normalize()
            .unwrap_or(glam::Vec3::X);
        let target = glam::Vec3::from_array(self.target)
            + right * right_units
            + ground_forward * forward_units
            + glam::Vec3::Z * up_units;
        self.target = target.to_array();
    }

    pub fn eye_offset(&self) -> glam::Vec3 {
        let pitch_cos = self.pitch_radians.cos();
        glam::Vec3::new(
            self.yaw_radians.cos() * pitch_cos,
            self.yaw_radians.sin() * pitch_cos,
            self.pitch_radians.sin(),
        ) * self.distance.max(0.001)
    }

    pub fn eye_position_vec3(&self) -> glam::Vec3 {
        glam::Vec3::from_array(self.target) + self.eye_offset()
    }

    pub fn forward_vector(&self) -> glam::Vec3 {
        (-self.eye_offset())
            .try_normalize()
            .unwrap_or(-glam::Vec3::Y)
    }
}

fn scene_bounds_radius(bounds: SceneBounds) -> f32 {
    let min = glam::Vec3::from_array(bounds.min);
    let max = glam::Vec3::from_array(bounds.max);
    let extent = (max - min).abs().max(glam::Vec3::splat(1.0));
    let half_ground_diagonal = glam::Vec2::new(extent.x, extent.y).length() * 0.5;
    let half_height = extent.z * 0.5;
    half_ground_diagonal.max(half_height).max(1.0)
}

#[derive(Debug, Default)]
struct SceneBoundsAccumulator {
    min: [f32; 3],
    max: [f32; 3],
    initialized: bool,
}

impl SceneBoundsAccumulator {
    fn include(&mut self, position: [f32; 3]) {
        if !position.iter().all(|value| value.is_finite()) {
            return;
        }
        if !self.initialized {
            self.min = position;
            self.max = position;
            self.initialized = true;
            return;
        }
        for (index, value) in position.into_iter().enumerate() {
            self.min[index] = self.min[index].min(value);
            self.max[index] = self.max[index].max(value);
        }
    }

    fn finish(self) -> Option<SceneBounds> {
        self.initialized.then_some(SceneBounds {
            min: self.min,
            max: self.max,
        })
    }
}

/// The camera's field of view across the width of the screen's 4:3 frame, the frame the
/// interface is laid out in. A window wider than 4:3 keeps the frame's full height of view and
/// shows more to the sides; a narrower one keeps the frame's width and shows more above and
/// below.
pub const CAMERA_HORIZONTAL_FOV_DEGREES: f32 = 80.0;

/// The shape of the screen frame the field of view is measured across.
const CAMERA_FRAME_ASPECT: f32 = 4.0 / 3.0;

/// Vertical field of view, in radians, for a view `aspect_ratio` wide per unit of height: the
/// height of view of the 4:3 frame that fits the view, seen [`CAMERA_HORIZONTAL_FOV_DEGREES`]
/// across.
pub fn vertical_fov_for_aspect(aspect_ratio: f32) -> f32 {
    vertical_fov_for_view(
        aspect_ratio,
        CAMERA_HORIZONTAL_FOV_DEGREES,
        CAMERA_FRAME_ASPECT,
    )
}

/// Vertical field of view, in radians, for a view `aspect_ratio` wide per unit of height that
/// sees `horizontal_fov_degrees` across a frame `frame_aspect` wide per unit of height.
fn vertical_fov_for_view(aspect_ratio: f32, horizontal_fov_degrees: f32, frame_aspect: f32) -> f32 {
    let aspect_ratio = if aspect_ratio.is_finite() && aspect_ratio > 0.0 {
        aspect_ratio
    } else {
        1.0
    };
    let frame_aspect = aspect_ratio.min(frame_aspect);
    let half_horizontal = (horizontal_fov_degrees * 0.5).to_radians();
    2.0 * (half_horizontal.tan() / frame_aspect).atan()
}

/// Right-handed perspective projection with a `[0, 1]` depth range and +Y up,
/// matching wgpu's clip space.
pub(crate) fn perspective_rh_zero_to_one(
    vertical_fov: f32,
    aspect_ratio: f32,
    z_near: f32,
    z_far: f32,
) -> glam::Mat4 {
    let (sin_fov, cos_fov) = (0.5 * vertical_fov).sin_cos();
    let h = cos_fov / sin_fov;
    let w = h / aspect_ratio;
    let r = z_far / (z_near - z_far);
    glam::Mat4::from_cols(
        glam::Vec4::new(w, 0.0, 0.0, 0.0),
        glam::Vec4::new(0.0, h, 0.0, 0.0),
        glam::Vec4::new(0.0, 0.0, r, -1.0),
        glam::Vec4::new(0.0, 0.0, r * z_near, 0.0),
    )
}
