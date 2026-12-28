//! Мягкое тело: живот в движении и там, где он касается ног.
//!
//! Живот это тяжёлый мешок на пружинах. Когда тело поднимается, опускается или останавливается, мешок
//! отстаёт, перелетает и успокаивается, а низ его отстаёт ещё сильнее. Чем больше живот провис под своим
//! весом, тем медленнее он качается: у пружины частота зависит только от того, насколько её растянул груз.
//!
//! Бедро твёрже живота. Кожа живота, которая вошла бы в бедро, ложится на него сверху и сминается, а поднятая
//! нога толкает вверх весь живот. Бедро здесь это высоты его передней поверхности на сетке 8 на 8: живот
//! ложится на него только спереди, а у поднятой ноги сверху, другого не нужно.
//!
//! Ткань повторяет форму тела, но остаётся тканью: живот толкает её наружу, а вдоль себя почти не тянет,
//! скользит под ней. Иначе туника растягивалась бы вместе с кожей, как резиновая.
//!
//! Точки двигает видеокарта, функция `yielded` в шейдере. Здесь та же формула: для проверок и касаний.

use crate::model::Model;
use crate::pose;
use crate::shape::Shape;
use genofond_core::{Person, fat};
use glam::{Mat4, Vec3};

/// Насколько точка принадлежит мягкому животу. У тела и у ткани над ним одинаково, поэтому ткань
/// повторяет всё за животом.
#[derive(Clone, Copy, Default, Debug)]
pub struct Soft {
    /// Насколько её держит таз, а не бедро: живот за ногой не ходит. И то же в одежде: там кожа движется, как
    /// ткань над ней, иначе в шаге она вылезла бы сквозь штаны.
    pub held: f32,
    pub held_dressed: f32,
    /// Насколько её выталкивает из бедра.
    pub pressed: f32,
    /// Насколько она свободно качается: без верхней одежды и под ней, где живот держит ремень.
    pub loose: f32,
    pub loose_dressed: f32,
    /// Это бельё: как всякая ткань, вдоль тела оно не растягивается.
    pub linen: bool,
}

impl Soft {
    /// Для видеокарты. Белья под туникой не видно, поэтому его четвёртое число свободно: 255 значит «это бельё».
    /// А в одежде тканью считаем всё: пусть и кожа под туникой движется вместе с ней.
    pub fn bytes(self) -> [u8; 4] {
        let dressed = if self.linen { 1.0 } else { self.loose_dressed.min(0.98) };
        [self.held, self.pressed, self.loose, dressed].map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
    }
}

/// Сторона сетки высот бедра.
pub const SIDE: usize = 8;
/// Откуда и докуда сетка идёт вдоль бедра, в долях его длины, и её половина ширины у взрослого.
const FROM: f32 = -0.30;
const LONG: f32 = 1.20;
const WIDE: f32 = 1.40;
/// Кожа начинает уступать чуть раньше касания, иначе по краю пятна касания шёл бы залом.
const EASE: f32 = 0.12;
/// Сколько плоти остаётся между бедром и самым выпуклым местом живота, как бы нога ни давила.
const THICK: f32 = 0.55;
/// Какую часть движения вдоль себя ткань всё же повторяет: остальное тело проходит под ней. То же в шейдере.
const SLIDE: f32 = 0.10;
/// Под туникой ещё штаны, и чем ближе к колену, тем они свободнее: на столько она дальше от бедра у бедра и у
/// колена. Те же числа в шейдере.
const OVER_TROUSERS: [f32; 2] = [0.12, 0.45];
/// Насколько бедро толкает весь живот по сравнению с тем, как его держат пружины.
const SHOVE: f32 = 2.5;

/// Что мягкого есть у этого человека.
#[derive(Clone, Default)]
pub struct Flesh {
    /// Высоты передней поверхности бедра над осью кости: вдоль и поперёк, от внутренней стороны к внешней.
    thigh: [[f32; SIDE]; SIDE],
    size: f32,
    length: f32,
    /// Середина живота в позе А: за ней следит груз.
    middle: Vec3,
    /// С какой частотой живот качается (радиан в секунду) и как быстро успокаивается.
    pace: f32,
    calm: f32,
    /// По этим точкам видно, насколько сильно нога давит на живот, и насколько она давит, когда он стоит.
    probes: Vec<usize>,
    rest: [f32; 2],
}

/// Груз живота: где он сейчас и с какой скоростью движется. `tip` висит на `core`: это самый низ.
#[derive(Clone, Copy, Default)]
pub struct Wobble {
    core: Mass,
    tip: Mass,
    /// Где в прошлый раз было место, на котором он держится.
    held: Option<Vec3>,
}

#[derive(Clone, Copy, Default)]
struct Mass {
    /// Сдвиг от того места, где груз висел бы спокойно, и скорость в мире.
    off: Vec3,
    speed: Vec3,
}

/// Всё, что нужно, чтобы поставить мягкую точку на место в этом кадре. В том же порядке лежит в буфере костей.
pub struct Yield {
    /// Бедро: наружу, вниз по кости, вперёд и сустав. Четвёртые числа: полуширина и длина сетки, зазор, запас плоти.
    thighs: [Mat4; 2],
    table: [[f32; SIDE]; SIDE],
    core: Vec3,
    tip: Vec3,
    /// Середина живота в этой позе: от неё ткань толкает наружу.
    middle: Vec3,
    ease: f32,
}

fn ramp(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Flesh {
    /// `shape` уже стоит в позе `bones`: по ней и снимаем поверхность бёдер.
    pub fn new(model: &Model, shape: &Shape, bones: &[Mat4], p: &Person, size: f32) -> Flesh {
        let thigh = ["thigh_l", "thigh_r"].map(|name| model.bone_index(name));
        let length = (shape.points[model.joints + 2 * thigh[0] + 1] - shape.points[model.joints + 2 * thigh[0]]).length();
        let mut flesh = Flesh { size, length, thigh: [[f32::NAN; SIDE]; SIDE], ..Default::default() };
        let frames = flesh.frames(model, shape, bones);

        // Высоту в узле берём по соседним точкам кожи и белья, которые смотрят вперёд. Бёдра одинаковые.
        let mut sum = [[(0.0f32, 0.0f32); SIDE]; SIDE];
        for i in model.torso.body().filter(|&i| shape.soft[i].pressed < 0.02) {
            let m = shape.matrix(model, bones, i);
            let (q, n) = (m.transform_point3(shape.points[i]), m.transform_vector3(shape.normals[i]));
            for frame in &frames {
                let d = q - frame.w_axis.truncate();
                let [across, down, front] = [frame.x_axis, frame.y_axis, frame.z_axis].map(|a| a.truncate().dot(d));
                let (u, v) = flesh.node(across, down);
                if front < 0.05 * size || n.dot(frame.z_axis.truncate()) < 0.10 {
                    continue;
                }
                for (r, line) in sum.iter_mut().enumerate() {
                    for (c, cell) in line.iter_mut().enumerate() {
                        let w = (1.0 - (u - c as f32).abs() / 1.1).max(0.0) * (1.0 - (v - r as f32).abs() / 1.1).max(0.0);
                        *cell = (cell.0 + w * front, cell.1 + w);
                    }
                }
            }
        }
        flesh.thigh = sum.map(|line| line.map(|(h, w)| if w > 0.05 { h / w } else { f32::NAN }));
        // Над складкой своей поверхности не видно, там живот: стенка таза продолжает бедро вверх. Ниже
        // раскладки туловища точек тоже нет, там бедро идёт дальше таким же.
        for (r, from) in (0..SIDE - 1).rev().map(|r| (r, r + 1)).chain((1..SIDE).map(|r| (r, r - 1))) {
            for c in 0..SIDE {
                if flesh.thigh[r][c].is_nan() {
                    flesh.thigh[r][c] = flesh.thigh[from][c];
                }
            }
        }
        // За боковым краем бедра опоры нет.
        flesh.thigh.iter_mut().flatten().filter(|h| h.is_nan()).for_each(|h| *h = -0.5 * size);

        // Груз это весь живот: середина там, где он мягче всего.
        let loose: Vec<(usize, f32)> = model.torso.body().map(|i| (i, shape.soft[i].loose)).filter(|(_, l)| *l > 0.05).collect();
        let whole: f32 = loose.iter().map(|(_, l)| l).sum();
        if whole > 0.0 {
            flesh.middle = loose.iter().map(|(i, l)| shape.points[*i] * *l).sum::<Vec3>() / whole;
        }
        // Насколько живот провис под своим весом, в сантиметрах: тугой на 1, самый обвисший на 6.
        let slack = ((0.22 - fat::firmness(p)) / 1.02).clamp(0.0, 1.0);
        let big = loose.iter().map(|l| l.1).fold(0.0, f32::max);
        let sag = 1.0 + 5.0 * slack * ramp(0.2, 1.0, big);
        flesh.pace = (981.0 / sag).sqrt();
        flesh.calm = 0.34 - 0.12 * slack;
        let mut near: Vec<usize> = loose.iter().filter(|(i, l)| *l > 0.12 && shape.soft[*i].pressed > 0.5).map(|l| l.0).collect();
        near.sort_by(|a, b| shape.points[*a].y.total_cmp(&shape.points[*b].y));
        // Давит бедро на нижнюю половину живота.
        near.truncate(near.len() / 2);
        let step = (near.len() / 40).max(1);
        flesh.probes = near.into_iter().step_by(step).collect();
        flesh.rest = flesh.pushes(model, shape, bones, &flesh.placed(model, shape, bones, &Wobble::default()));
        flesh
    }

    /// Куда на сетке высот попадает место на бедре.
    fn node(&self, across: f32, down: f32) -> (f32, f32) {
        let last = (SIDE - 1) as f32;
        ((across / (WIDE * self.size) + 1.0) * 0.5 * last, (down / self.length - FROM) / LONG * last)
    }

    /// Бёдра в этой позе. У обоих первая ось смотрит наружу, поэтому сетка высот у них общая.
    fn frames(&self, model: &Model, shape: &Shape, bones: &[Mat4]) -> [Mat4; 2] {
        [("thigh_l", 1.0), ("thigh_r", -1.0)].map(|(name, left)| {
            let b = model.bone_index(name);
            let (hip, knee) = (shape.points[model.joints + 2 * b], shape.points[model.joints + 2 * b + 1]);
            let down = (knee - hip).normalize_or(Vec3::NEG_Y);
            let front = (Vec3::Z - down * down.z).normalize_or(Vec3::Z);
            let turned = |v: Vec3| bones[b].transform_vector3(v).normalize_or(Vec3::Y);
            Mat4::from_cols(turned(front.cross(down) * left).extend(0.0), turned(down).extend(0.0), turned(front).extend(0.0), bones[b].transform_point3(hip).extend(1.0))
        })
    }

    /// Всё для одного кадра.
    pub fn placed(&self, model: &Model, shape: &Shape, bones: &[Mat4], wobble: &Wobble) -> Yield {
        Yield { thighs: self.frames(model, shape, bones), table: self.thigh, core: wobble.core.off, tip: wobble.tip.off, middle: bones[pose::PELVIS].transform_point3(self.middle), ease: EASE * self.size }.sized(self)
    }

    /// Насколько каждое бедро вошло бы в живот, если бы тот не уступал.
    fn pushes(&self, model: &Model, shape: &Shape, bones: &[Mat4], now: &Yield) -> [f32; 2] {
        let mut out = [(0.0f32, 0.0f32); 2];
        for &i in &self.probes {
            let soft = shape.soft[i];
            let p = shape.matrix(model, bones, i).transform_point3(shape.points[i]) + now.swing(soft.loose);
            for (k, sum) in out.iter_mut().enumerate() {
                let deep = now.depth(k, false, p, soft.loose).max(0.0);
                *sum = (sum.0 + deep * deep, sum.1 + deep);
            }
        }
        out.map(|(square, whole)| if whole > 1e-5 { square / whole } else { 0.0 })
    }
}

impl Wobble {
    /// Проживает время `dt`: тело за это время перешло в позу `bones`.
    pub fn live(&mut self, model: &Model, shape: &Shape, bones: &[Mat4], dt: f32) {
        let flesh = &shape.flesh;
        let anchor = bones[model.bone_index("pelvis")].transform_point3(flesh.middle);
        let before = self.held.replace(anchor);
        // Нечему качаться, или персонажа только что поставили: тогда живот висит спокойно.
        let Some(before) = before.filter(|b| !flesh.probes.is_empty() && dt < 0.5 && b.distance(anchor) < 4.0 * flesh.size) else {
            *self = Wobble { held: Some(anchor), ..Default::default() };
            return;
        };
        if dt <= 0.0 {
            return;
        }
        let now = flesh.placed(model, shape, bones, self);
        let pushes = flesh.pushes(model, shape, bones, &now);
        // Две ноги вместе толкают не вдвое дальше: живот уходит туда, куда давит сильнее.
        let extra: [f32; 2] = std::array::from_fn(|k| (pushes[k] - flesh.rest[k]).max(0.0));
        let shove = (0..2).map(|k| now.thighs[k].z_axis.truncate() * extra[k] * extra[k]).sum::<Vec3>() / (extra[0] + extra[1]).max(1e-4);
        let carried = (anchor - before) / dt;
        let steps = (dt * 480.0).ceil().max(1.0);
        let h = dt / steps;
        let (stiff, slow) = (flesh.pace * flesh.pace, 2.0 * flesh.calm * flesh.pace);
        // Кожа растягивается не бесконечно: чем дальше груз ушёл, тем сильнее его держит.
        let limit = 0.50 * flesh.size;
        let pull = |off: Vec3, limit: f32| -off * (1.0 + off.length_squared() / (limit * limit));
        for _ in 0..steps as usize {
            let force = pull(self.core.off, limit) * stiff + shove * SHOVE * stiff - (self.core.speed - carried) * slow;
            self.core.speed += force * h;
            self.core.off += (self.core.speed - carried) * h;
            // Низ живота легче и висит на остальном.
            let force = pull(self.tip.off, 0.6 * limit) * stiff * 2.2 - (self.tip.speed - self.core.speed) * slow * 1.4;
            self.tip.speed += force * h;
            self.tip.off += (self.tip.speed - self.core.speed) * h;
        }
    }

    /// Сдвиг живота и его низа: умножать на мягкость точки и на её квадрат.
    pub fn sway(&self) -> [Vec3; 2] {
        [self.core.off, self.tip.off]
    }

    /// На сколько сейчас сдвинут живот, в десятках сантиметров.
    pub fn reach(&self) -> f32 {
        (self.core.off + self.tip.off).length()
    }

    /// Качается ли ещё: пока да, кадры нужны чаще.
    pub fn moving(&self) -> bool {
        self.reach() > 0.004 || (self.core.speed - self.tip.speed).length() > 0.05
    }
}

impl Yield {
    /// Четвёртые числа столбцов: они не нужны осям, поэтому несут размеры сетки.
    fn sized(mut self, flesh: &Flesh) -> Yield {
        for t in &mut self.thighs {
            t.x_axis.w = WIDE * flesh.size;
            t.y_axis.w = flesh.length;
            t.z_axis.w = 0.05 * flesh.size;             // толщина белья; в 20 раз больше это размер человека
            t.w_axis.w = THICK * flesh.size;
        }
        self
    }

    /// Матрицы для видеокарты: два бедра, сетка высот, сдвиги груза.
    pub fn matrices(&self) -> [Mat4; 7] {
        let table: Vec<f32> = self.table.iter().flatten().copied().collect();
        let part = |k: usize| Mat4::from_cols_slice(&table[16 * k..16 * k + 16]);
        let swing = Mat4::from_cols(self.core.extend(self.ease), self.tip.extend(0.0), self.middle.extend(0.0), Default::default());
        [self.thighs[0], self.thighs[1], part(0), part(1), part(2), part(3), swing]
    }

    fn swing(&self, loose: f32) -> Vec3 {
        self.core * loose + self.tip * loose * loose
    }

    /// Насколько точка глубже поверхности бедра `k`: больше нуля внутри.
    fn depth(&self, k: usize, dressed: bool, p: Vec3, loose: f32) -> f32 {
        let t = &self.thighs[k];
        let d = p - t.w_axis.truncate();
        let [across, down, front] = [t.x_axis, t.y_axis, t.z_axis].map(|a| a.truncate().dot(d));
        let last = (SIDE - 1) as f32;
        let (u, v) = ((across / t.x_axis.w + 1.0) * 0.5 * last, (down / t.y_axis.w - FROM) / LONG * last);
        // За краями сетки бедра нет, у самого края опора сходит на нет.
        let inside = |x: f32| (x + 0.5).min(last + 0.5 - x).clamp(0.0, 0.5) * 2.0;
        let on = inside(u) * inside(v);
        let (u, v) = (u.clamp(0.0, last - 0.001), v.clamp(0.0, last - 0.001));
        let (c, r) = (u as usize, v as usize);
        let line = |r: usize| self.table[r][c] + (self.table[r][c + 1] - self.table[r][c]) * u.fract();
        let height = line(r) + (line(r + 1) - line(r)) * v.fract();
        let trousers = if dressed { (OVER_TROUSERS[0] + OVER_TROUSERS[1] * v / last) * t.z_axis.w * 20.0 } else { 0.0 };
        height + t.z_axis.w + trousers + t.w_axis.w * (2.0 * loose - 1.0).max(0.0) - front - (1.0 - on) * 9.0
    }

    /// Ставит точку на место: сначала качание, потом бедро. `p` и `n`: точка и нормаль после костей.
    pub fn place(&self, soft: Soft, dressed: bool, p: Vec3, n: Vec3) -> (Vec3, Vec3) {
        let loose = if dressed { soft.loose_dressed } else { soft.loose };
        let mut swing = self.swing(loose);
        if dressed || soft.linen {
            let out = (p - self.middle).normalize_or(Vec3::Z);
            swing = swing * SLIDE + out * out.dot(swing) * (1.0 - SLIDE);
        }
        let (mut p, mut n) = (p + swing, n);
        if soft.pressed <= 0.0 {
            return (p, n);
        }
        for k in 0..2 {
            let front = self.thighs[k].z_axis.truncate();
            let deep = self.depth(k, dressed, p, loose);
            let e = self.ease;
            let push = if deep > e { deep } else { (deep + e).max(0.0).powi(2) / (4.0 * e) } * soft.pressed;
            let slope = ((deep + e) / (2.0 * e)).clamp(0.0, 1.0) * soft.pressed;
            p += front * push;
            // Смятая кожа ложится вдоль бедра, и свет на ней должен это знать. Наружная сторона остаётся как была.
            n += front * n.dot(front).min(0.0) * (slope / (1.02 - slope));
        }
        (p, n.normalize_or(Vec3::Y))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pose::{Activity, Motion};
    use genofond_core::{Sex, Slider};

    fn person(sex: Sex, age: f32, weight: f32, belly: f32) -> Person {
        let mut p = Person { sex, age, weight, ..Default::default() };
        p.set(Slider::Belly, belly);
        p
    }

    fn heavy() -> [Person; 4] {
        [person(Sex::Male, 27.0, 97.0, 50.0), person(Sex::Male, 72.0, 80.0, 85.0), person(Sex::Male, 50.0, 100.0, 100.0), person(Sex::Female, 50.0, 100.0, 50.0)]
    }

    /// Проживает движение кадр за кадром и зовёт `see` в каждом.
    fn play(model: &Model, shape: &Shape, p: &Person, activity: Activity, seconds: f32, rate: f32, mut see: impl FnMut(f32, &[Mat4], &Wobble)) {
        let mut wobble = Wobble::default();
        for frame in 0..(seconds * rate) as usize {
            let time = frame as f32 / rate;
            let bones = pose::bones(model, shape, Motion { stoop: pose::stoop(p), ..activity.motion(time) });
            wobble.live(model, shape, &bones, 1.0 / rate);
            see(time, &bones, &wobble);
        }
    }

    #[test]
    fn bone_numbers_in_the_shader_are_right() {
        let model = Model::load();
        assert_eq!(pose::PELVIS, model.bone_index("pelvis"));
        assert_eq!(pose::THIGHS, [model.bone_index("thigh_l"), model.bone_index("thigh_r")]);
    }

    /// Стоя, в шаге и в прыжке: ни одна точка живота не глубже кожи бедра, которую видно под ней.
    /// Поверхность бедра здесь настоящая, по треугольникам, а не сетка высот, по которой живот укладывали.
    #[test]
    fn the_belly_never_enters_the_thighs() {
        let model = Model::load();
        // Насколько живот вошёл бы в бёдра, если бы кожа не сминалась. Так видно, что проверка не слепая.
        let mut through = 0.0f32;
        for p in heavy() {
            let shape = Shape::new(&model, &p);
            let skin = model.part("skin");
            let legs: Vec<[usize; 3]> = model.triangles[skin.start as usize..skin.end as usize].chunks_exact(3).map(|t| [t[0] as usize, t[1] as usize, t[2] as usize])
                .filter(|t| t.iter().all(|&i| shape.soft[i].pressed < 0.02 && (-2.6..0.8).contains(&model.rest[i].y) && model.rest[i].z > 0.2)).collect();
            let belly: Vec<usize> = model.torso.body().filter(|&i| shape.soft[i].pressed > 0.97 && shape.bare[i] > 0.9).step_by(3).collect();
            assert!(belly.len() > 60, "{} лет: живота почти нет, точек {}", p.age, belly.len());
            let mut worst = 0.0f32;
            for (activity, seconds) in [(Activity::Stand, 0.05), (Activity::Walk, 1.6), (Activity::Hop, 1.4)] {
                let mut count = 0;
                play(&model, &shape, &p, activity, seconds, 60.0, |time, bones, wobble| {
                    count += 1;
                    if activity != Activity::Stand && count % 12 != 0 {
                        return;
                    }
                    let now = shape.flesh.placed(&model, &shape, bones, wobble);
                    let posed: Vec<[Vec3; 3]> = legs.iter().map(|t| t.map(|i| shape.stand(&model, bones, i))).collect();
                    let hard = |i: usize| Soft { pressed: 0.0, ..shape.soft[i] };
                    for (at, soft) in belly.iter().flat_map(|&i| [(i, shape.soft[i]), (i, hard(i))]).map(|(i, soft)| (now.place(soft, false, shape.stand(&model, bones, i), Vec3::Y).0, soft)) {
                        for t in &now.thighs {
                            let front = t.z_axis.truncate();
                            // Луч из точки живота вперёд от бедра: встретил кожу бедра, значит, точка под ней.
                            for [a, b, c] in &posed {
                                let (e1, e2) = (*b - *a, *c - *a);
                                let h = front.cross(e2);
                                let det = e1.dot(h);
                                if det > -1e-6 {
                                    continue;                    // нужна кожа, которая смотрит вперёд, как луч
                                }
                                let s = at - *a;
                                let (u, q) = (s.dot(h) / det, s.cross(e1));
                                let v = front.dot(q) / det;
                                let deep = e2.dot(q) / det;
                                if !(0.0..=1.0).contains(&u) || v < 0.0 || u + v > 1.0 || !(0.0..2.0).contains(&deep) {
                                    continue;
                                }
                                if soft.pressed == 0.0 {
                                    through = through.max(deep);
                                } else if deep > worst {
                                    worst = deep;
                                    assert!(deep < 0.10, "{:?} {} лет, {activity:?} на {time:.2} с: живот вошёл в бедро на {:.0} мм", p.sex, p.age, deep * 100.0);
                                }
                            }
                        }
                    }
                });
            }
            println!("{:?} {} лет: глубже всего {:.1} мм", p.sex, p.age, worst * 100.0);
        }
        println!("без физики вошёл бы на {:.0} мм", through * 100.0);
        assert!(through > 0.15, "проверка не видит, что без физики живот входит в бедро: {through:.2}");
    }

    /// После прыжка живот качается, но не бесконечно и не разлетается, даже если кадров мало.
    #[test]
    fn a_belly_swings_and_settles() {
        let model = Model::load();
        for p in heavy() {
            let shape = Shape::new(&model, &p);
            for rate in [15.0, 60.0, 144.0] {
                let (mut far, mut last) = (0.0f32, 0.0);
                play(&model, &shape, &p, Activity::Hop, 2.55, rate, |_, _, wobble| {
                    far = far.max(wobble.reach());
                    last = wobble.reach();
                });
                println!("{} лет, {rate} кадров: живот сдвигается до {:.1} см", p.age, far * 10.0);
                assert!((0.25..1.25).contains(&far), "{} лет, {rate} кадров: сдвиг живота до {:.1} см", p.age, far * 10.0);
                assert!(last < 0.12 * far, "{} лет, {rate} кадров: к концу качается ещё на {:.1} см из {:.1}", p.age, last * 10.0, far * 10.0);
            }
        }
    }

    /// Видеокарта получает ту же мягкость, по которой считает процессор. Однажды туника получала полную, рвалась
    /// в прыжке, а проверки этого не видели.
    #[test]
    fn the_video_card_gets_the_same_softness() {
        let model = Model::load();
        for p in heavy() {
            let shape = Shape::new(&model, &p);
            for part in ["shirt", "skirt", "trousers", "skin", "shorts"] {
                for &i in &model.triangles[model.part(part).start as usize..model.part(part).end as usize] {
                    let (soft, sent) = (shape.soft[i as usize], shape.soft[i as usize].bytes().map(|v| v as f32 / 255.0));
                    let own = [soft.held, soft.pressed, soft.loose, if part == "shorts" && soft.linen { 1.0 } else { soft.loose_dressed }];
                    assert!(own.iter().zip(sent).all(|(a, b)| (a - b).abs() < 0.03), "{part}: {soft:?} ушло как {sent:.2?}");
                }
            }
        }
    }

    /// У стройного качаться нечему, и ноги о живот не бьются.
    #[test]
    fn a_slim_person_has_nothing_to_swing() {
        let model = Model::load();
        for (sex, age) in [(Sex::Male, 25.0), (Sex::Female, 25.0), (Sex::Female, 8.0)] {
            let p = person(sex, age, 35.0, 50.0);
            let shape = Shape::new(&model, &p);
            let most = shape.soft.iter().map(|s| s.loose).fold(0.0, f32::max);
            assert!(most < 0.10, "{sex:?} {age}: мягкость {most:.2}");
        }
    }

    /// Ткань движется с телом, но не тянется как резина: в прыжке кожа живота растягивается заметно, а
    /// туника и бельё над ним почти нет. И при этом живот из-под них не вылезает.
    #[test]
    fn cloth_follows_the_belly_but_never_stretches_like_skin() {
        let model = Model::load();
        for (p, dressed) in [(person(Sex::Male, 50.0, 100.0, 100.0), true), (person(Sex::Male, 72.0, 80.0, 85.0), true), (person(Sex::Male, 45.0, 66.0, 65.0), false)] {
            let shape = Shape::new(&model, &p);
            // Рёбра сетки на животе: у кожи и у ткани над ней.
            let edges = |parts: &[&str]| -> Vec<(usize, usize)> {
                parts.iter().flat_map(|part| model.triangles[model.part(part).start as usize..model.part(part).end as usize].chunks_exact(3))
                    .flat_map(|t| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])]).filter(|(a, b)| a < b).map(|(a, b)| (a as usize, b as usize))
                    .filter(|&(a, b)| [a, b].iter().all(|&i| (2.0..3.9).contains(&model.rest[i].y) && model.rest[i].z > 0.6 && shape.soft[i].held + shape.soft[i].loose_dressed > 0.02))
                    .filter(|&(a, b)| model.rest[a].distance(model.rest[b]) > 0.05).collect()
            };
            let (skin, cloth) = (edges(&["skin"]), edges(if dressed { &["shirt"] } else { &["shorts"] }));
            if cloth.is_empty() {
                continue;                                                  // пояс белья ниже пупка, у этого человека его на животе нет
            }
            // Общая длина всех рёбер: насколько полотно вытянулось в целом.
            let whole = |list: &[(usize, usize)], bones: &[Mat4], now: &Yield, dressed: bool| -> f32 {
                let at = |i: usize| { let m = shape.matrix(&model, bones, i); now.place(shape.soft[i], dressed, m.transform_point3(shape.points[i]), m.transform_vector3(shape.normals[i]).normalize()).0 };
                list.iter().map(|&(a, b)| at(a).distance(at(b))).sum()
            };
            let (mut rest, mut most) = (None, [0.0f32; 2]);
            play(&model, &shape, &p, Activity::Hop, 1.2, 60.0, |_, bones, wobble| {
                let now = shape.flesh.placed(&model, &shape, bones, wobble);
                let long = [whole(&skin, bones, &now, false), whole(&cloth, bones, &now, dressed)];
                let still = *rest.get_or_insert(long);
                (0..2).for_each(|k| most[k] = most[k].max(long[k] / still[k]));
            });
            println!("{} лет: кожа вытянулась в {:.3} раза, ткань в {:.3}", p.age, most[0], most[1]);
            // Совсем без прибавки нельзя: живот качнулся вперёд, и ткани вокруг него нужно больше.
            assert!(most[1] < 1.09, "{} лет: ткань вытянулась в {:.3} раза", p.age, most[1]);
            assert!(most[1] - 1.0 < 0.65 * (most[0] - 1.0), "{} лет: ткань тянется почти как кожа, {most:.3?}", p.age);
        }
    }
}
