// Plain-colour UI shapes and text. Text reads its glyphs' coverage from the glyph atlas;
// shapes pass texture coordinates below zero and keep their colour as it is.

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

fn decode_srgb(value: vec3<f32>) -> vec3<f32> {
    let low = value / 12.92;
    let high = pow((value + vec3<f32>(0.055)) / 1.055, vec3<f32>(2.4));
    return select(high, low, value <= vec3<f32>(0.04045));
}

@fragment
fn fs_main(input: VertexOut) -> @location(0) vec4<f32> {
    let coverage = textureSample(glyph_atlas, glyph_sampler, max(input.uv, vec2<f32>(0.0))).r;
    let is_shape = input.uv.x < 0.0;
    if (is_shape) {
        return input.color;
    }
    // Text colours and glyph coverage are meant to mix with what is under them as stored. An
    // sRGB target mixes decoded values, which lifts a glyph's soft edge towards full strength
    // and makes the letters look heavy and jagged, so both are decoded here.
    var rgb = input.color.rgb;
    var alpha = coverage;
    if (SRGB_TARGET) {
        rgb = decode_srgb(rgb);
        alpha = decode_srgb(vec3<f32>(coverage)).x;
    }
    return vec4<f32>(rgb, input.color.a * alpha);
}
