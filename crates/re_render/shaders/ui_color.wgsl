// Plain-colour UI shapes and text. Text reads its glyphs' coverage from the glyph atlas;
// shapes pass texture coordinates below zero.

@group(0) @binding(0)
var glyph_atlas: texture_2d<f32>;
@group(0) @binding(1)
var glyph_sampler: sampler;

struct VertexIn {
    @location(0) position: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) uv: vec2<f32>,
};

struct VertexOut {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) uv: vec2<f32>,
};

@vertex
fn vs_main(input: VertexIn) -> VertexOut {
    var out: VertexOut;
    out.clip_position = vec4<f32>(input.position, 0.0, 1.0);
    out.color = input.color;
    out.uv = input.uv;
    return out;
}

@fragment
fn fs_main(input: VertexOut) -> @location(0) vec4<f32> {
    let coverage = textureSample(glyph_atlas, glyph_sampler, max(input.uv, vec2<f32>(0.0))).r;
    let is_shape = input.uv.x < 0.0;
    let rgb = shown_color(input.color.rgb);
    if (is_shape) {
        return vec4<f32>(rgb, input.color.a);
    }
    // An sRGB target mixes decoded values, which lifts a glyph's soft edge towards full
    // strength and makes the letters look heavy and jagged, so the coverage is decoded too.
    return vec4<f32>(rgb, input.color.a * shown_color(vec3<f32>(coverage)).x);
}
