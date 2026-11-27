struct Globals {
    view_proj: mat4x4<f32>,
    camera_right: vec4<f32>,
    camera_up: vec4<f32>,
    camera_position: vec4<f32>,
};

@group(0) @binding(0)
var<uniform> globals: Globals;

@group(1) @binding(0)
var particle_texture: texture_2d<f32>;

@group(1) @binding(1)
var linear_sampler: sampler;

struct ParticleVertexIn {
    @location(0) center: vec3<f32>,
    @location(1) size: f32,
    @location(2) corner: vec2<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) color: vec4<f32>,
    @location(5) payload: vec4<u32>,
    @location(6) beam_direction: vec4<f32>,
    @location(7) beam_origin: vec4<f32>,
};

struct VertexOut {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) @interpolate(flat) geometry_mode: u32,
};

fn srgb_channel_to_linear(channel: f32) -> f32 {
    let c = clamp(channel, 0.0, 1.0);
    if (c <= 0.04045) {
        return c / 12.92;
    }
    return pow((c + 0.055) / 1.055, 2.4);
}

fn linear_channel_to_srgb(channel: f32) -> f32 {
    let c = clamp(channel, 0.0, 1.0);
    if (c <= 0.0031308) {
        return c * 12.92;
    }
    return 1.055 * pow(c, 1.0 / 2.4) - 0.055;
}

fn srgb_to_linear(color: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        srgb_channel_to_linear(color.r),
        srgb_channel_to_linear(color.g),
        srgb_channel_to_linear(color.b),
    );
}

fn linear_to_srgb(color: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        linear_channel_to_srgb(color.r),
        linear_channel_to_srgb(color.g),
        linear_channel_to_srgb(color.b),
    );
}

@vertex
fn vs_particle(input: ParticleVertexIn) -> VertexOut {
    let world_offset =
        globals.camera_right.xyz * input.corner.x * input.size +
        globals.camera_up.xyz * input.corner.y * input.size;
    var world_position = input.center + world_offset;
    if (input.payload.w == 1u) {
        world_position = input.center;
    } else if (input.payload.w == 2u) {
        world_position = input.center + globals.camera_right.xyz * input.corner.x * input.size;
    } else if (input.payload.w == 3u) {
        let beam_direction = normalize(input.beam_direction.xyz);
        let to_camera = globals.camera_position.xyz - input.beam_origin.xyz;
        var beam_side = cross(beam_direction, to_camera);
        if (dot(beam_side, beam_side) < 0.000001) {
            beam_side = cross(beam_direction, globals.camera_up.xyz);
        }
        if (dot(beam_side, beam_side) < 0.000001) {
            beam_side = globals.camera_right.xyz;
        } else {
            beam_side = normalize(beam_side);
        }
        let twist = input.beam_origin.w;
        let twisted_side =
            beam_side * cos(twist) + cross(beam_direction, beam_side) * sin(twist);
        world_position = input.center +
            twisted_side * (input.corner.y + input.corner.x * input.size);
    }
    var out: VertexOut;
    out.clip_position = globals.view_proj * vec4<f32>(world_position, 1.0);
    out.uv = input.uv;
    out.color = input.color;
    out.geometry_mode = input.payload.w;
    return out;
}

fn particle_sample_uv(input: VertexOut) -> vec2<f32> {
    if (input.geometry_mode == 3u) {
        let texture_size = textureDimensions(particle_texture);
        return vec2<f32>(input.uv.x / max(f32(texture_size.x), 1.0), input.uv.y);
    }
    return input.uv;
}

@fragment
fn fs_particle(input: VertexOut) -> @location(0) vec4<f32> {
    let texel = textureSample(particle_texture, linear_sampler, particle_sample_uv(input));
    let texture_srgb = linear_to_srgb(texel.rgb);
    let modulated_srgb = texture_srgb * input.color.rgb;
    return vec4<f32>(modulated_srgb, texel.a * input.color.a);
}

@fragment
fn fs_particle_additive_framebuffer(input: VertexOut) -> @location(0) vec4<f32> {
    let texel = textureSample(particle_texture, linear_sampler, particle_sample_uv(input));
    let texture_srgb = linear_to_srgb(texel.rgb);
    let modulated_srgb = texture_srgb * input.color.rgb;
    return vec4<f32>(modulated_srgb, texel.a * input.color.a);
}
