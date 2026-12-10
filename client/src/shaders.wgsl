struct Globals {
    view_proj: mat4x4<f32>,
    light_vp: mat4x4<f32>,
    cam_pos: vec4<f32>,
    light_dir: vec4<f32>,
    cam_right: vec4<f32>,
    cam_up: vec4<f32>,
    // x = temps, z = largeur écran, w = hauteur écran
    misc: vec4<f32>,
};
@group(0) @binding(0) var<uniform> g: Globals;
@group(1) @binding(0) var shadow_tex: texture_depth_2d;
@group(1) @binding(1) var shadow_smp: sampler_comparison;

const HX: f32 = ARENA_HX;
const HY: f32 = ARENA_HY;
const BLUE: vec3<f32> = vec3<f32>(0.06, 0.28, 1.0);
const ORANGE: vec3<f32> = vec3<f32>(1.0, 0.36, 0.04);

// ---------------------------------------------------------------- Maillages

struct VIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec4<f32>,
    @location(3) m0: vec4<f32>,
    @location(4) m1: vec4<f32>,
    @location(5) m2: vec4<f32>,
    @location(6) m3: vec4<f32>,
    @location(7) icolor: vec4<f32>,
    @location(8) params: vec4<f32>,
};

struct VOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
    @location(3) params: vec4<f32>,
};

@vertex
fn vs_mesh(v: VIn) -> VOut {
    let m = mat4x4<f32>(v.m0, v.m1, v.m2, v.m3);
    let w = m * vec4<f32>(v.pos, 1.0);
    var o: VOut;
    o.clip = g.view_proj * w;
    o.world = w.xyz;
    o.normal = (m * vec4<f32>(v.normal, 0.0)).xyz;
    o.color = mix(v.color.rgb, v.color.rgb * v.icolor.rgb, v.color.a);
    o.params = v.params;
    return o;
}

@vertex
fn vs_shadow(v: VIn) -> @builtin(position) vec4<f32> {
    let m = mat4x4<f32>(v.m0, v.m1, v.m2, v.m3);
    return g.light_vp * (m * vec4<f32>(v.pos, 1.0));
}

fn grid_lines(p: vec3<f32>, n: vec3<f32>, spacing: f32) -> f32 {
    let q = p / spacing;
    let fw = fwidth(q);
    let d = abs(fract(q - 0.5) - 0.5);
    let w = fw * 1.2 + vec3<f32>(2.5 / spacing);
    let l = (vec3<f32>(1.0) - smoothstep(w * 0.5, w, d)) * (vec3<f32>(1.0) - abs(n));
    let fade = clamp(1.0 - max(fw.x, max(fw.y, fw.z)) * 3.0, 0.0, 1.0);
    return max(l.x, max(l.y, l.z)) * fade;
}

fn mark(d: f32, w: f32) -> f32 {
    return 1.0 - smoothstep(w, w + fwidth(d) * 1.5 + 0.01, abs(d));
}

fn arena_color(p: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let team = mix(BLUE, ORANGE, step(0.0, p.y));
    let side = clamp(abs(p.y) / HY, 0.0, 1.0);
    let lines = grid_lines(p, n, 400.0);
    if (abs(p.y) > HY + 4.0) {
        // Intérieur des buts
        return team * (0.35 + 0.5 * lines);
    }
    if (n.z > 0.9) {
        // Sol
        var c = vec3<f32>(0.022, 0.05, 0.047) + team * 0.035 * side * side;
        c += vec3<f32>(0.03, 0.06, 0.06) * lines;
        var m = mark(p.y, 9.0);
        m = max(m, mark(length(p.xy) - 800.0, 9.0));
        let q = abs(vec2<f32>(p.x, abs(p.y) - HY)) - vec2<f32>(1500.0, 1100.0);
        let box = length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0);
        m = max(m, mark(box, 9.0));
        return mix(c, vec3<f32>(0.5, 0.56, 0.56), m * 0.7);
    }
    if (n.z < -0.9) {
        // Plafond
        return vec3<f32>(0.03, 0.035, 0.05) + vec3<f32>(0.05, 0.06, 0.09) * lines;
    }
    // Murs et rampes
    var c = vec3<f32>(0.035, 0.045, 0.075) + team * 0.06 * side;
    c += (vec3<f32>(0.10, 0.13, 0.2) + team * 0.25 * side) * lines;
    return c;
}

@fragment
fn fs_mesh(i: VOut) -> @location(0) vec4<f32> {
    let n = normalize(i.normal);
    let kind = i.params.x;
    var base = i.color;
    if (kind > 1.5) {
        return vec4<f32>(base * i.params.y, 1.0);
    }
    if (kind > 0.5) {
        base = arena_color(i.world, n);
    }
    let L = normalize(g.light_dir.xyz);
    let ndl = dot(n, L);
    let lp = g.light_vp * vec4<f32>(i.world + n * 5.0, 1.0);
    let uv = lp.xy * vec2<f32>(0.5, -0.5) + vec2<f32>(0.5);
    let sh = textureSampleCompareLevel(shadow_tex, shadow_smp, uv, lp.z - 0.0009);
    let lit = mix(1.0, sh, step(0.05, ndl));
    let diff = max(ndl, 0.0) * lit;
    let amb = 0.45 + 0.2 * n.z;
    var col = base * (amb + 0.85 * diff);
    let V = normalize(g.cam_pos.xyz - i.world);
    if (kind < 0.5) {
        let H = normalize(L + V);
        col += vec3<f32>(pow(max(dot(n, H), 0.0), 40.0) * 0.4 * lit);
        col += base * pow(1.0 - max(dot(n, V), 0.0), 3.0) * 0.25;
    }
    let dist = length(g.cam_pos.xyz - i.world);
    col = mix(col, vec3<f32>(0.02, 0.03, 0.05), clamp(dist / 16000.0, 0.0, 1.0) * 0.6);
    return vec4<f32>(col, 1.0);
}

// ---------------------------------------------------------------- Particules

struct POut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
};

@vertex
fn vs_particle(@builtin(vertex_index) vi: u32, @location(0) pos_size: vec4<f32>, @location(1) color: vec4<f32>) -> POut {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0));
    let c = corners[vi];
    let w = pos_size.xyz + (g.cam_right.xyz * c.x + g.cam_up.xyz * c.y) * pos_size.w;
    var o: POut;
    o.clip = g.view_proj * vec4<f32>(w, 1.0);
    o.uv = c;
    o.color = color;
    return o;
}

@fragment
fn fs_particle(i: POut) -> @location(0) vec4<f32> {
    let a = clamp(1.0 - length(i.uv), 0.0, 1.0);
    return vec4<f32>(i.color.rgb * (a * a * i.color.a), 0.0);
}

// ---------------------------------------------------------------- Interface

struct HOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) params: vec4<f32>,
};

@vertex
fn vs_hud(@builtin(vertex_index) vi: u32, @location(0) rect: vec4<f32>, @location(1) color: vec4<f32>, @location(2) params: vec4<f32>) -> HOut {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 1.0), vec2<f32>(0.0, 1.0));
    let c = corners[vi];
    let px = rect.xy + c * rect.zw;
    var o: HOut;
    o.clip = vec4<f32>(px.x / g.misc.z * 2.0 - 1.0, 1.0 - px.y / g.misc.w * 2.0, 0.0, 1.0);
    o.uv = c;
    o.color = color;
    o.params = params;
    return o;
}

@fragment
fn fs_hud(i: HOut) -> @location(0) vec4<f32> {
    let kind = i.params.x;
    if (kind < 0.5) {
        return i.color;
    }
    let c = i.uv * 2.0 - vec2<f32>(1.0);
    let r = length(c);
    let aa = fwidth(r) * 1.5;
    if (kind < 1.5) {
        // Jauge circulaire : se remplit dans le sens horaire depuis le bas.
        let ring = smoothstep(0.72 - aa, 0.72, r) * (1.0 - smoothstep(1.0 - aa, 1.0, r));
        var a = atan2(-c.x, c.y);
        if (a < 0.0) { a += 6.2831853; }
        let fill = step(a / 6.2831853, i.params.y);
        let col = mix(vec4<f32>(0.12, 0.13, 0.16, 0.75), i.color, fill);
        let back = vec4<f32>(0.0, 0.0, 0.0, 0.45 * (1.0 - smoothstep(0.72 - aa, 0.72, r)));
        return mix(back, col, ring) * vec4<f32>(1.0, 1.0, 1.0, max(ring, 1.0 - smoothstep(0.72 - aa, 0.72, r)));
    }
    return vec4<f32>(i.color.rgb, i.color.a * (1.0 - smoothstep(1.0 - aa, 1.0, r)));
}
