const MAX_WORLD_DYNALIGHTS: u32 = 32u;
const WORLD_LIGHTBLOB_THRESHOLD: f32 = 50.0;
const WORLD_LIGHTBLOB_ATTENUATION_SCALE: f32 = 0.0025510204;

struct WorldDynamicLight {
    position_radius: vec4<f32>,
    color_intensity: vec4<f32>,
    params: vec4<f32>,
};

struct Globals {
    view_proj: mat4x4<f32>,
    sky_view_proj: mat4x4<f32>,
    camera_position_gamma: vec4<f32>,
    // w: 1 where the scene is seen in a mirror.
    camera_forward: vec4<f32>,
    fog_color_mode: vec4<f32>,
    fog_params: vec4<f32>,
    sky_bones: array<mat4x4<f32>, 8>,
    world_light_count_time: vec4<f32>,
    world_lights: array<WorldDynamicLight, 32>,
};

struct MaterialParams {
    base_uv_offset: vec2<f32>,
    model_light_scale: f32,
    _pad0: f32,
    lightblob_center_distance: vec4<f32>,
    lightblob_u_axis: vec4<f32>,
    lightblob_v_axis: vec4<f32>,
    lightblob_color_scale: vec4<f32>,
    // x: highlight of a thing under the cursor (0..1); yzw: colour added over its texture.
    model_rollover: vec4<f32>,
    // x: 1 where only the front of a model's faces is seen.
    faces: vec4<f32>,
};

struct ShellParams {
    alpha: f32,
    fully_lit: f32,
    _pad0: vec2<f32>,
};

@group(0) @binding(0)
var<uniform> globals: Globals;

@group(0) @binding(1)
var linear_sampler: sampler;

@group(1) @binding(0)
var base_texture: texture_2d<f32>;

@group(1) @binding(1)
var lightmap_texture: texture_2d<f32>;

@group(1) @binding(3)
var<uniform> material: MaterialParams;

@group(2) @binding(0)
var<uniform> shell: ShellParams;

struct WorldVertexIn {
    @location(0) position: vec3<f32>,
    @location(1) base_uv: vec2<f32>,
    @location(2) lightmap_uv: vec2<f32>,
    @location(3) source: vec4<u32>,
    // The polygon's plane, or all zero when it is seen from both sides.
    @location(4) facing_plane: vec4<f32>,
    @location(5) color: vec4<f32>,
};

struct ModelVertexIn {
    @location(0) position: vec3<f32>,
    @location(1) weight: f32,
    @location(2) normal: vec3<f32>,
    @location(3) bone_index: u32,
    @location(4) uv: vec2<f32>,
    @location(5) source: vec2<u32>,
    @location(6) color: vec4<f32>,
};

struct VertexOut {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) base_uv: vec2<f32>,
    @location(1) lightmap_uv: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) fog_distance: f32,
    @location(4) world_position: vec3<f32>,
    // The light whose blob is drawn.
    @location(5) @interpolate(flat) light_index: u32,
};

fn fog_amount(distance_to_camera: f32) -> f32 {
    if (globals.fog_params.z < 0.5) {
        return 0.0;
    }
    let mode = globals.fog_color_mode.w;
    if (mode < 1.5) {
        let start = globals.fog_params.x;
        let end = max(globals.fog_params.y, start + 0.0001);
        return clamp((distance_to_camera - start) / (end - start), 0.0, 1.0);
    }
    let density_distance = max(globals.fog_params.x, 0.0) * max(distance_to_camera, 0.0);
    if (mode < 2.5) {
        return clamp(1.0 - exp(-density_distance), 0.0, 1.0);
    }
    return clamp(1.0 - exp(-(density_distance * density_distance)), 0.0, 1.0);
}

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

fn apply_scene_visual(color: vec4<f32>, fog_distance: f32, apply_fog: bool) -> vec4<f32> {
    var rgb = clamp(color.rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    if (apply_fog) {
        rgb = mix(rgb, globals.fog_color_mode.rgb, fog_amount(fog_distance));
    }
    // Gamma is applied once to the finished frame, when the scene is presented.
    return vec4<f32>(rgb, color.a);
}

@vertex
fn vs_world(input: WorldVertexIn, @builtin(instance_index) instance: u32) -> VertexOut {
    var out: VertexOut;
    out.light_index = instance;
    out.clip_position = globals.view_proj * vec4<f32>(input.position, 1.0);
    let facing = input.facing_plane;
    if (any(facing != vec4<f32>(0.0))
        && dot(facing.xyz, globals.camera_position_gamma.xyz) <= facing.w) {
        // Seen from behind: the whole polygon shrinks to a point out of view.
        out.clip_position = vec4<f32>(0.0, 0.0, -1.0, 1.0);
    }
    out.base_uv = input.base_uv + material.base_uv_offset;
    out.lightmap_uv = clamp(input.lightmap_uv, vec2<f32>(0.0), vec2<f32>(1.0));
    out.color = input.color;
    out.fog_distance = max(
        dot(input.position - globals.camera_position_gamma.xyz, globals.camera_forward.xyz),
        0.0
    );
    out.world_position = input.position;
    return out;
}

@vertex
fn vs_model(input: ModelVertexIn) -> VertexOut {
    var out: VertexOut;
    out.clip_position = globals.view_proj * vec4<f32>(input.position, 1.0);
    out.base_uv = input.uv + material.base_uv_offset;
    out.lightmap_uv = vec2<f32>(0.5, 0.5);
    var lit_rgb = input.color.rgb * material.model_light_scale
        + vec3<f32>(1.0 - material.model_light_scale);
    if (material.model_rollover.x > 0.0) {
        // A highlighted thing gets 150 more light on every channel, brought back into range
        // by its brightest channel like any model light.
        let lifted = lit_rgb + vec3<f32>(150.0 / 255.0 * material.model_rollover.x);
        let peak = max(lifted.r, max(lifted.g, lifted.b));
        lit_rgb = select(lifted, lifted / peak, peak > 1.0);
    }
    out.color = vec4<f32>(lit_rgb, input.color.a * material.lightblob_color_scale.w);
    out.fog_distance = max(
        dot(input.position - globals.camera_position_gamma.xyz, globals.camera_forward.xyz),
        0.0
    );
    out.world_position = input.position;
    return out;
}

@vertex
fn vs_sky(input: ModelVertexIn) -> VertexOut {
    var out: VertexOut;
    let bone_index = min(input.bone_index, 7u);
    // Some phones' OpenGL ES drivers do not link the shader when the bone is picked right from
    // the uniforms.
    var bones = globals.sky_bones;
    let sky_position = bones[bone_index] * vec4<f32>(input.position, 1.0);
    let clip = globals.sky_view_proj * sky_position;
    out.clip_position = vec4<f32>(clip.xy, clip.w * 0.999999, clip.w);
    out.base_uv = input.uv + material.base_uv_offset;
    out.lightmap_uv = vec2<f32>(0.5, 0.5);
    out.color = vec4<f32>(1.0);
    out.fog_distance = 0.0;
    out.world_position = sky_position.xyz;
    return out;
}

// A lightmapped surface: the base texture times its lightmap, scaled by the lightmap's light
// style through the colour scale. A surface without a lightmap is lit by its vertex colours,
// which are white everywhere else. Lights moving through the room reach the surface as light
// blobs.
fn lightmapped_surface(input: VertexOut) -> vec4<f32> {
    let base = textureSample(base_texture, linear_sampler, input.base_uv);
    if (base.a <= 0.003) {
        discard;
    }
    let base_rgb = linear_to_srgb(base.rgb) * material.lightblob_color_scale.rgb;
    let light = textureSample(lightmap_texture, linear_sampler, input.lightmap_uv);
    let lit = base_rgb * light.rgb * input.color.rgb;
    return apply_scene_visual(vec4<f32>(lit, base.a), input.fog_distance, true);
}

@fragment
fn fs_world(input: VertexOut) -> @location(0) vec4<f32> {
    return lightmapped_surface(input);
}

// A polished floor: as see-through as its vertices make it.
@fragment
fn fs_world_reflective(input: VertexOut) -> @location(0) vec4<f32> {
    let lit = lightmapped_surface(input);
    return vec4<f32>(lit.rgb, lit.a * input.color.a);
}

// A bare mirror has no picture of its own.
@fragment
fn fs_world_mirror(input: VertexOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0);
}

@fragment
fn fs_world_fully_lit(input: VertexOut) -> @location(0) vec4<f32> {
    let base = textureSample(base_texture, linear_sampler, input.base_uv);
    if (base.a <= 0.003) {
        discard;
    }
    return apply_scene_visual(
        vec4<f32>(linear_to_srgb(base.rgb) * material.lightblob_color_scale.rgb, base.a),
        input.fog_distance,
        true
    );
}

// A mark on a surface. How it changes the surface is all in the way it is blended.
@fragment
fn fs_world_mark(input: VertexOut) -> @location(0) vec4<f32> {
    let picture = textureSample(base_texture, linear_sampler, input.base_uv);
    let color = linear_to_srgb(picture.rgb) * input.color.rgb;
    return apply_scene_visual(vec4<f32>(color, picture.a), input.fog_distance, true);
}

@fragment
fn fs_world_layer(input: VertexOut) -> @location(0) vec4<f32> {
    let base = textureSample(base_texture, linear_sampler, input.base_uv);
    if (base.a <= 0.003) {
        discard;
    }
    let base_rgb = linear_to_srgb(base.rgb) * material.lightblob_color_scale.rgb;
    let light = textureSample(lightmap_texture, linear_sampler, input.lightmap_uv);
    let lit = base_rgb * light.rgb * input.color.rgb;
    return apply_scene_visual(vec4<f32>(lit, base.a), input.fog_distance, true);
}

@fragment
fn fs_world_fully_lit_layer(input: VertexOut) -> @location(0) vec4<f32> {
    let base = textureSample(base_texture, linear_sampler, input.base_uv);
    if (base.a <= 0.003) {
        discard;
    }
    return apply_scene_visual(
        vec4<f32>(linear_to_srgb(base.rgb) * material.lightblob_color_scale.rgb, base.a),
        input.fog_distance,
        true
    );
}

// A further lightmap layer: the base texture lit by this layer alone, added over the surface.
// The layer's light style strength scales it through the colour scale.
@fragment
fn fs_world_light_layer(input: VertexOut) -> @location(0) vec4<f32> {
    let base = textureSample(base_texture, linear_sampler, input.base_uv);
    if (base.a <= 0.003) {
        discard;
    }
    let base_rgb = linear_to_srgb(base.rgb) * material.lightblob_color_scale.rgb;
    let light = textureSample(lightmap_texture, linear_sampler, input.lightmap_uv);
    let added = base_rgb * light.rgb * (1.0 - fog_amount(input.fog_distance));
    return vec4<f32>(added, base.a);
}

@fragment
fn fs_world_lightmap(input: VertexOut) -> @location(0) vec4<f32> {
    let light = textureSample(lightmap_texture, linear_sampler, input.lightmap_uv);
    let lit = light.rgb;
    return apply_scene_visual(vec4<f32>(lit, 1.0), input.fog_distance, true);
}

// A light's projected blob on one lightmapped surface. The blob joins the surface's lightmap
// light, so the surface's own texture tints and darkens it like the rest of its light. The
// surface plane is given by a point on it and two axes; the blob's centre and its distance from
// the light follow the light where it is now, so a light carried around lights the walls it
// passes. The surface texture is bound in the lightmap slot.
@fragment
fn fs_world_lightblob(input: VertexOut) -> @location(0) vec4<f32> {
    let light_index = input.light_index;
    let light_count = min(u32(globals.world_light_count_time.x), MAX_WORLD_DYNALIGHTS);
    if (light_index >= light_count) {
        discard;
    }
    let light = globals.world_lights[light_index];
    let current_intensity = light.color_intensity.w;
    let plane_normal = normalize(cross(
        material.lightblob_u_axis.xyz,
        material.lightblob_v_axis.xyz
    ));
    let plane_offset = dot(
        light.position_radius.xyz - material.lightblob_center_distance.xyz,
        plane_normal
    );
    let plane_distance = abs(plane_offset);
    let blob_center = light.position_radius.xyz - plane_normal * plane_offset;
    let brightness = current_intensity - plane_distance;
    if (brightness <= WORLD_LIGHTBLOB_THRESHOLD) {
        discard;
    }
    let radius_sq = current_intensity * current_intensity - plane_distance * plane_distance;
    if (radius_sq <= 0.0) {
        discard;
    }
    let radius = sqrt(radius_sq);

    let delta = input.world_position - blob_center;
    let uv = vec2<f32>(
        0.5 + dot(delta, material.lightblob_u_axis.xyz) / (radius * 2.0),
        0.5 + dot(delta, material.lightblob_v_axis.xyz) / (radius * 2.0)
    );
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0) {
        discard;
    }

    let blob = textureSample(base_texture, linear_sampler, uv);
    let profile = max(blob.r, max(blob.g, blob.b));
    if (profile <= 0.003) {
        discard;
    }
    let surface = textureSample(lightmap_texture, linear_sampler, input.base_uv);
    if (surface.a <= 0.003) {
        discard;
    }
    let rgb = linear_to_srgb(surface.rgb)
        * blob.rgb
        * light.color_intensity.rgb
        * (brightness * WORLD_LIGHTBLOB_ATTENUATION_SCALE);
    return apply_scene_visual(vec4<f32>(rgb, 1.0), input.fog_distance, false);
}

@fragment
fn fs_world_shadowblob(input: VertexOut) -> @location(0) vec4<f32> {
    let radius = max(material.lightblob_center_distance.w, 0.001);
    let delta = input.world_position - material.lightblob_center_distance.xyz;
    let uv = vec2<f32>(
        0.5 + dot(delta, material.lightblob_u_axis.xyz) / (radius * 2.0),
        0.5 + dot(delta, material.lightblob_v_axis.xyz) / (radius * 2.0)
    );
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0) {
        discard;
    }

    let blob = textureSample(base_texture, linear_sampler, uv);
    let profile = max(blob.r, max(blob.g, blob.b));
    let vertical_alpha = mix(1.0, 1.0 / 3.0, uv.y);
    let alpha = profile * material.lightblob_color_scale.w * vertical_alpha;
    if (alpha <= 0.003) {
        discard;
    }
    return vec4<f32>(0.0, 0.0, 0.0, clamp(alpha, 0.0, 0.85));
}

@fragment
fn fs_world_full_shadow(input: VertexOut) -> @location(0) vec4<f32> {
    let center = material.lightblob_center_distance.xyz;
    let u_scaled_axis = material.lightblob_u_axis.xyz;
    let v_scaled_axis = material.lightblob_v_axis.xyz;
    let u_axis = normalize(u_scaled_axis);
    let v_axis = normalize(v_scaled_axis);
    let projection_direction = normalize(cross(u_axis, v_axis));
    let max_distance = max(material.lightblob_v_axis.w, 0.001);
    // Point lights project like directional ones: the frame is pushed onto receivers along the
    // single light-to-caster direction, not along diverging rays from the light, which keeps
    // shadows from stretching without bound as the caster nears the light's height.
    // Only surfaces the whole cast box lies in front of are drawn on (chosen on the CPU), so
    // the shadow is never cut short on the light's side of the caster.
    let along = dot(input.world_position - center, projection_direction);
    if (along > max_distance) {
        discard;
    }
    let projected = input.world_position - projection_direction * along;

    let receiver_dx = dpdx(input.world_position);
    let receiver_dy = dpdy(input.world_position);
    let receiver_normal_len = length(cross(receiver_dx, receiver_dy));
    if (receiver_normal_len > 0.00001) {
        let receiver_normal = cross(receiver_dx, receiver_dy) / receiver_normal_len;
        if (abs(dot(receiver_normal, projection_direction)) <= 0.00001) {
            discard;
        }
    }

    let delta = projected - center;
    let uv = vec2<f32>(
        0.5 + dot(delta, u_scaled_axis) * 0.5,
        0.5 + dot(delta, v_scaled_axis) * 0.5
    );
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0) {
        discard;
    }

    // The silhouette mask is white with coverage in alpha.
    let profile = textureSample(base_texture, linear_sampler, uv).r;
    // The shadow frame runs from the caster's feet (v = 0) to past its head (v = 1). The full
    // light strength darkens the feet end and a third of it the far end, interpolated across
    // the frame; the uniform carries that far-end third.
    let strength = material.lightblob_color_scale.w * (3.0 - 2.0 * clamp(uv.y, 0.0, 1.0));
    let alpha = profile * strength;
    if (alpha <= (2.0 / 255.0) / 3.0) {
        discard;
    }
    return vec4<f32>(0.0, 0.0, 0.0, clamp(alpha, 0.0, 1.0));
}

@fragment
fn fs_silhouette_shadow(input: VertexOut) -> @location(0) vec4<f32> {
    let alpha = clamp(input.color.a, 0.0, 0.80);
    if (alpha <= 0.003) {
        discard;
    }
    return vec4<f32>(0.0, 0.0, 0.0, alpha);
}

@fragment
fn fs_model(input: VertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let base = textureSample(base_texture, linear_sampler, input.base_uv);
    // A model fading away is seen from both sides.
    let behind = front == (globals.camera_forward.w > 0.5);
    let hidden = behind && material.faces.x > 0.5 && material.lightblob_color_scale.w >= 1.0;
    if (hidden || base.a <= 0.003) {
        discard;
    }
    let base_rgb = linear_to_srgb(base.rgb) * material.lightblob_color_scale.rgb;
    // A highlighted thing has its texture added once more, tinted by the highlight colour.
    let highlight = linear_to_srgb(base.rgb) * material.model_rollover.yzw * material.model_rollover.x;
    return apply_scene_visual(
        vec4<f32>(base_rgb * input.color.rgb + highlight, base.a * input.color.a),
        input.fog_distance,
        true
    );
}

@fragment
fn fs_model_shell(input: VertexOut) -> @location(0) vec4<f32> {
    let base = textureSample(base_texture, linear_sampler, input.base_uv);
    if (base.a <= 0.003 || shell.alpha <= 0.0) {
        discard;
    }
    let base_rgb = linear_to_srgb(base.rgb) * material.lightblob_color_scale.rgb;
    let vertex_rgb = select(input.color.rgb, vec3<f32>(1.0, 1.0, 1.0), shell.fully_lit > 0.5);
    return apply_scene_visual(
        vec4<f32>(base_rgb * vertex_rgb, base.a * input.color.a * shell.alpha),
        input.fog_distance,
        true
    );
}
