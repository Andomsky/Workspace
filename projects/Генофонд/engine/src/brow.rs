//! Брови: отдельная вещь со своей сеткой, которая держится за лицо, как ресницы и борода (владелец, 02.01.2027).
//!
//! Раньше бровь рисовалась прямо на коже, а кожа над глазом у каждой головы натянута по-своему: одна и та же полоса сетки у женщины 2,3 мм, у
//! мужчины 3,4. У брата с теми же генами бровь выходила в полтора раза толще, чем у сестры. Теперь форма и рисунок волосков заданы в миллиметрах
//! живого лица. Лицо бровь только несёт: она сдвигается, наклоняется и растёт вместе с ним целиком, а форму ей меняют лишь её ползунки.
//!
//! Линия снята со средних лиц 72 турок и 200 японцев (`расчёты/лицо/лоб.py брови`) и с 36 бровей молодых кореянок, которые их не выщипывают (Park и
//! др., 2017, PMC5300927). Высоту считаем от внутренних уголков глаз, как в статьях: от переносицы она обманывает, та у всех на своём месте. Дуга у
//! мужчин и женщин и у разных народов одна. Над глазом она лежит по-разному: у женщин на 2 мм выше, у азиатов на 7, у африканцев на 2.
//!
//! Выше и ниже живых бровь не уходит, как ни складывай ползунки: обычный разброс между людьми 3,2 мм, край это два таких разброса. Лоб и бровь
//! связаны: под низким лбом бровям некуда подниматься, сильная дуга держит бровь под собой (`room`).

use crate::model::Model;
use crate::shape::three;
use genofond_core::{COUNT, Part, Person, Sex, Slider, growth};
use glam::{Vec2, Vec3};

/// На скольких равных шагах от носа к виску описаны дуга и толщина. Столько же ждёт шейдер.
pub const STATIONS: usize = 8;
/// Насколько середина брови выше прямой от начала к хвосту, мм.
const ARCH: [f32; STATIONS] = [0.0, 2.1, 3.2, 4.15, 4.8, 4.55, 2.4, 0.0];
/// Своя сетка брови: шагов вдоль и поперёк. 255 делится на оба числа, поэтому место на сетке помещается в байт без потерь.
const STEPS: [usize; 2] = [15, 5];
/// Полоска чуть длиннее самой брови: волоски у концов редеют не по линейке. То же число в шейдере.
const SPARE: f32 = 0.04;
/// Единица модели в миллиметрах живого человека: `face.MM` и `face.BIG`.
const MM: f32 = 103.4;
/// Переносица и линия волос: между ними лоб.
const NASION: f32 = 7.398;
const HAIRLINE: f32 = 7.962;
/// Насколько у самых разных живых людей верх брови поднимается над обычным местом и насколько опускается её низ, мм. Вверх это два обычных разброса
/// (Park и др., 2017), вниз меньше: там веко.
const LIFT: f32 = 6.4;
const DROP: f32 = 4.5;
/// Решётка на сетке головы: по ней узнаём, куда у этого человека легла каждая строка кожи.
const COLUMNS: usize = 11;
const ROWS: usize = 24;
const COLUMN: [f32; 2] = [0.02, 0.066];
const ROW: [f32; 2] = [7.38, 0.018];

/// Место на коже: вершины треугольника и их доли.
type Spot = [(u16, f32); 3];
/// Где на лице человека лежит решётка: вбок от середины и вверх от внутренних уголков глаз, мм.
pub type Lay = [[[f32; 2]; ROWS]; COLUMNS];

/// Кожа, на которой могут лежать брови.
pub struct Brows {
    front: Vec<[u16; 3]>,
    root: Spot,
    hairline: Spot,
    /// Решётка на левой и правой половине лица.
    spots: [[[Spot; ROWS]; COLUMNS]; 2],
}

/// Брови одного человека, готовые для видеокарты.
#[derive(Clone, Default)]
pub struct Pair {
    pub points: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    /// Место на нейтральном лице: по нему видно, не попала ли бровь в пятно витилиго.
    pub rest: Vec<Vec3>,
    /// Место на самой брови: вдоль и поперёк полоски, от 0 до 1.
    pub at: Vec<[f32; 2]>,
    /// Длина брови и половина ширины полоски, мм.
    pub size: [f32; 2],
    /// Половина толщины брови на каждом шаге, мм.
    pub half: [f32; STATIONS],
}

/// Треугольники обеих полосок.
pub fn triangles() -> Vec<u16> {
    let (along, across) = (STEPS[0] as u16, STEPS[1] as u16);
    let whole = (along + 1) * (across + 1);
    (0..2).flat_map(|side| (0..along).flat_map(move |i| (0..across).flat_map(move |j| {
        let a = side * whole + i * (across + 1) + j;
        let b = a + across + 1;
        [a, b, a + 1, a + 1, b, b + 1]
    }))).collect()
}

impl Brows {
    pub fn new(rest: &[Vec3], skin: &[u16]) -> Brows {
        let front: Vec<[u16; 3]> = skin.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).filter(|t| t.iter().all(|&i| { let p = rest[i as usize]; p.y > 7.0 && p.y < 8.2 && p.z > 0.6 })).collect();
        let at = |[from, step]: [f32; 2], k: usize| from + step * k as f32;
        let spots = [-1.0, 1.0].map(|side| std::array::from_fn(|i| std::array::from_fn(|j| spot(rest, &front, at(COLUMN, i) * side, at(ROW, j)))));
        Brows { root: spot(rest, &front, 0.0, NASION), hairline: spot(rest, &front, 0.0, HAIRLINE), spots, front }
    }

    /// Куда легла решётка на этой голове, ещё без ползунков лица. Обе половины у неё одинаковы. `corner`: точка внутреннего уголка глаза.
    pub fn lay(&self, points: &[Vec3], corner: usize) -> Lay {
        self.side(points, 1, MM, Vec3::new(0.0, points[corner].y, 0.0))
    }

    /// То же для одной половины готового лица. `size`: миллиметров в единице, `root`: откуда считать.
    fn side(&self, points: &[Vec3], side: usize, size: f32, root: Vec3) -> Lay {
        let mut out = self.spots[side].each_ref().map(|column| column.each_ref().map(|s| { let p = (on(s, points) - root) * size; [if side == 0 { -p.x } else { p.x }, p.y] }));
        // Выше по сетке значит выше и на лице: у складки века кожа могла лечь внахлёст.
        for column in &mut out {
            for j in 1..ROWS {
                column[j][1] = column[j][1].max(column[j - 1][1] + 0.05);
            }
        }
        out
    }
}

/// Какой треугольник лица накрывает это место, если смотреть спереди. Веки лежат в несколько слоёв, нужен ближний.
fn spot(rest: &[Vec3], front: &[[u16; 3]], x: f32, y: f32) -> Spot {
    front.iter().filter_map(|t| {
        let [a, b, c] = t.map(|i| rest[i as usize]);
        let area = (b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y);
        let v = ((x - a.x) * (c.y - a.y) - (c.x - a.x) * (y - a.y)) / area;
        let w = ((b.x - a.x) * (y - a.y) - (x - a.x) * (b.y - a.y)) / area;
        let parts = [1.0 - v - w, v, w];
        // Место на самом ребре может не достаться никому из-за округления.
        (area.abs() > 1e-9 && parts.iter().all(|k| *k > -1e-3)).then(|| (a.z * parts[0] + b.z * v + c.z * w, std::array::from_fn(|k| (t[k], parts[k]))))
    }).max_by(|a, b| a.0.total_cmp(&b.0)).map_or_else(|| {
        // Нижние строки попадают в разрез глаза, кожи там нет: берём ближайшую точку века.
        let far = |i: &u16| { let p = rest[*i as usize]; (p.x - x).hypot(p.y - y) };
        let near = front.iter().flatten().min_by(|a, b| far(a).total_cmp(&far(b))).copied().unwrap_or(0);
        [(near, 1.0), (near, 0.0), (near, 0.0)]
    }, |found| found.1)
}

fn on(spot: &Spot, points: &[Vec3]) -> Vec3 {
    spot.iter().map(|(i, k)| points[*i as usize] * *k).sum()
}

/// Строка сетки, которая у этого человека легла на высоту `high` мм, и на сколько миллиметров вбок эта кожа ушла. `x` в координатах сетки.
fn row(lay: &Lay, x: f32, high: f32) -> (f32, f32) {
    let u = ((x - COLUMN[0]) / COLUMN[1]).clamp(0.0, COLUMNS as f32 - 1.001);
    let (i, k) = (u as usize, u.fract());
    let at = |j: usize, axis: usize| lay[i][j][axis] * (1.0 - k) + lay[i + 1][j][axis] * k;
    let j = (1..ROWS - 1).find(|&j| at(j, 1) > high).unwrap_or(ROWS - 1);
    let t = ((high - at(j - 1, 1)) / (at(j, 1) - at(j - 1, 1))).clamp(-1.0, 2.0);
    (ROW[0] + ROW[1] * (j as f32 - 1.0 + t), at(j - 1, 0) * (1.0 - t) + at(j, 0) * t)
}

/// Место на нейтральном лице, где у этого человека лежит кожа `at` мм от переносицы.
fn place(lay: &Lay, at: Vec2) -> Vec2 {
    // Вбок кожа натянута почти ровно, пяти шагов хватает и широкому лицу, и детскому.
    let x = (0..5).fold(at.x / MM, |x, _| x + (at.x - row(lay, x, at.y).1) / MM);
    Vec2::new(x, row(lay, x, at.y).0)
}

/// Бровь в миллиметрах: где начинается и кончается, средняя высота, наклон, сила дуги и половина толщины на каждом шаге.
struct Drawn {
    ends: [f32; 2],
    middle: f32,
    tilt: f32,
    arch: f32,
    half: [f32; STATIONS],
}

/// `move_`: насколько сдвинут ползунок, от −1 до 1, уже с учётом общего предела крайностей лица.
fn drawn(p: &Person, trimmed: bool, move_: impl Fn(Slider) -> f32) -> Drawn {
    let male = (p.sex == Sex::Male) as u8 as f32;
    let trimmed = trimmed as u8 as f32;
    let [african, asian, _] = p.base(Part::Brows);
    // Мужские чуть гуще и лежат на 2 мм ниже, вместе с краем глазницы: больше разницы между братом и сестрой нет.
    let natural = (4.05 + 2.45 * move_(Slider::BrowThickness)) * (0.98 + 0.12 * male);
    // Подправленные тоньше на пятую часть. Убирают волоски снизу, поэтому середина чуть выше, и от носа бровь начинается на миллиметр дальше.
    let thick = natural * (1.0 - 0.22 * trimmed);
    // При 0 бровь почти прямая, при 100 крутая дуга.
    let arch = three(50.0 + 50.0 * move_(Slider::BrowCurve), [0.3, 1.0, 1.65]) + 0.08 * trimmed;
    let lift = move_(Slider::BrowHeight);
    Drawn {
        ends: [three(50.0 + 50.0 * move_(Slider::BrowSpacing), [1.5, 12.5 + asian, 19.5]) + trimmed, 57.0 + 7.5 * move_(Slider::BrowLength)],
        // Вверх бровь ходит на полтора обычных разброса, вниз чуть меньше.
        middle: 14.25 + 6.95 * asian + 2.0 * african + 0.9 - 1.8 * male - 2.65 * (arch - 1.0) + 0.6 * (natural - thick) + lift * if lift > 0.0 { 5.0 } else { 4.0 },
        tilt: 2.5 - 1.7 * asian + 7.0 * move_(Slider::BrowAngle),
        arch,
        // У носа бровь вдвое тоньше, гуще всего над наружным краем радужки, дальше сходит к хвосту.
        half: std::array::from_fn(|k| { let t = k as f32 / (STATIONS - 1) as f32; thick * (0.50 + 0.50 * smooth(0.0, 0.40, t)) * (1.0 - 0.68 * smooth(0.55, 1.0, t)) }),
    }
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Drawn {
    /// Прямая от начала к хвосту и насколько дуга выше неё: вбок от середины лица и вверх от уголков глаз, мм. `t` от начала к хвосту.
    fn chord(&self, t: f32) -> Vec2 {
        Vec2::new(self.ends[0] + (self.ends[1] - self.ends[0]) * t, self.middle + self.tilt * (t - 0.5))
    }

    fn bend(&self, t: f32) -> f32 {
        // Плавная кривая через снятые точки: между ними дуга не ломается.
        let at = |k: i32| ARCH[k.clamp(0, STATIONS as i32 - 1) as usize];
        let u = t.clamp(0.0, 1.0) * (STATIONS - 1) as f32;
        let k = (u as i32).min(STATIONS as i32 - 2);
        let (f, a, b, from, to) = (u - k as f32, at(k), at(k + 1), (at(k + 1) - at(k - 1)) / 2.0, (at(k + 2) - at(k)) / 2.0);
        self.arch * (a + f * (from + f * (3.0 * (b - a) - 2.0 * from - to + f * (2.0 * (a - b) + from + to))))
    }

    fn thick(&self, t: f32) -> f32 {
        let u = t.clamp(0.0, 1.0) * (STATIONS - 1) as f32;
        let k = (u as usize).min(STATIONS - 2);
        self.half[k] + (self.half[k + 1] - self.half[k]) * (u - k as f32)
    }
}

/// Сколько места у брови вверх от её обычной высоты, мм. Это и есть связь с формой лба. `forehead`: от переносицы до линии волос, обычно 58 мм;
/// `ridge`: ползунок надбровных дуг, от −1 до 1.
fn room(forehead: f32, ridge: f32) -> f32 {
    // Под низким лбом бровям некуда подниматься, под высоким есть куда. Сильная дуга держит бровь под собой: на её гребень волосы не забираются.
    LIFT * ((forehead - 40.0) / 18.0).clamp(0.35, 1.2) * (1.0 - 0.55 * ridge.max(0.0))
}

/// Мягкий предел: до шести десятых пути сдвиг настоящий, дальше всё труднее, за край не уходит никогда.
fn soft(move_: f32, most: f32) -> f32 {
    let free = 0.6 * most;
    if move_ <= free { move_ } else { most - (most - free) * (-(move_ - free) / (most - free)).exp() }
}

/// Сажает брови на лицо. `lay`: как натянута кожа у головы этого пола, возраста и народа; `points` и `normals`: готовое тело; `scale`: во сколько
/// раз голова крупнее нейтральной.
pub fn grow(model: &Model, p: &Person, lay: &Lay, kept: &[f32; COUNT], points: &[Vec3], normals: &[Vec3], scale: f32) -> Pair {
    let skin = &model.brows;
    let move_ = |s: Slider| p.signed(s) * kept[s as usize];
    // Обычная бровь этого пола и народа и бровь этого человека.
    let (usual, own) = (drawn(p, false, |_| 0.0), drawn(p, growth::trimmed_brows(p), move_));
    let (child, mm) = (crate::look::childlike(p.age), MM / scale);
    let root = on(&skin.root, points);
    let room = room((on(&skin.hairline, points) - root).y * mm, move_(Slider::BrowRidge));
    // Кожу у бровей двигают и сами ползунки бровей. Их сдвиг вычитаем: бровь двигает себя сама и ровно, а не как придётся коже под ней.
    let pushed = |spot: &Spot| -> Vec3 {
        [Slider::BrowHeight, Slider::BrowAngle].into_iter().map(|s| {
            let v = move_(s) * growth::strength(s, p.age);
            let morph = &model.sliders[s as usize][(v > 0.0) as usize];
            spot.iter().map(|(i, k)| morph.iter().find(|m| m.0 == *i).map_or(Vec3::ZERO, |m| m.1 * *k * v.abs())).sum::<Vec3>()
        }).sum()
    };
    let mut out = Pair::default();
    for (half, side) in [-1.0f32, 1.0].into_iter().enumerate() {
        // Где на этом лице лежит обычная бровь. Лицо её только несёт: из всех сдвигов кожи берём общий сдвиг, наклон и рост.
        const MARKS: usize = 9;
        let seen: [(f32, Vec2); MARKS] = std::array::from_fn(|k| {
            let t = k as f32 / (MARKS - 1) as f32;
            let at = usual.chord(t) + Vec2::Y * usual.bend(t);
            // Детских обмеров нет, поэтому у малыша кожу считаем натянутой ровно: строка 7,544 сетки это середина взрослой брови.
            let even = Vec2::new(at.x / 100.0, 7.544 + (at.y - usual.middle) / 115.0);
            let found = place(lay, at).lerp(even, child);
            let spot = spot(&model.rest, &skin.front, found.x * side, found.y);
            let now = (on(&spot, points) - root) * mm - pushed(&spot) * MM;
            (t - 0.5, Vec2::new(now.x * side, now.y))
        });
        let (mut centre, mut run, mut size) = (Vec2::ZERO, Vec2::X, 1.0);
        for _ in 0..3 {
            let flat = seen.map(|(t, at)| (t, at - Vec2::Y * usual.bend(t + 0.5) * size));
            centre = flat.iter().map(|f| f.1).sum::<Vec2>() / MARKS as f32;
            run = flat.iter().map(|(t, at)| *at * *t).sum::<Vec2>() / flat.iter().map(|(t, _)| t * t).sum::<f32>();
            size = run.length() / (usual.chord(1.0) - usual.chord(0.0)).length();
        }
        // Ползунки сдвигают бровь от обычного места, но верхний край не поднимается, а нижний не опускается дальше, чем у живых людей.
        let line = |t: f32| {
            let moved = own.chord(t) + Vec2::Y * own.bend(t) - usual.chord(t) - Vec2::Y * usual.bend(t);
            let fuller = own.thick(t) - usual.thick(t);
            let up = soft(moved.y + fuller, room) - fuller;
            let down = -(soft(-(moved.y - fuller), DROP) - fuller);
            let y = if moved.y + fuller > 0.0 && moved.y > -fuller.abs() { up } else { down };
            centre + run * (t - 0.5) + (Vec2::Y * (usual.bend(t) + y) + Vec2::X * moved.x) * size
        };
        let wide = own.half.iter().fold(0.0f32, |a, h| a.max(*h)) * 1.35 + 0.8;
        let face = skin.side(points, half, mm, root);
        out.size[0] += (0..32).map(|k| line(k as f32 / 32.0).distance(line((k + 1) as f32 / 32.0))).sum::<f32>() / 2.0;
        out.size[1] += wide * size / 2.0;
        out.half.iter_mut().zip(own.half).for_each(|(h, own)| *h += own * size / 2.0);
        for i in 0..=STEPS[0] {
            let u = i as f32 / STEPS[0] as f32;
            let t = u * (1.0 + 2.0 * SPARE) - SPARE;
            let (middle, ahead) = (line(t), (line(t + 0.02) - line(t - 0.02)).normalize_or(Vec2::X));
            for j in 0..=STEPS[1] {
                let v = j as f32 / STEPS[1] as f32;
                let across = v * 2.0 - 1.0;
                let found = place(&face, middle + ahead.perp() * across * wide * size);
                let spot = spot(&model.rest, &skin.front, found.x * side, found.y);
                let normal = on(&spot, normals).normalize_or(Vec3::Z);
                // Волоски приподняты над кожей: в середине на миллиметр, у краёв ложатся на неё.
                let high = (0.35 + 0.85 * (1.0 - across * across) * (1.0 - (u * 2.0 - 1.0).powi(4))) * size;
                out.points.push(on(&spot, points) + normal * high / mm);
                out.normals.push(normal);
                out.rest.push(on(&spot, &model.rest));
                out.at.push([u, v]);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shape::Shape;
    use genofond_core::random::Random;

    fn adult(sex: Sex, people: usize) -> Person {
        Person { sex, age: 25.0, ancestry: std::array::from_fn(|k| (k == people) as u8 as f32), ..Default::default() }
    }

    /// Правая бровь на готовом лице, если смотреть прямо, как на средние лица живых людей: место середины на каждом шаге вдоль, мм вбок от середины
    /// лица и вверх от внутренних уголков глаз, и ширина полоски там же.
    fn seen(model: &Model, shape: &Shape) -> Vec<(Vec2, f32)> {
        let size = MM / shape.head_scale;
        let root = Vec3::new(on(&model.brows.root, &shape.points).x, shape.points[model.seams.eye_corners().0].y, 0.0);
        let half = (STEPS[0] + 1) * (STEPS[1] + 1);
        shape.brows.points[half..].chunks_exact(STEPS[1] + 1).map(|row| {
            let [low, top] = [row[0], row[STEPS[1]]].map(|p| (p - root).truncate() * size);
            ((low + top) / 2.0, low.distance(top))
        }).collect()
    }

    /// Высота середины брови и половина её толщины в `aside` мм от середины лица.
    fn above(model: &Model, shape: &Shape, aside: f32) -> (f32, f32) {
        let rows = seen(model, shape);
        let k = (1..rows.len() - 1).find(|&k| rows[k].0.x > aside).unwrap_or(rows.len() - 1);
        let (a, b) = (rows[k - 1].0, rows[k].0);
        let f = ((aside - a.x) / (b.x - a.x)).clamp(0.0, 1.0);
        let t = (((k - 1) as f32 + f) / STEPS[0] as f32 * (1.0 + 2.0 * SPARE) - SPARE).clamp(0.0, 1.0) * (STATIONS - 1) as f32;
        let i = (t as usize).min(STATIONS - 2);
        (a.y + (b.y - a.y) * f, shape.brows.half[i] + (shape.brows.half[i + 1] - shape.brows.half[i]) * (t - i as f32))
    }

    /// Владелец, 02.01.2027: «форма бровей у девушек и мужчин должны быть по-настоящему похожи… ведь это генетика, а не мейкап».
    #[test]
    fn a_sister_and_a_brother_have_the_same_brows() {
        let model = Model::load();
        for people in 0..3 {
            let [sister, brother] = [Sex::Female, Sex::Male].map(|sex| Shape::new(&model, &adult(sex, people)));
            let (a, b) = (seen(&model, &sister), seen(&model, &brother));
            for (k, (s, m)) in a.iter().zip(&b).enumerate() {
                assert!((0.0..3.2).contains(&(s.0.y - m.0.y)), "народ {people}, шаг {k}: у сестры бровь на {:.1} мм, у брата на {:.1}", s.0.y, m.0.y);
            }
            let thicker = brother.brows.half[3] / sister.brows.half[3];
            assert!((1.05..1.20).contains(&thicker), "мужские чуть гуще: {thicker:.2}");
            // Бровь такая, какой задумана: кожа под ней её не растянула.
            for (shape, rows) in [(&sister, &a), (&brother, &b)] {
                for (k, (_, wide)) in rows.iter().enumerate() {
                    let stretch = wide / (2.0 * shape.brows.size[1]);
                    assert!((0.88..1.12).contains(&stretch), "народ {people}, шаг {k}: полоска растянута в {stretch:.2} раза");
                }
            }
        }
    }

    /// Там же: «подстриженные не должны сильно отличаться от естественных, должны выглядеть подвёрнутыми, но не полностью другими».
    #[test]
    fn trimmed_brows_are_thinner_but_lie_on_the_same_line() {
        let model = Model::load();
        for people in 0..3 {
            let natural = adult(Sex::Female, people);
            let trimmed = Person { trimmed_brows: true, ..natural.clone() };
            let [a, b] = [&natural, &trimmed].map(|p| Shape::new(&model, p));
            let thin = b.brows.half[3] / a.brows.half[3];
            assert!((0.72..0.85).contains(&thin), "подправленные тоньше на пятую часть: {thin:.2}");
            for (s, t) in seen(&model, &a).iter().zip(seen(&model, &b)) {
                assert!((s.0.y - t.0.y).abs() < 1.6, "линия та же: {:.1} и {:.1} мм", s.0.y, t.0.y);
            }
            // Детям брови не правят.
            let child = Person { age: 10.0, ..trimmed };
            assert_eq!(Shape::new(&model, &child).brows.half, Shape::new(&model, &Person { age: 10.0, ..natural }).brows.half);
        }
    }

    /// Там же: «положение бровей должно находиться под надбровными дугами, а не наоборот», и «у азиатов они лезут туда, где уже лоб».
    #[test]
    fn brows_lie_where_living_brows_lie() {
        let model = Model::load();
        let at = [16.0, 24.0, 32.0, 40.0, 48.0];
        // Середина брови средних лиц: турчанки и турки, японки и японцы, мм над уголками глаз. И гребень дуги над переносицей.
        let living = [(2, 14.0, [[16.1, 18.5, 20.1, 21.5, 20.1], [14.3, 16.1, 17.5, 18.5, 18.1]]), (1, 19.0, [[21.7, 24.0, 26.0, 27.7, 26.1], [19.6, 22.8, 24.6, 26.2, 26.4]])];
        for (people, crest, lines) in living {
            for (sex, line) in [Sex::Female, Sex::Male].into_iter().zip(lines) {
                let shape = Shape::new(&model, &adult(sex, people));
                for (aside, high) in at.into_iter().zip(line) {
                    let (here, _) = above(&model, &shape, aside);
                    assert!((here - high).abs() < 2.6, "{sex:?}, народ {people}, {aside} мм от середины: бровь на {here:.1} мм, у живых на {high}");
                }
                // Над переносицей: у носа бровь намного ниже гребня, а выше всего доходит до него серединой, но не дальше.
                let eye = (on(&model.brows.root, &shape.points).y - shape.points[model.seams.eye_corners().0].y) * MM / shape.head_scale;
                let (inner, top) = (above(&model, &shape, 16.0).0 - eye, above(&model, &shape, 40.0).0 - eye);
                assert!(inner < crest - 2.5 && top < crest + 1.0, "{sex:?}, народ {people}: гребень на {crest} мм, бровь у носа на {inner:.1}, в вершине на {top:.1}");
            }
        }
        // Верхний край невыщипанной брови кореянок над внутренним уголком, краем радужки, наружным уголком и на конце (Park и др., 2017).
        let shape = Shape::new(&model, &adult(Sex::Female, 1));
        for (aside, high) in [(18.0, 26.9), (38.0, 30.9), (46.0, 28.2), (55.0, 21.8)] {
            let (here, half) = above(&model, &shape, aside);
            assert!((here + half - high).abs() < 3.3, "{aside} мм от середины: верх брови на {:.1} мм, у живых на {high}", here + half);
        }
    }

    /// Владелец, 02.01.2027: «где максимально низкая и где максимально высокая точка… чтоб брови на лоб не лезли. Придумай, чтоб ползунки бровей
    /// стыковались с формой лба». Как ни выкручивай ползунки, край брови не дальше, чем у самых разных живых людей, а до линии волос остаётся лоб.
    #[test]
    fn no_sliders_push_brows_onto_the_forehead_or_the_lids() {
        let model = Model::load();
        let all = [Slider::BrowHeight, Slider::BrowAngle, Slider::BrowCurve, Slider::BrowThickness, Slider::BrowRidge, Slider::ForeheadHeight];
        let usual: Vec<[Shape; 2]> = (0..3).map(|people| [Sex::Female, Sex::Male].map(|sex| Shape::new(&model, &adult(sex, people)))).collect();
        for set in 0..1 << all.len() {
            let (people, male) = (set % 3, set / 3 % 2);
            let mut p = adult([Sex::Female, Sex::Male][male], people);
            all.iter().enumerate().for_each(|(k, s)| p.set(*s, if set >> k & 1 == 1 { 100.0 } else { 0.0 }));
            let shape = Shape::new(&model, &p);
            let hairline = (on(&model.brows.hairline, &shape.points).y - shape.points[model.seams.eye_corners().0].y) * MM / shape.head_scale;
            for aside in [18.0, 32.0, 40.0, 50.0] {
                let ((was, half), (now, own)) = (above(&model, &usual[people][male], aside), above(&model, &shape, aside));
                assert!(now + own < was + half + LIFT * 1.2 + 1.0, "{set:06b}: верх брови поднялся на {:.1} мм", now + own - was - half);
                assert!(now - own > was - half - DROP - 1.5, "{set:06b}: низ брови опустился на {:.1} мм", was - half - now + own);
                assert!(hairline - now - own > 18.0, "{set:06b}: до волос осталось {:.1} мм", hairline - now - own);
            }
        }
        // Низкий лоб и сильная дуга не дают поднять брови так же высоко, как высокий ровный.
        let lift = |forehead: f32, ridge: f32| {
            let mut p = adult(Sex::Male, 2);
            p.set(Slider::ForeheadHeight, forehead);
            p.set(Slider::BrowRidge, ridge);
            let calm = above(&model, &Shape::new(&model, &p), 40.0).0;
            p.set(Slider::BrowHeight, 100.0);
            above(&model, &Shape::new(&model, &p), 40.0).0 - calm
        };
        let (free, low, held) = (lift(100.0, 50.0), lift(0.0, 50.0), lift(50.0, 100.0));
        assert!(free > 4.0 && low < free * 0.75 && held < free * 0.75, "высокий лоб {free:.1} мм, низкий {low:.1}, сильная дуга {held:.1}");
    }

    /// Бровь сидит на коже у любого человека: не тонет в ней и не висит в воздухе.
    #[test]
    fn brows_sit_on_the_skin_of_anyone() {
        let model = Model::load();
        let mut random = Random::new(4);
        for i in 0..60 {
            let mut p = random.person();
            p.age = (i * 11 % 100) as f32;
            if i % 2 == 0 {
                for s in Slider::ALL {
                    p.set(s, if random.next() % 2 == 0 { 0.0 } else { 100.0 });
                }
            }
            let shape = Shape::new(&model, &p);
            let size = MM / shape.head_scale;
            assert_eq!(shape.brows.points.len(), *triangles().iter().max().unwrap() as usize + 1);
            for (point, rest) in shape.brows.points.iter().zip(&shape.brows.rest) {
                let skin = on(&spot(&model.rest, &model.brows.front, rest.x, rest.y), &shape.points);
                let high = point.distance(skin) * size;
                assert!((0.1..1.6).contains(&high), "{} лет: до кожи {high:.2} мм", p.age);
            }
            let long = shape.brows.size[0];
            assert!((24.0..75.0).contains(&long), "длина брови {long:.0} мм");
        }
    }
}
