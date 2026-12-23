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

    /// The bounds of the scene once `drawables` joined it.
    pub fn with_drawables<'a>(
        bounds: Option<Self>,
        drawables: impl IntoIterator<Item = &'a crate::ModelUploadDrawable>,
    ) -> Option<Self> {
        let mut out = SceneBoundsAccumulator::default();
        for corner in bounds.iter().flat_map(|bounds| [bounds.min, bounds.max]) {
            out.include(corner);
        }
        for vertex in drawables
            .into_iter()
            .flat_map(|drawable| &drawable.vertices)
        {
            out.include(vertex.position);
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
    /// Set while the status bar is up: the world is drawn above it, centred there.
    pub above_status_bar: bool,
    /// Field of view across the width of the screen's 4:3 frame, in degrees.
    pub horizontal_fov_degrees: f32,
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
                above_status_bar: false,
                horizontal_fov_degrees: CAMERA_HORIZONTAL_FOV_DEGREES,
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
            above_status_bar: false,
            horizontal_fov_degrees: CAMERA_HORIZONTAL_FOV_DEGREES,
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
            above_status_bar: false,
            horizontal_fov_degrees: CAMERA_HORIZONTAL_FOV_DEGREES,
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
        let near = near_plane_distance(width, height);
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
        let projection = self.projection(width, height, near, far);

        (projection * view).to_cols_array_2d()
    }

    pub fn sky_view_projection_matrix(&self, width: u32, height: u32) -> [[f32; 4]; 4] {
        let forward = self.forward_vector();
        let up = self
            .up_direction
            .and_then(|up| glam::Vec3::from_array(up).try_normalize())
            .unwrap_or(glam::Vec3::Z);
        let view = glam::camera::rh::view::look_at_mat4(glam::Vec3::ZERO, forward, up);
        let projection = self.projection(width, height, 0.05, 1_000_000.0);

        (projection * view).to_cols_array_2d()
    }

    /// The pixel rectangle `[x, y, width, height]` of a `width` by `height` screen the world is
    /// drawn in, when that is not the whole screen: the half a side pane leaves free, and above
    /// the status bar while it is up.
    pub fn view_rect(&self, width: u32, height: u32) -> Option<[u32; 4]> {
        if self.view_half.is_none() && !self.above_status_bar {
            return None;
        }
        let (x, columns) = self
            .view_half
            .map_or((0, width), |half| half.columns(width));
        let rows = if self.above_status_bar {
            (height as f32 * STATUS_BAR_VIEW_HEIGHT_FRACTION).round() as u32
        } else {
            height
        };
        Some([x, 0, columns, rows.min(height)])
    }

    /// The projection onto a `width` by `height` screen. The world is seen across the 4:3
    /// frame's width at the camera's field of view, centred in the part of the screen it
    /// is drawn in. With a pane over half of the screen it is seen across half the field of
    /// view in the other half; above the status bar its centre rises with the view's bottom,
    /// at the same scale.
    fn projection(&self, width: u32, height: u32, near: f32, far: f32) -> glam::Mat4 {
        let (width, height) = (width.max(1) as f32, height.max(1) as f32);
        let frame_width = width.min(height * CAMERA_FRAME_ASPECT);
        let fov_degrees = if self.horizontal_fov_degrees.is_finite()
            && self.horizontal_fov_degrees > 0.0
            && self.horizontal_fov_degrees < 180.0
        {
            self.horizontal_fov_degrees
        } else {
            CAMERA_HORIZONTAL_FOV_DEGREES
        };
        let (pixels_per_unit, center_x) = match self.view_half {
            None => (
                frame_width * 0.5 / (fov_degrees * 0.5).to_radians().tan(),
                width * 0.5,
            ),
            Some(half) => (
                frame_width * 0.25 / (fov_degrees * 0.25).to_radians().tan(),
                match half {
                    CameraViewHalf::Left => width * 0.25,
                    CameraViewHalf::Right => width * 0.75,
                },
            ),
        };
        let bottom = if self.above_status_bar {
            height * STATUS_BAR_VIEW_HEIGHT_FRACTION
        } else {
            height
        };
        let center_y = bottom * 0.5;
        let x_scale = 2.0 * pixels_per_unit / width;
        let y_scale = 2.0 * pixels_per_unit / height;
        let x_offset = 2.0 * center_x / width - 1.0;
        let y_offset = 1.0 - 2.0 * center_y / height;
        let r = far / (near - far);
        glam::Mat4::from_cols(
            glam::Vec4::new(x_scale, 0.0, 0.0, 0.0),
            glam::Vec4::new(0.0, y_scale, 0.0, 0.0),
            glam::Vec4::new(-x_offset, -y_offset, r, -1.0),
            glam::Vec4::new(0.0, 0.0, r * near, 0.0),
        )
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
/// Where a 4:3 screen begins to show the world.
const CAMERA_NEAR_DISTANCE: f32 = 10.0;

/// The part of the screen's height, from the top, the world is drawn in while the status bar
/// is up: 364 of the frame's 480 rows.
pub const STATUS_BAR_VIEW_HEIGHT_FRACTION: f32 = 364.0 / 480.0;

/// Vertical field of view, in radians, for a view `aspect_ratio` wide per unit of height: the
/// height of view of the 4:3 frame that fits the view, seen [`CAMERA_HORIZONTAL_FOV_DEGREES`]
/// across.
#[cfg(test)]
pub fn vertical_fov_for_aspect(aspect_ratio: f32) -> f32 {
    let aspect_ratio = if aspect_ratio.is_finite() && aspect_ratio > 0.0 {
        aspect_ratio
    } else {
        1.0
    };
    let frame_aspect = aspect_ratio.min(CAMERA_FRAME_ASPECT);
    let half_horizontal = (CAMERA_HORIZONTAL_FOV_DEGREES * 0.5).to_radians();
    2.0 * (half_horizontal.tan() / frame_aspect).atan()
}

/// How far from the eye the world begins to be seen. Things right in front of one another are
/// told apart the better the farther this is, and the camera keeps as far from walls. A screen
/// wider than 4:3 begins nearer, for a wall beside the camera not to be cut open at its edge.
fn near_plane_distance(width: u32, height: u32) -> f32 {
    let (width, height) = (width.max(1) as f32, height.max(1) as f32);
    CAMERA_NEAR_DISTANCE * (height * CAMERA_FRAME_ASPECT / width).min(1.0)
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Two layers of cloth a hair's breadth apart, seen from close up.
    #[test]
    fn layers_right_in_front_of_one_another_are_told_apart() {
        let camera = SceneDebugCamera {
            target: [100.0, 0.0, 0.0],
            yaw_radians: std::f32::consts::PI,
            pitch_radians: 0.0,
            distance: 100.0,
            ..SceneDebugCamera::from_bounds(None)
        };
        for (width, height) in [(640, 480), (1280, 720), (3440, 1440)] {
            let matrix = camera.view_projection_matrix(width, height);
            let matrix = glam::Mat4::from_cols_array_2d(&matrix);
            let depth = |x: f32| matrix.project_point3(glam::Vec3::new(x, 0.0, 0.0)).z;
            let apart = depth(87.815).to_bits() - depth(87.800).to_bits();
            assert!(apart > 100, "{width}x{height}: {apart}");
            assert!(depth(9.0 * 480.0 / 640.0) < 1.0);
        }
    }
}
