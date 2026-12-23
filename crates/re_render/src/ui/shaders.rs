//! WGSL shaders for the UI overlay.

pub(crate) const CONSOLE_SHADER: &str = include_str!("../../shaders/ui_color.wgsl");

pub(crate) const ROLLOVER_TEXTURE_SHADER: &str = include_str!("../../shaders/ui_textured.wgsl");

/// `shader` for a target of `surface_format`. Colours are kept, and best mixed, as they are
/// stored; `shown_color` decodes them for a target that decodes sRGB before blending.
pub(crate) fn ui_shader_source(shader: &str, surface_format: wgpu::TextureFormat) -> String {
    let shown_color = if surface_format.is_srgb() {
        "fn shown_color(value: vec3<f32>) -> vec3<f32> {
    let low = value / 12.92;
    let high = pow((value + vec3<f32>(0.055)) / 1.055, vec3<f32>(2.4));
    return select(high, low, value <= vec3<f32>(0.04045));
}"
    } else {
        "fn shown_color(value: vec3<f32>) -> vec3<f32> { return value; }"
    };
    format!("{shown_color}\n{shader}")
}
