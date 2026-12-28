// Views that move by themselves: a burning edge, a street behind wet glass, and a road of light under
// a low sun. Each has a pipeline of its own with the rest of `shape.wgsl`, so they cost nothing where
// they are not seen, and nothing in the shader of everything else.

const FIRE: u32 = 14u;
const STREET: u32 = 15u;
const SLIDE: u32 = 16u;
const DUSK: u32 = 17u;
const ROAD: u32 = 18u;

const TURN: f32 = 6.2831853;

// Three numbers of 8 bits each that came as one.
fn three(v: f32) -> vec3f {
    let n = u32(v);
    return vec3f(f32(n >> 16u), f32((n >> 8u) & 255u), f32(n & 255u)) / 255.0;
}
fn chance(n: f32) -> f32 {
    return fract(sin(n * 78.233) * 43758.547);
}
// Hides the steps of dark, very soft gradients.
fn grain(p: vec2f) -> f32 {
    return (fract(52.982 * fract(dot(p, vec2f(0.06711056, 0.00583715)))) - 0.5) / 255.0;
}

// ----- fire -----

// Noise that goes on at its other side. The picture has one more line around it for that.
fn tiled(at: vec2f) -> vec4f {
    let n = vec2f(textureDimensions(image));
    return textureSampleLevel(image, samp, (1.0 + fract(at) * (n - 2.0)) / n, 0.0);
}
// uv = its clock, the radius of what burns, how strong it is.
fn fire(s: Shape, p: vec2f) -> vec4f {
    let q = (p - (s.rect.xy + s.rect.zw) * 0.5) / s.uv.y;
    let far = length(q);
    let d = far - 1.0;
    let end = (s.rect.z - s.rect.x) * 0.5 / s.uv.y - 1.0;
    if (d < -0.05 || d > end) {
        return vec4f(0.0);
    }
    let t = s.uv.x;
    // 0 at the top. Hot air rises, so at the sides the flames lean up.
    var a = atan2(q.x, -q.y) / TURN;
    a += sin(a * TURN) * d * 0.15;
    // Some places burn high and others low, and they wander.
    let place = tiled(vec2f(a + t * 0.01, t * 0.03)).b;
    let warp = tiled(vec2f(a * 2.0 - t * 0.02, d * 0.5 - t * 0.16)).rg - 0.5;
    let large = tiled(vec2f(a * 4.0 + warp.x * 0.30, d * 0.36 - t * 0.27 + warp.y * 0.14)).r;
    let small = tiled(vec2f(a * 6.0 + warp.y * 0.36, d * 0.62 - t * 0.46 + warp.x * 0.16)).g;
    let fine = tiled(vec2f(a * 9.0 - warp.x * 0.5, d * 0.95 - t * 0.71)).a;
    // They are higher where the hot air goes.
    let rise = 0.5 + 0.5 * cos(a * TURN);
    let tall = mix(0.10, 0.44, smoothstep(0.30, 0.74, place)) * mix(0.70, 1.25, smoothstep(0.3, 0.7, large)) * mix(0.62, 1.12, rise);
    let body = 1.0 - max(d, 0.0) / tall;
    // It is torn the more the further it is from what burns.
    let torn = (large * 0.52 + small * 0.34 + fine * 0.14 - 0.5) * 2.7 * smoothstep(-0.02, 0.10, d);
    var hot = smoothstep(0.05, 1.12, body + torn) * smoothstep(-0.03, 0.0, d) * smoothstep(end, end * 0.72, d);
    hot = hot * mix(hot, 1.0, 0.45);
    hot = min(hot + 0.55 * exp(-abs(d) * 46.0), 1.0);
    // Dark red smoke at its ends, then its own color, and nearly white only where it is densest.
    let mid = mix(s.color.rgb, s.color2.rgb, 0.30);
    var color = mix(s.color.rgb * 0.62, s.color.rgb, smoothstep(0.04, 0.30, hot));
    color = mix(color, mid, smoothstep(0.28, 0.62, hot));
    color = mix(color, s.color2.rgb, smoothstep(0.68, 1.12, hot));
    // Light adds up. Only its dense parts hide a little of what is behind.
    let much = s.uv.z * s.color.a * clip_coverage(s.clip, p) * mask_coverage(s.mask, p);
    return vec4f(color * hot * 1.12, hot * 0.62) * much;
}

// ----- the street behind the glass -----

// The picture: a tile of drops, and below it the street in four kinds of light.
const TILE: i32 = 1024;

struct Lights {
    a: vec3f,
    b: vec3f,
    c: vec3f,
    d: vec3f,
    // The ground of the theme, from the top to the bottom.
    top: vec3f,
    bottom: vec3f,
    much: f32,
};
fn lights(s: Shape) -> Lights {
    return Lights(three(s.color2.x), three(s.color2.y), three(s.color2.z), three(s.color2.w), three(s.color.r), three(s.color.g), s.color.b);
}
fn street(l: Lights, at: vec2f) -> vec3f {
    let n = vec2f(textureDimensions(image));
    let high = n.y - f32(TILE);
    let uv = clamp(at, vec2f(0.002), vec2f(0.998));
    let k = textureSampleLevel(image, samp, vec2f(uv.x, (f32(TILE) + clamp(uv.y * high, 1.0, high - 1.0)) / n.y), 0.0);
    return mix(l.top, l.bottom, uv.y) + (l.a * k.r + l.b * k.g + l.c * k.b + l.d * k.a) * l.much * 1.15;
}
// Two lamps of a car. x and y in parts of the window, then how strong it is: below 0 it drives away.
fn car(l: Lights, at: vec2f, c: vec3f) -> vec3f {
    if (c.z == 0.0) {
        return vec3f(0.0);
    }
    let q = (at - c.xy) * vec2f(G.size.x / G.size.y, 1.0);
    let color = select(vec3f(1.0, 0.10, 0.07), mix(l.a, vec3f(1.0, 0.95, 0.86), 0.72), c.z > 0.0);
    let two = vec2f(abs(q.x) - 0.019, q.y);
    // Out of focus a lamp is a disc with an even light.
    let disc = smoothstep(0.0165, 0.0135, length(two)) * 0.78;
    let wet = exp(-pow(abs(q.x) / 0.030, 2.0) - pow((q.y - 0.105) / 0.055, 2.0)) * 0.34;
    let wide = exp(-dot(q, q) / 0.0075) * 0.40;
    return color * (disc + wide + wet) * abs(c.z) * l.much;
}
// What a drop shows: everything behind it, small and upside down. `n` is where on it one looks, from
// -1 to 1, and `at` where it is.
fn through(l: Lights, at: vec2f, n: vec2f) -> vec2f {
    return vec2f(at.x - n.x * 0.15, mix(at.y, 0.27, 0.72) + 0.05 - n.y * 0.33);
}

fn wet(s: Shape, p: vec2f) -> vec4f {
    let l = lights(s);
    let at = p / G.size;
    let one = s.uv.xyz;
    let two = vec3f(s.radius, s.power);
    var color = street(l, at) + car(l, at, one) + car(l, at, two);
    let px = vec2i(p) + vec2i(0, i32(s.turn));
    let k = textureLoad(image, vec2i(px.x & (TILE - 1), px.y & (TILE - 1)), 0);
    if (k.a > 0.0) {
        let n = k.rg * 2.0 - 1.0;
        let look = through(l, at, n);
        let seen = street(l, look) + car(l, look, one) + car(l, look, two);
        // Dark where it bends away, and a small mirror of the lamps on it.
        let light = seen * mix(0.30, 1.75, smoothstep(0.08, 0.5, k.b)) + (l.a * 0.35 + 0.65) * smoothstep(0.62, 1.0, k.b) * 0.85 * (0.35 + 0.65 * l.much);
        color = mix(color, light, k.a * s.uv.w);
    }
    let a = s.color.a * clip_coverage(s.clip, p) * mask_coverage(s.mask, p);
    return vec4f((color + grain(p)) * a, a);
}

// A drop on its way down. uv = the middle of its way, where it is now, its radius and where its trail
// begins. radius = where the way bends, and how far it is drawn out. power = how wet the trail still
// is, pad = a number of its own.
fn way(s: Shape, y: f32) -> f32 {
    let r = s.uv.z;
    return s.uv.x + r * (0.42 * sin(y / (r * 9.0) + s.radius.x) + 0.20 * sin(y / (r * 3.7) + s.radius.x * 2.3));
}
fn bead(q: vec2f, r: f32) -> vec3f {
    let n = q / r;
    let d = length(n);
    return vec3f(n * (0.35 + 0.65 * d * d), smoothstep(r + 0.7, r - 0.7, d * r));
}
fn lens(l: Lights, at: vec2f, n: vec2f) -> vec3f {
    let d = length(n);
    let seen = street(l, through(l, at, n));
    // Total reflection makes a dark edge, most of all at the top.
    let dark = 1.0 - smoothstep(0.62, 1.0, d) * (0.62 - 0.30 * n.y);
    let high = exp(-dot(n - vec2f(-0.32, -0.42), n - vec2f(-0.32, -0.42)) / 0.030);
    let low = exp(-dot(n - vec2f(0.22, 0.62), n - vec2f(0.22, 0.62)) / 0.060);
    return seen * 1.55 * dark + (l.a * 0.4 + 0.6) * (high * 0.75 + low * 0.22) * (0.35 + 0.65 * l.much);
}
fn slide(s: Shape, p: vec2f) -> vec4f {
    let l = lights(s);
    let r = s.uv.z;
    let head = s.uv.y;
    let at = p / G.size;
    var color = vec3f(0.0);
    var a = 0.0;
    let along = (p.y - s.uv.w) / max(head - s.uv.w, 1.0);
    if (along > 0.0 && p.y < head) {
        // The glass is clear where it was, with a thin film of water that bends the light at its edges.
        let half = r * mix(0.34, 0.80, along * along);
        let x = (p.x - way(s, p.y)) / half;
        let film = smoothstep(1.0 + 0.9 / half, 1.0 - 0.9 / half, abs(x)) * smoothstep(0.0, 0.18, along);
        color = street(l, at + vec2f(-x * x * x * 0.0032, 0.0)) * (1.0 - 0.22 * smoothstep(0.5, 1.0, abs(x))) + l.a * 0.05 * smoothstep(0.55, 0.9, abs(x)) * l.much;
        a = film * s.power;
        // Small beads stay behind.
        let step = r * 1.9;
        let cell = floor(p.y / step);
        for (var k = -1.0; k < 1.5; k += 1.0) {
            let id = cell + k + s.turn * 37.0;
            let big = r * mix(0.12, 0.46, pow(chance(id), 2.2));
            let mid = vec2f(0.0, (cell + k + 0.5 + 0.5 * (chance(id + 3.1) - 0.5)) * step);
            let on = vec2f(way(s, mid.y) + (chance(id + 7.7) - 0.5) * r * 0.5, mid.y);
            if (chance(id + 1.3) < 0.72 && head - on.y > r * 2.2 && on.y > s.uv.w) {
                let b = bead((p - on) * vec2f(1.0, 0.88), big);
                if (b.z > 0.0) {
                    let c = b.z * smoothstep(0.0, 0.35, s.power);
                    color = mix(color, lens(l, at, b.xy), c);
                    a = max(a, c);
                }
            }
        }
    }
    // Drawn out behind, round and heavy in front.
    var q = p - vec2f(way(s, p.y), head);
    let up = max(-q.y, 0.0);
    q.y = select(q.y * 0.98, q.y / (1.12 + s.radius.y), q.y < 0.0);
    q.x *= 1.0 + 0.34 * smoothstep(0.0, r * (1.4 + s.radius.y), up);
    let b = bead(q, r);
    // It throws a soft shadow below itself.
    let shade = smoothstep(r * 1.55, r * 0.7, length(q - vec2f(0.0, r * 0.30))) * 0.34 * (1.0 - b.z);
    color = color * a * (1.0 - shade);
    a = a + shade * (1.0 - a);
    color = mix(color, lens(l, at, b.xy), b.z);
    a = mix(a, 1.0, b.z);
    let all = s.color.a * clip_coverage(s.clip, p) * mask_coverage(s.mask, p);
    return vec4f(color, a) * all;
}

// ----- a low sun over a road of light -----

const NIGHT: vec3f = vec3f(0.035, 0.018, 0.085);
const VIOLET: vec3f = vec3f(0.225, 0.050, 0.330);
const ROSE: vec3f = vec3f(0.930, 0.160, 0.480);
const AMBER: vec3f = vec3f(1.000, 0.560, 0.280);
const GOLD: vec3f = vec3f(1.000, 0.840, 0.420);
const ICE: vec3f = vec3f(0.330, 0.840, 1.000);

// How high the ridge is at `x`, in parts of its largest height, and which way it goes there.
fn ridge(x: f32, seed: f32, bands: array<vec3f, 4>) -> vec2f {
    let n = floor(x);
    var h = array<f32, 2>(0.0, 0.0);
    for (var k = 0; k < 2; k++) {
        let id = n + f32(k);
        let band = i32(abs(id) + seed) % 12;
        let loud = bands[band / 3][band % 3];
        h[k] = (0.30 + 0.70 * chance(id * 1.7 + seed)) * (0.74 + 0.42 * loud);
    }
    return vec2f(mix(h[0], h[1], x - n), h[1] - h[0]);
}
// uv = the height of the horizon, the middle, the radius of the sun and its height above the horizon.
// radius = how far its stripes have come and the kick. power = how bright everything is.
// color2 = twelve bands of the music.
fn dusk(s: Shape, p: vec2f) -> vec4f {
    let sea = s.uv.x;
    let r = s.uv.z;
    let up = clamp((sea - p.y) / sea, 0.0, 1.0);
    let px = G.ppp;
    // The sky.
    var c = mix(VIOLET, NIGHT, smoothstep(0.10, 0.95, up));
    c = mix(c, ROSE * 0.62, 0.72 * exp(-up * 5.2));
    c += AMBER * 0.30 * exp(-up * 15.0);
    // Stars, only where it is dark.
    let cell = floor(p / (34.0 * px));
    let star = chance(dot(cell, vec2f(12.99, 4.14)));
    if (star > 0.62) {
        let on = (cell + 0.15 + 0.7 * vec2f(chance(star * 91.7), chance(star * 57.1))) * 34.0 * px;
        c += vec3f(0.86, 0.82, 1.0) * smoothstep(0.95 * px, 0.2 * px, length(p - on)) * (star - 0.55) * 1.7 * smoothstep(0.30, 0.75, up);
    }
    // The sun with its light around it.
    let q = p - vec2f(s.uv.y, sea - s.uv.w);
    let d = length(q);
    let halo = exp(-max(d - r, 0.0) / (r * 0.42));
    c += mix(ROSE, AMBER, 0.25) * halo * (0.30 + 0.42 * s.radius.y);
    let h = (q.y / r + 1.0) * 0.5;
    var sun = mix(GOLD, ROSE, smoothstep(0.08, 0.80, h));
    // Behind a list it is only an ember: dark gold would turn green.
    sun = mix(mix(ROSE, VIOLET, 0.30), sun, smoothstep(0.25, 1.0, s.power));
    // The stripes get wider to its lower end, and slowly go down.
    let rows = 13.0;
    let y = h * rows - s.radius.x;
    let gap = clamp((h - 0.30) * 1.10, 0.0, 0.62);
    let edge = rows * 0.5 / r * 1.3;
    let f = fract(y);
    let cut = smoothstep(gap + edge, gap - edge, f) * smoothstep(-edge, edge, f) * step(0.001, gap);
    let inside = smoothstep(r + 0.8, r - 0.8, d);
    c = mix(c, sun * (1.0 + 0.16 * s.radius.y), inside * (1.0 - cut * 0.94));
    // Two rows of mountains at both sides, which leave the middle to the sun.
    let bands = array<vec3f, 4>(three(s.color2.x), three(s.color2.y), three(s.color2.z), three(s.color2.w));
    let away = (p.x - s.uv.y) / G.size.x * 2.0;
    // None of them gets higher than this.
    let rows_of = select(2, 0, sea - p.y > sea * 0.35 + 6.0 * px);
    for (var k = 0; k < rows_of; k++) {
        let near = f32(k);
        let wide = mix(11.0, 7.0, near);
        let open = smoothstep(mix(0.20, 0.36, near), 1.05, abs(away));
        let x = away * wide + near * 0.4;
        let m = ridge(x, near * 5.0, bands);
        let tall = sea * mix(0.30, 0.25, near) * open;
        let top = m.x * tall;
        let above = sea - p.y;
        let slope = m.y * tall * wide * 2.0 / G.size.x;
        let off = (above - top) / sqrt(1.0 + slope * slope);
        if (off < 5.0 * px && open > 0.0) {
            let rock = mix(NIGHT * 0.7, VIOLET * mix(0.62, 0.30, near), above / max(top, 1.0)) * (1.0 + 0.10 * sign(-m.y * away));
            c = mix(c, rock, smoothstep(0.7, -0.7, off));
            let line = mix(ROSE, ICE, near * 0.85);
            c += line * (smoothstep(1.1 * px, 0.2 * px, abs(off)) * 0.85 + exp(-abs(off) / (3.0 * px)) * 0.20) * smoothstep(0.02, 0.14, open);
        }
    }
    let a = s.color.a * clip_coverage(s.clip, p) * mask_coverage(s.mask, p);
    return vec4f((mix(NIGHT * 0.8, c, s.power) + grain(p)) * a, a);
}
// uv = the height of the horizon, the middle, how far it has come and the kick. power = how bright.
fn road(s: Shape, p: vec2f) -> vec4f {
    let deep = max(p.y - s.uv.x, 0.5);
    let high = G.size.y - s.uv.x;
    let part = deep / high;
    // Where the point is on the ground.
    let far = 0.30 / part;
    let x = (p.x - s.uv.y) / high * far * 3.1;
    let z = far * 2.6 + s.uv.z;
    // How much ground one pixel covers, so that lines far away get faint and not restless.
    let wx = far * 3.1 / high;
    let wz = far * 2.6 / deep;
    let to = vec2f(0.5) - abs(fract(vec2f(x, z)) - 0.5);
    let size = vec2f(wx, wz);
    let thin = clamp(vec2f(0.016) / size, vec2f(0.75 * G.ppp), vec2f(1.5 * G.ppp));
    let line = smoothstep(thin + 0.6, max(thin - 0.6, vec2f(0.0)), to / size) * clamp(0.40 / size, vec2f(0.0), vec2f(1.0));
    let soft = exp(-to / size / (4.5 * G.ppp)) * clamp(0.16 / size, vec2f(0.0), vec2f(1.0));
    let lit = max(line.x, line.y) + 0.30 * (soft.x + soft.y);
    let mist = exp(-part * 7.0);
    let neon = mix(mix(ROSE, VIOLET * 2.6, 0.42), ROSE, mist);
    var c = mix(NIGHT * 0.55, VIOLET * 0.50, mist);
    c += neon * lit * (0.34 + 0.26 * s.uv.w) * mix(1.0, 0.42, smoothstep(0.1, 0.8, part));
    // The sun lies on it as a lane of light.
    let lane = exp(-pow((p.x - s.uv.y) / (high * (0.30 + 0.35 * part)), 2.0));
    c += mix(AMBER, ROSE, smoothstep(0.0, 0.35, part)) * lane * exp(-part * 5.0) * (0.34 + 0.24 * s.uv.w);
    // The horizon itself.
    c += mix(AMBER, vec3f(1.0), 0.45) * (exp(-deep / (1.3 * G.ppp)) * 0.85 + exp(-deep / (9.0 * G.ppp)) * 0.28);
    let a = s.color.a * clip_coverage(s.clip, p) * mask_coverage(s.mask, p);
    return vec4f((mix(NIGHT * 0.55, c, s.power) + grain(p)) * a, a);
}

@fragment
fn fs_view(in: VOut) -> @location(0) vec4f {
    let s = shapes[in.i];
    switch (s.kind) {
        case FIRE: { return fire(s, in.p); }
        case STREET: { return wet(s, in.p); }
        case SLIDE: { return slide(s, in.p); }
        case DUSK: { return dusk(s, in.p); }
        case ROAD: { return road(s, in.p); }
        default: { return vec4f(0.0); }
    }
}
