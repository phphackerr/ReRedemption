//! WGSL shaders for the UI overlay.

pub(crate) const CONSOLE_SHADER: &str = include_str!("../../shaders/ui_color.wgsl");

pub(crate) const ROLLOVER_TEXTURE_SHADER: &str = include_str!("../../shaders/ui_textured.wgsl");

/// The plain-colour and text shader for a target of `surface_format`; it needs to know whether
/// the target decodes sRGB before blending.
pub(crate) fn console_shader_source(surface_format: wgpu::TextureFormat) -> String {
    format!(
        "const SRGB_TARGET: bool = {};\n{CONSOLE_SHADER}",
        surface_format.is_srgb()
    )
}
