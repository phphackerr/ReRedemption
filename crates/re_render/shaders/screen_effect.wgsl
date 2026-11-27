struct ScreenEffectUniform {
    color: vec4<f32>,
};

@group(0) @binding(0)
var<uniform> effect: ScreenEffectUniform;

@vertex
fn vs_fullscreen(@builtin(vertex_index) vertex_index: u32) -> @builtin(position) vec4<f32> {
    let positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -3.0),
        vec2<f32>(-1.0, 1.0),
        vec2<f32>(3.0, 1.0),
    );
    return vec4<f32>(positions[vertex_index], 0.0, 1.0);
}

@fragment
fn fs_fullscreen() -> @location(0) vec4<f32> {
    return effect.color;
}
