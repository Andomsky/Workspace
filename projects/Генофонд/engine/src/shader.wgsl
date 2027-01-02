// Рисование человека. Координаты rest это точка нейтрального лица: по ним кладутся
// брови, веснушки и румянец, поэтому рисунок двигается вместе с формой.

struct Scene {
    view_proj: mat4x4f,
    sun_proj: mat4x4f,
    sun: vec4f,        // откуда светит солнце; w: поворот камеры
    eye: vec4f,        // камера; w: время
    skin: vec4f,       // w: румянец
    lips: vec4f,       // w: сила цвета
    hair: vec4f,       // w: насколько закрыты веки
    iris: vec4f,       // w: размер точек модели относительно обычного
    shirt: vec4f,      // w: одет
    trousers: vec4f,   // w: в коротких штанах
    boots: vec4f,      // w: насколько велик живот
    trim: vec4f,       // w: в короткой рубахе
    brow: vec4f,       // длина брови и половина ширины её полоски в миллиметрах, подправлена ли, взрослый ли мужчина
    hairline: vec4f,   // закраска кожи под волосами, место пробора (9: нет), щетина вокруг причёски; w: насколько родинки бледно-розовые
    marks: vec4f,      // веснушки, закраска под бородой, место отметин, закраска под усами
    age: vec4f,        // крупные морщины, мелкие морщины, сколько родинок, пигментные пятна
    gaze: vec4f,       // взгляд в координатах головы; w: вид ресниц
    sky_top: vec4f,    // w: во сколько раз радужка крупнее для своего глаза, у детей больше 1
    sky_bottom: vec4f, // w: насколько густы брови, у малышей меньше
    flesh: vec4f,      // костлявость старых рук, соски у взрослых мужчин, детский комбинезон, есть ли волосы на теле
    pelt: array<vec4f, 2>, // волосы на теле: грудь, дорожка, живот, спина; руки, ноги, насколько голова запрокинута над согнутой спиной, белые брови альбиноса
    squint: vec4f,     // косоглазие: на сколько ещё повёрнут правый глаз и левый
    freckles: array<vec4f, 2>, // сколько веснушек: нос, щёки, лоб, подбородок; тело, доля седины, щетина на лице, насколько глаза альбиноса просвечивают красным
    brow_half: array<vec4f, 2>, // половина толщины брови, мм, на восьми равных шагах от носа к виску (engine/src/brow.rs)
    // Витилиго (engine/src/marks.rs): предел, сторона, размах неровностей, сколько очагов; очаги; рисунок края.
    patch_reach: vec4f,
    patch_centres: array<vec4f, 20>,
    patch_cloud: vec4f,
    moles: array<vec4f, 64>, // родинки: место на нейтральном теле, радиус
};

@group(0) @binding(0) var<uniform> scene: Scene;
@group(0) @binding(1) var<uniform> bones: array<mat4x4f, 76>;
@group(1) @binding(0) var shadow_map: texture_depth_2d;
@group(1) @binding(1) var shadow_sampler: sampler_comparison;
@group(1) @binding(2) var wrinkle_map: texture_2d<f32>;
@group(1) @binding(3) var wrinkle_sampler: sampler;
@group(1) @binding(4) var lash_art: texture_2d_array<f32>;
@group(1) @binding(5) var root_map: texture_2d<f32>;
@group(1) @binding(6) var anatomy_map: texture_2d<f32>;

const SUN_COLOR = vec3f(1.62, 1.42, 1.17);
const FILL_COLOR = vec3f(0.12, 0.145, 0.19);
/// Слабый свет с дальней стороны сбоку: он отделяет тело от фона.
const BEHIND = vec3f(-0.66, 0.34, -0.67);
const BEHIND_COLOR = vec3f(0.36, 0.41, 0.48);
/// Седой волос и доля волос, которая седеет. Те же числа в engine/src/look.rs.
const GRAY = vec3f(0.60, 0.59, 0.58);
const GRAYED = 0.95;

struct Vertex {
    @location(0) position: vec3f,
    @location(1) normal: vec3f,
    @location(2) rest: vec3f,
    @location(3) bone: vec4u,
    @location(4) weight: vec4f,
    @location(5) masks: vec4f,
    @location(6) edge: f32,
    @location(7) tangent: vec3f,
    @location(8) cover: vec4f,      // закрыто одеждой, короткими штанами, короткой рубахой; w: живот
    @location(9) closing: vec3f,
    @location(10) closed_normal: vec4f,
    @location(11) soft: vec4f,      // живот: держит таз, мнётся о бедро, качается без одежды и под ней
    @location(12) give: vec4f,      // насколько глубоко точка может промяться; держит ли её таз в одежде; видны ли кости и мышцы
};

struct Pixel {
    @builtin(position) clip: vec4f,
    @location(0) world: vec3f,
    @location(1) normal: vec3f,
    @location(2) rest: vec3f,
    @location(3) masks: vec4f,
    @location(4) edge: f32,
    /// Точка на теле этого человека до позы. По ней идёт сетка пикселей: на большом животе их
    /// больше, а не каждый крупнее.
    @location(5) local: vec3f,
    @location(6) under: vec2f,      // насколько под кожей видны кости и мышцы
};

fn pose(v: Vertex) -> mat4x4f {
    let by_pelvis = select(v.soft.x, v.give.y, scene.shirt.w > 0.5);
    return held(v.bone.x, by_pelvis) * v.weight.x + held(v.bone.y, by_pelvis) * v.weight.y
         + held(v.bone.z, by_pelvis) * v.weight.z + held(v.bone.w, by_pelvis) * v.weight.w;
}

/// Живот за ногой не ходит: бедро (3 и 4) в нём заменяет таз (1). Номера те же, что в pose.rs.
fn held(bone: u32, by_pelvis: f32) -> mat4x4f {
    if (by_pelvis > 0.0 && (bone == 3u || bone == 4u)) { return bones[bone] * (1.0 - by_pelvis) + bones[1] * by_pelvis; }
    return bones[bone];
}

/// Мягкое тело, то же самое считает `Yield` в flesh.rs. После костей в буфере лежат два бедра
/// (наружу, вниз, вперёд, сустав; четвёртые числа это размеры), сетка высот бедра 8 на 8 и сдвиги живота.
const FLESH = 60u;
const SLIDE = 0.10;
/// Под туникой ещё штаны, и чем ближе к колену, тем они свободнее: на столько она дальше от бедра.
const OVER_TROUSERS = vec2f(0.12, 0.45);

struct Yielded { world: vec3f, normal: vec3f };

fn thigh_height(row: u32, column: u32) -> f32 {
    let i = row * 8u + column;
    return bones[FLESH + 2u + i / 16u][(i / 4u) % 4u][i % 4u];
}

fn yielded(v: Vertex, at: vec3f, turned_to: vec3f) -> Yielded {
    let dressed = scene.shirt.w > 0.5;
    let loose = select(v.soft.z, v.soft.w, dressed);
    let swing = bones[FLESH + 6u];
    var moved = swing[0].xyz * loose + swing[1].xyz * loose * loose;
    var n = turned_to;
    if (dressed || v.soft.w > 0.995) {
        // Ткань: тело толкает её наружу, а вдоль себя почти не тянет, скользит под ней. Наружу это от середины
        // живота, а не по нормали: у складок нормали смотрят в разные стороны, и ткань там разъезжалась бы.
        let out = normalize(at - swing[2].xyz);
        moved = moved * SLIDE + out * dot(out, moved) * (1.0 - SLIDE);
    }
    var p = at + moved;
    // Кожу под туникой нога не поднимает: под ремнём ткань за ней не идёт, и кожа вылезла бы сквозь подол.
    let pressed = v.soft.y * (1.0 - v.cover.x * scene.shirt.w);
    if (pressed <= 0.0) { return Yielded(p, n); }
    let ease = swing[0].w;
    for (var k = 0u; k < 2u; k++) {
        let t = bones[FLESH + k];
        let d = p - t[3].xyz;
        let u = (dot(d, t[0].xyz) / t[0].w + 1.0) * 3.5;
        let w = (dot(d, t[1].xyz) / t[1].w + 0.30) / 1.20 * 7.0;
        let on = clamp(min(u + 0.5, 7.5 - u), 0.0, 0.5) * clamp(min(w + 0.5, 7.5 - w), 0.0, 0.5) * 4.0;
        if (on <= 0.0) { continue; }
        let cell = clamp(vec2f(u, w), vec2f(0.0), vec2f(6.999));
        let c = u32(cell.x);
        let r = u32(cell.y);
        let height = mix(mix(thigh_height(r, c), thigh_height(r, c + 1u), fract(cell.x)), mix(thigh_height(r + 1u, c), thigh_height(r + 1u, c + 1u), fract(cell.x)), fract(cell.y));
        let deep = height + t[2].w + select(0.0, OVER_TROUSERS.x + OVER_TROUSERS.y * clamp(w / 7.0, 0.0, 1.0), dressed) * t[2].w * 20.0 + t[3].w * max(2.0 * loose - 1.0, 0.0) - dot(d, t[2].xyz) - (1.0 - on) * 9.0;
        // Кожа живота ложится на бедро: у края касания мягко, внутри ровно по нему.
        let eased = max(deep + ease, 0.0);
        let push = select(eased * eased / (4.0 * ease), deep, deep > ease) * pressed;
        let slope = clamp((deep + ease) / (2.0 * ease), 0.0, 1.0) * pressed;
        p += t[2].xyz * push;
        n += t[2].xyz * min(dot(n, t[2].xyz), 0.0) * (slope / (1.02 - slope));
    }
    return Yielded(p, n);
}

/// «Ткань невидимости». Тело под одеждой целое, но закрытую кожу отодвигаем вдоль луча зрения
/// на 3 см. На экране она остаётся на том же месте, а если вылезет сквозь ткань, ткань окажется
/// ближе и закроет её. На контуре фигуры ткани за кожей нет, поэтому там кожу ещё и поджимаем
/// внутрь на 6 мм, а большой живот и полные бёдра между ног на 2 см: на крутом изгибе ткань срезает угол сильнее.
/// Где ткань разошлась, кожа видна как обычно. closed_normal.w: большой живот тянет кожу вниз мимо пояса
/// белья, 1 она свисает поверх него и открыта, −1 ушла под ткань и уже поджата.
fn hidden(v: Vertex) -> f32 {
    return max(max(v.cover.x * scene.shirt.w, v.tangent.x * scene.flesh.z), max(clamp(v.cover.y - v.closed_normal.w, 0.0, 1.0) * scene.trousers.w, v.cover.z * scene.trim.w)) * scene.iris.w;
}

fn tucked(v: Vertex) -> vec3f {
    return v.position + v.closing * shifted(v) - turned(v) * hidden(v) * (0.06 + 0.14 * max(v.cover.w, v.tangent.y * scene.shirt.w) * scene.boots.w) * (1.0 + min(v.closed_normal.w, 0.0));
}

/// Второе положение точки: у века закрытый глаз, у туловища кожа под подпоясанной туникой.
fn shifted(v: Vertex) -> f32 {
    return select(scene.hair.w, scene.shirt.w, v.rest.y < 5.0);
}

fn turned(v: Vertex) -> vec3f {
    return mix(v.normal, v.closed_normal.xyz, shifted(v));
}

/// Касание, то же самое считает touch.rs. Валики рук и ног лежат в буфере костей после живота: четырнадцать пар
/// «место конца и радиус». По пять на руку, по два на ногу.
const TOUCH = 67u;
const GIVE = 0.64;

fn roll(k: u32, end: u32) -> vec4f {
    let i = 2u * k + end;
    return bones[TOUCH + i / 4u][i % 4u];
}

/// Какой руке (0 и 1) или ноге (2 и 3) принадлежит кость. Номера те же, что в touch.rs.
fn limb(bone: u32) -> u32 {
    if (bone >= 18u) { return bone % 2u; }
    if (bone == 13u || bone == 14u) { return bone - 13u; }
    if (bone == 3u || bone == 5u || bone == 8u || bone == 11u) { return 2u; }
    if (bone == 4u || bone == 6u || bone == 9u || bone == 12u) { return 3u; }
    return 4u;
}

/// Где рука или нога легла на другое место, кожа и ткань под ней проминаются, а не пропускают её сквозь себя.
fn dented(v: Vertex, p: vec3f, turned_to: vec3f) -> vec3f {
    if (v.give.x <= 0.0) { return p; }
    var own = array<f32, 5>(0.0, 0.0, 0.0, 0.0, 0.0);
    for (var i = 0u; i < 4u; i++) { own[limb(v.bone[i])] += v.weight[i]; }
    let n = normalize(turned_to);
    var deepest = 0.0;
    for (var k = 0u; k < 14u; k++) {
        let mine = select(select(2u, 3u, k >= 12u), k / 5u, k < 10u);
        var part = 1.0 - min(own[min(mine, 1u)] / 0.25, 1.0);
        if (mine >= 2u) { part = 0.5 * clamp((own[5u - mine] - 0.4) / 0.3, 0.0, 1.0); }
        if (part <= 0.0) { continue; }
        let a = roll(k, 0u);
        let b = roll(k, 1u);
        let axis = b.xyz - a.xyz;
        let t = clamp(dot(p - a.xyz, axis) / max(dot(axis, axis), 1e-6), 0.0, 1.0);
        let r = mix(a.w, b.w, t);
        let d = p - a.xyz - axis * t;
        let near = dot(d, d);
        if (near >= r * r) { continue; }
        let along = dot(d, n);
        let deep = along + sqrt(along * along + r * r - near);
        deepest = max(deepest, 1.35 * deep * part * clamp((0.8 * r - along) / (0.5 * r), 0.0, 1.0));
    }
    return p - n * min(deepest, v.give.x * GIVE);
}

@vertex
fn vs_body(v: Vertex) -> Pixel {
    let m = pose(v);
    var now = yielded(v, (m * vec4f(tucked(v), 1.0)).xyz, (m * vec4f(turned(v), 0.0)).xyz);
    now.world = dented(v, now.world, now.normal);
    var out: Pixel;
    out.clip = scene.view_proj * vec4f(now.world + normalize(now.world - scene.eye.xyz) * hidden(v) * 0.30, 1.0);
    out.world = now.world;
    out.normal = now.normal;
    out.rest = v.rest;
    out.local = v.position;
    out.masks = v.masks;
    out.edge = v.edge;
    out.under = v.give.zw * 2.5;
    return out;
}

@vertex
fn vs_shadow(v: Vertex) -> @builtin(position) vec4f {
    let m = pose(v);
    var now = yielded(v, (m * vec4f(tucked(v), 1.0)).xyz, (m * vec4f(turned(v), 0.0)).xyz);
    now.world = dented(v, now.world, now.normal);
    return scene.sun_proj * vec4f(now.world - scene.sun.xyz * hidden(v) * 0.30, 1.0);
}

// --- Пиксельные текстуры ------------------------------------------------------------
// Модель гладкая, а рисунок пиксельный: цвет и свет каждой точки считаем не в ней самой,
// а в центре пикселя текстуры. Отдельные картинки для этого не нужны.

/// Сколько пикселей текстуры в 10 сантиметрах: 2 мм на коже, 4 мм на ткани и волосах.
const SKIN_PIXELS = 50.0;
const CLOTH_PIXELS = 25.0;
/// Ремень узкий, а на нём строчка и пряжка: пиксель 3 мм.
const BELT_PIXELS = 33.0;
/// Глаз мелкий, но на нём держится взгляд: пиксель 1 мм, на губах тоже.
const EYE_PIXELS = 100.0;
/// Один вид ресниц в данные/ресницы.png, в точках по 1/3 мм: ресница тоньше любого другого рисунка.
const LASH = vec2f(96.0, 48.0);

/// На сколько точек экрана сдвинуться, чтобы попасть в центр пикселя текстуры.
/// at: место на развёртке, в пикселях текстуры.
fn to_texel(at: vec2f) -> vec2f {
    let x = dpdx(at);
    let y = dpdy(at);
    let d = floor(at) + 0.5 - at;
    let det = x.x * y.y - x.y * y.x;
    let shift = vec2f(y.y * d.x - y.x * d.y, x.x * d.y - x.y * d.x) / select(det, 1e-9, abs(det) < 1e-9);
    // Издалека пиксель текстуры мельче точки экрана: рисуем гладко, иначе будет рябить.
    let far = smoothstep(0.45, 0.9, max(length(x), length(y)));
    return clamp(shift, vec2f(-80.0), vec2f(80.0)) * (1.0 - far);
}

/// Развёртка по той стороне, куда смотрит поверхность: для одежды, волос и тела.
fn side_view(p: vec3f) -> vec2f {
    let n = abs(cross(dpdx(p), dpdy(p)));
    let front = select(p.xy, p.zy, n.x > n.z);
    return select(front, p.xz, n.y > max(n.x, n.z) * 1.4);
}

/// Развёртка головы вокруг вертикальной оси. Макушка, плечи и низ подбородка почти лежат,
/// вокруг оси пиксели на них растянулись бы, поэтому там смотрим сверху.
fn around_head(p: vec3f) -> vec2f {
    let n = abs(cross(dpdx(p), dpdy(p)));
    let lies = p.y < 6.6 && n.y > length(n.xz) * 1.2;
    return select(vec2f(atan2(p.x, p.z - 0.45) * 0.95, p.y), p.xz, p.y > 8.12 || lies);
}

/// Та же точка, но в центре пикселя текстуры.
fn snapped(raw: Pixel, at: vec2f) -> Pixel {
    // На крутом месте (ноздря, край века) центр пикселя может оказаться далеко за изгибом.
    // Дальше полутора пикселей кожи не уходим, иначе он возьмёт чужой свет.
    let step = length(dpdx(raw.local) * at.x + dpdy(raw.local) * at.y);
    let o = at * min(1.0, 0.032 / max(step, 1e-5));
    var p = raw;
    p.world += dpdx(raw.world) * o.x + dpdy(raw.world) * o.y;
    p.normal += dpdx(raw.normal) * o.x + dpdy(raw.normal) * o.y;
    p.rest += dpdx(raw.rest) * o.x + dpdy(raw.rest) * o.y;
    p.local += dpdx(raw.local) * o.x + dpdy(raw.local) * o.y;
    p.masks = clamp(raw.masks + dpdx(raw.masks) * o.x + dpdy(raw.masks) * o.y, vec4f(0.0), vec4f(1.0));
    p.edge += dpdx(raw.edge) * o.x + dpdy(raw.edge) * o.y;
    return p;
}

// --- Свет ---------------------------------------------------------------------------

/// Полутень шириной около двух сантиметров: у резкой границы проступали бы грани сетки, зубцами.
fn shadow(world: vec3f, n: vec3f) -> f32 {
    let p = scene.sun_proj * vec4f(world + n * 0.06, 1.0);
    let uv = p.xy * vec2f(0.5, -0.5) + 0.5;
    if (any(uv < vec2f(0.0)) || any(uv > vec2f(1.0))) { return 1.0; }
    let aside = vec3f(scene.sun_proj[0][0], scene.sun_proj[1][0], scene.sun_proj[2][0]);
    let up = vec3f(scene.sun_proj[0][1], scene.sun_proj[1][1], scene.sun_proj[2][1]);
    let near = length(aside);                                                 // доля карты на единицу мира, умноженная на два
    let step = max(0.045 * near * 0.5, 1.0 / 2048.0);
    // Поверхность под наклоном: соседние отсчёты лежат на ней выше или ниже, иначе она затеняла бы сама себя.
    let lean = vec2f(dot(n, aside), dot(n, up)) / (near * max(dot(n, scene.sun.xyz), 0.18)) * (step * 2.0 / near) / 59.9;
    var sum = 0.0;
    for (var x = -2.0; x <= 2.0; x += 1.0) {
        for (var y = -2.0; y <= 2.0; y += 1.0) {
            sum += textureSampleCompareLevel(shadow_map, shadow_sampler, uv + vec2f(x, -y) * step, p.z - 0.0008 + dot(vec2f(x, y), lean));
        }
    }
    return sum / 25.0;
}

fn tone(c: vec3f) -> vec3f {
    // Мягко сжимает светлое, чтобы лоб и нос не выгорали в белый.
    let x = c * 0.92;
    return x * (1.0 + x * 0.18) / (1.0 + x * 0.62);
}

/// Цвет для экрана. Текстура кадра обычная, поэтому в sRGB переводим сами: так её без
/// искажений показывает интерфейс, и это работает в любом браузере.
fn screen(c: vec3f) -> vec3f {
    let x = clamp(c, vec3f(0.0), vec3f(1.0));
    return select(1.055 * pow(x, vec3f(1.0 / 2.4)) - 0.055, x * 12.92, x <= vec3f(0.0031308));
}

/// Материал: как поверхность отвечает на свет. У кожи, волос, ткани и металла ответ разный,
/// поэтому общих бликов и общей подсветки края нет.
struct Surface {
    color: vec3f,
    /// На сколько свет заходит в тень, по каналам: у кожи тень теплее, у волос мягче.
    wrap: vec3f,
    /// Доля света, которую поверхность отражает прямо. У ткани почти 0, у металла его цвет.
    mirror: vec3f,
    /// Шершавость: 0 зеркало, 1 войлок. Чем больше, тем шире и слабее блик.
    rough: f32,
    ao: f32,
    /// Чем светится край против света, своим цветом: ворс ткани, просвет кожи и волос.
    edge: vec3f,
    /// Насколько свет неба не зависит от наклона: у копны волос нет одной гладкой стороны.
    soft: f32,
};

/// Свет ходит вместе со зрителем, как в студии: с какой стороны ни посмотри, рельеф тела освещён одинаково.
fn with_viewer(v: vec3f) -> vec3f {
    let s = sin(scene.sun.w);
    let c = cos(scene.sun.w);
    return vec3f(v.x * c + v.z * s, v.y, v.z * c - v.x * s);
}

fn lit(s: Surface, normal: vec3f, world: vec3f) -> vec3f {
    let n = normalize(normal);
    let v = normalize(scene.eye.xyz - world);
    let sun = scene.sun.xyz;
    let d = dot(n, sun);
    // У самой границы света карта теней ломается о грани сетки и рисует зубцы. Поэтому там, где свет
    // лишь скользит, тень наступает сама, плавно, по гладкой нормали.
    // У ткани граница ещё мягче: на складке у бока скользящий луч смотрелся светлой царапиной.
    let shade = select(0.0, shadow(world, n), d > -0.02) * smoothstep(-0.02, select(0.30, 0.45, s.soft > 0.0), d);
    let key = max((vec3f(d) + s.wrap) / (1.0 + s.wrap), vec3f(0.0)) * mix(vec3f(shade), vec3f(1.0), s.wrap * 0.35);
    let facing = max(dot(n, v), 0.0);
    let front = max(dot(n, normalize(v + vec3f(0.0, 0.25, 0.0))), 0.0);
    let sky = mix(vec3f(0.115, 0.095, 0.088), vec3f(0.26, 0.29, 0.335), n.y * (1.0 - s.soft) * 0.5 + 0.5);
    // У живой ткани и тень тёплая: красный свет рассеивается под поверхностью дальше синего.
    let warm = 1.0 + (s.wrap - dot(s.wrap, vec3f(1.0 / 3.0))) * 1.3;
    let body = s.color * (key * SUN_COLOR * 0.95 * mix(0.45, 1.0, s.ao) + (sky + front * FILL_COLOR + max(dot(n, with_viewer(BEHIND)), 0.0) * BEHIND_COLOR) * s.ao * warm);
    // Блик солнца: чем шершавее, тем он шире и слабее.
    let h = normalize(sun + v);
    let close = max(dot(n, h), 0.0);
    let across = max(dot(sun, h), 0.0);
    let a = s.rough * s.rough * s.rough * s.rough;
    let k = close * close * (a - 1.0) + 1.0001;
    let glint = a / (k * k * max(across * across, 0.1) * (s.rough * 4.0 + 2.0));
    let spec = s.mirror * min(glint, 9.0) * max(d, 0.0) * shade * SUN_COLOR;
    // Небо отражается только в гладком: в коже сапог и в пряжке, но не в ткани.
    let r = reflect(-v, n);
    let smoothness = (1.0 - s.rough) * (1.0 - s.rough);
    let around = mix(vec3f(0.12, 0.11, 0.10), vec3f(0.60, 0.66, 0.74), smoothstep(-0.35, 0.65, r.y));
    let bent = s.mirror + (max(vec3f(1.0 - s.rough), s.mirror) - s.mirror) * pow(1.0 - facing, 5.0);
    let edge = s.edge * pow(1.0 - facing, 3.0) * max(dot(n, normalize(with_viewer(vec3f(-0.7, 0.35, -0.55)))) + 0.35, 0.0);
    return tone(body + spec + around * bent * smoothness * s.ao + edge * s.ao);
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

/// Веснушки: мелкие пятнышки, своё в каждой клетке развёртки. Чем больше `amount`, тем больше клеток занято.
fn speckles(at: vec2f, amount: f32) -> f32 {
    let grid = at * 24.0 + floor(scene.marks.z * 100.0) * 13.7;
    var out = 0.0;
    for (var x = -1.0; x <= 1.0; x += 1.0) {
        for (var y = -1.0; y <= 1.0; y += 1.0) {
            let cell = floor(grid) + vec2f(x, y);
            let seed = vec2f(hash(cell), hash(cell + 17.3));
            let d = distance(grid, cell + 0.2 + 0.6 * seed);
            let size = 0.13 + 0.22 * hash(cell + 5.1);
            out = max(out, (1.0 - smoothstep(size * 0.55, size, d)) * step(hash(cell + 9.7), amount));
        }
    }
    return out;
}

/// Где веснушки: у каждого вида свой рисунок по лицу и телу.
fn freckles(p: vec3f, at: vec2f, face: bool) -> f32 {
    if (scene.marks.x <= 0.0) { return 0.0; }
    let side = vec2f(abs(p.x), p.y);
    let places = scene.freckles[0];
    var where_ = 0.0;
    if (face) {
        where_ = places.x * spot(p.xy, vec2f(0.0, 7.14), vec2f(0.15, 0.17)) + places.y * spot(side, vec2f(0.34, 7.08), vec2f(0.26, 0.19))
               + places.z * spot(p.xy, vec2f(0.0, 7.82), vec2f(0.50, 0.20)) + places.w * spot(p.xy, vec2f(0.0, 6.52), vec2f(0.42, 0.24));
        where_ *= step(0.35, p.z);
    } else {
        // Плечи, верх груди и спины, наружная сторона рук.
        let shoulders = spot(vec2f(abs(p.x), p.y), vec2f(1.20, 5.20), vec2f(0.95, 0.75));
        where_ = scene.freckles[1].x * max(shoulders, 0.75 * smoothstep(1.8, 2.3, abs(p.x)));
    }
    return speckles(at, scene.marks.x * min(where_, 1.0) * 1.05);
}

/// Родинки: обычные и родовые, целыми пикселями, без полутеней.
fn moles(p: vec3f) -> f32 {
    let count = u32(scene.age.z);
    for (var i = 0u; i < count; i++) {
        let m = scene.moles[i];
        if (distance(p, m.xyz) < m.w) { return 1.0; }
    }
    return 0.0;
}

/// Случайный рисунок в целых числах: точно такой же считает `cloud` в engine/src/marks.rs.
fn knot(c: vec3i, seed: u32) -> f32 {
    let u = bitcast<vec3u>(c);
    var h = (u.x * 0x8da6b343u) ^ (u.y * 0xd8163841u) ^ (u.z * 0xcb1ab31fu) ^ (seed * 0x9e3779b1u);
    h = (h ^ (h >> 13u)) * 0x5bd1e995u;
    return f32((h ^ (h >> 15u)) & 0xffffu) / 65535.0;
}

fn cloud(p: vec3f, seed: u32) -> f32 {
    let i = vec3i(floor(p));
    let f = p - floor(p);
    let u = f * f * (3.0 - 2.0 * f);
    let e = vec2i(0, 1);
    return mix(mix(mix(knot(i, seed), knot(i + e.yxx, seed), u.x), mix(knot(i + e.xyx, seed), knot(i + e.yyx, seed), u.x), u.y),
               mix(mix(knot(i + e.xxy, seed), knot(i + e.yxy, seed), u.x), mix(knot(i + e.xyy, seed), knot(i + e.yyy, seed), u.x), u.y), u.z);
}

/// Витилиго: 1 там, где кожа потеряла цвет, 0.35 на самой границе пятна. То же правило считает
/// движок в `Patches::order`, поэтому доля белой кожи получается ровно такой, как просили.
fn bleached(p: vec3f) -> f32 {
    let reach = scene.patch_reach;
    if (reach.x < -9.0) { return 0.0; }
    var away = 1e9;
    for (var i = 0u; i < u32(reach.w); i++) {
        away = min(away, distance(p, scene.patch_centres[i].xyz) * scene.patch_centres[i].w);
    }
    let seed = u32(scene.patch_cloud.z);
    let torn = 0.30 + 1.70 * cloud(p * 0.55, seed + 2u);
    let wave = 1.4 * (cloud(p * scene.patch_cloud.x, seed) - 0.5)
             + torn * (0.8 * (cloud(p * scene.patch_cloud.y, seed + 1u) - 0.5) + 0.6 * (cloud(p * scene.patch_cloud.y * 2.3, seed + 3u) - 0.5));
    let other = select(1.2 * smoothstep(0.04, -0.08, p.x * reach.y + 0.10 * wave), 0.0, reach.y == 0.0);
    let order = away * (1.0 + 0.45 * wave) + reach.z * wave + other + 0.030 * (noise3(p * 47.0) - 0.5);
    return max(step(order, reach.x), 0.35 * step(order, reach.x + 0.018));
}

/// Насколько щетина закрывает кожу. В первые дни видны отдельные чёрточки, через пару недель волоски смыкаются, и у черноволосого
/// бритая голова уже тёмная. `grown`: насколько отросла, `hairs`: случайное число этой чёрточки.
fn cover(grown: f32, hairs: f32) -> f32 {
    let met = smoothstep(0.30, 0.80, grown);
    let dots = grown * mix(0.42 + 0.56 * hairs, 1.0, met);
    return mix(dots, 1.0 - (1.0 - dots) * (1.0 - dots), met);
}

/// Насколько точка внутри зон роста: волосы, щетина на голове и на лице, борода, усы. Больше 0 внутри,
/// в десятках сантиметров. Числа те же, что в engine/src/roots.rs.
fn rooted(p: vec3f) -> vec4f {
    let v = p - vec3f(0.0, 7.45, 0.35);
    let uv = vec2f(atan2(v.x, v.z) / 6.2832 + 0.5, acos(clamp(v.y / length(v), -1.0, 1.0)) / 3.1416);
    return (textureSampleLevel(root_map, wrinkle_sampler, uv, 0.0) - 0.502) * 0.241;
}

/// Место точки лица на развёртке головы. Те же числа, что в инструменты/модель/wrinkles.py.
fn unroll(p: vec3f) -> vec2f {
    return vec2f(atan2(p.x, p.z - 0.45) * 0.95 / 4.8 + 0.5, (8.45 - p.y) / 3.0);
}

/// Слой морщин с силой k: сначала проступают самые глубокие линии, потом остальные.
fn furrow(height: f32, k: f32) -> f32 {
    let h = height * 2.0 - 1.004;
    let valley = max(-h - 0.80 * (1.0 - min(k, 1.0)), 0.0) * k;
    return max(h, 0.0) * k * min(k, 1.0) - valley;
}

/// Рельеф двух слоёв: крупные складки и мелкая сетка.
fn relief(uv: vec2f, k: vec2f) -> vec2f {
    let t = textureSampleLevel(wrinkle_map, wrinkle_sampler, uv, 0.0);
    return vec2f(furrow(t.r, k.x), furrow(t.g, k.y));
}

/// Морщины пиксельными линиями. Возвращает сдвиг нормали и темноту линии в этом пикселе.
fn wrinkles(p: vec3f, uv: vec2f) -> vec4f {
    let k = vec2f(0.62 * scene.age.x + 0.45 * scene.age.y, 0.85 * scene.age.y);
    if (max(k.x, k.y) < 0.03) { return vec4f(0.0); }
    let pixel = vec2f(1.0 / 4.8, 1.0 / 3.0) / SKIN_PIXELS;                    // пиксель кожи на карте морщин
    // Борозда тоньше пикселя, поэтому ищем её дно по всему пикселю, а не в одной точке.
    var deep = relief(uv, k);
    for (var i = -1.0; i <= 1.0; i += 2.0) {
        deep = min(deep, min(relief(uv + pixel * vec2f(0.32, 0.32 * i), k), relief(uv + pixel * vec2f(-0.32, 0.32 * i), k)));
    }
    // Кожа по сторонам борозды наклонена: пиксель над линией светлее, под ней темнее.
    let across = relief(uv + vec2f(pixel.x, 0.0), k) - relief(uv - vec2f(pixel.x, 0.0), k);
    let down = relief(uv + vec2f(0.0, pixel.y), k) - relief(uv - vec2f(0.0, pixel.y), k);
    let slope = vec2f(across.x + 0.4 * across.y, -down.x - 0.4 * down.y) * 0.46;
    let turn = atan2(p.x, p.z - 0.45);
    let side = vec3f(cos(turn), 0.0, -sin(turn));
    let steep = slope / (1.0 + 0.6 * length(slope));
    // Глубокие складки тёмные, мелкая сетка едва заметна.
    let lines = 0.52 * smoothstep(0.16, 0.95, -deep.x) + 0.20 * smoothstep(0.22, 0.90, -deep.y);
    return vec4f(-side * steep.x - vec3f(0.0, steep.y, 0.0), lines);
}

/// Ключица (первые семь мест) и ость лопатки, те же числа, что в инструменты/модель/anatomy.py.
const RODS = array(vec3f(0.20, 5.32, 0.83), vec3f(0.45, 5.33, 0.78), vec3f(0.75, 5.33, 0.71), vec3f(1.05, 5.37, 0.66), vec3f(1.35, 5.45, 0.54), vec3f(1.68, 5.52, 0.42), vec3f(1.86, 5.50, 0.25),
    vec3f(0.70, 5.28, -0.62), vec3f(1.05, 5.38, -0.59), vec3f(1.42, 5.50, -0.37), vec3f(1.72, 5.58, -0.12), vec3f(1.86, 5.50, 0.25));

/// Рельеф под кожей лежит одной картой: туловище, рука, нога (инструменты/модель/anatomy.py и muscles.py), край шкалы 5 мм.
const SHEET = vec2f(386.0, 216.0);
const TRUNK_COLUMNS = 166.0;

/// Высота рельефа в этом месте карты, в сантиметрах с точностью до половины, и насколько соседи справа и сверху выше
/// соседей слева и снизу. sides: дальше этих столбцов лежит уже другой кусок карты. Соседа оттуда брать нельзя: на стыке развёртки, спереди
/// на плече, проступала светлая полоска.
fn under_skin(at: vec2f, seen: vec2f, sides: vec2f) -> vec3f {
    let uv = at / SHEET;
    let e = 1.0 / SHEET;
    let here = dot(textureSampleLevel(anatomy_map, wrinkle_sampler, uv, 0.0).rg * 2.0 - 1.004, seen);
    let near = vec2f(min(1.0, at.x - sides.x), min(1.0, sides.y - at.x));
    let aside = (textureSampleLevel(anatomy_map, wrinkle_sampler, uv + vec2f(near.y * e.x, 0.0), 0.0).rg - textureSampleLevel(anatomy_map, wrinkle_sampler, uv - vec2f(near.x * e.x, 0.0), 0.0).rg)
        * 2.0 / max(near.x + near.y, 0.1);
    let up = textureSampleLevel(anatomy_map, wrinkle_sampler, uv + vec2f(0.0, e.y), 0.0).rg - textureSampleLevel(anatomy_map, wrinkle_sampler, uv - vec2f(0.0, e.y), 0.0).rg;
    return vec3f(here, dot(aside, seen), dot(up, seen));
}

/// Рука и нога нейтрального тела: сустав, оси «наружу», «вперёд» и «вдоль кости», сколько сантиметров карты в единице.
/// Те же числа считает инструменты/модель/limbs.py, их сверяет тест в model.rs.
struct Bone { joint: vec3f, out: vec3f, front: vec3f, along: vec3f, rate: f32 };
const UPPER_ARM = Bone(vec3f(3.412, 3.225, 0.201), vec3f(0.779, 0.616, 0.120), vec3f(-0.095, -0.073, 0.993), vec3f(0.620, -0.784, 0.002), 11.86);
const FOREARM = Bone(vec3f(3.412, 3.225, 0.201), vec3f(0.779, 0.616, 0.120), vec3f(-0.490, 0.478, 0.729), vec3f(0.392, -0.627, 0.674), 11.74);
const THIGH = Bone(vec3f(1.390, -3.253, 0.374), vec3f(0.995, 0.101, 0.000), vec3f(-0.009, 0.084, 0.996), vec3f(0.101, -0.991, 0.085), 10.78);
const SHANK = Bone(vec3f(1.390, -3.253, 0.374), vec3f(0.996, 0.090, 0.000), vec3f(0.004, -0.040, 0.999), vec3f(0.090, -0.995, -0.040), 9.97);
/// Предплечье отклонено от плеча наружу: тангенс девяти градусов.
const CARRY = 0.158;

/// Кости и мышцы под кожей: насколько рельеф наклоняет нормаль (в осях нейтрального тела) и глубина впадины.
fn carved(p: vec3f, seen: vec2f) -> vec4f {
    if (max(seen.x, seen.y) < 0.02 || p.y > 5.8) { return vec4f(0.0); }
    let q = vec3f(abs(p.x), p.yz);
    let arm = dot(q, vec3f(0.992, 0.030, 0.126)) > 1.874;
    var here = vec3f(0.0);
    var slope = vec2f(0.0);
    var aside = vec3f(0.0);
    var up = vec3f(0.0, 1.0, 0.0);
    if (arm || q.y < 0.40) {
        var bone = SHANK;
        if (arm) { bone = FOREARM; }
        if (dot(q - bone.joint, bone.along + select(THIGH.along, UPPER_ARM.along, arm)) < 0.0) {
            bone = THIGH;
            if (arm) { bone = UPPER_ARM; }
        }
        let d = q - bone.joint;
        let far = dot(d, bone.along);
        let across = vec2f(dot(d, bone.out) - select(0.0, CARRY * max(far, 0.0), arm), dot(d, bone.front));
        let turn = atan2(across.y, across.x);
        // Начало куска карты, сколько в нём столбцов, откуда и на сколько сантиметров он тянется вдоль кости.
        let piece = select(vec4f(265.0, 120.0, -37.0, 78.0), vec4f(167.0, 96.0, -28.0, 55.0), arm);
        let row = clamp((far * bone.rate - piece.z) / piece.w * SHEET.y, 0.5, SHEET.y - 0.5);
        here = under_skin(vec2f(piece.x + fract(turn / 6.28319 + 1.0) * piece.y, row), seen, vec2f(piece.x - 0.5, piece.x + piece.y + 0.5));
        slope = here.yz * vec2f(piece.y / (125.66 * max(length(across), select(0.15, 0.40, arm))), SHEET.y / (2.0 * piece.w)) * select(1.0, 0.75, arm);
        aside = bone.front * cos(turn) - bone.out * sin(turn);
        up = bone.along;
    } else {
        let turn = atan2(q.x, q.z - 0.30);
        // У самой руки своя развёртка: к её границе рельеф туловища сходит на нет.
        let apart = smoothstep(0.04, 0.48, 1.874 - dot(q, vec3f(0.992, 0.030, 0.126)));
        here = apart * under_skin(vec2f(clamp(turn / 3.14159 * TRUNK_COLUMNS, 1.0, TRUNK_COLUMNS - 1.5), (q.y - 0.40) / 5.40 * SHEET.y), seen, vec2f(0.0, TRUNK_COLUMNS));
        // Высота в сантиметрах это rg * 2 * 0,5, а между соседними отсчётами полсантиметра.
        slope = here.yz * 2.0 * smoothstep(0.40, 0.70, q.y);
        aside = vec3f(cos(turn), 0.0, -sin(turn));
    }
    let steep = slope / (1.0 + 0.85 * length(slope));
    var tilt = -aside * steep.x - up * steep.y;
    var hollow = max(-here.x, 0.0);
    if (q.y > 4.8) {
        // Ключица и ость лопатки: на плечах развёртка сжимается, поэтому их берём прямо в пространстве.
        var RODS = RODS;
        var away = vec3f(9.0);
        for (var i = 0; i < 11; i++) {
            if (i == 6) { continue; }
            let along = RODS[i + 1] - RODS[i];
            let off = q - RODS[i] - along * clamp(dot(q - RODS[i], along) / dot(along, along), 0.0, 1.0);
            away = select(away, off, dot(off, off) < dot(away, away));
        }
        tilt += away * (2.0 * 0.034 / (0.085 * 0.085)) * exp(-dot(away, away) / (0.085 * 0.085)) * min(seen.x, 1.0);
        // Ямка над ключицей.
        let pit = q - vec3f(0.62, 5.51, 0.58);
        hollow += 0.75 * exp(-dot(pit, pit) / (0.16 * 0.16)) * min(seen.x, 1.0);
    }
    return vec4f(tilt * vec3f(sign(p.x), 1.0, 1.0), hollow);
}

/// Наклон рельефа задан на нейтральном теле, а рука и нога в позе повёрнуты. Переводим его по тому, как оба места
/// меняются между соседними точками экрана.
fn on_skin(tilt: vec3f, n: vec3f, rest_x: vec3f, rest_y: vec3f, x: vec3f, y: vec3f) -> vec3f {
    let a = cross(y, n);
    let area = dot(x, a);
    let moved = (a * dot(tilt, rest_x) + cross(n, x) * dot(tilt, rest_y)) / select(area, 1e-9, abs(area) < 1e-9);
    return moved / max(length(moved) / 1.3, 1.0);
}

/// Насколько точка выше (плюс) или ниже (минус) линии между губами.
fn from_mouth_line(p: vec2f) -> f32 {
    return p.y - 6.726 - 0.50 * p.x * p.x;
}

/// Рельеф губ, 0 на дне бороздки и 1 на валике. Бороздки идут поперёк губы и расходятся веером к углам рта.
fn lip_relief(p: vec2f) -> f32 {
    let away = from_mouth_line(p);
    let fan = p.x * (1.0 - 2.2 * abs(away)) + 0.010 * (noise(p * 38.0) - 0.5);
    let wide = smoothstep(0.22, 0.60, noise(vec2f(fan * 58.0 + 11.0, away * 6.0)));
    let thin = smoothstep(0.20, 0.66, noise(vec2f(fan * 122.0, away * 11.0 + 5.0)));
    return wide * 0.60 + thin * 0.40;
}

/// Сколько прожито на лице: 0 до тридцати, 1 к пятидесяти, когда крупные морщины уже видны.
fn ripe() -> f32 {
    return smoothstep(0.0, 0.50, max(scene.age.x, scene.age.y));
}

/// Лепка лица цветом, как у художников по игровым моделям: ямка у крыла носа, ноздри, складка под нижней губой,
/// желобок над губой, глазницы. Уголки рта не рисуем: кожа там растянута, и точка выходила тёмным крючком. В сетке эти места есть, но они мельче её граней. Возвращает, насколько там темнее.
fn painted(p: vec3f, reach: f32) -> f32 {
    if (p.z < 0.35) { return 0.0; }
    let q = vec2f(abs(p.x), p.y);
    // Бороздка огибает крыло носа сверху и сзади.
    let round = length((q - vec2f(0.098, 6.985)) / vec2f(0.082, 0.085));
    let wing = exp(-pow((round - 1.0) / 0.42, 2.0)) * smoothstep(0.085, 0.125, q.x) * smoothstep(6.90, 6.96, q.y) * (1.0 - smoothstep(7.05, 7.10, q.y));
    let nostril = spot(q, vec2f(0.068, 6.925), vec2f(0.034, 0.020)) * smoothstep(1.36, 1.42, p.z);
    let under_nose = spot(q, vec2f(0.0, 6.885), vec2f(0.085, 0.030));
    let under_lip = spot(q, vec2f(0.0, 6.560), vec2f(0.130, 0.030));
    let philtrum = spot(q, vec2f(0.0, 6.862), vec2f(0.017, 0.030));
    let fold = exp(-pow((q.x - mix(0.275, 0.175, smoothstep(6.74, 7.00, q.y))) / 0.022, 2.0)) * smoothstep(6.74, 6.86, q.y) * (1.0 - smoothstep(6.92, 7.04, q.y));
    // Впалая щека и висок, складка у носа, темнота под глазом это признаки возраста. В двадцать лет их почти нет, иначе лицу дают сорок.
    let years = ripe();
    let socket = (0.65 + 0.35 * years) * spot(q, vec2f(0.150, 7.455), vec2f(0.060, 0.050)) + mix(0.15, 0.55, years) * spot(q, vec2f(0.285, 7.300), vec2f(0.140, 0.022));
    // Под скулой, на боку челюсти и на виске лицо уходит от света: без этого щека сбоку плоская, как пластик.
    let hollow = spot(q, vec2f(0.560, 6.860), vec2f(0.190, 0.130)) * smoothstep(1.18, 0.95, p.z);
    let temple = spot(q, vec2f(0.640, 7.560), vec2f(0.130, 0.170));
    // Под глазами кожа тоньше и темнее.
    let tired = spot(q, vec2f(0.270, 7.235), vec2f(0.150, 0.050));
    // Мужской взгляд собранный: у переносицы две складки, над ней поперечная. В двадцать лет их почти нет, с годами они глубже.
    let man = scene.brow.w;
    let frown = exp(-pow((q.x - 0.058 - 0.10 * max(q.y - 7.52, 0.0)) / 0.014, 2.0)) * smoothstep(7.44, 7.50, q.y) * (1.0 - smoothstep(7.60, 7.68, q.y)) + 0.6 * spot(q, vec2f(0.0, 7.425), vec2f(0.060, 0.012));
    return min((0.06 + 0.16 * years + 0.16 * scene.age.x) * man * frown + 0.20 * wing + 0.90 * nostril + 0.18 * under_nose + 0.46 * under_lip + 0.30 * philtrum + 0.44 * socket + years * (0.18 * fold + 0.20 * hollow + 0.12 * temple + 0.16 * tired) + (1.0 - years) * 0.05 * (fold + hollow), 1.0)
        * smoothstep(0.98, 1.10, reach);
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

// --- Кожа тела ----------------------------------------------------------------------
// Морщины, пятна и вены на теле рисуем формулами: у головы для этого есть карта, у тела нет.
// Места суставов это точки скелета нейтрального тела.

const ELBOW = vec3f(3.41, 3.23, 0.20);
const WRIST = vec3f(4.64, 1.97, 1.85);
const KNEE = vec3f(1.39, -3.25, 0.70);
const NAVEL = 2.08;
/// Наружу от тыльной стороны ладони.
const HAND_BACK = vec3f(0.776, 0.629, 0.046);
/// Локоть нейтрального тела согнут: поперёк чего идёт его складка, куда смотрит ямка и куда наружный надмыщелок.
const ELBOW_ALONG = vec3f(0.608, -0.703, 0.369);
const ELBOW_PIT = vec3f(-0.150, 0.354, 0.923);
const ELBOW_OUT = vec3f(0.780, 0.616, -0.110);

struct Place {
    hand: f32,
    forearm: f32,
    upper: f32,       // плечо
    shin: f32,
    foot: f32,
    fold: f32,        // сгибы: локоть, колено
    bone: f32,        // кожа прямо на кости: локоть сзади, колено спереди
    knuckle: f32,
    axis: vec3f,      // вдоль чего идёт рука, нога или туловище: морщины лежат поперёк
};

/// Расстояние до ближайшей костяшки: четыре у основания пальцев, четыре посередине.
fn knuckles(q: vec3f) -> f32 {
    var joints = array(vec3f(4.90, 1.72, 2.58), vec3f(5.02, 1.65, 2.45), vec3f(5.07, 1.57, 2.31), vec3f(5.10, 1.47, 2.16),
                       vec3f(4.94, 1.42, 2.98), vec3f(5.14, 1.21, 2.80), vec3f(5.23, 1.15, 2.57), vec3f(5.22, 1.12, 2.32));
    var near = 9.0;
    for (var i = 0; i < 8; i++) { near = min(near, distance(q, joints[i])); }
    return near;
}

fn placed(p: vec3f) -> Place {
    let q = vec3f(abs(p.x), p.yz);
    let bone = WRIST - ELBOW;
    let t = dot(q - ELBOW, bone) / dot(bone, bone);                           // 0 у локтя, 1 у запястья
    let arm = smoothstep(1.85, 2.15, q.x) * step(0.4, q.y);
    var o: Place;
    o.hand = arm * smoothstep(0.98, 1.06, t);
    o.forearm = arm * smoothstep(-0.02, 0.25, t) * (1.0 - o.hand);
    o.upper = arm * (1.0 - smoothstep(-0.02, 0.25, t));
    o.shin = smoothstep(-3.3, -4.2, q.y);
    o.foot = smoothstep(-7.3, -7.7, q.y);
    let folds = vec2f(arm * exp(-dot(q - ELBOW, q - ELBOW) / 0.20), exp(-dot(q - KNEE, q - KNEE) / 0.22));
    o.fold = max(folds.x, folds.y);
    o.bone = max(folds.x * smoothstep(0.05, -0.28, dot(q - ELBOW, ELBOW_PIT)), folds.y * smoothstep(-0.10, 0.25, q.z - KNEE.z));
    o.knuckle = o.hand * (1.0 - smoothstep(0.07, 0.13, knuckles(q)));
    o.axis = normalize(select(select(vec3f(0.0, 1.0, 0.0), vec3f(1.59, -1.79, 0.0), arm > 0.5), bone, arm > 0.5 && t > 0.0));
    o.axis.x *= sign(p.x) * f32(arm > 0.5) + 1.0 - f32(arm > 0.5);
    return o;
}

/// Складки там, где рука гнётся: одна-две в локтевой ямке, морщинки кожи на локте и две линии на запястье. 1 на самой
/// линии. Линия в один пиксель и чуть гуляет. loose: у старых и полных складок больше.
fn arm_lines(q: vec3f, loose: f32) -> f32 {
    const THIN = 0.0105;                                                      // полпикселя
    let wander = 0.05 * (noise3(q * 7.0) - 0.5);
    let e = q - ELBOW;
    let front = dot(e, ELBOW_PIT);
    let across = dot(e, ELBOW_OUT) + 0.04;
    var line = 0.0;
    if (dot(e, e) < 0.6 && front > 0.15) {
        let at = dot(e, ELBOW_ALONG) + wander;
        line = step(abs(at), THIN) * smoothstep(0.36, 0.20, abs(across));
        line = max(line, (0.35 + 0.45 * loose) * step(abs(at - 0.09), THIN) * smoothstep(0.26, 0.12, abs(across)));
    } else if (dot(e, e) < 0.6 && front < -0.10) {
        // Рука выпрямлена, и лишняя кожа собирается дугами над отростком.
        let at = dot(e, ELBOW_ALONG) + 1.5 * across * across + wander;
        for (var k = 0; k < 3; k++) {
            let short = 0.20 - 0.03 * f32(k);
            line = max(line, (0.45 + 0.35 * loose) * step(abs(at + 0.13 - 0.075 * f32(k)), THIN) * smoothstep(short, 0.5 * short, abs(across)));
        }
    }
    let w = q - WRIST;
    if (dot(w, w) < 0.14 && dot(w, HAND_BACK) < -0.06) {
        let at = dot(w, normalize(WRIST - ELBOW)) + 0.5 * wander;
        line = max(line, max(0.75 * step(abs(at - 0.03), THIN), (0.30 + 0.40 * loose) * step(abs(at + 0.07), THIN)));
    }
    return line;
}

/// Сухожилия от запястья к костяшкам и от подъёма к пальцам ног: высота кожи над ними в десятках сантиметров, между ними впадины. Видны у
/// худых и старых, у остальных едва заметны.
fn cords(q: vec3f, foot: bool) -> f32 {
    var ends = array(vec3f(4.90, 1.72, 2.58), vec3f(5.02, 1.65, 2.45), vec3f(5.07, 1.57, 2.31), vec3f(5.10, 1.47, 2.16), vec3f(9.0),
                     vec3f(1.55, -7.86, 1.50), vec3f(1.75, -7.86, 1.50), vec3f(1.91, -7.88, 1.45), vec3f(2.04, -7.89, 1.36), vec3f(2.14, -7.90, 1.28));
    let start = select(WRIST + HAND_BACK * 0.17, vec3f(1.70, -7.28, 0.60), foot);
    let first = select(0, 5, foot);
    var near = vec2f(9.0);
    var along = 0.0;
    for (var i = 0; i < 5; i++) {
        let way = ends[first + i] - start;
        let t = clamp(dot(q - start, way) / dot(way, way), 0.0, 1.0);
        let off = distance(q, start + way * t);
        if (off < near.x) { near = vec2f(off, near.x); along = t; } else { near.y = min(near.y, off); }
    }
    // Гребень над сухожилием и впадина посередине между двумя соседними.
    // Уже двух пикселей гребень рисовать нельзя: он распадался на пунктир, как стежки.
    let ridge = exp(-pow(near.x / select(0.044, 0.034, foot), 2.0));
    let hollow = smoothstep(0.40, 0.95, near.x / max(near.y, 0.001)) * smoothstep(0.10, 0.05, near.x);
    // У запястья сухожилия сходятся: там они сливаются, а не идут частоколом.
    return (0.012 * ridge - 0.012 * hollow) * smoothstep(0.075, 0.135, near.x + near.y) * smoothstep(0.12, 0.45, along) * (1.0 - 0.7 * smoothstep(0.86, 1.0, along));
}

/// Линии ладони (жизни, ума, сердца) и сгибы пальцев: 1 на самой линии. Кожа там всегда складывается в одном месте.
fn palm_lines(q: vec3f) -> f32 {
    var bends = array(vec3f(4.581, 1.629, 2.510), vec3f(4.576, 1.621, 2.366), vec3f(4.593, 1.633, 2.245), vec3f(4.552, 1.699, 2.101), vec3f(4.513, 1.813, 2.004),
                      vec3f(4.581, 1.629, 2.510), vec3f(4.675, 1.586, 2.394), vec3f(4.794, 1.530, 2.238), vec3f(4.777, 1.475, 2.021),
                      vec3f(4.761, 1.479, 2.556), vec3f(4.792, 1.500, 2.431), vec3f(4.878, 1.414, 2.295), vec3f(4.933, 1.317, 2.106));
    var line = 0.0;
    for (var i = 0; i < 12; i++) {
        if (i == 4 || i == 8) { continue; }
        let way = bends[i + 1] - bends[i];
        let t = clamp(dot(q - bends[i], way) / dot(way, way), 0.0, 1.0);
        // Глубину места не сравниваем: ладонь то толще, то тоньше.
        let off = q - bends[i] - way * t;
        line = max(line, smoothstep(0.016, 0.009, length(off - HAND_BACK * dot(off, HAND_BACK))));
    }
    var joints = array(vec3f(4.944, 1.424, 2.976), vec3f(5.141, 1.211, 2.799), vec3f(5.234, 1.150, 2.570), vec3f(5.216, 1.118, 2.316),
                       vec3f(4.938, 1.265, 3.136), vec3f(5.166, 1.000, 2.967), vec3f(5.276, 0.945, 2.693), vec3f(5.232, 0.977, 2.371));
    for (var i = 0; i < 4; i++) {
        let way = normalize(joints[i + 4] - joints[i]);
        let near = min(max(abs(dot(q - joints[i], way)) - 0.0105, distance(q, joints[i]) - 0.13), max(abs(dot(q - joints[i + 4], way)) - 0.0105, distance(q, joints[i + 4]) - 0.11));
        line = max(line, 0.8 * step(near, 0.0));
    }
    return line;
}

/// Ноготь: x поперёк, y вдоль него (−1 у корня, 1 у края), z: 1 рядом с ногтем, w: который по счёту.
fn nail(q: vec3f) -> vec4f {
    let foot = q.y < -7.0;
    if (select(q.y > 1.9 || q.x < 4.0 || q.z < 2.2, q.z < 1.45, foot)) { return vec4f(9.0, 9.0, 0.0, 0.0); }
    var at = array(vec3f(4.274, 1.543, 2.994), vec3f(4.931, 1.122, 3.282), vec3f(5.189, 0.855, 3.099), vec3f(5.326, 0.758, 2.802), vec3f(5.266, 0.830, 2.443),
                   vec3f(1.573, -7.985, 1.905), vec3f(1.770, -8.005, 1.930), vec3f(1.911, -7.995, 1.845), vec3f(2.052, -7.985, 1.730), vec3f(2.178, -7.995, 1.575));
    var along = array(vec3f(-0.132, -0.729, 0.672), vec3f(-0.171, -0.765, 0.621), vec3f(0.065, -0.809, 0.584), vec3f(0.023, -0.921, 0.388), vec3f(0.024, -0.953, 0.301),
                      vec3f(0.050, -0.400, 0.915), vec3f(0.060, -0.450, 0.891), vec3f(0.077, -0.364, 0.928), vec3f(0.090, -0.400, 0.912), vec3f(0.090, -0.330, 0.940));
    var up = array(vec3f(-0.426, 0.654, 0.625), vec3f(0.689, 0.357, 0.630), vec3f(0.862, 0.340, 0.376), vec3f(0.878, 0.205, 0.434), vec3f(0.898, 0.153, 0.413),
                   vec3f(-0.10, 0.910, 0.400), vec3f(-0.10, 0.885, 0.450), vec3f(-0.12, 0.920, 0.370), vec3f(-0.12, 0.905, 0.410), vec3f(-0.10, 0.940, 0.330));
    var half = array(vec2f(0.078, 0.076), vec2f(0.058, 0.064), vec2f(0.060, 0.066), vec2f(0.056, 0.062), vec2f(0.046, 0.052),
                     vec2f(0.076, 0.066), vec2f(0.043, 0.041), vec2f(0.039, 0.037), vec2f(0.036, 0.034), vec2f(0.032, 0.029));
    let first = select(0, 5, foot);
    for (var i = 0; i < 5; i++) {
        let k = first + i;
        let d = q - at[k];
        if (dot(d, d) < 0.03 && dot(d, up[k]) > -0.055) {
            let v = vec2f(dot(d, normalize(cross(along[k], up[k]))), dot(d, along[k])) / half[k];
            if (max(abs(v.x), abs(v.y)) < 1.5) { return vec4f(v, 1.0, f32(k)); }
        }
    }
    return vec4f(9.0, 9.0, 0.0, 0.0);
}

/// Тонкие извилистые линии поперёк оси: 1 на самой линии. wide и tall: как часто меняется рисунок
/// вдоль линии и поперёк неё.
fn crease(p: vec3f, axis: vec3f, wide: f32, tall: f32) -> f32 {
    let e1 = normalize(cross(axis, vec3f(0.31, 0.05, 0.95)));
    let e2 = cross(axis, e1);
    return 1.0 - abs(2.0 * noise3(vec3f(dot(p, e1) * wide, dot(p, axis) * tall, dot(p, e2) * wide) + 40.0) - 1.0);
}

/// Мятая старая кожа: две сетки линий, поперёк и наискось.
fn crepe(p: vec3f, axis: vec3f) -> f32 {
    let slant = normalize(axis + 0.75 * normalize(cross(axis, vec3f(0.31, 0.05, 0.95))));
    return max(crease(p, axis, 3.6, 17.0), 0.95 * crease(p, slant, 4.4, 19.0));
}

/// Волоски чёрточками: столбики в один пиксель вдоль way, в каждом отрезки случайной длины.
/// share: какая доля отрезков занята.
fn bristle(p: vec3f, way: vec3f, long: f32, share: f32, seed: f32) -> f32 {
    let a = normalize(cross(way, vec3f(0.21, 0.13, 0.97)));
    let b = cross(way, a);
    let column = vec2f(floor(dot(p, a) * SKIN_PIXELS), floor(dot(p, b) * 7.0));
    let along = dot(p, way) / long + hash(column + seed) * 7.0;
    let cell = floor(along);
    let own = hash(vec2f(column.x * 1.7 + column.y * 13.0 + seed, cell));
    return step(own, share) * step(fract(along), 0.40 + 0.55 * hash(vec2f(cell + seed, column.x + 3.0)));
}

/// То же на руке и ноге, развёрнутых в лист: x вокруг кости, y вдоль неё. Столбики в пространстве ложились здесь на кожу плашмя, и вместо
/// волосков выходили пятна.
fn limb_hairs(sheet: vec2f, way: vec2f, long: f32, share: f32, seed: f32) -> f32 {
    let column = floor(dot(sheet, vec2f(way.y, -way.x)) * SKIN_PIXELS);
    let along = dot(sheet, way) / long + hash(vec2f(column, seed)) * 7.0;
    let own = hash(vec2f(column * 1.7 + seed, floor(along)));
    return step(own, share) * step(fract(along), 0.40 + 0.55 * hash(vec2f(floor(along) + seed, column + 3.0)));
}

/// Насколько густо растут волосы в этой точке тела, 0..1, и в какую сторону лежат.
fn pelt(p: vec3f, place: Place) -> vec4f {
    let x = abs(p.x);
    let front = smoothstep(0.30, 0.75, p.z);
    // У каждого рисунок свой: край зон гуляет.
    let own = scene.marks.z;
    let wander = 0.55 * (noise3(vec3f(p.xy * 2.4, own * 17.0)) - 0.5) + 0.25 * (noise3(vec3f(p.xy * 6.0, own * 31.0)) - 0.5);
    let torso = 1.0 - max(place.upper, max(place.forearm, place.hand));
    let pads = 1.15 - length(vec2f((x - 0.72) / 0.78, (p.y - 4.05) / 0.72));
    let middle = min(0.95 - x / 0.34, 1.0 - abs(p.y - 3.95) / 1.15);
    let chest = scene.pelt[0].x * smoothstep(-0.10, 0.60, max(pads, middle) + wander) * front;
    // Дорожка идёт снизу до пупка (он на высоте 2,08) и выше не поднимается.
    let wide = 0.13 + 0.05 * exp(-pow((p.y - 2.02) / 0.10, 2.0)) + 0.24 * smoothstep(1.7, 0.9, p.y);
    let trail = scene.pelt[0].y * smoothstep(-0.25, 0.35, 1.0 - x / wide + 0.5 * wander) * (1.0 - smoothstep(2.04, 2.14, p.y)) * front;
    // Волосы живота сходят с груди к пупку сужаясь, а не лежат отдельным пятном.
    let belly = scene.pelt[0].z * smoothstep(0.0, 0.7, 1.05 - length(vec2f(x / mix(0.62, 0.95, smoothstep(2.0, 3.4, p.y)), (p.y - 2.55) / 1.55)) + wander) * front;
    let back = scene.pelt[0].w * smoothstep(-0.10, 0.60, 1.05 - length(vec2f((x - 0.85) / 0.95, (p.y - 4.6) / 0.95)) + wander) * (1.0 - front);
    let arms = scene.pelt[1].x * (0.95 * place.forearm + 0.35 * place.upper + 0.18 * place.hand * step(distance(vec3f(x, p.yz), WRIST), 0.55));
    let legs = scene.pelt[1].y * mix(0.45 * smoothstep(0.6, -1.2, p.y), 1.0, place.shin) * (1.0 - place.foot) * smoothstep(0.25, 0.60, 1.0 - 0.5 * place.fold + wander);
    let on_torso = max(max(chest, trail), max(belly, back)) * torso;
    // На груди волосы ложатся к середине и вниз, на животе к дорожке, на бёдрах вниз. Рука и голень: limb_hairs.
    let lie = select(place.axis * vec3f(1.0, -1.0, 1.0) + vec3f(0.35, 0.0, 0.2), vec3f(-sign(p.x) * 0.8, -0.75, 0.0), on_torso > 0.02);
    return vec4f(normalize(lie), max(on_torso, max(arms, legs)));
}

/// Рельеф старой шеи в десятках сантиметров: валик больше нуля, борозда меньше. От подбородка к ключицам кожа висит тяжами, на боку
/// идут косые складки от угла челюсти назад и вниз, под затылком частые поперечные. У горбатого голова приподнята, и кожа там собрана.
fn neck_folds(p: vec3f) -> f32 {
    let own = 30.0 * scene.marks.z + 4.0 * step(0.0, p.x);                    // у каждого свои, и слева не как справа
    let turn = atan2(abs(p.x), p.z - 0.20);                                   // 0 у горла, π сзади
    let drift = noise3(p * vec3f(4.0, 2.2, 4.0) + own) - 0.5 + 0.3 * (noise3(p * vec3f(12.0, 7.0, 12.0) + own) - 0.5);
    // Тяжи под подбородком сходятся, к ключицам расходятся веером. Самые заметные два посередине.
    let u = (turn / mix(0.80, 1.30, clamp((6.34 - p.y) / 0.80, 0.0, 1.0)) + 0.16 * drift - 0.17) / 0.31;
    let cord = pow(0.5 + 0.5 * cos(6.2832 * u), 1.6) - 0.35;
    let mine = 0.55 + 0.45 * hash(vec2f(floor(u + 0.5), floor(own * 7.0)));
    let throat = smoothstep(6.42, 6.26, p.y) * smoothstep(5.46, 5.70, p.y) * smoothstep(1.24, 1.06, p.z) * smoothstep(1.50, 1.10, turn);
    // На трапеции и плечах кожа натянута: складки только на самом столбе шеи.
    let column = smoothstep(0.92, 0.68, length(vec2f(p.x, p.z - 0.20)));
    // Сколько от линии под челюстью вниз и сколько от края волос. Складки разной глубины и местами прерываются.
    let low = p.y - 6.40 + 0.34 * (turn - 0.9) + 0.16 * drift;
    let slant = smoothstep(0.80, 1.20, turn) * smoothstep(2.50, 1.90, turn) * smoothstep(0.02, -0.08, low) * smoothstep(-0.60, -0.30, low);
    let under = p.y - 6.70 + 0.30 * (3.1416 - turn) + 0.09 * drift;
    let nape = smoothstep(1.60, 2.15, turn) * smoothstep(0.04, -0.04, under) * smoothstep(-0.55, -0.25, under) * mix(0.30, 1.0, scene.pelt[1].z);
    let line = vec2f(low / 0.150, under / 0.078) + 0.5;
    let depth = 0.35 + 0.65 * vec2f(hash(vec2f(floor(line.x), floor(own * 7.0) + 2.0)), hash(vec2f(floor(line.y), floor(own * 7.0) + 5.0)));
    let broken = smoothstep(0.30, 0.55, noise3(p * vec3f(3.1, 1.2, 3.1) + own + 11.0 * floor(line.y)));
    let groove = -depth * exp(-pow((fract(line) - 0.5) / vec2f(0.17, 0.24), vec2f(2.0)));
    return 0.024 * cord * mine * throat + (0.017 * groove.x * slant + 0.016 * groove.y * nape * (0.35 + 0.65 * broken)) * column;
}

/// Тело: цвет, а в w насколько кожа сухая и матовая. normal поправляет свет на складках.
fn body_skin(p: vec3f, at: vec2f, base: vec3f, normal: ptr<function, vec3f>) -> vec4f {
    var color = base;
    let q = vec3f(abs(p.x), p.yz);
    let place = placed(p);
    let bit = hash(floor(at) + 0.5);
    let old = scene.age.y;
    // Живая кожа не ровная: два близких тона переходят друг в друга через пиксель, без мягкого края.
    let blotch = noise3(p * 2.7) * 0.62 + noise3(p * 7.0) * 0.38;
    color *= mix(0.955, 1.025, step(0.5, blotch + 0.34 * (bit - 0.5))) * (1.0 + (0.055 + 0.05 * min(old, 1.0)) * (hash(floor(at) + 7.5) - 0.5));
    // Локти, колени, костяшки, пальцы и стопы розовее.
    let warm = scene.skin.w * (0.12 * place.fold + 0.70 * place.bone + 0.60 * place.knuckle * (1.0 - 0.6 * min(old, 1.0)) + 0.22 * place.hand + 0.25 * place.foot);
    color *= mix(vec3f(1.0), vec3f(1.06, 0.76, 0.70), clamp(warm + 0.10 * (bit - 0.5) * step(0.02, warm), 0.0, 0.85));
    let loose = clamp(min(old, 1.0) + 0.6 * scene.boots.w, 0.0, 1.0);
    if (q.x > 2.8 && q.y > 0.3) {
        color *= mix(vec3f(1.0), vec3f(0.74, 0.58, 0.53), arm_lines(q, loose) * (0.42 + 0.38 * loose));
    }
    var dry = 0.0;
    if (max(old, scene.age.x) > 0.04) {
        // Морщится всё тело: сильнее кисти, сгибы и предплечья, слабее грудь, спина и бёдра.
        let where_ = clamp(0.16 + 0.70 * place.hand + 0.42 * place.forearm + 0.34 * place.upper + 0.75 * place.fold + 0.22 * place.shin
                         + 0.26 * smoothstep(1.1, 0.5, abs(q.y - 2.2)) * (1.0 - place.upper - place.forearm), 0.0, 1.15);
        let k = min(old, 1.4) * where_;
        let e = 0.013;
        let line = crepe(p, place.axis);
        let slope = crepe(p + place.axis * e, place.axis) - crepe(p - place.axis * e, place.axis);
        *normal = normalize(*normal - place.axis * slope * 0.60 * min(k, 1.0));
        color *= mix(vec3f(1.0), vec3f(0.70, 0.57, 0.51), smoothstep(0.96 - 0.16 * k, 1.0, line) * min(0.22 + 0.42 * k, 0.66) * smoothstep(0.03, 0.25, k));
        // Кожа бледнее и желтее, местами пятнистая.
        color *= mix(vec3f(1.0), vec3f(0.97, 0.95, 0.89), min(old, 1.0) * 0.8) * (1.0 - 0.10 * min(old, 1.0) * smoothstep(0.55, 0.72, noise3(p * 4.6 + 9.0)));
        // Пигментные пятна там, где кожу всю жизнь жгло солнце.
        let sun = 0.12 + 0.88 * max(max(place.hand, 0.85 * place.forearm), max(0.55 * smoothstep(4.4, 5.2, q.y), 0.30 * place.shin));
        let edge = mix(0.92, 0.60, scene.age.w * sun);
        let blots = smoothstep(edge, edge + 0.08, noise3(p * 6.1 + 3.0)) * mix(1.0, smoothstep(0.25, 0.60, noise3(p * 19.0)), 0.6);
        color *= mix(vec3f(1.0), vec3f(0.66, 0.49, 0.38), blots * scene.age.w * (0.25 + 0.75 * sun));
        // Вены: синеватые, вдоль руки и по стопе. У худых старых рук видны сильнее.
        let bony = clamp(scene.flesh.x * 0.75 + 0.35 * scene.age.w, 0.0, 1.2);
        let side = normalize(cross(place.axis, vec3f(0.31, 0.05, 0.95)));
        let vein = smoothstep(0.90, 0.985, crease(p, side, 1.5, 7.5)) * (0.9 * place.hand + 0.45 * place.forearm + 0.55 * place.foot + 0.15 * place.shin);
        let back = mix(1.0, smoothstep(-0.03, 0.05, dot(q - WRIST, HAND_BACK)), place.hand);
        color *= mix(vec3f(1.0), vec3f(0.66, 0.74, 0.84), vein * back * bony);
        // Складки кожи на костяшках. Сухожилия и впадины между ними: cords.
        if (place.hand > 0.1) {
            color *= mix(vec3f(1.0), vec3f(0.72, 0.60, 0.55), place.knuckle * step(0.55, crease(p, place.axis, 2.0, 20.0)) * min(old, 1.0) * 0.7);
        }
        dry = min(old, 1.0);
    }
    if (scene.flesh.w > 0.5) {
        let grown = pelt(p, place);
        if (grown.w > 0.02) {
            // Волоски лежат вразнобой: большинство по росту, остальные вниз и наискось.
            let down = normalize(vec3f(0.30 * sign(p.x), -1.0, 0.0) * 0.75 + grown.xyz * 0.25);
            let slant = normalize(grown.xyz + 0.9 * cross(grown.xyz, vec3f(0.21, 0.13, 0.97)));
            var main = 0.0;
            var other = 0.0;
            let arm = max(place.forearm, max(place.upper, place.hand)) > 0.5;
            let limb = arm || q.y < 0.30;
            if (limb) {
                // На предплечье волосы лежат к кисти и к мизинцу, на ноге вниз. Они тоньше, чем на груди: штрихи короче и бледнее, иначе
                // похожи на царапины.
                var bone = SHANK;
                var round = 0.50;
                if (arm) { bone = FOREARM; round = 0.40; } else if (q.y > KNEE.y) { bone = THIGH; round = 0.72; }
                let d = q - bone.joint;
                let sheet = vec2f(atan2(dot(d, bone.front), dot(d, bone.out)) * round, dot(d, bone.along));
                let lean = select(0.22, -0.48, arm);
                main = limb_hairs(sheet, normalize(vec2f(lean, 1.0)), 0.12, 0.34 * grown.w, 1.0);
                other = max(limb_hairs(sheet, normalize(vec2f(lean * 0.3, 1.0)), 0.10, 0.22 * grown.w, 5.0), limb_hairs(sheet, normalize(vec2f(lean * 2.0, 1.0)), 0.09, 0.16 * grown.w, 9.0));
            } else {
                main = bristle(p, grown.xyz, 0.13, 0.42 * grown.w, 1.0);
                other = max(bristle(p, down, 0.11, 0.30 * grown.w, 5.0), bristle(p, slant, 0.09, 0.20 * grown.w, 9.0));
            }
            // Кожа под густыми волосами чуть темнее: видны корни.
            color *= mix(vec3f(1.0), vec3f(0.86, 0.82, 0.80), grown.w * 0.7);
            color = mix(color, scene.hair.rgb * 0.50 + color * 0.12, max(main, other * 0.85) * (0.20 + 0.60 * smoothstep(0.03, 0.55, grown.w)) * select(1.0, 0.70, limb));
        }
    }
    if (p.z > 0.8 && abs(p.y - NAVEL) < 0.25 && q.x < 0.25) {
        // Пупок: ямка, сверху тень, снизу светлый край. У худых вытянут вверх, у полных шире и прикрыт
        // складкой, с годами опускается и она.
        let plump = clamp(scene.boots.w + 0.25 * scene.age.x, 0.0, 1.0);
        let v = vec2f(p.x, p.y - NAVEL) / mix(vec2f(0.042, 0.064), vec2f(0.082, 0.044), plump);
        let r = length(v) + 0.16 * (bit - 0.5);
        let rim = exp(-pow((r - 1.30) / 0.28, 2.0));
        color *= mix(vec3f(1.0), vec3f(1.07, 1.05, 1.04), rim * step(v.y, 0.0));
        color *= mix(vec3f(1.0), vec3f(0.80, 0.72, 0.69), rim * step(0.0, v.y) * (0.75 + 0.25 * plump));
        color *= mix(vec3f(1.0), vec3f(0.40, 0.28, 0.25), (1.0 - smoothstep(0.55, 1.05, r)) * (0.80 + 0.20 * smoothstep(-0.6, 0.5, v.y)));
    }
    if (scene.flesh.y > 0.5 && p.z > 0.9) {
        let r = length(vec2f(q.x - 1.005, q.y - 3.925)) + 0.012 * (bit - 0.5);
        color = mix(color, color * vec3f(0.74, 0.52, 0.48), 1.0 - smoothstep(0.095, 0.115, r));
        color *= mix(vec3f(1.0), vec3f(0.80, 0.68, 0.66), 1.0 - smoothstep(0.030, 0.042, r));
    }
    return vec4f(color, dry);
}

@fragment
fn fs_skin(raw: Pixel) -> @location(0) vec4f {
    let head = raw.rest.y > 5.5 && abs(raw.rest.x) < 1.2;
    let side_uv = side_view(raw.local);
    let head_uv = around_head(raw.rest);
    // На губах и веках пиксель вдвое мельче: в двух миллиметрах потерялись бы изгиб края и складка.
    // Тело крупнее головы, и пиксель на нём крупнее: 4 мм. На руках от локтя, стопах, сосках и пупке 2 мм, как на лице.
    let chest = min(length(vec2f(abs(raw.rest.x) - 1.005, raw.rest.y - 3.925)), length(raw.rest.xy - vec2f(0.0, NAVEL))) < 0.20 && raw.rest.z > 0.8;
    // У старых мелкая сетка морщин по всему телу: на крупном пикселе она стала бы полосами.
    let detail = scene.age.y > 0.25 || scene.flesh.w > 0.5 || chest || raw.rest.y < -7.2 || (abs(raw.rest.x) > 2.9 && raw.rest.y > 0.3);
    let body_pixels = select(CLOTH_PIXELS, SKIN_PIXELS, detail);
    let coarse = to_texel(select(side_uv * body_pixels, head_uv * SKIN_PIXELS, head));
    let fine = to_texel(head_uv * EYE_PIXELS);
    let on_mouth = head && raw.masks.x > 0.36 && raw.rest.z > 0.9;
    let on_lid = head && abs(raw.rest.y - 7.52) < 0.12 && abs(raw.rest.x) < 0.62 && raw.rest.z > 0.75;
    // Ногти тоже мелкие: на пальцах ног в двух миллиметрах от них остались бы клочки.
    let on_nail = nail(vec3f(abs(raw.rest.x), raw.rest.yz)).z > 0.5;
    let finest = to_texel(side_uv * EYE_PIXELS);
    // Насколько губа здесь тонкая: какая доля её высоты приходится на миллиметр. У уголков рта она тоньше пикселя рисунка.
    let moved = max(vec2f(length(dpdx(raw.rest.xy)), length(dpdy(raw.rest.xy))) * 100.0, vec2f(1e-4));
    let steep = 2.0 * length(vec2f(dpdx(raw.masks.x), dpdy(raw.masks.x)) / moved);
    let in = snapped(raw, select(select(coarse, fine, on_mouth || on_lid), finest, on_nail));
    let p = in.rest;
    let face = p.y > 5.5 && abs(p.x) < 1.2;
    // Без пигмента кожа молочно-белая, чуть розовая: одинаковая у людей любого тона.
    let pale = bleached(p);
    let whitened = vec3f(0.84, 0.66, 0.58);
    // На ярком свету светлая кожа выгорала бы в бледно-розовый пластик: берём её темнее и гуще.
    let fair = smoothstep(0.08, 0.50, dot(scene.skin.rgb, vec3f(0.3, 0.6, 0.1)));
    let depth = mix(vec3f(0.94, 0.92, 0.90), vec3f(0.80, 0.735, 0.68), fair);
    var color = mix(scene.skin.rgb * depth, whitened * 0.92, pale);
    var mirror = 0.024;                                                       // кожа отражает около 2,5% света
    var rough = 0.60 + 0.10 * scene.age.y;                                    // с годами суше
    var normal = normalize(in.normal);
    let base_normal = normal;
    let body_tone = color;
    let side = vec2f(abs(p.x), p.y);
    let uv = unroll(p);
    // Производные считаем до любых условий: иначе браузер с WebGPU не примет шейдер.
    let grain = fwidth(raw.rest.x);
    let rest_x = dpdx(raw.rest);
    let rest_y = dpdy(raw.rest);
    let world_x = dpdx(raw.world);
    let world_y = dpdy(raw.world);
    var mouth = 0.0;
    var scalp = 0.0;
    var open = in.masks.w;                                                    // насколько место открыто небу
    if (face) {
        // У угла рта и у крыла носа кожа в сетке собрана в щель. У живого лица там мягкая ямка, а не чёрная чёрточка: свет
        // кладём, как на щеке рядом.
        // Черты лица заданы местом спереди: на той же высоте и так же далеко вбок есть и затылок, его не трогаем.
        let front = smoothstep(0.15, 0.55, p.z);
        let pit = front * max(spot(side, vec2f(0.292, 6.752), vec2f(0.062, 0.050)) * (1.0 - smoothstep(0.30, 0.50, in.masks.x)), 0.75 * spot(side, vec2f(0.190, 6.985), vec2f(0.050, 0.075)));
        open = mix(open, 1.0, pit);
        normal = normalize(mix(normal, normalize(vec3f(0.62 * sign(p.x), 0.02, 0.80)), 0.72 * pit));
        // Кожа между веком и бровью тонкая, её подсвечивает свет от щеки и скулы. Без этого там лежала тёмная полоса, как от густых теней,
        // и молодые выглядели уставшими. С годами веко западает, и тень возвращается.
        let lid = front * spot(side, vec2f(0.290, 7.505), vec2f(0.175, 0.062)) * mix(0.62, 0.30, ripe());
        open = mix(open, 1.0, lid);
        normal = normalize(mix(normal, normalize(vec3f(0.30 * sign(p.x), 0.10, 0.95)), lid));
        mouth = smoothstep(0.30, 0.50, in.masks.x);
        // Лоб, нос и верх щёк чуть жирнее, поэтому блестят сильнее остального лица.
        let oily = spot(p.xy, vec2f(0.0, 7.08), vec2f(0.11, 0.24)) + 0.7 * spot(p.xy, vec2f(0.0, 7.80), vec2f(0.34, 0.16)) + 0.5 * spot(side, vec2f(0.40, 7.14), vec2f(0.13, 0.09));
        rough -= 0.10 * front * min(oily, 1.0);
        // Соседние пиксели кожи чуть разного тона, иначе она выглядит литой.
        let tone_ = hash(floor(head_uv * SKIN_PIXELS) + 0.5);
        // Ровный тон кожи читается как молодость, пёстрый прибавляет годы.
        let patchy = mix(0.62, 1.0, ripe());
        color *= 1.0 + 0.10 * (tone_ - 0.5) + patchy * (0.15 * (noise3(p * 6.0) - 0.5) + 0.10 * (noise3(p * 26.0) - 0.5));
        // Кровь под кожей лежит неровно: где-то розовее, где-то желтее.
        color *= mix(vec3f(1.0), mix(vec3f(0.97, 1.045, 1.03), vec3f(1.06, 0.89, 0.87), noise3(p * 13.0 + vec3f(5.0))), patchy);
        let warm = scene.skin.w * (in.masks.z * 0.65 + front * (spot(side, vec2f(0.42, 7.07), vec2f(0.24, 0.17)) * 0.70 + spot(p.xy, vec2f(0.0, 7.03), vec2f(0.13, 0.11)) * 0.85
                 + spot(p.xy, vec2f(0.0, 6.42), vec2f(0.16, 0.10)) * 0.45 + spot(side, vec2f(0.29, 7.31), vec2f(0.15, 0.04)) * 0.45));
        color *= mix(vec3f(1.0), vec3f(1.06, 0.60, 0.54), clamp(warm * 1.15, 0.0, 0.9));
        color *= mix(vec3f(1.0), vec3f(0.88, 0.76, 0.76), in.masks.y * mix(0.34, 0.55, ripe()));
        color *= 1.0 - mix(0.03, 0.10, ripe()) * front * spot(side, vec2f(0.20, 7.28), vec2f(0.10, 0.05));
        // Доля пути от линии рта (0) до края красной каймы (1). Край чуть неровный: кожа переходит
        // в губу не по линейке. Над верхней губой по краю идёт светлый валик.
        let reach = (1.0 - in.masks.x) * 2.0 + select(4.0, 0.0, p.z > 0.9);
        let above = from_mouth_line(p.xy) > 0.0;
        let ragged = 0.10 * (noise(vec2f(p.x * 90.0, p.y * 60.0)) - 0.5);
        // У самого угла все кольца губ сходятся в точку, и линия рта заползала бы крючком на щёку: за углом рисунка губ нет.
        let lips = (1.0 - smoothstep(0.93, 1.07, reach + ragged)) * (1.0 - smoothstep(0.236, 0.258, side.x));
        color *= 1.0 + 0.05 * exp(-pow((reach - 1.22) / 0.12, 2.0)) * f32(above);
        color *= mix(vec3f(1.0), vec3f(0.42, 0.27, 0.23), painted(p, reach));
        if (lips > 0.0) {
            let away = from_mouth_line(p.xy);
            // Издалека бороздки мельче пикселя: гасим их, чтобы не рябило.
            let near = 1.0 - smoothstep(0.35, 1.1, grain * 120.0);
            let dry = 1.0 + 0.8 * scene.age.y;                                 // с годами губы суше
            let relief = mix(0.72, lip_relief(p.xy), near);
            let e = 0.0022;
            let across = (lip_relief(p.xy + vec2f(e, 0.0)) - lip_relief(p.xy - vec2f(e, 0.0))) * near;
            normal = normalize(normal - vec3f(across * 0.72 * dry * lips, 0.0, 0.0));
            // Дно бороздок темнее и краснее, середина губы светлее краёв, цвет чуть пятнистый.
            var tint = mix(scene.lips.rgb * mix(0.94, 0.82, fair), vec3f(0.62, 0.32, 0.28), pale) * mix(vec3f(0.66, 0.50, 0.50), vec3f(1.10, 1.06, 1.06), relief);
            tint *= (0.90 + 0.20 * noise(p.xy * 24.0)) * (0.92 + 0.16 * exp(-pow(p.x / 0.10, 2.0)));
            tint *= mix(vec3f(1.0), vec3f(0.76, 0.60, 0.60), exp(-reach / 0.30));          // внутри темнее и краснее
            tint *= select(vec3f(1.04, 1.02, 1.02), vec3f(0.88, 0.80, 0.80), above);                                 // верхняя губа смотрит вниз и темнее
            // К самому краю цвет губ слабеет, поэтому они не похожи на наклейку.
            color = mix(color, tint, lips * scene.lips.w * (1.0 - 0.30 * smoothstep(0.55, 1.0, reach)));
            // Губы влажные, но в бороздках и в самой щели блика нет: иначе рот кажется приоткрытым.
            let wet = smoothstep(0.12, 0.42, reach);
            mirror = mix(mirror, 0.036 * relief * wet, lips);
            rough = mix(rough, mix(0.95, 0.38 * dry, wet), lips);
        }
        if (p.z > 0.9 && side.x < 0.27) {
            // Линия между губами: тонкая посередине, глубже к углам и нигде не тоньше пикселя. Раньше она терялась за 2 мм до уголков, и рот казался
            // маленьким (владелец, 02.01.2027).
            let thin = max(mix(0.12, 0.24, smoothstep(0.10, 0.24, side.x)), 0.60 * steep);
            let line = exp(-pow((1.0 - in.masks.x) * 2.0 / thin, 2.0)) * (1.0 - smoothstep(0.238, 0.256, side.x));
            // У самого уголка кольца губ сошлись в точку, там линию ведём по её месту на нейтральном лице.
            let end = exp(-pow((p.y - 6.736 + 0.0157 * smoothstep(0.195, 0.239, side.x)) / 0.0068, 2.0)) * smoothstep(0.180, 0.205, side.x) * (1.0 - smoothstep(0.2375, 0.2470, side.x));
            color *= mix(vec3f(1.0), vec3f(0.36, 0.26, 0.25), max(line, 0.85 * end));
        }
        color *= mix(vec3f(1.0), vec3f(0.62, 0.42, 0.32), freckles(p, head_uv, true) * (1.0 - lips) * (1.0 - pale) * (1.0 - spot(side, vec2f(0.180, 6.95), vec2f(0.075, 0.095))) * 0.62);
        let lines = wrinkles(p, uv);
        normal = normalize(normal + lines.xyz);
        color *= mix(vec3f(1.0), vec3f(0.40, 0.29, 0.26), lines.w);
        color *= mix(vec3f(1.0), vec3f(0.70, 0.54, 0.44), age_spots(p) * (1.0 - lips) * 0.58);
        let dots = 0.55 + 0.45 * smoothstep(0.35, 0.65, noise3(p * 118.0));
        let zones = rooted(p);
        let torn = 0.05 * (dots - 0.8);
        // Щетина и пушок: короткие чёрточки вдоль роста, кожа между ними видна.
        let hairs = hash(floor(head_uv * vec2f(SKIN_PIXELS, 0.5 * SKIN_PIXELS)) + 3.5);
        // Борода и усы. До 1 бледная щетина, дальше гуща: между прядями видна не щека, а тёмные корни.
        let grown = vec2f(scene.marks.y, scene.marks.w) * smoothstep(vec2f(-0.02), vec2f(0.05), zones.zw + torn) * (1.0 - lips);
        // Чья здесь щетина: спереди под скулой и на шее борода, выше и на затылке голова.
        // Перед ухом борода доходит выше: иначе верх её зоны красился щетиной головы, и на бритом виске оставалась строчка точек.
        let on_cheek = step(p.y, 7.12 + 0.20 * smoothstep(0.58, 0.66, p.z)) * step(mix(0.42, 0.02, smoothstep(7.0, 6.75, p.y)), p.z);
        let regrown = scene.freckles[1].z * smoothstep(-0.03, 0.05, zones.y + 0.08 * (hairs - 0.6)) * on_cheek * (1.0 - lips);
        let beard = max(max(grown.x, grown.y), regrown);
        let thick = clamp(beard - 1.0, 0.0, 1.0);
        color = mix(color, mix(scene.hair.rgb * 0.50 + scene.skin.rgb * 0.06, scene.hair.rgb * 0.36, thick), mix(cover(min(beard, 1.0), hairs), 0.97, thick));
        // Кожа под причёской: чтобы между прядями не светилась лысина. Здесь просвечивает не краска,
        // а гуща тёмных корней, поэтому цвет глубокий и в тени. Вдоль пробора корни светлее, и видно
        // мелкие волоски: сам пробор в один пиксель.
        let away = abs(p.x - scene.hairline.y - 0.012 * (noise(vec2f(p.z * 9.0, 3.0)) - 0.5));
        let parting = (1.0 - smoothstep(0.006, 0.014, away)) * step(7.9, p.y) * smoothstep(-0.30, -0.10, p.z);
        let bare = 1.0 - smoothstep(0.10, 0.35, in.masks.z);                  // на ушах волосы не растут
        scalp = scene.hairline.x * smoothstep(-0.03, 0.07, zones.x + torn) * bare;
        let fuzz = cover(scene.hairline.z, hairs) * smoothstep(-0.05, 0.05, zones.y + 0.10 * (hairs - 0.6)) * bare * (1.0 - scalp) * (1.0 - on_cheek);
        color = mix(color, scene.hair.rgb * 0.62 + scene.skin.rgb * 0.06, fuzz);
        let roots = 0.75 + 0.50 * hash(floor(head_uv * CLOTH_PIXELS) + 9.5);
        let deep = scene.hair.rgb * mix(0.62, 0.30 * roots, scalp);
        color = mix(color, mix(deep, scene.hair.rgb * 0.55 + scene.skin.rgb * 0.22, parting * (0.45 + 0.55 * hairs)), min(scalp * 1.15, 0.97));
        mirror *= 1.0 - max(max(min(beard, 1.0) * 0.8, fuzz * 0.8), scalp);
        scalp = max(scalp, max(fuzz * 0.7, min(beard, 1.0) * thick));             // под гущей волос кожа не светится
    }
    // Шея общая: от челюсти к плечам рисунок лица плавно сменяется рисунком тела, и границы не видно.
    let trunk = select(1.0, smoothstep(6.42, 5.72, p.y), face);
    if (trunk > 0.0) {
        var bent = base_normal;
        let skin = body_skin(p, select(side_uv * body_pixels, head_uv * SKIN_PIXELS, face), body_tone, &bent);
        let deep = carved(p, in.under);
        // Впадины темнее, и темнее склоны, которые смотрят вниз: туда не достаёт свет неба.
        let bumped = on_skin(deep.xyz, base_normal, rest_x, rest_y, world_x, world_y);
        let dim = min(0.40 * deep.w + 0.50 * max(-bumped.y, 0.0), 0.75);
        color = mix(color, skin.rgb * mix(vec3f(1.0), vec3f(0.72, 0.60, 0.55), dim), trunk);
        normal = normalize(mix(normal, bent, trunk) + bumped);
        rough += 0.12 * skin.w * trunk;
        mirror = mix(mirror, 0.024, trunk);
    }
    // Складки старой шеи. У полных кожа натянута жиром.
    let hung = smoothstep(0.10, 0.95, 0.55 * scene.age.x + 0.45 * scene.age.y) * (1.0 - 0.8 * scene.boots.w);
    if (hung > 0.01 && p.y > 5.4 && p.y < 6.8 && abs(p.x) < 1.1) {
        let e = 0.011;
        let out = normalize(vec3f(p.x, 0.0, p.z - 0.20));
        let aside = vec3f(out.z, 0.0, -out.x);
        let here = neck_folds(p) * hung;
        let tilt = (aside * (neck_folds(p + aside * e) - neck_folds(p - aside * e)) + vec3f(0.0, neck_folds(p + vec3f(0.0, e, 0.0)) - neck_folds(p - vec3f(0.0, e, 0.0)), 0.0)) * hung / (2.0 * e);
        normal = normalize(normal + on_skin(tilt, base_normal, rest_x, rest_y, world_x, world_y));
        color *= mix(vec3f(1.0), vec3f(0.52, 0.39, 0.35), clamp(-here / 0.014, 0.0, 1.0) * 0.50) * (1.0 + 0.05 * clamp(here / 0.014, 0.0, 1.0));
    }
    if (!face) {
        color *= mix(vec3f(1.0), vec3f(0.62, 0.42, 0.32), freckles(p, side_uv, false) * (1.0 - pale) * 0.55);
    }
    // Кисти и стопы: сухожилия под кожей и ногти.
    let q = vec3f(abs(p.x), p.yz);
    if ((q.x > 4.2 && q.y > 0.3 && q.y < 2.2) || (q.y < -7.15 && q.z > 0.5)) {
        let foot = q.y < 0.0;
        let bony = clamp(0.16 + 0.85 * scene.flesh.x + 0.45 * scene.age.w, 0.0, 1.25) * (1.0 - 0.9 * scene.boots.w);
        let above = select(smoothstep(0.02, 0.10, dot(q - WRIST, HAND_BACK)), smoothstep(-8.02, -7.95, q.y), foot);
        let e = 0.016;
        let here = cords(q, foot);
        let mirrored = vec3f(sign(p.x), 1.0, 1.0);
        let slope = vec3f(cords(q + vec3f(e, 0.0, 0.0), foot), cords(q + vec3f(0.0, e, 0.0), foot), cords(q + vec3f(0.0, 0.0, e), foot)) - here;
        normal = normalize(normal + on_skin(slope / e * mirrored * bony * above, base_normal, rest_x, rest_y, world_x, world_y));
        if (!foot && dot(q - WRIST, HAND_BACK) < 0.02) {
            color *= mix(vec3f(1.0), vec3f(0.76, 0.60, 0.55), palm_lines(q) * (1.0 - above) * (0.75 + 0.25 * min(scene.age.y, 1.0)));
        }
        let n = nail(q);
        if (n.z > 0.5) {
            let r = pow(pow(abs(n.x), 3.4) + pow(abs(n.y), 3.4), 1.0 / 3.4);
            // Пластинка чуть светлее и розовее кожи, край отрос светлой полоской, у корня луночка, вокруг тень валика.
            let old = clamp(scene.age.y, 0.0, 1.0);
            var plate = mix(color, mix(vec3f(0.50, 0.33, 0.28), vec3f(0.80, 0.56, 0.48), fair), 0.42);
            plate = mix(plate, vec3f(0.74, 0.62, 0.42), 0.45 * old);
            plate *= 1.0 + 0.10 * step(n.y, -0.42) * step(abs(n.x), 0.62) - 0.08 * old * step(0.5, fract(n.x * 2.5));
            plate = mix(plate, mix(vec3f(0.62, 0.50, 0.40), vec3f(0.86, 0.78, 0.66), fair), 0.60 * step(0.70, n.y));
            let on = step(r, 1.0);
            color = mix(color * mix(1.0, 0.74, step(r, 1.42) * step(n.y, 0.75)), plate, on);
            mirror = mix(mirror, 0.045, on);
            rough = mix(rough, mix(0.36, 0.60, old), on);
        }
    }
    let mole = moles(p);
    color *= mix(vec3f(1.0), mix(vec3f(0.46, 0.33, 0.28), vec3f(0.92, 0.66, 0.62), scene.hairline.w), mole);      // без краски родинка бледно-розовая
    mirror *= 1.0 - mole;                                                     // иначе на тёмной коже они светлеют
    // Край кожи против света просвечивает тёплым.
    let s = Surface(color, mix(vec3f(0.42, 0.22, 0.17), vec3f(0.30), scalp), vec3f(mirror), clamp(rough, 0.2, 1.0), open * (1.0 - 0.35 * scalp), color * vec3f(0.62, 0.36, 0.30) * (1.0 - mouth), 0.0);
    return vec4f(screen(lit(s, normal, in.world)), 1.0);
}

// --- Глаза --------------------------------------------------------------------------

/// Глаз рисуем по клеткам: зрачок всегда ровный и сдвигается за взглядом целыми клетками.
/// Размеры в миллиметрах, почти настоящие: радужка 13, зрачок 5. С радужкой в 17 мм взгляд был кукольным и пугал:
/// большие глаза при живой коже это верный путь в «зловещую долину» (MacDorman, 2009).
const IRIS = 0.76;

@fragment
fn fs_eye(raw: Pixel) -> @location(0) vec4f {
    let q = (raw.rest.xy - vec2f(sign(raw.rest.x) * 0.289, 7.392)) * EYE_PIXELS;
    let wide = max(fwidth(q.x), fwidth(q.y));
    let in = snapped(raw, to_texel(q + 0.5));
    let mm = 100.0 / EYE_PIXELS;
    let cell = mix(floor(q + 0.5), q, smoothstep(0.45, 0.9, wide));
    let turned_by = select(scene.squint.xy, scene.squint.zw, raw.rest.x > 0.0);
    let gaze = floor((normalize(scene.gaze.xyz).xy + turned_by) * 15.5 / mm + 0.5);         // радиус глаза 15,5 мм
    let at = (cell - gaze) * mm / (scene.sky_top.w * IRIS);
    let r = length(at);
    // У каждой клетки радужки свой оттенок: лучики. Край темнее, низ светлее, верх в тени века.
    let ray = floor(atan2(at.y, at.x) * 3.2) + floor(r / 2.6) * 31.0;
    let rays = 0.80 + 0.26 * hash(vec2f(ray, 5.0)) + 0.16 * hash(cell - gaze + vec2f(17.0, 5.0));
    let grey = vec3f(dot(scene.iris.rgb, vec3f(0.30, 0.59, 0.11)));
    var iris = mix(grey, scene.iris.rgb, 0.80) * rays * mix(vec3f(0.98, 0.84, 0.66), vec3f(0.56), smoothstep(3.2, 5.8, r)) * (1.0 - 0.09 * at.y);
    // Без краски радужка прозрачная: сквозь неё и сквозь зрачок идёт красный свет от глазного дна. У зрачка он сильнее всего, к краю остаётся
    // сиреневый. Чем прямее глаз смотрит на нас, тем он краснее, как на снимке со вспышкой.
    let straight = pow(max(dot(normalize(in.normal), normalize(scene.eye.xyz - in.world)), 0.0), 3.0);
    let red = scene.freckles[1].w * (0.55 + 0.45 * straight);
    iris = mix(iris, vec3f(0.56, 0.115, 0.125) * rays, red * mix(0.92, 0.34, smoothstep(3.4, 7.2, r)));
    iris *= 1.0 - mix(0.70, 0.34, scene.freckles[1].w) * smoothstep(6.2, 7.8, r);
    iris = mix(mix(vec3f(0.012, 0.010, 0.012), vec3f(0.20, 0.012, 0.016), red), iris, smoothstep(3.1, 3.7, r));
    // Белок не белый: он влажный, в тени век, к уголкам розовеет.
    let white = vec3f(0.445, 0.405, 0.375) * (0.96 + 0.06 * hash(cell)) * mix(vec3f(1.0), vec3f(0.94, 0.70, 0.66), smoothstep(9.0, 15.5, abs(cell.x) * mm));
    let color = mix(iris, white, smoothstep(8.2, 9.2, r));
    // Верхнее веко бросает тень на глаз, нижнее и уголки притеняют его слабее.
    let lid = (1.0 - 0.80 * smoothstep(7.352, 7.440, in.rest.y)) * (1.0 - 0.26 * smoothstep(7.350, 7.325, in.rest.y)) * (1.0 - 0.45 * smoothstep(0.06, 0.15, abs(abs(in.rest.x) - 0.289)));
    let s = Surface(color * lid, vec3f(0.35), vec3f(0.0), 1.0, 1.0, vec3f(0.0), 0.0);
    let n = normalize(in.normal);
    var out = lit(s, n, in.world);
    let v = normalize(scene.eye.xyz - in.world);
    // Блик размером около 2 мм.
    let glint = step(0.9958, dot(n, normalize(vec3f(0.30, 0.36, 0.0) + v))) * step(r, 8.6);
    out = mix(out, vec3f(0.96), glint * 0.92);
    return vec4f(screen(out), 1.0);
}

@fragment
fn fs_lash(in: Pixel) -> @location(0) vec4f {
    let at = in.masks.xy * LASH;
    let wide = max(fwidth(at), vec2f(1e-4));
    // Вблизи точки рисунка чёткие, граница между ними сглажена на одну точку экрана. Издалека берём
    // уменьшенную копию: отдельных ресниц не видно, остаётся мягкая тень по краю века.
    let sharp = floor(at - 0.5) + 0.5 + clamp((fract(at - 0.5) - 0.5) / min(wide, vec2f(1.0)) + 0.5, vec2f(0.0), vec2f(1.0));
    let far = clamp(log2(max(wide.x, wide.y)), 0.0, 3.0);
    // Уменьшаясь, тонкие линии бледнеют сильнее, чем в жизни: возвращаем им плотность.
    let ink = pow(textureSampleLevel(lash_art, wrinkle_sampler, sharp / LASH, i32(scene.gaze.w), far).r, 1.0 / (1.0 + 0.45 * far));
    // Цвет от волос, но темнее: у светловолосых ресницы коричневые, а не чёрные.
    let color = mix(mix(scene.hair.rgb * 0.28, vec3f(0.018, 0.013, 0.012), 0.58), scene.hair.rgb * 0.85, scene.pelt[1].w);
    let s = Surface(color, vec3f(0.2), vec3f(0.0), 1.0, 1.0, vec3f(0.0), 0.0);
    return vec4f(screen(lit(s, in.normal, in.world)), ink);
}

// --- Брови ---------------------------------------------------------------------------
// Отдельная полоска со своей сеткой (engine/src/brow.rs). Всё в миллиметрах: вдоль брови от носа к виску и поперёк от её середины.

/// На сколько полоска длиннее самой брови с каждого конца.
const BROW_SPARE = 0.04;

/// Сколько волос в этом месте брови, 0..1. `side`: левая или правая, чтобы волоски не повторялись зеркально.
fn brow_hair(at: vec2f, side: f32, far: f32) -> f32 {
    let u = at.x / scene.brow.x;
    let t = clamp(u, 0.0, 1.0);
    let k = min(u32(t * 7.0), 6u);
    let half = mix(scene.brow_half[k / 4u][k % 4u], scene.brow_half[(k + 1u) / 4u][(k + 1u) % 4u], t * 7.0 - f32(k));
    // Волоски у носа растут вверх, дальше ложатся к виску.
    let lie = mix(0.30, 0.83, smoothstep(0.0, 0.35, t));
    // У подправленных бровей край ровнее: лишние волоски убраны, но сами волоски те же. Издалека отдельных волосков не видно.
    let grain = select(1.0, 0.55, scene.brow.z > 0.5) * (1.0 - smoothstep(0.7, 2.0, far));
    let strokes = mix(0.5, noise(vec2f(at.x * 0.96 - at.y * lie + side * 37.0, at.y * 0.21)), grain);
    let ends = smoothstep(-0.03, 0.09, u + 0.05 * (strokes - 0.5)) * (1.0 - smoothstep(0.82, 1.0, u));
    // Волосков больше всего в середине, у носа их втрое меньше, к хвосту редеют: так на средних лицах живых людей.
    let thickness = mix(0.34, 1.0, smoothstep(0.0, 0.36, t)) * mix(1.0, 0.72, smoothstep(0.60, 1.0, t));
    // Сквозь волоски просвечивает кожа: сплошная заливка смотрелась бы наклейкой.
    return ends * thickness * mix(0.66, 1.06, strokes) * (1.0 - smoothstep(half * (0.35 + 0.40 * strokes) - far * 0.5, half * (0.80 + 0.40 * strokes) + 0.5 + far * 0.5, abs(at.y)));
}

@fragment
fn fs_brow(in: Pixel) -> @location(0) vec4f {
    let at = vec2f((in.masks.x * (1.0 + 2.0 * BROW_SPARE) - BROW_SPARE) * scene.brow.x, (in.masks.y * 2.0 - 1.0) * scene.brow.y);
    let side = step(0.0, in.rest.x);
    let wide = max(fwidth(at), vec2f(1e-4));
    let far = max(wide.x, wide.y);
    // Пиксели рисунка по миллиметру, как на губах. Вблизи они чёткие, а граница между ними сглажена на одну точку экрана.
    let cell = floor(at - 0.5) + 0.5;
    let f = clamp((fract(at - 0.5) - 0.5) / min(wide, vec2f(1.0)) + 0.5, vec2f(0.0), vec2f(1.0));
    let low = mix(brow_hair(cell, side, far), brow_hair(cell + vec2f(1.0, 0.0), side, far), f.x);
    let top = mix(brow_hair(cell + vec2f(0.0, 1.0), side, far), brow_hair(cell + vec2f(1.0, 1.0), side, far), f.x);
    // В пятне витилиго волоски тоже белые, у альбиноса светлые.
    let color = mix(scene.hair.rgb * mix(0.60, 0.92, scene.pelt[1].w), vec3f(0.78, 0.74, 0.70), step(0.9, bleached(in.rest)));
    let s = Surface(color, vec3f(0.2), vec3f(0.0), 1.0, 1.0, vec3f(0.0), 0.0);
    return vec4f(screen(lit(s, in.normal, in.world)), mix(low, top, f.y) * 0.94 * scene.sky_bottom.w);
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
    @location(6) uv: vec2f,        // место на развёртке пряди в пикселях, у ёжика и афро нули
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
    out.tangent = (m * vec4f(v.tangent, 0.0)).xyz;
    out.strand = v.tangent;
    out.uv = vec2f(v.edge, (v.cover.x * 65280.0 + v.cover.y * 255.0) / 16.0);
    return out;
}

@fragment
fn fs_hair(raw: HairPixel, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    // Прядь красим по её собственной развёртке: столбец пикселей это волосок от корня до конца.
    let woven = raw.uv.y > 0.5;
    let by_strand = to_texel(raw.uv);
    let by_place = to_texel(side_view(raw.rest) * CLOTH_PIXELS);
    let o = select(by_place, by_strand, woven);
    var in = raw;
    in.world += dpdx(raw.world) * o.x + dpdy(raw.world) * o.y;
    in.normal += dpdx(raw.normal) * o.x + dpdy(raw.normal) * o.y;
    in.rest += dpdx(raw.rest) * o.x + dpdy(raw.rest) * o.y;
    in.look = clamp(raw.look + dpdx(raw.look) * o.x + dpdy(raw.look) * o.y, vec4f(0.0), vec4f(1.0));
    // Издалека волоски мельче точки экрана: гасим их, чтобы не рябило.
    let near = 1.0 - smoothstep(0.6, 1.6, length(fwidth(raw.rest)) * 22.0);
    let n = normalize(select(-in.normal, in.normal, front));
    let t = normalize(in.tangent - n * dot(in.tangent, n) + vec3f(1e-4));
    let across = normalize(cross(n, t));
    var tone_ = 1.0;
    var lean = 0.0;
    var fuzz = 0.0;
    var luck = 0.0;                                                            // чей черёд седеть
    if (woven) {
        let column = floor(raw.uv.x);
        let hair_ = hash(vec2f(column, 3.0));                                  // свой оттенок у каждого волоска
        let bit = hash(vec2f(column, floor(raw.uv.y / (4.0 + 5.0 * hair_)) + 11.0));   // и чуть меняется по длине
        let gap = step(0.86, hash(vec2f(column, 29.0)));                       // кое-где между волосками тёмный просвет
        tone_ = mix(1.0, (0.70 + 0.50 * hair_ + 0.16 * (bit - 0.5)) * (1.0 - 0.34 * gap), 0.35 + 0.65 * near);
        lean = (hair_ - 0.5) * 0.85 * near;
        luck = hash(vec2f(column, 71.0));
    } else {
        // Ёжик и афро: прядей нет, видна зернистость и мелкие завитки.
        fuzz = 1.0;
        let grain = noise3(in.rest * 14.0) * 0.45 + hash3(floor(in.rest * CLOTH_PIXELS)) * 0.55;
        tone_ = mix(1.0, 0.58 + 0.84 * grain, near);
        lean = (grain - 0.5) * 0.45 * near;
        luck = hash3(floor(in.rest * CLOTH_PIXELS) + 7.0);
    }
    let normal = normalize(n + across * lean + t * lean * fuzz);
    // Седеют волосы по одному, раньше на висках и в бороде. Издалека видна средняя смесь.
    let share = scene.freckles[1].y;
    let pigment = max((scene.hair.rgb - GRAY * share * GRAYED) / (1.0 - share * GRAYED), vec3f(0.0));
    let here = clamp(share * (1.0 + 0.7 * smoothstep(8.05, 7.45, in.rest.y)), 0.0, 1.0);
    let base = mix(pigment, GRAY, mix(here * GRAYED, smoothstep(luck - 0.30, luck + 0.30, here * 1.6 - 0.3), near * 0.8));
    // У корней темнее, к концам светлее; каждая прядь чуть своего тона. Тень у волос тёплая:
    // светлые в глубине рыжеватые, а не зелёные.
    let ao = in.look.z;
    let depth = (0.84 + 0.30 * in.look.y) * mix(0.80, 1.16, in.look.x) * tone_;
    let warm = mix(vec3f(1.10, 0.96, 0.84), vec3f(1.0), max(share, 0.25));
    let color = base * depth * mix(warm, vec3f(1.0), clamp(depth * ao, 0.0, 1.0));
    // Волосы рассеивают свет, а не отражают его, как литьё: тень мягкая, края просвечивают своим цветом.
    let surface = Surface(color * mix(0.40, 1.0, ao), vec3f(0.42), vec3f(0.0), 1.0, ao, base * 0.75, 0.45 + 0.2 * fuzz);
    var out = lit(surface, normal, in.world);
    let v = normalize(scene.eye.xyz - in.world);
    let h = normalize(scene.sun.xyz + v);
    // Блик волос тянется поперёк прядей и рвётся на отдельные волоски: у каждого свой наклон.
    // Первый блик белый и узкий, второй шире, цвета самих волос и ближе к концам.
    let tilt = lean * 0.45 + (in.look.y - 0.5) * 0.22;
    let first = dot(normalize(t + n * (tilt - 0.06)), h);
    let second = dot(normalize(t + n * (tilt + 0.16)), h);
    let thread = smoothstep(0.75, 1.15, tone_);
    let light = max(dot(n, scene.sun.xyz) + 0.20, 0.0) * shadow(in.world, n) * ao * (1.0 - fuzz);
    out += (pow(max(1.0 - first * first, 0.0), 26.0) * 0.030 * thread * vec3f(1.0, 0.95, 0.88)
          + pow(max(1.0 - second * second, 0.0), 8.0) * 0.26 * (0.35 + 0.65 * thread) * base) * light;
    return vec4f(screen(out), 1.0);
}

// --- Одежда -------------------------------------------------------------------------

/// Полотняное переплетение: в шахматном порядке то нитка вдоль, то поперёк, и все чуть разные.
fn threads(at: vec2f) -> f32 {
    let cell = floor(at);
    let checker = f32(u32(abs(cell.x + cell.y)) & 1u);
    return 0.90 + 0.05 * checker + 0.15 * hash(cell) * hash(cell.yx + 7.0) + 0.05 * hash(vec2f(cell.x, 3.0));
}

/// Ткань: блика нет совсем, свет рассеивается, по краю светится ворс того же цвета.
fn cloth(color: vec3f, in: Pixel, at: vec2f) -> vec4f {
    let worn = 0.93 + 0.14 * noise3(in.rest * 3.1);                            // окраска чуть неровная
    let s = Surface(color * worn * threads(at), vec3f(0.24), vec3f(0.0), 1.0, in.masks.w, color * 0.55 + 0.012, 0.15);
    return vec4f(screen(lit(s, in.normal, in.world)), 1.0);
}

/// Выделанная кожа: матовая с мягким бликом, на сгибах потёртая.
fn leather(color: vec3f, in: Pixel) -> vec4f {
    let grain = hash3(floor(in.local * CLOTH_PIXELS));
    let worn = smoothstep(0.52, 0.80, noise3(in.rest * 5.0));
    let s = Surface(color * (0.84 + 0.26 * grain) * (1.0 + 0.30 * worn), vec3f(0.14), vec3f(0.032), 0.52 + 0.16 * grain + 0.12 * worn, in.masks.w, color * 0.25, 0.0);
    return vec4f(screen(lit(s, in.normal, in.world)), 1.0);
}

/// Складки: форма у ткани гладкая, а свет ложится волнами. at: место поперёк складок в десятках
/// сантиметров, wide: ширина складки, k: глубина. Складки неровные: где-то шире, где-то мельче.
fn fold(at: f32, along: f32, wide: f32, k: f32) -> f32 {
    let drift = (noise(vec2f(at * 1.3 + 7.0, along * 0.9)) - 0.5) * 2.4;
    return k * (sin(at * 6.283 / wide + drift) + 0.55 * sin(at * 10.7 / wide + 1.9 - drift));
}

@fragment
fn fs_shirt(raw: Pixel, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    let at = side_view(raw.local) * CLOTH_PIXELS;
    var in = snapped(raw, to_texel(at));
    // Ремень собирает тунику в складки: над ним они короткие, вниз тянутся до подола.
    let turn = atan2(in.rest.x, in.rest.z - 0.30);
    let from_belt = in.rest.y - 1.75;
    let deep = select(exp(from_belt * 0.55), exp(-from_belt * 2.2), from_belt > 0.0) * (1.0 - smoothstep(1.9, 2.1, abs(in.rest.x)));
    in.normal += vec3f(cos(turn), 0.0, -sin(turn)) * fold(turn * 1.45, in.rest.y, 0.52, 0.17 * deep);
    // Кайма другого цвета с вышивкой в шахматном порядке.
    let stitch = f32(u32(abs(floor(at.x) + floor(at.y))) & 1u) * step(0.05, in.edge);
    let trim = mix(scene.trim.rgb, mix(scene.trim.rgb, scene.shirt.rgb, 0.45), stitch);
    let out = cloth(mix(trim, scene.shirt.rgb, step(0.15, in.edge)), in, at);
    // Изнанка в вороте и рукавах всегда в тени: у края светлее, в глубине темно.
    return select(vec4f(screen(scene.shirt.rgb * mix(0.30, 0.10, smoothstep(0.05, 0.5, in.edge))), 1.0), out, front);
}

/// Детский комбинезон из старой мешковины: толстые неровные нитки, выцветшие места, заплатка на
/// бедре и обтрёпанный край.
@fragment
fn fs_suit(raw: Pixel) -> @location(0) vec4f {
    let at = side_view(raw.local) * CLOTH_PIXELS;
    var in = snapped(raw, to_texel(at));
    let cell = floor(at);
    if (in.edge < 0.05 * hash(vec2f(cell.x, 9.0)) + 0.02 * hash(cell)) { discard; }
    // Ткань висит мешком: складки сверху вниз, у шага и под мышками глубже.
    let turn = atan2(in.rest.x, in.rest.z - 0.30);
    let from_axis = vec2f(abs(in.rest.x) - 1.05, in.rest.z - 0.35);
    let round_ = select(turn * 1.35, atan2(from_axis.x, from_axis.y) * 0.95, in.rest.y < 0.3);
    in.normal += vec3f(cos(turn), 0.0, -sin(turn)) * fold(round_, in.rest.y, 0.62, 0.13);
    // Плетение: одни нитки толще, другие тоньше, местами узелки.
    let checker = f32(u32(abs(cell.x + cell.y)) & 1u);
    let thread = 0.80 + 0.13 * checker + 0.17 * hash(vec2f(cell.x, 3.0)) * hash(vec2f(floor(cell.y / 5.0), cell.x)) + 0.17 * hash(vec2f(7.0, cell.y)) * hash(vec2f(floor(cell.x / 5.0), cell.y));
    let slub = step(0.965, hash(floor(cell / vec2f(3.0, 1.0)) + 21.0)) * 0.20;
    // Заношена: где-то выцвела, где-то потемнела.
    let worn = noise3(in.rest * 1.4 + 5.0) * 0.65 + noise3(in.rest * 4.1) * 0.35;
    var sack = mix(vec3f(0.300, 0.232, 0.145), vec3f(0.368, 0.296, 0.196), smoothstep(0.25, 0.75, worn));
    let patch_ = max(abs(in.rest.x - 0.98) - 0.36, abs(in.rest.y + 1.45) - 0.33);
    let on_patch = step(patch_, 0.0) * step(0.55, in.rest.z);
    sack = mix(sack, vec3f(0.235, 0.180, 0.120) * (0.92 + 0.16 * f32(u32(abs(cell.x)) & 1u)), on_patch);
    let stitch = step(abs(patch_ + 0.035), 0.022) * step(0.45, fract((cell.x + cell.y) / 4.0)) * step(0.55, in.rest.z);
    sack = mix(sack, vec3f(0.52, 0.46, 0.35), stitch);
    let hem = step(0.09, in.edge) * (1.0 - step(0.14, in.edge)) * step(0.4, fract((cell.x + cell.y) / 5.0));
    let color = sack * (thread + slub) * (1.0 - 0.30 * hem);
    let s = Surface(color, vec3f(0.24), vec3f(0.0), 1.0, in.masks.w, color * 0.55 + 0.010, 0.20);
    return vec4f(screen(lit(s, in.normal, in.world)), 1.0);
}

/// Бельё: некрашеный лён с простым швом по краю.
@fragment
fn fs_linen(raw: Pixel) -> @location(0) vec4f {
    let at = side_view(raw.local) * CLOTH_PIXELS;
    var in = snapped(raw, to_texel(at));
    let y = in.rest.y;
    if (y < 1.7) {
        // Брэ: под шнурком ткань собрана мелкими сборками, ниже штанина висит крупными складками.
        let from_axis = vec2f(abs(in.rest.x) - mix(0.95, 1.25, smoothstep(0.6, -1.8, y)), in.rest.z - 0.30);
        let leg = atan2(from_axis.y, from_axis.x);
        let hip = atan2(in.rest.x, in.rest.z - 0.30);
        let gathers = smoothstep(0.35, 1.45, y);
        in.normal += vec3f(cos(hip), 0.0, -sin(hip)) * fold(hip * 1.7, y, 0.30, 0.17 * gathers);
        in.normal += vec3f(-sin(leg) * sign(in.rest.x), 0.0, cos(leg)) * fold(leg * 1.1, y, 0.85, 0.15 * smoothstep(0.7, -0.7, y));
    } else {
        // Рубаха без рукавов: складки сходят от груди вниз.
        let turn = atan2(in.rest.x, in.rest.z - 0.30);
        in.normal += vec3f(cos(turn), 0.0, -sin(turn)) * fold(turn * 1.5, y, 0.46, 0.05 * smoothstep(4.0, 3.0, y));
    }
    let seam = step(0.04, in.edge) * (1.0 - step(0.08, in.edge));
    return cloth(vec3f(0.56, 0.50, 0.41) * (1.0 - 0.28 * seam), in, at);
}

@fragment
fn fs_trousers(raw: Pixel) -> @location(0) vec4f {
    let at = side_view(raw.local) * CLOTH_PIXELS;
    var in = snapped(raw, to_texel(at));
    let y = in.rest.y;
    // Штанина: шов снаружи, складки под коленом и над сапогом, где ткань собрана напуском.
    let down = clamp((-0.6 - y) / 4.9, 0.0, 1.0);
    let from_axis = vec2f(abs(in.rest.x) - mix(1.0, 1.76, down), in.rest.z - mix(0.42, 0.08, down));
    let turn = atan2(from_axis.y, from_axis.x);
    let knee = exp(-pow((y + 3.35) / 0.42, 2.0)) * (0.5 - 0.5 * sin(turn));
    let gather = smoothstep(-4.35, -5.35, y) * step(-5.55, y);
    in.normal.y += fold(y + 0.10 * sin(turn * 2.0 + 1.0), turn, 0.26, 0.24 * knee + 0.20 * gather);
    in.normal += vec3f(-sin(turn) * sign(in.rest.x), 0.0, cos(turn)) * fold(turn * 0.75, y, 0.34, 0.20 * gather);
    let seam = 1.0 - 0.34 * step(abs(from_axis.y), 0.022) * step(0.0, from_axis.x) * step(-5.42, y);
    var hide = scene.boots.rgb * (1.0 - 0.28 * step(-5.85, y));                // отворот
    hide = mix(hide, scene.boots.rgb * 0.35, 1.0 - step(-8.05, y));             // подошва
    return select(cloth(scene.trousers.rgb * seam, in, at), leather(hide, in), y < -5.55);
}

/// Ремень. rest.x это место вдоль ремня от пряжки, rest.y поперёк, в десятках сантиметров:
/// у кого поясница шире, у того ремень длиннее, а пряжка, строчка и дырочки те же.
@fragment
fn fs_belt(raw: Pixel) -> @location(0) vec4f {
    let in = snapped(raw, to_texel(raw.rest.xy * BELT_PIXELS));
    let u = in.rest.x;
    let v = abs(in.rest.y);
    let stitch = step(0.115, v) * step(v, 0.150) * step(0.5, fract(u * 6.5));
    let hole = step(v, 0.022) * step(abs(fract((u - 0.40) / 0.26) - 0.5) * 0.26, 0.022) * step(0.40, u) * step(u, 1.70);
    let tail = step(-0.95, u) * step(u, -0.91);                                // свободный конец лежит поверх
    let hide = scene.boots.rgb * 0.8 * (1.0 + 0.55 * stitch) * (1.0 - 0.75 * hole) * (1.0 - 0.45 * tail);
    // Пряжка единственный металл: своего цвета у неё почти нет, только отражение.
    let frame = abs(u) < 0.24 && !(abs(u) < 0.165 && v < 0.105);
    let pin = v < 0.022 && u > -0.05 && u < 0.24;
    let brass = Surface(vec3f(0.10, 0.07, 0.03), vec3f(0.0), vec3f(0.78, 0.58, 0.28), 0.34, 1.0, vec3f(0.10), 0.0);
    return select(leather(hide, in), vec4f(screen(lit(brass, in.normal, in.world)), 1.0), frame || pin);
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
    return vec4f(screen(sky(in.at.xy)) + grain, 1.0);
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
    return vec4f(screen(base * dark), disc);
}
