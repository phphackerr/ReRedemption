// Copyright (c) 2021 Advanced Micro Devices, Inc. All rights reserved.
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files(the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and / or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions :
// The above copyright notice and this permission notice shall be included in
// all copies or substantial portions of the Software.
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT.IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
// THE SOFTWARE.

// WGSL adaptation of the float path from AMD FidelityFX FSR 1.0.
// https://github.com/GPUOpen-Effects/FidelityFX-FSR/blob/master/ffx-fsr/ffx_fsr1.h
// Full-frame UVs replace the viewport constants. Use exact reciprocals
// and clamped textureLoad instead of gather-specific channel swizzles.
fn fsr_luma(c: vec3f) -> f32 {
    return dot(c, vec3f(0.5, 1.0, 0.5));
}

// Luma gradient and squared directional agreement at one source texel.
fn edge(up: f32, left: f32, center: f32, right: f32, down: f32) -> vec3f {
    let lo = vec2f(left, up);
    let hi = vec2f(right, down);
    let gradient = hi - lo;
    let magnitude = max(abs(hi - center), abs(center - lo));
    let agreement = min(abs(gradient) / max(magnitude, vec2f(1e-6)), vec2f(1));
    return vec3f(gradient, dot(agreement, agreement));
}

struct Kernel {
    dir: vec2f,
    scale: vec2f,
    lobe: f32,
    phase: vec2f,
}

fn tap(k: Kernel, offset: vec2f, color: vec3f) -> vec4f {
    let delta = offset - k.phase;
    let across = vec2f(-k.dir.y, k.dir.x);
    let uv = vec2f(dot(delta, k.dir), dot(delta, across)) * k.scale;
    let d2 = min(dot(uv, uv), 1.0 / k.lobe);
    let window = 0.4 * d2 - 1.0;
    let sinc = k.lobe * d2 - 1.0;
    let weight = (1.5625 * window * window - 0.5625) * sinc * sinc;
    return vec4f(color, 1) * weight;
}

@fragment fn easu(v: Vertex) -> @location(0) vec4f {
    let pos = v.uv * vec2f(textureDimensions(frame)) - 0.5;
    let p = vec2i(floor(pos));
    let t = fract(pos);
    //   b c
    // e f g h
    // i j k l
    //   n o
    let b = pixel(p + vec2i(0,-1));
    let c = pixel(p + vec2i(1,-1));
    let e = pixel(p + vec2i(-1,0));
    let f = pixel(p);
    let g = pixel(p + vec2i(1,0));
    let h = pixel(p + vec2i(2,0));
    let i = pixel(p + vec2i(-1,1));
    let j = pixel(p + vec2i(0,1));
    let k = pixel(p + vec2i(1,1));
    let l = pixel(p + vec2i(2,1));
    let n = pixel(p + vec2i(0,2));
    let o = pixel(p + vec2i(1,2));
    let ef = edge(fsr_luma(b),fsr_luma(e),fsr_luma(f),fsr_luma(g),fsr_luma(j));
    let eg = edge(fsr_luma(c),fsr_luma(f),fsr_luma(g),fsr_luma(h),fsr_luma(k));
    let ej = edge(fsr_luma(f),fsr_luma(i),fsr_luma(j),fsr_luma(k),fsr_luma(n));
    let ek = edge(fsr_luma(g),fsr_luma(j),fsr_luma(k),fsr_luma(l),fsr_luma(o));
    let gradient = mix(mix(ef, eg, t.x), mix(ej, ek, t.x), t.y);
    var dir = vec2f(1,0);
    if (dot(gradient.xy, gradient.xy) >= 1.0 / 32768.0) {
        dir = normalize(gradient.xy);
    }
    let strength = 0.25 * gradient.z * gradient.z;
    let stretch = 1.0 / max(abs(dir.x),abs(dir.y));
    let kernel = Kernel(dir, mix(vec2f(1), vec2f(stretch,0.5), strength),
                        mix(0.5,0.21,strength), t);
    let sum = tap(kernel,vec2f(0,-1),b) + tap(kernel,vec2f(1,-1),c)
            + tap(kernel,vec2f(-1,0),e) + tap(kernel,vec2f(0,0),f)
            + tap(kernel,vec2f(1,0),g) + tap(kernel,vec2f(2,0),h)
            + tap(kernel,vec2f(-1,1),i) + tap(kernel,vec2f(0,1),j)
            + tap(kernel,vec2f(1,1),k) + tap(kernel,vec2f(2,1),l)
            + tap(kernel,vec2f(0,2),n) + tap(kernel,vec2f(1,2),o);
    let low = min(min(f,g),min(j,k));
    let high = max(max(f,g),max(j,k));
    return vec4f(clamp(sum.rgb / max(sum.w, 1e-6), low, high),1);
}

// RCAS with AMD's optional noise attenuation for compressed sources.
fn rcas_color(p: vec2i) -> vec3f {
    let b = pixel(p + vec2i(0,-1));
    let d = pixel(p + vec2i(-1,0));
    let e = pixel(p);
    let f = pixel(p + vec2i(1,0));
    let h = pixel(p + vec2i(0,1));
    let ring = b + d + f + h;
    let low = min(min(b,d),min(f,h));
    let high = max(max(b,d),max(f,h));
    let min_hit = min(low,e) / max(4.0 * high, vec3f(1e-6));
    let max_hit = (1.0 - max(high,e)) / max(4.0 * (1.0 - low), vec3f(1e-6));
    let limit = -min(min_hit, max_hit);
    let lobe = clamp(max(limit.r, max(limit.g,limit.b)), -0.1875, 0.0);
    let darkest = min(fsr_luma(e),min(min(fsr_luma(b), fsr_luma(d)),min(fsr_luma(f), fsr_luma(h))));
    let brightest = max(fsr_luma(e),max(max(fsr_luma(b), fsr_luma(d)),max(fsr_luma(f), fsr_luma(h))));
    let noise = abs(fsr_luma(0.25 * ring - e)) / max(brightest - darkest, 1e-6);
    let weight = lobe * exp2(-0.4) * (1.0 - 0.5 * saturate(noise));
    return saturate((e + weight * ring) / (1.0 + 4.0 * weight));
}

@fragment fn rcas(v: Vertex) -> @location(0) vec4f {
    return vec4f(rcas_color(vec2i(v.position.xy)),1);
}

@fragment fn rcas_srgb(v: Vertex) -> @location(0) vec4f {
    return vec4f(decode_srgb(rcas_color(vec2i(v.position.xy))),1);
}
