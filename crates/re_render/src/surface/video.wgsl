struct Vertex {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
}

@vertex fn vs(@builtin(vertex_index) i: u32) -> Vertex {
    let uv = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return Vertex(vec4f(uv * vec2f(2, -2) + vec2f(-1, 1), 0, 1), uv);
}

@group(0) @binding(0) var frame: texture_2d<f32>;
@group(0) @binding(1) var linear_sampler: sampler;

@fragment fn linear(v: Vertex) -> @location(0) vec4f {
    return textureSample(frame, linear_sampler, v.uv);
}

fn pixel(p: vec2i) -> vec3f {
    let last = vec2i(textureDimensions(frame)) - vec2i(1);
    return textureLoad(frame, clamp(p, vec2i(0), last), 0).rgb;
}

fn luma(c: vec3f) -> f32 {
    return dot(c, vec3f(0.299, 0.587, 0.114));
}

// Work in the source's 8-bit signal space. Only soften small discontinuities
// across block boundaries where both sides are otherwise locally smooth.
fn seam(p: vec2i, dir: vec2i, c: vec3f, adjacent: vec3f, inside: vec3f) -> vec3f {
    let delta = adjacent - c;
    let d = abs(delta);
    let contrast = max(d.x, max(d.y, d.z));
    let slope = abs(luma(c - inside)) + abs(luma(pixel(p + 2 * dir) - adjacent));
    let weight = (1.0 - smoothstep(0.018, 0.068, contrast))
               * (1.0 - smoothstep(0.006, 0.036, slope));
    return delta * (0.26 * weight);
}

fn restore_source(v: Vertex, sharpen: bool) -> vec4f {
    let p = vec2i(v.position.xy);
    let x = vec2i(1, 0);
    let y = vec2i(0, 1);
    let c = pixel(p);
    let l = pixel(p - x);
    let r = pixel(p + x);
    let u = pixel(p - y);
    let b = pixel(p + y);
    var correction = vec3f(0);
    if (p.x % 8 == 0) { correction += seam(p, -x, c, l, r); }
    if (p.x % 8 == 7) { correction += seam(p, x, c, r, l); }
    if (p.y % 8 == 0) { correction += seam(p, -y, c, u, b); }
    if (p.y % 8 == 7) { correction += seam(p, y, c, b, u); }

    let mean = (l + r + u + b) * 0.25;
    let range = max(max(luma(l), luma(r)), max(luma(u), luma(b)))
              - min(min(luma(l), luma(r)), min(luma(u), luma(b)));
    // Suppress isolated noise in gradients. Limit the high-pass gain near
    // both flat areas and hard silhouettes so it doesn't add bright outlines.
    let detail = luma(c - mean);
    let flat_weight = 1.0 - smoothstep(0.009, 0.044, max(range, abs(detail)));
    // A coherent slope across the pixel is more likely to be an edge
    // than a single oscillating texel in a compressed gradient.
    let slope = max(abs(luma(r - l)), abs(luma(b - u)));
    let gain = 0.32 * smoothstep(0.045, 0.14, slope) * (1.0 - smoothstep(0.28, 0.65, range));
    let sharp = clamp(detail * gain, -0.025, 0.025);
    let diagonal = (pixel(p-x-y) + pixel(p+x-y) + pixel(p-x+y) + pixel(p+x+y)) * 0.25;
    let blurred = (mean * 2.0 + diagonal) / 3.0;
    let residual = clamp(blurred - c, vec3f(-0.014), vec3f(0.014));
    let denoised = c + residual * (0.14 + 0.36 * flat_weight);
    if (!sharpen) {
        // RCAS handles sharpening after EASU. Give it a smoother source in
        // low-contrast areas without averaging across strong edges.
        let weak = 1.0 - smoothstep(0.035, 0.10, max(range, abs(detail)));
        return vec4f(denoised + correction + residual * (0.36 * weak), 1);
    }
    return vec4f(denoised + correction + vec3f(sharp), 1);
}

@fragment fn restore(v: Vertex) -> @location(0) vec4f {
    return restore_source(v, true);
}

@fragment fn denoise(v: Vertex) -> @location(0) vec4f {
    return restore_source(v, false);
}

fn sample_at(p: vec2f) -> vec3f {
    return textureSampleLevel(frame, linear_sampler, p, 0.0).rgb;
}

// Catmull-Rom reconstruction. Merge the two positive inner weights on each
// axis with hardware interpolation, reducing a 4x4 kernel to nine samples.
fn upscale(v: Vertex) -> vec3f {
    let size = vec2f(textureDimensions(frame));
    let p = v.uv * size - 0.5;
    let base = floor(p) + 0.5;
    let t = fract(p);
    let a = -0.5 * t * (1.0 - t) * (1.0 - t);
    let d = -0.5 * t * t * (1.0 - t);
    let mid = 1.0 - a - d;
    let right = t * (0.5 + t * (2.0 - 1.5 * t));
    let lo = (base - 1.0) / size;
    let hi = (base + 2.0) / size;
    let m = (base + right / mid) / size;
    let center = sample_at(m);
    let top = a.x * sample_at(lo) + mid.x * sample_at(vec2f(m.x,lo.y)) + d.x * sample_at(vec2f(hi.x,lo.y));
    let row = a.x * sample_at(vec2f(lo.x,m.y)) + mid.x * center + d.x * sample_at(vec2f(hi.x,m.y));
    let bottom = a.x * sample_at(vec2f(lo.x,hi.y)) + mid.x * sample_at(vec2f(m.x,hi.y)) + d.x * sample_at(hi);
    let rgb = clamp(a.y * top + mid.y * row + d.y * bottom, center - 0.032, center + 0.032);
    // Stationary sub-code-value dither avoids temporal shimmer and leaves
    // the black and white endpoints intact.
    let noise = fract(52.982 * fract(dot(v.position.xy, vec2f(0.06711056, 0.00583715)))) - 0.5;
    let headroom = clamp(min(rgb, 1.0 - rgb) * 255.0, vec3f(0), vec3f(1));
    return clamp(rgb + headroom * (noise / 255.0), vec3f(0), vec3f(1));
}

@fragment fn enhanced(v: Vertex) -> @location(0) vec4f {
    return vec4f(upscale(v), 1);
}

fn decode_srgb(c: vec3f) -> vec3f {
    return select(c / 12.92, pow((c + 0.055) / 1.055, vec3f(2.4)), c > vec3f(0.04045));
}

@fragment fn enhanced_srgb(v: Vertex) -> @location(0) vec4f {
    return vec4f(decode_srgb(upscale(v)), 1);
}

fn lanczos_weight(x: f32) -> f32 {
    let a = abs(x) * 3.14159265;
    if (a < 0.0001) { return 1.0; }
    if (abs(x) >= 3.0) { return 0.0; }
    return sin(a) * sin(a / 3.0) * 3.0 / (a * a);
}

// The pixels along `axis` that make up the one at `v`. A picture made smaller takes in more of
// them. Those past the edge do not count.
fn lanczos(v: Vertex, axis: vec2i) -> vec3f {
    let along = vec2f(axis);
    let size = textureDimensions(frame);
    let len = dot(vec2f(size), along);
    let center = dot(v.uv, along) * len;
    let wide = max(center / dot(v.position.xy, along), 1.0);
    let first = max(i32(floor(center - 3.0 * wide)), 0);
    let last = min(i32(ceil(center + 3.0 * wide)), i32(len) - 1);
    let still = vec2i(v.position.xy) * (vec2i(1) - axis);
    var sum = vec3f(0);
    var all = 0.0;
    for (var i = first; i <= last; i++) {
        let weight = lanczos_weight((f32(i) + 0.5 - center) / wide);
        sum += textureLoad(frame, still + axis * i, 0).rgb * weight;
        all += weight;
    }
    return clamp(sum / all, vec3f(0), vec3f(1));
}

@fragment fn lanczos_across(v: Vertex) -> @location(0) vec4f {
    return vec4f(lanczos(v, vec2i(1, 0)), 1);
}

@fragment fn lanczos_down(v: Vertex) -> @location(0) vec4f {
    return vec4f(lanczos(v, vec2i(0, 1)), 1);
}

@fragment fn lanczos_down_srgb(v: Vertex) -> @location(0) vec4f {
    return vec4f(decode_srgb(lanczos(v, vec2i(0, 1))), 1);
}
