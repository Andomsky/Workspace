// Рисование человека. Координаты rest это точка нейтрального лица: по ним кладутся
// брови, веснушки и румянец, поэтому рисунок двигается вместе с формой.

struct Scene {
    view_proj: mat4x4f,
    sun_proj: mat4x4f,
    eye: vec4f,        // камера; w: время
    skin: vec4f,       // w: румянец
    lips: vec4f,       // w: сила цвета
    hair: vec4f,       // w: насколько закрыты веки
    iris: vec4f,       // w: размер точек модели относительно обычного
    shirt: vec4f,
    trousers: vec4f,
    boots: vec4f,
    trim: vec4f,
    brow: vec4f,       // половина толщины, изгиб, наклон, длина
    brow_more: vec4f,  // промежуток, закраска кожи под волосами, завиток, пушистость
    marks: vec4f,      // веснушки, родинки, рисунок родинок, щетина
    age: vec4f,        // крупные морщины, мелкие морщины, 0, пигментные пятна
    gaze: vec4f,       // взгляд в координатах головы
    sky_top: vec4f,
    sky_bottom: vec4f,
};

@group(0) @binding(0) var<uniform> scene: Scene;
@group(0) @binding(1) var<uniform> bones: array<mat4x4f, 64>;
@group(1) @binding(0) var shadow_map: texture_depth_2d;
@group(1) @binding(1) var shadow_sampler: sampler_comparison;

const SUN = vec3f(0.46, 0.62, 0.64);
const SUN_COLOR = vec3f(1.30, 1.20, 1.06);
const FILL_COLOR = vec3f(0.26, 0.30, 0.36);
const RIM_COLOR = vec3f(0.55, 0.68, 0.85);

struct Vertex {
    @location(0) position: vec3f,
    @location(1) normal: vec3f,
    @location(2) rest: vec3f,
    @location(3) bone: vec4u,
    @location(4) weight: vec4f,
    @location(5) masks: vec4f,
    @location(6) edge: f32,
    @location(7) blink: vec3f,
};

struct Pixel {
    @builtin(position) clip: vec4f,
    @location(0) world: vec3f,
    @location(1) normal: vec3f,
    @location(2) rest: vec3f,
    @location(3) masks: vec4f,
    @location(4) edge: f32,
};

fn pose(v: Vertex) -> mat4x4f {
    return bones[v.bone.x] * v.weight.x + bones[v.bone.y] * v.weight.y
         + bones[v.bone.z] * v.weight.z + bones[v.bone.w] * v.weight.w;
}

@vertex
fn vs_body(v: Vertex) -> Pixel {
    let m = pose(v);
    let world = m * vec4f(v.position + v.blink * scene.hair.w * scene.iris.w, 1.0);
    var out: Pixel;
    out.clip = scene.view_proj * world;
    out.world = world.xyz;
    out.normal = (m * vec4f(v.normal, 0.0)).xyz;
    out.rest = v.rest;
    out.masks = v.masks;
    out.edge = v.edge;
    return out;
}

@vertex
fn vs_shadow(v: Vertex) -> @builtin(position) vec4f {
    return scene.sun_proj * pose(v) * vec4f(v.position, 1.0);
}

// --- Свет ---------------------------------------------------------------------------

fn shadow(world: vec3f, n: vec3f) -> f32 {
    let p = scene.sun_proj * vec4f(world + n * 0.06, 1.0);
    let uv = p.xy * vec2f(0.5, -0.5) + 0.5;
    if (any(uv < vec2f(0.0)) || any(uv > vec2f(1.0))) { return 1.0; }
    let step = 1.0 / 2048.0;
    var sum = 0.0;
    for (var x = -1.5; x <= 1.5; x += 1.0) {
        for (var y = -1.5; y <= 1.5; y += 1.0) {
            sum += textureSampleCompareLevel(shadow_map, shadow_sampler, uv + vec2f(x, y) * step * 1.3, p.z - 0.0008);
        }
    }
    return sum / 16.0;
}

fn tone(c: vec3f) -> vec3f {
    // Мягко сжимает светлое, чтобы лоб и нос не выгорали в белый.
    let x = c * 0.92;
    return x * (1.0 + x * 0.18) / (1.0 + x * 0.62);
}

struct Surface {
    color: vec3f,
    /// На сколько свет заходит в тень, по каналам: у кожи тень теплее.
    wrap: vec3f,
    gloss: f32,
    shine: f32,
    ao: f32,
};

fn lit(s: Surface, normal: vec3f, world: vec3f) -> vec3f {
    let n = normalize(normal);
    let v = normalize(scene.eye.xyz - world);
    let sun = normalize(SUN);
    let shade = shadow(world, n);
    let d = dot(n, sun);
    let key = max((vec3f(d) + s.wrap) / (1.0 + s.wrap), vec3f(0.0)) * mix(vec3f(shade), vec3f(1.0), s.wrap * 0.35);
    let front = max(dot(n, normalize(v + vec3f(0.0, 0.25, 0.0))), 0.0);
    let sky = mix(vec3f(0.20, 0.175, 0.165), vec3f(0.40, 0.44, 0.50), n.y * 0.5 + 0.5);
    let rim = pow(1.0 - max(dot(n, v), 0.0), 3.5) * max(dot(n, normalize(vec3f(-0.7, 0.35, -0.55))) + 0.35, 0.0);
    let h = normalize(sun + v);
    let spec = pow(max(dot(n, h), 0.0), s.shine) * s.gloss * shade;
    let body = s.color * (key * SUN_COLOR * 0.95 + (sky + front * FILL_COLOR) * s.ao);
    return tone(body + vec3f(spec) + RIM_COLOR * rim * 0.55 * s.ao);
}

// --- Шум ----------------------------------------------------------------------------

fn hash(p: vec2f) -> f32 {
    var q = fract(vec3f(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn noise(p: vec2f) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2f(1.0, 0.0)), u.x), mix(hash(i + vec2f(0.0, 1.0)), hash(i + vec2f(1.0, 1.0)), u.x), u.y);
}

fn hash3(p: vec3f) -> f32 {
    var q = fract(p * 0.1031);
    q += dot(q, q.zyx + 31.32);
    return fract((q.x + q.y) * q.z);
}

fn noise3(p: vec3f) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let e = vec2f(0.0, 1.0);
    return mix(mix(mix(hash3(i + e.xxx), hash3(i + e.yxx), u.x), mix(hash3(i + e.xyx), hash3(i + e.yyx), u.x), u.y),
               mix(mix(hash3(i + e.xxy), hash3(i + e.yxy), u.x), mix(hash3(i + e.xyy), hash3(i + e.yyy), u.x), u.y), u.z);
}

fn spot(p: vec2f, centre: vec2f, size: vec2f) -> f32 {
    let d = (p - centre) / size;
    return exp(-dot(d, d));
}

// --- Кожа ---------------------------------------------------------------------------

fn freckles(p: vec2f) -> f32 {
    let amount = scene.marks.x;
    let where_ = spot(vec2f(abs(p.x), p.y), vec2f(0.24, 7.10), vec2f(0.34, 0.20))
               + spot(p, vec2f(0.0, 7.14), vec2f(0.14, 0.16)) + 0.30 * spot(p, vec2f(0.0, 7.85), vec2f(0.5, 0.25));
    let grid = p * 24.0;
    var out = 0.0;
    for (var x = -1.0; x <= 1.0; x += 1.0) {
        for (var y = -1.0; y <= 1.0; y += 1.0) {
            let cell = floor(grid) + vec2f(x, y);
            let seed = vec2f(hash(cell), hash(cell + 17.3));
            let d = distance(grid, cell + 0.2 + 0.6 * seed);
            let size = 0.13 + 0.22 * hash(cell + 5.1);
            out = max(out, (1.0 - smoothstep(size * 0.55, size, d)) * step(hash(cell + 9.7), amount * min(where_, 1.0) * 1.05));
        }
    }
    return out;
}

fn moles(p: vec2f) -> f32 {
    var places = array<vec2f, 8>(vec2f(0.17, 6.89), vec2f(-0.40, 6.98), vec2f(0.30, 6.55), vec2f(-0.13, 6.45),
                                 vec2f(0.52, 7.30), vec2f(-0.30, 7.78), vec2f(0.44, 7.02), vec2f(-0.27, 6.68));
    let count = scene.marks.y * 6.0;
    let shift = u32(scene.marks.z * 7.99);
    var out = 0.0;
    for (var i = 0u; i < 6u; i++) {
        var c = places[(i * 3u + shift) % 8u];
        if (((i + shift) & 1u) == 1u) { c.x = -c.x; }
        let on = clamp(count - f32(i), 0.0, 1.0);
        let size = (0.016 + 0.009 * hash(vec2f(f32(i), f32(shift)))) * (0.4 + 0.6 * on);
        out = max(out, (1.0 - smoothstep(size * 0.7, size, distance(p, c))) * step(0.02, on));
    }
    return out;
}

/// Сколько брови в этой точке, 0..1.
fn brow(p: vec3f) -> f32 {
    if (p.z < 0.75 || abs(p.y - 7.6) > 0.35) { return 0.0; }
    let x = abs(p.x);
    let start = 0.045 + scene.brow_more.x;
    let end = start + 0.44 * scene.brow.w;
    let u = (x - start) / (end - start);
    if (u < -0.05 || u > 1.05) { return 0.0; }
    let t = clamp(u, 0.0, 1.0);
    // Внутренний край чуть ниже, вершина на двух третях, хвост опускается.
    let line = 7.520 + 0.062 * smoothstep(0.0, 0.62, t) - 0.050 * smoothstep(0.62, 1.0, t)
             + scene.brow.y * (sin(3.1416 * pow(t, 0.75)) - 0.35) + scene.brow.z * (t - 0.45);
    let half = scene.brow.x * (0.55 + 0.45 * smoothstep(0.0, 0.30, t)) * (1.0 - 0.88 * smoothstep(0.42, 0.98, t));
    let strokes = noise(vec2f(x * 90.0 - (p.y - line) * 70.0, (p.y - line) * 20.0));
    let ends = smoothstep(-0.05, 0.14, u + 0.10 * (strokes - 0.5)) * (1.0 - smoothstep(0.78, 0.97, u));
    let d = abs(p.y - line);
    return ends * (1.0 - smoothstep(half * (0.35 + 0.40 * strokes), half * (0.80 + 0.40 * strokes) + 0.005, d));
}

/// Ломаная по пяти точкам.
fn table(x: f32, xs: array<f32, 5>, ys: array<f32, 5>) -> f32 {
    var a = xs;
    var b = ys;
    var y = b[0];
    for (var i = 0; i < 4; i++) { y = mix(y, b[i + 1], clamp((x - a[i]) / (a[i + 1] - a[i]), 0.0, 1.0)); }
    return y;
}

/// Зона роста волос: больше 0 внутри. Те же числа, что в инструменты/модель/hair.py.
fn hairline(p: vec3f) -> f32 {
    let front = table(abs(p.x), array(0.0, 0.30, 0.50, 0.62, 0.72), array(8.00, 7.97, 7.86, 7.70, 7.50));
    let temple = table(p.z, array(0.45, 0.62, 0.80, 0.95, 1.10), array(7.02, 7.12, 7.42, 7.62, 8.0));
    let nape = table(p.z, array(-0.6, -0.2, 0.15, 0.40, 0.41), array(6.72, 6.70, 6.92, 7.30, 7.30));
    return p.y - select(select(nape, temple, p.z > 0.42), front, p.z > 0.95);
}

/// Зона бороды.
fn beardline(p: vec3f) -> f32 {
    let x = abs(p.x);
    let top = table(x, array(0.22, 0.34, 0.50, 0.66, 0.78), array(6.88, 6.80, 6.92, 7.12, 7.30));
    let under = table(p.z, array(0.2, 0.6, 1.0, 1.1, 1.2), array(6.45, 6.28, 6.12, 6.12, 6.12));
    let lips = length(vec2f(x / 0.27, (p.y - 6.70) / 0.125)) - 1.0;
    return min(min(top - p.y, p.y - under), min(p.z - 0.30, lips * 0.15));
}

/// Одна бороздка: наклон нормали поперёк линии и тень на дне.
fn crease(d: f32, width: f32, strength: f32) -> vec2f {
    let x = d / width;
    return vec2f(x, 1.0) * exp(-x * x) * strength;
}

/// Морщины. Возвращает сдвиг нормали и тень.
fn wrinkles(p: vec3f) -> vec4f {
    let coarse = scene.age.x;
    let fine = scene.age.y;
    if (coarse + fine < 0.01 || p.z < 0.2) { return vec4f(0.0); }
    let x = abs(p.x);
    let late = smoothstep(0.5, 1.6, coarse);
    var bend = vec3f(0.0);
    var dark = 0.0;
    for (var i = 0; i < 4; i++) {                                              // лоб
        let y0 = 7.77 + 0.078 * f32(i) + 0.02 * sin(p.x * 7.0 + f32(i) * 2.0) - x * x * 0.06;
        let c = crease(p.y - y0, 0.016, (1.0 - smoothstep(0.28, 0.50, x)) * select(0.8 - 0.12 * f32(i), late * 0.6, i == 3));
        bend.y += c.x;
        dark += c.y;
    }
    let frown = crease(x - 0.055 - 0.02 * (p.y - 7.5), 0.012, smoothstep(7.43, 7.49, p.y) * (1.0 - smoothstep(7.54, 7.63, p.y)) * (0.18 + 0.30 * late));
    let fold = crease(x - (0.215 + (6.98 - p.y) * 0.42), 0.020, smoothstep(6.55, 6.70, p.y) * (1.0 - smoothstep(6.90, 7.02, p.y)) * (0.35 + 0.45 * late)); // от носа к губам
    let jowl = crease(x - (0.245 + (6.70 - p.y) * 0.22), 0.018, smoothstep(6.32, 6.42, p.y) * (1.0 - smoothstep(6.60, 6.70, p.y)) * 0.7 * late);
    bend.x += (frown.x + fold.x + jowl.x) * select(-1.0, 1.0, p.x > 0.0);
    dark += frown.y + fold.y + jowl.y;
    bend *= coarse;
    dark *= coarse;

    // Мелкие: лучики у глаз, чёрточки над губой, сетка на щеках.
    let corner = vec2f(x - 0.47, p.y - 7.375);
    let r = length(corner);
    let angle = atan2(corner.y, corner.x);
    let fan = sin(angle * 9.0) * smoothstep(0.02, 0.07, r) * (1.0 - smoothstep(0.12, 0.20 + 0.10 * min(fine, 1.0), r)) * (1.0 - smoothstep(0.6, 1.0, abs(angle)));
    dark += max(-fan, 0.0) * 0.6 * (0.4 * coarse + fine);
    let mouth = spot(p.xy, vec2f(0.0, 6.76), vec2f(0.28, 0.17)) * smoothstep(0.35, 0.8, fine);
    dark += mouth * smoothstep(0.55, 0.85, noise(vec2f(p.x * 46.0, p.y * 5.0))) * 0.8;
    // Сетка: два слоя тонких косых линий, искривлённых шумом.
    let warp = noise3(p * 6.0) * 2.4;
    let net = pow(abs(sin(p.y * 62.0 + p.x * 21.0 + warp * 3.0)), 7.0) + pow(abs(sin(p.y * 40.0 - x * 55.0 + warp * 4.0)), 7.0);
    let cheeks = smoothstep(0.18, 0.40, x) * smoothstep(5.7, 6.3, p.y) * (1.0 - smoothstep(7.5, 7.9, p.y));
    dark += net * 0.20 * smoothstep(0.15, 1.1, fine) * fine * (0.35 + 0.65 * cheeks);
    let crepe = vec2f(noise3(p * 26.0) - 0.5, noise3(p * 26.0 + 19.0) - 0.5);
    bend += vec3f(crepe * 0.55 * fine, 0.0) * smoothstep(5.6, 6.2, p.y);
    return vec4f(bend * 0.55, dark * 0.30);
}

/// Пигментные пятна: проступают по одному, растут и темнеют с годами.
fn age_spots(p: vec3f) -> f32 {
    let k = scene.age.w;
    if (k <= 0.0) { return 0.0; }
    let where_ = 0.55 + 0.45 * smoothstep(0.20, 0.60, abs(p.x));               // на висках раньше
    let edge = mix(0.90, 0.62, k * where_);
    let blots = smoothstep(edge, edge + 0.10, noise3(p * 7.5)) * mix(1.0, smoothstep(0.25, 0.60, noise3(p * 23.0)), 0.7);
    return blots * (0.25 + 0.75 * k) * smoothstep(6.2, 7.0, p.y);
}

@fragment
fn fs_skin(in: Pixel) -> @location(0) vec4f {
    let p = in.rest;
    let face = p.y > 5.9 && abs(p.x) < 1.2;
    var color = scene.skin.rgb;
    var gloss = 0.10;
    var normal = normalize(in.normal);
    let side = vec2f(abs(p.x), p.y);
    if (face) {
        let warm = scene.skin.w * (spot(side, vec2f(0.40, 7.00), vec2f(0.20, 0.16)) * 0.75 + spot(p.xy, vec2f(0.0, 7.03), vec2f(0.12, 0.10)) * 0.65
                 + in.masks.z * 0.55 + spot(p.xy, vec2f(0.0, 6.42), vec2f(0.16, 0.10)) * 0.25);
        color *= mix(vec3f(1.0), vec3f(1.10, 0.66, 0.62), clamp(warm, 0.0, 0.9));
        color *= mix(vec3f(1.0), vec3f(0.88, 0.76, 0.76), in.masks.y * 0.55);
        color *= 1.0 - 0.10 * spot(side, vec2f(0.20, 7.28), vec2f(0.10, 0.05));
        let lips = smoothstep(0.30, 0.62, in.masks.x) * step(0.9, p.z);
        color = mix(color, scene.lips.rgb, lips * scene.lips.w);
        // Линия между губами.
        color *= 1.0 - 0.55 * lips * exp(-pow((p.y - 6.755 - 0.10 * p.x * p.x) / 0.012, 2.0));
        gloss = mix(gloss, 0.26, lips);
        color *= mix(vec3f(1.0), vec3f(0.62, 0.42, 0.32), freckles(p.xy) * step(0.5, p.z) * (1.0 - lips) * 0.62);
        color *= mix(vec3f(1.0), vec3f(0.30, 0.19, 0.16), moles(p.xy) * step(0.3, p.z) * 0.9);
        let lines = wrinkles(p);
        normal = normalize(normal + lines.xyz);
        color *= 1.0 - min(lines.w, 0.75);
        color *= mix(vec3f(1.0), vec3f(0.70, 0.54, 0.44), age_spots(p) * (1.0 - lips) * 0.75);
        let dots = 0.55 + 0.45 * smoothstep(0.35, 0.65, noise(p.xy * 130.0 + p.z * 40.0));
        let stubble = scene.marks.w * smoothstep(-0.02, 0.09, beardline(p)) * (1.0 - lips);
        color = mix(color, scene.hair.rgb * 0.55 + scene.skin.rgb * 0.18, stubble * dots * 0.62);
        // Кожа под причёской: чтобы между прядями не светилась лысина.
        let scalp = scene.brow_more.y * smoothstep(-0.03, 0.07, hairline(p) + 0.05 * (dots - 0.8));
        color = mix(color, scene.hair.rgb * 0.60, scalp * 0.92);
        gloss *= 1.0 - max(stubble * 0.6, scalp);
        let b = brow(p);
        color = mix(color, scene.hair.rgb * 0.62, b * 0.94);
        gloss *= 1.0 - b;
    }
    let s = Surface(color, vec3f(0.42, 0.22, 0.17), gloss, 26.0, in.masks.w);
    return vec4f(lit(s, normal, in.world), 1.0);
}

// --- Глаза --------------------------------------------------------------------------

@fragment
fn fs_eye(in: Pixel) -> @location(0) vec4f {
    let centre = vec3f(sign(in.rest.x) * 0.289, 7.383, 1.18);
    let d = normalize(in.rest - centre);
    let gaze = normalize(scene.gaze.xyz);
    let a = acos(clamp(dot(d, gaze), -1.0, 1.0));
    let across = d - gaze * dot(d, gaze);
    let angle = atan2(across.y, across.x);
    let white = vec3f(0.86, 0.83, 0.80);
    let rays = 0.82 + 0.36 * noise(vec2f(angle * 9.0, a * 4.0));
    let depth = smoothstep(0.14, 0.60, a);
    var iris = scene.iris.rgb * mix(1.55, 0.62, depth) * rays;
    iris *= 1.0 + 0.55 * smoothstep(0.2, -0.9, sin(angle)) * (1.0 - depth);   // снизу светлее
    iris = mix(iris, vec3f(0.012, 0.010, 0.012), 1.0 - smoothstep(0.215, 0.255, a));
    iris = mix(iris, iris * 0.30, smoothstep(0.50, 0.60, a));
    let color = mix(iris, white, smoothstep(0.585, 0.635, a));
    // Верхнее веко бросает тень на глаз.
    let lid = 1.0 - 0.62 * smoothstep(7.375, 7.445, in.rest.y) - 0.18 * smoothstep(0.10, 0.15, abs(in.rest.x - centre.x));
    let s = Surface(color * lid, vec3f(0.35), 0.0, 1.0, 1.0);
    let n = normalize(in.normal);
    var out = lit(s, n, in.world);
    let v = normalize(scene.eye.xyz - in.world);
    let up = normalize(vec3f(0.30, 0.42, 0.0) + v);
    let glint = smoothstep(0.9925, 0.9965, dot(n, up)) * step(a, 0.72);
    let soft = smoothstep(0.985, 0.998, dot(n, normalize(vec3f(-0.22, -0.22, 0.0) + v))) * 0.16;
    out = mix(out, vec3f(0.96), glint * 0.92) + soft * lid;
    return vec4f(out, 1.0);
}

@fragment
fn fs_lash(in: Pixel) -> @location(0) vec4f {
    let s = Surface(mix(scene.hair.rgb * 0.22, vec3f(0.018, 0.014, 0.013), 0.65), vec3f(0.2), 0.0, 1.0, 1.0);
    return vec4f(lit(s, in.normal, in.world), 1.0);
}

// --- Волосы --------------------------------------------------------------------------

struct HairPixel {
    @builtin(position) clip: vec4f,
    @location(0) world: vec3f,
    @location(1) normal: vec3f,
    @location(2) rest: vec3f,
    @location(3) look: vec4f,      // доля от корня, оттенок пряди, тень в складках
    @location(4) tangent: vec3f,
    @location(5) strand: vec3f,    // то же направление у нейтрального человека
};

@vertex
fn vs_hair(v: Vertex) -> HairPixel {
    let m = pose(v);
    let world = m * vec4f(v.position, 1.0);
    var out: HairPixel;
    out.clip = scene.view_proj * world;
    out.world = world.xyz;
    out.normal = (m * vec4f(v.normal, 0.0)).xyz;
    out.rest = v.rest;
    out.look = v.masks;
    out.tangent = (m * vec4f(v.blink, 0.0)).xyz;
    out.strand = v.blink;
    return out;
}

@fragment
fn fs_hair(in: HairPixel) -> @location(0) vec4f {
    let n = normalize(in.normal);
    let t = normalize(in.tangent - n * dot(in.tangent, n) + vec3f(1e-4));
    let curl = scene.brow_more.z;
    let fuzz = scene.brow_more.w;
    // Волоски: шум, размазанный вдоль пряди. У кудрявых направление виляет,
    // у афро и ёжика размазывать нечего, остаётся зернистость.
    var s = normalize(in.strand + vec3f(1e-4));
    let side = normalize(cross(s, select(vec3f(0.0, 1.0, 0.0), vec3f(1.0, 0.0, 0.0), abs(s.y) > 0.7)));
    s = normalize(s + side * sin(dot(in.rest, vec3f(9.0, 31.0, 13.0)) + in.look.y * 9.0) * curl * 0.9);
    var fine = 0.0;
    for (var k = -4.0; k <= 4.0; k += 1.0) {
        fine += noise3(in.rest * vec3f(61.0, 57.0, 59.0) + s * k * 0.95);
    }
    fine = clamp((fine / 9.0 - 0.5) * 2.0 + 0.5, 0.0, 1.0);
    let grain = noise3(in.rest * 38.0) * 0.6 + noise3(in.rest * 77.0) * 0.4;
    // Издалека волоски мельче пикселя: гасим их, чтобы не рябило.
    let near = 1.0 - smoothstep(0.25, 0.9, length(fwidth(in.rest)) * 40.0);
    let detail = mix(0.5, mix(fine, grain, fuzz), near);
    let across = normalize(cross(n, t));
    let normal = normalize(n + (across * (1.0 - fuzz) + (across + t) * fuzz) * (detail - 0.5) * 0.75);
    var color = scene.hair.rgb * (0.74 + 0.40 * in.look.y) * mix(0.80, 1.12, in.look.x) * (0.72 + 0.56 * detail);
    let ao = in.look.z;
    let surface = Surface(color * mix(0.55, 1.0, ao), vec3f(0.22), 0.0, 1.0, ao);
    var out = lit(surface, normal, in.world);
    let v = normalize(scene.eye.xyz - in.world);
    let h = normalize(normalize(SUN) + v);
    let along = dot(normalize(t + n * (detail - 0.5) * 0.5), h);
    let ring = sqrt(max(1.0 - along * along, 0.0));
    let light = max(dot(n, normalize(SUN)) + 0.25, 0.0) * shadow(in.world, n) * ao * (1.0 - 0.75 * fuzz);
    out += (pow(ring, 70.0) * 0.075 * vec3f(1.0, 0.95, 0.88) + pow(ring, 14.0) * 0.11 * sqrt(scene.hair.rgb)) * light;
    return vec4f(out, 1.0);
}

// --- Одежда -------------------------------------------------------------------------

fn cloth(color: vec3f, in: Pixel, gloss: f32) -> vec4f {
    let weave = 0.965 + 0.07 * noise(in.rest.xy * 34.0 + in.rest.z * 21.0);
    let s = Surface(color * weave, vec3f(0.16), gloss, 18.0, in.masks.w);
    return vec4f(lit(s, in.normal, in.world), 1.0);
}

@fragment
fn fs_shirt(in: Pixel) -> @location(0) vec4f {
    let band = 1.0 - smoothstep(0.125, 0.135, in.edge);
    let line = smoothstep(0.165, 0.172, in.edge) * (1.0 - smoothstep(0.19, 0.197, in.edge));
    return cloth(mix(scene.shirt.rgb, scene.trim.rgb, max(band, line)), in, 0.02);
}

@fragment
fn fs_trousers(in: Pixel) -> @location(0) vec4f {
    let y = in.rest.y;
    let boot = 1.0 - smoothstep(-5.56, -5.54, y);
    var color = mix(scene.trousers.rgb, scene.boots.rgb, boot);
    color *= 1.0 - 0.28 * boot * smoothstep(-5.86, -5.84, y);                 // отворот
    color = mix(color, scene.boots.rgb * 0.35, 1.0 - smoothstep(-8.06, -8.04, y)); // подошва
    return cloth(color, in, 0.02 + 0.10 * boot);
}

@fragment
fn fs_belt(in: Pixel) -> @location(0) vec4f {
    let buckle = step(abs(in.rest.x), 0.17) * step(0.0, in.rest.z);
    let hole = step(abs(in.rest.x), 0.085);
    let color = mix(scene.boots.rgb * 0.8, vec3f(0.62, 0.47, 0.22), buckle * (1.0 - hole));
    return cloth(color, in, 0.10 + 0.4 * buckle * (1.0 - hole));
}

// --- Пол и фон ----------------------------------------------------------------------

struct Flat {
    @builtin(position) clip: vec4f,
    @location(0) at: vec3f,
};

fn sky(uv: vec2f) -> vec3f {
    let c = uv - vec2f(0.5, 0.44);
    return mix(scene.sky_top.rgb, scene.sky_bottom.rgb, smoothstep(0.0, 1.0, uv.y)) * (1.10 - 0.55 * dot(c, c));
}

@vertex
fn vs_sky(@builtin(vertex_index) i: u32) -> Flat {
    let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    var out: Flat;
    out.clip = vec4f(p * 2.0 - 1.0, 1.0, 1.0);
    out.at = vec3f(p.x, 1.0 - p.y, 0.0);
    return out;
}

@fragment
fn fs_sky(in: Flat) -> @location(0) vec4f {
    let grain = (hash(in.clip.xy) - 0.5) / 255.0;                             // без полос на градиенте
    return vec4f(sky(in.at.xy) + grain, 1.0);
}

@vertex
fn vs_floor(@builtin(vertex_index) i: u32) -> Flat {
    var corners = array<vec2f, 6>(vec2f(-1.0, -1.0), vec2f(-1.0, 1.0), vec2f(1.0, 1.0), vec2f(-1.0, -1.0), vec2f(1.0, 1.0), vec2f(1.0, -1.0));
    let at = vec3f(corners[i].x, 0.0, corners[i].y) * 9.0;
    var out: Flat;
    out.clip = scene.view_proj * vec4f(at, 1.0);
    out.at = at;
    return out;
}

@fragment
fn fs_floor(in: Flat) -> @location(0) vec4f {
    let r = length(in.at.xz);
    let disc = 1.0 - smoothstep(4.0, 4.06, r);
    let ring = smoothstep(3.72, 3.76, r) * (1.0 - smoothstep(3.84, 3.88, r));
    let shade = 1.0 - shadow(in.at, vec3f(0.0, 1.0, 0.0));
    let contact = exp(-dot(in.at.xz, in.at.xz) * 0.9);
    let base = scene.sky_bottom.rgb * (1.18 + 0.30 * ring);
    let dark = 1.0 - 0.42 * shade - 0.30 * contact * (1.0 - shade);
    return vec4f(base * dark, disc);
}
